//! A file's type as `UTType` gives it, the freedesktop way: shared-mime-info 0.21 by name (`globs2`) and content
//! (`magic`), its parents, icon names and localized comment
//! (<https://specifications.freedesktop.org/shared-mime-info/latest/>,
//! docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ctappearance::xdg;
use quick_xml::events::{BytesRef, BytesStart, Event};

// A magic file is input too: deeper rules would overflow the stack, a longer head read is no type's.
const MAX_INDENT: usize = 64;
const MAX_HEAD: usize = 1 << 20;

struct Glob {
    weight: u32,
    mime: String,
    pattern: Vec<char>,
    case_sensitive: bool,
    // 0 literal, 1 simple `*.ext`, 2 any other glob: the spec's matching order.
    rank: u8,
}

struct Rule {
    indent: u32,
    offset: usize,
    range: usize,
    value: Vec<u8>,
    mask: Option<Vec<u8>>,
}

struct Magic {
    priority: u32,
    mime: String,
    rules: Vec<Rule>,
}

// The globs by their literal text and by the `.ext` of `*.ext`, so a name looks up its few candidates instead of
// matching each of the database's ~1,500 globs; the other globs are matched one by one.
#[derive(Default)]
struct GlobIndex {
    literal: HashMap<String, Vec<usize>>,
    suffix: HashMap<String, Vec<usize>>,
    wild: Vec<usize>,
}

/// The `mime/` dirs of `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`, highest priority first, for [`Database::load`].
pub fn dirs() -> Vec<PathBuf> {
    xdg::data_home()
        .into_iter()
        .chain(xdg::data_dirs())
        .map(|dir| dir.join("mime"))
        .collect()
}

#[derive(Default)]
pub struct Database {
    globs: Vec<Glob>,
    glob_index: OnceLock<GlobIndex>,
    magic: Vec<Magic>,
    aliases: HashMap<String, String>,
    parents: HashMap<String, Vec<String>>,
    icons: HashMap<String, String>,
    generic_icons: HashMap<String, String>,
    /// The bytes magic needs from the start of a file.
    pub extent: usize,
}

impl Database {
    /// Reads the database of every `mime/` dir; `dirs` go highest priority first (`$XDG_DATA_HOME/mime`).
    pub fn load(dirs: &[PathBuf]) -> Self {
        let mut database = Self::default();
        for dir in dirs.iter().rev() {
            let read = |name: &str| fs::read(dir.join(name)).unwrap_or_default();
            let text = |name: &str| String::from_utf8_lossy(&read(name)).into_owned();
            database.add_globs2(&text("globs2"));
            database.add_magic(&read("magic"));
            database.add_pairs(&text("aliases"), ' ', Table::Aliases);
            database.add_pairs(&text("subclasses"), ' ', Table::Parents);
            database.add_pairs(&text("icons"), ':', Table::Icons);
            database.add_pairs(&text("generic-icons"), ':', Table::GenericIcons);
        }
        database
    }

    /// Adds a `globs2` file (`weight:type:pattern[:flags]`); a `__NOGLOBS__` line drops the type's earlier globs.
    fn add_globs2(&mut self, contents: &str) {
        self.glob_index = OnceLock::new();
        let mut start = self.globs.len();
        let mut seen = std::collections::HashSet::new();
        for line in contents.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split(':');
            let (Some(weight), Some(mime), Some(pattern)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            // update-mime-database writes a `cs` glob again without flags for older readers; the first line wins.
            if !seen.insert((mime, pattern)) {
                continue;
            }
            if pattern == "__NOGLOBS__" {
                let before = self.globs.len();
                let mut index = 0;
                self.globs.retain(|glob| {
                    index += 1;
                    index > start || glob.mime != mime
                });
                start -= before - self.globs.len();
                continue;
            }
            let case_sensitive = fields
                .next()
                .is_some_and(|flags| flags.split(',').any(|flag| flag == "cs"));
            let wild = |text: &str| text.contains(['*', '?', '[']);
            let rank = match pattern.strip_prefix("*.") {
                _ if !wild(pattern) => 0,
                Some(extension) if !wild(extension) => 1,
                _ => 2,
            };
            let pattern = if case_sensitive {
                pattern.to_owned()
            } else {
                pattern.to_lowercase()
            };
            self.globs.push(Glob {
                weight: weight.parse().unwrap_or(50),
                mime: mime.to_owned(),
                pattern: pattern.chars().collect(),
                case_sensitive,
                rank,
            });
        }
    }

