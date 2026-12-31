# Start an app

Five small programs that hold the ideas every other example uses: a window, a
view, a value that changes and a view of your own.

Run any of them with `cargo run -p bk --example <name>`, as
[the index](README.md#run-an-example) says.

## Show text in a window

The smallest app: one window with one text. Start here to check that your
computer can build and open a BarrierKit app.

![A window called Hello with the text Hello, world in its center](../assets/examples/hello_world.webp)

- **Program:** [`hello_world.rs`](../../../crates/bk/examples/hello_world.rs)
- **In SwiftUI:** `WindowGroup { Text("Hello, world").font(.title).padding(40) }`

| Do this | What happens |
|---|---|
| Drag the bar at the top | The window moves |
| Drag an edge or a corner | The window changes size and the text stays in the center |
| Press the red light | The window closes and the program ends |

**How it works**

1. `Application::new("com.example.hello")` makes the app. The text is its id: it
   never changes, and the system uses it to tell your app from the others.
2. `.window("Hello", || …)` adds a window with a title. What the closure returns
   is what the window shows.
3. `.font(TITLE)` gives the text the size of a title and `.padding(40.)` leaves
   40 points around it.
4. `.run()` opens the window. The kit draws the title bar and the lights.

**Change it:** write another text, or swap `TITLE` for `LARGE_TITLE`.

**Read more:** [Your first app](../02-first-app.md#hello-world) builds this
program from an empty folder.

## Count with a button

A number and a button that adds one to it. It shows **state**: a value the window
remembers and draws again each time it changes.

![A window called Counter with the number 3 over a blue Add one button](../assets/examples/counter.webp)

- **Program:** [`counter.rs`](../../../crates/bk/examples/counter.rs)
- **In SwiftUI:** `@State var count = 0` with `VStack { Text("\(count)"); Button("Add one") { count += 1 } }`

| Do this | What happens |
|---|---|
| Press **Add one** | The number goes up by one |
| Press Tab, then Space | The same, from the keyboard |

**How it works**

1. `use_state(|| 0)` makes a value that starts at 0 and lives as long as the
   window.
2. `count.read()` gives the value to the `Text`. Because the view read it, the
   kit draws the view again when it changes.
3. `.on_press(move |_| *count.write() += 1)` changes the value. You never tell the
   text to update.
4. `ButtonStyle::bordered_prominent` makes the button blue: the main action of the
   window.
5. `.options(…)` sets the size of the window and the smallest size it can have.

**Change it:** add a second button that takes one away, with `*count.write() -= 1`.

**Read more:** [Adding state](../02-first-app.md#adding-state),
[State and bindings](../16-swiftui-to-the-kit.md#state-and-bindings)

## Turn something on and off

A switch and a text that says what the switch means. The control and the text
share one value, so they can never disagree.

![A window called Network with a switch that is on and the text Connected](../assets/examples/toggle.webp)

- **Program:** [`toggle.rs`](../../../crates/bk/examples/toggle.rs)
- **In SwiftUI:** `Toggle("Wi-Fi", isOn: $wifi)`

| Do this | What happens |
|---|---|
| Press the switch | It slides, and the text changes between **Connected** and **Off** |
| Drag its knob | The same, and it stays where you leave it |

**How it works**

1. `use_state(|| true)` holds the value: on or off.
2. `Switch::new("Wi-Fi", wifi)` takes the state itself, not a copy. The switch
   shows it and changes it. This is how every control of the kit works.
3. The text is a plain Rust `if` over the same state.

The first text of a control is its name. A screen reader says it, even where the
control draws no text, as here.

**Change it:** swap `Switch` for `Checkbox`: it takes the same two things and
draws the name beside the box.

**Read more:** [The controlled pattern](../05-controls.md#the-controlled-pattern),
[Switch and checkbox](../05-controls.md#switch-and-checkbox)

## Put views in rows and columns

A name with two details under it. Almost every screen is made this way: columns
that hold rows that hold views.

![A window called Profile with Ana Díaz in bold over the words Madrid and Designer](../assets/examples/rows_and_columns.webp)

- **Program:** [`rows_and_columns.rs`](../../../crates/bk/examples/rows_and_columns.rs)
- **In SwiftUI:** `VStack(alignment: .leading, spacing: 4) { Text("Ana Díaz").font(.headline); HStack { … } }`

**How it works**

1. `VStack` puts its children one under another; `HStack`, one beside another.
   Each `.child(…)` adds one.
2. `.cross_align(Alignment::Start)` lines the column up at its left edge. Without
   it, the children are centered.
3. `.spacing(SPACE_1)` sets the gap. `SPACE_1` to `SPACE_4` are the kit's spacing
   steps: use them in place of a number, and all your windows look alike.
4. `HEADLINE` and `CAPTION` are text styles, with a size and a weight each.

**Change it:** add another `HStack` with the person's phone and e-mail.

**Read more:** [Text and stacks](../02-first-app.md#text-and-stacks),
[Layout](../11-views.md#layout), [Spacing](../04-appearance-and-tokens.md#spacing)

## Make a view of your own

A greeting used twice, with two names. When you would copy a piece of a window,
make it a view and use it again.

![A window called Greeting with a greeting to Ana over a greeting to Luis](../assets/examples/reusable_view.webp)

- **Program:** [`reusable_view.rs`](../../../crates/bk/examples/reusable_view.rs)
- **In SwiftUI:** `struct Greeting: View { let name: String; var body: some View { … } }`

**How it works**

1. `struct Greeting` holds what changes from one use to the next: the name.
2. `impl Component for Greeting` says how to draw it, in `render`.
3. `#[derive(PartialEq)]` lets the kit compare the old view with the new one. When
   no field changed, it does not draw the view again.
4. `.child(Greeting { name: "Ana" })` uses it as any other view.

A view can also hold [a state of its parent](state.md#share-a-value-with-a-child-view)
or [something to call](state.md#tell-the-parent-that-something-happened).

**Change it:** add a second field, such as a color or a symbol.

**Read more:** [Loops and conditions](../16-swiftui-to-the-kit.md#loops-and-conditions)

## See also

- [Keep and share values](state.md): the next page.
- [Use controls](controls.md): buttons, menus and fields.
- [Programs translated from SwiftUI](translated.md): the same ideas, written by
  the translator.
