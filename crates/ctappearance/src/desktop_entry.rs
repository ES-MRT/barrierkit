//! Desktop Entry spec 1.5: application entries and their `Exec` command lines.
//! <https://specifications.freedesktop.org/desktop-entry/latest/>

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::{file_uri, xdg};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopEntry {
    /// The desktop file ID: the path under `applications/` with `/` turned into `-`.
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub exec: String,
    pub try_exec: Option<String>,
    /// `Path`: the working directory of the program.
    pub working_directory: Option<String>,
    pub icon: Option<String>,
    /// `Comment`, or `GenericName` when it has none.
    pub comment: Option<String>,
    /// The localized `Keywords`: search terms for the app beyond its name.
    pub keywords: Vec<String>,
    pub mime_types: Vec<String>,
    pub terminal: bool,
    pub dbus_activatable: bool,
    pub categories: Vec<String>,
    /// xdg-terminal-exec's `X-TerminalArgExec`, present (even empty) on a terminal that runs commands.
    pub terminal_arg_exec: Option<String>,
    /// xdg-terminal-exec's `X-TerminalArgDir`: the argument that sets the terminal's working directory.
    pub terminal_arg_dir: Option<String>,
    /// `Hidden=true`: the entry is deleted, and still hides entries of the same ID in lower dirs.
    pub hidden: bool,
    /// `NoDisplay=true`: the app opens files but stays out of menus and of Applications.
    pub no_display: bool,
    /// `OnlyShowIn`: the desktops (`$XDG_CURRENT_DESKTOP` names) whose menus show the app; empty for all.
    pub only_show_in: Vec<String>,
    /// `NotShowIn`: the desktops whose menus hide the app.
    pub not_show_in: Vec<String>,
    /// The `[Desktop Action id]` groups named by `Actions`, in that order; those without a `Name` are skipped.
    pub actions: Vec<DesktopAction>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopAction {
    pub id: String,
    pub name: String,
    /// Empty when the app is `DBusActivatable` and runs the action with `ActivateAction`.
    pub exec: String,
}

impl DesktopEntry {
    /// A file of this ID that is not a launchable application: it opens nothing, yet hides lower entries of its ID,
    /// since the first file with an ID wins (Desktop Entry spec, "Desktop File ID").
    pub fn shadow(id: String, path: PathBuf) -> Self {
        Self {
            id,
            path,
            hidden: true,
            ..Self::default()
        }
    }
}

impl DesktopEntry {
    /// The `[Desktop Entry]` of a `Type=Application` file; None for links, directories and entries that cannot launch.
    pub fn parse(id: String, path: PathBuf, contents: &str, languages: &[String]) -> Option<Self> {
        let groups = xdg::key_file(contents);
        let group = xdg::group(&groups, "Desktop Entry")?;
        if group.get("Type") != Some("Application") {
            return None;
        }
        let text = |key| {
            group
                .get(key)
                .map(xdg::unescape)
                .filter(|value| !value.is_empty())
        };
        let dbus_activatable = group.flag("DBusActivatable");
        let exec = text("Exec");
        if exec.is_none() && !dbus_activatable && !group.flag("Hidden") {
            return None;
        }
        Some(Self {
            name: group
                .localized("Name", languages)
                .map(xdg::unescape)
                .unwrap_or_else(|| id.clone()),
            exec: exec.unwrap_or_default(),
            try_exec: text("TryExec"),
            working_directory: text("Path"),
            icon: text("Icon"),
            comment: group
                .localized("Comment", languages)
                .or_else(|| group.localized("GenericName", languages))
                .map(xdg::unescape)
                .filter(|comment| !comment.is_empty()),
            keywords: group
                .localized("Keywords", languages)
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default(),
            mime_types: group
                .get("MimeType")
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default(),
            terminal: group.flag("Terminal"),
            dbus_activatable,
            categories: group
                .get("Categories")
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default(),
            terminal_arg_exec: group.get("X-TerminalArgExec").map(xdg::unescape),
            terminal_arg_dir: text("X-TerminalArgDir"),
            hidden: group.flag("Hidden"),
            no_display: group.flag("NoDisplay"),
            only_show_in: group
                .get("OnlyShowIn")
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default(),
            not_show_in: group
                .get("NotShowIn")
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default(),
            actions: group
                .get("Actions")
                .map(|value| xdg::list(value, ';'))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| {
                    let action = xdg::group(&groups, &format!("Desktop Action {id}"))?;
                    Some(DesktopAction {
                        name: xdg::unescape(action.localized("Name", languages)?),
                        exec: action.get("Exec").map(xdg::unescape).unwrap_or_default(),
                        id,
                    })
                })
                .collect(),
            id,
            path,
        })
    }

    /// A terminal as xdg-terminal-exec picks one: `TerminalEmulator` with an `X-TerminalArgExec` key.
    pub fn is_terminal(&self) -> bool {
        self.terminal_arg_exec.is_some() && self.categories.iter().any(|c| c == "TerminalEmulator")
    }

    /// The terminal's argv opened at `dir`, with `X-TerminalArgDir` (`--working-directory=` joins the path, any
    /// other value takes it as the next argument); without that key the argv is returned alone and the caller
    /// starts it in `dir`, as xdg-terminal-exec does.
    pub fn terminal_command(&self, dir: &Path) -> Option<Vec<OsString>> {
        let mut argv = self.command_lines(&[]).into_iter().next()?;
        match self.terminal_arg_dir.as_deref() {
            Some(arg) if arg.ends_with('=') => {
                let mut joined = OsString::from(arg);
                joined.push(dir);
                argv.push(joined);
            }
            Some(arg) => argv.extend([OsString::from(arg), dir.as_os_str().to_owned()]),
            None => {}
        }
        Some(argv)
    }

    /// The argv of each process that opens `files`: one process for `%F`/`%U`, one per file for `%f`/`%u`,
    /// one without files when `Exec` takes none. Arguments go to the program as they are, never through a shell,
    /// and file names keep their bytes. Empty for an invalid `Exec` (an unknown field code, `%F`, `%U` or `%i`
    /// inside a longer argument, `%f` or `%u` inside a longer quoted one), which the spec says not to run.
    pub fn command_lines(&self, files: &[PathBuf]) -> Vec<Vec<OsString>> {
        let Some(args) = split_quoted(&self.exec) else {
            return Vec::new();
        };
        // A quoted argument is often a script (`sh -c "viewer %f"`): a file's name in it would run as code.
        let valid = args.iter().all(|(arg, quoted)| {
            field_codes(arg).all(|code| "fFuUickdDnNvm".contains(code))
                && (["%F", "%U", "%i"].contains(&arg.as_str())
                    || !field_codes(arg).any(|code| "FUi".contains(code)))
                && !(*quoted && arg.len() > 2 && field_codes(arg).any(|code| "fu".contains(code)))
        });
        let args: Vec<String> = args.into_iter().map(|(arg, _)| arg).collect();
        // A relative name could pass for an option (`-rf`); an absolute one cannot.
        let files: Vec<PathBuf> = files
            .iter()
            .map(|file| std::path::absolute(file).unwrap_or_else(|_| file.clone()))
            .collect();
        let codes = |codes: &str| {
            args.iter()
                .any(|arg| field_codes(arg).any(|code| codes.contains(code)))
        };
        let argvs = if !valid {
            Vec::new()
        } else if codes("fu") && !codes("FU") && files.len() > 1 {
            files
                .iter()
                .map(|file| self.expand(&args, std::slice::from_ref(file)))
                .collect()
        } else {
            vec![self.expand(&args, &files)]
        };
        argvs.into_iter().filter(|argv| !argv.is_empty()).collect()
    }

    fn expand(&self, args: &[String], files: &[PathBuf]) -> Vec<OsString> {
        let uri = |file: &PathBuf| OsString::from(file_uri(file));
        let mut argv = Vec::new();
        for arg in args {
            match arg.as_str() {
                "%F" => argv.extend(files.iter().map(|file| file.as_os_str().to_owned())),
                "%U" => argv.extend(files.iter().map(uri)),
                "%i" => argv.extend(
                    self.icon
                        .iter()
                        .flat_map(|icon| ["--icon", icon.as_str()])
                        .map(OsString::from),
                ),
                _ => {
                    let mut text = OsString::new();
                    let mut chars = arg.chars();
                    while let Some(char) = chars.next() {
                        if char != '%' {
                            text.push(char.encode_utf8(&mut [0; 4]));
                            continue;
                        }
                        match chars.next() {
                            Some('f') => text.extend(files.first().map(|file| file.as_os_str())),
                            Some('u') => text.extend(files.first().map(uri)),
                            Some('c') => text.push(&self.name),
                            Some('k') => text.push(&self.path),
                            Some('%') => text.push("%"),
                            // Deprecated codes (%d %D %n %N %v %m) are removed.
                            _ => {}
                        }
                    }
                    // An argument made only of field codes that expand to nothing is dropped, not passed empty.
                    if !text.is_empty()
                        || arg.is_empty()
                        || field_codes(arg).count() * 2 != arg.chars().count()
                    {
                        argv.push(text);
                    }
                }
            }
        }
        argv
    }

    /// The program `Exec` runs, for the spec's "is it installed" check.
    pub fn program(&self) -> Option<String> {
        split(&self.exec)?.into_iter().next()
    }
}

