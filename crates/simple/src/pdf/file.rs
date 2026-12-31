use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use crate::pdf::Error;
use crate::pdf::crypt::Decryptor;
use crate::pdf::filter::decode;
use crate::pdf::lexer::{Lexer, Token, find, is_white, rfind};
use crate::pdf::limits::{
    MAX_DECODED, MAX_DECODED_PER_FILE, MAX_FILE, MAX_NESTING, MAX_OBJECTS, MAX_RESOLVE, MAX_TIME,
};
use crate::pdf::object::{Dict, Object};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Entry {
    Free,
    Offset(usize),
    /// In the object stream of this number.
    Compressed(u32),
}

struct ObjectStream {
    data: Vec<u8>,
    objects: HashMap<u32, usize>,
}

/// A PDF's objects: its cross-reference sections from the newest back through `/Prev`, or, when they are broken,
/// the `N G obj` headers found by scanning the whole file.
pub(crate) struct File<'a> {
    // From the header on: the xref offsets do not count what comes before it.
    data: &'a [u8],
    entries: HashMap<u32, Entry>,
    pub trailer: Dict,
    cache: RefCell<HashMap<u32, Object>>,
    cached_size: Cell<usize>,
    streams: RefCell<HashMap<u32, Option<Rc<ObjectStream>>>>,
    streams_size: Cell<usize>,
    scanned: OnceCell<HashMap<u32, usize>>,
    depth: Cell<usize>,
    /// When the work in hand must end: opening the file, then each page or text asked of it.
    pub deadline: Cell<Instant>,
    crypt: Option<(Decryptor, Option<u32>)>,
}

