# 21. Charts

**Goal:** draw data with the kit's charts, from a line on an axis to a 3D
surface.
**Scope:** `bk::charts`, behind the `charts` feature
([1](01-what-is-barrierkit.md#the-crates)); the `CHART` tokens of `ctdesign`
([4](04-appearance-and-tokens.md)). Swift Charts is the model.
**Reader:** anyone who shows series, shares or measurements.
**Input:** numbers in `Vec<f64>`. **Output:** an accessible chart with axes,
a legend and a pointer readout.

## Steps

1. Turn on the feature: `bk = { …, features = ["charts"] }`.
2. Pick the chart:

   | Component | Marks | For |
   |---|---|---|
   | [`Chart`](#chart) | `MarkKind::Line`, `Area`, `Bar`, `Point` | Series on an axis |
   | [`SectorChart`](#sectorchart) | Pie, or donut | Shares of a total |
   | [`HeatMap`](#heatmap) | A grid of cells | Intensity by row and column |
   | [`StreamChart`](#streamchart) | Stream, or flow clock | Shares over time |
   | [`Chart3D`](#chart3d) | Surface, mesh or points | z = f(x, y), models, point clouds |

3. Create it with its accessible label and the data:

   ```rust
   Chart::new("CPU usage", MarkKind::Area)
       .stacked(true)
       .y_domain(0.0, 100.0)
       .unit("%")
       .series(Series::new("User", user))
       .series(Series::new("System", system))
   ```

4. Put it in the layout. Charts fill their parent's width, except
   `SectorChart` and the flow clock, which are squares; the height is
   `CHART.height` unless you set one.
5. Rebuild it with new values when the data changes; a `Chart` [animates](#animation)
   the change inside `with_animation`.

Every chart is one Skia element; axes, legend and readout are kit text. The
label is the accessible name (role `Figure`). The data are one text for assistive
apps: the last value and the range of each series of `Chart` and `StreamChart`,
and the range of a `HeatMap` and of `Chart3D::surface`. `SectorChart` has them in
its legend.

## Series

`Series::new(name, values)` is one named list of values. `name` and `values`
are public fields. The n-th series of a chart takes the n-th color of
`ChartStyle::series`: the blue, green, orange, purple, red, yellow and pink
system colors, light or dark with the appearance. The list starts again after
the last.

## Chart

`Chart::new(label, kind)` draws series on an axis, like Swift Charts' `Chart`.

| Option | Default | What it does |
|---|---|---|
| `.series(series)` | none | Adds a series |
| `.stacked(bool)` | `false` | Each series starts on top of the previous one, and negative values below zero under the previous negative one; unstacked bars stand side by side |
| `.interpolation(i)` | `Linear` | How points join |
| `.y_domain(min, max)` | from the data | Fixes the value axis |
| `.unit(unit)` | `""` | Suffix of every value: `"%"`, `" MB"` |
| `.x_labels(labels)` | none | Turns the samples into categories, with a label each; about six are shown |
| `.rule(value, label)` | none | A reference line with its label above it |
| `.height(px)` | `CHART.height` | Height of the data area |
| `.chart_legend(Visibility)` | `Automatic` | `Hidden`: no legend, and so no value readout, below; the chart is as high as its data area |
| `.scrollable(bool)` | `false` | Zoom and pan the visible samples |
| `.horizontal(bool)` | `false` | With `MarkKind::Bar`: categories on the left, values below |

| `MarkKind` | Swift Charts | Draws |
|---|---|---|
| `Line` | `LineMark` | A line per series |
| `Area` | `AreaMark` | A line with a fill at `CHART.area_opacity` |
| `Bar` | `BarMark` | Bars, grouped or stacked; the far end of a bar or of a whole stack is rounded by `CHART.bar_radius` |
| `Point` | `PointMark` | A dot per value |

| `Interpolation` | Points join with… |
|---|---|
| `Linear` (default) | Straight segments |
| `Monotone` | A curve that never overshoots the data |
| `Step` | Steps |

### Axes

- The value axis is on the trailing side and the legend below, as in Swift
  Charts.
- Without `.y_domain`, the axis starts at 0 (or the lowest negative value) and
  ends at the next round tick. Ticks are steps of 1, 2 or 5 × 10ⁿ, about
  `CHART.ticks` of them.
- Each value label is centered on its line, so the labels at both ends pass the
  data area by half a line. Leave that room if a parent clips the chart.
- With `.x_labels`, half a category stays free before the first sample and
  after the last, and a dashed line marks the edge of each labeled category.
  Without them, a line, area or point chart runs from side to side.
- A bar fills all of its category but `CHART.bar_gap`. Bars side by side share
  that width, and each leaves the same part of its place empty.
- A dot or a line on the edge of the data area is drawn whole: it passes the
  edge by half its size. While a scrolled chart hides samples on one side, that
  side cuts the marks.

### Pointer and selection

1. With the pointer over the chart, a rule marks the nearest sample and the
   legend shows each series' value there. Without a pointer it shows the last
   value.
2. A click pins the selection, like `chartXSelection`: the rule stays and an
   annotation shows the category and the values. It uses the tooltip look and
   moves to the left of the rule in the right half.
3. A second click on the same sample clears it. A drag that scrolls does not
   select.

With `.scrollable(true)`, the vertical wheel zooms around the pointer, and
horizontal scrolling or a drag moves the visible window. The window never
leaves the data or drops below `CHART.scroll_min_span` samples. A horizontal
bar chart does not scroll.

### Animation

When the series change, the chart shows the new values at once, as Swift Charts
does. Inside `with_animation` each mark moves in a straight line from its place
on the old value axis to its place on the new one with that animation, and new
points grow from 0. The axis marks that both axes have move too; the ones that
leave fade out and the new ones fade in, line and label, also past the ends of
the data area. A change midway goes on from what is drawn, at the same speed.

`ChartStyle.animation` animates every change without `with_animation`. With
reduced motion the change is immediate
([14. Animations](14-animations.md#reduced-motion)).

## SectorChart

`SectorChart::new(label)` shows shares of a total, like `SectorMark`.

| Option | Default | What it does |
|---|---|---|
| `.slice(name, value)` | none | Adds a sector; negative values count as 0 |
| `.donut(bool)` | `false` | Leaves a hole of `CHART.sector_inner` of the radius and shows the total in it |
| `.unit(unit)` | `""` | Suffix of the values |
| `.size(px)` | `CHART.height` | Side of the square the chart fills |

- Sectors start at twelve and run clockwise. The sides of each move in by
  `CHART.sector_inset` points, so a gap is twice that and equally wide from the
  hole to the rim, and `CHART.sector_radius` rounds the corners. A sector
  thinner than its gap is not drawn. A thin sector
  takes the largest radius that fits, and a pie keeps its point at the center.
- The legend, below, shows each value and its percentage.
- With the pointer over a sector, the others drop to
  `CHART.unselected_opacity`, and the donut shows that sector's value and
  name, like `chartAngleSelection`.

## HeatMap

`HeatMap::new(label, rows)` draws `rows: Vec<Vec<f64>>` as a grid of rounded
cells, like a chart of `RectangleMark`s. Each cell mixes from the control
background (lowest value) to the accent (highest). `.height(px)` sets its
height; default `CHART.height`. It has no axis labels or legend.

## StreamChart

`StreamChart::new(label)` stacks series around a moving center line, so the
shape shows how each share changes.

| Option | Default | What it does |
|---|---|---|
| `.series(series)` | none | Adds a layer |
| `.polar(bool)` | `false` | Wraps time around a clock: the flow clock |
| `.unit(unit)` | `""` | Suffix of the values |
| `.x_labels(labels)` | none | Category labels, as in `Chart`; not with `.polar(true)` |
| `.size(px)` | `CHART.height` | Height; with `.polar(true)`, the side of the square |

- The baseline is the "wiggle" one (Byron and Wattenberg), which minimizes the
  slope of the layers. The series that peak first go to the middle.
- A value axis and its grid show the distance to the center line; the flow
  clock has rings instead.
- With `.polar(true)`, time starts at twelve and runs clockwise. The last
  sample stops one step short of twelve, so the start and the end do not
  touch. The center leaves a hole of `CHART.stream_hole`.
- With the pointer over it, the legend shows each series' value at that time.

## Chart3D

`Chart3D` draws in a box from −1 to 1 on each axis, like Swift Charts'
`Chart3D`.

| Constructor | Draws |
|---|---|
| `Chart3D::surface(label, grid)` | A surface: `grid[row][column]` is the height; columns run along x, rows along z, and the heights fill the box |
| `Chart3D::mesh(label, vertices, triangles)` | A closed model of `[x, y, z]` vertices and index triangles, fitted to the box with its proportions |
| `Chart3D::points(label, points)` | A point cloud of `[x, y, z]` in box coordinates |

`.height(px)` sets the height; default `CHART.height_3d`. Colors go from the
first series color (low) to the third (high) along y. The projection runs on
the CPU and the triangles go to the GPU in a single draw.

A segmented control above the chart picks the camera:

1. **Free**, like Blender: dragging with the left or middle button orbits;
   Shift + drag or the right button pans; the wheel zooms between
   `CHART.zoom_min` and `CHART.zoom_max`. The drag continues when the pointer
   leaves the area.
2. **Custom:** sliders for azimuth, inclination and zoom. **Keep this camera**
   copies the camera on screen there.
3. **Fixed planes:** front (XY), top (XZ), side (YZ) and isometric. A drag or
   the wheel switches to Free from the same pose.

The first pose is `CHART.azimuth` and `CHART.inclination`. Below the chart, an
accessible readout shows azimuth, inclination and zoom.

[`chart_3d.rs`](../../crates/bk/examples/chart_3d.rs) shows the three
constructors: `cargo run -p bk --features charts --example chart_3d`.

## Look

Every value is a `CHART` token in `components.chart` of
[`components.json`](../../crates/ctdesign/tengen/components.json):

| Token | Use |
|---|---|
| `height` | Default height of the data area |
| `line-width`, `point-size` | Line thickness, point diameter |
| `bar-gap`, `bar-radius` | Share left empty of a category and of the place of each bar; corner of the far end |
| `area-opacity` | Area fills |
| `grid-width`, `rule-width`, `grid-dash` | Grid and rules; dash and space of the lines across the categories |
| `ticks` | Desired value axis ticks |
| `y-axis-width`, `axis-gap` | Value column width; gap to the labels |
| `legend-swatch`, `legend-gap` | Legend dot; gap between entries |
| `sector-inner`, `sector-inset`, `sector-radius` | Donut hole, half the gap in points and sector corner |
| `unselected-opacity` | Unselected sectors |
| `heat-gap`, `heat-radius` | Heat map cell gap and corner |
| `stream-hole`, `guide-rings` | Center hole and guide rings of the flow clock |
| `hover-opacity` | Hovered row of horizontal bars |
| `height-3d`, `box-scale` | Default `Chart3D` height; box edge as a share of the smaller side |
| `ambient-light`, `depth-scale` | Light a mesh face keeps facing away; point growth toward the camera |
| `azimuth`, `inclination` | First `Chart3D` pose |
| `drag-degrees` | Degrees per point when orbiting |
| `zoom-min`, `zoom-max`, `wheel-zoom` | Zoom limits and rate per wheel point |
| `scroll-min-span` | Fewest visible samples when zooming in |

### Style

The five charts draw from one `ChartStyle`, built from these tokens: series
colors, grid, labels, legend, readout, line widths, marks and animation.
`.style(|s| ..)` changes one chart and `Theme::tengen().style(|s: ChartStyle| ..)`
every chart of the app. The fields and which chart draws each are in
[Styles and themes](../../crates/bk/src/styles/chart.rs).

## Helpers

| Function | What it does |
|---|---|
| `format_value(value, unit)` | Formats a value as the charts do: no decimals for whole numbers and from 100 up, one from 10, two below; then `unit`. `4.256, "%"` → `4.26%` |