/// The field codes in an argument, `%%` excluded.
fn field_codes(arg: &str) -> impl Iterator<Item = char> + '_ {
    let mut chars = arg.chars();
    std::iter::from_fn(move || {
        while let Some(char) = chars.next() {
            if char == '%' {
                match chars.next() {
                    Some('%') | None => {}
                    Some(code) => return Some(code),
                }
            }
        }
        None
    })
}

/// Splits an unescaped `Exec` on spaces, keeping double-quoted parts with their `\"`, `` \` ``, `\$`, `\\` escapes.
/// Outside quotes a backslash keeps the next character, as GLib's `g_shell_parse_argv`, which Wine's entries rely on.
/// None for an unclosed quote.
pub fn split(exec: &str) -> Option<Vec<String>> {
    let args = split_quoted(exec)?;
    Some(args.into_iter().map(|(arg, _)| arg).collect())
}

/// As `split`, each argument with whether a part of it was quoted.
fn split_quoted(exec: &str) -> Option<Vec<(String, bool)>> {
    let mut args = Vec::new();
    let mut chars = exec.chars().peekable();
    loop {
        while chars
            .next_if(|char| *char == ' ' || *char == '\t')
            .is_some()
        {}
        if chars.peek().is_none() {
            return Some(args);
        }
        let mut arg = String::new();
        let mut quoted = false;
        while let Some(char) = chars.next_if(|char| *char != ' ' && *char != '\t') {
            if char == '\\' {
                arg.push(chars.next()?);
                continue;
            }
            if char != '"' {
                arg.push(char);
                continue;
            }
            quoted = true;
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => match chars.next()? {
                        escaped @ ('"' | '`' | '$' | '\\') => arg.push(escaped),
                        other => arg.extend(['\\', other]),
                    },
                    other => arg.push(other),
                }
            }
        }
        args.push((arg, quoted));
    }
}

