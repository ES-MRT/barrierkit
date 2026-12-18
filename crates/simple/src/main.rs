//! `bk-thumbnailer -s SIZE INPUT OUTPUT`: the `.thumbnailer` protocol of the Thumbnail Managing Standard, writing
//! a PNG of INPUT, a PDF's first page or a picture, its longer side SIZE pixels, to OUTPUT. The file is read only in
//! the sandbox, by this program run again with `RENDER_PDF` or `RENDER_IMAGE`.

use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use simple::thumbnailing::sandbox;

const USAGE: &str = "usage: bk-thumbnailer -s SIZE INPUT OUTPUT";

fn main() -> ExitCode {
    // File managers pass paths as bytes, which need not be UTF-8.
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let render = match arguments.first().and_then(|first| first.to_str()) {
        Some(sandbox::RENDER_PDF) => Some(sandbox::render_pdf as fn(&[String]) -> i32),
        Some(sandbox::RENDER_IMAGE) => Some(sandbox::render_image as fn(&[String]) -> i32),
        #[cfg(feature = "metadata")]
        Some(simple::metadata::READ_METADATA) => {
            Some(simple::metadata::read_in_sandbox as fn(&[String]) -> i32)
        }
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
            match is_pdf(input) {
                true => sandbox::render_pdf_page(&program, input, 0, size).map(|(png, _)| png),
                false => sandbox::render_image_file(&program, input, size),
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

// A PDF's header may follow up to 1024 bytes of junk (PDF 2.0, 7.5.2); anything else goes to the picture decoders.
fn is_pdf(input: &Path) -> bool {
    let mut head = Vec::new();
    File::open(input).is_ok_and(|file| file.take(1024).read_to_end(&mut head).is_ok())
        && head.windows(5).any(|window| window == b"%PDF-")
}
