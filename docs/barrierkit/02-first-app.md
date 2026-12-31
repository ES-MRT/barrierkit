# 2. Your first app

**Goal:** open a window with text, then add state that changes it.
**Scope:** from an empty crate to a window that counts. Controls are in
[5](05-controls.md), window options in [8](08-windows.md), full programs for
other tasks in the [examples](examples/README.md).
**Reader:** anyone who has never used BarrierKit or Freya. SwiftUI helps but is
not needed.
**Input:** Rust 1.98; on Linux, `nix develop`. **Output:** two programs that run.

## Steps

1. On Linux, enter the dev shell: `nix develop`. On macOS, `rustup` is enough
   ([Build and check on macOS](18-platform.md#build-and-check-on-macos)).
2. Create a binary crate (`cargo new hello`) and add one dependency:

   ```toml
   [dependencies]
   bk = { git = "https://github.com/ES-MRT/barrierkit", rev = "<commit on main>" }
   ```

   Optional: the kit compiles its drawing libraries with optimizations also in debug.
   Cargo reads profiles only from your own `Cargo.toml`, so copy the
   `[profile.dev.package.…]` blocks of the
   [kit's](../../Cargo.toml) there for the same.

3. Replace `src/main.rs` with the program in [Hello, world](#hello-world) and
   run `cargo run`. A window opens with a title bar, traffic lights and the
   text in the center.
4. Replace `src/main.rs` with the program in [Adding state](#adding-state) and
   run it again. Press «Add one»: the number goes up.

## Hello, world

```rust
use bk::prelude::*;

fn main() -> Result<(), RunError> {
    Application::new("com.example.hello")
        .window("Hello", || {
            Text::new("Hello, world").font(TITLE).padding(40.)
        })
        .run()
}
```

1. `use bk::prelude::*;` brings every name the program uses.
2. `Application::new("com.example.hello")` creates the app with its id; the
   menus show its last part, `hello`.
3. `.window("Hello", || …)` adds the window. The closure is the view.
4. `Text::new(…).font(TITLE).padding(40.)` is the view: a title-sized text
   with 40 px around it.
5. `.run()` opens the window and returns when it closes.

## Adding state

```rust
use bk::prelude::*;

fn main() -> Result<(), RunError> {
    Application::new("com.example.counter")
        .window("Counter", || {
            let mut count = use_state(|| 0);
            VStack::new()
                .child(Text::new(count.read().to_string()).font(TITLE))
                .child(
                    Button::new("Add one")
                        .style(ButtonStyle::bordered_prominent)
                        .on_press(move |_| *count.write() += 1),
                )
        })
        .options(|window| window.size((420, 300)).min_size(Some(WINDOW_MIN_SIZE)))
        .run()
}
```

1. `use_state(|| 0)` creates a value that survives between calls of the view.
2. `count.read()` reads it; `count.write()` changes it.
3. When the value changes, the kit calls the view again and applies the
   difference. Nothing is moved or deleted by hand.
4. `VStack` places the text above the button.
5. `.options(…)` sets the window size and its minimum size.

A control that edits a value takes its `State`, as a SwiftUI control takes a
binding: [State and bindings](16-swiftui-to-the-kit.md#state-and-bindings).

## What `Application` does for you

| Item | What it does |
|---|---|
| `Application::new(id)` | Creates the app. `id` is reverse DNS and stable, like a bundle identifier (`com.example.notes`): it is each window's `app_id`, the app's settings domain and the name of its saved-state folder ([13](13-app.md#settings-and-restoration)). The menus show its last part, or `.name(text)` when the app's name is another, as System Settings |
| `Application::theme(theme)` | Gives every window the [`Theme`](../../.claude/skills/barrierkit-app/styles.md#levels); without it, `Theme::tengen()` |
| `Application::window(title, content)` | Declares the window that opens at launch, a `WindowGroup` with the id `MAIN_WINDOW`. `content` returns the view; hooks go at its top |
| `Application::scene(scene)` | Declares another [scene](08-windows.md#scenes): `WindowGroup`, `Window` or `Settings` ([example](examples/windows.md#open-more-windows)) |
| `Application::options(\|window\| …)` | Changes the [`WindowOptions`](08-windows.md) of the scene declared last |
| `Application::commands(commands)` | Changes the [standard menus](13-app.md#standard-menus); without it, `Commands::new()` |
| `Application::run()` | Draws the window background and a kit [`Titlebar`](09-titlebars.md) with the title, centers `content` and runs the window. Returns `RunError::NoWindow` when only `Settings` is declared |

What happens when the last window closes is in [13](13-app.md#quit). A window
that draws its own title bar sets
`.options(|window| window.window_style(WindowStyle::HiddenTitleBar))` and gets
no kit `Titlebar`
([example](examples/windows.md#draw-your-own-title-bar)).

## Text and stacks

| Item | Defaults | Own methods |
|---|---|---|
| `Text::new(content)` | Font `BODY`, color `Palette::current().label`, wraps to as many lines as needed | `.style(\|s\| ..)`, `.font(Font)`, `.line_limit(n)`, `.bold(bool)`, `.italic(bool)`, `.underline(bool)`, `.strikethrough(bool)`, `.text_selection(bool)`; `Text::markdown(..)` and `a + b` ([6](06-text-and-editing.md#text-runs)) |
| `Label::new(title, Symbol)` | The symbol in a `LABEL_ICON_WIDTH` × `LABEL_ICON_HEIGHT` box, then the title `LABEL_GAP` apart; in a button label `SPACE_1` apart; in a `List` row the symbol takes the accent, or the selection's ink on a selected row while the list has focus | — |
| `VStack::new()` | Children in a column, centered. The gap between two children depends on their kinds (text, symbol, label, checkbox, other control): `STACK_COLUMN_GAPS`, widened beside a larger text by `STACK_TEXT_ABOVE` and `STACK_TEXT_BELOW`, as SwiftUI's; none under a `Titlebar`. `.spacing(x)` makes them all `x` | — |
| `HStack::new()` | Children in a row, centered, `SPACE_2` apart | — |

`content` and `title` accept a `&'static str`, a `String` or the result of `tr!`.

The four types wrap Freya's `label()` and `rect()` and forward all their
traits, so Freya's methods work on them: layout (`padding`, `width`,
`expanded`), text style (`color`, `font_size`), events (`on_press`) and, on the
stacks, `child`, `children`, `spacing`, `main_align`, `cross_align`,
`background` and `corner_radius`.

`Text` takes its defaults from a `TextStyle`
([`styles/text.rs`](../../crates/bk/src/styles/text.rs)), so a theme changes
every text. `Text::style` rebuilds the text, so call it first; `Badge::style`,
`Divider::style`, `Avatar::style` and `SymbolTile::style` work the same way.

```rust
// ✗ the style drops the font
Text::new("Title").font(TITLE).style(|s| s)
// ✓
Text::new("Title").style(|s| s).font(TITLE)
```

The stacks have no style of their own: their methods and the
[paint on views](../../.claude/skills/barrierkit-app/styles.md#paint-on-views) style them.

## The prelude

`use bk::prelude::*;` brings the app and window types, the views and
[controls](05-controls.md), layout, the modifier traits
([`ViewModifiers`](07-menus-and-popovers.md#view-modifiers),
[`StyleModifiers`](../../.claude/skills/barrierkit-app/styles.md#levels),
[`EnvironmentModifiers`](16-swiftui-to-the-kit.md#environment)…), the
[`styles`](../../.claude/skills/barrierkit-app/styles.md#value-types), the
`Palette`, Freya's whole prelude (`rect()`, `label()`, `use_state`…; its `Label`
gives way to the kit's), Torin's `Alignment`, `Direction`, `Size` and `Size2D`,
and the text style, spacing and window size tokens. The exact list is
[`prelude.rs`](../../crates/bk/src/prelude.rs).

Everything else is imported from its module, for example
`bk::views::table::Table` ([3](03-layers.md#modules-by-layer)). The rest of
Freya's core, its engine and Torin is in `bk::freya_core`, `bk::freya_engine`
and `bk::torin`, for example `bk::torin::prelude::Position`; do not add those
crates to the app, whose versions must be the kit's.

Next: [3. Layers](03-layers.md).
