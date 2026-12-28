use std::env;
use std::path::{Path, PathBuf};

pub(crate) fn absolute(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

pub fn home() -> Option<PathBuf> {
    absolute("HOME")
}

pub fn config_home() -> Option<PathBuf> {
    absolute("XDG_CONFIG_HOME").or_else(|| home().map(|home| home.join(".config")))
}

pub fn data_home() -> Option<PathBuf> {
    absolute("XDG_DATA_HOME").or_else(|| home().map(|home| home.join(".local/share")))
}

pub fn cache_home() -> Option<PathBuf> {
    absolute("XDG_CACHE_HOME").or_else(|| home().map(|home| home.join(".cache")))
}

pub fn data_dirs() -> Vec<PathBuf> {
    search_dirs("XDG_DATA_DIRS", &["/usr/local/share", "/usr/share"])
}

pub fn config_dirs() -> Vec<PathBuf> {
    search_dirs("XDG_CONFIG_DIRS", &["/etc/xdg"])
}

pub fn user_dirs() -> Vec<(String, PathBuf)> {
    let (Some(config), Some(home)) = (config_home(), home()) else {
        return Vec::new();
    };
    let contents = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    parse_user_dirs(&contents, &home)
}

/// The folders `contents`, a `user-dirs.dirs` file, names for the user whose home is `home`; another system's too.
pub fn parse_user_dirs(contents: &str, home: &Path) -> Vec<(String, PathBuf)> {
    contents
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().split_once('=')?;
            let name = key.strip_prefix("XDG_")?.strip_suffix("_DIR")?;
            let value = value.strip_prefix('"')?.strip_suffix('"')?;
            // xdg-user-dirs-update writes `\`, `"`, `$` and `` ` `` with a backslash before them, as the shell reads it.
            let mut escaped = false;
            let value: String = value
                .chars()
                .filter(|&letter| {
                    let kept = escaped || letter != '\\';
                    escaped = !escaped && letter == '\\';
                    kept
                })
                .collect();
            let path = match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None if value.starts_with('/') => PathBuf::from(value),
                None => return None,
            };
            (path != home).then(|| (name.to_owned(), path))
        })
        .collect()
}

fn search_dirs(variable: &str, default: &[&str]) -> Vec<PathBuf> {
    let dirs: Vec<PathBuf> = env::var_os(variable)
        .map(|value| {
            env::split_paths(&value)
                .filter(|path| path.is_absolute())
                .collect()
        })
        .unwrap_or_default();
    if dirs.is_empty() {
        default.iter().map(PathBuf::from).collect()
    } else {
        dirs
    }
}

/// One `[Group]` of a freedesktop key file with its `Key=Value` lines (Desktop Entry spec, "Basic format of the file").
pub struct Group {
    pub name: String,
    pub entries: Vec<(String, String)>,
}

impl Group {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// `key[es_MX]`, then `key[es]` for each language in order, then `key` (Desktop Entry spec, "Localized values for keys").
    pub fn localized(&self, key: &str, languages: &[String]) -> Option<&str> {
        languages
            .iter()
            .flat_map(|language| locales(language))
            .find_map(|locale| self.get(&format!("{key}[{locale}]")))
            .or_else(|| self.get(key))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.get(key) == Some("true")
    }
}

/// The groups of a key file in file order; comments, blank lines and lines before the first group are skipped.
pub fn key_file(contents: &str) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for line in contents.lines().map(str::trim_start) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|line| line.trim_end().strip_suffix(']'))
        {
            groups.push(Group {
                name: name.to_owned(),
                entries: Vec::new(),
            });
        } else if let (Some(group), Some((key, value))) = (groups.last_mut(), line.split_once('='))
        {
            group
                .entries
                .push((key.trim_end().to_owned(), value.trim_start().to_owned()));
        }
    }
    groups
}

pub fn group<'a>(groups: &'a [Group], name: &str) -> Option<&'a Group> {
    groups.iter().find(|group| group.name == name)
}

