//! A PDF reader's pages, tiles and text, drawn by the app run again with `SERVE_PDF` in the sandbox, so a hostile
//! file never reaches the app (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::pdf::limits::MAX_PAGES;
use crate::pdf::{
    CancelToken, Document, Error, RecordedPage, Rect, TILE_SIDE, TextLayout, Tile, TileKey,
};
use crate::thumbnailing::sandbox::{self, INPUT, Stream};

/// The hidden subcommand that serves a PDF to a [`Reader`]: `PROGRAM --serve-pdf FILE`.
pub const SERVE_PDF: &str = "--serve-pdf";
// Each holds its page's decoded images; the reader scrolls among a few.
const RECORDED_PAGES: usize = 4;
// Sent in place of the page count when the file needs a password; the reader answers with one line.
const LOCKED: u32 = u32::MAX;
// A book's page holds a few thousand bytes; the app keeps 16 more for the bounds of each character.
const MAX_PAGE_TEXT: usize = 1 << 20;

type Wake = Box<dyn Fn() + Send + 'static>;

/// What opening a PDF gives: a reader, a file that needs a password first, or nothing.
pub enum Opened {
    Ready(Reader),
    Locked(Locked),
    Failed,
}

/// A PDF open in the sandbox that waits for its password, as Preview's and Quick Look's lock.
pub struct Locked {
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stream: Stream,
    wake: Wake,
}

impl Locked {
    /// Tries `password`, the user's or the owner's: `Locked` again when it is wrong. Blocks until the sandbox
    /// answers: call it off the UI thread. A password holds no line break, which ends it.
    pub fn unlock(mut self, password: &str) -> Opened {
        if writeln!(self.stdin, "{}", password.replace(['\n', '\r'], "")).is_err() {
            return Opened::Failed;
        }
        Reader::start(self.stdin, self.stdout, self.stream, self.wake)
    }
}

/// What the sandboxed side sends back for a request.
#[derive(Debug, PartialEq)]
pub enum Response {
    Tile(TileKey, Tile),
    Text(usize, TextLayout),
    Failed(usize),
    /// The last one: the sandboxed side ended, so nothing asked now is answered. Open the file again.
    Closed,
}

/// A PDF open in the sandbox: its page sizes in points, and tiles and text layouts on request.
pub struct Reader {
    stdin: ChildStdin,
    pages: Vec<(f32, f32)>,
    responses: Receiver<Response>,
    _stream: Stream,
}

impl Reader {
    /// Opens `file` with `program`, which hands `SERVE_PDF`'s arguments to [`serve_pdf`]; `wake` runs after each
    /// response arrives. Blocks until the page sizes arrive: call it off the UI thread. `Locked` when the file needs
    /// a password, `Failed` without a sandbox or when the file does not open. bwrap dies with the thread that starts
    /// it: call it from a thread that lives as long as the reader.
    pub fn open(program: &Path, file: &Path, wake: impl Fn() + Send + 'static) -> Opened {
        let input = Path::new(INPUT).with_extension("pdf");
        let arguments = [OsStr::new(SERVE_PDF), input.as_os_str()];
        let Some(mut stream) = sandbox::spawn(program, &arguments, file, &input) else {
            return Opened::Failed;
        };
        let (Some(stdin), Some(stdout)) = stream.pipes() else {
            return Opened::Failed;
        };
        Self::start(stdin, BufReader::new(stdout), stream, Box::new(wake))
    }

    // Reads the page sizes, or the lock, and then the responses on a thread of their own.
    fn start(
        stdin: ChildStdin,
        mut stdout: BufReader<ChildStdout>,
        stream: Stream,
        wake: Wake,
    ) -> Opened {
        let pages = match read_pages(&mut stdout) {
            Some(Pages::Sizes(pages)) => pages,
            Some(Pages::Locked) => {
                return Opened::Locked(Locked {
                    stdin,
                    stdout,
                    stream,
                    wake,
                });
            }
            None => return Opened::Failed,
        };
        let (sender, responses) = mpsc::channel();
        let count = pages.len();
        std::thread::spawn(move || forward(&mut stdout, count, &sender, &*wake));
        Opened::Ready(Self {
            stdin,
            pages,
            responses,
            _stream: stream,
        })
    }

