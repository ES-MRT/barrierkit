# Lists and tables

Many things of one kind: rows a person reads, chooses and scrolls through.

For three or four views that never scroll, [a loop](state.md#draw-a-list-of-things)
is enough. For more, use `List`: it draws only the rows in sight.

## Draw each row your way

A list of messages with a picture, a subject and a count, over a table with a switch
in each row.

![A window called List rows with three messages, each with a round picture and a red count, over a table of services with switches](../assets/examples/list_rows.webp)

- **Program:** [`list_rows.rs`](../../../crates/bk/examples/list_rows.rs)
- **In SwiftUI:** `List(selection: $selected) { ForEach(mail) { MailRow($0) } }` and `TableColumn("Enabled") { Toggle(…) }`

| Do this | What happens |
|---|---|
| Press a message | Its row turns blue and its text white |
| Press ↓ | The next one is chosen |
| Turn a service on | The switch moves, and the row is not chosen |

**How it works**

1. `List::new("Mail", names)` takes one text per row. It sets how many rows there are
   and what a screen reader says.
2. `.row(|index| view)` draws the row. `Text` takes the color of the row by itself, so
   it turns white on a chosen one.
3. `.selection(selected)` lets the person choose. The state holds the numbers of the
   chosen rows, because there can be several.
4. `.cell(1, …)` does the same for one column of a `Table`. A control inside stops the
   press with `event.stop_propagation()`; without it, a click on the switch would also
   choose the row.
5. All rows have one height. A `List` takes it from its first row. A `Table` needs it
   written: `TableStyle { row_height, ..style }`.

**Read more:** [Views in rows and cells](../11-views.md#views-in-rows-and-cells),
[List row modifiers](../11-views.md#list-row-modifiers)

## Show a hundred thousand rows

A table and a grid of icons with 100,000 files each. They open at once and scroll
without waiting, because only what is in sight exists.

![A window called Visible rows with a table of files beside a grid of file icons, and a text that says which ones are on screen](../assets/examples/visible_rows.webp)

- **Program:** [`visible_rows.rs`](../../../crates/bk/examples/visible_rows.rs)
- **In SwiftUI:** `.onScrollTargetVisibilityChange(idType: File.ID.self) { … }` and `TableColumn("Size", value: \.size)`

| Do this | What happens |
|---|---|
| Scroll the table or the icons | The text at the top says which rows are on screen |

**How it works**

1. `.rows(…)` gives only the names. `.value(1, |row| …)` makes the text of the second
   column, and `.icons(…)`, the picture, when a row comes into sight.
2. `.on_scroll_target_visibility_change(|rows| …)` says which rows are on screen. A
   real app reads sizes or makes thumbnails for those and for no others.
3. `CollectionView` is the same idea in a grid, with `.items`, `.icons` and
   `.item_info`.

**Change it:** set `ROWS` to 1,000,000.

**Read more:** [`Table`](../11-views.md#table),
[`CollectionView`](../11-views.md#collectionview)

## Scroll to a place

A long list with buttons that go to the top, to the bottom or to one row.

![A window called Scroll position with four buttons, a text that says the offset and the rows around Row 40](../assets/examples/scroll_position.webp)

- **Program:** [`scroll_position.rs`](../../../crates/bk/examples/scroll_position.rs)
- **In SwiftUI:** `.scrollPosition($position)` with `position.scrollTo(id: "row-40", anchor: .center)`

| Do this | What happens |
|---|---|
| Press **Row 40** | Row 40 jumps to the middle |
| Press **Bottom, animated** | The list travels to the end |
| Scroll by hand | The text changes to **by the user: true** |

**How it works**

1. `.id("row-40")` gives a row a name.
2. `.scroll_position(position)` ties the view to a state. Set it to
   `ScrollPosition::id(…)`, `::edge(…)` or `::at(x, y)` and the view goes there.
   When the person scrolls, the state follows.
3. Set it inside `with_animation(…)` and it travels instead of jumping.
4. `use_scroll_controller()` does the same from a handle, when there is no state to
   keep.
5. `.on_scroll_geometry_change` and `.on_scroll_phase_change` say how far it is and
   whether it is moving.

**Read more:** [Scrolling](../05-controls.md#scrolling)

## Search files by name

A search field that lists the files of the computer as you type.

![A window called Search Files with a search field over the paths of the files it found](../assets/examples/search_files.webp)

- **Program:** [`search_files.rs`](../../../crates/bk/examples/search_files.rs)
- **In SwiftUI:** an `NSMetadataQuery` with a predicate on the name

| Do this | What happens |
|---|---|
| Type a word | Up to 20 files with that word in their name appear |

**How it works**

1. `Query { text: typed, ..Query::default() }` says what to look for. With an empty
   field there is no query: `None`.
2. `use_metadata_query(query)` asks the system and keeps the answer in a state. When a
   new file matches, it appears by itself.
3. The app does not read the disk. On Linux the answer comes from Haibara, Malaysia's
   search service; on macOS, from Spotlight.

On a Linux desktop without Haibara the list stays empty.

**Change it:** ask for one kind of file with the `kinds` field.

**Read more:** [Search](../13-app.md#search)

## See also

- [A list whose rows open pages](toolbars-and-sidebars.md#go-into-a-page-and-back)
- [A list with a toolbar](toolbars-and-sidebars.md#add-buttons-to-the-title-bar)