    /// Adds a binary `magic` file (spec section "The magic files").
    fn add_magic(&mut self, data: &[u8]) {
        let Some(mut rest) = data.strip_prefix(b"MIME-Magic\0\n") else {
            return;
        };
        let start = self.magic.len();
        while !rest.is_empty() {
            let line_end = rest
                .iter()
                .position(|&byte| byte == b'\n')
                .map_or(rest.len(), |end| end + 1);
            if rest[0] == b'[' {
                let header = std::str::from_utf8(&rest[1..line_end]).ok();
                let header = header.and_then(|header| header.trim_end().strip_suffix(']'));
                if let Some((priority, mime)) = header.and_then(|header| header.split_once(':')) {
                    self.magic.push(Magic {
                        priority: priority.parse().unwrap_or(50),
                        mime: mime.to_owned(),
                        rules: Vec::new(),
                    });
                }
                rest = &rest[line_end..];
            } else if let Some((rule, after)) = rule(rest) {
                let (older, new) = self.magic.split_at_mut(start);
                match (rule, new.last_mut()) {
                    // `>0=__NOMAGIC__` deletes the type's rules from lower dirs.
                    (Some(rule), Some(magic))
                        if rule.indent == 0 && rule.offset == 0 && rule.value == b"__NOMAGIC__" =>
                    {
                        older
                            .iter_mut()
                            .filter(|old| old.mime == magic.mime)
                            .for_each(|old| old.rules.clear());
                    }
                    (Some(rule), Some(magic)) => {
                        self.extent = self.extent.max(
                            rule.offset
                                .saturating_add(rule.range - 1)
                                .saturating_add(rule.value.len()),
                        );
                        magic.rules.push(rule);
                    }
                    _ => {}
                }
                rest = after;
            } else {
                rest = &rest[line_end..];
            }
        }
        self.magic
            .sort_by_key(|magic| std::cmp::Reverse(magic.priority));
    }

    fn add_pairs(&mut self, contents: &str, separator: char, table: Table) {
        for (key, value) in contents
            .lines()
            .filter_map(|line| line.split_once(separator))
        {
            let (key, value) = (key.to_owned(), value.to_owned());
            match table {
                Table::Aliases => drop(self.aliases.insert(key, value)),
                Table::Parents => self.parents.entry(key).or_default().push(value),
                Table::Icons => drop(self.icons.insert(key, value)),
                Table::GenericIcons => drop(self.generic_icons.insert(key, value)),
            }
        }
    }

    /// The types the best globs give for a file name: literal, then `*.ext`, then other globs; highest weight, then longest pattern.
    pub fn by_name(&self, name: &str) -> Vec<&str> {
        let index = self.glob_index.get_or_init(|| self.index_globs());
        let lowered = name.to_lowercase();
        let mut candidates = index.wild.clone();
        for text in [name, lowered.as_str()] {
            candidates.extend(index.literal.get(text).into_iter().flatten());
            for (at, _) in text.match_indices('.') {
                candidates.extend(index.suffix.get(&text[at..]).into_iter().flatten());
            }
        }
        // In database order, as a walk over every glob would meet them: ties keep the same first type.
        candidates.sort_unstable();
        candidates.dedup();
        let exact: Vec<char> = name.chars().collect();
        let lower: Vec<char> = lowered.chars().collect();
        let mut best = None;
        let mut found: Vec<&str> = Vec::new();
        for glob in candidates.into_iter().map(|at| &self.globs[at]) {
            if !glob_match(
                &glob.pattern,
                if glob.case_sensitive { &exact } else { &lower },
            ) {
                continue;
            }
            // A case-sensitive glob is the more specific one when all else ties (`*.C` over `*.c`).
            let key = (
                std::cmp::Reverse(glob.rank),
                glob.weight,
                glob.pattern.len(),
                glob.case_sensitive,
            );
            if best.is_none_or(|best| key > best) {
                best = Some(key);
                found.clear();
            }
            if best == Some(key) && !found.contains(&glob.mime.as_str()) {
                found.push(&glob.mime);
            }
        }
        found
    }

