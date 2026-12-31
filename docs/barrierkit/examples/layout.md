# Arrange a window

Where each view goes, how much room it takes and what happens when there is not
enough. If rows and columns are new to you, start with
[Put views in rows and columns](start.md#put-views-in-rows-and-columns).

## Which one do you need?

| You want to | Use |
|---|---|
| Views one after another | `VStack`, `HStack` |
| Push two views to the ends of a row | `Spacer` between them |
| Names and values in straight columns | `Grid` |
| A view over another | `ZStack`, `.overlay`, `.background_view` |
| Pieces that go to the next line when they do not fit | `FlowLayout` |
| Another view when the room is small | `ViewThatFits` |
| Your own rule | the `Layout` trait |

## Line up names and values

A contact card: names on the right, values on the left, and two buttons at the ends
of a row.

![A window called Layout grid with a contact card of three rows over the buttons Reset and Save](../assets/examples/layout_grid.webp)

- **Program:** [`layout_grid.rs`](../../../crates/bk/examples/layout_grid.rs)
- **In SwiftUI:** `Grid(alignment: .leading) { GridRow { Text("Name").gridColumnAlignment(.trailing); Text(name) } }`

**How it works**

1. A `GridRow` holds the cells of one row. Each column is as wide as its widest cell,
   so everything lines up without a width written by hand.
2. `.grid_column_alignment(HorizontalAlignment::Trailing)` on a name moves its whole
   column to the right.
3. `Spacer::new()` takes the room that is left. Between the two buttons, it sends one
   to each end.
4. `.frame().width(Size::fill()).alignment(…)` makes the title as wide as the card
   and keeps its text at the left.

**Change it:** add a row to `FIELDS`. Nothing else has to change.

**Read more:** [Layout](../11-views.md#layout)

## Put views on top of others

Four ways to place views that stacks cannot do: a caption over a card, a dot on a
bell, tags that wrap and a toolbar that shrinks.

![A window called Layout layers with a caption on a blue card, a bell with a red dot, six tags in two lines, three buttons and one Actions button](../assets/examples/layout_layers.webp)

- **Program:** [`layout_layers.rs`](../../../crates/bk/examples/layout_layers.rs)
- **In SwiftUI:** `ZStack(alignment: .bottomLeading) { … }`, `.overlay(alignment: .topTrailing) { … }`, a custom `Layout` and `ViewThatFits(in: .horizontal) { … }`

**How it works**

1. `ZStack` draws its children one over another. Put the largest one first: it sets
   the size.
2. `.overlay(alignment, view)` puts a view over another, and `.background_view`,
   behind it. The bell alone sets the size; the dot and the circle do not move it.
3. `Flow` is a layout of its own. The kit gives it the room and the size of each
   piece, and it answers where each one goes. The kit already has
   [one like it](#wrap-tags-and-move-them); this one shows how to write yours.
4. `ViewThatFits` shows the first candidate that fits. Each says how much room it
   needs: with 320 points there is room for three buttons, with 120 only for
   **Actions**.

**Read more:** [`ZStack`, `.overlay` and `.background_view`](../11-views.md#zstack-overlay-and-background_view)

## Wrap tags and move them

Six tags that go to the next line when they do not fit. Press one and the others
slide to their new place.

![A window called Tags with the text Press a tag to remove it over six tags in a row](../assets/examples/flow_layout.webp)

- **Program:** [`flow_layout.rs`](../../../crates/bk/examples/flow_layout.rs)
- **In SwiftUI:** a `FlowLayout` that conforms to `Layout`, with `.animation(.snappy, value: tags)`

| Do this | What happens |
|---|---|
| Press a tag | It leaves and the ones after it move into its room |
| Make the window narrow | The last tags go to a second line |

**How it works**

1. `FlowLayout::new(SPACE_2)` places the children in lines, with that gap.
2. `AnimatedLayout::new(layout, SNAPPY)` moves each child to its new place on a
   spring instead of jumping.
3. `.key(tag)` tells the kit which button is which. Without it, the kit cannot know
   that a tag moved.

**Read more:** [`FlowLayout` and `AnimatedLayout`](../11-views.md#flowlayout-and-animatedlayout)

## Turn an interface around for Arabic or Hebrew

The same settings card twice: for languages that read from left to right and for
those that read from right to left.

![A window called Right to left with two copies of a settings card; the second one is a mirror of the first](../assets/examples/right_to_left.webp)

- **Program:** [`right_to_left.rs`](../../../crates/bk/examples/right_to_left.rs)
- **In SwiftUI:** `ContentView().environment(\.layoutDirection, .rightToLeft)`

**How it works**

1. `.layout_direction(LayoutDirection::RightToLeft)` turns around everything below:
   stacks, grids, texts, forms and the controls in them.
2. Write **start** and **end**, never left and right:
   `.cross_align(Alignment::Start)` is the left in English and the right in Arabic.
3. Padding does not turn around. If you give one side its own padding, swap it
   yourself.

`List`, `Table` and the window's own bar do not turn around yet.

**Read more:** [Right to left](../11-views.md#right-to-left)

## Describe a window to a screen reader

A person who does not see the window hears it. This one looks plain, but its names
say what each piece is.

![A window called Accessibility with the title Tasks, a plus button, the text Inbox 2 open and a Note field](../assets/examples/accessibility.webp)

- **Program:** [`accessibility.rs`](../../../crates/bk/examples/accessibility.rs)
- **In SwiftUI:** `Button("+") { }.accessibilityLabel("Add a task").accessibilityHint("Adds one to the list")`

| What you see | What a screen reader says | The modifier |
|---|---|---|
| The title **Tasks** | Tasks, heading | `.accessibility_add_traits(AccessibilityTraits::IS_HEADER)` |
| A button with a **+** | Add a task, button. Adds one to the list | `.accessibility_label`, `.accessibility_hint` |
| Two texts, **Inbox** and **2 open** | One thing: Inbox 2 open | `.accessibility_element(AccessibilityChildBehavior::Combine)` |
| A line | Nothing | `.accessibility_hidden(true)` |
| A field with a gray **Note** | Task note, text field | `.accessibility_label` |

**How it works**

1. The kit already names every control with its first text. Add a name only where
   that text does not explain itself, as **+**.
2. `.accessibility_identifier("add-task")` is for tests: it is not said aloud and does
   not change with the language.
3. The same names let [AI tools use your app](../ai-tools.md#let-an-ai-use-the-app).

**Read more:** [Accessibility modifiers](../05-controls.md#accessibility-modifiers)

## See also

- [Lists and tables](lists.md)
- [Languages](../17-languages.md): translate the texts
