# Checklist before answering

**Goal:** catch the usual mistakes before a program or a change is handed in.
**Scope:** the code, the build, and changes to the kit itself.
**Reader:** an AI agent sent here by [`SKILL.md`](SKILL.md), or a reviewer.
**Input:** finished code. **Output:** every question answered "yes", or the
reason it cannot be.

## Steps

1. Answer each question below in order.
2. Fix the code for every "no", then start again from question 1.
3. Report the questions you could not check and why.

## Code

1. Does the file start with `use bk::prelude::*;` and import only what
   the prelude lacks?
2. Is every color from `Palette::current()` (or left to `Text`, or a
   `ShapeStyle::Role` in a style), every size a `SPACE_*` or component token,
   and every font one of the typography tokens (except in throwaway samples)?
3. Is every visible string in `i18n/{en,es}/<crate>.ftl` and read with `tr!`
   (except in throwaway samples)?
4. Does every control take the `State` it edits in `new` (a list, table,
   outline or tab view in `.selection(state)`, a `SidebarItem` in
   `.tag(selection, value)`), with callbacks only for actions such as
   `on_press`?
5. Is every name the glossary name? Nothing named `App` of your own, nothing
   that copies a kit control (a knob drawn by hand included: `Switch`, `Slider`
   and `LevelSlider` hand their held knob to the compositor on their own, and a
   toolbar item goes through `Titlebar::toolbar` with a placement, not a row of
   your own). Does a window with a `Titlebar` set `WindowStyle::HiddenTitleBar`?
   Without it macOS shows AppKit's bar and none of the items.
6. Are hooks (every `use_*`, and `.help(..)`, `.popover(..)`, `.file_importer(..)`, `.file_exporter(..)` and `.on_open_url(..)`, which hide one) called on every
   render, never inside a condition, a loop or an iterator closure?
7. Are there no comments besides `// SAFETY:` and one-line invariants?
8. Is the reverse-DNS id of `Application::new` the same one passed to
   `use_app_language` and `load_defaults`? Is a single setting a `use_app_storage` key rather than a
   struct saved by hand?
9. Does every change to a control's look go through its style
   ([`styles.md`](styles.md)), with overrides that name only what changes and
   end in `..s`?
10. Is every symbol an SVG (`Image::system`, or an SVG with `currentColor`),
    and does every one-color image use `TemplateRenderingMode::Template` so
    it is black in light and white in dark?
    Is a new `Symbol` fitted to its SF name (ink box within 0.5, mass within
    5%) and listed in the glossary's
    [Symbol variants](../../../docs/barrierkit/20-glossary.md#symbol-variants)?

11. Do the modifiers sit on the view or control they change, with outer space
    as `.margin` and not a second `.padding`? A modifier sets one node; it does
    not wrap it ([chapter 5](../../../docs/barrierkit/05-controls.md#modifiers-on-controls)).
    A key for a button goes through `.keyboard_shortcut(..)`, not a key handler.
    A round or rounded clip goes through `.clip_shape(..)` and a drawn shape through
    `Circle`, `Capsule`, `RoundedRectangle` or `Path`, not a `rect()` with a radius you computed.

## Build

12. Did you run `cargo build` and `cargo clippy -- -D warnings` with no
    warnings (on Linux, inside `nix develop`)?
13. Did you run `cargo fmt` and `cargo test`, and does a test press the main action
    ([a window in a test](../../../docs/barrierkit/18-platform.md#a-window-in-a-test))?
14. Did you open the window with `cargo run`, or say why you could not (on
    Linux, no Wayland session)?

## Changes to the kit itself

15. Is every new or renamed public item in
    [`docs/barrierkit/20-glossary.md`](../../../docs/barrierkit/20-glossary.md), named by
    its rules, in the same commit?
16. Does the chapter that describes the changed behavior say what the code
    does now?
17. If the change affects how an agent writes apps, are `SKILL.md`,
    [the examples](../../../docs/barrierkit/examples/README.md) and this checklist updated?
18. Does a new control in `bk` hold `overrides: Overrides`, call
    `forward_overrides!`, also with no name inside its `impl Component`, and end
    `render` with `self.overrides.apply(root)`, so it takes the modifiers and `.key`?
19. Is every new test in the one test file of its module, `foo/tests.rs` for
    `foo.rs`, and not beside the code?