/// Whether menus of the desktops `current` (the parts of `$XDG_CURRENT_DESKTOP`) show `entry`: `OnlyShowIn` needs
/// one of them, `NotShowIn` none; with no current desktop `OnlyShowIn` hides and `NotShowIn` is moot.
fn shown_in(entry: &DesktopEntry, current: &[String]) -> bool {
    let among = |names: &[String]| names.iter().any(|name| current.contains(name));
    (entry.only_show_in.is_empty() || among(&entry.only_show_in)) && !among(&entry.not_show_in)
}

/// The apps a launcher lists, by name: the first entry of each ID in `entries` (highest dir first), unless it is
/// `Hidden`, `NoDisplay` or not shown in the `current` desktops (Desktop Entry spec, "Desktop File ID" and
/// "Recognized desktop entry keys").
pub fn listed<'a>(
    entries: impl IntoIterator<Item = &'a DesktopEntry>,
    current: &[String],
) -> Vec<&'a DesktopEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<&DesktopEntry> = entries
        .into_iter()
        .filter(|entry| seen.insert(entry.id.as_str()))
        .filter(|entry| !entry.hidden && !entry.no_display && shown_in(entry, current))
        .collect();
    apps.sort_by_cached_key(|entry| entry.name.to_lowercase());
    apps
}