    fn index_globs(&self) -> GlobIndex {
        let mut index = GlobIndex::default();
        for (at, glob) in self.globs.iter().enumerate() {
            let text: String = glob.pattern.iter().collect();
            match glob.rank {
                0 => index.literal.entry(text).or_default().push(at),
                1 => index
                    .suffix
                    .entry(text[1..].to_owned())
                    .or_default()
                    .push(at),
                _ => index.wild.push(at),
            }
        }
        index
    }

    /// The highest-priority magic type whose rules match `data`.
    fn by_data(&self, data: &[u8]) -> Option<&str> {
        self.magic
            .iter()
            .find(|magic| level(&magic.rules, data))
            .map(|magic| magic.mime.as_str())
    }

    /// The spec's checking order: one glob type wins; conflicting or no globs ask magic; then text or binary.
    pub fn guess(&self, name: &str, read: impl FnOnce(usize) -> Vec<u8>) -> String {
        let globs = self.by_name(name);
        if let [mime] = globs[..] {
            return mime.to_owned();
        }
        let data = read(self.extent.max(128));
        let text = data
            .iter()
            .take(128)
            .all(|&byte| (byte >= 0x20 && byte != 0x7f) || b"\t\n\r\x0c\x08\x1b".contains(&byte));
        // With no magic match, the text or binary default is the sniffed type.
        let sniffed = self.by_data(&data).unwrap_or(if text {
            "text/plain"
        } else {
            "application/octet-stream"
        });
        let chosen = globs.iter().find(|&&glob| self.is_a(glob, sniffed));
        chosen
            .or(globs.first())
            .copied()
            .unwrap_or(sniffed)
            .to_owned()
    }

    /// The type of `path`, following links: `inode/*` for what is no regular file, else [`Database::guess`] on its
    /// name and first bytes.
    pub fn of_path(&self, path: &Path) -> String {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        match fs::metadata(path).map(|metadata| metadata.file_type()) {
            Ok(kind) if kind.is_dir() => "inode/directory".to_owned(),
            Ok(kind) if kind.is_char_device() => "inode/chardevice".to_owned(),
            Ok(kind) if kind.is_block_device() => "inode/blockdevice".to_owned(),
            Ok(kind) if kind.is_fifo() => "inode/fifo".to_owned(),
            Ok(kind) if kind.is_socket() => "inode/socket".to_owned(),
            Ok(_) => self.guess(&name, |length| {
                let mut head = Vec::new();
                if let Ok(file) = fs::File::open(path) {
                    let _ = file
                        .take(length.min(MAX_HEAD) as u64)
                        .read_to_end(&mut head);
                }
                head
            }),
            Err(_) if path.is_symlink() => "inode/symlink".to_owned(),
            Err(_) => self.guess(&name, |_| Vec::new()),
        }
    }

    pub fn unalias<'a>(&'a self, mime: &'a str) -> &'a str {
        self.aliases.get(mime).map_or(mime, String::as_str)
    }

    /// `mime`, then its ancestors nearest first: `subclasses`, `text/plain` for text, `application/octet-stream` for streams.
    pub fn lineage(&self, mime: &str) -> Vec<String> {
        let mut types = vec![self.unalias(mime).to_owned()];
        let mut index = 0;
        while let Some(current) = types.get(index).cloned() {
            let mut parents = self.parents.get(&current).cloned().unwrap_or_default();
            if current.starts_with("text/") && current != "text/plain" {
                parents.push("text/plain".to_owned());
            }
            if !current.starts_with("inode/") && current != "application/octet-stream" {
                parents.push("application/octet-stream".to_owned());
            }
            for parent in parents {
                let parent = self.unalias(&parent).to_owned();
                if !types.contains(&parent) {
                    types.push(parent);
                }
            }
            index += 1;
        }
        // The implicit roots come last, after every declared ancestor.
        types.sort_by_key(|mime| match mime.as_str() {
            "text/plain" => 1,
            "application/octet-stream" => 2,
            _ => 0,
        });
        types
    }

    pub fn is_a(&self, mime: &str, ancestor: &str) -> bool {
        self.lineage(mime)
            .iter()
            .any(|mime| mime == self.unalias(ancestor))
    }

