//! `bk-thumbnailer -s SIZE INPUT OUTPUT`: the `.thumbnailer` protocol of the Thumbnail Managing Standard, writing
//! a PNG of INPUT's first page, its longer side SIZE pixels, to OUTPUT. The PDF is read only in the sandbox, by this
//! program run again with `RENDER_PDF`.

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use simple::thumbnailing::sandbox;

const USAGE: &str = "usage: bk-thumbnailer -s SIZE INPUT OUTPUT";

fn main() -> ExitCode {
    // File managers pass paths as bytes, which need not be UTF-8.
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if arguments
        .first()
        .is_some_and(|first| first == sandbox::RENDER_PDF)
    {
        let Some(arguments) = arguments[1..]
            .iter()
            .map(|argument| argument.to_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
        else {
            return ExitCode::from(2);
        };
        return ExitCode::from(sandbox::render_pdf(&arguments) as u8);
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
            sandbox::render_pdf_page(&program, Path::new(input), 0, size)
                .ok_or_else(|| "no thumbnail in the sandbox".to_owned())
        })
        .and_then(|(png, _)| std::fs::write(output, png).map_err(|error| error.to_string()));
    match made {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bk-thumbnailer: {}: {error}", Path::new(input).display());
            ExitCode::FAILURE
        }
    }
}
