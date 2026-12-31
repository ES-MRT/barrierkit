# Interactive elements

Every element a person presses, moves or writes in: 49 controls, each with its
picture and the exact code that makes it.

![A window called Controls with a list of controls at the left; button is chosen, and at the right are the buttons Cancel and Save](../assets/examples/control_gallery.webp)

- **Program:** [`control_gallery.rs`](../../../crates/bk/examples/control_gallery.rs)
- **In SwiftUI:** each control has the same name or the nearest one; the
  [glossary](../20-glossary.md) pairs them.

See them all, or one alone in a small window:

```sh
cargo run -p bk --example control_gallery
cargo run -p bk --example control_gallery -- slider
```

## How every control is written

```rust
fn switch() -> impl IntoElement {
    let wifi = use_state(|| true);
    HStack::new()
        .child(Text::new("Wi-Fi"))
        .child(Switch::new("Wi-Fi", wifi))
        .child(Text::new(if *wifi.read() { "On" } else { "Off" }))
}
```

1. **Make the value.** `use_state(|| true)` creates it once, with what it holds at the
   start. It goes at the top of the function, never inside an `if` or a loop.
2. **Make the control.** Give `new` a name and the value. The control shows the value and
   changes it; you do not copy it back.
3. **Use the value.** `wifi.read()` gives what it holds now. When the control changes it,
   this function runs again and the window follows.

Three rules more:

- To change a value yourself, declare it with `let mut` and call `wifi.set(false)`. Any
  control that shows it moves.
- Code that must run at each press goes in `.on_press(..)`, and the choice of a menu in
  `.on_activate(..)`. `move` in `move |_|` lets that code keep the value.
- Each function below is whole: copy it to a file that starts with
  `use bk::prelude::*;` and call it from your window ([your first app](../02-first-app.md)).

## Which one do you need?

