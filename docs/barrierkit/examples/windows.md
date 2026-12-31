# Windows

The frame of an app: its title bar, how many windows it opens and what kind each one
is. For what goes inside the bar, see
[Toolbars and sidebars](toolbars-and-sidebars.md).

## Which one do you need?

| You want | Do this |
|---|---|
| A plain window | Nothing: `Application::window` draws the bar |
| A bar with buttons, or a sidebar | [Draw your own bar](#draw-your-own-title-bar) |
| A picture that reaches the top of the window | [Hide the bar](#let-a-picture-fill-the-window) |
| A page that scrolls under the title | [A document window](#let-a-page-scroll-under-the-title) |
| Several windows | [Scenes](#open-more-windows) |
| A settings window | [`SettingsWindow`](#open-a-settings-window) |
| A small dark panel over a photo | [A HUD panel](#float-a-panel-over-a-photo) |

## See every kind of window

One program that opens a window in each of the eight designs of SwiftUI. Run it with
the name of one to choose.

![A window called Hello with a tall bar that holds the lights, the title and a plus button](../assets/examples/window_designs.webp)

- **Program:** [`window_designs.rs`](../../../crates/bk/examples/window_designs.rs), for
example `cargo run -p bk --example window_designs -- compact`
- **In SwiftUI:** `.windowStyle(…)`, `.toolbar { … }` and `.windowToolbarStyle(…)`

| Write | You get | Use it for |
|---|---|---|
| `title-bar` | The bar of the system, with only a title | Small windows |
| `hidden-title-bar` | The lights, with no bar | A picture or a video |
| `unified` | A tall bar with the title and the buttons in one line | Most apps |
| `unified-no-title` | The same without the title | When the content says where you are |
| `compact` | A lower bar | Tools with little room |
| `compact-no-title` | The same without the title | The same |
| `expanded` | The title above, the buttons below | Many buttons |
| `on-hover` | In full screen, the bar hides until the pointer reaches the top | Reading and video |

**How it works**

1. `.options(|window| window.window_style(…))` chooses who draws the bar: the system
   (`TitleBar`) or you (`HiddenTitleBar`).
2. `Titlebar::new().toolbar_style(…)` picks the height, and `.shows_title(false)` takes
   the title away.
3. `.size((480, 300))` is the size of the first time.

**Read more:** [Title bars](../09-titlebars.md)

## Draw your own title bar

The smallest window whose bar is yours. Every app with buttons at the top or a sidebar
begins like this one.

![A window called Notes with the text No notes yet at its top left](../assets/examples/custom_window.webp)

- **Program:** [`custom_window.rs`](../../../crates/bk/examples/custom_window.rs)
- **In SwiftUI:** `.windowStyle(.hiddenTitleBar)`

**How it works**

1. `WindowStyle::HiddenTitleBar` leaves the bar out.
2. `Titlebar::new().title("Notes")` draws the kit's own as the first view. Dragging it
   moves the window, and a double click makes it large, as in any other.
3. `rect().expanded()` fills the window. The content goes after the bar.

**Change it:** add [a button to the bar](toolbars-and-sidebars.md#add-buttons-to-the-title-bar).

**Read more:** [Window style](../08-windows.md#window-style),
[Title bars](../09-titlebars.md#titlebar)

## Let a picture fill the window

A music window whose colors reach the top edge. The lights float over them.

![A window with a purple and brown backdrop, the title Now Playing and a Play button](../assets/examples/hidden_title_bar.webp)

- **Program:** [`hidden_title_bar.rs`](../../../crates/bk/examples/hidden_title_bar.rs)
- **In SwiftUI:** `.windowStyle(.hiddenTitleBar)` over a `LinearGradient`

**How it works**

1. `Backdrop` paints the colors and gives the views over it letters that can be read,
   light or dark as the picture needs.
2. The bar lies over the content: it is in a `rect()` with an absolute place at the
   top. `.shows_title(false)` and `.toolbar_background_visibility(Visibility::Hidden)`
   leave only the lights, and the area still moves the window.
3. The content is a component, `NowPlaying`, because it must be *inside* the backdrop
   to read its colors.

**Change it:** give the backdrop a photo with `BackdropSource::Image`.

**Read more:** [Backdrop](../15-backdrops-and-media.md#backdrop)

## Put buttons over a picture

The same backdrop with a full bar: a title and two buttons on glass.

![A window called Hello with a colored backdrop and two buttons on one piece of glass at the top right](../assets/examples/titlebar_over_gradient.webp)

- **Program:** [`titlebar_over_gradient.rs`](../../../crates/bk/examples/titlebar_over_gradient.rs)
- **In SwiftUI:** `.toolbar { ToolbarItemGroup { … } }` over a `LinearGradient`

**How it works**

1. Inside a `Backdrop`, the `Titlebar` turns clear by itself.
2. `ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, …)` says what the buttons
   are for, not where they go. The kit puts the main action at the end of the bar.
3. `ToolGroup` joins its buttons on one piece of glass.

**Read more:** [Title bars](../09-titlebars.md#titlebar)

## Let a page scroll under the title

A text whose lines pass under the title as you scroll, softer near the top.

![A window called Untitled.txt with lines of text that fade under its title](../assets/examples/document_window.webp)

- **Program:** [`document_window.rs`](../../../crates/bk/examples/document_window.rs)
- **In SwiftUI:** a `ScrollView` under a `.toolbar`, with its scroll edge effect

| Do this | What happens |
|---|---|
| Scroll down | The lines pass under the title and stay readable |

**How it works**

1. The bar has no background of its own: `Visibility::Hidden`.
2. `ScrollView::new().edge_effect(true)` softens the lines that reach the top.

**Read more:** [Scrolling](../05-controls.md#scrolling)

## Know when the window is in full screen

A window with a button that enters full screen and a text that says where it is.

![A window called Full screen with the text In a window over the button Toggle Full Screen](../assets/examples/full_screen.webp)

- **Program:** [`full_screen.rs`](../../../crates/bk/examples/full_screen.rs)
- **In SwiftUI:** `View > Enter Full Screen` and `NSWindow.didEnterFullScreenNotification`

| Do this | What happens |
|---|---|
| Press **Toggle Full Screen** | The window covers the display, and the text changes |
| Press it again, or the green light | It goes back |

**How it works**

1. `WindowControls::get()` is the handle of the window: it closes it, minimizes it or
   changes its size.
2. `controls.status.read().fullscreen` is true in full screen, whichever way the
   person got there. Read it each time; a copy of your own would be wrong as soon as
   they press the green light.

**Read more:** [Focus mode](../focus-mode.md), [Window controls](../08-windows.md#window-controls)

## Open more windows

An app with three kinds of window: its main one, one inspector and one window for each
note.

![Three windows: Notes with two buttons, Inspector and Note](../assets/examples/scenes.webp)

- **Program:** [`scenes.rs`](../../../crates/bk/examples/scenes.rs)
- **In SwiftUI:** `WindowGroup { }`, `Window("Inspector", id: "inspector") { }`, `Settings { }` and `@Environment(\.openWindow)`

| Do this | What happens |
|---|---|
| Press **Open the inspector** twice | One window opens; the second time it only comes to the front |
| Press **Open note 7** | A window for that note |
| Press Ctrl+, | The settings window |

**How it works**

1. `.window(…)` is the one that opens at the start. `.scene(…)` declares others that
   wait until someone opens them.
2. `Window::new("inspector", …)` is one window at most.
   `WindowGroup::for_value("note", …, |id: u32| …)` is one for each value.
3. `use_open_window()` gives the way to open them: `.open("inspector")` by name,
   `.open_value(7_u32)` by value.
4. `Settings::new(…)` is the one of Ctrl+, and `.commands(Commands::new())` fills the
   menu bar with the standard menus.

**Read more:** [Scenes](../08-windows.md#scenes),
[Standard menus](../13-app.md#standard-menus)

## Open a settings window

A settings window as the system's: a sidebar with a search field, and a form for each
page.

![A window called General with a sidebar that has a search field, and a form with the switch Open at login](../assets/examples/settings_window.webp)

- **Program:** [`settings_window.rs`](../../../crates/bk/examples/settings_window.rs)
- **In SwiftUI:** a `NavigationSplitView` with a `Form` for each pane, in a `Settings` scene

| Do this | What happens |
|---|---|
| Type **boot** in the search field | It finds **Open at login**, though the row does not say boot |

**How it works**

1. `Pane::new(id, title, symbol, color, form)` is one page. You only write its form.
2. `PaneGroup` joins the pages that go together in the sidebar.
3. `SettingsWindow` does the rest: the sidebar, the search, back and forward.
4. `.keywords(&["launch", "boot"])` adds words that find a row.
5. `.restoration("com.example.notes")` remembers the page that was open.

**Change it:** add a second `Pane` with [your own form](controls.md#make-a-settings-form).

**Read more:** [`SettingsWindow`](../12-patterns.md#settingswindow)

## Float a panel over a photo

A small dark panel with two sliders, for adjusting something under it.

![A small dark window called Adjust with two sliders](../assets/examples/hud_panel.webp)

- **Program:** [`hud_panel.rs`](../../../crates/bk/examples/hud_panel.rs)
- **In SwiftUI:** there is no such window; AppKit has `NSPanel` with `.hudWindow`

**How it works**

1. `.hud(true)` in the options makes the window dark, a little clear, and gives its bar
   only a red light that works.
2. Give it no background: the kit already has one.

Apple keeps this look for photos, video and slides. In any other app use a plain
window.

**Read more:** [HUD windows](../08-windows.md#hud-windows)

## See also

- [Ask before closing a window with changes](files-and-menus.md#open-and-save-a-document)
- [Toolbars and sidebars](toolbars-and-sidebars.md)
