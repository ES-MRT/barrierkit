//! `bk-thumbnailer -s SIZE INPUT OUTPUT`: the `.thumbnailer` protocol of the Thumbnail Managing Standard, writing
//! a PNG of INPUT, a PDF's first page, a picture, an SVG or a text file's first lines, its longer side SIZE pixels,
//! to OUTPUT. The file is read only in the sandbox, by this program run again with `RENDER_PDF` or `RENDER`.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;

use simple::text;
use simple::thumbnailing::sandbox::{self, Kind};

const USAGE: &str = "usage: bk-thumbnailer -s SIZE INPUT OUTPUT";

fn main() -> ExitCode {
    // File managers pass paths as bytes, which need not be UTF-8.
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let render = match arguments.first().and_then(|first| first.to_str()) {
        Some(sandbox::RENDER_PDF) => Some(sandbox::render_pdf as fn(&[String]) -> i32),
        Some(sandbox::RENDER) => Some(sandbox::render as fn(&[String]) -> i32),
        _ => None,
    };
    if let Some(render) = render {
        let Some(arguments) = arguments[1..]
            .iter()
            .map(|argument| argument.to_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
        else {
            return ExitCode::from(2);
        };
        return ExitCode::from(render(&arguments) as u8);
    }
    let [flag, size, input, output] = &arguments[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(size) = (flag == "-s")
        .then(|| size.to_str()?.parse::<u32>().ok())
        .flatten()
    else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let made = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|program| {
            let input = Path::new(input);
            let head = head(input).map_err(|error| error.to_string())?;
            let svg = String::from_utf8_lossy(&head);
            let page = head
                .windows(5)
                .any(|window| window == b"%PDF-")
                .then(|| sandbox::render_pdf_page(&program, input, 0, size))
                .flatten();
            if let Some((png, _)) = page {
                Some(png)
            } else if head.starts_with(b"%PDF-") {
                None
            } else if svg
                .trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with('<')
                && svg.contains("<svg")
            {
                sandbox::render_file(&program, input, Kind::Svg, size)
            } else if !text::decode(&head).is_empty() {
                sandbox::render_file(&program, input, Kind::Text, size)
            } else {
                sandbox::render_file(&program, input, Kind::Picture, size)
            }
            .ok_or_else(|| "no thumbnail in the sandbox".to_owned())
        })
        .and_then(|png| std::fs::write(output, png).map_err(|error| error.to_string()));
    match made {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bk-thumbnailer: {}: {error}", Path::new(input).display());
            ExitCode::FAILURE
        }
    }
}

// A PDF's header may follow up to 1024 bytes of junk (PDF 2.0, 7.5.2), though a note may also just name it, and an SVG
// names its root in its first KiB; a head with no NUL is text, anything else goes to the picture decoders.
fn head(input: &Path) -> io::Result<Vec<u8>> {
    // Opening a FIFO waits for its writer for ever.
    if !input.metadata()?.is_file() {
        return Err(io::Error::other("not a file"));
    }
    let mut head = Vec::new();
    File::open(input)?.take(1024).read_to_end(&mut head)?;
    Ok(head)
}
