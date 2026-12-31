# Text and symbols

Bold words inside a sentence, links, icons and letters that move. To let a person
write, see [Text and editing](../06-text-and-editing.md).

## Mix styles in one line

One line made of two texts, one written in Markdown and one you can copy.

![A window called Rich text with the line Total: 42 items, a line in Markdown and a line to select](../assets/examples/text_runs.webp)

- **Program:** [`text_runs.rs`](../../../crates/bk/examples/text_runs.rs)
- **In SwiftUI:** `Text("Total: ") + Text("42 items").bold()` and `Text("Copy me").textSelection(.enabled)`

| Do this | What happens |
|---|---|
| Press **link** | The page opens in the browser |
| Drag over the last line, then press Ctrl+C | The words are copied |

**How it works**

1. `Text + Text` is one line, and each part keeps its own look.
2. `Text::markdown("**Bold** …")` reads Markdown. `Text::new` never does: it shows the
   stars as they are, so a name a person typed cannot change the look of your window.
3. `.text_selection(true)` lets the person select and copy.

**Read more:** [Text runs](../06-text-and-editing.md#text-runs)

## Handle a link yourself

A sentence with two links. The browser does not open: your app gets the address and
decides.

![A window called Links with two blue links over the text The app got app://terms](../assets/examples/open_url.webp)

- **Program:** [`open_url.rs`](../../../crates/bk/examples/open_url.rs)
- **In SwiftUI:** `.environment(\.openURL, OpenURLAction { url in …; return .handled })`

| Do this | What happens |
|---|---|
| Press **terms** | The text below says which address arrived |

**How it works**

1. `Text::markdown("[terms](app://terms)")` makes the link. The address can be
   anything you understand.
2. `.environment(OpenUrlAction::new(|url| …))` catches the links of the views under
   it. Without it, a link opens in the browser.

Use it to open a page of your own app from a sentence.

**Read more:** [Text runs](../06-text-and-editing.md#text-runs)

## Use any symbol by its name

Four symbols: alone, in color, beside a text and in a button.

![A window called Named Symbols with a face, a blue circle, the word Particles with stars and a Drop Ink button](../assets/examples/named_symbols.webp)

- **Program:** [`named_symbols.rs`](../../../crates/bk/examples/named_symbols.rs)
- **In SwiftUI:** `Image(systemName: "hand.wave").font(.largeTitle)` and `Label("Particles", systemImage: "sparkles")`

**How it works**

1. `Image::system(Symbol::Bell)` draws one of the kit's own symbols. They are drawings
   in the program, so they look the same everywhere.
2. `Symbol::Named("hand.wave")` asks the system for one by its Apple name. macOS has
   it; Linux does not, and there the kit draws its nearest one. That is why this
   picture, taken on Linux, shows a face and not a hand.
3. `.font(LARGE_TITLE)`, `.font_weight(SymbolWeight::Light)` and `.color(…)` treat a
   symbol as a letter.

If your app runs on Linux, look for a symbol of the kit first:
[Symbol variants](../20-glossary.md#symbol-variants) lists them.

**Read more:** [Symbols](../04-appearance-and-tokens.md#symbols)

## Move letters one by one

The words **Hello, letters** ride on a wave. A `Text` cannot do that, so this one
draws each letter itself.

![A window called Canvas Text with the words Hello, letters in orange, each letter at another height](../assets/examples/canvas_text.webp)

- **Program:** [`canvas_text.rs`](../../../crates/bk/examples/canvas_text.rs)
- **In SwiftUI:** a `TextRenderer`, or `context.resolve(Text("Hello").font(.system(size: 40)))` in a `Canvas`

**How it works**

1. `SystemFont::new(40.0).weight(700).design(FontDesign::Serif)` picks the letters,
   and `.resolve("Hello, letters", …)` finds the place of each, once.
2. `Wave` implements `Drawing`: `draw` runs for every frame, and `delta` is the time
   since the last one.
3. `self.text.glyphs()` gives each letter with its place. The program adds a height
   that follows a sine wave, and each letter goes a little after the one before.
4. `AnimatedCanvas::new(wave)` shows it.

A screen reader does not read a canvas. When the words matter, give the canvas an
`.accessibility_label`.

**Change it:** swap `FontDesign::Serif` for `Rounded`, or `8.0` for a higher wave.

**Read more:** [Text on a canvas](../05-controls.md#text-on-a-canvas)

## See also

- [Draw shapes, charts and shaders](drawing.md)
- [Put a symbol in a button](controls.md#put-a-symbol-in-a-button)