impl<'a> File<'a> {
    /// The file opened with `password`, its user's or its owner's; an encrypted file whose user password is not empty
    /// fails with `Encrypted` without it.
    pub fn open(bytes: &'a [u8], password: &str) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE {
            return Err(Error::Limit("file size"));
        }
        let header = crate::pdf::header(bytes).ok_or(Error::NotPdf)?;
        let mut file = Self {
            data: &bytes[header..],
            entries: HashMap::new(),
            trailer: Dict::new(),
            cache: RefCell::default(),
            cached_size: Cell::new(0),
            streams: RefCell::default(),
            streams_size: Cell::new(0),
            scanned: OnceCell::new(),
            depth: Cell::new(0),
            deadline: Cell::new(Instant::now() + MAX_TIME),
            crypt: None,
        };
        file.read_cross_references();
        // The catalog may be in an object stream, which an encrypted file encrypts.
        match file.unlock(password) {
            Err(Error::Encrypted) => return Err(Error::Encrypted),
            Ok(()) if file.catalog().is_some() => {}
            _ => file.recover(password)?,
        }
        file.in_time()?;
        file.catalog().ok_or(Error::Damaged)?;
        Ok(file)
    }

    /// Gives the next work on the file its whole time.
    pub fn restart_clock(&self) {
        self.deadline.set(Instant::now() + MAX_TIME);
    }

    pub fn in_time(&self) -> Result<(), Error> {
        match Instant::now() > self.deadline.get() {
            true => Err(Error::Limit("time")),
            false => Ok(()),
        }
    }

    // The Encrypt dictionary itself is never encrypted; what was read before the key is read again.
    fn unlock(&mut self, password: &str) -> Result<(), Error> {
        let Some(encrypt) = self.trailer.get(&b"Encrypt"[..]).cloned() else {
            return Ok(());
        };
        let dict = self
            .resolve(&encrypt)
            .dict()
            .cloned()
            .ok_or(Error::Damaged)?;
        let id = self
            .get(&self.trailer, b"ID")
            .and_then(|id| Some(self.resolve(id.array()?.first()?).string()?.to_vec()))
            .unwrap_or_default();
        let decryptor = Decryptor::new(self, &dict, &id, password)?;
        let number = match encrypt {
            Object::Ref(number, _) => Some(number),
            _ => None,
        };
        self.crypt = Some((decryptor, number));
        self.cache.borrow_mut().clear();
        self.cached_size.set(0);
        self.streams.borrow_mut().clear();
        self.streams_size.set(0);
        Ok(())
    }

    pub fn catalog(&self) -> Option<Object> {
        let root = self.get(&self.trailer, b"Root")?;
        root.dict()?;
        Some(root)
    }

    fn read_cross_references(&mut self) {
        let tail = self.data.len().saturating_sub(2048);
        let Some(at) = rfind(&self.data[tail..], b"startxref") else {
            return;
        };
        let mut offset = match Lexer::at(self.data, tail + at + 9).token() {
            Some(Token::Object(Object::Int(offset))) => offset,
            _ => return,
        };
        let mut seen = HashSet::new();
        while let Ok(position) = usize::try_from(offset) {
            if !seen.insert(position) || seen.len() > MAX_NESTING || self.in_time().is_err() {
                break;
            }
            let Some(trailer) = self.read_section(position) else {
                break;
            };
            if let Some(stream) = trailer.get(&b"XRefStm"[..]).and_then(Object::int) {
                usize::try_from(stream)
                    .ok()
                    .map(|stream| self.read_section(stream));
            }
            for (key, value) in trailer.iter() {
                self.trailer
                    .entry(key.clone())
                    .or_insert_with(|| value.clone());
            }
            let Some(previous) = trailer.get(&b"Prev"[..]).and_then(Object::int) else {
                break;
            };
            offset = previous;
        }
    }

    fn add(&mut self, number: u32, entry: Entry) {
        if self.entries.len() < MAX_OBJECTS {
            self.entries.entry(number).or_insert(entry);
        }
    }

    fn read_section(&mut self, position: usize) -> Option<Dict> {
        let mut lexer = Lexer::at(self.data, position);
        lexer.skip_white();
        if self
            .data
            .get(lexer.pos..)
            .is_some_and(|rest| rest.starts_with(b"xref"))
        {
            lexer.pos += 4;
            self.read_table(&mut lexer)
        } else {
            self.read_stream_section(&mut lexer)
        }
    }

    fn read_table(&mut self, lexer: &mut Lexer) -> Option<Dict> {
        loop {
            match lexer.token()? {
                Token::Keyword(b"trailer") => {
                    let Token::DictStart = lexer.token()? else {
                        return None;
                    };
                    return Some(lexer.dict_body(0));
                }
                Token::Object(Object::Int(start)) => {
                    let Some(Token::Object(Object::Int(count))) = lexer.token() else {
                        return None;
                    };
                    let start = u32::try_from(start).ok()?;
                    for index in 0..u32::try_from(count).ok()?.min(MAX_OBJECTS as u32) {
                        let Some(Token::Object(Object::Int(offset))) = lexer.token() else {
                            return None;
                        };
                        let _generation = lexer.token()?;
                        let entry = match lexer.token()? {
                            Token::Keyword(b"n") => Entry::Offset(usize::try_from(offset).ok()?),
                            _ => Entry::Free,
                        };
                        self.add(start.checked_add(index)?, entry);
                    }
                }
                _ => return None,
            }
        }
    }

    fn read_stream_section(&mut self, lexer: &mut Lexer) -> Option<Dict> {
        let (_, _, object) = lexer.indirect(&|_| None)?;
        let stream = object.stream()?;
        let widths: Vec<usize> = stream
            .dict
            .get(&b"W"[..])?
            .array()?
            .iter()
            .map(|width| {
                width
                    .int()
                    .and_then(|width| usize::try_from(width).ok())
                    .filter(|width| *width <= 8)
            })
            .collect::<Option<_>>()?;
        let [type_width, second_width, third_width] = widths[..] else {
            return None;
        };
        let row = type_width + second_width + third_width;
        let size = stream
            .dict
            .get(&b"Size"[..])
            .and_then(Object::int)
            .unwrap_or(0);
        let index: Vec<i64> = match stream.dict.get(&b"Index"[..]).and_then(Object::array) {
            Some(items) => items.iter().filter_map(Object::int).collect(),
            None => vec![0, size],
        };
        let data = decode(&stream.dict, &stream.data, None).ok()?;
        let mut rows = data.chunks_exact(row.max(1));
        for pair in index.as_chunks::<2>().0 {
            let start = u32::try_from(pair[0]).ok()?;
            for number in 0..u32::try_from(pair[1]).ok()?.min(MAX_OBJECTS as u32) {
                let Some(fields) = rows.next() else {
                    break;
                };
                let (kind, rest) = fields.split_at(type_width);
                let second = &rest[..second_width];
                let kind = if type_width == 0 { 1 } else { big_endian(kind) };
                let entry = match kind {
                    1 => Entry::Offset(usize::try_from(big_endian(second)).ok()?),
                    2 => Entry::Compressed(u32::try_from(big_endian(second)).ok()?),
                    _ => Entry::Free,
                };
                self.add(start.checked_add(number)?, entry);
            }
        }
        Some(stream.dict.clone())
    }

    fn recover(&mut self, password: &str) -> Result<(), Error> {
        self.entries.clear();
        self.streams.borrow_mut().clear();
        self.cache.borrow_mut().clear();
        self.cached_size.set(0);
        let offsets = self.scanned().clone();
        for (number, offset) in &offsets {
            self.entries.insert(*number, Entry::Offset(*offset));
        }
        let mut position = 0;
        while let Some(at) = find(&self.data[position..], b"trailer") {
            position += at + 7;
            if self.in_time().is_err() {
                break;
            }
            if let Some(Object::Dict(trailer)) = Lexer::at(self.data, position).object() {
                for (key, value) in trailer.iter() {
                    self.trailer.insert(key.clone(), value.clone());
                }
            }
        }
        self.unlock(password)?;
        let mut numbers: Vec<u32> = offsets.keys().copied().collect();
        numbers.sort_unstable();
        for number in &numbers {
            let object = self.load(*number);
            let Some(dict) = object.dict() else {
                continue;
            };
            if dict
                .get(&b"Type"[..])
                .is_some_and(|kind| kind.is_name(b"ObjStm"))
            {
                for inner in self
                    .object_stream(*number)
                    .iter()
                    .flat_map(|stream| stream.objects.keys())
                {
                    self.entries
                        .entry(*inner)
                        .or_insert(Entry::Compressed(*number));
                }
            }
            let usable = self.catalog().is_some();
            if !usable
                && dict
                    .get(&b"Type"[..])
                    .is_some_and(|kind| kind.is_name(b"Catalog"))
            {
                self.trailer
                    .insert(Box::from(&b"Root"[..]), Object::Ref(*number, 0));
            }
        }
        self.cache.borrow_mut().clear();
        self.cached_size.set(0);
        Ok(())
    }

    fn scanned(&self) -> &HashMap<u32, usize> {
        self.scanned.get_or_init(|| scan_objects(self.data))
    }

    /// The object `reference` names, or `object` itself when it is no reference; Null when it cannot be read.
    pub fn resolve(&self, object: &Object) -> Object {
        match object {
            Object::Ref(number, _) => self.load(*number),
            _ => object.clone(),
        }
    }

    pub fn get(&self, dict: &Dict, key: &[u8]) -> Option<Object> {
        let object = self.resolve(dict.get(key)?);
        (object != Object::Null).then_some(object)
    }

    #[cfg(feature = "thumbnailing")]
    pub fn floats(&self, dict: &Dict, key: &[u8]) -> Option<Vec<f32>> {
        Some(
            self.get(dict, key)?
                .array()?
                .iter()
                .filter_map(|value| self.resolve(value).float())
                .collect(),
        )
    }

    pub fn load(&self, number: u32) -> Object {
        if let Some(object) = self.cache.borrow().get(&number) {
            return object.clone();
        }
        if self.depth.get() > MAX_RESOLVE || self.in_time().is_err() {
            return Object::Null;
        }
        self.depth.set(self.depth.get() + 1);
        let object = self.read(number);
        self.depth.set(self.depth.get() - 1);
        let size = self.cached_size.get() + object.stream().map_or(0, |stream| stream.data.len());
        // A stream without `endstream` runs to the end of the file, so many of them hold the file many times.
        if size <= MAX_DECODED {
            self.cached_size.set(size);
            self.cache.borrow_mut().insert(number, object.clone());
        }
        object
    }

    fn read(&self, number: u32) -> Object {
        match self.entries.get(&number) {
            Some(Entry::Offset(offset)) => self
                .read_at(number, *offset)
                .or_else(|| self.read_at(number, *self.scanned().get(&number)?))
                .unwrap_or(Object::Null),
            Some(Entry::Compressed(stream)) => self
                .object_stream(*stream)
                .and_then(|stream| Lexer::at(&stream.data, *stream.objects.get(&number)?).object())
                .unwrap_or(Object::Null),
            Some(Entry::Free) => Object::Null,
            None => self
                .scanned
                .get()
                .and_then(|scanned| self.read_at(number, *scanned.get(&number)?))
                .unwrap_or(Object::Null),
        }
    }

    fn read_at(&self, number: u32, offset: usize) -> Option<Object> {
        let length = |length_number: u32| {
            (length_number != number)
                .then(|| self.load(length_number).int())
                .flatten()
                .and_then(|length| usize::try_from(length).ok())
        };
        let (found, generation, object) = Lexer::at(self.data, offset).indirect(&length)?;
        if found != number {
            return None;
        }
        Some(match &self.crypt {
            Some((crypt, encrypt)) if *encrypt != Some(number) => {
                crypt.object(number, generation, object)
            }
            _ => object,
        })
    }

    fn object_stream(&self, number: u32) -> Option<Rc<ObjectStream>> {
        if let Some(stream) = self.streams.borrow().get(&number) {
            return stream.clone();
        }
        let stream = self.read_object_stream(number).map(Rc::new);
        // A broken one is kept as such: each of its objects would decode it again.
        if self.in_time().is_ok() {
            self.streams.borrow_mut().insert(number, stream.clone());
        }
        stream
    }

    fn read_object_stream(&self, number: u32) -> Option<ObjectStream> {
        let object = self.load(number);
        let stream = object.stream()?;
        if self.streams_size.get() > MAX_DECODED_PER_FILE {
            return None;
        }
        let data = decode(&stream.dict, &stream.data, None).ok()?;
        self.streams_size.set(self.streams_size.get() + data.len());
        if self.streams_size.get() > MAX_DECODED_PER_FILE {
            return None;
        }
        let count = stream.dict.get(&b"N"[..]).and_then(Object::int)?;
        let first = usize::try_from(stream.dict.get(&b"First"[..]).and_then(Object::int)?).ok()?;
        let mut lexer = Lexer::new(&data);
        let mut objects = HashMap::new();
        for _ in 0..count.clamp(0, MAX_OBJECTS as i64) {
            let (Some(Token::Object(Object::Int(inner))), Some(Token::Object(Object::Int(offset)))) =
                (lexer.token(), lexer.token())
            else {
                break;
            };
            let (Ok(inner), Ok(offset)) = (u32::try_from(inner), usize::try_from(offset)) else {
                break;
            };
            objects.entry(inner).or_insert(first.saturating_add(offset));
        }
        Some(ObjectStream { data, objects })
    }
}

