# Keep and share values

A window changes because a value changes. These ten programs show where to keep a
value, how to share it and how to draw from it. If state is new to you, start with
[the counter](start.md#count-with-a-button).

## Which one do you need?

| You want to | Use | Example |
|---|---|---|
| Keep a value in one view | `use_state` | [Counter](start.md#count-with-a-button) |
| Let a child view edit it | a `State` field | [Share a value with a child view](#share-a-value-with-a-child-view) |
| Let a child view tell you something | a `Callback` field | [Tell the parent that something happened](#tell-the-parent-that-something-happened) |
| Point a control at a value kept elsewhere | `Binding::new` | [Use a value that lives elsewhere](#use-a-value-that-lives-elsewhere) |
| Give one value to every view below | `.environment(value)` | [Give a value to everything below](#give-a-value-to-everything-below) |
| Share a model with several values | a struct of `State`s | [Share a model](#share-a-model) |
| Remember it after the app quits | `use_app_storage` | [Remember a setting](#remember-a-setting) |

## Share a value with a child view

A text field in a view of its own, and a greeting in the parent that follows what
you type.

![A window called Binding with Ana typed in a field over the text Hello, Ana](../assets/examples/binding.webp)

- **Program:** [`binding.rs`](../../../crates/bk/examples/binding.rs)
- **In SwiftUI:** `struct NameField: View { @Binding var name: String … }`, used as `NameField(name: $name)`

| Do this | What happens |
|---|---|
| Type a name | The greeting changes with each letter |

**How it works**

1. The parent makes the value: `let name = use_state(String::new);`.
2. `NameField` has a field `name: State<String>`. The parent hands it over with
   `NameField { name }`. A `State` is a small handle, so both hold the same value,
   not two copies.
3. The child gives it to the `TextField`, which writes in it. The parent reads
   it, so the parent draws again.

**Change it:** put two `NameField`s with the same `name`: both show what you type
in either.

**Read more:** [State and bindings](../16-swiftui-to-the-kit.md#state-and-bindings)

## Tell the parent that something happened

A Save button in a view of its own. The view does not know what saving means: it
only tells its parent, and the parent counts.

![A window called Callback with a Save button over the text Saved 2 times](../assets/examples/callback.webp)

- **Program:** [`callback.rs`](../../../crates/bk/examples/callback.rs)
- **In SwiftUI:** `struct SaveBar: View { let onSave: () -> Void; var body: some View { Button("Save", action: onSave) } }`

| Do this | What happens |
|---|---|
| Press **Save** | The text counts one more save |

**How it works**

1. `on_save: Callback<(), ()>` is the field. The first type is what the child
   sends; the second, what it gets back. Here both are nothing.
2. `impl Into<Callback<(), ()>>` in `new` lets the parent pass any closure:
   `SaveBar::new(move |_| *saves.write() += 1)`.
3. `on_save.call(())` runs it.

A `Callback` never compares equal, so a view that holds one draws again every time
its parent does. A bare closure as a field does not compile with
`#[derive(PartialEq)]`.

**Change it:** send a value: make the field a `Callback<String, ()>` and call it
with the text to save.

**Read more:** [Actions](../16-swiftui-to-the-kit.md#actions)

## Use a value that lives elsewhere

A segmented control and a menu that choose the same thing. The choice lives in one
place, and both only ask to change it.

![A window called Value Binding with List chosen in a control of three segments, over the word List](../assets/examples/value_binding.webp)

- **Program:** [`value_binding.rs`](../../../crates/bk/examples/value_binding.rs)
- **In SwiftUI:** `Picker("View", selection: Binding(get: { model.view }, set: { perform($0) }))`

| Do this | What happens |
|---|---|
| Press a segment | The word under it changes |
| Choose a view in the **Layout** menu | The segment moves too |

**How it works**

1. A control wants a value to read and to write. `Binding::new(get, set)` makes
   one from two closures: `get` returns the current value, and `set` runs when the
   person picks another.
2. Here `set` does not write anything. It calls the parent with the id of the
   action, and the parent changes the state.
3. The menu sends the same id through `use_menu_action`, so both paths end in the
   same `perform`.

Use this when a value must pass through your own rules. When it is a plain
`State`, hand over the `State`.

**Read more:** [State and bindings](../16-swiftui-to-the-kit.md#state-and-bindings),
[Actions and shortcuts](../13-app.md#actions-and-shortcuts)

## Draw a list of things

Three fruits, each drawn from a row of data. Your data decides how many views there
are.

![A window called Fruits with Apple, Banana and Cherry in a column](../assets/examples/for_each.webp)

- **Program:** [`for_each.rs`](../../../crates/bk/examples/for_each.rs)
- **In SwiftUI:** `ForEach(fruits, id: \.id) { Text($0.name) }`

**How it works**

1. `FRUITS.iter().map(…)` turns each fruit into a `Text`, and `.children(…)` adds
   them all.
2. `.key(id)` gives each view its identity. When the list changes, the kit uses it
   to know which view is which, so what a row remembers follows its fruit and not
   its place.

Give each one a different key: two equal keys side by side stop the program in a
debug build.

**Change it:** keep the fruits in `use_state(Vec::new)` and add a button that
pushes one.

**Read more:** [Loops and conditions](../16-swiftui-to-the-kit.md#loops-and-conditions).
For a list that scrolls and selects, see [Lists and tables](lists.md).

## Show one view or another

A window that shows a **Sign in** button to a stranger and a welcome to a person
who signed in.

![A window called Conditions with the text Welcome back over a Sign out button](../assets/examples/if_else.webp)

- **Program:** [`if_else.rs`](../../../crates/bk/examples/if_else.rs)
- **In SwiftUI:** `if signedIn { Text("Welcome back") } else { Button("Sign in") { … } }`

| Do this | What happens |
|---|---|
| Press **Sign in** | The button gives way to the text and to **Sign out** |
| Press **Sign out** | It goes back |

**How it works**

1. A Rust `if` picks the view. Its two arms must have one type, and a text and a
   button do not: `.into_element()` on both turns them into the same one.
2. `.maybe_child(option)` adds a view only when there is one. `then(|| …)` gives
   the button while the person is signed in and nothing otherwise.

**Change it:** to make the change move, see
[Show and hide with an animation](motion.md#show-and-hide-with-an-animation).

**Read more:** [Loops and conditions](../16-swiftui-to-the-kit.md#loops-and-conditions)

## Give a value to everything below

A view shows who is signed in, and no one passed it the name. The window put the
account in the **environment**, and any view under it can ask for it.

![A window called Environment with the text Signed in as Ana over a Switch button](../assets/examples/environment.webp)

- **Program:** [`environment.rs`](../../../crates/bk/examples/environment.rs)
- **In SwiftUI:** `.environment(\.account, account)` above and `@Environment(\.account) var account` below

| Do this | What happens |
|---|---|
| Press **Switch** | The account changes, and `Profile` draws the other name |

**How it works**

1. `Account` is a plain struct. It must be `Clone`, `PartialEq` and `Default`: the
   default is what a view gets when no one above gave a value.
2. `.environment(account)` on the stack gives it to everything inside. Call it
   last, after the children.
3. `let account: Account = use_environment();` in `Profile` asks for the nearest
   one. The type is the key: there is no name to write wrong.

**Change it:** give another `Account` to one view inside: the nearest one wins.

**Read more:** [Environment](../16-swiftui-to-the-kit.md#environment)

## Share a model

A model with two values, a count and a step, read by one view and changed by
another.

![A window called Observable with the text Count 2 over an Add button](../assets/examples/observable.webp)

- **Program:** [`observable.rs`](../../../crates/bk/examples/observable.rs)
- **In SwiftUI:** `@Observable class Counter { var count = 0; var step = 1 }`, shared through the environment

| Do this | What happens |
|---|---|
| Press **Add** | The count grows by the step |

**How it works**

1. `Counter` is a struct whose fields are `State`s. It is `Copy`, so it travels
   freely.
2. The window builds it and shares it with `use_provide_context(|| counter)`. A
   view below takes it with `use_consume::<Counter>()`.
3. A view draws again only for the fields it reads. `CountLabel` reads `count`, so
   a change of `step` does not touch it.

**Change it:** add a `Stepper` for the step.

**Read more:** [Observation](../16-swiftui-to-the-kit.md#observation)

## Move the keyboard to a field

Two fields and a button that jumps to the second. The window opens with the first
one ready to type in.

![A window called Focus with a blue ring around the Email field](../assets/examples/focus_state.webp)

- **Program:** [`focus_state.rs`](../../../crates/bk/examples/focus_state.rs)
- **In SwiftUI:** `@FocusState var field: Field?`, `.focused($field, equals: .email)` and `field = .email`

| Do this | What happens |
|---|---|
| Open it and type | The text goes to **Name** |
| Press **Next** | The ring moves to **Email** |

**How it works**

1. `enum Field` names the places the focus can be.
2. `use_focus_state::<Field>()` holds which one has it.
   `.focused(focus, Field::Name)` ties a control to its name.
3. `focus.set(Some(Field::Email))` moves it, `focus.set(None)` takes it away and
   `focus.get()` tells where it is.
4. `.default_focus(focus, Field::Name)` picks the first one, once.

**Read more:** [Focus](../16-swiftui-to-the-kit.md#focus)

## Turn off a group of controls

A small form that locks while it saves. One line turns off everything inside.

![A window called Disabled with a dimmed field and a dimmed Save button over a switch that is on](../assets/examples/disabled.webp)

- **Program:** [`disabled.rs`](../../../crates/bk/examples/disabled.rs)
- **In SwiftUI:** `VStack { TextField(..); Button("Save") { } }.disabled(saving)`

| Do this | What happens |
|---|---|
| Turn on the switch | The field and the button dim and take no clicks or keys |
| Turn it off | They work again, with the text you had typed |

**How it works**

1. `.disabled(*saving.read())` goes on the stack, after its children, and reaches
   every control inside.
2. A control is off when its own flag or that of any view above it says so.
3. The switch is outside that stack, so it still works.

**Read more:** [Disabled](../16-swiftui-to-the-kit.md#disabled)

## Remember a setting

Two boxes that change how a text looks. Quit the app and open it again: they are as
you left them.

![A window called Hello with Hola mundo in bold over a ticked Bold box and an empty Italic box](../assets/examples/app_storage.webp)

- **Program:** [`app_storage.rs`](../../../crates/bk/examples/app_storage.rs)
- **In SwiftUI:** `@AppStorage("bold") private var bold = false` and `Toggle("Bold", isOn: $bold)`

| Do this | What happens |
|---|---|
| Tick **Bold** | The text turns bold |
| Close the window and run the program again | It is still bold |

**How it works**

1. `use_app_storage("bold", false)` is `use_state` with a name. The name is where it
   is saved; `false` is the value of the first time.
2. The kit saves it in the app's settings file a moment after each change. The file
   takes its name from the id in `Application::new`, so keep that id for ever.
3. Every view that asks for the same name shares one value.

**Read more:** [Settings and restoration](../13-app.md#settings-and-restoration),
which says where the file is

## See also

- [Use controls](controls.md)
- [SwiftUI to the kit](../16-swiftui-to-the-kit.md): each SwiftUI property wrapper
  and what to write in its place