    /// The theme icon names for a type: its own (`icons`, or `text-plain`), then its generic one (`generic-icons`, or `text-x-generic`).
    pub fn icon_names(&self, mime: &str) -> [String; 2] {
        let mime = self.unalias(mime);
        let media = mime.split('/').next().unwrap_or_default();
        [
            self.icons
                .get(mime)
                .cloned()
                .unwrap_or_else(|| mime.replace('/', "-")),
            self.generic_icons
                .get(mime)
                .cloned()
                .unwrap_or_else(|| format!("{media}-x-generic")),
        ]
    }
}

enum Table {
    Aliases,
    Parents,
    Icons,
    GenericIcons,
}

/// One magic line: `[indent]>offset=` + u16 BE length + value, then `&mask`, `~word-size`, `+range-length`, `\n`;
/// no rule when an unknown character comes before the newline, as the spec asks, with the data after the line.
fn rule(data: &[u8]) -> Option<(Option<Rule>, &[u8])> {
    let (indent, data) = number(data).unwrap_or((0, data));
    if indent > MAX_INDENT {
        return None;
    }
    let (offset, data) = number(data.strip_prefix(b">")?)?;
    let data = data.strip_prefix(b"=")?;
    let length = usize::from(u16::from_be_bytes([*data.first()?, *data.get(1)?]));
    let mut value = data.get(2..2 + length)?.to_vec();
    let mut data = &data[2 + length..];
    let mut mask = None;
    if let Some(rest) = data.strip_prefix(b"&") {
        mask = Some(rest.get(..length)?.to_vec());
        data = &rest[length..];
    }
    let mut word = 1;
    if let Some(rest) = data.strip_prefix(b"~") {
        (word, data) = number(rest)?;
    }
    let mut range = 1;
    if let Some(rest) = data.strip_prefix(b"+") {
        (range, data) = number(rest)?;
    }
    let known = data.first() == Some(&b'\n');
    let data = &data[data.iter().position(|&byte| byte == b'\n')? + 1..];
    if !known {
        return Some((None, data));
    }
    if cfg!(target_endian = "little") && word > 1 && length % word == 0 {
        value.chunks_mut(word).for_each(<[u8]>::reverse);
        if let Some(mask) = &mut mask {
            mask.chunks_mut(word).for_each(<[u8]>::reverse);
        }
    }
    Some((
        Some(Rule {
            indent: indent as u32,
            offset,
            range: range.max(1),
            value,
            mask,
        }),
        data,
    ))
}

fn number(data: &[u8]) -> Option<(usize, &[u8])> {
    let digits = data.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let value = std::str::from_utf8(&data[..digits]).ok()?.parse().ok()?;
    Some((value, &data[digits..]))
}

/// A rule matches when its value is in its range and, if it has children (indent + 1), one of them matches.
fn level(rules: &[Rule], data: &[u8]) -> bool {
    let mut index = 0;
    while let Some(rule) = rules.get(index) {
        let end = rules[index + 1..]
            .iter()
            .position(|next| next.indent <= rule.indent)
            .map_or(rules.len(), |position| index + 1 + position);
        if matches(rule, data) && (end == index + 1 || level(&rules[index + 1..end], data)) {
            return true;
        }
        index = end;
    }
    false
}

fn matches(rule: &Rule, data: &[u8]) -> bool {
    let end = rule.offset.saturating_add(rule.range).min(data.len());
    (rule.offset..end).any(|start| {
        data.get(start..start.saturating_add(rule.value.len()))
            .is_some_and(|window| match &rule.mask {
                None => window == rule.value,
                Some(mask) => window
                    .iter()
                    .zip(mask)
                    .zip(&rule.value)
                    .all(|((byte, mask), value)| byte & mask == value & mask),
            })
    })
}

/// fnmatch without flags: `*`, `?` and `[...]` classes with ranges and `!`.
fn glob_match(pattern: &[char], name: &[char]) -> bool {
    let (mut at, mut read) = (0, 0);
    // After the last `*`, and where the name goes on when the `*` takes one more char.
    let mut star = None;
    while at < pattern.len() || read < name.len() {
        if pattern.get(at) == Some(&'*') {
            at += 1;
            star = Some((at, read + 1));
        } else if let Some(length) = name
            .get(read)
            .and_then(|char| matches_one(&pattern[at..], *char))
        {
            at += length;
            read += 1;
        } else if let Some((after, next)) = star.filter(|(_, next)| *next <= name.len()) {
            (at, read) = (after, next);
            star = Some((after, next + 1));
        } else {
            return false;
        }
    }
    true
}

