# Use controls

Buttons, menus, number fields and forms: eight programs with the pieces people
press and fill in, and what each one is for. To find one control and its code, see
[Interactive elements](interactive-elements.md).

Every control works the same way: you give it a name and the value it edits
([Turn something on and off](start.md#turn-something-on-and-off)). To change how
one looks, see [Change how things look](styling.md).

## Put a symbol in a button

Two **Add** buttons with a plus sign. The second is blue: it is the main action of
the window, and a window has one.

![A window called Button label with a gray Add button and a blue Add button, each with a plus sign](../assets/examples/button_label.webp)

- **Program:** [`button_label.rs`](../../../crates/bk/examples/button_label.rs)
- **In SwiftUI:** `Button(action: add) { Label("Add", systemImage: "plus") }`

**How it works**

1. `Button::new("Add")` gives the button its name. A screen reader says it, so
   write it even when you draw something else.
2. `.label(|| Label::new("Add", Symbol::Plus))` draws a view in place of the text.
3. `ButtonStyle::bordered_prominent` paints it with the accent color, and the
   symbol and the text turn white by themselves.

Use `Label` or `Text` inside the button. A bare `Image::system` keeps its own color
and is hard to see on blue.

**Change it:** use `Symbol::Trash` and the text Delete.

**Read more:** [Buttons](../05-controls.md#buttons)

## Offer other ways to do the same thing

A **Save** button with an arrow beside it. A press on the word does what people want
most of the time; the arrow opens the other ways.

![A window called Save with three Save buttons; the menu of the first one is open and offers Save as PDF and Save as Image](../assets/examples/combo_button.webp)

- **Program:** [`combo_button.rs`](../../../crates/bk/examples/combo_button.rs)
- **In SwiftUI:** `Menu("Save") { Button("Save as PDF") { … } } primaryAction: { save() }`

| Do this | What happens |
|---|---|
| Press **Save** | The text at the bottom says **Saved** |
| Press the arrow, then choose **Save as PDF** | The text says what you chose |

**How it works**

1. `items()` is the menu: each `MenuItem::action(id, title)` has an id for your
   code and a title for the person.
2. `.on_press` is the main action, and `.on_activate` receives the id of the item
   chosen in the menu.
3. The second button draws views of its own with `.label` and `.indicator`. The
   third has no border: `.style(|style| style.borderless())`.

**Change it:** add a third way to save to the list in `items()`.

**Read more:** [Menu buttons](../05-controls.md#menu-buttons)

## Choose one from a menu

Three buttons that show the current choice and open a menu with the others, in light
and in dark. Use one when there are more than a few choices and only the chosen one
matters.

![A window called Pop-up buttons with the same three menus on a light half and on a dark half](../assets/examples/pop_up_buttons.webp)

- **Program:** [`pop_up_buttons.rs`](../../../crates/bk/examples/pop_up_buttons.rs)
- **In SwiftUI:** `Picker("Sort By", selection: $sort) { Text("None").tag(0); Text("Name").tag(1) }`

| Do this | What happens |
|---|---|
| Press **None** | The menu opens with a mark on the current choice |
| Choose **Name** | The button shows it |

**How it works**

1. `use_state(|| 0usize)` holds the place of the choice in the list: 0 is the first.
2. Each `.item(…)` adds a choice; `.icon_item("Home", …)` adds one with a symbol.
3. `.size(ControlSize::Small)` and `.width(Size::px(173.0))` set the size of one
   button. Without a width it is as wide as its longest choice.
4. `Column` changes the appearance for its own half with `use_appearance`. A real
   app does not do this: it follows the light or dark of the desktop.

**Change it:** for two to five choices that should all be in sight, use a
[`SegmentedControl`](state.md#use-a-value-that-lives-elsewhere).

**Read more:** [Choices](../05-controls.md#choices)

## Type a number or step it

A small print form with two numbers that a person can type or change with arrows.

![A window called Copies with a form: Copies 3 and Scale 97.5, each with two small arrows](../assets/examples/number_field.webp)

- **Program:** [`number_field.rs`](../../../crates/bk/examples/number_field.rs)
- **In SwiftUI:** `Stepper("Copies", value: $copies, in: 1...99, format: .number)`

| Do this | What happens |
|---|---|
| Press an arrow of the field | The number goes up or down one step |
| Press ↑ or ↓ in the field | The same |
| Type 500 and press Enter | It becomes 99, the most it allows |

**How it works**

1. `NumberField::new("Copies", copies)` edits a `State<f64>`.
2. `.range(1.0..=99.0)` sets the least and the most. What a person types counts
   when they press Enter, and it always ends inside the range.
3. `.step(0.5)` is what one arrow adds, and `.fraction_digits(1)`, how many digits
   show after the point.
4. `Form`, `Section` and `Row` line everything up as a settings window.

**Read more:** [Text fields](../05-controls.md#text-fields)

## Make a settings form

A form with one group and one switch: the shape every settings window is made of.

![A window called Settings with a group General that holds a Sounds switch](../assets/examples/settings_form.webp)

- **Program:** [`settings_form.rs`](../../../crates/bk/examples/settings_form.rs)
- **In SwiftUI:** `Form { Section("General") { Toggle("Sounds", isOn: $sounds) } }`

**How it works**

1. `Form::new()` lays the page out and scrolls it when it does not fit.
2. `Section::titled("General")` is a group with a title and a rounded box.
3. `Row::toggle("Sounds", sounds)` is a row with its name at one side and a switch
   at the other. `Row::new("Name").control(…)` takes any other control, as
   [the number form](#type-a-number-or-step-it) does.

**Change it:** add a second section with a `Row::value("Version", "1.0")`.

**Read more:** [Forms](../11-views.md#form). For a whole settings window, with its
sidebar and its search, see [A settings window](windows.md#open-a-settings-window).

## Make controls bigger or smaller

The same button, box and switch in the five sizes of the system.

![A window called Sizes with five rows of a button, a box and a switch, from mini to extra large](../assets/examples/control_sizes.webp)

- **Program:** [`control_sizes.rs`](../../../crates/bk/examples/control_sizes.rs)
- **In SwiftUI:** `.controlSize(.mini)`, `.small`, `.regular`, `.large` or `.extraLarge`

**How it works**

1. `.control_size(size)` on a row sizes every control inside it. You do not set each
   one.
2. `.size(…)` on one control wins over the row it is in.
3. `Regular` is the size of a control that says nothing. Use `Small` in panels with
   little room and `Large` for the main button of a page.

Never set a height by hand: the text, the corners and the area that takes the click
change together only with a size.

**Read more:** [Control size](../05-controls.md#control-size)

## Add space and a help text

A button and a switch with space around them. Leave the pointer on one and a small
text says what it does.

![A window called Modifiers with a Save button and a switch; a small label under the pointer says Save the file](../assets/examples/control_modifiers.webp)

- **Program:** [`control_modifiers.rs`](../../../crates/bk/examples/control_modifiers.rs)
- **In SwiftUI:** `Button("Save") { }.padding(8).help("Save the file")` in an `HStack`

| Do this | What happens |
|---|---|
| Leave the pointer on **Save** for a moment | Its help text appears |

**How it works**

1. A **modifier** is a method that changes a view: `.margin`, `.padding`,
   `.background`, `.opacity`, `.help` and others, in any order.
2. `.margin(SPACE_2)` leaves space *outside* the control; `.padding`, *inside*.
   This differs from SwiftUI, where each modifier wraps the view: here a second
   `.padding` replaces the first.
3. `.help("Save the file")` sets the text of the pointer. Call it always, never
   inside an `if`.

**Read more:** [Modifiers on controls](../05-controls.md#modifiers-on-controls)

## Press a button from the keyboard

A count with two buttons that also answer to keys: Ctrl+K adds one and Escape goes
back to zero.

![A window called Shortcut with the text Count 2 over the buttons Add one and Reset](../assets/examples/keyboard_shortcut.webp)

- **Program:** [`keyboard_shortcut.rs`](../../../crates/bk/examples/keyboard_shortcut.rs)
- **In SwiftUI:** `Button("Add one") { count += 1 }.keyboardShortcut("k")`

| Do this | What happens |
|---|---|
| Press Ctrl+K | The count goes up |
| Press Escape | It goes back to 0 |

**How it works**

1. `.keyboard_shortcut(Shortcut::ctrl(ShortcutKey::Char('k')))` on the button runs
   its `on_press`, as a click would.
2. On the whole `VStack`, `Shortcut::CANCEL_ACTION` is Escape. It goes to the button
   inside that has no shortcut of its own: **Reset**.
3. `Shortcut::DEFAULT_ACTION` is Enter, for the main button of a dialog.

A menu item with the same keys wins over a button. For a command that also lives in
the menu bar, see [Put a command in the menu bar](files-and-menus.md#put-a-command-in-the-menu-bar).

**Read more:** [Actions and shortcuts](../13-app.md#actions-and-shortcuts)

## See also

- [Keep and share values](state.md)
- [Change how things look](styling.md)
- [Controls](../05-controls.md): every control, with all its options
