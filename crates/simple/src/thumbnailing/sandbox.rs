//! Runs a thumbnailer on an untrusted file in bubblewrap, with no network and no home: it sees the system dirs, the
//! file read-only and a private dir it writes to (docs/barrierkit/15-backdrops-and-media.md#thumbnails). Without a
//! working `bwrap` nothing runs.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::pdf::Document;
use crate::pdf::limits::{MAX_FILE, MAX_SIDE};
use crate::thumbnailing::{image, page};

/// The hidden subcommand that renders a PDF page in the sandbox, so a hostile file cannot reach the app:
/// `PROGRAM --render-pdf FILE PAGE PIXELS OUT` writes the page's PNG to OUT and prints the page count.
pub const RENDER_PDF: &str = "--render-pdf";
/// The hidden subcommand that draws a thumbnail of a [`Kind`] in the sandbox: `PROGRAM --render FILE KIND PIXELS OUT`.
pub const RENDER: &str = "--render";
// A text page draws a file's first lines; more is never read.
const TEXT_HEAD: u64 = 4096;

/// What [`render_file`] draws: a picture Skia decodes, an SVG, or a text file's first lines on a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Picture,
    Svg,
    Text,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Svg => "svg",
            Self::Text => "text",
        }
    }
}
/// Where the sandbox binds the file it reads, by its extension, since some thumbnailers read the type from it.
pub const INPUT: &str = "/tmp/input";
/// The sandbox's writable dir: what a run writes there is read back with `Output::read`.
pub const OUTPUT: &str = "/tmp/out";
// A child that hangs is killed, so the queue moves on.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(30);
// A hostile file that asks for gigabytes fails in the child, not in the app's memory.
const MEMORY: libc::rlim_t = 1 << 30;
pub(crate) const MAX_OUTPUT: u64 = 64 << 20;
const WORK_DIR: &str = "bk-sandbox-";
const ABANDONED: Duration = Duration::from_hours(24);
const SYSTEM_DIRS: [&str; 7] = [
    "/usr",
    "/etc",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/nix/store",
];

// The probe runs `true` in the same sandbox, so a bwrap that cannot build it marks no file as failed.
static BWRAP: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let bwrap = program_path("bwrap")?;
    if let Some(cache) = ctappearance::xdg::cache_home() {
        remove_abandoned(&cache);
    }
    let probe = program_path("true")?;
    sandbox(&bwrap, &probe)
        .arg("--")
        .arg(&probe)
        .status()
        .ok()?
        .success()
        .then_some(bwrap)
});

pub fn available() -> bool {
    BWRAP.is_some()
}

/// What a run wrote in its private dir, which is deleted with it.
pub struct Output(PathBuf);

impl Output {
    /// A file the run wrote under `OUTPUT`; `stdout` holds its standard output.
    // The run is not trusted: a FIFO would block the caller, a symlink would hand it another file, a sparse file fill memory.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.0.join(name))
            .ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(MAX_OUTPUT + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= MAX_OUTPUT).then_some(bytes)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs `program` with `arguments` in the sandbox on `file`, bound read-only at `input`; None unless it exits
/// successfully within the timeout.
pub fn run(
    program: &Path,
    arguments: &[impl AsRef<OsStr>],
    file: &Path,
    input: &Path,
) -> Option<Output> {
    let bwrap = BWRAP.as_ref()?;
    let output = Output(work_dir()?);
    let stdout = fs::File::create(output.0.join("stdout")).ok()?;
    let mut child = sandbox(bwrap, program)
        .arg("--ro-bind")
        .args([file, input])
        .arg("--bind")
        .args([&output.0, Path::new(OUTPUT)])
        .arg("--")
        .arg(program)
        .args(arguments)
        .stdout(stdout)
        .spawn()
        .ok()?;
    finished(&mut child).then_some(output)
}

/// A run whose standard output streams to the caller, as a player's frames; it is killed when this drops.
pub struct Stream {
    child: Child,
    _output: Output,
}

impl Stream {
    pub fn stdout(&mut self) -> Option<&mut ChildStdout> {
        self.child.stdout.as_mut()
    }

