use std::collections::HashSet;
use std::ffi::CString;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use futures_channel::oneshot;
use spellbook::Dictionary;

use crate::spelling::{dictionary_name, personal_words};

const FILE_POLL: Duration = Duration::from_secs(1);

static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();
// Dropped all together once the dictionary is read, which ends the wait of each.
static WAITING: Mutex<Vec<oneshot::Sender<()>>> = Mutex::new(Vec::new());
static PERSONAL: LazyLock<Mutex<Personal>> = LazyLock::new(Mutex::default);

#[derive(Default)]
struct Personal {
    path: Option<PathBuf>,
    words: HashSet<String>,
    pending: Vec<String>,
    stamp: Option<SystemTime>,
    looked: Option<Instant>,
    unreadable: bool,
}

impl Personal {
    fn open(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.refresh();
        self.save();
    }

    // Every render asks for the dictionary; the list changes only by hand or from another app, so a look a second.
    fn refresh(&mut self) {
        let Some(path) = &self.path else { return };
        if self
            .looked
            .is_some_and(|looked| looked.elapsed() < FILE_POLL)
        {
            return;
        }
        self.looked = Some(Instant::now());
        let stamp = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok();
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => {
                // The file is left untouched: appending to it could bury what is unreadable.
                tracing::warn!(%error, path = %path.display(), "BarrierKit: could not read the personal dictionary");
                self.unreadable = true;
                return;
            }
        };
        self.words = personal_words(&text);
        self.unreadable = false;
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        if self.unreadable || self.pending.is_empty() {
            return;
        }
        let glued =
            std::fs::read(path).is_ok_and(|bytes| bytes.last().is_some_and(|&last| last != b'\n'));
        let saved = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
            })
            .and_then(|mut file| {
                if glued {
                    writeln!(file)?;
                }
                self.pending
                    .iter()
                    .try_for_each(|word| writeln!(file, "{word}"))
            });
        match saved {
            Ok(()) => self.pending.clear(),
            Err(error) => tracing::warn!(%error, "BarrierKit: could not save the learned word"),
        }
    }
}

fn personal() -> MutexGuard<'static, Personal> {
    crate::lock(&PERSONAL)
}

fn dictionary() -> Option<&'static Dictionary> {
    // The tests take one small dictionary at once: they neither need the user's nor write in the list of learned words.
    if cfg!(test) {
        return DICTIONARY
            .get_or_init(|| Dictionary::new("SET UTF-8", "1\nword").ok())
            .as_ref();
    }
    personal().refresh();
    static LOAD: Once = Once::new();
    LOAD.call_once(|| {
        std::thread::spawn(|| {
            let _ = DICTIONARY.set(load());
            crate::lock(&WAITING).clear();
        });
    });
    DICTIONARY.get()?.as_ref()
}

fn load() -> Option<Dictionary> {
    let dirs = dictionary_dirs();
    let names: Vec<(PathBuf, String)> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".dic")?.to_owned();
            Some((path.with_extension(""), name))
        })
        .collect();
    let listed: Vec<String> = names.iter().map(|(_, name)| name.clone()).collect();
    let chosen = crate::i18n::languages()
        .iter()
        .find_map(|tag| dictionary_name(&listed, tag))?;
    let (base, _) = names.iter().find(|(_, name)| *name == chosen)?;
    if let Some(path) = personal_list(&chosen) {
        personal().open(path);
    }
    match read(base) {
        Ok(dictionary) => Some(dictionary),
        Err(error) => {
            tracing::warn!(%error, dictionary = %chosen, "BarrierKit: could not read the dictionary");
            None
        }
    }
}

fn read(base: &Path) -> io::Result<Dictionary> {
    let aff = std::fs::read(base.with_extension("aff"))?;
    let dic = std::fs::read(base.with_extension("dic"))?;
    let charset = charset(&aff);
    Dictionary::new(&decoded(aff, &charset)?, &decoded(dic, &charset)?)
        .map_err(|error| io::Error::other(error.to_string()))
}

