//! Icon Theme spec 0.13: find the file of a named icon in a theme, its parents and `hicolor`.
//! <https://specifications.freedesktop.org/icon-theme/latest/>

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::xdg;

// XPM is left out: BK's Image decodes only PNG and SVG.
const EXTENSIONS: [&str; 2] = ["png", "svg"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fixed,
    Scalable,
    Threshold,
}

struct Dir {
    path: String,
    size: u32,
    scale: u32,
    min: u32,
    max: u32,
    threshold: u32,
    kind: Kind,
}

impl Dir {
    fn matches(&self, size: u32, scale: u32) -> bool {
        self.scale == scale
            && match self.kind {
                Kind::Fixed => self.size == size,
                Kind::Scalable => (self.min..=self.max).contains(&size),
                Kind::Threshold => (self.size.saturating_sub(self.threshold)
                    ..=self.size.saturating_add(self.threshold))
                    .contains(&size),
            }
    }

    // The spec's DirectorySizeDistance, with its Threshold typos fixed to use (Size ± Threshold) * Scale.
    fn distance(&self, size: u32, scale: u32) -> u32 {
        let wanted = size.saturating_mul(scale);
        let (low, high) = match self.kind {
            Kind::Fixed => (self.size, self.size),
            Kind::Scalable => (self.min, self.max),
            Kind::Threshold => (
                self.size.saturating_sub(self.threshold),
                self.size.saturating_add(self.threshold),
            ),
        };
        let (low, high) = (
            low.saturating_mul(self.scale),
            high.saturating_mul(self.scale),
        );
        low.saturating_sub(wanted).max(wanted.saturating_sub(high))
    }
}

struct Theme {
    dirs: Vec<Dir>,
    inherits: Vec<String>,
}

/// An `index.theme`: its `Directories` and `ScaledDirectories` with their keys, and `Inherits`.
fn parse_index(contents: &str) -> Theme {
    let groups = xdg::key_file(contents);
    let main = xdg::group(&groups, "Icon Theme");
    let list = |key| {
        main.and_then(|group| group.get(key))
            .map(|value| xdg::list(value, ','))
            .unwrap_or_default()
    };
    let dirs = [list("Directories"), list("ScaledDirectories")]
        .concat()
        .into_iter()
        .filter_map(|path| {
            let group = xdg::group(&groups, &path)?;
            let number = |key, default| {
                group
                    .get(key)
                    .and_then(|value| value.trim().parse().ok())
                    .unwrap_or(default)
            };
            let size = number("Size", 0);
            (size > 0).then(|| Dir {
                size,
                scale: number("Scale", 1),
                min: number("MinSize", size),
                max: number("MaxSize", size),
                threshold: number("Threshold", 2),
                kind: match group.get("Type").map(str::trim) {
                    Some("Fixed") => Kind::Fixed,
                    Some("Scalable") => Kind::Scalable,
                    _ => Kind::Threshold,
                },
                path,
            })
        })
        .collect();
    Theme {
        dirs,
        inherits: list("Inherits"),
    }
}

// hicolor's index.theme ships in its own package, which a system can lack (a Nix profile) while apps still install
// their icons into hicolor: its standard dirs then, as GTK's built-in hicolor index.
fn builtin_hicolor() -> Theme {
    let contexts = [
        "apps",
        "mimetypes",
        "places",
        "devices",
        "status",
        "actions",
        "categories",
        "emblems",
    ];
    let sizes = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];
    let dirs = contexts
        .iter()
        .flat_map(|context| {
            let fixed = sizes.map(|size| Dir {
                path: format!("{size}x{size}/{context}"),
                size,
                scale: 1,
                min: size,
                max: size,
                threshold: 2,
                kind: Kind::Threshold,
            });
            let scalable = Dir {
                path: format!("scalable/{context}"),
                size: 16,
                scale: 1,
                min: 1,
                max: 512,
                threshold: 2,
                kind: Kind::Scalable,
            };
            fixed.into_iter().chain([scalable])
        })
        .collect();
    Theme {
        dirs,
        inherits: Vec::new(),
    }
}

/// The icon base dirs in the spec's order: `~/.icons`, `$XDG_DATA_HOME/icons`, each `$XDG_DATA_DIRS/icons`, then
/// each `$XDG_DATA_DIRS/pixmaps`, as GTK's.
pub fn base_dirs() -> Vec<PathBuf> {
    xdg::home()
        .map(|home| home.join(".icons"))
        .into_iter()
        .chain(xdg::data_home().map(|data| data.join("icons")))
        .chain(xdg::data_dirs().into_iter().map(|dir| dir.join("icons")))
        .chain(xdg::data_dirs().into_iter().map(|dir| dir.join("pixmaps")))
        .collect()
}

