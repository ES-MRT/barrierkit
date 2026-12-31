# 5. Controls

**Goal:** add an interactive control to a window and keep its value in the app's state.
**Scope:** the kit's controls, from buttons to the canvas, and how to build a new one. Text
editing is in [6](06-text-and-editing.md); menus, popovers and tooltips in
[7](07-menus-and-popovers.md); colors and tokens in [4](04-appearance-and-tokens.md).
**Reader:** anyone who builds the interface of an app.
**Pictures:** [Interactive elements](examples/interactive-elements.md) shows every control with its code.
**Input:** a window that runs ([2](02-first-app.md)). **Output:** a window with controls whose
values live in `State`.

## Steps

1. Create the value with a hook at the top of the view: `let wifi = use_state(|| true);`.
2. Build the control. The first argument of `new` is its accessible label; the next one is the
   `State` it edits: `Switch::new("Wi-Fi", wifi)`. Visible text is
   `impl Into<Cow<'static, str>>`: a literal or `tr!("id")` is borrowed, a `String` is owned.
3. Add it to the view: `VStack::new().child(..)`. The control writes `wifi`; when `wifi`
   changes, the view runs again ([The controlled pattern](#the-controlled-pattern)).
4. Pick the control in the sections below. Each gives what it is, an example and its style.

## The controlled pattern

| Rule | What happens |
|---|---|
| The app owns the value | It creates the `State` and passes it in `new` |
| The user changes it | The control writes the new value to the `State` |
| The app changes the value | The control shows the app's value |
| The new value equals the old one | No write |

✗ Reading the control's value: there is no getter.
✓ Reading the `State` the control writes.

Callbacks exist only for actions: `Button::on_press`, `TextField::on_submit`,
`MenuButton::on_activate`. To react to a change, read the `State` in `use_side_effect`.

## Common rules

- The label of `new` is the accessible name. `Button`, `Checkbox` and the options of
  `RadioGroup` also show it.
- Tab moves the focus. A keyboard focus draws `FOCUS_RING` while the window is active.
- Space or Enter press the focused button. The arrow keys move sliders, steppers and the choice of
  a group.
- Tab stops once in a group of choices (`RadioGroup`, `SegmentedControl`, `PalettePicker`,
  `ChoiceCards`, `IconPicker` and the tabs of a `TabView`), at the chosen option or else at the
  first, as in WAI-ARIA's [radio group](https://www.w3.org/WAI/ARIA/apg/patterns/radio/) and
  [tabs](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/).
- `.disabled(true)` dims the control and stops its callbacks. On any view it disables every
  control inside ([16](16-swiftui-to-the-kit.md#disabled)).
- Controls with a fill take `.tint(Tint)`: `Accent`, `Color(Rgba)` or `Backdrop`
  ([15](15-backdrops-and-media.md)).
- Visible text in a real app comes from `tr!` ([17](17-languages.md)); the examples use literals.
- Every control takes `.key(..)` to keep its state in a list.

## Modifiers on controls

Every control takes Freya's container modifiers and the kit's
[`ViewModifiers`](07-menus-and-popovers.md#view-modifiers). They set properties on the control's
own node; they do not wrap it, as SwiftUI's do. Padding is inside the background; outer space is
`.margin`.

| SwiftUI | Kit | Trait |
|---|---|---|
| `.padding(_:)` | `.padding(Gaps)` | `ContainerExt` |
| `.frame(width:height:)`, `.frame(minWidth:…)` | `.width`, `.height`, `.min_width`, `.max_height`… | `ContainerSizeExt`, `ContainerConstraintsExt` |
| an outer `.padding(_:)` | `.margin(Gaps)`, `.position(Position)` | `ContainerPositionExt` |
| `.background`, `.border`, `.cornerRadius`, `.shadow` | `.background(Fill)`, `.border`, `.corner_radius`, `.shadow` | `BackgroundExt`, `DecorationExt` |
| `.opacity`, `.scaleEffect`, `.rotationEffect`, `.clipShape` | `.opacity`, `.scale`, `.rotation`, `.overflow` | `EffectExt` |
| `.help(_:)`, `.contextMenu(…)` | `.help`, `.context_menu`, any `.on_*` handler | `ViewModifiers`, `EventHandlersExt` |
| `.dropDestination(for: URL.self)` | `.drop_destination(\|paths\| …)`: the files dropped on the view | `ViewModifiers` |

```rust
// ✗ a rect() that only carries the control's modifiers
rect().margin(SPACE_2).help(tr!("save")).child(Button::new(tr!("save")))
// ✓
Button::new(tr!("save")).margin(SPACE_2).help(tr!("save"))
```

- A value you set replaces the control's own: `.padding((0., 20.))` on a `Button` sets its side
  padding to 20. A value equal to Freya's default leaves the control's own; change the look with
  `.style(..)`.
- `.border` and `.shadow` add to the control's own. The last `.padding` or `.background` wins.
- A control's own method of the same name wins: `Button::width` sets the button's width.
- A handler (`.help`, `.context_menu`, `.on_*`) sits on a node around the control, so it keeps
  the control's own handlers. Two handlers for the same event replace each other.
- Not offered: `.direction`, `.spacing` and the other content methods, and `.foreground_style`.
- `StyleScope`, `Sheet`, `Alert`, `SidebarToggle` and `Titlebar` take none: put the modifiers on
  a `rect()` that holds them.
- `.keyboard_shortcut(Shortcut)` on any view gives it to every `Button` inside that has none
  ([16](16-swiftui-to-the-kit.md#actions)).

Example: [`control_modifiers.rs`](../../crates/bk/examples/control_modifiers.rs).

## Gestures

`.gesture(g)`, `.simultaneous_gesture(g)` and `.high_priority_gesture(g)` of `ViewModifiers`
attach a gesture from `bk::gesture` to any view. Defaults are in `ctdesign::GESTURE`.

| Gesture | Value | Options |
|---|---|---|
| `TapGesture::new()` | `TapValue { location }` | `.count(n)` |
| `LongPressGesture::new()` | `LongPressValue { location }`, once the time has passed | `.minimum_duration(ms)`, `.maximum_distance(points)` |
| `DragGesture::new()` | `DragValue { start_location, location, translation, velocity }`; velocity in points per millisecond | `.minimum_distance(points)`, `.touches_only()` |
| `MagnifyGesture::new()` | `MagnifyValue { magnification }`, two fingers | |
| `RotateGesture::new()` | `RotateValue { rotation }` in radians, two fingers | |
| `a.sequenced_before(b)` | `SequenceValue::First(a)`, then `Second(a, None)`, then `Second(a, Some(b))` | |

Each takes `.on_changed(f)` and `.on_ended(f)`. `.updating(state, |value, state| ..)` is
`@GestureState`: `use_gesture_state(initial)` returns a `GestureState` that follows the gesture
and returns to `initial` when it ends, fails or is cancelled.

- `a.exclusively(b)`, or `.gesture(a).gesture(b)`, tries `a` first; `b` waits while `a` can still
  begin. No gesture waits for a pinch or a rotation, which one finger never begins.
  `a.simultaneously(b)` runs both.
- A disabled view begins no gesture; a finger still scrolls it.
- Across views the deepest wins a pointer. A `.high_priority_gesture` beats the gestures of the
  views below it; a `.simultaneous_gesture` neither wins nor loses. A gesture that begins fails
  the others on its pointer.
- A mouse and a finger are both pointers. On macOS a trackpad pinch or rotation reaches
  `MagnifyGesture` and `RotateGesture` (`gesture::trackpad`); the Wayland runner has no source
  for them. Only the main button of a mouse makes gestures.
- Hover is not a gesture. `.on_hover(|is_over| ..)` tells entering from leaving; it lasts while the pointer is over
  the view or over anything in it.
  `.on_continuous_hover(|phase| ..)` gives `HoverPhase::Active(location)` for each move over the view and
  `HoverPhase::Ended` when the pointer leaves. While a press that began on the view is held it says nothing.
- `DragGesture::new().minimum_distance(0.0)` begins at the press, so a click is a drag that does not move. With
  `.on_continuous_hover` it is all a canvas needs from the pointer
  ([`canvas_pointer.rs`](../../crates/bk/examples/canvas_pointer.rs)).

  ![A canvas with the points of a drag](assets/examples/canvas_pointer.webp)
- A gesture measures in the points of its view as the view lay at the press. A view that moves or
  resizes under its own drag keeps that origin until the release, so `translation` is how far the
  pointer went and comes back to zero at the start point.
- A finger pan on a `ScrollView` is a `DragGesture::touches_only()` on its content, so a gesture
  inside it wins the finger until the pan has moved. A mouse never pans.

Example: [`gestures.rs`](../../crates/bk/examples/gestures.rs). The defaults are SwiftUI's,
measured on macOS 27.2.1: a tap moves at most 4 pt and a second tap follows within 330 ms, a
long press holds 0.5 s within 10 pt, and a drag begins at 10 pt.

## Buttons

`Button` is a push button with a text label and an optional symbol.

| Method | Default | Effect |
|---|---|---|
| `Button::new(label)` | — | Visible text ([step 2](#steps)) |
| `Button::system_image(label, Symbol)` | — | A symbol before the label, as SwiftUI's `Label` |
| `.label(\|\| view)` | the text | A view drawn in place of the text; the label stays the accessible name |
| `.style(..)` | Tengen, SwiftUI's `.bordered` | A preset or a closure |
| `.size(ControlSize)` | `Regular` | See [Control size](#control-size) |
| `.width(Size)` | `Size::auto()` | Fixed or fill width |
| `.toggled(bool)` | not a toggle | A toggle; `true` takes the `bordered_prominent` look and keeps a dimmed accent while disabled |
| `.disabled(bool)` | `false` | Dims it; no `on_press` |
| `.keyboard_shortcut(Shortcut)` | none | Calls `on_press` on that key; a menu item with the same key wins |
| `.on_press(\|_\| ..)` | — | Click, Space or Enter |

The `.label` closure runs on every render. A `Text` or `Label` in it takes the button's font and
the ink of its state (pressed, disabled, `on_accent`, inactive window) and scales with the text
size. A bare `Image::system` and a Freya `label()` do not; use `Label` and `Text`.

```rust
// ✗ the symbol keeps the label color on the accent fill
Button::new("Add").style(ButtonStyle::bordered_prominent).label(|| Image::system(Symbol::Plus))
// ✓
Button::new("Add").style(ButtonStyle::bordered_prominent).label(|| Label::new("Add", Symbol::Plus))
```

Example: [`button_label.rs`](../../crates/bk/examples/button_label.rs).

| Preset of `ButtonStyle` | SwiftUI or AppKit |
|---|---|
| `tengen()` (default) | `.automatic`, `.bordered`; the `flexiblePush`, `roundRect`, `recessed`, `accessoryBar` bezels |
| `bordered_prominent` | `.borderedProminent`; a plain bordered button in an inactive window |
| `destructive` | The red button of an alert, which `Alert::destructive` draws; macOS uses it nowhere else |
| `glass`, `glass_prominent` | `.glass`, `.glassProminent`; native glass on macOS 26 and later |
| `borderless` | `.borderless`: a secondary label that takes the label color while pressed; keeps the control's hit area. In a `ControlGroup` the label color and a pressed fill |
| `plain`, `link` | `.plain`, `.link`: the label only; `link` in the link color, also in an inactive window |
| `circular` | `.buttonBorderShape(.circle)`, the `circular` bezel |
| `small_square`, `textured_rounded`, `textured_square`, `inline`, `push_disclosure` | The `NSButton.BezelStyle` of the same name |

A `Toggle` is a `Switch`, a `Checkbox` or a `Button` with `.toggled(bool)`. A `Picker` is a
`SegmentedControl` (`.segmented`), a `PopUpButton` (`.menu`) or a `RadioGroup` (`.radioGroup`).
`.buttonBorderShape(.capsule)` is `Shape::Capsule` in `.style`.

```rust
Button::new("Cancel")
Button::new("Save").style(ButtonStyle::bordered_prominent)
Button::new("Delete").disabled(true)
```

**Style:** `ButtonStyle` ([styles]).

## Control size

`.control_size(ControlSize)` on a view sizes every control inside it, as SwiftUI's
`.controlSize(_:)`. `.size(ControlSize)` on one control wins over it. The sizes are `Mini`,
`Small`, `Regular` (default), `Large` and `ExtraLarge`.

Both apply to `Button`, `PopUpButton`, `SegmentedControl`, `Checkbox`, `RadioGroup`, `Switch`,
`Slider`, `Stepper`, `TextField`, `SearchField`, `ComboBox`, `ComboButton`, `MenuButton`, `DatePicker` and `TabView`;
`.control_size` also sizes `ProgressView` and `Spinner`. The metrics are the `size(size)` of each
token (`BUTTON`, `CHECKBOX`, `SWITCH`, `SLIDER`, `SEGMENTED`, `STEPPER`, `SEARCH_FIELD`,
`COMBO_BOX`); the measures are in
[macOS control metrics](../research/macos-control-metrics.md#control-sizes).

```rust
Button::new("Save").size(ControlSize::Large)
VStack::new().child(Button::new("Save")).child(Slider::new("Volume", volume)).control_size(ControlSize::Small)
```

`.control_size` is a container-level style override
([levels](../../.claude/skills/barrierkit-app/styles.md#levels)): a theme comes before it and an
instance `.size(..)` or `.style(..)` after it. A `circular` button keeps its own size.

## Compact buttons

Module `compact`.

| Item | Build | Reports |
|---|---|---|
| `IconButton` | `IconButton::new(Symbol, label)`, `.disabled(bool)`, `.menu(items, on_activate)` | `.on_press(\|_\| ..)`; the menu's item id |
| `Stepper` | `Stepper::new(label, State<i64>, min, max)`, `.size(ControlSize)`, `.disabled(bool)` | writes the `State` |
| `ToggleGroup` | `ToggleGroup::new(label)`, `.item(text, Face, label, State<bool>)` per toggle | each toggle writes its `State` |

- `IconButton::menu` opens `items` on a long press or a secondary click, as Finder's Back and
  Forward; that press runs no `on_press`.
- `IconButton::refuses_first_responder(true)` keeps the keyboard focus where it is on a click, as
  `NSButton.refusesFirstResponder`: a control drawn over a selected item, such as Finder's page arrows, leaves its
  view's selection accented.
- Outside a toolbar an `IconButton` draws only its symbol, in the secondary label, and in the label color while
  pressed, as `.borderless`.
- Inside a [`ToolGroup`](#toolbar-controls) or a `Titlebar`, an `IconButton` takes the bar's
  capsule and the toolbar symbol size (`TOOLGROUP`, `ICON_BUTTON`). In an inactive window its
  symbol takes `Role(TertiaryLabel)`; under the pointer it lights, as AppKit's toolbar items.
- `Stepper` is the arrows alone, as SwiftUI's; `StepperStyle.value_position` shows the value beside
  them. ↑ and ↓ step; an arrow dims at its limit, and both dim in an inactive window. A held arrow
  repeats, as `NSStepper.autorepeat`. With a field to type in, use [`NumberField`](#text-fields).
- `ToggleGroup` is a row of independent toggles for text formatting. `Face` (`Bold`, `Italic`,
  `Underline`) sets how `text` is drawn. Each toggle is a 24 square, for one letter
  (`ToggleGroupStyle.item_size`), with a line between two that are off.

```rust
IconButton::new(Symbol::Plus, "Add")
Stepper::new("Cores", cores, 1, 16)
ToggleGroup::new("Format").item("B", Face::Bold, "Bold", bold).item("I", Face::Italic, "Italic", italic)
```

**Style:** `IconButtonStyle`, `StepperStyle`, `ToggleGroupStyle` ([styles]).

## Menu buttons

Module `buttons`. Their menus are [`MenuItem`](07-menus-and-popovers.md) lists.

| Item | Build | Reports |
|---|---|---|
| `MenuButton` | `MenuButton::new(label, items)`, `MenuButton::system_image(label, Symbol, items)`, `.size(ControlSize)` | `.on_activate(\|id: String\| ..)` |
| `ComboButton` | `ComboButton::new(label, items)`, `.size(ControlSize)` | `.on_press` for the label, `.on_activate` for the menu |
| `HelpLink` | `HelpLink::new()` | `.on_press(\|_\| ..)` |
| `ControlGroup` | `ControlGroup::new(label)`, `.child(..)` | its children report |
| `ShareLink` | `ShareLink::new(label, content)` | acts by itself |

`MenuButton` options:

| Method | Effect |
|---|---|
| `system_image(..)` | Only the symbol, borderless, as the «⋯» of a list row: in the label color, darker than the symbol of an `IconButton`, and with no fill while pressed, as SwiftUI's |
| `.label_style(LabelStyle::TitleAndIcon)` | The symbol before the label |
| `.menu_indicator(Visibility)` | `Visible`: a chevron after a lone symbol, as a toolbar `Menu`; `Hidden`: none after a title |
| `.pulls_down(false)` | The pop-up chevron; the menu opens with its checked item over the button |
| `.centered(true)` | The menu hangs centred under the button, as Finder's Share |
| `.disabled(bool)` | Unlike the `.disabled` modifier, keeps the button in a toolbar's shared glass |
| `.alternate_items(items)` | The menu a press opens while Option is held |

- `ComboButton` splits label and chevron: the label runs the main action, the chevron opens the
  menu, as SwiftUI's `Menu(content:label:primaryAction:)`. `.label(|| view)` and
  `.indicator(|| view)` draw a view in place of the text and of the chevron, and
  `ComboButtonStyle::borderless` leaves the bezel out
  ([`combo_button.rs`](../../crates/bk/examples/combo_button.rs)).

  ![Three combo buttons; the menu of the first one is open under it](assets/examples/combo_button.webp)
- `HelpLink` is a round «?» button, the `helpButton` bezel.
- `ControlGroup` joins its children on one background with separators. Give child buttons the
  `borderless` preset.
- `ShareLink` is a button with the share symbol and its label. It offers Copy, Send by Email and, for an `http(s)://` link, Open With, through the
  clipboard and the `OpenURI` portal ([13](13-app.md)).

**Style:** `MenuButtonStyle` (also `ShareLink`), `ComboButtonStyle`, `HelpLinkStyle`,
`ControlGroupStyle` ([styles]).

## Toolbar controls

Where they sit in the title bar is in [9](09-titlebars.md).

| Item | Module | Build |
|---|---|---|
| `ToolGroup` | `controls` | `ToolGroup::new()`, `.child(..)`, `.children(..)`, `.navigation()` |
| `ToolbarSearch` | `compact` | `ToolbarSearch::new(value, placeholder)`, `.collapsed(bool)`, `.is_presented(State<bool>)`, `.tokens(State<Vec<String>>)`, `.search_suggestions(sections, on_choose)` |
| `ToolbarOverflow` | `compact` | `ToolbarOverflow::new(items)`, `.on_activate(\|id: String\| ..)` |

- `ToolGroup` puts each child in a slot on a capsule (`TOOLGROUP`), with no divider between them; one child alone is never
  narrower than it is tall. `.navigation()` is SwiftUI's
  `controlGroupStyle(.navigation)`, Finder's Back/Forward divider.
- `ToolbarSearch` is a `SearchField` `TOOLBAR_SEARCH_WIDTH` wide, as high as the items of its bar
  (`TOOLGROUP.height`, `compact_height` or `expanded_height`), and its clear button sits half that
  height from the end. Collapsed, it shows a
  magnifying-glass button until pressed, while it has text, or while the bar has room
  ([9](09-titlebars.md#toolbar-items)); it grows as Finder's
  ([14](14-animations.md#what-animates-in-the-kit)).
  - `.is_presented` is SwiftUI's `isPresented`: `true` opens and focuses the field.
  - `.tokens` is `searchable(text:tokens:)`: capsules before the text.
  - `.search_suggestions` is `searchSuggestions`: a menu of `SuggestionSection`s under the
    focused field. ↑ ↓ move, Return or a click call `on_choose` with the row's id.
- `ToolbarOverflow` is a `»` `IconButton` that opens the items as a menu. It is a toolbar item also
  outside a `ToolGroup`: it takes the toolbar size and dims in an inactive window.
- On macOS 26 and later a `SegmentedControl`, the `ToolbarSearch` field and a `Button` in the
  toolbar each sit on a native glass capsule, as SwiftUI's
  ([15](15-backdrops-and-media.md#on-macos)).
- Where the bar draws no glass, a `SegmentedControl` sits on the background, the border and the height of a
  `ToolGroup`, and is as wide as on glass, rim included. In both, every segment is as wide as the widest one, the chosen segment has a soft gray
  capsule in place of the accent, and the ink takes `Role(TertiaryLabel)` in an inactive window.

**Style:** `ToolGroupStyle`; `ToolbarSearchStyle` (its field takes `SearchFieldStyle`, its button
`IconButtonStyle`); `ToolbarOverflow` takes `IconButtonStyle` ([styles]).

## Switch and checkbox

| Item | Build |
|---|---|
| `Switch` | `Switch::new(label, State<bool>)` |
| `Checkbox` | `Checkbox::new(label, State<bool>)`, `.width(Size)`, `.mixed(bool)` (a dash), `.symbol(Symbol)` (a symbol before the label) |

Both take `.size(ControlSize)`, `.disabled(bool)` and `.tint(Tint)`.

- The label of a `Switch` is only accessible; put the visible one in a [form row](11-views.md)
  or set the style's `label_position`.
- A held `Switch` knob follows the pointer and writes the `State` as soon as it passes the middle.
  A press that moves less than `DRAG.threshold` is a click.
- A held `Switch`, `Slider` or `LevelSlider` knob is Liquid Glass drawn by the compositor
  ([18](18-platform.md)); the style's `knob_glass` is only its tint. Without the compositor the
  knob stays opaque. Do not draw a knob by hand.
- A `.tint` color is mixed as the accent is (2.3% darker in light) and turns gray in an inactive
  window. A disabled `Switch` keeps it, dimmed; a disabled `Checkbox` or `RadioGroup` is gray.
- Space flips a `Checkbox`; Enter goes to the default button, as in AppKit.

```rust
Switch::new("Wi-Fi", wifi)
Checkbox::new("Remember me", remember)
```

**Style:** `SwitchStyle`, `CheckboxStyle`; `.tint` sets their `fill` ([styles]).

## Choices

Each takes the `State` of the chosen index in `new` and writes it when the user picks.

| Item | Module | Build |
|---|---|---|
| `RadioGroup` | `choices` | `RadioGroup::new(label, State<usize>)`, `.option(text)`, `.size(ControlSize)`, `.tint(Tint)` |
| `SegmentedControl` | `controls` | `SegmentedControl::new(label, selection)`, a `State<usize>` or a [`Binding`](16-swiftui-to-the-kit.md#state-and-bindings), `.segment(text)`, `.segment_image(symbol, label)`, `.size(ControlSize)` |
| `PopUpButton` | `popup_button` | `PopUpButton::new(label, selection)`, a `State<usize>` or a `Binding`, `.item(text)`, `.icon_item(text, MenuIcon)`, `.disabled_item(text)`, `.section_header(title)`, `.separator()`, `.pulls_down(bool)`, `.size(ControlSize)` |
| `PalettePicker` | `choices` | `PalettePicker::new(label, swatches, State<Option<usize>>)`, `PalettePicker::accents(label, State<Option<usize>>)`, `.multicolor(name)` |
| `ChoiceCards` | `choices` | `ChoiceCards::new(label, State<usize>)`, `.option(caption, preview)` |
| `IconPicker` | `choices` | `IconPicker::new(label, State<Option<usize>>)`, `.group(title, [(name, Image)])` |

All take `.disabled(bool)`.

- The arrow keys move the choice of every group and wrap at the ends; from right to left, ← goes to
  the next option.
- A `.segment_image` is 26 wide at the regular size (`SEGMENTED.image_padding_x`); its symbol shrinks
  with the title at mini and small. In a toolbar it takes the wider place it has on glass, 40 in the
  unified bar and 37 in the compact and the expanded ones, also where the bar draws no glass.
- Outside a toolbar `SegmentedControl` fits its content, as AppKit's `fit` distribution; a wider `.width(..)`
  shares the extra in proportion.
- `PopUpButton` shows the chosen item and opens the items as a menu with the chosen row over the
  button. A `.width(..)` narrower than the chosen item cuts its title at the tail, as AppKit
  does. `.pulls_down(true)` makes the first item the title; for actions use
  [`MenuButton`](#menu-buttons). Example: [`pop_up_buttons.rs`](../../crates/bk/examples/pop_up_buttons.rs).
- `PalettePicker` is a row of swatches with an accent ring on the chosen one. `swatches` is a slice
  of `(name, Rgba)`; a name that is an accent id shows `swatch_name(id)`. `accents` takes
  `ACCENT_SWATCHES` as System Settings draws them. `.multicolor(name)` puts a rainbow swatch at
  index 0.
- `ChoiceCards` shows previews with a caption and an accent ring on the chosen card.
- `IconPicker` is Finder's symbol grid in Customize Folder. Indices run on across groups. A
  template image takes the style's ink; others keep their colors.

```rust
RadioGroup::new("Apply the tint to", tint).option("Windows only").option("The whole desktop")
SegmentedControl::new("Period", period).segment("Day").segment("Week").segment("Month")
PopUpButton::new("Traffic lights", lights).item("Automatic").item("Classic").item("Accent")
PalettePicker::accents("Accent color", accent).multicolor("Multicolor")
```

**Style:** `RadioGroupStyle`, `SegmentedControlStyle`, `PopUpButtonStyle`, `PalettePickerStyle`,
`ChoiceCardsStyle`, `IconPickerStyle` ([styles]).

## Sliders

| Item | Module | Build |
|---|---|---|
| `Slider` | `controls` | `Slider::new(label, State<f32>)`, `Slider::stepped(label, steps, State<f32>)`, `.range(lo..=hi)`, `.labels(&[..])`, `.number_of_tick_marks(n)`, `.continuous(bool)`, `.width(Size)`, `.size(ControlSize)`, `.tint(Tint)` |
| `CircularSlider` | `controls` | `CircularSlider::new(label, State<f32>)`: 0 to 1, once around from the top |
| `LevelSlider` | `level` | `LevelSlider::new(label, State<f32>)`: 0 to 1, fills its width; `.tint(Tint)` |

All take `.disabled(bool)`. The arrow keys move a free slider by `SLIDER_KEY_STEP` of its range
and a stepped one by one step.

- `Slider::new` is continuous inside `.range` (0 to 1 by default). Tick marks and `.labels` do
  not snap the knob, as `NSSlider` with `allowsTickMarkValuesOnly` off.
- `Slider::stepped` chooses among `steps` options (at least 2). The value is the step index; a
  click or drag snaps to the nearest step.
- `.continuous(false)` is `NSSlider.isContinuous`: the slider writes once, where you let go. Use
  it when each write saves a file or changes the system.
- `.width(Size)` sets the length: `Size::px(180.0)`, or `Size::fill()` for the room there is. Without it a
  slider is `SliderStyle.width` long. A vertical slider takes `.height(Size)`.
- A click on the track springs the knob there, stretched along the track while it travels; a value set in code is instant unless you wrap it
  in `with_animation`.
- In a panel that never takes the keyboard, such as Finder's View Options, give the fill
  `Role::AccentInactive`.
- A disabled `Slider` or `LevelSlider` has a gray fill, also with a `.tint`. A `fill` set in `.style` needs its
  own `.disabled(..)` color.
- `.style(|s| s.fat(Symbol))` on a `LevelSlider` is the Control Center bar with the symbol inside.

```rust
Slider::new("Dock size", dock).range(16.0..=128.0).labels(&["Small", "Large"])
Slider::stepped("Level", 5, level).labels(&["A", "B", "C", "D", "E"])
LevelSlider::new("Volume", volume).style(|s| s.fat(Symbol::SpeakerWave))
```

**Style:** `SliderStyle` ([ADR 0064](../decisions.md)), `CircularSliderStyle`,
`LevelSliderStyle`; `.tint` sets the `fill` ([styles]).

## Text fields

One-line fields write into a `State<String>` the app owns. Their edit menu and spelling are in
[6](06-text-and-editing.md#edit-menu).

| Item | Module | Build | Options |
|---|---|---|---|
| `TextField` | `controls` | `TextField::new(value, title)` | `.prompt(text)`, `.selection(State<Range<usize>>)`, `.autocorrection_disabled(bool)`, `.on_submit(\|text: String\| ..)`, `.on_navigate(\|key: NamedKey\| ..)` |
| `SearchField` | `controls` | `SearchField::new(value, placeholder)` | `.tokens(State<Vec<String>>)`, `.a11y_id(AccessibilityId)`, `.on_focus_change(\|focused: bool\| ..)`, `.on_navigate(\|key: NamedKey\| ..)`, `.tab_navigates(bool)` |
| `SecureField` | `controls` | `SecureField::new(State<PasswordField>, title)` | `.prompt(text)`, `.revealed(bool)`, `.on_submit(\|secret: Zeroizing<String>\| ..)` |
| `ComboBox` | `combo_box` | `ComboBox::new(value, placeholder)` | `.item(text)` |
| `NumberField` | `controls` | `NumberField::new(label, State<f64>)` | `.range(1.0..=99.0)`, `.step(f64)`, `.page_step(f64)`, `.fraction_digits(usize)` |

All take `.width(Size)` and `.disabled(bool)`; all but `ComboBox` and `NumberField` take
`.auto_focus(bool)`; all but `SecureField` and `NumberField` take `.size(ControlSize)`.

- A field takes all the width it is offered, up to the edges of the window, as SwiftUI's (measured on macOS 27.3). Leave
  a margin on the view that holds it: `VStack::new().child(field).padding(SPACE_4)`, SwiftUI's `.padding()`: 16 points.
- `TextField::selection` is the selected character range, empty for the caret, as SwiftUI's `TextField(text:selection:)`:
  the app sets it to select or to place the caret, also in the same step as a new text, and reads the user's moves from it.
- The title of a `TextField` or a `SecureField` is its accessible name and, while it is empty, its help text. In a
  [`Row`](11-views.md#row) with a title it shows none, since the row already has the text beside it. `.prompt(text)`
  gives the help text anywhere, and `.prompt("")` none, for a field with a label of your own.
- A disabled field keeps its bezel, dims its text to the tertiary label and takes no input.
- A focused field draws the system's [focus ring](../research/macos-focus-ring.md) while the window is active, however
  it got the focus. It comes from the focused `border` of its style: `Accent` is the system's color, another paint its
  own, and `Clear` draws none. A container that clips needs `FOCUS_RING.width` around the field.
  It [closes in on the field](14-animations.md#what-animates-in-the-kit).
- The caret of a field and of a `TextEditor` is the accent's, `TEXT_FIELD.caret` wide at any scale and centered on the
  text's origin ([measured](../research/macos-control-metrics.md#text-caret)). It blinks once a second and stays lit
  while the user types. An inactive window draws none, and its selected text has a gray background.
- `TextFieldStyle::text_align` is `.multilineTextAlignment(_:)` for the text, the help text and the dots of a
  `SecureField`: `.control_style(|s: TextFieldStyle| TextFieldStyle { text_align: TextAlign::Center, ..s })`.
  The caret of an empty field stands where its text would start: in the middle of a centered one, over the help text.
- `TextFieldStyle::plain` is `.textFieldStyle(.plain)`: no bezel, fill or focus ring.
- `autocorrection_disabled(true)` turns [spelling](06-text-and-editing.md#spelling) off, for
  text that is not prose.
- `TextField::on_navigate` receives ↑, ↓, Page Up and Page Down, also while they are held; the
  other keys stay the field's.
- `SearchField` shows a clear button while it has text. `on_navigate` receives ↑, ↓ and
  Enter, so a result list can follow the keys; Tab and ⇧Tab move the focus on, as
  `NSSearchField`. With `.tab_navigates(true)` they go to `on_navigate` too and the focus
  stays, for a path field that completes. When the handler changes the text, the caret
  goes to its end. `tokens` draws capsules before the text;
  Backspace on an empty field removes the last.
- `SecureField` draws a dot per character. Enter hands the value to `on_submit` and empties the
  field ([Passwords](#passwords)). `.revealed(true)` shows the text. While it has the focus it
  draws a blinking insertion point after the last dot, and the pointer over it is the text one.
- `ComboBox` opens its items with its arrow button or ↓; picking one writes it into `value`.
- `NumberField` is SwiftUI's `Stepper(value:in:step:format:)`: a field with the arrows at its
  end. Its number starts the field, except in a grouped `Form`, where it ends it. The arrows, ↑ and ↓ add `.step`, Page Up and Page Down `.page_step`; typed text counts on
  Enter or when the focus leaves, kept in `.range`
  ([`number_field.rs`](../../crates/bk/examples/number_field.rs)).

  ![Two number fields in a form](assets/examples/number_field.webp)

```rust
TextField::new(name, "User name")
SearchField::new(query, "Search").auto_focus(true)
SecureField::new(password, "Password").on_submit(move |secret| sign_in(secret))
ComboBox::new(shell, "Shell").item("zsh").item("fish")
NumberField::new("Copies", copies).range(1.0..=99.0)
```

**Style:** `TextFieldStyle`, `SearchFieldStyle`, `SecureFieldStyle`; `ComboBoxStyle` for the
arrow button of a `ComboBox`, whose field takes `TextFieldStyle` ([styles]).

## Passwords

`password::PasswordField` holds a secret in a `Zeroizing<String>` and a `PasswordState`
(`Idle`, `Verifying`, `Error(Cow<'static, str>)`). `SecureField` uses it; a custom field can too.

| Method | Effect |
|---|---|
| `PasswordField::default()` | Empty, `Idle` |
| `handle_key(&key, modifiers)` | Inserts text, Backspace deletes, Enter returns `take()` |
| `insert(char)`, `backspace()` | Edit; ignored while `Verifying`; an `Error` returns to `Idle` |
| `take()` | Returns the value, empty or not, and moves to `Verifying`; `None` if already verifying |
| `reset()` | Wipes the value and moves to `Idle` |
| `state()`, `masked()` | The state and the `•` string |

A field drawn by hand multiplies the alpha of its caret by `caret::use_caret_opacity(Some(position))`: the blink of the
kit's fields, lit again each time `position` changes. With `None`, and when the system prefers a caret that does not
blink, it stays at 1.

```rust
let opacity = use_caret_opacity(focused.then_some(typed));
```

Growing the buffer copies it into a new zeroized one, so no copy of the secret is freed unwiped.
While a `SecureField` has the keyboard, no other app can read the keys: macOS turns secure event
input on and lets only Roman input sources type, as `NSSecureTextField` does; on Linux the input
method learns that the text is a password.
`SecureField::revealed(true)` copies the text into a Freya label, which cannot wipe it.

## Color picker

Turn on the feature: `bk = { …, features = ["color-picker"] }`.

`color_picker::ColorPicker::new(label, State<Rgba>)` is a well filled with the color. A click
shows the app's one color panel, like `NSColorPanel.shared`, which writes the `State` on every
move. The active well draws its bezel (or the expanded style's wheel button) in the accent. A
second click, or another well, takes it back; a click before the panel has rendered keeps it.
`ColorPanel::show(color, on_change)` shows the panel without a well, for a «Show Colors» menu item.

The panel (`COLOR_PANEL`) has AppKit's five modes:

- the color wheel;
- gray, RGB (with hex), CMYK and HSB sliders, whose «…» menu shows RGB as
  8-bit or floating point;
- the Web Safe, Crayons, Developer and Apple color lists (`WEB_SAFE_COLORS`,
  `CRAYON_COLORS`, `APPLE_COLORS`, searchable);
- the Spectrum image, plus image palettes from the user's own pictures;
- pencils.

Opacity, the eyedropper (`portal::pick_color()`) and favorites sit below every
mode. The whole panel works from the keyboard: Tab goes from one part to the
next, Return or the space bar presses a button or takes a swatch, and the arrows
move the wheel's and the spectrum's marker, a slider's knob, the list's row and
the pencil. A marker or a knob moves `COLOR_PANEL.keyboard_step`, and ten of
them with Alt, as GtkColorChooser's. The panel keeps its mode, slider kind, value format, list and favorites
in the app's storage. This panel is the kit's on Linux; on macOS the panel is
AppKit's `NSColorPanel` (ADR 0118), which draws the modes, the lists and the
eyedropper itself.

The image mode's «…» menu adds a picture from the open panel («New from
File…»), as a drop on the image does, or removes the one shown. The panel crops
the picture to its image box at `COLOR_PANEL.image_scale` and refuses sides past
`COLOR_PANEL.image_max_side`. It keeps the copy as `Colors/<name>.png` in the
app's data folder, with its name in the app's storage.

Only sRGB exists: no color profiles or user color lists.

To choose from preset colors, use [`PalettePicker`](#choices).

```rust
ColorPicker::new("Color", accent)
ColorPicker::new("Color", accent).style(ColorPickerStyle::minimal)
```

**Style:** `ColorPickerStyle`; the default is `NSColorWell.Style.default`, `minimal` and
`expanded` the other two ([styles]).

## Date picker

`date_picker::DatePicker::new(label, State<CivilDateTime>)` is a field with one segment per part
and a stepper, as `NSDatePicker`'s `textFieldAndStepper` style.

| Method | Default | Effect |
|---|---|---|
| `.elements(DateElements)` | `Date` | `Date`, `Time` or `DateAndTime` |
| `.twelve_hour(bool)` | `false` | Hours from 1 to 12 and a part for AM or PM |
| `.field()` | field and stepper | The field alone, `.datePickerStyle(.field)` |
| `.stepper_field()` | the field alone in a `Form` row | In a `Form` row, the arrows inside the outline, `.datePickerStyle(.stepperField)`; elsewhere it changes nothing |
| `.graphical()` | the field | The month calendar, as `clockAndCalendar` |
| `.size(ControlSize)` | `Regular` | The field is as high as the `Stepper` of that size, 16, 20, 24, 28 or 36, and 4 from it |
| `.disabled(bool)` | `false` | Dims it; no input |

| Input | Effect |
|---|---|
| ↑ ↓ or the arrows | Change the chosen part; hour and minute wrap, AM and PM swap |
| ← → | Move between parts |
| Digits | Type the part; it moves on when no other digit fits. A year reaches the `State` with its fourth digit, or when the typing ends |
| The first letter of AM or PM, in the app's language | Chooses it while that part is chosen |
| Click on a date part, or Space on it | Opens the month calendar below; Escape closes it |

The month calendar is one Tab stop, as the
[ARIA date grid](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/examples/datepicker-dialog/).
A ring shows the day the keys are on; a screen reader hears it.

| Key in the calendar | Effect |
|---|---|
| ← → ↑ ↓ | The day before or after, and the same day a week away |
| Home, End | The first and the last day of the week |
| Page Up, Page Down | The month before or after; with Shift, the year |
| Enter, Space | Choose the day |

The order of the parts (`date-order`) and the first day of the week (`week-start`) come from the
language file `bk.ftl`.

```rust
let moment = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
DatePicker::new("Date", moment).elements(DateElements::DateAndTime)
```

Module `date` does the calendar arithmetic with
[Howard Hinnant's algorithms](https://howardhinnant.github.io/date_algorithms.html).

| Item | What it does |
|---|---|
| `CivilDate { year, month, day }` | `new` clamps the month and the day. `today()`, `add_days`, `add_months` (clamps the day to the new month), `weekday_from_monday()`, `month_grid(monday_first)` (42 days) |
| `CivilDateTime { date, hour, minute }` | `new` clamps the hour and minute. `shifted(part, delta)` (day, hour and minute wrap within their range, as NSDatePicker), `typed(part, value)` |
| `DatePart` | `Day`, `Month`, `Year`, `Hour`, `TwelveHour`, `Minute`, `Period`; `digits()` |
| `days_in_month(year, month)` | 28 to 31, with leap years |
| `typing_is_done(part, typed)` | Whether typed digits fill the part |

**Style:** `DatePickerStyle`; its arrows take `StepperStyle` ([styles]).

## Path control

`path_control::PathControl::new(label)` shows the parts of a path separated by chevrons, as
Finder's path bar.

| Method | Effect |
|---|---|
| `.item(Symbol, name)` | A part with a symbol |
| `.image_item(bytes, name)` | A part with its own SVG, PNG or JPEG image |
| `.on_select(\|index: usize\| ..)` | The pressed part |
| `.primary_action(\|index: usize\| ..)` | A double-clicked part, AppKit's `doubleAction` |
| `.context_menu(\|index\| items, \|(index, id)\| ..)` | The menu of a secondary click on a part, AppKit's `clickedPathItem` |
| `.draggable(\|index\| payload)` | Drags a part out, SwiftUI's `.draggable` |
| `.drop_destination(\|(index, paths)\| ..)` | Files dropped on a part; a part held under a drag runs `primary_action` after `DRAG.spring_delay_ms` |

The control fills its width. When the parts do not fit:

1. The widest middle parts shrink to one common width, down to the part without its name.
2. Then the first part shrinks, then the last one's parent, then the last.
3. A cut name fades out at its end.
4. Under the pointer a cut part opens to its whole name.

`fitted_widths` holds rules 1 and 2 and is tested with Finder's widths.

Names and separators take the secondary label color, as `NSPathControl`'s.

**Style:** `PathControlStyle` ([styles]).

## Image well

`image_well::ImageWell::new(label, State<Option<Image>>)` shows the image aspect-fit, as AppKit's
editable `NSImageView`. The app may set any `Image`: a file's (`Image::contents_of_file`) or pixels in
memory (`Image::rgba`, `Image::data`).

| Input | Effect |
|---|---|
| Image file dragged over it | An accent border |
| Image file dropped | Sets `Image::contents_of_file(path)` |
| Click, Space or Enter | Opens the file chooser ([13](13-app.md)) and sets the chosen file's image |
| Delete or Backspace | Clears it |

The well takes `png`, `jpg`, `jpeg`, `gif`, `webp` and `bmp`, in any case.

**Style:** `ImageWellStyle` ([styles]).

## Progress

Module `progress`. They report nothing.

| Item | Build |
|---|---|
| `ProgressView` | `ProgressView::determinate(label, value)` (0 to 1), `ProgressView::indeterminate(label)`, `.tint(Tint)` |
| `ProgressRing` | `ProgressRing::new(label, value)` |
| `Spinner` | `Spinner::new(label)` |

A determinate bar animates to a new value; a value that arrives while it moves waits for it to
end. At 0 the bar keeps a small tip. The indeterminate bar goes back and forth. In an inactive
window both are gray, whatever their tint. With reduced motion
([4](04-appearance-and-tokens.md)) the fill, the indeterminate bar and the spinner go on, as on
macOS.

```rust
ProgressView::determinate("Copying system", 0.62)
ProgressView::indeterminate("Searching for networks")
Spinner::new("Loading")
```

**Style:** `ProgressViewStyle`, `ProgressRingStyle`, `SpinnerStyle` ([styles]).

## Level indicators

Module `indicator`, after `NSLevelIndicator` and SwiftUI's `Gauge`.

| Item | Build | Look |
|---|---|---|
| `CapacityIndicator` | `new(label, value)`, `.discrete(cells)`, `.warning_value(f32)`, `.critical_value(f32)` | A green bar, yellow from `warning_value` and red from `critical_value`; with the critical value under the warning one, it changes as the value falls. `discrete` splits it into cells |
| `RelevancyIndicator` | `new(label, value)` | A row of lines, as many as `value` fills |
| `Gauge` | `new(label, value, current)`, `.capacity(bool)` | An open ring with a marker, `current` in the center and `label` under it; `capacity(true)` is a closed ring that fills, without the label. A long `current` shrinks to fit |
| `RatingIndicator` | `new(label, State<u32>)`, `.editable(bool)` | Stars; editable with `.editable(true)` |

```rust
CapacityIndicator::new("Disk", 0.82).warning_value(0.9).critical_value(0.95)
RatingIndicator::new("Rating", stars).editable(true)
Gauge::new("Temperature", 0.64, "64°")
```

**Style:** `CapacityIndicatorStyle`, `RelevancyIndicatorStyle`, `GaugeStyle`,
`RatingIndicatorStyle` ([styles]).

## Adornments

Module `adornments`. `Badge`, `Divider` and `Avatar` take Freya's layout and style methods.

| Item | What it is |
|---|---|
| `Badge::new(content)` | A destructive-red capsule with `content` |
| `Divider::new()` | A hairline that fills the width; in the prelude |
| `TagDots::new(dots)` | Finder's tag dots, one per `(fill, rim)`, the first on top (`TAG_DOTS`) |
| `Avatar::new(initials)`, `Avatar::named(name)` | A circle with initials; `named` takes them from `initials(name)`, and draws a person for an empty name |
| `.picture(path or bytes)` on an `Avatar` | A picture file, by its `PathBuf` or its `Bytes`, cropped to the circle; the initials stay while it loads and when it cannot be read |
| `.style(\|s\| s.tinted(name))` on an `Avatar` | White initials on the gradient that the name always gets |
| `Link::new(text)`, `.on_press(\|_\| ..)` | Text in the link color, which does not follow the accent; half as opaque while disabled |

```rust
Badge::new("2")
Avatar::named("Jane Appleseed").picture(PathBuf::from("/var/lib/face.png"))
Link::new("Learn more…")
```

**Style:** `LinkStyle`, `BadgeStyle`, `DividerStyle`, `AvatarStyle` ([styles]), or
[paint on views](../../.claude/skills/barrierkit-app/styles.md#paint-on-views) for a single one.

## Scrolling

`ScrollView` (in `controls` and the prelude) scrolls its children.

| Method | Default | Effect |
|---|---|---|
| `.width(Size)`, `.height(Size)`, `.expanded()` | fill | The viewport |
| `.direction(Direction)` | `Vertical` | The scroll axis |
| `.scroll_bar(bool)` | `true` | Draws the bar |
| `.top_line(bool)` | `false` | A divider over the top edge |
| `.edge_effect(bool)` | `false` | Content fades under an edge, as `scrollEdgeEffectStyle(.soft)` |
| `.controller(ScrollController)` | its own | Scroll from code |
| `.scroll_position(State<ScrollPosition>)` | off | See [Scroll position](#scroll-position) |
| `.on_scroll_geometry_change(action)` | off | `action(ScrollGeometry)` when the offset or a size changes |
| `.on_scroll_phase_change(action)` | off | `action((old, new))` when the `ScrollPhase` changes |

- The bar (`SCROLL_BAR`) appears while scrolling and fades. The appearance settings
  `scroll_bars` and `scroll_bar_click` ([4](04-appearance-and-tokens.md#the-appearance-file))
  keep it shown or make a track click jump to the spot. The thumb follows a drag. `Table`,
  `List`, `OutlineView` and `TextEditor` draw the same bar.
- A touchpad scroll follows the fingers, stretches past an edge and glides on release
  (`SCROLL_PHYSICS`, [measures](../research/macos-motion.md#uikit-scroll)). A mouse wheel moves
  at once, with no stretch: AppKit's lines on macOS, three lines (`SCROLL_PHYSICS.line_step`) a
  click on Linux; in a horizontal `ScrollView` it scrolls sideways. With reduced motion
  nothing stretches or glides.
- A touchpad gesture belongs to the axis it starts along. A view that scrolls the other way
  leaves it to the view around it, as `NSScrollView` with `usesPredominantAxisScrolling`.
- With the focus inside, the arrows scroll a fifth of the view, Page Up and Page Down a view less
  `SCROLL_PHYSICS.page_overlap`, and Home and End go to its ends. A key along an axis that does not
  scroll goes on to the view around it.

`use_scroll_controller()` returns a `ScrollController` (`Copy`):

| Method | Effect |
|---|---|
| `reveal_y(top, bottom)` | Scrolls the least needed to show that band |
| `scroll_to_x(x)` | Jumps to that horizontal offset |
| `scroll_by_wheel(&WheelEventData)` | Scrolls by a wheel event caught on a layer above the view |
| `scroll_to(ScrollPosition, Animation)` | Goes to a position; `Animation::None` jumps |
| `content_offset()`, `geometry()`, `phase()` | The offset, the `ScrollGeometry` and the `ScrollPhase` |

```rust
ScrollView::new().height(Size::px(120.0)).child(list)
```

**Style:** `ScrollViewStyle` ([styles]).

### Scroll position

`ScrollPosition` is SwiftUI's: `at(x, y)`, `edge(Edge)` and `id(id, anchor)` say where;
`point()` and `is_positioned_by_user()` read it. `.id("row-3")` (`IdentityModifiers`, in the
prelude) names a view inside a `ScrollView`. The anchor is an `Alignment`; `None` scrolls the
least that shows the view. An unknown id does nothing.

1. Pass a `State<ScrollPosition>` to `.scroll_position(..)`.
2. Set it to scroll; set it inside `with_animation` to animate.
3. When the user scrolls, the view writes `ScrollPosition::at(..)` back, with
   `is_positioned_by_user()` true.

`ScrollPhase` is `Idle`, `Tracking`, `Interacting`, `Decelerating` or `Animating`. A touchpad or a
finger gives `Interacting`, then `Decelerating`; an animated `scroll_to` gives `Animating`. A
mouse wheel gives no phase.

Example: [`scroll_position.rs`](../../crates/bk/examples/scroll_position.rs). Not built:
`scrollTargetBehavior` and `defaultScrollAnchor`.

## Drag source

Module `drag`. It makes an element the source of a drag to another app. Receiving drops and the
clipboard are in [13](13-app.md#drag-and-drop).

```rust
let drag = use_drag_source();
drag.attach(rect(), || DragPayload::Files(paths.clone()))
```

| Item | What it is |
|---|---|
| `use_drag_source()` | Returns a `DragSource` (`Copy`) |
| `DragSource::attach(element, payload)` | Starts a drag past `DRAG.threshold` with the primary button down; `payload` runs then |
| `DragSource::attach_with_image(element, payload, \|\| png, side)` | The same with the PNG or SVG bytes the drag shows, `side` points on each side and centered on the pointer; on macOS, for `Files` |
| `DragPayload::Files(Vec<PathBuf>)` | Offered as `URI_LIST` and as plain text |
| `DragPayload::Text(String)` | Plain text |
| `DragPayload::Html { text, html }` | Plain text and `text/html` |
| `DragPayload::Image(Vec<u8>)` | PNG bytes, as `image/png` |
| `DragEnd { operation, location }` | How a drag the app started ended: the `DragOperation` (`None`, `Copy`, `Move`, `Link`) and, on macOS, the window point |

- A type of the app joins through `Transferable` ([13](13-app.md#clipboard)):
  `drag.attach(rect(), move || note.payload())`.
- A [`SidebarItem::draggable`](10-sidebar.md#sidebaritem) row hears its `DragEnd`; a drop
  outside the app ends as `None`.
- On macOS the drag shows the first file's icon or a document symbol, and a
  [`CollectionView`](11-views.md#collectionview) shows Finder's picture. On Linux a
  `CollectionView`, `Table` or `Browser` shows that picture and `attach_with_image` its image;
  other drags show only the pointer.
- The kit's own drop answers as Finder: ⌥ copies, ⌘ moves, both make an alias.
  `platform::modifier_flags()` holds the keys during a drag.

## Canvas

`canvas::Canvas::new(revision, painter)` fills its parent and hands the area to `painter`, which
draws with Skia in logical pixels. It repaints only when `revision` (`u64`) changes. Use it for
what is not rectangles or text, such as a terminal grid.

`CanvasContext` fields: `canvas` (clipped and scaled), `width`, `height`, `scale` and `fonts`.

```rust
Canvas::new(revision, move |ctx: &mut CanvasContext| { ctx.canvas.draw_rect(..); })
```

A `Canvas` has no style: the painter draws everything.

A picture that moves is a type that implements `Drawing`: `draw(context, delta)` draws one frame, and
`delta` is the seconds since the last one, at most 1/20 (or the minimum interval, when longer) so a hidden window does
not jump.

1. Make it once with `let scene = use_drawing(Scene::new);`, an `Rc<RefCell<Scene>>`.
2. Show it with `AnimatedCanvas::new(scene.clone())`, SwiftUI's `Canvas` in a `TimelineView(.animation)`.
   It draws every frame while it is on screen.
3. Change it from the view with `scene.borrow_mut()`; end the borrow before calling the kit.
4. `.paused(true)` stops the clock: `delta` is 0 and it draws only when its view renders again. Pause it under
   [reduced motion](14-animations.md#reduced-motion) if it moves by itself.
5. `.minimum_interval(Duration::from_millis(33))` draws about 30 times a second and sleeps in between, for a small
   drawing that stays on screen for long, as the bars of [`now_playing.rs`](../../crates/bk/examples/now_playing.rs).

For a shader of several passes, see [Shader passes](15-backdrops-and-media.md#shader-passes).

### Text on a canvas

`SystemFont` is SwiftUI's `Font.system(size:weight:design:)` for a canvas, and `.resolve(text, max_width)` lays a
text out in it, as `GraphicsContext.resolve`. The lines are as wide as CoreText makes them.

```rust
let title = SystemFont::new(34.0).weight(700).design(FontDesign::Serif).resolve("Halcyon", f32::INFINITY);
title.draw(ctx.canvas, ((ctx.width - title.width) / 2.0, 20.0), &paint);
```

The letters of [`canvas_text.rs`](../../crates/bk/examples/canvas_text.rs) move one by one:

![The words Hello, letters on a wave](assets/examples/canvas_text.webp)

| Item | What it does |
|---|---|
| `.weight(700)`, `.design(FontDesign::Rounded)`, `.italic()`, `.monospaced_digit()` | The modifiers of `Font` |
| `.tracking(points)` | Added to what the system puts after each letter at that size |
| `.axis("wdth", 132.0)` | A place on one axis of the variable face, for a weight or a width between the named ones |
| `ResolvedText::width`, `height`, `baseline` | Its size in points, and how far its first baseline is from its top |
| `ResolvedText::glyphs()` | Each letter with its font and place, to move or draw it on its own |
| `SystemFont::font()` | Skia's font, for the outline of a letter |

Resolve a text when it changes and keep the result; drawing it is cheap. Without the system's serif and
rounded faces, as on Linux, they are the default serif and sans.

## Shapes

`Rectangle`, `RoundedRectangle::new(corner_radius)`, `Capsule`, `Circle`, `Ellipse` and `Path`
(in `shapes` and the prelude) fill their frame; size them with `.width(..)`, `.height(..)` or a
`Frame`. They draw with a [Canvas](#canvas).

| Method | Effect |
|---|---|
| `.fill(ShapeStyle)` | Fills the shape |
| `.stroke_border(ShapeStyle, line_width)` | The outline inside the frame, as `strokeBorder`; not on `Path` |
| `Path::new().move_to(p)`, `.add_line(p)`, `.add_curve(to, c1, c2)`, `.close_subpath()` | A path in the frame's points; `.stroke(ShapeStyle, line_width)` draws it centered |
| `.stroke_style(ShapeStyle, StrokeStyle { line_width, line_cap, line_join })` | A `Path`'s line with its ends (`LineCap::Butt`, `Round`, `Square`) and corners (`LineJoin::Miter`, `Round`, `Bevel`) |
| `.trim(from, to)` | Draws only that fraction of the outline's length, 0 to 1, across all its subpaths in order; animate `to` to write a line |

A `RoundedRectangle` has the continuous corner ([Corners](04-appearance-and-tokens.md#corners)).
A `ShapeStyle::Material` fills with its tint and does not blur.

`.clip_shape(Shape)` (`ShapeModifiers`) clips a view to `Rectangle`, `RoundedRectangle`,
`UnevenRoundedRectangle`, `Capsule` or `Circle`. Freya clips with a rounded rectangle, so an
ellipse or a `Path` cannot clip. Set the background before it, as in SwiftUI: a continuous
`RoundedRectangle` clips that fill to the kit's own corner.

Example: [`shapes.rs`](../../crates/bk/examples/shapes.rs).

## Accessibility modifiers

`AccessibilityModifiers` (in the prelude) works on every view and control.

| Modifier | SwiftUI | Sets | macOS |
|---|---|---|---|
| `accessibility_label(text)` | `.accessibilityLabel` | The name; wins over the children's text | `AXTitle` |
| `accessibility_hint(text)` | `.accessibilityHint` | What the control does | `AXHelp` |
| `accessibility_value(text)` | `.accessibilityValue` | The current value | `AXValue` |
| `accessibility_hidden(true)` | `.accessibilityHidden` | Removes the view and its children | — |
| `accessibility_identifier(id)` | `.accessibilityIdentifier` | A stable id for tests | `AXIdentifier` |
| `accessibility_element(AccessibilityChildBehavior)` | `.accessibilityElement(children:)` | `Combine`, `Ignore` or `Contain` | role and children |
| `accessibility_add_traits(AccessibilityTraits)` | `.accessibilityAddTraits` | `IS_BUTTON`, `IS_HEADER`, `IS_LINK`, `IS_IMAGE`, `IS_STATIC_TEXT`; `IS_SELECTED` selects | `AXRole` |

1. Call the modifier: `Button::new("+").accessibility_label("Add a task")`.
2. `TextField`, `SearchField` and `TextEditor` expose their text as the value and their
   placeholder as the name when you give no label. An assistive app can set the text of a
   `TextField`, `SearchField` or `TextView`; it lands in the `State`, as typing does.
3. To check the tree on macOS, use Xcode's Accessibility Inspector
   ([18](18-platform.md#accessibility)); on Linux, AT-SPI reads the same tree.

Example: [`accessibility.rs`](../../crates/bk/examples/accessibility.rs).

## Building a new control

1. Check that no control does it already (rule 1 of `AGENTS.md`). Compose kit primitives; do not
   redraw menus, the sidebar or traffic lights (ADR 0047).
2. Call `use_interaction()` at the top of `render`.
3. `interaction.attach(rect(), enabled)` gives the element an accessibility id, focus, hover and
   press tracking. Set its `a11y_role` and `a11y_alt`.
4. Read `hovered()`, `pressed()`, `held()`, `focused()` and `keyboard_focused()` to choose
   colors.
5. Wrap the result in `interaction.focus_ring(element, corner_radius)`, or
   `interaction.inner_focus_ring(element)` when an outer ring would be clipped.
   The outer ring [closes in on the control](14-animations.md#what-animates-in-the-kit); the inner one is there at once.
   `Interaction::request_focus()` moves the focus from code.
6. Paint only with `Palette::current()` and `ctdesign` tokens ([4](04-appearance-and-tokens.md)).
   New metrics go to `ctdesign`.
7. If the control edits a value, take its `State<T>` in `new` and write it
   ([the controlled pattern](#the-controlled-pattern)).
8. Inside `bk`, take the [modifiers](#modifiers-on-controls): hold `overrides: Overrides`, add
   `forward_overrides!(Pill);`, put `forward_overrides!();` inside its `impl Component`, or `.key`
   does nothing, and end `render` with `self.overrides.apply(root)`. A control that renders
   another control ends with `self.overrides.delegate(inner)`.

```rust
#[derive(PartialEq)]
struct Pill {
    label: &'static str,
}

impl Component for Pill {
    fn render(&self) -> impl IntoElement {
        let palette = Palette::current();
        let interaction = use_interaction();
        let background = if interaction.hovered() {
            palette.control_hover
        } else {
            palette.control_background
        };
        let pill = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(self.label)
            .height(Size::px(BUTTON.height))
            .corner_radius(BUTTON.height / 2.0)
            .background(color(background))
            .child(text(self.label, BODY, palette.label));
        interaction.focus_ring(pill, BUTTON.height / 2.0)
    }
}
```

Next: [6. Text and editing](06-text-and-editing.md).

[styles]: ../../.claude/skills/barrierkit-app/styles.md#which-controls-take-a-style
