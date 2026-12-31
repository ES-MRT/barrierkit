# Draw shapes, charts and shaders

When no control draws what you need. From the simplest to the most free: shapes, a
gradient, a chart, a canvas and a shader.

Start with the first one that can do the job. Shapes and charts follow light and dark
by themselves and a screen reader can name them; on a canvas all that is yours to do.

## Draw shapes

Six shapes three times: filled, with a border and with a gradient.

![A window called Shapes with rectangles, a capsule, a circle, an ellipse and a curve, in blue, as outlines and in orange and pink](../assets/examples/shapes.webp)

- **Program:** [`shapes.rs`](../../../crates/bk/examples/shapes.rs)
- **In SwiftUI:** `Circle().fill(.tint)`, `RoundedRectangle(cornerRadius: 18).strokeBorder(.tint, lineWidth: 4)`

**How it works**

1. A shape fills the room it is given. `framed` puts each one in a box of 72 points.
2. `.fill(style)` paints the inside. `.stroke_border(style, 4.0)` paints a line that
   stays inside the shape.
3. `ShapeStyle::Accent` is the color the person chose for the desktop, and
   `ShapeStyle::Gradient`, several colors one after another.
4. `Path` draws any figure: `.move_to` sets the pen down, `.add_line` and
   `.add_curve` draw, `.close_subpath` goes back to the start.
5. `.clip_shape(Shape::Circle)` cuts any view, such as a photo, with a shape.

**Change it:** give `sunset()` a third color.

