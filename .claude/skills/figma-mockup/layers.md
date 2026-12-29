# The format of `mockup.json`

**Goal:** say what [`pack.js`](pack.js) reads.
**Scope:** the file and each kind of layer. How to obtain the values is in
[`SKILL.md`](SKILL.md).
**Reader:** an agent that writes a capture hook or edits a mockup by hand.
**Input:** an element tree after layout. **Output:** `mockup.json`.

Sizes are in points. A color is `aarrggbb` in hex: `ff0270f5` is opaque,
`1e000000` is black at 12 %. A complete, small file is the `example` in
[`test.js`](test.js).

## The file

| Key | Value |
|---|---|
| `page` | Name of the Figma page. The plugin makes it if it is missing |
| `font` | Font family; `Inter` when left out |
| `scenes` | List of `{ "n": name, "size": [w, h], "c": [layers] }`. The first one starts the prototype |
| `components` | Optional. List of `{ "id": id, "n": name, "w": layer }`. Names like `Switch/State=On` become one component set per control |
| `colors` | Optional. List of `[color, name, scopes]`. Each becomes a color variable, and every fill of that exact color is bound to it |
| `texts` | Optional. List of `[name, size, weight, line height]`. Each becomes a text style, applied to texts of one run with those three numbers |
| `svgs` | Optional. `{ id: "<svg …>" }` |
| `images` | Optional. `{ id: PNG in base64 }` |

## Every layer

| Key | Value |
|---|---|
| `k` | Kind: `F` frame, `T` text, `V` vector, `I` image, `C` instance of a component |
| `n` | Name of the layer |
| `b` | `[x, y, w, h]` inside its parent |
| `o` | Opacity, 0 to 1 |
| `esc` | Scale applied after building |
| `go` | Name of the scene a click goes to |
| `open` | Name of the scene a click opens on top, as a menu or a sheet |
| `back` | `1`: a click goes back |
| `close` | `1`: a click closes the scene opened on top |

## Frame (`F`)

| Key | Value |
|---|---|
| `c` | Child layers |
| `f` | Fill color |
| `gr` | Two colors: a gradient from top to bottom |
| `gd` | `[kind, angle, stops]`: `L` linear, `R` radial or `C` angular, with Figma's `gradientStops` |
| `r` | Corner radius, or four of them from the top left, clockwise |
| `sm` | Corner smoothing, 0 to 1 |
| `bd` | `[[color, width, align]]`: width is a number or `[top, right, bottom, left]`; align is `I` inside, `O` outside or `C` centered |
| `sh` | Shadows: `[x, y, blur, spread, color]`, with a sixth `"I"` for an inner one |
| `gl` | `1`: glass, drawn as a translucent fill with a background blur |
| `cl` | `1`: clips its content |
| `sc` | `1`: scrolls vertically in the prototype |

## Text (`T`)

| Key | Value |
|---|---|
| `s` | Runs: `[text, size, weight, color, letter spacing, underline, italic]`. Weight is 300 to 800; the last two are `0` or `1` |
| `lh` | Line height |
| `al` | `L`, `C`, `R` or `J` |
| `br` | Positions in the text where the app broke the line |
| `lw`, `ll` | Width of the widest line and left edge of the text inside `b`, as the app measured them. With them the plugin places the text and reports one that comes out more than 3 pt wider or narrower |
| `tr` | Number of lines after which the text is cut with an ellipsis |

## Vector (`V`), image (`I`), instance (`C`)

| Kind | Key | Value |
|---|---|---|
| `V` | `v` | An id of `svgs` |
| `I` | `i` | An id of `images` |
| `C` | `id` | The `id` of a component |