    /// The run's standard input and output, to hand to other threads; the run still ends when the `Stream` drops.
    pub fn pipes(&mut self) -> (Option<ChildStdin>, Option<ChildStdout>) {
        (self.child.stdin.take(), self.child.stdout.take())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `program` with `arguments` in the sandbox on `file`, bound read-only at `input`, its standard input and
/// output piped to the caller. No timeout: the run lasts while the caller reads, and ends when the `Stream` drops.
pub fn spawn(
    program: &Path,
    arguments: &[impl AsRef<OsStr>],
    file: &Path,
    input: &Path,
) -> Option<Stream> {
    let bwrap = BWRAP.as_ref()?;
    let output = Output(work_dir()?);
    let child = sandbox(bwrap, program)
        .arg("--ro-bind")
        .args([file, input])
        .arg("--bind")
        .args([&output.0, Path::new(OUTPUT)])
        .arg("--")
        .arg(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    Some(Stream {
        child,
        _output: output,
    })
}

/// Page `index` (from 0) of the PDF at `file`, its longer side `pixels`, and the page count, rendered by `program`
/// (which calls `render_pdf` for `RENDER_PDF`) in the sandbox.
pub fn render_pdf_page(
    program: &Path,
    file: &Path,
    index: u32,
    pixels: u32,
) -> Option<(Vec<u8>, u32)> {
    let input = Path::new(INPUT).with_extension("pdf");
    let png = Path::new(OUTPUT).join("page.png");
    let arguments = [
        RENDER_PDF.as_ref(),
        input.as_os_str(),
        OsStr::new(&index.to_string()),
        OsStr::new(&pixels.to_string()),
        png.as_os_str(),
    ]
    .map(OsStr::to_owned);
    let output = run(program, &arguments, file, &input)?;
    let pages = String::from_utf8(output.read("stdout")?)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some((output.read("page.png")?, pages))
}

/// The sandboxed side of `RENDER_PDF`, given the arguments after it: its exit code.
pub fn render_pdf(arguments: &[String]) -> i32 {
    let [input, index, pixels, output] = arguments else {
        return 2;
    };
    limit_memory();
    let (Ok(index), Ok(pixels)) = (index.parse::<usize>(), pixels.parse::<u32>()) else {
        return 2;
    };
    let rendered = read_pdf(input).and_then(|bytes| {
        let document = Document::new(&bytes).ok()?;
        let png = document.page(index)?.thumbnail(pixels).ok()?;
        fs::write(output, png).ok()?;
        Some(document.page_count())
    });
    match rendered {
        Some(pages) => {
            println!("{pages}");
            0
        }
        None => 1,
    }
}

/// The thumbnail of the `kind` file at `file`, its longer side `pixels`, drawn by `program` (which calls `render`
/// for `RENDER`) in the sandbox.
pub fn render_file(program: &Path, file: &Path, kind: Kind, pixels: u32) -> Option<Vec<u8>> {
    let input = Path::new(INPUT);
    let png = Path::new(OUTPUT).join("thumbnail.png");
    let pixels = pixels.to_string();
    let arguments = [
        RENDER.as_ref(),
        input.as_os_str(),
        OsStr::new(kind.name()),
        OsStr::new(&pixels),
        png.as_os_str(),
    ];
    run(program, &arguments, file, input)?.read("thumbnail.png")
}

/// The sandboxed side of `RENDER`, given the arguments after it: its exit code.
pub fn render(arguments: &[String]) -> i32 {
    let [input, kind, pixels, output] = arguments else {
        return 2;
    };
    limit_memory();
    let Ok(pixels) = pixels.parse::<u32>().map(|pixels| pixels.min(MAX_SIDE)) else {
        return 2;
    };
    let made = match kind.as_str() {
        "picture" => read_pdf(input).and_then(|bytes| image::thumbnail(&bytes, pixels)),
        "svg" => read_pdf(input).and_then(|bytes| image::svg(&bytes, pixels)),
        "text" => read_head(input).and_then(|bytes| page::text_page(&bytes, pixels)),
        _ => return 2,
    };
    match made.and_then(|png| fs::write(output, png).ok()) {
        Some(()) => 0,
        None => 1,
    }
}

fn read_head(input: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(input)
        .ok()?
        .take(TEXT_HEAD)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// Caps the sandboxed side's address space at 1 GiB.
pub(crate) fn limit_memory() {
    let limit = libc::rlimit {
        rlim_cur: MEMORY,
        rlim_max: MEMORY,
    };
    // macOS refuses a cap below the address space it already maps, so there only the timeout bounds the child.
    // SAFETY: `limit` is a valid rlimit that outlives the call.
    let _ = unsafe { libc::setrlimit(libc::RLIMIT_AS, &limit) };
}

// File::open refuses a file over MAX_FILE only after it is read; a 20 GB .pdf must not be read whole first.
pub(crate) fn read_pdf(input: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(input)
        .ok()?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_FILE).then_some(bytes)
}

fn sandbox(bwrap: &Path, program: &Path) -> Command {
    let mut command = Command::new(bwrap);
    command.args(
        SYSTEM_DIRS
            .iter()
            .flat_map(|dir| ["--ro-bind-try", dir, dir]),
    );
    command.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
    // A program outside them, as a Nix profile link, is bound at its own path, not resolved: a link into a
    // multi-call binary runs by its name. After `/tmp`, whose tmpfs would hide one built there.
    if !SYSTEM_DIRS.iter().any(|dir| program.starts_with(dir)) {
        command.arg("--ro-bind").args([program, program]);
    }
    // Only PATH passes in: the app's environment may hold secrets, and a nix shell's LD_LIBRARY_PATH breaks loaders.
    command
        .args(["--clearenv", "--setenv", "PATH"])
        .arg(env::var_os("PATH").unwrap_or_default())
        .args(["--unshare-all", "--die-with-parent", "--new-session"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Fontconfig's file names the fonts that draw a PDF's text when it embeds none.
    if let Some(fonts) = env::var_os("FONTCONFIG_FILE") {
        command.args(["--setenv", "FONTCONFIG_FILE"]).arg(fonts);
    }
    command
}

// A private dir per run in the user's own cache, not the shared /tmp, where another user could make the dir first
// and read or swap what it holds.
fn work_dir() -> Option<PathBuf> {
    static RUNS: AtomicU64 = AtomicU64::new(0);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work =
        ctappearance::xdg::cache_home()?.join(format!("{WORK_DIR}{}-{run}", std::process::id()));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&work)
        .ok()?;
    Some(work)
}

// The work dirs of apps that were killed or crashed, whose `Output` never dropped. A process in another PID namespace
// is not seen in `/proc`, so a new dir stays.
fn remove_abandoned(cache: &Path) {
    let abandoned = |entry: &fs::DirEntry| {
        let name = entry.file_name();
        let Some((process, _)) = name
            .to_str()
            .and_then(|name| name.strip_prefix(WORK_DIR)?.split_once('-'))
        else {
            return false;
        };
        let modified = entry.metadata().and_then(|metadata| metadata.modified());
        !Path::new("/proc").join(process).exists()
            && modified.is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > ABANDONED))
    };
    for entry in fs::read_dir(cache).into_iter().flatten().flatten() {
        if abandoned(&entry) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether `child` exits successfully within the timeout; past it the child is killed.
pub fn finished(child: &mut Child) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    let mut pause = Duration::from_millis(1);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Where `program` runs from: itself when it holds a `/`, else the first executable of that name in `PATH`.
pub fn program_path(program: &str) -> Option<PathBuf> {
    let executable = |path: &Path| {
        path.metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return executable(Path::new(program)).then(|| PathBuf::from(program));
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|path| executable(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_work_dirs_are_abandoned() {
        let cache = env::temp_dir().join(format!("bk-abandoned-{}", std::process::id()));
        // Past the highest process id Linux gives.
        let [old, new, other] = [
            "bk-sandbox-99999999-0",
            "bk-sandbox-99999999-1",
            "other-99999999-0",
        ]
        .map(|name| cache.join(name));
        for dir in [&old, &new, &other] {
            fs::create_dir_all(dir).unwrap();
        }
        let long_ago = std::time::SystemTime::now() - 2 * ABANDONED;
        for dir in [&old, &other] {
            fs::File::open(dir).unwrap().set_modified(long_ago).unwrap();
        }
        remove_abandoned(&cache);
        assert_eq!(
            [&old, &new, &other].map(|dir| dir.exists()),
            [false, true, true]
        );
        fs::remove_dir_all(cache).unwrap();
    }

    #[test]
    fn output_reads_only_regular_files_it_holds() {
        let dir = env::temp_dir().join(format!("bk-output-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("page.png"), b"png").unwrap();
        std::os::unix::fs::symlink(dir.join("page.png"), dir.join("link.png")).unwrap();
        let fifo =
            std::ffi::CString::new(dir.join("fifo.png").into_os_string().into_encoded_bytes())
                .unwrap();
        // SAFETY: `fifo` is a NUL-terminated path that outlives the call.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        let output = Output(dir);
        assert_eq!(output.read("page.png").as_deref(), Some(&b"png"[..]));
        assert_eq!(output.read("link.png"), None);
        assert_eq!(output.read("fifo.png"), None);
    }
}