// How much of `pattern` its first element takes, when that element is no `*` and matches `char`.
fn matches_one(pattern: &[char], char: char) -> Option<usize> {
    match pattern.first()? {
        '?' => Some(1),
        '[' if pattern.iter().skip(2).any(|&char| char == ']') => {
            let close = 2 + pattern[2..].iter().position(|&char| char == ']')?;
            let (negated, class) = match &pattern[1..close] {
                ['!', class @ ..] => (true, class),
                class => (false, class),
            };
            let mut hit = false;
            let mut index = 0;
            while index < class.len() {
                if class.get(index + 1) == Some(&'-') && index + 2 < class.len() {
                    hit |= (class[index]..=class[index + 2]).contains(&char);
                    index += 3;
                } else {
                    hit |= class[index] == char;
                    index += 1;
                }
            }
            (hit != negated).then_some(close + 1)
        }
        literal => (*literal == char).then_some(1),
    }
}

/// The `<comment>` of a `MEDIA/SUBTYPE.xml` file in the first of `languages` it has, else the untranslated one.
pub fn comment(xml: &str, languages: &[String]) -> Option<String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut depth = 0;
    let mut current: Option<(String, String)> = None;
    let mut comments: Vec<(String, String)> = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(element) => {
                depth += 1;
                if depth == 2 && element.local_name().as_ref() == b"comment" {
                    let language = attribute(&element, b"xml:lang").unwrap_or_default();
                    current = Some((language, String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, comment)) = &mut current {
                    comment.push_str(&text.decode().ok()?);
                }
            }
            Event::GeneralRef(reference) => {
                if let Some((_, comment)) = &mut current {
                    comment.push_str(&entity(&reference)?);
                }
            }
            Event::End(_) => {
                depth -= 1;
                comments.extend(current.take());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let find = |language: &str| {
        comments
            .iter()
            .find(|(lang, _)| lang == language)
            .map(|(_, text)| text.clone())
    };
    languages
        .iter()
        .flat_map(|language| xdg::locales(language))
        .find_map(|locale| find(&locale))
        .or_else(|| find(""))
}

pub(crate) fn attribute(element: &BytesStart, name: &[u8]) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.as_ref() == name)
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
        })
        .map(|value| value.into_owned())
}

