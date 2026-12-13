//! `bk-thumbnailer -s SIZE INPUT OUTPUT`: the `.thumbnailer` protocol of the Thumbnail Managing Standard, writing
//! a PNG of INPUT's first page, its longer side SIZE pixels, to OUTPUT.

use std::process::ExitCode;

const USAGE: &str = "usage: bk-thumbnailer -s SIZE INPUT OUTPUT";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [flag, size, input, output] = &arguments[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(size) = (flag == "-s").then(|| size.parse::<u32>().ok()).flatten() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let made = std::fs::read(input)
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            simple::thumbnailing::thumbnail(&bytes, size).map_err(|error| error.to_string())
        })
        .and_then(|png| std::fs::write(output, png).map_err(|error| error.to_string()));
    match made {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bk-thumbnailer: {input}: {error}");
            ExitCode::FAILURE
        }
    }
}