/// The encoding of both files, which the `SET` line of the `.aff` names (hunspell(5)); Hunspell's own without one.
fn charset(aff: &[u8]) -> String {
    aff.split(|byte| *byte == b'\n')
        .find_map(|line| std::str::from_utf8(line).ok()?.trim().strip_prefix("SET "))
        .map_or("ISO8859-1", |name| {
            name.trim().trim_start_matches("microsoft-")
        })
        .to_owned()
}

fn decoded(bytes: Vec<u8>, charset: &str) -> io::Result<String> {
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return Ok(text),
        Err(error) => error.into_bytes(),
    };
    let charset = CString::new(charset)?;
    // SAFETY: both names end in NUL and outlive the call.
    let converter = unsafe { libc::iconv_open(c"UTF-8".as_ptr(), charset.as_ptr()) };
    if converter.addr() == usize::MAX {
        return Err(io::Error::last_os_error());
    }
    // A byte of an 8-bit charset takes at most three in UTF-8.
    let mut text = vec![0; bytes.len() * 3];
    let (mut from, mut unread) = (bytes.as_ptr().cast_mut().cast(), bytes.len());
    let (mut to, mut free) = (text.as_mut_ptr().cast(), text.len());
    // SAFETY: each pointer goes with the length of its buffer, and iconv writes only in the second.
    let converted = unsafe { libc::iconv(converter, &mut from, &mut unread, &mut to, &mut free) };
    let error = io::Error::last_os_error();
    // SAFETY: iconv_open gave this converter and nothing uses it later.
    unsafe { libc::iconv_close(converter) };
    if converted == usize::MAX {
        return Err(error);
    }
    text.truncate(text.len() - free);
    String::from_utf8(text).map_err(io::Error::other)
}

// Hunspell's search path: DICPATH first, then the hunspell and myspell data dirs (hunspell(1)).
fn dictionary_dirs() -> Vec<PathBuf> {
    let paths = |name: &str| {
        std::env::var_os(name)
            .map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut dirs = paths("DICPATH");
    for base in ctappearance::xdg::data_home()
        .into_iter()
        .chain(ctappearance::xdg::data_dirs())
    {
        dirs.push(base.join("hunspell"));
        dirs.push(base.join("myspell"));
    }
    dirs
}

// Enchant's per-user word list, shared with GTK and GNOME apps (enchant(5)).
fn personal_list(name: &str) -> Option<PathBuf> {
    Some(
        ctappearance::xdg::config_home()?
            .join("enchant")
            .join(format!("{name}.dic")),
    )
}

pub(crate) fn ready() -> bool {
    dictionary().is_some()
}

/// Ends when the dictionary is in memory or there is none for the language; [`ready`] starts to read it.
pub(crate) async fn loaded() {
    let (sender, read) = oneshot::channel::<()>();
    {
        let mut waiting = crate::lock(&WAITING);
        if DICTIONARY.get().is_some() {
            return;
        }
        waiting.push(sender);
    }
    let _ = read.await;
}

pub(crate) fn correctly_spelled(word: &str) -> bool {
    DICTIONARY
        .get()
        .and_then(Option::as_ref)
        .is_some_and(|dictionary| dictionary.check(word))
        || personal().words.contains(word)
}

pub(crate) fn guesses(word: &str) -> Vec<String> {
    let mut guesses = Vec::new();
    if let Some(dictionary) = dictionary() {
        dictionary.suggest(word, &mut guesses);
    }
    guesses
}

pub(crate) fn learn(word: String) {
    let mut personal = personal();
    personal.pending.push(word);
    personal.save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dictionary_is_read_in_the_encoding_it_names() {
        let word = |aff: &[u8], dic: &[u8]| decoded(dic.to_vec(), &charset(aff)).unwrap();
        assert_eq!(
            word(b"SET ISO8859-1\nTRY e\n", b"1\nma\xf1ana"),
            "1\nmañana"
        );
        assert_eq!(word(b"# es\r\nSET ISO8859-2\r\n", b"\xb1"), "ą");
        assert_eq!(word(b"SET microsoft-cp1251\n", b"\xc4\xe0"), "Да");
        assert_eq!(word(b"SET UTF-8\n", "mañana".as_bytes()), "mañana");
        assert_eq!(word(b"TRY e\n", b"\xe9"), "é");
        assert!(decoded(vec![0xff], "NO-SUCH").is_err());
    }
}