**Read more:** [Shapes](../05-controls.md#shapes)

## Paint a mesh gradient

Nine colors on a grid of nine points, blended into one soft picture.

![A window called Mesh gradient filled with a blend of orange, light blue and dark blue](../assets/examples/mesh_gradient.webp)

- **Program:** [`mesh_gradient.rs`](../../../crates/bk/examples/mesh_gradient.rs)
- **In SwiftUI:** `MeshGradient(width: 3, height: 3, points: […], colors: […])`

**How it works**

1. `MeshGradient::new(3, 3, points, colors)` takes a grid of three by three.
2. The points go from 0 to 1, row by row, and there is one color for each, in the same
   order.
3. The middle point is not in the middle: `(0.6, 0.4)`. Moving a point bends the
   colors around it.

**Change it:** move the middle point to `(0.2, 0.8)`.

**Read more:** [Mesh gradient](../15-backdrops-and-media.md#mesh-gradient)

## Show a chart in three dimensions

Three charts you can turn with the pointer: a figure, a surface and a cloud of
points.

![A window called Chart3D with the head of a monkey in a box, over a surface with a peak in its center](../assets/examples/chart_3d.webp)

- **Program:** [`chart_3d.rs`](../../../crates/bk/examples/chart_3d.rs). It needs a feature
of the kit: `cargo run -p bk --features charts --example chart_3d`
- **In SwiftUI:** `Chart3D { SurfacePlot(x: "X", y: "Y", z: "Z") { x, z in … } }`

| Do this | What happens |
|---|---|
| Drag a chart | It turns |
| Press **Front**, **Top** or **Side** | It turns to that side |

**How it works**

1. `Chart3D::points("Clusters", points)` takes a list of `[x, y, z]`. This is the one
   to use for measurements.
2. `Chart3D::surface("sin(r) / r", heights)` takes rows of heights, as a map of a
   mountain.
3. `Chart3D::mesh("Suzanne", &vertices, &triangles)` draws any figure. `suzanne()`
   reads one from a file.
4. `GroupBox` puts a title and a box around each, and `ScrollView` lets the three fit
   in one window.

For bars, lines and sectors, which most apps need, see the chapter below.

**Read more:** [Charts](../21-charts.md)

## Draw where the pointer is

A blank page: a ring follows the pointer, and each press or drag leaves dots.

![A window called Canvas Pointer with a wave of blue dots, the points of a drag](../assets/examples/canvas_pointer.webp)

- **Program:** [`canvas_pointer.rs`](../../../crates/bk/examples/canvas_pointer.rs)
- **In SwiftUI:** `.onContinuousHover { phase in … }` and `.gesture(DragGesture(minimumDistance: 0).onChanged { … })`

| Do this | What happens |
|---|---|
| Move the pointer | The ring follows it |
| Drag | It leaves a trail of dots |

**How it works**

1. `Canvas::new(revision, painter)` gives you the area, and `painter` draws on it with
   Skia, the library that draws the whole kit.
2. The canvas draws again only when `revision` changes. That is why each move adds one
   to it.
3. `.on_continuous_hover` says where the pointer is, and `HoverPhase::Ended`, that it
   left.
4. `DragGesture::new().minimum_distance(0.0)` begins at the press, so a click counts as
   a drag that does not move.

**Change it:** draw a line between the dots instead of the dots.

**Read more:** [Canvas](../05-controls.md#canvas),
[Gestures](../05-controls.md#gestures)

## Animate a small drawing

Four bars that dance while music plays and rest when it stops.

![A window called Now Playing with four small red bars over a switch that is on](../assets/examples/now_playing.webp)

- **Program:** [`now_playing.rs`](../../../crates/bk/examples/now_playing.rs)
- **In SwiftUI:** `TimelineView(.animation(minimumInterval: 1 / 30, paused: !isPlaying)) { _ in Canvas { … } }`

| Do this | What happens |
|---|---|
| Turn off the switch | The bars stop where they are, and the program does no more work |

**How it works**

1. `Bars` implements `Drawing`. `draw` runs for every frame; `delta` is how many
   seconds went by, so the bars move at the same speed on any display.
2. `.minimum_interval(Duration::from_millis(33))` draws 30 times a second. A small
   drawing that is always there does not need more, and the battery lasts longer.
3. `.paused(true)` stops it.

**Read more:** [Canvas](../05-controls.md#canvas)

## Write a shader

A light that travels and leaves a trail. The graphics card draws it, point by point.

![A window called Shader Passes with an orange light and the trail it leaves](../assets/examples/shader_passes.webp)

- **Program:** [`shader_passes.rs`](../../../crates/bk/examples/shader_passes.rs)
- **In SwiftUI:** an `MTKView` with a compute pass

**How it works**

1. A **shader** is a small program that the graphics card runs for each point of a
   picture and that answers its color. `FADE` is one, written in SkSL.
2. It reads the picture of the frame before, makes it a little darker (`* 0.97`) and
   adds the light on top. Repeated every frame, that is the trail.
3. `Texture` keeps the picture from one frame to the next, and `texture.pass(…)` runs
   the shader over it.
4. `.paused(*use_reduced_motion().read())` stops it for people who asked the system for
   less motion. Do the same in anything that moves by itself.

**Change it:** swap `0.97` for `0.9`: the trail is shorter.

**Read more:** [Shader passes](../15-backdrops-and-media.md#shader-passes)

## Fade several views as one

Three pairs of squares that overlap: one faded, one that pulses and one with a soft
edge.

![A window called Compositing group with three pairs of overlapping squares beside a Scroll edge button](../assets/examples/compositing_group.webp)

- **Program:** [`compositing_group.rs`](../../../crates/bk/examples/compositing_group.rs)
- **In SwiftUI:** `ZStack { … }.compositingGroup().opacity(0.5)` and `.layerEffect(…)`

| Do this | What happens |
|---|---|
| Press **Scroll edge** | The top of the third pair turns soft, as the content under a toolbar |

**How it works**

1. `CompositingGroup::new(effect)` draws its children on one sheet and applies the
   effect to the sheet.
2. With `GroupEffect::Opacity(0.5)` the pair fades as one picture. If you fade each
   square instead, you see one through the other where they overlap.
3. `GroupEffect::Shader` runs a shader over the sheet. One with a uniform called
   `time` moves by itself, and draws every frame while it is on screen.
4. `GroupEffect::ScrollEdge` blurs the first `depth` points.

**Read more:** [Backdrops and media](../15-backdrops-and-media.md)

## See also

- [Move letters one by one](text.md#move-letters-one-by-one)
- [Make things move](motion.md)