/// Undoes the `\s`, `\n`, `\t`, `\r` and `\\` escapes of a string value.
pub fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        if char != '\\' {
            text.push(char);
            continue;
        }
        match chars.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            Some(other) => text.extend(['\\', other]),
            None => text.push('\\'),
        }
    }
    text
}

/// The items of a list value split on `separator` (an escaped `\;` stays in its item, and `\\` is one backslash), empty items dropped.
pub fn list(value: &str, separator: char) -> Vec<String> {
    let mut items = Vec::new();
    let mut item = String::new();
    let mut chars = value.chars().peekable();
    while let Some(char) = chars.next() {
        if char == '\\'
            && let Some(escaped) = chars.next_if(|next| *next == separator || *next == '\\')
        {
            item.push(escaped);
        } else if char == separator {
            items.push(std::mem::take(&mut item));
        } else {
            item.push(char);
        }
    }
    items.push(item);
    items
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The locale forms key files and `xml:lang` use, most specific first, the encoding dropped (Desktop Entry spec,
/// "Localized values for keys"): `sr_RS.UTF-8@latin` gives `sr_RS@latin`, `sr_RS`, `sr@latin`, `sr`; `es-MX` gives `es_MX`, `es`.
pub fn locales(language: &str) -> Vec<String> {
    let (rest, modifier) = language
        .split_once('@')
        .map_or((language, None), |(rest, modifier)| (rest, Some(modifier)));
    let rest = rest.split('.').next().unwrap_or_default().replace('-', "_");
    let (lang, country) = rest
        .split_once('_')
        .map_or((rest.as_str(), None), |(lang, country)| {
            (lang, Some(country))
        });
    let mut forms = Vec::new();
    if let (Some(country), Some(modifier)) = (country, modifier) {
        forms.push(format!("{lang}_{country}@{modifier}"));
    }
    forms.extend(country.map(|country| format!("{lang}_{country}")));
    forms.extend(modifier.map(|modifier| format!("{lang}@{modifier}")));
    forms.push(lang.to_owned());
    forms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_read_home_relative_and_absolute_dirs_and_skip_disabled_ones() {
        let file = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_MUSIC_DIR=\"/srv/music\"\nXDG_TEMPLATES_DIR=\"$HOME/\"\nXDG_VIDEOS_DIR=relative\nXDG_PUBLICSHARE_DIR=\"$HOME/My \\\"Mix\\\" \\\\ \\$5\"\n";
        assert_eq!(
            parse_user_dirs(file, Path::new("/home/ana")),
            vec![
                ("DESKTOP".to_owned(), PathBuf::from("/home/ana/Desktop")),
                ("MUSIC".to_owned(), PathBuf::from("/srv/music")),
                (
                    "PUBLICSHARE".to_owned(),
                    PathBuf::from("/home/ana/My \"Mix\" \\ $5")
                ),
            ]
        );
    }

    #[test]
    fn key_file_reads_groups_localized_values_and_escapes() {
        let file = "# c\nlost=1\n[Desktop Entry]\nName=Files\nName[es]=Archivos\nExec = a\\sb\\\\c\n\n[Other]\nName=X\n";
        let groups = key_file(file);
        let entry = group(&groups, "Desktop Entry").unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(
            entry.localized("Name", &["es-MX".to_owned()]),
            Some("Archivos")
        );
        assert_eq!(entry.localized("Name", &["de".to_owned()]), Some("Files"));
        assert_eq!(unescape(entry.get("Exec").unwrap()), "a b\\c");
        assert_eq!(list("a;b;;c;", ';'), ["a", "b", "c"]);
        assert_eq!(list("a\\;b;c;", ';'), ["a;b", "c"]);
        assert_eq!(list("a\\\\;b", ';'), ["a\\", "b"]);
    }

    #[test]
    fn a_locale_gives_its_modifier_and_country_forms_without_the_encoding() {
        assert_eq!(
            locales("sr_RS.UTF-8@latin"),
            ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
        );
        assert_eq!(locales("ca@valencia"), ["ca@valencia", "ca"]);
        assert_eq!(locales("es-MX"), ["es_MX", "es"]);
        assert_eq!(locales("ast-ES"), ["ast_ES", "ast"]);
    }
}