/// Every app a launcher lists from the `applications` folder of each of `data_dirs`, highest first, and its
/// subfolders, by name (`listed`).
pub fn installed(
    data_dirs: &[PathBuf],
    languages: &[String],
    current: &[String],
) -> Vec<DesktopEntry> {
    let entries: Vec<DesktopEntry> = data_dirs
        .iter()
        .flat_map(|dir| entries(&dir.join("applications"), languages))
        .collect();
    listed(&entries, current).into_iter().cloned().collect()
}

/// The desktop entries of an `applications` folder and its subfolders, in the order of their paths; a file that does
/// not parse is a `shadow`, which still hides the lower entries of its ID.
pub fn entries(applications: &Path, languages: &[String]) -> Vec<DesktopEntry> {
    let mut found = Vec::new();
    read_entries(
        applications,
        applications,
        languages,
        &mut found,
        &mut Vec::new(),
    );
    found
}

// `inside` holds the folders being read: a link back to one of them (`ln -s .. loop`) would never end. A linked
// folder elsewhere is read, as NixOS profiles link whole folders of entries.
fn read_entries(
    applications: &Path,
    dir: &Path,
    languages: &[String],
    found: &mut Vec<DesktopEntry>,
    inside: &mut Vec<PathBuf>,
) {
    let Ok(real) = std::fs::canonicalize(dir) else {
        return;
    };
    if inside.contains(&real) {
        return;
    }
    inside.push(real);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            read_entries(applications, &path, languages, found, inside);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "desktop")
            && let Some(id) = id(applications, &path)
        {
            // One bad byte must not hide the whole file; a dangling link hides nothing.
            let Ok(text) = std::fs::read(&path) else {
                continue;
            };
            let entry = DesktopEntry::parse(
                id.clone(),
                path.clone(),
                &String::from_utf8_lossy(&text),
                languages,
            );
            found.push(entry.unwrap_or_else(|| DesktopEntry::shadow(id, path)));
        }
    }
    inside.pop();
}

/// The desktop file ID of `file` under the `applications` dir: `kde/foo.desktop` is `kde-foo.desktop`.
pub fn id(applications: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(applications).ok()?;
    let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
    Some(parts.join("-"))
}

/// Whether a `.desktop` file may launch: only one in an `applications` dir of `data_dirs`. Any other launcher, as an
/// extracted `invoice.pdf.desktop` with mode 0755, is a plain file (CVE-2017-14604).
pub fn is_authorized(path: &Path, data_dirs: &[PathBuf]) -> bool {
    // `starts_with` does not resolve `..`; canonicalizing would break NixOS, whose menu entries link into the store.
    !path
        .components()
        .any(|part| part == std::path::Component::ParentDir)
        && data_dirs
            .iter()
            .any(|dir| path.starts_with(dir.join("applications")))
}

#[cfg(test)]
mod tests;
