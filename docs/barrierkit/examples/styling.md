# Change how things look

The kit's controls look like the system's without any work. These two programs show
how to change them when an app needs its own look: one control, a group or all of
them.

## Where a style can go

| Where you write it | What it reaches |
|---|---|
| `Application::theme(Theme::tengen().style(…))` | Every control of that kind in the app |
| `.control_style(…)` on a view | The controls of that kind inside it |
| `.style(…)` on a control | Only that control |

The nearest one wins. Each names only what changes and keeps the rest with `..s`.

## Restyle one control, a group or the app

A small mixer. Its sliders are square in the whole app, two of them stand up in one
row, and one is red.

![A window called Mixer with a red slider, two vertical sliders, a wide bar with a speaker and a glass Reset button](../assets/examples/styled_control.webp)

- **Program:** [`styled_control.rs`](../../../crates/bk/examples/styled_control.rs)
- **In SwiftUI:** a custom `ButtonStyle` given with `.buttonStyle(_:)` to a view, a stack or the app

| Do this | What happens |
|---|---|
| Drag the red slider | It turns gray while you hold it |

**How it works**

1. The theme says `|s: SliderStyle| SliderStyle { track_shape: Shape::Rectangle, ..s }`.
   The type of `s` tells the kit which control it is for.
2. `.control_style` on the row turns **Bass** and **Treble** on their side with
   `axis: Axis::Vertical`.
3. `.style` on **Volume** sets its fill. `StateValue::new(red).pressed(gray)` gives a
   look for each state; the states you do not name keep the first.
4. `ButtonStyle::glass` and `s.fat(Symbol::SpeakerWave)` are ready-made looks, called
   **presets**.

`Role::Destructive` is a color with a meaning, not a red of your own. It follows
light, dark and high contrast by itself.

**Change it:** move the line of the `ButtonStyle` from the theme to the button. It
looks the same, because there is one button.

**Read more:** [Styles](../../../.claude/skills/barrierkit-app/styles.md), with the
fields of every control

## See every control with a style of its own

One page with most of the controls, each changed in one thing. Use it as a catalog:
find the control, copy its lines.

![A window called Styles with buttons, a box, a switch, a slider, fields, a form and a table, each with a changed look](../assets/examples/style_each_control.webp)

- **Program:** [`style_each_control.rs`](../../../crates/bk/examples/style_each_control.rs)
- **In SwiftUI:** one custom style for each control

| Control | What changes |
|---|---|
| `Titlebar` | The title goes to the center, with a line below |
| `Button` | One blue, one red |
| `Checkbox`, `Switch`, `RadioGroup` | The text goes before the control |
| `LevelSlider` | The wide bar with a symbol |
| `ToolbarSearch`, `ComboBox` | Square and round fields |
| `Link` | Another color under the pointer |
| `Form`, `Table` | The box and the rows |
| `Sheet` | The border goes; press **Save** to see it |
| `VStack` | A background and a shadow |

This many looks in one window is for reading, not for copying whole: an app that
changes little looks at home on the desktop.

**Read more:** [Styles](../../../.claude/skills/barrierkit-app/styles.md)

## See also

- [Appearance and tokens](../04-appearance-and-tokens.md): colors, fonts and sizes
- [Make controls bigger or smaller](controls.md#make-controls-bigger-or-smaller)