| The person gives | The value | Use |
|---|---|---|
| An order | none | [Button](#button), [menu button](#menu-button), [link](#link) |
| Yes or no | `bool` | [Switch](#switch), [checkbox](#checkbox), [toggle button](#toggle-button) |
| One of a few | `usize` | [Radio group](#radio-group), [segmented control](#segmented-control), [choice cards](#choice-cards) |
| One of many | `usize` | [Pop-up button](#pop-up-button) |
| A number, more or less | `f32` | [Slider](#slider), [level slider](#level-slider), [circular slider](#circular-slider) |
| An exact number | `i64`, `f64` | [Stepper](#stepper), [number field](#number-field) |
| A text | `String` | [Text field](#text-field), [search field](#search-field), [text editor](#text-editor) |
| A text, with suggestions | `String` | [Combo box](#combo-box) |
| Several words | `Vec<String>` | [Token field](#token-field) |
| A secret | `PasswordField` | [Password field](#password-field) |
| A date or a time | `CivilDateTime` | [Date picker](#date-picker), [calendar](#calendar) |
| A color | `usize`, `Rgba` | [Palette picker](#palette-picker), [color picker](#color-picker) |
| A font | `FontChoice` | [Font picker](#font-picker) |
| A picture | `Option<Image>` | [Image well](#image-well) |
| A filter | `Predicate` | [Rule editor](#rule-editor) |
| Rows of a list | `Vec<usize>` | [Table](#table), [collection](#collection), [outline](#outline) |

## Press something

Nothing is kept: the control calls your code once per press.

### Button

Does one thing when it is pressed. A window has one blue button, its main action.

![A window with a gray Cancel button, a blue Save button and the text Saved 2 times](../assets/controls/button.webp)

```rust
fn button() -> impl IntoElement {
    let mut saved = use_state(|| 0);
    HStack::new()
        .child(Button::new("Cancel"))
        .child(
            Button::new("Save")
                .style(ButtonStyle::bordered_prominent)
                .on_press(move |_| *saved.write() += 1),
        )
        .child(Text::new(format!("Saved {} times", saved.read())))
}
```

- `Button::new("Save")`: the text people see, and what a screen reader says.
- `.style(ButtonStyle::bordered_prominent)`: paints it with the accent color.
- `.on_press(move |_| …)`: your code. A click runs it, and so do Space and Enter while the button has the focus.
- `*saved.write() += 1`: changes the value; the text beside it draws again by itself.

**Read more:** [Buttons](../05-controls.md#buttons)

### Button styles

The same button with less or more weight. Pick the look by how important the action is.

![Five buttons in a row: Bordered, Prominent in blue, Glass, Borderless and a dimmed Disabled](../assets/controls/button-styles.webp)

```rust
fn button_styles() -> impl IntoElement {
    HStack::new()
        .child(Button::new("Bordered"))
        .child(Button::new("Prominent").style(ButtonStyle::bordered_prominent))
        .child(Button::new("Glass").style(ButtonStyle::glass))
        .child(Button::new("Borderless").style(ButtonStyle::borderless))
        .child(Button::new("Disabled").disabled(true))
}
```

- No style: the gray button for most actions.
- `ButtonStyle::glass`: Liquid Glass, for a button over a picture or a page that scrolls. [The compositor draws it](../compositor-effects.md).
- `ButtonStyle::borderless`: the text alone, for a small action beside something bigger.
- `.disabled(true)`: dims it, and it answers no press.

**Read more:** [Every preset](../05-controls.md#buttons)

### Icon button

A button that shows only a symbol, for actions people know by their picture.

![The text 4 notes between a minus sign and a plus sign](../assets/controls/icon-button.webp)

```rust
fn icon_button() -> impl IntoElement {
    let mut notes = use_state(|| 3);
    HStack::new()
        .child(
            IconButton::new(Symbol::Minus, "Remove a note")
                .disabled(*notes.read() == 0)
                .on_press(move |_| *notes.write() -= 1),
        )
        .child(Text::new(format!("{} notes", notes.read())))
        .child(IconButton::new(Symbol::Plus, "Add a note").on_press(move |_| *notes.write() += 1))
}
```

- `IconButton::new(Symbol::Plus, "Add a note")`: the symbol, and the name a screen reader says. The name is not drawn, so write the whole action.
- `.disabled(*notes.read() == 0)`: the condition is read each time the view draws, so the minus sign dims at zero.

**Read more:** [Compact buttons](../05-controls.md#compact-buttons)

### Toggle button

A button that stays lit while something is on.

![A blue button with a star and the word Pinned](../assets/controls/toggle-button.webp)

```rust
fn toggle_button() -> impl IntoElement {
    let mut pinned = use_state(|| true);
    Button::system_image("Pinned", Symbol::Star)
        .toggled(*pinned.read())
        .on_press(move |_| pinned.toggle())
}
```

- `Button::system_image("Pinned", Symbol::Star)`: a symbol before the text.
- `.toggled(*pinned.read())`: `true` lights it. The button does not change the value by itself.
- `.on_press(move |_| pinned.toggle())`: turns the value around.

**Read more:** [Buttons](../05-controls.md#buttons)

### Menu button

Keeps several actions behind one button.

![An Actions button with its menu open: Duplicate, Rename and Move to Trash](../assets/controls/menu-button.webp)

```rust
fn menu_button() -> impl IntoElement {
    use bk::buttons::MenuButton;
    use bk::menu::MenuItem;

    let mut chosen = use_state(|| "nothing".to_owned());
    VStack::new()
        .child(
            MenuButton::new(
                "Actions",
                vec![
                    MenuItem::action("duplicate", "Duplicate"),
                    MenuItem::action("rename", "Rename…"),
                    MenuItem::Separator,
                    MenuItem::action("trash", "Move to Trash"),
                ],
            )
            .on_activate(move |id| chosen.set(id)),
        )
        .child(Text::new(format!("You chose {}", chosen.read())))
}
```

- `MenuItem::action("trash", "Move to Trash")`: first the id your code gets, then the text people read.
- `MenuItem::Separator`: a line between two groups.
- `.on_activate(move |id| …)`: gets the id, a `String`, of the chosen item.
- An item that opens a window or asks something ends in «…».

**Read more:** [Menu buttons](../05-controls.md#menu-buttons), [Menu items](../07-menus-and-popovers.md#menu-items)

### Combo button

The usual action, and an arrow with the other ways to do it.

![A Send button with an arrow; its open menu offers Send Later](../assets/controls/combo-button.webp)

```rust
fn combo_button() -> impl IntoElement {
    use bk::buttons::ComboButton;
    use bk::menu::MenuItem;

    let mut done = use_state(|| "Nothing sent".to_owned());
    VStack::new()
        .child(
            ComboButton::new("Send", vec![MenuItem::action("later", "Send Later")])
                .on_press(move |_| done.set("Sent".to_owned()))
                .on_activate(move |id| done.set(format!("Menu: {id}"))),
        )
        .child(Text::new(done.read().clone()))
}
```

- `.on_press(..)`: a press on the word.
- `.on_activate(..)`: a choice in the menu of the arrow.

**Read more:** [Menu buttons](../05-controls.md#menu-buttons)

### Control group

Joins buttons that belong together.

![The buttons Smaller and Larger joined on one background, and the text 100 %](../assets/controls/control-group.webp)

```rust
fn control_group() -> impl IntoElement {
    use bk::buttons::ControlGroup;

    let mut zoom = use_state(|| 100);
    HStack::new()
        .child(
            ControlGroup::new("Zoom")
                .child(
                    Button::new("Smaller")
                        .style(ButtonStyle::borderless)
                        .on_press(move |_| *zoom.write() -= 10),
                )
                .child(
                    Button::new("Larger")
                        .style(ButtonStyle::borderless)
                        .on_press(move |_| *zoom.write() += 10),
                ),
        )
        .child(Text::new(format!("{} %", zoom.read())))
}
```

- `ControlGroup::new("Zoom")`: the name of the group for a screen reader.
- `.style(ButtonStyle::borderless)`: each button leaves its own background out, because the group draws one.

**Read more:** [Menu buttons](../05-controls.md#menu-buttons)

### Share link

Sends a text or a link to another app. It needs no code of yours.

![A Share button with its menu open](../assets/controls/share-link.webp)

```rust
fn share_link() -> impl IntoElement {
    use bk::buttons::ShareLink;

    ShareLink::new("Share", "https://example.com/notes")
}
```

- `ShareLink::new("Share", "https://example.com/notes")`: the text of the button, and what it shares.
- Its menu offers to copy it and to send it by mail; a web link can also be opened with a browser.

**Read more:** [Menu buttons](../05-controls.md#menu-buttons)

### Help link

The round «?» that opens the help of a window.

![A round button with a question mark beside the text Here is the help](../assets/controls/help-link.webp)

```rust
fn help_link() -> impl IntoElement {
    use bk::buttons::HelpLink;

    let mut asked = use_state(|| false);
    HStack::new()
        .child(HelpLink::new().on_press(move |_| asked.set(true)))
        .maybe_child(asked.read().then(|| Text::new("Here is the help")))
}
```

- `HelpLink::new().on_press(..)`: open a page or a window there.
- `.maybe_child(condition.then(|| view))`: draws the view only while the condition is `true`.

**Read more:** [Menu buttons](../05-controls.md#menu-buttons)

### Link

A piece of text to press, for something that takes the person elsewhere.

![The text Learn more in the color of links](../assets/controls/link.webp)

```rust
fn link() -> impl IntoElement {
    use bk::adornments::Link;

    let mut shown = use_state(|| false);
    VStack::new()
        .child(Link::new("Learn more…").on_press(move |_| shown.set(true)))
        .maybe_child(shown.read().then(|| Text::new("There is more to learn")))
}
```

- `Link::new("Learn more…").on_press(..)`: use it for a place, and a `Button` for an action.

**Read more:** [Adornments](../05-controls.md#adornments)

## Turn something on or off

The value is a `State<bool>`: `true` is on.

### Switch

A setting that works at once, without a Save button.

![The word Wi-Fi, a blue switch that is on, and the word On](../assets/controls/switch.webp)

Its code is [the one above](#how-every-control-is-written).

- `use_state(|| true)`: creates the value, on at the start.
- `Switch::new("Wi-Fi", wifi)`: the name for a screen reader, which is not drawn, and the value it changes. Put a `Text` beside it.
- `*wifi.read()`: the value now. The switch writes it, so there is no `on_press`.

**Read more:** [Switch and checkbox](../05-controls.md#switch-and-checkbox)

### Checkbox

Several choices in a list, any number of them ticked.

![Three checkboxes: Copy everything with a dash, Photos ticked and Music empty](../assets/controls/checkbox.webp)

```rust
fn checkbox() -> impl IntoElement {
    let photos = use_state(|| true);
    let music = use_state(|| false);
    let some = *photos.read() != *music.read();
    let mut all = use_state(|| false);
    use_side_effect(move || {
        let both = *photos.read() && *music.read();
        all.set_if_modified(both);
    });
    VStack::new()
        .cross_align(Alignment::Start)
        .child(Checkbox::new("Copy everything", all).mixed(some))
        .child(Checkbox::new("Photos", photos))
        .child(Checkbox::new("Music", music))
}
```

- `Checkbox::new("Photos", photos)`: draws its own text.
- `.mixed(some)`: shows a dash, for a box that stands for others of which only some are ticked.
- `use_side_effect(..)`: runs again when a value it reads changes. Here it ticks the first box once both others are.

**Read more:** [Switch and checkbox](../05-controls.md#switch-and-checkbox)

### Toggle group

Small toggles that work on their own, as the style of a text.

![The letters B, I and U in a row; the B is lit](../assets/controls/toggle-group.webp)

```rust
fn toggle_group() -> impl IntoElement {
    use bk::compact::{Face, ToggleGroup};

    let bold = use_state(|| true);
    let italic = use_state(|| false);
    let underline = use_state(|| false);
    ToggleGroup::new("Format")
        .item("B", Face::Bold, "Bold", bold)
        .item("I", Face::Italic, "Italic", italic)
        .item("U", Face::Underline, "Underline", underline)
}
```

- `.item("B", Face::Bold, "Bold", bold)`: the letter, how it is drawn, its spoken name and its own `State<bool>`.

**Read more:** [Compact buttons](../05-controls.md#compact-buttons)

## Choose one of several

The value is the place of the choice in the list, counted from 0. It is a `State<usize>`, or a `State<Option<usize>>` where nothing may be chosen.

### Radio group

Two to five options that people should see all at once.

![Three round buttons, Letter, A4 and A5, with A4 chosen](../assets/controls/radio-group.webp)

```rust
fn radio_group() -> impl IntoElement {
    use bk::choices::RadioGroup;

    let size = use_state(|| 1);
    RadioGroup::new("Paper size", size)
        .option("Letter")
        .option("A4")
        .option("A5")
}
```

- `use_state(|| 1)`: the second option is chosen at the start.
- `RadioGroup::new("Paper size", size).option("Letter")`: one `.option` for each, in order.

**Read more:** [Choices](../05-controls.md#choices)

### Segmented control

Changes what the window shows, with two to five short words.

![A bar with Day, Week and Month; Week is chosen](../assets/controls/segmented-control.webp)

```rust
fn segmented_control() -> impl IntoElement {
    let period = use_state(|| 1);
    SegmentedControl::new("Period", period)
        .segment("Day")
        .segment("Week")
        .segment("Month")
}
```

- `.segment("Day")`: one for each part. `.segment_image(symbol, label)` shows a symbol instead.

**Read more:** [Choices](../05-controls.md#choices)

### Pop-up button

One option of a long list, in little room. It shows the one that is chosen.

![The text Sort by and an open menu with Name ticked, Date and Size](../assets/controls/pop-up-button.webp)

```rust
fn pop_up_button() -> impl IntoElement {
    let sort = use_state(|| 0);
    HStack::new().child(Text::new("Sort by")).child(
        PopUpButton::new("Sort by", sort)
            .item("Name")
            .item("Date")
            .separator()
            .item("Size"),
    )
}
```

- `.item("Name")`: the options, in order.
- `.separator()`: draws a line and takes no number, so Size is 2.

**Read more:** [Choices](../05-controls.md#choices)

### Choice cards

Options that are easier to see than to read.

![Two cards with a drawing, Grid with a blue ring and List](../assets/controls/choice-cards.webp)

```rust
fn choice_cards() -> impl IntoElement {
    use bk::choices::ChoiceCards;

    let view = use_state(|| 0);
    let card = |symbol| rect().expanded().center().child(Image::system(symbol));
    ChoiceCards::new("View", view)
        .option("Grid", card(Symbol::SquareGrid))
        .option("List", card(Symbol::ListBullet))
}
```

- `.option("Grid", card(..))`: the text under the card, and any view to draw inside it.

**Read more:** [Choices](../05-controls.md#choices)

### Icon picker

Chooses a symbol, as the one of a folder.

![A grid with a house, a briefcase, a note and a photo; the briefcase is chosen](../assets/controls/icon-picker.webp)

```rust
fn icon_picker() -> impl IntoElement {
    use bk::choices::IconPicker;

    let icon = use_state(|| Some(1));
    IconPicker::new("Folder symbol", icon).group(
        "Places",
        [
            ("Home", Image::system(Symbol::House)),
            ("Work", Image::system(Symbol::Briefcase)),
            ("Music", Image::system(Symbol::MusicNote)),
            ("Pictures", Image::system(Symbol::Photo)),
        ],
    )
}
```

- `use_state(|| Some(1))`: the second one. `None` is no symbol.
- `.group("Places", [(name, image), …])`: a title and its symbols. The count goes on from one group to the next.

**Read more:** [Choices](../05-controls.md#choices)

### Palette picker

Chooses one of a few colors that you prepare.

![A row of round colors that starts with a rainbow one](../assets/controls/palette-picker.webp)

```rust
fn palette_picker() -> impl IntoElement {
    use bk::choices::PalettePicker;

    let accent = use_state(|| Some(1));
    PalettePicker::accents("Accent color", accent).multicolor("Multicolor")
}
```

- `PalettePicker::accents(..)`: the colors of the system. `PalettePicker::new(label, colors, choice)` takes your own.
- `.multicolor("Multicolor")`: adds the rainbow at place 0, so the others move one place.

**Read more:** [Choices](../05-controls.md#choices)

## Set a number

Pick by how exact it must be: a slider for «more or less», a stepper or a field for an exact number.

### Slider

A number people set by eye, such as a volume.

![A slider a little past the middle and the text 60 %](../assets/controls/slider.webp)

```rust
fn slider() -> impl IntoElement {
    let volume = use_state(|| 0.6);
    HStack::new()
        .child(Slider::new("Volume", volume).width(Size::px(180.0)))
        .child(Text::new(format!("{:.0} %", *volume.read() * 100.0)))
}
```

- `State<f32>` from 0 to 1. `.range(16.0..=128.0)` gives other ends.
- `.width(Size::px(180.0))`: how long it is. `Size::fill()` takes all the room.
- `.continuous(false)`: writes once, where the person lets go. Use it when each change saves a file.
- `{:.0}` in `format!`: writes the number without decimals.

**Read more:** [Sliders](../05-controls.md#sliders)

### Stepped slider

A few steps that have an order.

![A slider with the names Slow, Normal and Fast; the knob is on Normal](../assets/controls/stepped-slider.webp)

```rust
fn stepped_slider() -> impl IntoElement {
    let speed = use_state(|| 1.0);
    Slider::stepped("Speed", 3, speed).labels(&["Slow", "Normal", "Fast"])
}
```

- `Slider::stepped("Speed", 3, speed)`: three steps. The value is the step, `0.0`, `1.0` or `2.0`.
- `.labels(&[..])`: one name under each step.

**Read more:** [Sliders](../05-controls.md#sliders)

### Level slider

The thick bar of the sound and the light.

![A thick bar with a sun inside, filled to 70 %](../assets/controls/level-slider.webp)

```rust
fn level_slider() -> impl IntoElement {
    use bk::level::LevelSlider;

    let brightness = use_state(|| 0.7);
    rect().width(Size::px(240.0)).child(
        LevelSlider::new("Brightness", brightness).style(|style| style.fat(Symbol::SunMaxFill)),
    )
}
```

- `.style(|style| style.fat(Symbol::SunMaxFill))`: the thick bar with a symbol inside.
- It fills the width it is given, so put it in a `rect().width(..)`.

**Read more:** [Sliders](../05-controls.md#sliders)

### Circular slider

An angle. The mark starts at the top and turns once around.

![A gray dial whose mark points to the right, and the text 90°](../assets/controls/circular-slider.webp)

```rust
fn circular_slider() -> impl IntoElement {
    let turn = use_state(|| 0.25);
    HStack::new()
        .child(CircularSlider::new("Angle", turn))
        .child(Text::new(format!("{:.0}°", *turn.read() * 360.0)))
}
```

- `State<f32>` from 0 to 1, so a quarter turn is `0.25`. Multiply by 360 for degrees.

**Read more:** [Sliders](../05-controls.md#sliders)

### Stepper

A small whole number, one by one.

![The text 2 guests and two small arrows, one over the other](../assets/controls/stepper.webp)

```rust
fn stepper() -> impl IntoElement {
    use bk::compact::Stepper;

    let guests = use_state(|| 2);
    HStack::new()
        .child(Text::new(format!("{} guests", guests.read())))
        .child(Stepper::new("Guests", guests, 1, 8))
}
```

- `Stepper::new("Guests", guests, 1, 8)`: the name, a `State<i64>`, the smallest and the largest.
- It draws only the arrows, so show the number beside it.

**Read more:** [Compact buttons](../05-controls.md#compact-buttons)

### Number field

An exact number, typed or stepped.

![The word Copies and a field with a 3 and two small arrows](../assets/controls/number-field.webp)

```rust
fn number_field() -> impl IntoElement {
    let copies = use_state(|| 3.0);
    HStack::new()
        .child(Text::new("Copies"))
        .child(NumberField::new("Copies", copies).range(1.0..=99.0))
}
```

- `State<f64>`. `.range(1.0..=99.0)` keeps what people type between the two.
- The typed number counts on Enter, or when the person leaves the field.

**Read more:** [Text fields](../05-controls.md#text-fields)

### Rating

Gives something one to five stars.

![Five stars, four of them filled](../assets/controls/rating.webp)

```rust
fn rating() -> impl IntoElement {
    use bk::indicator::RatingIndicator;

    let stars = use_state(|| 4);
    RatingIndicator::new("Rating", stars).editable(true)
}
```

- `.editable(true)`: people can change it. Without it the stars only show the value.

**Read more:** [Level indicators](../05-controls.md#level-indicators)

## Write a text

The value is a `State<String>` that changes with each letter.

### Text field

One line of text.

![A field with Ana and the text Hello, Ana](../assets/controls/text-field.webp)

```rust
fn text_field() -> impl IntoElement {
    let name = use_state(|| "Ana".to_owned());
    HStack::new()
        .child(TextField::new(name, "Name").width(Size::px(180.0)))
        .child(Text::new(format!("Hello, {}", name.read())))
}
```

- `TextField::new(name, "Name")`: the value first, then its name. The name shows in gray while the field is empty.
- `.on_submit(move |text| …)`: runs on Enter.
- It takes all the width there is. `.width(Size::px(180.0))` sets one, and `.padding(SPACE_4)` on the stack around it keeps it away from the edges of the window.

**Read more:** [Text fields](../05-controls.md#text-fields)

### Password field

A text nobody should read over a shoulder.

![A field with six dots](../assets/controls/secure-field.webp)

```rust
fn secure_field() -> impl IntoElement {
    use bk::password::PasswordField;

    let password = use_state(PasswordField::default);
    let mut sent = use_state(|| false);
    HStack::new()
        .child(
            SecureField::new(password, "Password")
                .width(Size::px(180.0))
                .on_submit(move |_secret| sent.set(true)),
        )
        .maybe_child(sent.read().then(|| Text::new("Sent")))
}
```

- `PasswordField`, not `String`: it is wiped from memory when it is dropped.
- `.on_submit(move |secret| …)`: the only way to get what was typed. The field is empty afterwards.

**Read more:** [Passwords](../05-controls.md#passwords)

### Search field

Finds something. The x at the end empties it.

![A round field with a magnifying glass, the word notes and a round x at its end](../assets/controls/search-field.webp)

```rust
fn search_field() -> impl IntoElement {
    let query = use_state(String::new);
    SearchField::new(query, "Search").width(Size::px(220.0))
}
```

- `query` changes with each letter: filter your list with `query.read()` and it follows.

**Read more:** [Text fields](../05-controls.md#text-fields)

### Combo box

People type what they want, or pick it from a list.

![A field with Lisbon and its open list: Lisbon, Oslo and Rome](../assets/controls/combo-box.webp)

```rust
fn combo_box() -> impl IntoElement {
    use bk::combo_box::ComboBox;

    let city = use_state(|| "Lisbon".to_owned());
    ComboBox::new(city, "City")
        .item("Lisbon")
        .item("Oslo")
        .item("Rome")
        .width(Size::px(180.0))
}
```

- `.item("Oslo")`: a suggestion. The value is the text, not a place in the list, so it may be none of them.
- If only the options of the list are good, use a pop-up button.

**Read more:** [Text fields](../05-controls.md#text-fields)

### Token field

Several short words in one field, such as tags.

![A field with the two capsules work and travel](../assets/controls/token-field.webp)

```rust
fn token_field() -> impl IntoElement {
    use bk::token_field::TokenField;

    let tags = use_state(|| vec!["work".to_owned(), "travel".to_owned()]);
    TokenField::new(tags, "Tags").width(Size::px(260.0))
}
```

- `State<Vec<String>>`: one text for each capsule.
- Enter or a comma turns the typed word into a capsule.

**Read more:** [Token field](../06-text-and-editing.md#token-field)

### Text editor

A text of several lines.

![A box with two lines: Buy bread and Call Ana](../assets/controls/text-editor.webp)

```rust
fn text_editor() -> impl IntoElement {
    let note = use_state(|| "Buy bread\nCall Ana".to_owned());
    TextEditor::new(note, "Note").height(Size::px(100.0))
}
```

- `\n` in the text starts a new line.
- `.height(Size::px(100.0))`: the text scrolls inside. Without it the editor fills the room.

**Read more:** [Text editor](../06-text-and-editing.md#text-editor)

## Choose a date, a font or a picture

Each writes a value of its own type.

### Date picker

A date, a time, or both.

![A field with 11/06/2026, 09:30 and two small arrows](../assets/controls/date-picker.webp)

```rust
fn date_picker() -> impl IntoElement {
    use bk::date::{CivilDate, CivilDateTime};
    use bk::date_picker::{DateElements, DatePicker};

    let start = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
    DatePicker::new("Starts", start).elements(DateElements::DateAndTime)
}
```

- `CivilDate::new(2026, 11, 6)`: year, month, day. `CivilDateTime::new(date, 9, 30)` adds the hour and the minutes.
- `.elements(DateElements::DateAndTime)`: also `Date`, the usual one, or `Time`.
- The order of day and month follows the language of the app.

**Read more:** [Date picker](../05-controls.md#date-picker)

### Calendar

A day, when people need to see the week it falls in.

![The month of November 2026 with the 6 chosen](../assets/controls/calendar.webp)

```rust
fn calendar() -> impl IntoElement {
    use bk::date::{CivilDate, CivilDateTime};
    use bk::date_picker::DatePicker;

    let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
    DatePicker::new("Day", day).graphical()
}
```

- `.graphical()`: the same picker, drawn as a month.

**Read more:** [Date picker](../05-controls.md#date-picker)

### Font picker

A font of the system and its size.

![A button that says Inter 13 and its open panel, with columns for the collection, the family, the typeface and the size](../assets/controls/font-picker.webp)

```rust
fn font_picker() -> impl IntoElement {
    use bk::font_panel::FontPicker;
    use bk::rich_text::FontChoice;

    let font = use_state(|| FontChoice {
        family: "Inter".to_owned(),
        size: 13.0,
        bold: false,
        italic: false,
    });
    FontPicker::new(font)
}
```

- `FontChoice { family, size, bold, italic }`: what the panel writes at each change.
- macOS opens its own font panel.

**Read more:** [Font panel](../06-text-and-editing.md#font-panel)

### Image well

A picture that people drop on the box, or choose.

![An empty square box over the text No photo yet](../assets/controls/image-well.webp)

```rust
fn image_well() -> impl IntoElement {
    use bk::image_well::ImageWell;

    let photo = use_state(|| None);
    let chosen = photo.read().is_some();
    VStack::new()
        .child(ImageWell::new("Photo", photo))
        .child(Text::new(if chosen { "A photo" } else { "No photo yet" }))
}
```

- `State<Option<Image>>`: `None` is empty.
- `photo.read().is_some()`: whether there is one.

**Read more:** [Image well](../05-controls.md#image-well)

### Path control

Shows where something is, and lets people go to any part of the way.

![A house, Ana, a folder, Documents, a page, Notes.txt, and the text Part 3](../assets/controls/path-control.webp)

```rust
fn path_control() -> impl IntoElement {
    use bk::path_control::PathControl;

    let mut chosen = use_state(|| 2);
    VStack::new()
        .child(
            PathControl::new("Place")
                .item(Symbol::House, "Ana")
                .item(Symbol::Folder, "Documents")
                .item(Symbol::DocText, "Notes.txt")
                .on_select(move |part| chosen.set(part)),
        )
        .child(Text::new(format!("Part {}", *chosen.read() + 1)))
}
```

- `.item(Symbol::Folder, "Documents")`: one for each part, from the first to the last.
- `.on_select(move |part| …)`: gets the place of the pressed part.

**Read more:** [Path control](../05-controls.md#path-control)

### Rule editor

Builds a filter with rules, as a smart folder.

![Two rows: All of the following are true, and Kind is File, with buttons to add and remove a row](../assets/controls/rule-editor.webp)

```rust
fn rule_editor() -> impl IntoElement {
    use bk::rule_editor::{Criterion, Predicate, Rule, RuleEditor, RuleField, RuleKind};

    let fields = vec![
        RuleField {
            label: "Name".into(),
            kind: RuleKind::Text,
        },
        RuleField {
            label: "Kind".into(),
            kind: RuleKind::Choice(vec!["File".into(), "Folder".into()]),
        },
    ];
    let filter = use_state(|| Predicate {
        all: true,
        rules: vec![Criterion::Rule(Rule::new(1, &fields, 1))],
    });
    RuleEditor::new("Filter", fields, filter)
}
```

- `RuleField { label, kind }`: what can be asked. `RuleKind::Text` gives a field, and `Choice` a menu.
- `Rule::new(1, &fields, 1)`: an id, the fields, and which one of them; here the second, Kind.
- `filter.read().evaluate(..)`: tells whether one of your things passes.

**Read more:** [Rule editor](../06-text-and-editing.md#rule-editor)

### Color picker

Any color, from the panel of the system. The text takes the color at once.

![A blue well and the text Written in ink in the same blue](../assets/examples/color_picker.webp)

- **Program:** [`color_picker.rs`](../../../crates/bk/examples/color_picker.rs)
- **In SwiftUI:** `ColorPicker("Ink", selection: $ink)`

It needs a feature in your `Cargo.toml`: `bk = { …, features = ["color-picker"] }`.

```rust
use bk::color_picker::ColorPicker;
use bk::prelude::*;

fn main() -> Result<(), RunError> {
    Application::new("com.example.color-picker")
        .window("Color picker", || {
            let ink = use_state(|| Rgba::rgb8(40, 110, 220));
            HStack::new()
                .expanded()
                .center()
                .child(ColorPicker::new("Ink", ink))
                .child(
                    Text::new("Written in ink")
                        .font(TITLE)
                        .foreground_style(ShapeStyle::Color(*ink.read())),
                )
        })
        .options(|window| window.size((360, 160)))
        .run()
}
```

- `Rgba::rgb8(40, 110, 220)`: red, green and blue from 0 to 255.
- `ColorPicker::new("Ink", ink)`: a press opens the panel, which writes `ink` while the
  person looks for the color.
- To offer a few colors that you choose, use a [palette picker](#palette-picker).

![The Colors panel: five modes at the top, a color wheel, the brightness, the opacity and the kept colors](../assets/controls/color-panel.webp)

This is the panel in Malaysia; on macOS it is the panel of the system. Two things differ from
SwiftUI:

- The label is not drawn: only a screen reader says it. To show it, put a `Text` beside the well.
- The panel always has the opacity: there is no `supportsOpacity: false`.

**Read more:** [Color picker](../05-controls.md#color-picker)

## Move between pages

The value is the page that shows, counted from 0.

### Tab view

Pages of the same thing, one at a time.

![The tabs General and Alerts over a box with the text General settings](../assets/controls/tab-view.webp)

```rust
fn tab_view() -> impl IntoElement {
    let tab = use_state(|| 0);
    let page = |text| rect().expanded().center().child(Text::new(text));
    TabView::new("Preferences")
        .tab(Symbol::GearShape, "General", page("General settings"))
        .tab(Symbol::Bell, "Alerts", page("Alert settings"))
        .selection(tab)
}
```

- `.tab(Symbol::GearShape, "General", page(..))`: a symbol, a title and the page.
- `.selection(tab)`: only if your code needs to know or change the page. Without it the view keeps it.

**Read more:** [TabView](../11-views.md#tabview)

### Tab bar

The same pages under a wide bar that also shows the symbols.

![A long glass bar with Songs and Favorites over the text All the songs](../assets/controls/tab-bar.webp)

```rust
fn tab_bar() -> impl IntoElement {
    let page = |text| rect().expanded().center().child(Text::new(text));
    TabView::new("Library")
        .tab(Symbol::MusicNote, "Songs", page("All the songs"))
        .tab(Symbol::Heart, "Favorites", page("Your favorites"))
        .style(|_| TabViewStyle::tab_bar_only())
}
```

- `.style(|_| TabViewStyle::tab_bar_only())`: the glass bar, as wide as the view.

**Read more:** [Tab styles](../11-views.md#tabs)

### Disclosure group

Hides what few people need under a title.

![The title More options with an open arrow, over the ticked box Play a sound](../assets/controls/disclosure-group.webp)

```rust
fn disclosure_group() -> impl IntoElement {
    use bk::views::group::DisclosureGroup;

    let sound = use_state(|| true);
    DisclosureGroup::new("More options")
        .expanded(true)
        .child(
            rect()
                .width(Size::fill())
                .child(Checkbox::new("Play a sound", sound)),
        )
        .width(Size::px(200.0))
}
```

- `.expanded(true)`: open at the start.
- `rect().width(Size::fill())` around the content puts it at the left; without it, it is centered.

**Read more:** [DisclosureGroup](../11-views.md#disclosuregroup)

## Choose in a list

The value is a `Vec` with the place of every chosen row. Give it to `.selection(..)`; without it the rows cannot be chosen.

### Table

Things with several facts each, in columns.

![Three files with their name and size; Photo.png is chosen](../assets/controls/table.webp)

```rust
fn table() -> impl IntoElement {
    use bk::views::table::Table;

    let selected = use_state(|| vec![1]);
    Table::new("Files", ["Name", "Size"])
        .rows(vec![
            vec!["Notes.txt".into(), "4 KB".into()],
            vec!["Photo.png".into(), "2 MB".into()],
            vec!["Song.mp3".into(), "5 MB".into()],
        ])
        .selection(selected)
}
```

- `Table::new("Files", ["Name", "Size"])`: a name for a screen reader, and the titles of the columns.
- `.rows(vec![vec![..], ..])`: one inner `vec!` for each row, with a text for each column.
- `.primary_action(|rows| …)`: runs on a double click.

**Read more:** [Table](../11-views.md#table)

### Outline

Things inside other things.

![The open folder Documents with Letter and Report, which is chosen, and the closed folder Music](../assets/controls/outline.webp)

```rust
fn outline() -> impl IntoElement {
    use bk::views::tree::{OutlineView, TreeNode};

    let selected = use_state(|| vec![vec![0, 1]]);
    let documents = TreeNode::new("Documents")
        .icon(Image::system(Symbol::Folder))
        .expanded(true)
        .child(TreeNode::new("Letter").icon(Image::system(Symbol::DocText)))
        .child(TreeNode::new("Report").icon(Image::system(Symbol::DocText)));
    let music = TreeNode::new("Music")
        .icon(Image::system(Symbol::Folder))
        .child(TreeNode::new("Song").icon(Image::system(Symbol::MusicNote)));
    OutlineView::new("Files", vec![documents, music]).selection(selected)
}
```

- `TreeNode::new("Documents").child(..)`: a row and what is inside it. `.expanded(true)` starts open.
- `vec![vec![0, 1]]`: the chosen row is the second child of the first one.

**Read more:** [Trees](../11-views.md#trees)

### Collection

Things people know by their picture, in a grid.

![Three pages with their names, Notes, Invoices and Plans; Notes is chosen](../assets/controls/collection.webp)

```rust
fn collection() -> impl IntoElement {
    use bk::views::collection::CollectionView;

    let selected = use_state(|| vec![0]);
    CollectionView::new("Documents")
        .items(["Notes", "Invoices", "Plans"])
        .icons(|_| Image::system(Symbol::Document))
        .selection(selected)
}
```

- `.items([..])`: the names.
- `.icons(|index| ..)`: the picture of each, asked only for those on screen.

**Read more:** [CollectionView](../11-views.md#collectionview)

## Open something over the window

A `State<bool>` says whether it shows. Write `true` to open it.

### Context menu

The menu of a right click.

![A window with the text Right-click me and an open menu with Copy and Paste](../assets/controls/context-menu.webp)

```rust
fn context_menu() -> impl IntoElement {
    use bk::menu::MenuItem;

    let mut chosen = use_state(|| "Right-click me".to_owned());
    rect()
        .expanded()
        .center()
        .child(Text::new(chosen.read().clone()))
        .context_menu(
            vec![
                MenuItem::action("copy", "Copy"),
                MenuItem::action("paste", "Paste"),
            ],
            move |id| chosen.set(format!("You chose {id}")),
        )
}
```

- `.context_menu(items, move |id| …)`: goes on any view, after its content. It opens and closes by itself.
- Offer nothing here that people cannot also find in a button or in the menu bar.

**Read more:** [.context_menu](../07-menus-and-popovers.md#context_menu)

### Tooltip

Says what something does when the pointer rests on it.

![A Save button and under it the small text Save the file](../assets/controls/tooltip.webp)

```rust
fn tooltip() -> impl IntoElement {
    Button::new("Save").help("Save the file")
}
```

- `.help("Save the file")`: goes on any view. A screen reader says it too.

**Read more:** [.help](../07-menus-and-popovers.md#help-tooltips)

### Popover

A card with a few controls beside the button that opens it.

![A Sound button and a card with an arrow that points at it; the card holds a slider](../assets/controls/popover.webp)

```rust
fn popover() -> impl IntoElement {
    let mut shown = use_state(|| false);
    let volume = use_state(|| 0.6);
    rect()
        .child(Button::new("Sound").on_press(move |_| shown.set(true)))
        .popover(shown, (220.0, 60.0), move || {
            rect()
                .expanded()
                .center()
                .child(Slider::new("Volume", volume).width(Size::px(180.0)))
                .into()
        })
}
```

- `.popover(shown, (220.0, 60.0), move || ..)`: the value, the size of the card and what it draws.
- A click outside writes `false` and closes it.
- `.into()`: turns the view into an `Element`, the type the card takes.

**Read more:** [.popover](../07-menus-and-popovers.md#popovers)

### Sheet

Asks for something the window needs before it goes on.

![A card over the window with a field that says Notes and the buttons Cancel and Rename](../assets/controls/sheet.webp)

```rust
fn sheet() -> impl IntoElement {
    use bk::views::feedback::SheetButtons;

    let mut renaming = use_state(|| false);
    let mut name = use_state(|| "Notes".to_owned());
    let draft = use_state(|| "Notes".to_owned());
    VStack::new()
        .child(Text::new(name.read().clone()))
        .child(Button::new("Rename…").on_press(move |_| renaming.set(true)))
        .sheet(renaming, move || {
            VStack::new()
                .spacing(SPACE_4)
                .child(TextField::new(draft, "Name").auto_focus(true))
                .child(SheetButtons::new(
                    "Cancel",
                    move |_| renaming.set(false),
                    "Rename",
                    move |_| {
                        name.set(draft.read().clone());
                        renaming.set(false);
                    },
                ))
                .into()
        })
}
```

- `.sheet(renaming, move || ..)`: it shows while the value is `true`.
- `draft`: a copy to edit, so Cancel changes nothing.
- `renaming.set(false)`: closes it. Only your code does; a click outside does not.

**Read more:** [Sheet](../11-views.md#sheet)

### Alert

Stops the person before something that cannot be undone.

![A card over the window that asks Delete a file? with the buttons Cancel and Delete](../assets/controls/alert.webp)

```rust
fn alert() -> impl IntoElement {
    use bk::views::feedback::Alert;

    let mut asking = use_state(|| false);
    let mut files = use_state(|| 3);
    VStack::new()
        .child(Text::new(format!("{} files", files.read())))
        .child(Button::new("Delete…").on_press(move |_| asking.set(true)))
        .alert(asking, move || {
            Alert::new("Delete a file?", "You can't undo this.")
                .destructive()
                .confirm("Delete", move |_| *files.write() -= 1)
        })
}
```

- `Alert::new(question, what happens)`: a short question, and what is lost.
- `.destructive()`: the action is red and Enter does not press it.
- `.confirm("Delete", ..)`: name the action, not «OK». Either button closes the alert.

**Read more:** [Alert](../11-views.md#alert)

## Elements with an example of their own

These need a whole window to make sense.

| Element | Example |
|---|---|
| Buttons and search in the title bar | [Say what each button is for](toolbars-and-sidebars.md#say-what-each-button-is-for) |
| Rows of a sidebar | [Add a sidebar](toolbars-and-sidebars.md#add-a-sidebar) |
| Pages that turn with a swipe | [Swipe through pages](toolbars-and-sidebars.md#swipe-through-pages) |
| A sheet that slides from below | [Slide a sheet over a page](messages.md#slide-a-sheet-over-a-page) |
| Messages with Undo | [Say it is done and offer to undo](messages.md#say-it-is-done-and-offer-to-undo) |
| Commands of the menu bar | [Put a command in the menu bar](files-and-menus.md#put-a-command-in-the-menu-bar) |
| Taps, long presses and drags on any view | [Answer to taps, holds and drags](motion.md#answer-to-taps-holds-and-drags) |
| A settings form | [Make a settings form](controls.md#make-a-settings-form) |

## Limits

- The pictures show Malaysia. On macOS the menus, popovers, sheets, alerts and the color
  and font panels are the system's.
- Every control also has its dark colors. The system decides which ones a window uses
  ([Appearance](../04-appearance-and-tokens.md)).

## See also

- [Use controls](controls.md): sizes, spaces, keyboard shortcuts and forms.
- [Change how things look](styling.md): one control, a group or the whole app.
- [Controls](../05-controls.md): every method of each control.