    pub fn page_sizes(&self) -> &[(f32, f32)] {
        &self.pages
    }

    pub fn request_tile(&mut self, key: TileKey) {
        let TileKey {
            page,
            level,
            column,
            row,
        } = key;
        let _ = writeln!(self.stdin, "tile {page} {level} {column} {row}");
    }

    pub fn request_text(&mut self, page: usize) {
        let _ = writeln!(self.stdin, "text {page}");
    }

    /// Drops the requests for `page` not answered yet and stops the one in progress.
    pub fn cancel(&mut self, page: usize) {
        let _ = writeln!(self.stdin, "cancel {page}");
    }

    pub fn try_recv(&self) -> Option<Response> {
        self.responses.try_recv().ok()
    }
}

/// The sandboxed side of `SERVE_PDF`, given the arguments after it: its exit code.
pub fn serve_pdf(arguments: &[String]) -> i32 {
    let [input] = arguments else {
        return 2;
    };
    sandbox::limit_memory();
    let Some(bytes) = sandbox::read_pdf(input) else {
        return 1;
    };
    let mut requests = BufReader::new(std::io::stdin());
    let mut output = std::io::stdout().lock();
    let Some(document) = unlocked(&bytes, &mut requests, &mut output) else {
        return 1;
    };
    match serve(&document, requests, output) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

// The document, asking the reader for a password line while it needs one.
fn unlocked<'a>(
    bytes: &'a [u8],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Option<Document<'a>> {
    let mut password = String::new();
    loop {
        let opening = exits_after(sandbox::TIMEOUT);
        let opened = Document::with_password(bytes, &password);
        drop(opening);
        match opened {
            Ok(document) => return Some(document),
            Err(Error::Encrypted) => {
                output.write_all(&LOCKED.to_le_bytes()).ok()?;
                output.flush().ok()?;
                password.clear();
                if input.read_line(&mut password).ok()? == 0 {
                    return None;
                }
                password.truncate(password.trim_end_matches(['\n', '\r']).len());
            }
            Err(_) => return None,
        }
    }
}

// Ends this process after `limit` unless what it returns drops first: the renderer's own clock cannot stop a codec or
// Skia inside one call, and a file made to be slow would keep a core busy for hours.
fn exits_after(limit: Duration) -> mpsc::Sender<()> {
    let (working, dropped) = mpsc::channel();
    std::thread::spawn(move || {
        if dropped.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            std::process::exit(1);
        }
    });
    working
}

#[derive(Debug, PartialEq)]
enum Request {
    Tile(TileKey),
    Text(usize),
    Cancel(usize),
}

impl Request {
    fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let kind = words.next()?;
        let mut number = || words.next()?.parse::<i64>().ok();
        let page = usize::try_from(number()?).ok()?;
        Some(match kind {
            "tile" => Self::Tile(TileKey {
                page,
                level: i32::try_from(number()?).ok()?,
                column: u32::try_from(number()?).ok()?,
                row: u32::try_from(number()?).ok()?,
            }),
            "text" => Self::Text(page),
            "cancel" => Self::Cancel(page),
            _ => return None,
        })
    }

    fn page(&self) -> usize {
        match self {
            Self::Tile(key) => key.page,
            Self::Text(page) | Self::Cancel(page) => *page,
        }
    }
}

