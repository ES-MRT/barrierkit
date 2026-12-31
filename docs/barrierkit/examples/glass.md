# Glass

Glass is a clear layer that blurs what is behind it. It belongs to what floats over
the content: bars, buttons and panels. Never put it under the content itself.

You ask for glass and the system draws it: macOS 26 and later, and Malaysia on Linux.
On any other desktop the same code gives a plain color, and so it does for people who
turn on Reduce Transparency. Your app does not have to know.
[Glass comes from the compositor](../compositor-effects.md) says how and why.

## Put glass behind a view

Four labels with glass over colored bands, each with another shape.

![Four pieces of glass over bands of color: two capsules, a rounded rectangle and a circle](../assets/examples/glass_effect.webp)

- **Program:** [`glass_effect.rs`](../../../crates/bk/examples/glass_effect.rs)
- **In SwiftUI:** `Text("Capsule").padding().glassEffect(.regular, in: .capsule)`

**How it works**

1. `.glass_effect(Glass::REGULAR, Shape::Capsule)` puts the glass behind the view and
   cuts it with the shape. Leave padding first, so the text does not touch the edge.
2. `Glass::CLEAR` blurs less and lets more color through. Use it only over photos, and
   check that the text can be read.
3. A window can hold a few of these at once. The ones over the limit show no glass.

**Read more:** [Glass on any view](../15-backdrops-and-media.md#glass-on-any-view)

## Join buttons in one glass

Two pairs of round buttons. They are so near that their glass melts into one drop.

![Two pairs of round glass buttons, plus and minus, over bands of color](../assets/examples/glass_container.webp)

- **Program:** [`glass_container.rs`](../../../crates/bk/examples/glass_container.rs)
- **In SwiftUI:** `GlassEffectContainer(spacing: 20) { … }` with `.glassEffectID(…)`

**How it works**

1. `GlassContainer::new(20.0)` joins the pieces that are nearer than 20 points.
   `.gap(6.0)` is the space between them.
2. Each `.item("add", 22.0, view)` has an id, the radius of its corners and what it
   shows.
3. The style `clear: true` of the second pair asks for the clearer glass.

In a title bar use a `ToolGroup`: it is already this.

**Read more:** [Glass that merges](../15-backdrops-and-media.md#glass-that-merges)

## Let the content pass under a toolbar

Bands of color that reach the top of the window, under a bar with two buttons on
glass.

![A window called Glass with bands of color that go on under its title and its buttons](../assets/examples/glass_toolbar.webp)

- **Program:** [`glass_toolbar.rs`](../../../crates/bk/examples/glass_toolbar.rs)
- **In SwiftUI:** a `.toolbar` over content that ignores the safe area

**How it works**

1. The bar is in a `rect()` with an absolute place at the top, over the bands.
2. `TopGlass::new()` is the first child of that `rect()`: it blurs what is under the
   bar and fades out below it.
3. The style of the `Titlebar` clears its background; otherwise it would cover the
   glass.

**Read more:** [Media](../15-backdrops-and-media.md#media)

## Put glass over a list

A list of colored rows that scrolls under the bar and under a card of glass.

![A window called Glass window with colored rows under a clear bar and a card called Material](../assets/examples/glass_window.webp)

- **Program:** [`glass_window.rs`](../../../crates/bk/examples/glass_window.rs)
- **In SwiftUI:** `ZStack(alignment: .top) { List { … }; … }` with `.background(.regularMaterial)`

| Do this | What happens |
|---|---|
| Scroll the list | The colors move behind the bar and the card, blurred |

**How it works**

1. `Material::new(12.0)` is a sheet of glass that fills its parent, with corners of 12
   points. It goes first in the card, and the text after it.
2. The list, the bar and the card are three children of one `rect()`. The glass needs
   something beside it to blur: alone in the window it shows nothing.

**Read more:** [Who draws the blur](../15-backdrops-and-media.md#who-draws-the-blur)

## See also

- [Put buttons over a picture](windows.md#put-buttons-over-a-picture)
- [Reduced transparency](../15-backdrops-and-media.md#media)
