//! The `.thumbnailer` entries of the data dirs, chosen by MIME type, and the text a text thumbnail draws
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use ctappearance::{desktop_entry, file_uri, xdg};

use crate::mime::Database;
use crate::thumbnailing::sandbox;

/// The first `lines` lines of `text`, each cut to `columns` characters, as a text thumbnail draws them; the first
/// `folded.0` lines lose their last `folded.1` columns, which the page's folded corner covers. A last line of figure
/// spaces as wide as `columns` keeps a centred block at the page's top left.
pub fn page_text(text: &str, lines: usize, columns: usize, folded: (usize, usize)) -> String {
    let mut page: Vec<String> = text
        .lines()
        .take(lines)
        .enumerate()
        .map(|(index, line)| {
            let room = match index < folded.0 {
                true => columns.saturating_sub(folded.1),
                false => columns,
            };
            line.replace('\t', "    ").chars().take(room).collect()
        })
        .collect();
    page.resize(lines, String::new());
    page.push("\u{2007}".repeat(columns));
    page.join("\n")
}

/// A `.thumbnailer` file's `[Thumbnailer Entry]`: the command and the MIME types it reads (Thumbnail Managing
/// Standard, "Thumbnailers").
pub struct Thumbnailer {
    pub try_exec: Option<String>,
    pub exec: Vec<String>,
    pub mime_types: Vec<String>,
}

impl Thumbnailer {
    pub fn parse(contents: &str) -> Option<Self> {
        let groups = xdg::key_file(contents);
        let entry = xdg::group(&groups, "Thumbnailer Entry")?;
        let exec = desktop_entry::split(&xdg::unescape(entry.get("Exec")?))?;
        (!exec.is_empty()).then(|| Self {
            try_exec: entry.get("TryExec").map(xdg::unescape),
            exec,
            mime_types: xdg::list(entry.get("MimeType").unwrap_or_default(), ';'),
        })
    }

    /// `Exec` with its codes filled: `%s` the size, `%u` the URI, `%i` the file, `%o` the PNG to write, `%%` a `%`.
    pub fn arguments(&self, size: u32, uri: &str, input: &Path, output: &Path) -> Vec<OsString> {
        self.exec
            .iter()
            .map(|arg| {
                let mut filled = OsString::new();
                let mut chars = arg.chars();
                while let Some(char) = chars.next() {
                    if char != '%' {
                        filled.push(char.encode_utf8(&mut [0; 4]));
                        continue;
                    }
                    match chars.next() {
                        Some('s') => filled.push(size.to_string()),
                        Some('u') => filled.push(uri),
                        Some('i') => filled.push(input),
                        Some('o') => filled.push(output),
                        Some('%') => filled.push("%"),
                        _ => {}
                    }
                }
                filled
            })
            .collect()
    }

    /// The PNG this entry writes for `file`, its longer side `size`, run in the sandbox; None when it fails.
    pub fn run(&self, file: &Path, size: u32) -> Option<Vec<u8>> {
        let program = sandbox::program_path(self.exec.first()?)?;
        let input = sandbox_input(file);
        let output = Path::new(sandbox::OUTPUT).join("thumbnail.png");
        let arguments = self.arguments(size, &file_uri(&input), &input, &output);
        sandbox::run(&program, arguments.get(1..)?, file, &input)?.read("thumbnail.png")
    }
}

// Some thumbnailers read the type from the extension; an odd one would run as code in an entry that starts a shell.
fn sandbox_input(file: &Path) -> PathBuf {
    let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"+-_".contains(byte);
    match file.extension() {
        Some(extension) if extension.as_encoded_bytes().iter().all(plain) => {
            Path::new(sandbox::INPUT).with_extension(extension)
        }
        _ => PathBuf::from(sandbox::INPUT),
    }
}