// `&#233;`, `&#xE9;` or one of the five named entities.
pub(crate) fn entity(reference: &BytesRef) -> Option<String> {
    match reference.resolve_char_ref().ok()? {
        Some(char) => Some(char.to_string()),
        None => quick_xml::escape::unescape(&format!("&{};", reference.decode().ok()?))
            .ok()
            .map(|text| text.into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn magic_line(indent: &str, offset: usize, value: &[u8], tail: &[u8]) -> Vec<u8> {
        let mut line = format!("{indent}>{offset}=").into_bytes();
        line.extend((value.len() as u16).to_be_bytes());
        line.extend(value);
        line.extend(tail);
        line.push(b'\n');
        line
    }

    fn database() -> Database {
        let mut database = Database::default();
        database.add_globs2(
            "# comment\n50:text/x-csrc:*.c\n50:text/x-c++src:*.C:cs\n50:text/x-c++src:*.C\n50:application/x-core:core:cs\n50:application/x-core:core\n55:application/x-compressed-tar:*.tar.gz\n50:application/gzip:*.gz\n50:text/x-makefile:makefile\n50:text/x-makefile:*makefile*\n10:text/x-troff-man:*.[1-9]\n50:application/msword:*.doc\n50:text/x-doc:*.doc\n",
        );
        let mut magic = b"MIME-Magic\0\n[60:application/x-ole-storage]\n".to_vec();
        magic.extend(magic_line("", 0, b"\xd0\xcf\x11\xe0", b""));
        magic.extend(b"[50:image/png]\n");
        magic.extend(magic_line("", 0, b"\x89PNG", b"&\xff\xff\xff\xff"));
        magic.extend(b"[40:application/x-tagged]\n");
        magic.extend(magic_line("", 0, b"TAG", b"+4"));
        magic.extend(magic_line("1", 8, b"OK", b""));
        magic.extend(magic_line("", 0, b"ABC", b"!future"));
        magic.extend(b"[30:application/x-word]\n");
        magic.extend(magic_line("", 0, b"\x01\x02", b"~2"));
        database.add_magic(&magic);
        database.add_pairs(
            "application/msword application/x-ole-storage\n",
            ' ',
            Table::Parents,
        );
        database.add_pairs("application/x-gzip application/gzip\n", ' ', Table::Aliases);
        database
    }

    #[test]
    fn globs_rank_literal_then_extension_then_weight_and_length_with_case_rules() {
        let database = database();
        assert_eq!(database.by_name("main.c"), ["text/x-csrc"]);
        assert_eq!(database.by_name("MAIN.C"), ["text/x-c++src"]);
        assert_eq!(
            database.by_name("a.tar.gz"),
            ["application/x-compressed-tar"]
        );
        assert_eq!(database.by_name("Makefile"), ["text/x-makefile"]);
        assert_eq!(database.by_name("ls.1"), ["text/x-troff-man"]);
        assert_eq!(
            database.by_name("notes.doc"),
            ["application/msword", "text/x-doc"]
        );
        assert!(database.by_name("README").is_empty());
        assert_eq!(database.by_name("core"), ["application/x-core"]);
        assert!(database.by_name("CORE").is_empty());
    }

    #[test]
    fn globs_match_as_fnmatch_and_a_hostile_one_ends_at_once() {
        let matched = |pattern: &str, name: &str| {
            let chars = |text: &str| text.chars().collect::<Vec<_>>();
            glob_match(&chars(pattern), &chars(name))
        };
        assert!(matched("*", ""));
        assert!(matched("a*b*c", "a-b-b-c"));
        assert!(matched("[0-9]?.[!x]*", "7é.ab"));
        assert!(matched("*.anim[1-9j]", "a.anim2.animj"));
        assert!(!matched("a*b*c", "a-c-b"));
        assert!(!matched("[!x]", "x"));
        assert!(!matched("?", ""));
        assert!(!matched("a", "ab"));
        let started = std::time::Instant::now();
        assert!(!matched(&"*a".repeat(100), &"a".repeat(99)));
        assert!(!matched(&format!("{}b", "*a".repeat(40)), &"a".repeat(255)));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn magic_looks_no_further_than_the_data() {
        let rule = Rule {
            indent: 0,
            offset: 0,
            range: usize::MAX,
            value: b"x".to_vec(),
            mask: None,
        };
        assert!(!matches(&rule, b"abc"));
        assert!(matches(&rule, b"abx"));
    }

    #[test]
    fn noglobs_and_nomagic_drop_only_earlier_entries_of_their_type() {
        let mut database = database();
        database.add_globs2(
            "50:text/x-csrc:__NOGLOBS__\n50:text/x-doc:*.note\n50:text/x-csrc:*.cc\n0:text/x-doc:__NOGLOBS__\n",
        );
        let mut nomagic = b"MIME-Magic\0\n[0:application/x-tagged]\n".to_vec();
        nomagic.extend(magic_line("", 0, b"__NOMAGIC__", b""));
        database.add_magic(&nomagic);
        assert!(database.by_name("main.c").is_empty());
        assert_eq!(database.by_name("main.cc"), ["text/x-csrc"]);
        assert_eq!(database.by_name("a.note"), ["text/x-doc"]);
        assert_eq!(database.by_name("notes.doc"), ["application/msword"]);
        assert_eq!(database.by_data(b"..TAG...OK"), None);
        assert_eq!(database.by_data(b"\x89PNG"), Some("image/png"));
    }

    #[test]
    fn magic_reads_masks_ranges_children_word_size_and_priority() {
        let database = database();
        assert_eq!(database.by_data(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(
            database.by_data(b"..TAG...OK"),
            Some("application/x-tagged")
        );
        assert_eq!(database.by_data(b"..TAG...NO"), None);
        assert_eq!(
            database.by_data(b"ABC"),
            None,
            "a line with an unknown character is ignored"
        );
        let word = if cfg!(target_endian = "little") {
            b"\x02\x01"
        } else {
            b"\x01\x02"
        };
        assert_eq!(database.by_data(word), Some("application/x-word"));
        assert_eq!(database.extent, 10);
    }

    #[test]
    fn guess_follows_the_checking_order() {
        let database = database();
        assert_eq!(database.guess("photo.c", |_| unreachable!()), "text/x-csrc");
        assert_eq!(
            database.guess("notes.doc", |_| b"\xd0\xcf\x11\xe0".to_vec()),
            "application/msword"
        );
        assert_eq!(
            database.guess("notes.doc", |_| b"hello".to_vec()),
            "text/x-doc"
        );
        assert_eq!(
            database.guess("notes.doc", |_| b"\0\x01".to_vec()),
            "application/msword"
        );
        assert_eq!(
            database.guess("picture", |_| b"\x89PNG....".to_vec()),
            "image/png"
        );
        assert_eq!(
            database.guess("README", |_| b"hello\n".to_vec()),
            "text/plain"
        );
        assert_eq!(
            database.guess("blob", |_| b"\0\x01".to_vec()),
            "application/octet-stream"
        );
    }

    #[test]
    fn lineage_walks_subclasses_then_text_and_stream_roots_and_icons_follow_the_spec() {
        let database = database();
        assert_eq!(
            database.lineage("text/x-csrc"),
            ["text/x-csrc", "text/plain", "application/octet-stream"]
        );
        assert_eq!(
            database.lineage("application/msword"),
            [
                "application/msword",
                "application/x-ole-storage",
                "application/octet-stream"
            ]
        );
        assert_eq!(database.lineage("inode/directory"), ["inode/directory"]);
        assert_eq!(database.unalias("application/x-gzip"), "application/gzip");
        assert_eq!(
            database.icon_names("text/x-csrc"),
            ["text-x-csrc", "text-x-generic"]
        );
    }

    fn fixture_dirs() -> [PathBuf; 2] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/mime");
        [root.join("user"), root.join("system")]
    }

    #[test]
    fn load_reads_every_file_of_each_dir_and_the_first_dir_wins() {
        let database = Database::load(&fixture_dirs());
        assert_eq!(database.by_name("a.txt"), ["text/plain"]);
        assert!(database.by_name("a.old").is_empty());
        assert_eq!(database.by_data(b"\x89PNG"), Some("image/png"));
        assert_eq!(
            database.lineage("text/x-csrc")[..2],
            ["text/x-csrc", "text/plain"]
        );
        assert_eq!(
            database.icon_names("text/x-alias"),
            ["user-text", "text-x-generic"]
        );
        assert_eq!(database.icon_names("text/x-csrc")[1], "text-x-script");
    }

    #[test]
    fn of_path_reads_the_kind_then_the_name_then_the_content() {
        let database = Database::load(&fixture_dirs());
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        assert_eq!(database.of_path(&fixtures), "inode/directory");
        assert_eq!(
            database.of_path(&fixtures.join("shapes.pdf")),
            "application/pdf"
        );
        assert_eq!(
            database.of_path(&fixtures.join("mime/system/magic")),
            "application/octet-stream"
        );
        assert_eq!(database.of_path(&fixtures.join("none.txt")), "text/plain");
    }

    #[test]
    fn comment_picks_the_language_then_its_base_then_the_default() {
        let xml = r#"<?xml version="1.0"?><mime-type xmlns="http://www.freedesktop.org/standards/shared-mime-info" type="image/png"><comment>PNG image</comment><comment xml:lang="es">imagen PNG &amp; más</comment><glob pattern="*.png"/></mime-type>"#;
        assert_eq!(
            comment(xml, &["es-MX".to_owned()]).as_deref(),
            Some("imagen PNG & más")
        );
        assert_eq!(
            comment(xml, &["de".to_owned()]).as_deref(),
            Some("PNG image")
        );
        let xml = std::fs::read_to_string(fixture_dirs()[1].join("image/png.xml")).unwrap();
        assert_eq!(
            comment(&xml, &["es".to_owned()]).as_deref(),
            Some("imagen PNG & más")
        );
    }
}