fn serve(
    document: &Document,
    input: impl BufRead + Send + 'static,
    output: impl Write,
) -> std::io::Result<()> {
    let mut output = BufWriter::new(output);
    let sizes: Vec<(f32, f32)> = (0..document.page_count())
        .filter_map(|index| Some(document.page(index)?.size()))
        .collect();
    output.write_all(&(sizes.len() as u32).to_le_bytes())?;
    for (width, height) in &sizes {
        output.write_all(&width.to_le_bytes())?;
        output.write_all(&height.to_le_bytes())?;
    }
    output.flush()?;
    let current: Arc<Mutex<Option<(usize, CancelToken)>>> = Arc::default();
    let (sender, requests) = mpsc::channel();
    let watched = current.clone();
    std::thread::spawn(move || {
        for request in input
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| Request::parse(&line))
        {
            if let (Request::Cancel(page), Ok(current)) = (&request, watched.lock())
                && let Some((working, cancel)) = current.as_ref()
                && working == page
            {
                cancel.cancel();
            }
            if sender.send(request).is_err() {
                return;
            }
        }
    });
    let mut queue = VecDeque::new();
    let mut recorded: VecDeque<(usize, RecordedPage)> = VecDeque::new();
    loop {
        if queue.is_empty() {
            match requests.recv() {
                Ok(request) => queue.push_back(request),
                Err(_) => return Ok(()),
            }
        }
        queue.extend(requests.try_iter());
        drop_cancelled(&mut queue);
        let Some(request) = queue.pop_front() else {
            continue;
        };
        let page = request.page();
        let Some(source) = document.page(page) else {
            write_failed(&mut output, page)?;
            continue;
        };
        let working = exits_after(sandbox::TIMEOUT);
        match request {
            Request::Tile(key) => {
                if !recorded.iter().any(|(index, _)| *index == page) {
                    let cancel = CancelToken::default();
                    if let Ok(mut current) = current.lock() {
                        *current = Some((page, cancel.clone()));
                    }
                    let drawn = source.record(cancel);
                    if let Ok(mut current) = current.lock() {
                        *current = None;
                    }
                    let Ok(drawn) = drawn else {
                        write_failed(&mut output, page)?;
                        continue;
                    };
                    if recorded.len() == RECORDED_PAGES {
                        recorded.pop_front();
                    }
                    recorded.push_back((page, drawn));
                }
                let tile = recorded
                    .iter()
                    .find(|(index, _)| *index == page)
                    .and_then(|(_, drawn)| drawn.tile(key.level, key.column, key.row));
                drop(working);
                match tile {
                    Some(tile) => write_tile(&mut output, key, &tile)?,
                    None => write_failed(&mut output, page)?,
                }
            }
            Request::Text(_) => {
                let layout = source.text_layout();
                drop(working);
                match layout {
                    Ok(layout) => write_text(&mut output, page, &layout)?,
                    Err(_) => write_failed(&mut output, page)?,
                }
            }
            Request::Cancel(_) => {}
        }
        output.flush()?;
    }
}

/// Each cancel drops the requests for its page that came before it, and itself.
fn drop_cancelled(queue: &mut VecDeque<Request>) {
    while let Some(at) = queue
        .iter()
        .position(|request| matches!(request, Request::Cancel(_)))
    {
        let page = queue[at].page();
        let rest = queue.split_off(at + 1);
        queue.retain(|request| request.page() != page);
        queue.extend(rest);
    }
}

fn write_tile(output: &mut impl Write, key: TileKey, tile: &Tile) -> std::io::Result<()> {
    output.write_all(b"T")?;
    for value in [
        key.page as u32,
        key.level as u32,
        key.column,
        key.row,
        tile.width,
        tile.height,
    ] {
        output.write_all(&value.to_le_bytes())?;
    }
    output.write_all(&tile.rgba)
}

fn write_text(output: &mut impl Write, page: usize, layout: &TextLayout) -> std::io::Result<()> {
    let bounds = || {
        layout
            .bounds()
            .iter()
            .flat_map(|rect| [rect.min_x, rect.min_y, rect.max_x, rect.max_y])
    };
    // The reader refuses both, and would close for one odd page.
    if layout.string().len() > MAX_PAGE_TEXT || !bounds().all(f32::is_finite) {
        return write_failed(output, page);
    }
    output.write_all(b"X")?;
    output.write_all(&(page as u32).to_le_bytes())?;
    output.write_all(&(layout.string().len() as u32).to_le_bytes())?;
    output.write_all(layout.string().as_bytes())?;
    for value in bounds() {
        output.write_all(&value.to_le_bytes())?;
    }
    Ok(())
}

