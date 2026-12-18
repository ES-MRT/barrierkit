use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use spellbook::Dictionary;

use crate::spelling::{dictionary_name, personal_words};

const FILE_POLL: Duration = Duration::from_secs(1);

static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();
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
    personal().refresh();
    static LOAD: Once = Once::new();
    LOAD.call_once(|| {
        std::thread::spawn(|| {
            let _ = DICTIONARY.set(load());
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
    let aff = std::fs::read_to_string(base.with_extension("aff")).ok()?;
    let dic = std::fs::read_to_string(base.with_extension("dic")).ok()?;
    match Dictionary::new(&aff, &dic) {
        Ok(dictionary) => Some(dictionary),
        Err(error) => {
            tracing::warn!(%error, dictionary = %chosen, "BarrierKit: could not read the dictionary");
            None
        }
    }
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
