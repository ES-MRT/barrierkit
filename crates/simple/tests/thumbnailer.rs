//! `bk-thumbnailer` run as a file manager runs a `.thumbnailer` entry: its `Exec` with `%s`, `%i` and `%o` filled.

use std::process::Command;

const ENTRY: &str = include_str!("../data/bk-thumbnailer.thumbnailer");

fn exec(size: &str, input: &str, output: &str) -> Command {
    let line = ENTRY
        .lines()
        .find_map(|line| line.strip_prefix("Exec="))
        .unwrap();
    let mut words = line.split(' ').map(|word| {
        word.replace("%s", size)
            .replace("%i", input)
            .replace("%o", output)
    });
    assert_eq!(words.next().as_deref(), Some("bk-thumbnailer"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_bk-thumbnailer"));
    command.args(words);
    command
}

#[test]
fn the_exec_line_writes_a_png_of_the_first_page() {
    // The renderer runs only in bwrap's sandbox, which macOS and some containers lack; a run there proves nothing.
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let output = std::env::temp_dir().join(format!("bk-thumbnailer-{}.png", std::process::id()));
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/shapes.pdf");
    let status = exec("128", input, output.to_str().unwrap())
        .status()
        .unwrap();
    let png = std::fs::read(&output).unwrap();
    std::fs::remove_file(&output).unwrap();
    assert!(status.success());
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&png[16..24], &[0, 0, 0, 128, 0, 0, 0, 128]);
}

#[test]
fn the_exec_line_turns_a_picture_upright() {
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let output =
        std::env::temp_dir().join(format!("bk-thumbnailer-jpeg-{}.png", std::process::id()));
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/rotated.jpg");
    let status = exec("32", input, output.to_str().unwrap())
        .status()
        .unwrap();
    let png = std::fs::read(&output).unwrap();
    std::fs::remove_file(&output).unwrap();
    assert!(status.success());
    // A 64 × 32 JPEG whose EXIF turns it a quarter: 16 × 32 upright.
    assert_eq!(&png[16..24], &[0, 0, 0, 16, 0, 0, 0, 32]);
}

#[test]
fn the_exec_line_draws_a_text_file_on_a_page() {
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let output =
        std::env::temp_dir().join(format!("bk-thumbnailer-text-{}.png", std::process::id()));
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let status = exec("128", input, output.to_str().unwrap())
        .status()
        .unwrap();
    let png = std::fs::read(&output).unwrap();
    std::fs::remove_file(&output).unwrap();
    assert!(status.success());
    assert_eq!(&png[16..24], &[0, 0, 0, 96, 0, 0, 0, 128]);
}

#[test]
fn a_binary_file_no_renderer_reads_fails_without_output() {
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let output =
        std::env::temp_dir().join(format!("bk-thumbnailer-none-{}.png", std::process::id()));
    let status = exec(
        "128",
        concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/mime/system/magic"),
        output.to_str().unwrap(),
    )
    .status()
    .unwrap();
    assert!(!status.success());
    assert!(!output.exists());
}

#[test]
fn bad_arguments_print_the_usage() {
    let run = Command::new(env!("CARGO_BIN_EXE_bk-thumbnailer"))
        .arg("-x")
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run.stderr).contains("usage"));
}

#[cfg(feature = "metadata")]
#[test]
fn the_sandbox_reads_a_picture_s_metadata() {
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let program = std::path::Path::new(env!("CARGO_BIN_EXE_bk-thumbnailer"));
    let input = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/rotated.jpg"));
    let found = simple::metadata::read(program, input, "image/jpeg").unwrap();
    assert_eq!((found.width, found.height), (Some(32), Some(64)));
}

#[test]
fn the_exec_line_draws_an_svg_at_its_proportions() {
    if !simple::thumbnailing::sandbox::available() {
        return;
    }
    let dir = std::env::temp_dir();
    let input = dir.join(format!("bk-thumbnailer-{}.svg", std::process::id()));
    let output = dir.join(format!("bk-thumbnailer-svg-{}.png", std::process::id()));
    std::fs::write(
        &input,
        r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"/>"#,
    )
    .unwrap();
    let status = exec("64", input.to_str().unwrap(), output.to_str().unwrap())
        .status()
        .unwrap();
    let png = std::fs::read(&output).unwrap();
    std::fs::remove_file(&input).unwrap();
    std::fs::remove_file(&output).unwrap();
    assert!(status.success());
    assert_eq!(&png[16..24], &[0, 0, 0, 64, 0, 0, 0, 32]);
}
