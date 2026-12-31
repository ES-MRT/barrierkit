# Programs translated from SwiftUI

Five programs that a person wrote in SwiftUI and
[a tool](../../../scripts/swift-to-bk/README.md) turned into BarrierKit. Read them
beside the Swift code to learn one language from the other. They are also the test of
the tool: each must build.

| Program | What it translates | See also |
|---|---|---|
| [A counter](#a-counter) | `@State`, `Text`, `Button` | [Count with a button](start.md#count-with-a-button) |
| [Views of your own](#views-of-your-own) | `struct … : View`, `@Binding` | [Make a view of your own](start.md#make-a-view-of-your-own) |
| [A form](#a-form) | `TextField`, `Toggle`, `if`, `.frame` | [Show one view or another](state.md#show-one-view-or-another) |
| [Lists](#lists) | `ForEach`, `List` | [Lists and tables](lists.md) |
| [Styles](#styles) | `.font`, `.buttonStyle`, `.disabled` | [Change how things look](styling.md) |

To translate a program of yours, see
[Translate a SwiftUI app](../ai-tools.md#translate-a-swiftui-app).

## A counter

![A window called Counter with the number 2 over a blue Add one button](../assets/examples/swift_counter.webp)

- **Program:** [`swift_counter.rs`](../../../crates/bk/examples/swift_counter.rs)

| SwiftUI | BarrierKit |
|---|---|
| `@State private var count = 0` | `let mut count = use_state(\|\| 0);` |
| `Text("\(count)").font(.title)` | `Text::new(count.read().to_string()).font(TITLE)` |
| `Button("Add one") { count += 1 }` | `Button::new("Add one").on_press(move \|_\| *count.write() += 1)` |
| `.buttonStyle(.borderedProminent)` | `.style(ButtonStyle::bordered_prominent)` |

In Swift a state looks like a plain variable. In Rust you say when you read it,
`.read()`, and when you change it, `.write()`.

## Views of your own

![A window called Components with a greeting to Luis, a field with the name Ana and a greeting to Ana](../assets/examples/swift_components.webp)

- **Program:** [`swift_components.rs`](../../../crates/bk/examples/swift_components.rs)

| SwiftUI | BarrierKit |
|---|---|
| `struct Greeting: View { let name: String … }` | `#[derive(PartialEq)] struct Greeting { name: String }` with `impl Component` |
| `var body: some View` | `fn render(&self) -> impl IntoElement` |
| `@Binding var name: String` | `name: State<String>` |
| `NameField(name: $name)` | `NameField { name }` |

Type another name in the field: only the greeting under it changes, because the other
one has a name of its own.

## A form

![A window called Form with a name field, a ticked Subscribe box and the text Thanks, Ana](../assets/examples/swift_form.webp)

- **Program:** [`swift_form.rs`](../../../crates/bk/examples/swift_form.rs)

| SwiftUI | BarrierKit |
|---|---|
| `Toggle("Subscribe", isOn: $subscribed)` | `Checkbox::new("Subscribe", subscribed)`: on a Mac a `Toggle` is a box |
| `if subscribed { … } else { … }` | `.child(if … { a.into_element() } else { b.into_element() })` |
| `if clicks > 2 && !subscribed { Text("Still here?") }` | `.maybe_child((…).then(\|\| Text::new("Still here?")))` |
| `.padding(12).frame(width: 200, height: 40)` | `.padding(12.0).width(Size::px(200.0)).height(Size::px(40.0))` |

Press **Click** three times without a tick in the box, and the hidden text appears.

## Lists

![A window called Lists with two fruits and their numbers, a line, three rows and a list](../assets/examples/swift_lists.webp)

- **Program:** [`swift_lists.rs`](../../../crates/bk/examples/swift_lists.rs)

| SwiftUI | BarrierKit |
|---|---|
| `struct Fruit: Identifiable { let id: Int; let name: String }` | `struct Fruit { id: i64, name: &'static str }` |
| `ForEach(fruits) { fruit in … }` | `.children(FRUITS.into_iter().map(\|fruit\| … .key(fruit.id)))` |
| `ForEach(0..<3) { Text("Row \($0)") }` | `.children((0..3).map(\|index\| … .key(index)))` |
| `List { ForEach(fruits) { … } }` | `List::new("List", names).row(\|index\| …)` |

`Identifiable` does not exist in Rust: `.key(…)` gives each row its identity.

## Styles

![A window called Styles with a large text, a small one, a plain button, a borderless button and a switch](../assets/examples/swift_styles.webp)

- **Program:** [`swift_styles.rs`](../../../crates/bk/examples/swift_styles.rs)

| SwiftUI | BarrierKit |
|---|---|
| `.font(.largeTitle)` | `.font(LARGE_TITLE)` |
| `.buttonStyle(.plain)`, `.borderless` | `.style(ButtonStyle::plain)`, `ButtonStyle::borderless` |
| `.disabled(busy)` | `.disabled(*busy.read())` |
| `.toggleStyle(.switch)` | `Switch::new("Switch", on)` |
| `.frame(maxWidth: .infinity)` | `.width(Size::fill())` |

Press **Plain** and the button beside it turns off.

## See also

- [SwiftUI to the kit](../16-swiftui-to-the-kit.md): the same for the whole language
- [Glossary](../20-glossary.md): the name of each thing in both