fn big_endian(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0, |value, byte| value << 8 | u64::from(*byte))
}

/// Every `N G obj` header in `data`, the last one of a number winning, as a later update replaces it.
fn scan_objects(data: &[u8]) -> HashMap<u32, usize> {
    let mut found = HashMap::new();
    let mut position = 0;
    while let Some(at) = find(&data[position..], b"obj") {
        let keyword = position + at;
        position = keyword + 3;
        if keyword > 0 && data[keyword - 1] == b'd' {
            continue;
        }
        if let Some((number, start)) = header_before(data, keyword)
            && found.len() < MAX_OBJECTS
        {
            found.insert(number, start);
        }
    }
    found
}

fn header_before(data: &[u8], keyword: usize) -> Option<(u32, usize)> {
    let mut at = keyword;
    let digits_back = |at: &mut usize| {
        let end = *at;
        while *at > 0 && data[*at - 1].is_ascii_digit() {
            *at -= 1;
        }
        (*at < end)
            .then(|| {
                std::str::from_utf8(&data[*at..end])
                    .ok()?
                    .parse::<u64>()
                    .ok()
            })
            .flatten()
    };
    let white_back = |at: &mut usize| {
        let end = *at;
        while *at > 0 && is_white(data[*at - 1]) {
            *at -= 1;
        }
        *at < end
    };
    white_back(&mut at).then_some(())?;
    digits_back(&mut at)?;
    white_back(&mut at).then_some(())?;
    let number = digits_back(&mut at)?;
    (at == 0 || is_white(data[at - 1])).then_some(())?;
    Some((u32::try_from(number).ok()?, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scan_finds_object_headers_and_skips_endobj() {
        let found = scan_objects(b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n12 0 obj 5 endobj");
        assert_eq!(found.get(&1), Some(&9));
        assert_eq!(found.get(&12), Some(&29));
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_reference_cycle_resolves_to_null() {
        let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
            2 0 obj 3 0 R endobj\n3 0 obj 2 0 R endobj\ntrailer << /Root 1 0 R >>";
        let file = File::open(pdf, "").unwrap();
        assert_eq!(file.load(2), Object::Ref(3, 0));
    }

    #[test]
    fn a_file_past_its_time_gives_nothing_until_the_next_work() {
        let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
            2 0 obj << /Kids [] >> endobj\ntrailer << /Root 1 0 R >>";
        let file = File::open(pdf, "").unwrap();
        file.deadline.set(Instant::now());
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert_eq!(file.load(2), Object::Null);
        assert!(matches!(
            decode(&Dict::new(), b"data", Some(&file)),
            Err(Error::Limit(_))
        ));
        file.restart_clock();
        assert!(file.load(2).dict().is_some());
        assert_eq!(decode(&Dict::new(), b"data", Some(&file)).unwrap(), b"data");
    }

    #[test]
    fn streams_without_an_end_are_cached_up_to_the_decoded_limit() {
        let mut pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
        for number in 10..310 {
            pdf.extend_from_slice(format!("{number} 0 obj<<>>stream\n").as_bytes());
        }
        pdf.resize(1 << 20, b' ');
        let file = File::open(&pdf, "").unwrap();
        for number in 10..310 {
            file.load(number);
        }
        let held: usize = file
            .cache
            .borrow()
            .values()
            .filter_map(Object::stream)
            .map(|stream| stream.data.len())
            .sum();
        assert!(held <= MAX_DECODED);
    }

    #[test]
    fn an_object_stream_is_read_once_even_when_it_is_broken() {
        let mut pdf = b"%PDF-1.5\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
            10 0 obj << /Type /ObjStm /N 2 /First 10 /Length 14 >> stream\n20 0 21 2  7 8 \nendstream endobj\n\
            11 0 obj << /Type /ObjStm /N 1 /First 4 /Filter /Nope /Length 4 >> stream\nnope\nendstream endobj\n"
            .to_vec();
        pdf.extend_from_slice(b"trailer << /Root 1 0 R >>");
        let file = File::open(&pdf, "").unwrap();
        assert_eq!(
            (file.load(20), file.load(21)),
            (Object::Int(7), Object::Int(8))
        );
        assert!(file.streams.borrow()[&11].is_none());
    }

    #[test]
    fn object_streams_stop_decoding_past_the_files_budget() {
        use std::io::Write;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&vec![0; 200 << 20]).unwrap();
        let bomb = encoder.finish().unwrap();
        let mut pdf = b"%PDF-1.5\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
        for number in 10..13 {
            pdf.extend_from_slice(
                format!("{number} 0 obj << /Type /ObjStm /N 0 /First 0 /Filter /FlateDecode /Length {} >> stream\n", bomb.len())
                    .as_bytes(),
            );
            pdf.extend_from_slice(&bomb);
            pdf.extend_from_slice(b"\nendstream endobj\n");
        }
        pdf.extend_from_slice(b"trailer << /Root 1 0 R >>");
        let file = File::open(&pdf, "").unwrap();
        let held: usize = (10..13)
            .filter_map(|number| file.object_stream(number))
            .map(|stream| stream.data.len())
            .sum();
        assert!(held <= MAX_DECODED_PER_FILE);
    }
}