fn write_failed(output: &mut impl Write, page: usize) -> std::io::Result<()> {
    output.write_all(b"F")?;
    output.write_all(&(page as u32).to_le_bytes())?;
    output.flush()
}

fn read_u32(input: &mut impl Read) -> Option<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes).ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_f32(input: &mut impl Read) -> Option<f32> {
    read_u32(input)
        .map(f32::from_bits)
        .filter(|value| value.is_finite())
}

#[derive(Debug, PartialEq)]
enum Pages {
    Sizes(Vec<(f32, f32)>),
    Locked,
}

// The sandboxed side is not trusted: every count and size it sends is checked before it is used.
fn read_pages(input: &mut impl Read) -> Option<Pages> {
    let count = read_u32(input)?;
    if count == LOCKED {
        return Some(Pages::Locked);
    }
    if count as usize > MAX_PAGES {
        return None;
    }
    (0..count)
        .map(|_| Some((read_f32(input)?, read_f32(input)?)))
        .collect::<Option<_>>()
        .map(Pages::Sizes)
}

// Sends each response on until the sandboxed side ends or the reader drops.
fn forward(input: &mut impl Read, pages: usize, sender: &mpsc::Sender<Response>, wake: &dyn Fn()) {
    let responses = std::iter::from_fn(|| read_response(input, pages));
    for response in responses.chain([Response::Closed]) {
        if sender.send(response).is_err() {
            return;
        }
        wake();
    }
}

