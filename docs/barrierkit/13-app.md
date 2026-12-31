# 13. App infrastructure

**Goal:** give an app actions with shortcuts, menus, saved settings, undo, a
single instance and the desktop services.
**Scope:** from an app that opens a window ([2](02-first-app.md)) to `bk::app`,
`main_menu`, `status_item`, `notifications`, `secrets`, `portal` and `trash`. Scenes are
in [8](08-windows.md), `MenuItem` in [7](07-menus-and-popovers.md), `tr!` in [17](17-languages.md).
**Reader:** anyone preparing an app for real use.
**Input:** an app with a window and some state. **Output:** the same app with
its menus, a shortcut, undo and settings that survive a restart.

## Steps

The prelude holds `Application`, `Commands`, `CommandGroup`,
`CommandGroupPlacement` and `use_app_storage`; the rest is in `bk::app` and
`bk::main_menu`.

1. Declare each command once as a constant [`Action`](#actions-and-shortcuts):

   ```rust
   const RESET: Action =
       Action::new("reset", || tr!("reset")).shortcut(Shortcut::ctrl(ShortcutKey::Char('r')));
   ```

2. Place it in the [standard menus](#standard-menus):

   ```rust
   Application::new("com.example.counter")
       .window("Counter", counter)
       .commands(Commands::new().group(CommandGroup::after(
           CommandGroupPlacement::UndoRedo,
           vec![RESET.item(true)],
       )))
       .run()
   ```

3. Wrap undoable state with [`use_undo`](#undo) and handle the action with
   `use_menu_action`; keep the item in step with `use_menu_enabled`:

   ```rust
   let count = use_state(|| 0);
   let history = use_undo(count);
   use_menu_action(move |id| {
       if id == RESET.id {
           history.set(0);
       }
   });
   use_menu_enabled(RESET.id, *count.read() != 0);
   ```

4. Keep a setting with [`use_app_storage`](#settings-and-restoration):
   `let mut step = use_app_storage("step", 1);`.
5. Optional: call [`launch`](#single-instance) before `run()`.

## Actions and shortcuts

An `Action` is a command with an id, a translated title and an optional
shortcut. One constant serves the menu bar, the shortcut, context menus and the
status item menu.

| Item | Signature | What it does |
|---|---|---|
| `Action::new` | `const fn new(id: &'static str, title: fn() -> &'static str) -> Action` | `title` runs each time the item is built, so it follows the language |
| `.shortcut` | `const fn shortcut(self, Shortcut) -> Action` | Adds the shortcut |
| `.id`, `.shortcut` | public fields | The id `use_menu_action` compares; the shortcut, if any |
| `.title()` | `fn title(&self) -> &'static str` | The current title |
| `.item` | `fn item(&self, enabled: bool) -> MenuItem` | A menu item with the title and the shortcut text |
| `.item_with` | `fn item_with(&self, enabled: bool, check: CheckState) -> MenuItem` | The same, with a checkbox or radio mark |

| `Shortcut` item | What it is |
|---|---|
| `Shortcut::new(modifiers, key)` | Any `Modifiers` (`CONTROL`, `ALT`, `SHIFT`, `META`) and a key |
| `Shortcut::ctrl(key)` | `Shortcut::new(Modifiers::CONTROL, key)` |
| `Shortcut::DEFAULT_ACTION`, `CANCEL_ACTION` | Enter and Escape, SwiftUI's `.defaultAction` and `.cancelAction` |
| `.text()` | The menu text, modifiers in the order Ctrl, Alt, Shift, Super: `Ctrl+Shift+Z` |
| `.matches(modifiers, key)` | Whether a key press is this shortcut; letters match in both cases |
| `ShortcutKey::Char(c)`, `Left`, `Right`, `Named(NamedKey)` | A character, an arrow, or any other named key (`F11`, `PageDown`) |

`use_menu_action(handler)` registers `handler: impl Fn(&str)` for the life of
the component. Every handler of the window receives every action id on the
interface thread: from a menu item, a shortcut, a status item menu,
`STATUS_ITEM_ACTIVATE` or an `ActivateAction` sent to the
[single instance](#single-instance). The handler is `Fn`: to write a state, copy it
inside first (`let mut adding = adding;`), as in
[`actions`](examples/files-and-menus.md#put-a-command-in-the-menu-bar).

How a shortcut reaches the app:

1. The kit looks for an **enabled** `MenuItem::Action` of the window's
   `MainMenu` whose shortcut matches. A popup or utility window uses its
   parent's menu.
2. On a match it dispatches the id to `use_menu_action`, and the key does not
   reach the view.
3. While a text field has focus, Ctrl+A, C, V, X, Y and Z (without Alt or
   Super) go to the field.

A shortcut in no menu and on no `Button` ([5](05-controls.md#buttons)) does
nothing. The kit does not route actions to the focused view and has no quit
call ([ADR 0085](../decisions.md)).

Other chapters handle these kit actions: `GO_BACK`, `GO_FORWARD` (Alt+Left,
Alt+Right) in [11](11-views.md), `TOGGLE_SIDEBAR` (Ctrl+Alt+S) in [10](10-sidebar.md).

## Standard menus

`Commands` gives every `Application` the menus SwiftUI gives an app (ADR 0115);
a scene whose options carry a `MainMenu` keeps that one. Titles, order and
shortcuts follow [the measured SwiftUI menus](../research/macos-standard-menus.md),
Spanish titles included. A window with `HiddenTitleBar` keeps the menus.

1. To change them, pass `.commands(Commands::new()..)` to the `Application`.
2. Add a menu with `.menu(Menu::new(title, items))` (SwiftUI's
   `CommandMenu`); it sits between View and Window.
3. Add to a group or replace it with `.group(CommandGroup::after(placement, items))`
   (`before`, `after`, `replacing`). To give Ctrl+N to a command of yours, replace
   `NewItem`, which has New Window; otherwise use another shortcut.
4. Add the Find submenu with `.text_editing()` (`TextEditingCommands`).
5. Handle your ids with `use_menu_action`; for the kit's ids that the app serves
   (below), call `use_menu_enabled(id, true)`.

| Menu | Groups, in order | Standard items |
|---|---|---|
| the app name | `AppInfo`, `AppSettings`, `AppTermination` | About *App*, Settings…, Quit *App* |
| File | `NewItem`, `SaveItem` | New Window, Close |
| Edit | `UndoRedo`, `Pasteboard`, `TextEditing` | Undo, Redo; Cut, Copy, Paste, Delete, Select All; Find ▸ (with `.text_editing()`) |
| View | `Toolbar` | Enter Full Screen |
| your `.menu(..)` menus | | |
| Window | `WindowSize`, `SingleWindowList`, `WindowArrangement`, `WindowList` | Minimize, Zoom; one item per `Window` scene; Bring All to Front; one item per open window |
| Help | `Help` | *App* Help |

A menu without items is not published. Each action is a constant in
`bk::app`. A shortcut is the macOS one with ⌘ as Ctrl, ⌥ as Alt and ⇧ as
Shift; Help is F1.

| Action | Shortcut | Handled by | Enabled |
|---|---|---|---|
| `ABOUT` | none | the kit: the About window | always |
| `NEW_WINDOW` | Ctrl+N | the kit: another window of the first `WindowGroup` | always; only with a `WindowGroup` without a value |
| `CLOSE_WINDOW` | Ctrl+W | AppKit's `performClose:` on macOS (with tabs, AppKit adds Close Tab and Close Other Tabs and moves Close Window to ⇧⌘W); the kit on Linux | always; on macOS not while a sheet is open |
| `SETTINGS` | Ctrl+, | the kit: the `Settings` scene | always; only with a `Settings` scene |
| `QUIT` | Ctrl+Q | the kit ([Quit](#quit)) | always |
| `MINIMIZE` | Ctrl+M | the kit | always |
| `ZOOM` | none | the kit: maximizes or restores | not for a fixed-size window |
| `BRING_ALL_TO_FRONT` | none | the kit | always |
| `CYCLE_THROUGH_WINDOWS` | Ctrl+\` | the kit: fronts the next window of the Window menu | always; in no group: add it after Bring All to Front |
| `NEW_TAB` | Ctrl+T | the kit: the new-window scene as a tab ([8](08-windows.md#tabs)) | always; in no group |
| `TOGGLE_TAB_BAR`, `SHOW_ALL_TABS` | Ctrl+Shift+T, Ctrl+Shift+\\ | AppKit on macOS; on Linux the kit's tab bar, with no overview | AppKit's validation; on Linux the toggle with one tab, Show All Tabs never; in no group |
| `SHOW_PREVIOUS_TAB`, `SHOW_NEXT_TAB`, `MOVE_TAB_TO_NEW_WINDOW`, `MERGE_ALL_WINDOWS` | Ctrl+Shift+Tab, Ctrl+Tab, none, none | AppKit on macOS; the kit on Linux ([8](08-windows.md#tabs)) | AppKit's validation; on Linux with two tabs or more, Merge with another window of the same identifier; in no group |
| `TOGGLE_FULL_SCREEN` | F11 (⌃⌘F on macOS) | the kit | not for a window of fixed size or width |
| `UNDO`, `REDO` | Ctrl+Z, Ctrl+Shift+Z | [`use_undo`](#undo) | while a stack has a value |
| `CUT`, `COPY`, `PASTE`, `SELECT_ALL` | Ctrl+X, C, V, A | a focused text field, else the app | while a text field is focused, or after `use_menu_enabled` |
| `DELETE` | none | the app | after `use_menu_enabled` |
| `FIND`, `FIND_AND_REPLACE`, `FIND_NEXT`, `FIND_PREVIOUS`, `USE_SELECTION_FOR_FIND`, `JUMP_TO_SELECTION` | Ctrl+F, Ctrl+Alt+F, Ctrl+G, Ctrl+Shift+G, Ctrl+E, Ctrl+J | the app | after `use_menu_enabled` |
| `HELP` | F1 (⌘? on macOS until the app serves it) | the app | after `use_menu_enabled` |

Undo, Redo, Cut, Copy, Paste and Select All go to a focused text field first,
as AppKit sends them to the first responder; otherwise they reach
`use_menu_action`.

```swift
// ✗ Button("Copy") { }.keyboardShortcut("c") in a CommandGroup, enabled by the responder chain
// ✓ use_menu_enabled(COPY.id, *selection.read() != 0) and a use_menu_action that copies
```

On macOS the menus are AppKit's (ADR 0115):

- The app menu carries the bundle name; AppKit adds Services, Hide, Hide
  Others and Show All before Quit, or last when
  `CommandGroup::replacing(AppTermination, vec![])` removes Quit.
- The Edit items carry AppKit's selectors (`cut:`, `copy:`, `undo:`…), so
  AppKit appends AutoFill, Dictation and Emoji & Symbols
  ([Firefox bug 1478347](https://bugzilla.mozilla.org/show_bug.cgi?id=1478347#c62)).
- Enter Full Screen, Minimize, Zoom, Bring All to Front and an unserved Help
  are AppKit's items, so AppKit adds Fill, Center, Move & Resize and Full
  Screen Tile to Window and a search field to Help.
- About *App* is AppKit's panel, filled from the bundle.

On Linux `ABOUT` opens the scene with the id `ABOUT_WINDOW`: the kit's shows
the app name in an [`AboutView`](12-patterns.md#aboutview). To add an icon, a
version and a copyright, declare `Window::new(ABOUT_WINDOW, title, content)`.

### The Window menu

Wayland has no window list ([8](08-windows.md#scenes)), so each scene window
publishes its own Window menu items when the list changes:

1. A `Window` scene has one item, `window-open:<id>`, that opens or fronts it.
2. Each open window of a `WindowGroup` has an item, `window-activate:<n>`,
   that fronts it; the one that owns the menu is checked.
3. The titles are the ones the scene declared; `set_title` does not change them.

### Quit

`QUIT` closes every window of the app, one by one. First each window whose
`Document` has unsaved changes comes to the front and asks, in the order they
opened; a Cancel ends the quit and the last other answer finishes it
([8](08-windows.md#documents-and-file-dialogs)).

On Linux an `Application` ends when its last main window closes, unless it
calls `launch` and `.should_terminate_after_last_window_closed(false)`. On
macOS it always keeps running, as a SwiftUI `WindowGroup` app. An app that
keeps running acts as the Finder does:

- **Linux:** a start by hand opens the first window as an `Activate` would,
  and each later `Activate` or `Open` opens a window again; the process has no
  idle expiry. With no window its menu bar stays on the bus as
  `com.canonical.dbusmenu` at `/MenuBar/app`, on the app's bus name, for the
  shell. `.windowless_menu_items(ids)` lists the items that stay enabled; the
  others show greyed. New Window opens a window; another item opens one that
  runs it, or runs on the desktop when the app owns one
  (`WindowLevel::DesktopIcon`), as the Finder's. Quit or SIGTERM ends the
  process.
- **macOS:** the menu bar serves only New Window, which opens the first window
  again, as the Dock icon does; AppKit's About, Hide and Quit keep working.
  A file the Finder opens, or a second run, opens the first window on it.

An app started with `run_window`, without scenes, ends with its window.

## Menu bar menu

`MainMenu::new(menus)` is the window's menu bar menu, a list of
`Menu::new(title, items)`; `WindowOptions::menu` gives it to the window. The
fields are public.

On Linux the kit publishes it on the session bus:

1. It exports `com.canonical.dbusmenu` at `/MenuBar/<n>`. Labels escape `_`
   as `__`; shortcuts become key lists (`Control`, `Shift`, `S`); marks become
   `toggle-type` and `toggle-state`.
2. If the compositor offers `org_kde_kwin_appmenu_manager`, the kit sends it
   the bus name and path, and Malaysia's menu bar shows the menu.
3. Without that protocol the menu is still on the bus and its shortcuts work.

What dbusmenu cannot say goes in `x-bk-*` properties, which only the kit's
menu bar reads; KDE and GNOME show the plain menu:

| `MenuItem` | Property |
|---|---|
| `MenuIcon::System(symbol)` | `x-bk-symbol` (`s`, `Symbol::name`) |
| `MenuIcon::Svg(text)` | `x-bk-svg` (`s`) |
| `MenuIcon::Swatch(color)` | `x-bk-color` (`s`, `#rrggbbaa`) |
| `MenuIcon::Image(bytes)` | `icon-data` (`ay`) for PNG; any other format `x-bk-image` (`ay`) |
| `CheckState::Minimized` | `x-bk-minimized` (`b`) |
| badge | `x-bk-badge` (`s`) |
| alternate | the sibling after its primary, `x-bk-alternate` true and `visible` false |
| `Header { label, icon, detail }` | a disabled item, `x-bk-kind` "header", `x-bk-detail` (`s`) |
| `Palette { items }` | `x-bk-kind` "palette", `children-display` "submenu"; each swatch is a child with its own id |

`LayoutItem` and `DbusMenuLayout` (`bk::extension`) are the dbusmenu types of
`GetLayout` for the shell; an app does not build them.

### Changing the menu live

The window's `MenuHandle` is a root context
(`try_consume_root_context::<MenuHandle>()`):

| Method | What it does |
|---|---|
| `update(id, \|item\| ..)` | Changes the action or submenu with that id: label, `enabled`, `check`, children |
| `set_menu_items(title, items)` | Replaces the items of the top-level menu with that title |
| `replace_items(prefix, items)` | Puts `items` where the run of actions whose id starts with `prefix` is, in the first top-level menu that has one |
| `set_hidden(id, hidden)` | Leaves the action or submenu out while `hidden` |

Each publishes only when something changed. A submenu gets an id with
`MenuItem::submenu(..).with_id(id)`. From a component, these hooks publish only
when their value changes:

| Hook | Changes |
|---|---|
| `use_menu_enabled(id, enabled)` | `enabled` of an action or a submenu |
| `use_menu_label(id, label)` | The label of an action or a submenu |
| `use_menu_checked(id, checked)` | The checkbox of an action |
| `use_menu_hidden(id, hidden)` | Whether an action or submenu shows; a separator left doubled or at an edge hides too, and a hidden shortcut does nothing |
| `use_submenu_items(id, items)` | The children of a submenu |
| `use_menu_update(id, value, apply)` | Any change: `apply: fn(&mut MenuItem, &T)` runs when `value` changes |

## Undo

`use_undo(state)` wraps a `State<T>` (`T: Clone`) and returns its
`UndoManager<T>`, which is `Copy`.

| Method | What it does |
|---|---|
| `set(value)` | Pushes the current value on the undo stack, clears the redo stack and writes `value` |
| `undo()`, `redo()` | Moves one value back or forward; nothing on an empty stack |
| `can_undo()`, `can_redo()` | Whether each stack has values |

`use_undo` also handles `UNDO` and `REDO` and disables their items while their
stack is empty. A write straight to the `State` bypasses the history. The
stack keeps the last 100 records; older ones fall off the front.

## Settings and restoration

Settings are user preferences; restoration is the state found again after a
restart (the selected pane, a search). Both are a struct with `Serialize`,
`Deserialize` and `Default`, stored as TOML. To derive them, the app adds
`serde = { version = "1", features = ["derive"] }`.

| Function | File |
|---|---|
| `use_app_storage(key, default)` | `key` of `<app_id>.domain`; any `T` with `Serialize`, `Deserialize`, `Clone` and `PartialEq`; returns a `State<T>` that saves the key when the value changes |
| `load_defaults::<T>(app_id)` | The app's domain, `<app_id>.domain` ([4](04-appearance-and-tokens.md#preferences)); with `#[serde(default)]` on `T`, a key of another type takes its default and the others stay |
| `use_defaults::<T>(app_id)` | The same; returns a `Memo<T>` that reloads when the domain changes |
| `set_default(app_id, key, &value)` | The same; saves one key and keeps the others |
| `use_watched(files, load)` | `.domain` files, such as Malaysia's and `appearance.domain`; returns a `Memo<T>` of `load()` that runs again when one of them changes |
| `read_toml::<T>(path)`, `write_toml(path, &value)` | Any path, such as the saved state |

- `use_app_storage` is SwiftUI's `@AppStorage`: every view and window of the
  app that asks for the same key shares one value. A change is written 300 ms
  later, with the other changes of that moment, and the app writes what is
  left when it quits. A change that could not be written waits for the next
  one. The value reloads when the file changes, unless a change of its own is
  still waiting. It uses the running app's id; before an app
  runs, as in a test, the value lives in memory
  ([`app_storage.rs`](../../crates/bk/examples/app_storage.rs)).
- Settings go through `ctappearance::preferences`
  ([4](04-appearance-and-tokens.md#preferences)): one writer saves each key
  and keeps the others. A missing domain gives `T::default()`. A file that
  does not parse logs a warning and gives the last settings that parsed
  (`<file>.bak`, which each save and the watcher keep); the next save copies
  the broken text to `<file>.broken` and saves over it from those settings,
  or from none.
- The app's domain sits with the desktop's, in `config_dir()`, as macOS keeps
  every app's in `~/Library/Preferences`. A `<app_id>.domain` left in the
  app's settings folder by an older kit moves there the first time it is read.
  Saved state stays in the app's own folder:

  | System | State |
  |---|---|
  | Linux | `$XDG_DATA_HOME/<app_id>/` |
  | macOS | `~/Library/Application Support/<app_id>/` |

- `use_defaults` and `use_watched` reload when their domains or the
  appearance change.

On Linux the kit saves and restores the window size and the maximized state
([8](08-windows.md#window-options)); on macOS it does not.

## Updates from another thread

State belongs to the window's thread. A thread that watches D-Bus, a file or a
socket hands its values over with `use_published`, or asks for a redraw with
`use_wake`:

```rust
// ✗ a mailbox, a wakeup and a closure written by hand in every hook
// ✓
let focus = use_published(None, |focus| watch_focus(move |next| focus.send(next)));
let revision = use_wake(|wake| watch_theme(move || wake.wake()));
```

| Function | Effect |
|---|---|
| `use_published(initial, start)` | Returns a `State<T>`; `start` runs once with a `Publisher<T>` |
| `Publisher::send(value)` | From any thread, sets the state on the window's thread if it changed; a burst shows only the last value |
| `use_wake(start)` | Runs `start` once with a `WakeHandle`; each `wake()` renders the component again. Returns the wake count, as a cache key |
| `use_task(id, initial, work)` | SwiftUI's `.task(id:)`: runs `work(id)` on its own thread when `id` changes and returns its result as a `State<T>`; while it runs, only the latest new `id` waits, and a result for an `id` that changed since is dropped |
| `task_cancelled()` | Swift's `Task.isCancelled`: inside `work`, the `AtomicBool` that turns true once a new `id` arrives or the view goes away; off a task thread it never does |

Work that blocks (a disk, a child process) goes in `use_task`, so the window
never waits for it. `work` is a `fn`, not a closure: `id` holds all it reads, so
a result always matches the `id` that asked for it
([`folder_task.rs`](../../crates/bk/examples/folder_task.rs)):

```rust
// ✗ a thread, a ticket and a publisher written by hand for each value
// ✓
let count = use_task(folder.clone(), None, |folder| Some(fs::read_dir(folder).ok()?.count()));
```

Long work checks `task_cancelled()` and returns early, so leaving a view or
asking again does not leave a walk running:

```rust
// ✗ every new id queues behind a walk of the whole home that nobody reads
// ✓
let cancelled = task_cancelled();
let count = fs::read_dir(folder).ok()?.take_while(|_| !cancelled.load(Ordering::Relaxed)).count();
```

`T` is `Clone + PartialEq + Send`. The hooks stop listening when the component
goes away, and follow the rules of hooks.

## Single instance

`launch(app_id)` makes the first run of the app the only one. Call it in
`main`, before `run()`:

```rust
let instance = match launch("com.example.notes") {
    Ok(Launch::Forwarded) => return Ok(()),
    Ok(Launch::Primary(instance)) => Some(instance),
    Err(_) => None,
};
```

On Linux it follows `org.freedesktop.Application`:

1. `launch` reads the command line as GApplication does: each argument that
   does not start with `-` is a file. A path becomes a `file://` URI; text with
   a scheme (`https:`) stays as is.
2. It exports `org.freedesktop.Application` at the path made from `app_id`
   (`/com/example/notes`) and asks for the bus name `app_id`.
3. If the name is free, it returns `Launch::Primary(Instance)`.
4. Otherwise it calls `Open(uris)`, or `Activate` without files, on the owner,
   with its `XDG_ACTIVATION_TOKEN`, and returns `Launch::Forwarded`; the app exits.
5. In the first process, call `instance.listen()` once from a component (for
   example in `use_hook`). `Activate` fronts the window, `Open(uris)` hands each
   URI to `on_open_url` ([8](08-windows.md#documents-and-file-dialogs)) and
   activates, and `ActivateAction(name)` dispatches `name` to `use_menu_action`
   and fronts the window with the caller's activation token. With several
   windows open the one used last takes the request. With no window
   open it acts as an item of the windowless menu bar ([Quit](#quit)).
   A window that can start on a file takes it with
   `instance.take_open(|url| ..)` before `listen`, so that the first window is
   already the one asked for.

**Started by D-Bus.** With `DBusActivatable=true` in its desktop file, the bus
starts the app with the `Exec` of its D-Bus service file
([Desktop Entry, D-Bus Activation](https://specifications.freedesktop.org/desktop-entry/latest/dbus.html)),
which by GLib's convention ends in `--gapplication-service`.
`instance.service()` reports it, and `run()` opens no window until the first
`Activate`, `Open` or `ActivateAction`. The process quits 10 s after its last
window closes unless another opens, or never for an app that keeps running
([Quit](#quit)).

An app that serves its own D-Bus interface (`org.freedesktop.FileManager1`)
starts it in `main`, before `run()`. Its handler calls
`instance.open(uris, token)` from any thread, which acts as a forwarded `Open`.

Without a session bus, `launch` returns `Err` and the app runs without a
single instance.

On macOS `launch` takes an exclusive lock on `$TMPDIR/<app_id>.lock` and
listens on `$TMPDIR/<app_id>.sock`. A second run connects, which activates the
first, sends its files and returns `Launch::Forwarded`; it forwards no action.
`launch` returns `Err` when the socket path is too long (about 100 bytes). The
system drops the lock when the process ends. Files the Finder opens reach
`on_open_url` through the app delegate; `--gapplication-service` changes nothing.

## Status item

`StatusItem` is an icon with a menu in the desktop's status area.
`WindowOptions::status_item` publishes it with the window; its items are fixed
when the window opens:

```rust
let icon = StatusItem::new("mail", "Mail", "mail-unread")
    .items(vec![MenuItem::action("new", tr!("new-message"))]);
Application::new("com.example.mail")
    .window("Mail", inbox)
    .options(|window| window.status_item(icon))
    .run()
```

| Item | What it is |
|---|---|
| `StatusItem::new(id, title, icon_name)` | `id` and `title` for the host; `icon_name` from the icon theme |
| `.items(items)` | Its menu; each item reaches `use_menu_action` with its id |
| `STATUS_ITEM_ACTIVATE` | The action id (`"status-item.activate"`) sent when the icon is clicked |
| `Pixmaps` | The `IconPixmap` type of the specification (`bk::extension`); the kit sends it empty |

- **Linux:** [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest/).
  The kit exports `org.kde.StatusNotifierItem` at `/StatusNotifierItem` on its
  own connection, named `org.kde.StatusNotifierItem-<pid>-<n>`, with its menu
  as dbusmenu, and registers with `org.kde.StatusNotifierWatcher`, again when
  the watcher restarts. It uses `org.kde.*`, as KDE,
  libayatana-appindicator and waybar do, not the specification's `org.freedesktop.*`.
- **macOS:** an `NSStatusItem` that lives as long as its window. `icon_name` is
  an `NSImage.imageNamed` drawn as a template; without one the button shows
  `title`. With items a click opens the menu; without items it sends
  `STATUS_ITEM_ACTIVATE`.

## Notifications

`notifications::post(notice, clicked)` posts a notification on a background
thread.

| `Notification` field | What it is |
|---|---|
| `app_name: &'static str` | The app name the server shows |
| `desktop_entry: &'static str` | The `desktop-entry` hint, so the server finds the icon |
| `summary`, `body` | The text |
| `action` | The label of the default action |

`clicked: FnOnce(Option<String>)` runs when the user clicks the notification,
never if it closes unclicked.

- **Linux:** `org.freedesktop.Notifications`. `clicked` gets the server's
  xdg-activation token, to front the window. Without a server, `post` logs a
  warning.
- **macOS:** `UNUserNotificationCenter`; the first call asks permission.
  `clicked` gets `None` and the system fronts the app. The bundle gives the
  name and icon, so `app_name`, `desktop_entry` and `action` are unused. A
  process without a bundle identifier (`cargo run`) cannot post: run it from an
  `.app` bundle.

`play_event_sound(name)` plays a freedesktop sound theme sound
(`"message-new-email"`) with `canberra-gtk-play`, or on macOS the `NSSound`
of that name (`"Glass"`).

## Secrets

`Secrets` is the Secret Service (`org.freedesktop.secrets`) on Linux and the
login Keychain on macOS.

| Item | What it does |
|---|---|
| `Secrets::open()` | Opens a session; returns `Result<Secrets, Error>` |
| `search(&attributes)` | Finds items by attributes (`HashMap<&str, &str>`); unlocks locked ones |
| `secret(&item)` | Reads the secret as `Zeroizing<Vec<u8>>` |
| `create(label, &attributes, secret)` | Creates an item in the default collection, replacing one with the same attributes |
| `set_secret(&item, secret)` | Changes the secret |
| `delete(&item)` | Deletes the item |

An `Item` has a `path`, a `label` and its `attributes`. The copies the kit
makes are zeroed.

- **Linux:** a locked keyring shows its own prompt, and the call waits until
  the person answers, as libsecret and the Keychain do: call it from a thread.
  `Error::Locked` means they dismissed the prompt. `Error::Bus` wraps any other
  D-Bus error. Secrets travel in plain over the user's session bus.
- **macOS:** each item is a generic password whose account is the label and
  whose service holds the attributes; `search` filters the kit's items, and
  `Item::path` is the same for all. `Error::Keychain` holds the `OSStatus`;
  `Locked` does not occur.

## Portals

`bk::portal` talks to `org.freedesktop.portal.Desktop` on Linux. The calls are
`async`: run them with `spawn` from a component, so the portal's dialog hangs
from its window and the app it opens can take the focus. Failures log a
warning.

| Function | Linux portal | macOS |
|---|---|---|
| `open_files(title, multiple, directory)` | `FileChooser.OpenFile`; `Option<Vec<PathBuf>>`, `None` if cancelled | `NSOpenPanel` |
| `save_file(title, current_name)` | `FileChooser.SaveFile`; `Option<PathBuf>` | `NSSavePanel` |
| `open_uri(uri, ask)` | `OpenURI`; `ask` lets the user pick the app | `NSWorkspace` |
| `open_file(path, ask)` | `OpenURI.OpenFile` with the file's descriptor, which a sandbox lets through; `ask` shows the app chooser | The default app |
| `print_file(path, title)` | `Print.PreparePrint`, then `Print` with the descriptor; Cancel prints nothing | The default app with the print event |
| `set_desktop_image(path)` | `Wallpaper.SetWallpaperFile`, `set-on` `background`, no preview | `NSWorkspace`, every screen |
| `notify(id, title, body)` | `Notification.AddNotification` | A banner with `id` ([Notifications](#notifications)) |
| `compose_email(paths)` | `Email.ComposeEmail` with `attachment_fds`; a file that cannot be opened cancels it | `NSSharingService` `composeEmail` |

For filters, a start folder or a sheet, use `FileDialog`
([8](08-windows.md#documents-and-file-dialogs)).

`file_uri(path)` turns a path into a `file://` URI escaped like GLib;
`file_path(uri)` does the reverse and returns `None` for other schemes.

`activation_token(app_id)` asks the compositor for an
[xdg-activation](https://wayland.app/protocols/xdg-activation-v1) token tied to
the window's latest input. Hand it to an app you launch, in its
`XDG_ACTIVATION_TOKEN` or as `activation-token` in the `platform_data` of
`org.freedesktop.Application.Open`, so the compositor gives it the focus. Call
it from an event handler and await it in `spawn`. It returns `None` without
xdg-activation, and always on macOS.

## Starting another app

`simple`'s `launch` feature starts an app from its desktop entry
([4](04-appearance-and-tokens.md#desktop-entries)). It is Linux's
`NSWorkspace.openApplication(at:configuration:)`.

| Function | What it does |
|---|---|
| `launch::launch(&entry, action, files, token)` | Calls `Open`, `Activate` or `ActivateAction` of `org.freedesktop.Application` when the entry is `DBusActivatable`; else, or when D-Bus cannot start it, runs its `Exec` in its `Path`. An app that does not answer in 25 s is an error, as its `Exec` would open the files twice. It gives the processes it started, none when D-Bus started the app |
| `launch::spawn(&mut command, app_id, token)` | Spawns any program of an app the same way: its focus token in the environment, and a systemd scope of its own |

Both block on D-Bus: call them from a thread, with the token of
`portal::activation_token`, and wait for each process they give. Without a
token they remove the caller's own, which is spent. The scope is
`app-malaysia-<app id>-<pid>.scope`, as systemd's
[Desktop Environment Integration](https://systemd.io/DESKTOP_ENVIRONMENTS/)
asks: a program left in the unit of the app that started it ends with that
unit. Without a systemd user manager the program stays there and a warning is
logged. When the caller's own output goes to the journal (`JOURNAL_STREAM`),
the program's goes there too, under its app id:
`journalctl --user -t <app id>`.

```rust
let token = portal::activation_token("org.gnome.TextEditor");
spawn(async move {
    let token = token.await;
    std::thread::spawn(move || {
        for mut child in launch(&entry, None, &files, token.as_deref()).unwrap_or_default() {
            let _ = child.wait();
        }
    });
});
```

## Recent files

`simple`'s `recents` feature reads and writes
`$XDG_DATA_HOME/recently-used.xbel`, the
[Desktop Bookmark](https://www.freedesktop.org/wiki/Specifications/desktop-bookmark-spec/)
file GTK keeps, as GLib does.

| Function | What it does |
|---|---|
| `recents::read()` | Every `Bookmark`: its URI, MIME type, dates and the apps that used it |
| `recents::listed(&bookmarks, now, application)` | What GTK lists: used by some app in the last 30 days, last used first; private ones only for the `application` that registered them |
| `recents::change(change)` | Rewrites the file with `add` or `forget_folders` applied; one it cannot read whole stays as it is |

## Disks

`simple`'s `disks` feature talks to
[UDisks2](https://storaged.org/doc/udisks2-api/latest/) on the system bus the
caller opens, whose method timeout must leave the user time to answer polkit.

| Function | What it does |
|---|---|
| `disks::disks(&bus)` | Each file system UDisks2 does not hide, as a `Disk`; `system` marks an internal one, and `uuid` finds the same one again on another cable or port |
| `disks::mount`, `disks::unmount` | One file system, by `Disk::id` |
| `disks::mount_read_only(&bus, id)` | The same, with the mount option `ro`: to copy from a disk without changing it |
| `disks::eject(&bus, id, force)` | Unmounts every file system of the drive, then ejects a disc or powers the drive off |
| `disks::mounted_on_drive(&bus, id)` | How many mounted file systems share the drive, to ask before ejecting |
| `disks::follow(&bus, changed)` | Mounts what asks to be mounted and calls `changed` after each disk that comes or goes |

## The Trash

`bk::trash` moves files to the Trash and back. On Linux it follows the
[freedesktop Trash spec 1.0](https://specifications.freedesktop.org/trash-spec/1.0/);
on macOS `trash_item` is `NSFileManager.trashItem(at:resultingItemURL:)`.

| Function | What it does |
|---|---|
| `trash_item(path)` | Moves `path` to the Trash; returns where it lies there |
| `trash_directory()` | The home trash's folder of items: `$XDG_DATA_HOME/Trash/files`, `~/.Trash` on macOS |
| `trash_directories(volumes)` | The home trash, then this user's trash on each volume mounted at `volumes` |
| `original_path(trashed)` | Where an item came from, read from its `.trashinfo`; `None` on macOS |
| `put_back(trashed, original)` | Moves it back, making the folders; never replaces a file |
| `empty_trash(directory)` | Deletes each item, then its `.trashinfo` and `directorysizes`; an item that cannot go keeps none of the rest from going, and its error comes back |
| `purge_trash(directory, before)` | Deletes the items trashed before `before`, as Finder's «Remove items from the Trash after 30 days» |
| `has_items(directory)` | Whether a trash holds anything but Finder's `.DS_Store` |

On Linux a file goes to the home trash when it lies on the home's device, and
records its absolute path. On another volume it goes to `$topdir/.Trash/$uid`,
only if `.Trash` is a sticky directory and not a symlink, else to
`$topdir/.Trash-$uid`, and records its path from `$topdir`. The `.trashinfo` is
claimed with `O_EXCL` before the move, so two apps never take the same name; a
taken name is numbered before its extension (`nota 2.txt`). `original_path`
refuses a `..` and an absolute path in a volume's trash, and `empty_trash`
never deletes a disk mounted inside the trash. `trash_directories` lists a
volume's trash only when it and its `files/` are real folders of this user, so a
symlink a disk carries never points Empty Trash elsewhere; on macOS it is
`$topdir/.Trashes/$uid`, where `NSFileManager` puts the volume's items.

## Search

`bk::search` finds files by name, tag and kind. On Linux it asks Haibara,
Malaysia's search service, `org.malaysia.Haibara1` on the session bus; on macOS it runs an
`NSMetadataQuery`, so the answer is Spotlight's. The client lives in the kit
because every app can search, while the index lives in one service per user.

| Item | What it does |
|---|---|
| `Query { text, mode, kinds, tag, predicate, scope }` | Names holding every word of `text` (`Match::Contains`) or starting with it (`Match::Prefix`), case and accents ignored; of any of `kinds`; carrying `tag`; meeting `predicate`; under `scope`, or everywhere indexed for `None` |
| `Query::parse(text)` | A query from Spotlight's syntax, or a `ParseError` with what broke and where |
| `Predicate`, `Comparison`, `Value::text`, `escape` | The predicate as data, to build one in code; `to_string()` gives the syntax back |
| `MetadataQuery::start(&query, on_update)` | Runs the query; `on_update` gets `Added`, `Changed` and `Removed` batches, `Gathered { complete }` after the first answer, and later changes live, on a thread of the query's own. Dropping it stops the query |
| `use_metadata_query(Option<Query>)` | Hook that runs the query while it stays the same and keeps its results, live, in a `State` on the window's thread |
| `tags(scope)` | The tags in use under `scope`; `None` when the service cannot answer for all of it |
| `folder_sizes(folders)` | Each folder's size, size on disk and item count from the index; `None` for a folder it does not cover, and always on macOS, where Spotlight keeps no totals |

`start` never blocks: it connects and asks on its own thread, and a missing
service or a refused query arrives as `Update::Failed`. D-Bus activation may
start the service on that first call, so every call gives up after 2 s and
the app falls back, as Finder's search never stays blank. `complete: false`
means the index does not cover the whole scope yet: the app walks what is left.
On macOS an empty answer under a scope is `complete: false`, as Spotlight
answers the same for a folder it does not index.

```rust
let found = use_metadata_query((!typed.is_empty()).then(|| Query { text: typed, ..Query::default() }));
```

A predicate follows Spotlight's syntax: `attribute == "pattern"cdw`, where
`*` and `?` are wildcards and `c`, `d` and `w` ignore case, ignore accents
and match at word starts; `!=`, `<`, `<=`, `>`, `>=` and `InRange(attribute,
low, high)` compare numbers and dates; `&&`, `||`, `!` and parentheses join
them; `$time.today(-7)`, `$time.now(-3600)`, `$time.this_week`,
`$time.this_month`, `$time.this_year` and `$time.iso(2026-12-13)` give dates.
Malaysia's service reads `kMDItemFSName`, `kMDItemDisplayName`,
`kMDItemFSSize`, `kMDItemFSContentChangeDate`, `kMDItemContentType`,
`kMDItemContentTypeTree` (from the extension), `kMDItemUserTags`,
`kMDItemPath` and `*` (name or tag); another `kMDItem…` attribute matches
nothing there. On macOS Spotlight reads the predicate itself, so
`kMDItemTextContent` searches contents. A query is at most 4096 bytes, 128
comparisons and 32 levels deep.

```rust
let recent_pdfs = Query::parse(r#"kMDItemContentTypeTree == "com.adobe.pdf" && kMDItemFSContentChangeDate >= $time.today(-7)"#)?;
```

The whole program is [`search_files`](examples/lists.md#search-files-by-name).

## Clipboard

The kit serves Freya's clipboard over `wl_data_device` on Linux and
`NSPasteboard` on macOS. Add `freya-clipboard` to the app's `Cargo.toml`:

```rust
use freya_clipboard::prelude::Clipboard;

let copied = Clipboard::set("text".to_string());
let pasted: Result<String, ClipboardError> = Clipboard::get();
```

Both read a root context, so call them in a component or an event handler.
Without a clipboard they return `ClipboardError::NotAvailable`. Text fields
already copy, cut and paste ([6](06-text-and-editing.md)).

### Typed clipboard

`bk::pasteboard` copies more than text, as `NSPasteboard` and SwiftUI's
`Transferable` do. `Pasteboard::general()` is the system clipboard and
`Pasteboard::named("name")` a private board
([example](examples/files-and-menus.md#copy-paste-and-drag)).

```rust
use bk::drag::DragPayload;
use bk::pasteboard::Pasteboard;

let board = Pasteboard::general();
board.copy(&DragPayload::Html { text: "Hello".into(), html: "<b>Hello</b>".into() });
let text: Option<String> = board.paste();
let anything: Option<DragPayload> = board.paste();
```

`copy` replaces the board and returns false when the platform cannot hold the
type. `paste` reads the richest item (files, image, rich text, text) and gives
`None` when it is not a `T`. An app type implements `Transferable` (`payload`
and `from_payload`) to travel as one of the `DragPayload` shapes.

| Payload | macOS (`NSPasteboard`) | Linux |
|---|---|---|
| `Text` | `public.utf8-plain-text` | the Wayland clipboard |
| `Html { text, html }` | both types | `text/html` and the text |
| `Image(png)` | `public.png` and `public.tiff`; a TIFF alone reads as PNG | not held: `copy` returns false |
| `Files(paths)` | one `public.file-url` item per path, with the path as text | `text/uri-list`, `x-special/gnome-copied-files` (a copy) and the paths as text |
| a named board | private to the process, shared with others that use the name | not held: false and `None` |

Linux reads files (copy or cut is not kept), then text, up to 16 MiB; macOS
has no cap.

## Drag and drop

Files dropped on a window arrive as Freya file events. On macOS the content
view is the `NSDraggingDestination` ([18](18-platform.md#the-macos-runner)).

1. While a drag is over the window, every element with
   `on_global_file_hover` gets the cursor position. On Linux its `file_paths`
   holds the dragged files once the source has sent their list, which can take
   a moment after the first hover; on macOS it is empty.
2. On drop, the kit turns each `file://` URI of the `text/uri-list` offer (the
   file URLs on macOS) into a path and sends one `on_file_drop` per path to the
   element under the cursor; its `file_paths` holds that path.
3. `on_global_file_hover_cancelled` fires when the drag leaves and after a
   drop's last `on_file_drop`; `CollectionView` and `Table` act on the drop
   then.

```rust
rect().on_file_drop(move |event: Event<FileEventData>| {
    if let Some(path) = event.file_paths.first().cloned() {
        open(path);
    }
})
```

Only files are received. Dragging out and the image well are in
[5. Controls](05-controls.md).

Next: [14. Animations](14-animations.md).