/// The theme the user chose: GTK's `gtk-icon-theme-name` in `settings.ini`, the user's before the system's, GTK 4's
/// before GTK 3's. None when nothing names one, and the lookup then starts at `hicolor`.
pub fn user_theme() -> Option<String> {
    xdg::config_home()
        .into_iter()
        .chain(xdg::config_dirs())
        .chain([PathBuf::from("/etc")])
        .flat_map(|dir| ["gtk-4.0", "gtk-3.0"].map(|gtk| dir.join(gtk).join("settings.ini")))
        .find_map(|path| {
            let text = String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned();
            let groups = xdg::key_file(&text);
            xdg::group(&groups, "Settings")?
                .get("gtk-icon-theme-name")
                .map(str::to_owned)
        })
}

/// The icon base dirs, in order, with the themes read from them once.
pub struct Icons {
    bases: Vec<PathBuf>,
    themes: HashMap<String, Option<Theme>>,
    // Lookups answered None without the closest-match walk again; a miss stats every dir×base×extension.
    misses: HashSet<(Vec<String>, u32, u32, Option<String>)>,
}

impl Icons {
    pub fn new(bases: Vec<PathBuf>) -> Self {
        Self {
            bases,
            themes: HashMap::new(),
            misses: HashSet::new(),
        }
    }

    /// The spec's FindBestIcon: `theme` tries every name before its parents; then `hicolor`, then the bare base dirs.
    pub fn find(
        &mut self,
        names: &[&str],
        size: u32,
        scale: u32,
        theme: Option<&str>,
    ) -> Option<PathBuf> {
        // `Icon=` may be an absolute file or carry an extension; GIO and KIO take both.
        if let Some(file) = names
            .iter()
            .map(Path::new)
            .find(|name| name.is_absolute() && name.is_file())
        {
            return Some(file.to_path_buf());
        }
        let names: Vec<&str> = names
            .iter()
            .map(|name| {
                EXTENSIONS
                    .iter()
                    .find_map(|extension| name.strip_suffix(extension)?.strip_suffix('.'))
                    .unwrap_or(name)
            })
            .collect();
        let names = names.as_slice();
        let miss = (
            names.iter().map(|name| (*name).to_string()).collect(),
            size,
            scale,
            theme.map(String::from),
        );
        if self.misses.contains(&miss) {
            return None;
        }
        let found = {
            let mut seen = Vec::new();
            theme
                .and_then(|theme| self.find_in(names, size, scale, theme, &mut seen))
                .or_else(|| self.find_in(names, size, scale, "hicolor", &mut seen))
                .or_else(|| {
                    names.iter().find_map(|name| {
                        self.bases
                            .iter()
                            .flat_map(|base| {
                                EXTENSIONS.map(|extension| base.join(format!("{name}.{extension}")))
                            })
                            .find(|path| path.is_file())
                    })
                })
        };
        if found.is_none() {
            self.misses.insert(miss);
        }
        found
    }

    fn find_in(
        &mut self,
        names: &[&str],
        size: u32,
        scale: u32,
        theme: &str,
        seen: &mut Vec<String>,
    ) -> Option<PathBuf> {
        if seen.iter().any(|known| known == theme) {
            return None;
        }
        seen.push(theme.to_owned());
        if !self.themes.contains_key(theme) {
            // Lossy: old themes carry Latin-1 comments, and the first index.theme found is the theme's.
            let index = self
                .bases
                .iter()
                .find_map(|base| std::fs::read(base.join(theme).join("index.theme")).ok());
            let index = index.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            let definition = index
                .as_deref()
                .map(parse_index)
                .or_else(|| (theme == "hicolor").then(builtin_hicolor));
            self.themes.insert(theme.to_owned(), definition);
        }
        let found = {
            let definition = self.themes.get(theme)?.as_ref()?;
            names
                .iter()
                .find_map(|name| self.lookup(definition, name, theme, size, scale))
        };
        found.or_else(|| {
            let parents = self.themes.get(theme)?.as_ref()?.inherits.clone();
            parents
                .iter()
                .find_map(|parent| self.find_in(names, size, scale, parent, seen))
        })
    }

    /// The spec's LookupIcon: the first file in a directory that matches the size, else the closest one.
    fn lookup(
        &self,
        theme: &Theme,
        name: &str,
        theme_name: &str,
        size: u32,
        scale: u32,
    ) -> Option<PathBuf> {
        let files = |dir: &Dir| {
            let folder = Path::new(theme_name).join(&dir.path);
            let paths = self.bases.iter().flat_map(move |base| {
                EXTENSIONS.map(|extension| base.join(&folder).join(format!("{name}.{extension}")))
            });
            paths.filter(|path| path.is_file())
        };
        let mut matching = theme.dirs.iter().filter(|dir| dir.matches(size, scale));
        matching.find_map(|dir| files(dir).next()).or_else(|| {
            // The first of the closest directories that has the icon: a stable sort keeps the theme's order.
            let mut dirs: Vec<&Dir> = theme.dirs.iter().collect();
            dirs.sort_by_key(|dir| dir.distance(size, scale));
            dirs.into_iter().find_map(|dir| files(dir).next())
        })
    }
}

#[cfg(test)]
mod tests;