/// The entries of `thumbnailers/` in `$XDG_DATA_HOME` and `$XDG_DATA_DIRS` whose program is installed; a file
/// name in an earlier dir hides the same name in later ones. Without the kit's own, whose program starts the sandbox
/// itself and cannot do it inside one: the kit draws its types without it.
pub fn installed() -> Vec<Thumbnailer> {
    let mut names = HashSet::new();
    xdg::data_home()
        .into_iter()
        .chain(xdg::data_dirs())
        .filter_map(|dir| fs::read_dir(dir.join("thumbnailers")).ok())
        .flatten()
        .flatten()
        .filter(|file| names.insert(file.file_name()))
        .filter_map(|file| Thumbnailer::parse(&fs::read_to_string(file.path()).ok()?))
        .filter(|entry| {
            Path::new(&entry.exec[0])
                .file_name()
                .is_none_or(|name| name != "bk-thumbnailer")
        })
        .filter(|entry| {
            let program = entry.try_exec.as_ref().or(entry.exec.first());
            program.is_some_and(|program| sandbox::program_path(program).is_some())
        })
        .collect()
}

/// The entry for `mime`, else for its nearest parent that one reads (`application/x-php` falls to `text/plain`).
pub fn find<'a>(
    entries: &'a [Thumbnailer],
    database: &Database,
    mime: &str,
) -> Option<&'a Thumbnailer> {
    database.lineage(mime).iter().find_map(|ancestor| {
        entries.iter().find(|entry| {
            entry
                .mime_types
                .iter()
                .any(|read| database.unalias(read) == ancestor)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_its_lines_at_the_top_left() {
        let page = page_text("año\tuno\ndos dos dos\n", 3, 6, (1, 2));
        assert_eq!(
            page,
            "año \ndos do\n\n\u{2007}\u{2007}\u{2007}\u{2007}\u{2007}\u{2007}"
        );
    }

    #[test]
    fn only_a_plain_extension_of_the_file_reaches_the_command() {
        let input = |file: &str| sandbox_input(Path::new(file));
        assert_eq!(input("/home/a/Foto.JPG"), Path::new("/tmp/input.JPG"));
        assert_eq!(input("/home/a/notes"), Path::new("/tmp/input"));
        assert_eq!(input("/home/a/x.$(touch x)"), Path::new("/tmp/input"));
        assert_eq!(input("/home/a/x.png;id"), Path::new("/tmp/input"));
    }

    #[test]
    fn a_thumbnailer_entry_fills_its_field_codes() {
        let entry = Thumbnailer::parse(
            "[Thumbnailer Entry]\nTryExec=gdk-pixbuf-thumbnailer\n\
             Exec=gdk-pixbuf-thumbnailer -s %s --input=%i \"%u\" %o 100%%\nMimeType=image/png;image/jpeg;\n",
        )
        .unwrap();
        assert_eq!(entry.try_exec.as_deref(), Some("gdk-pixbuf-thumbnailer"));
        assert_eq!(entry.mime_types, ["image/png", "image/jpeg"]);
        let arguments = entry.arguments(
            256,
            "file:///a%20b.png",
            Path::new("/a b.png"),
            Path::new("/t/o.png"),
        );
        assert_eq!(
            arguments,
            [
                "gdk-pixbuf-thumbnailer",
                "-s",
                "256",
                "--input=/a b.png",
                "file:///a%20b.png",
                "/t/o.png",
                "100%"
            ]
        );
        assert!(Thumbnailer::parse("[Desktop Entry]\nExec=x %o\n").is_none());
        assert!(Thumbnailer::parse("[Thumbnailer Entry]\nExec=\n").is_none());
    }

    #[test]
    fn find_takes_the_type_then_its_nearest_parent_by_its_unaliased_name() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/mime");
        let database = Database::load(&[root.join("user"), root.join("system")]);
        let entry = |mime: &str| {
            Thumbnailer::parse(&format!(
                "[Thumbnailer Entry]\nExec={mime}\nMimeType={mime};\n"
            ))
            .unwrap()
        };
        let entries = [entry("text/x-alias"), entry("text/x-csrc")];
        let program =
            |mime: &str| find(&entries, &database, mime).map(|entry| entry.exec[0].as_str());
        assert_eq!(program("text/x-csrc"), Some("text/x-csrc"));
        assert_eq!(program("text/plain"), Some("text/x-alias"));
        assert_eq!(program("text/x-other"), Some("text/x-alias"));
        assert_eq!(program("image/png"), None);
    }
}