fn read_response(input: &mut impl Read, pages: usize) -> Option<Response> {
    let mut kind = [0];
    input.read_exact(&mut kind).ok()?;
    let page = read_u32(input)? as usize;
    if page >= pages {
        return None;
    }
    match &kind {
        b"T" => {
            let level = read_u32(input)? as i32;
            let (column, row) = (read_u32(input)?, read_u32(input)?);
            let (width, height) = (read_u32(input)?, read_u32(input)?);
            if !(1..=TILE_SIDE).contains(&width) || !(1..=TILE_SIDE).contains(&height) {
                return None;
            }
            let mut rgba = vec![0; width as usize * height as usize * 4];
            input.read_exact(&mut rgba).ok()?;
            let key = TileKey {
                page,
                level,
                column,
                row,
            };
            Some(Response::Tile(
                key,
                Tile {
                    width,
                    height,
                    rgba,
                },
            ))
        }
        b"X" => {
            let length = read_u32(input)? as usize;
            if length > MAX_PAGE_TEXT {
                return None;
            }
            let mut bytes = Vec::new();
            input.take(length as u64).read_to_end(&mut bytes).ok()?;
            let string = String::from_utf8(bytes).ok()?;
            let bounds = (0..string.chars().count())
                .map(|_| {
                    Some(Rect {
                        min_x: read_f32(input)?,
                        min_y: read_f32(input)?,
                        max_x: read_f32(input)?,
                        max_y: read_f32(input)?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Response::Text(
                page,
                TextLayout::from_parts(string, bounds)?,
            ))
        }
        b"F" => Some(Response::Failed(page)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const SHAPES: &[u8] = include_bytes!("../../fixtures/shapes.pdf");
    const TEXT: &[u8] = include_bytes!("../../fixtures/text.pdf");

    fn served(pdf: &[u8], requests: &str) -> (Vec<(f32, f32)>, Vec<Response>) {
        let document = Document::new(pdf).unwrap();
        let mut output = Vec::new();
        serve(&document, Cursor::new(requests.to_owned()), &mut output).unwrap();
        let mut input = Cursor::new(output);
        let Some(Pages::Sizes(pages)) = read_pages(&mut input) else {
            panic!("no page sizes");
        };
        let responses = std::iter::from_fn(|| read_response(&mut input, pages.len())).collect();
        (pages, responses)
    }

    #[test]
    fn requests_get_tiles_text_or_a_failure() {
        let (pages, responses) = served(SHAPES, "tile 0 0 0 0\ntile 0 0 5 5\nnonsense\n");
        assert_eq!(pages, [(200.0, 200.0)]);
        let expected = Document::new(SHAPES)
            .unwrap()
            .page(0)
            .unwrap()
            .record(CancelToken::default())
            .unwrap()
            .tile(0, 0, 0)
            .unwrap();
        let key = TileKey {
            page: 0,
            level: 0,
            column: 0,
            row: 0,
        };
        assert_eq!(
            responses,
            [Response::Tile(key, expected), Response::Failed(0)]
        );
        let (_, responses) = served(TEXT, "text 0\n");
        let layout = Document::new(TEXT)
            .unwrap()
            .page(0)
            .unwrap()
            .text_layout()
            .unwrap();
        assert_eq!(responses, [Response::Text(0, layout)]);
    }

    #[test]
    fn a_cancel_drops_the_requests_for_its_page_before_it() {
        let tile = |page| {
            Request::Tile(TileKey {
                page,
                level: 0,
                column: 0,
                row: 0,
            })
        };
        let mut queue = VecDeque::from([
            tile(0),
            Request::Text(1),
            Request::Text(0),
            Request::Cancel(0),
            tile(0),
            Request::Cancel(1),
        ]);
        drop_cancelled(&mut queue);
        assert_eq!(queue, [tile(0)]);
    }

    #[test]
    fn a_response_past_the_limits_ends_the_stream() {
        let mut huge = b"T".to_vec();
        for value in [0u32, 0, 0, 0, TILE_SIDE + 1, 1] {
            huge.extend_from_slice(&value.to_le_bytes());
        }
        assert!(read_response(&mut Cursor::new(huge), 1).is_none());
        let other_page = [b"F".as_slice(), &7u32.to_le_bytes()].concat();
        assert!(read_response(&mut Cursor::new(other_page), 1).is_none());
        let mut text = b"X".to_vec();
        text.extend_from_slice(&0u32.to_le_bytes());
        text.extend_from_slice(&2u32.to_le_bytes());
        text.extend_from_slice(b"ab");
        assert!(read_response(&mut Cursor::new(text), 1).is_none());
        let pages = [(MAX_PAGES as u32 + 1).to_le_bytes()].concat();
        assert!(read_pages(&mut Cursor::new(pages)).is_none());
    }

    #[test]
    fn the_end_of_the_sandbox_is_told_once_after_what_it_sent() {
        let mut sent = Cursor::new([b"F".as_slice(), &0u32.to_le_bytes(), b"T"].concat());
        let (sender, responses) = mpsc::channel();
        let woken = std::cell::Cell::new(0);
        forward(&mut sent, 1, &sender, &|| woken.set(woken.get() + 1));
        drop(sender);
        let responses: Vec<_> = responses.iter().collect();
        assert_eq!(responses, [Response::Failed(0), Response::Closed]);
        assert_eq!(woken.get(), 2);
    }

    #[test]
    fn a_locked_file_asks_until_the_password_opens_it() {
        let locked = include_bytes!("../../fixtures/encrypted/r6-pw.pdf");
        let mut output = Vec::new();
        let document = unlocked(locked, &mut Cursor::new("wrong\npw\n"), &mut output);
        assert_eq!(document.map(|document| document.page_count()), Some(1));
        let mut asked = Cursor::new(output);
        assert_eq!(read_pages(&mut asked), Some(Pages::Locked));
        assert_eq!(read_pages(&mut asked), Some(Pages::Locked));
        assert_eq!(read_pages(&mut asked), None);
        let mut output = Vec::new();
        assert!(unlocked(locked, &mut Cursor::new("wrong\n"), &mut output).is_none());
    }
}
