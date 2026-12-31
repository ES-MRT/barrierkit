# Toolbars and sidebars

How a person moves around an app: buttons at the top, a list of places at the side
and pages that open over each other.

## Which one do you need?

| Your app has | Use |
|---|---|
| One page and a few actions | A `Titlebar` with buttons |
| A few places a person goes back to | `SplitView` with a `Sidebar` |
| Places, a list in each and one thing in sight | A `SplitView` with a middle column |
| Details of what is chosen | An inspector at the right |
| Pages that lead to other pages | `NavigationStack` |
| A few pages in order, as a welcome | `PageView` |

## Add buttons to the title bar

A list of tasks under a bar with two buttons.

![A window called Tasks with a list of four tasks and the buttons Add and More on one piece of glass](../assets/examples/tasks_list.webp)

- **Program:** [`tasks_list.rs`](../../../crates/bk/examples/tasks_list.rs)
- **In SwiftUI:** `NavigationStack { List { … }.navigationTitle("Tasks").toolbar { … } }`

**How it works**

1. The window draws [its own bar](windows.md#draw-your-own-title-bar):
   `WindowStyle::HiddenTitleBar` and a `Titlebar`.
2. `.toolbar(ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, …))` adds the
   buttons.
3. `ToolGroup` joins buttons that go together on one piece of glass.
4. `IconButton::new(Symbol::Plus, "Add")` shows only the symbol. The text is its name
   for a screen reader and for the menu it moves to when the window is narrow.
5. Each row is a `Label`: a symbol and a text.

**Change it:** give **Add** an `.on_press(…)`, and keep the tasks in a state.

**Read more:** [Title bars](../09-titlebars.md#titlebar)

## Say what each button is for

A mail window with a back button, a title in the center, a search button and a button
for a new message. You say what each is for; the kit finds its place.

![A window called Mail with back and forward buttons, the title Drafts, a search button and a plus button](../assets/examples/toolbar_items.webp)

- **Program:** [`toolbar_items.rs`](../../../crates/bk/examples/toolbar_items.rs)
- **In SwiftUI:** `.toolbar { ToolbarItem(placement: .navigation) { … }; ToolbarSpacer(.flexible); … }`

| Do this | What happens |
|---|---|
| Press the plus | The page changes to **Drafts**, and back lights up |
| Press back | It returns to **Inbox** |

**How it works**

| Placement | For | Where it goes |
|---|---|---|
| `Navigation` | Moving around | At the start, after the lights |
| `Principal` | What the window shows | In place of the title |
| `Automatic` | Other actions | At the end |
| `PrimaryAction` | The main action | Last |

1. `ToolbarSpacer::flexible()` pushes apart what is before it and what is after it.
2. `History` remembers the pages, and `NavigationButtons` moves through it.
   `history.write().push("Drafts")` goes to a new page.

When the window is too narrow, the buttons that do not fit go to a menu at the end.

**Read more:** [Title bars](../09-titlebars.md#titlebar),
[`NavigationButtons`](../11-views.md#navigationbuttons)

## Add a sidebar

A notes app with three places at the side. This is the shape of most apps of the
desktop.

![A window called Notes with a glass sidebar that holds All Notes, Recent and Starred, and the text No Note Selected](../assets/examples/notes_sidebar.webp)

- **Program:** [`notes_sidebar.rs`](../../../crates/bk/examples/notes_sidebar.rs)
- **In SwiftUI:** `NavigationSplitView { List { … } } detail: { … }`

| Do this | What happens |
|---|---|
| Press **Recent** | Its row is chosen |
| Drag the edge of the sidebar | It gets wider or narrower |
| Press the button beside the lights | The sidebar hides and comes back |

**How it works**

1. `SplitView::new(sidebar, detail)` puts one beside the other.
2. Each `SidebarItem` has `.tag(page, 0)`: the state that says which one is chosen, and
   its own number. Read `page` to draw the page.
3. `.traffic_lights(true)` on the sidebar makes room for the lights over it, and
   `.with_sidebar(true)` on the bar tells it that a sidebar is there.
4. `ContentUnavailableView` fills an empty page with a symbol and a text. Show one
   always: an empty window looks broken.

**Read more:** [Sidebar](../10-sidebar.md)

## Mark a row of the sidebar

A dot beside each mailbox, that turns white on the chosen row so it can still be
seen.

![A window called Mail with the mailboxes Inbox, Drafts and Sent, each with a dot at its right](../assets/examples/sidebar_badge.webp)

- **Program:** [`sidebar_badge.rs`](../../../crates/bk/examples/sidebar_badge.rs)
- **In SwiftUI:** an `.overlay(alignment: .trailing) { Circle() }` on the row

**How it works**

1. `Dot` is a view of its own that lies over the row, with an absolute place at the
   right.
2. `is_emphasized()` says whether the sidebar has the keyboard. With it, the chosen row
   is blue, so the dot takes `on_accent`; without it, the row is gray.
3. `.interactive(false)` lets a click go through the dot to the row.

For a count, use the row's own `SidebarItem::badge`.

**Read more:** [Sidebar](../10-sidebar.md)

## Show three columns

Places, notes and the note: each column chooses what the next one shows.

![A window with a sidebar, a column with three notes and the title Trip to Lisbon in the last column](../assets/examples/three_columns.webp)

- **Program:** [`three_columns.rs`](../../../crates/bk/examples/three_columns.rs)
- **In SwiftUI:** `NavigationSplitView { sidebar } content: { notes } detail: { note }`

| Do this | What happens |
|---|---|
| Press a note in the middle | The title and the page change |

**How it works**

1. `.content(view)` on the `SplitView` adds the middle column.
2. The bar goes in the last column, and its title is the note.
3. The notes are plain rows with `.on_press`. In a real app use a
   [`List`](lists.md#draw-each-row-your-way): it also answers to the arrow keys.

**Read more:** [Sidebar](../10-sidebar.md#splitview)

## Show details at the right

A photo window with an inspector that opens and closes. The photo goes on under the
glass of the sidebar.

![A window called Photos with red and blue bands that continue under the glass sidebar, and an inspector at the right](../assets/examples/inspector.webp)

- **Program:** [`inspector.rs`](../../../crates/bk/examples/inspector.rs)
- **In SwiftUI:** `.inspector(isPresented: $shown) { … }` and `.backgroundExtensionEffect()`

| Do this | What happens |
|---|---|
| Press the button at the right of the bar | The inspector slides out and in |

**How it works**

1. `.inspector(view, shown)` adds the right column. The button only changes the state.
2. `.background_extension(view)` draws the same bands behind the sidebar, so the
   picture does not end at its edge.
3. The bar lies over the picture: both are in a `ZStack`.

**Read more:** [Background extension](../10-sidebar.md#background-extension)

## Go into a page and back

A page with a button that opens another page, which opens another.

![A window called Navigation stack with the text Detail 1 over the buttons Open next and Back](../assets/examples/navigation_stack.webp)

- **Program:** [`navigation_stack.rs`](../../../crates/bk/examples/navigation_stack.rs)
- **In SwiftUI:** `NavigationStack(path: $path) { Home().navigationDestination(for: Route.self) { … } }`

| Do this | What happens |
|---|---|
| Press **Open 1** | The page **Detail 1** takes the place of **Home** |
| Press **Back** | It returns |

**How it works**

1. `enum Route` lists the pages and what each one needs to know. `Detail(1)` is the
   detail number 1.
2. `NavigationPath` is the list of open pages, and it lives in a state of yours. Save
   it, and the app can open where it was.
3. `NavigationLink::new("Open 1", Route::Detail(1))` is a button that adds a page.
4. `use_navigation_path()` gives a page the same path, to go back with `.pop()`.

Pages change at once. Change the path inside
[`with_animation`](motion.md#open-and-close-a-detail) and they slide.

**Read more:** [`NavigationStack`](../11-views.md#navigationstack)

## Swipe through pages

Three pages with dots at the bottom, as a welcome tour.

![A window called Welcome with the text Swipe, drag or use the arrow keys over three dots](../assets/examples/pages.webp)

- **Program:** [`pages.rs`](../../../crates/bk/examples/pages.rs)
- **In SwiftUI:** `TabView(selection: $page) { … }.tabViewStyle(.page)`

| Do this | What happens |
|---|---|
| Drag sideways, press → or press a dot | The next page comes |
| Press **Start Again** on the last one | It goes back to the first |

**How it works**

1. `PageView::new("Page", page)` holds the pages, and `page` is the number of the one
   in sight.
2. Each `.page(view)` adds one. A page is any view.
3. A button changes the page by changing the state: `page.set(0)`.

**Read more:** [`PageView`](../11-views.md#pageview)

## See also

- [Windows](windows.md)
- [Lists and tables](lists.md)
