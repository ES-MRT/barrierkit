# macOS Liquid Glass

**Goal:** describe Liquid Glass as macOS 27.2.1 renders and configures it, with
measured values, so that a compositor and the kit can reproduce it and a
parity check can say how close they are.
**Scope:** `NSGlassEffectView`, SwiftUI's `glassEffect`, `GlassEffectContainer`,
the glass buttons, the glass the window chrome uses (toolbar, sidebar, tab
control, scroll-edge bar) and the real menus and popovers. It starts at the
layer stack and ends at the model, its error, the shader descriptions and what
is not measured. The ordinary materials are in
[`macos-materials.md`](macos-materials.md) and the desktop surfaces in
[`macos-blur.md`](macos-blur.md).
**Reader:** whoever writes the glass pass of the compositor, the kit's glass or
a parity check.
**Input:** a probe that builds the views in its own process, reads their layer
tree and captures their window ([Method](#2-method)).
**Output:** the measured model, the configuration per variant, state and size,
a parity procedure with its tolerance, and the shader descriptions.

## Steps

1. Read [Findings](#1-findings).
2. Read [Method](#2-method) before trusting a number: it says where each value
   comes from.
3. To configure a glass, take the look of [Configuration](#4-configuration) and
   the size rules of [Size](#5-size).
4. To draw it, follow [The model](#6-the-model) and
   [Shader descriptions](#9-shader-descriptions).
5. To check a result, run [Parity check](#8-parity-check).
6. To know which surfaces follow the Appearance › Liquid Glass slider, read [section 14](#14-which-surfaces-follow-the-slider-audit-2026-11-22);
   to measure the cells it leaves open, run [section 15](#15-the-states-the-user-runs); to move a glass to the compositor, read
   [section 16](#16-for-the-kit-when-the-glass-moves-to-the-compositor).

---

## 1. Findings

1. **One filter.** A glass is a `CABackdropLayer` at layer scale 0.5 with the
   private filter `glassBackground` (77 named inputs) over a `CASDFLayer` that
   holds the shape. AppKit and SwiftUI build the same stack. `[R]`
2. **Half-resolution backdrop.** The backdrop is a 2x2 box average read back with
   bilinear filtering at the texel centres: a one-pixel line spreads as
   1/8, 3/8, 3/8, 1/8. The kit's test reproduces three line captures within one
   level. `[C]`
3. **The glass refracts.** Inside the edge, over `InnerRefractionHeight` pixels,
   the lens reads the backdrop from further in, along the normal, by a
   scale-free exponential profile ([section 6.2](#62-lens)). The earlier verdict
   of "no lensing" ([section 11](#11-corrections)) came from the shell
   surfaces and 1x boundary tests; a lens needs structure at the edge to show.
   `[C]`
4. **Blur.** `BlurRadius` is a Gaussian sigma in half-resolution texels, so
   2 x radius x the share at that depth in pixels at scale 1, capped near
   28 px. The share runs from `BlurOpacity0` deep inside to `BlurOpacity1` one
   pixel inside. Clear has radius 0 and no blur in the active look. `[C]`
5. **Tone.** `out = black + (white - black) x saturate(c) x (1 - (1 - cap) x luma)`,
   mixed with the fill by its alpha, in the display's device values. It
   reproduces every variant without a blur fill within 0.6 levels (rms 0.35);
   the blur fill is a tone delta of 0.6 to 8.5 levels. `[C]`
6. **State changes the inputs.** The active look (a key window or a
   non-activating panel) and the inactive look (a non-key window) differ;
   Reduce Transparency and Increase Contrast change them again. They are read
   per process, with the probe's own flags. `[R]`
7. **Size changes the inputs.** Eleven inputs are piecewise linear in the shorter
   side `m` of the shape ([section 5](#5-size)); the blur disappears below
   `m` = 64. `[R]`
8. **Rim, ring and shadow** are two angle profiles times two distance profiles
   (rank 2: rms 0.7 to 1.3 levels over the circle captures). `[C]`
9. **Tint** is an alpha blend between the glass and the tint colour as the
   glass shows it. `[C]`
10. **A container** shares one backdrop and one SDF between its children;
    `smoothness` equals the spacing; the union is a smooth minimum whose
    blend is 0.8 of the spacing. `glassEffectUnion` merges the shapes into one
    element before the filter reads its size. `[R]` `[C]`
11. **Real menus and popovers** are this glass, the Dock's tone matches
    variant 3 (rms 2.4 levels) and the window sidebar is variant 18. `[C]` `[R]`
12. **Interaction.** Forcing `_interactionState` to hovered or pressed maps every
    pixel of the glass as `out' = gain x out + offset`, the same for regular and
    clear, within 1 level ([section 7](#7-interaction-merging-and-morphing)). `[C]`
13. **The Appearance › Liquid Glass slider** (`NSGlassTintAmount`, 0 to 1) moves
    the blur fill, the face fill and cap and the read scale of every
    `glassBackground`: `ctappearance::liquid_glass::tinted` reproduces the tone
    within 2.3 levels and the width of a step within 2 px
    ([section 13](#13-the-appearance--liquid-glass-slider-nsglasstintamount-measured-2026-11-22)). Which surfaces follow it is
    [section 14](#14-which-surfaces-follow-the-slider-audit-2026-11-22). `[R]` `[C]`
14. **Not measured:** what makes the pointer trigger it (posted events changed
    nothing), scale 2, the system switches, tint at every alpha, the outer
    refraction ([section 12](#12-not-measured)).

## 2. Method

Three sources, in this order of trust. Each value says which one it comes from:
`[C]` captured, `[R]` read, `[A]` API.

1. `[C]` **Captured:** `screencapture -l <window>` of a probe window that holds
   the glass over a backdrop image drawn pixel for pixel. The reference is the
   same window without the glass, or the pixels outside the glass. PNGs are
   read raw (PIL on the file bytes): the panel's profile is wide gamut and the
   system mixes in the display's device space, so converting with `sips`
   moves saturated colours by 10 to 20 levels and leaves grays alone. A
   non-activating `NSPanel` shows the active look without the app being active,
   and a capture of it is pixel-identical to one of a key window (difference 0
   in the 7 pairs compared), so no focus is needed.
2. `[R]` **Read:** the layer tree of the probe's own process. The probe builds an
   `NSGlassEffectView` (or a SwiftUI `NSHostingView`), walks `CALayer.sublayers`
   and reads every input of every `CAFilter` and every property of every
   `CASDFEffect` with key-value coding. Nothing is injected and no setting
   changes: Reduce Transparency and Increase Contrast are flags on the probe's
   command line. A window that is not key reads the inactive look.
3. `[A]` **API:** the SDK headers and `.swiftinterface` files.

A captured value beats a read one. The probes are in
`~/src/probes/liquidglass/` (`README.txt`), the captures in
`~/src/captures/liquidglass/`; the probes print the 8 163 inputs again.

**Limits.** One display, scale 1, 2560 x 1440. Scale 2 needs a HiDPI display
mode, which is not authorised: every 2x cell is `not measured`. The session
screen was locked for part of the run; window-id captures still worked.

## 3. How a glass is built

| Layer | What it is |
|---|---|
| `NSGlassEffectView` backing layer | holds the content-holder layer and a hosted SwiftUI root (`_NSCoreHostingView`) |
| `SwiftUI.SDFLayer` | the glass of one `glassEffect` or one container |
| `CALayer` with `vibrantColorMatrix` (backdrop-aware) | the interaction veil: layer opacity 0 at rest, 0.1 hovered, 0.05 pressed through `_interactionState`; its effect on the pixels is the affine map of [section 7](#7-interaction-merging-and-morphing) |
| `CABackdropLayer`, filter `glassBackground`, scale 0.5, group `SwiftUI:<id>` | the glass |
| `CASDFLayer` (`CASDFOutputEffect`, `smoothness` 8) with `CASDFElementLayer` children | the shape: `mode` bounds, `operation` union, `cornerRadius`, continuous curve |
| `SDFPortalLayer` | the SDF read by the content |
| `CASDFLayer` with `CASDFKeyFillHighlightEffect`, opacity 0, filter `vibrantColorMatrix` | the highlight of the interactive state; inert at rest |
| tint: `CASDFLayer` with `CASDFGradientEffect` (distances -1, 0, 10) and a `CASDFLayer` with `CASDFFillEffect` and `destIn` | present only with a tint |
| `_contentLensing` 2: filter `glassForeground` (refraction -16 height 16, aberration -5 height 6.6) | the lens for the content above the glass |

A container (`NSGlassEffectContainerView`, `GlassEffectContainer`) keeps one
backdrop layer and one `CASDFLayer` for all its children, with one element per
child and `smoothness` equal to the spacing (8 for a lone glass). The inputs are
computed from each child's size; `glassEffectUnion` makes the children one
element, so the size is the union's.

## 4. Configuration

All 77 inputs, in the active look of a 200 x 160 shape. The size rules of
[section 5](#5-size) change eleven of them. Inputs the model does not read
say so; their values are in the CSV.

| Group | `glassBackground` input | Meaning | Regular dark | Regular light | Clear |
|---|---|---|---|---|---|
| lens | `InnerRefractionAmount` | Pixels the lens reads inward at the edge (negative = inward); the displacement is 0.831 times its magnitude | -60 | -60 | -60 |
| lens | `InnerRefractionHeight` | Depth in pixels of the lens zone; the profile is a function of depth over height | 20 | 20 | 20 |
| lens | `OuterRefractionAmount` | Lens outside the shape; no displacement measured outside the edge | 40 | 40 | 32 |
| lens | `OuterRefractionHeight` | Height of the outer zone; not measured | 32 | 32 | 20 |
| lens | `RefractionDistance0` | Not measured | -1 | -1 | -1 |
| lens | `RefractionDistance1` | Not measured | 0 | 0 | 0 |
| lens | `RefractionOpacity` | Scales the outer refraction; not measured | 0.6 | 0.6 | 0 |
| blur | `BlurDistance0` | Depth where the share is BlurOpacity0 (minus half the shorter side) | -80 | -80 | -80 |
| blur | `BlurDistance1` | Depth where the share is BlurOpacity1 | -1 | -1 | -1 |
| blur | `BlurDistance2` | Distance of BlurOpacity2 | 0 | 0 | 0 |
| blur | `BlurDistance3` | Distance of BlurOpacity3 | 0 | 0 | 0 |
| blur | `BlurOpacity0` | Share of the radius at BlurDistance0 (deep inside) | 0.8 | 0.8 | 0 |
| blur | `BlurOpacity1` | Share at BlurDistance1 (1 px inside) | 0.4 | 0.4 | 0 |
| blur | `BlurOpacity2` | Share at distance 0 (the edge), first of two | 0.5 | 0.5 | 0 |
| blur | `BlurOpacity3` | Share at distance 0, second; outside the shape | 1 | 1 | 0 |
| blur | `BlurRadius` | Gaussian sigma in half-resolution texels: 2 x radius pixels at scale 1, capped near 28 px | 5 | 5 | 0 |
| face | `FaceColorMatrixBlack` | Output for a black input | 0.125 | 0.4 | 0.125 |
| face | `FaceColorMatrixFillColor` | Colour mixed over the tone by its alpha | (0.125, 0.125, 0.125, 0) | (1, 1, 1, 0) | (1, 1, 1, 0) |
| face | `FaceColorMatrixMaxLuma` | HDR cap, same as the SDR one in SDR | 0.45 | 1 | 1 |
| face | `FaceColorMatrixMaxLumaSDR` | Cap: the tone is scaled by 1 - (1 - cap) x luma | 0.45 | 0.94 | 1 |
| face | `FaceColorMatrixSaturation` | Saturation about the Rec. 709 luma, in device values | 1.3 | 1.2 | 1.06 |
| face | `FaceColorMatrixWhite` | Output for a white input (before the cap) | 1.125 | 1.03 | 1.08 |
| face | `FaceOpacity` | Share of the face tone; 0 leaves the half-resolution backdrop | 1 | 1 | 1 |
| blur fill | `BlurFillBlurRadius` | A second blur; its effect is a tone delta of 0.6 to 8.5 levels | 8 | 8 | 0 |
| blur fill | `BlurFillDarkenOpacity` | Dark scheme: darkens mid-tones by up to 6 levels | 0.675 | 0 | 0 |
| blur fill | `BlurFillLightenOpacity` | Light scheme: lightens mid-tones by up to 8 levels | 0 | 0.675 | 0 |
| blur fill | `BlurFillNormalOpacity` | Not measured | 0 | 0 | 0 |
| bleed | `BleedAmount` | Under 1.5 levels on gray; not modelled | 56 | 56 | 0 |
| bleed | `BleedBlurRadius` | idem | 56 | 56 | 0 |
| bleed | `BleedColorMatrixBlack` | idem | 0.125 | 0.9 | 0.75 |
| bleed | `BleedColorMatrixFillColor` | idem | nil | nil | nil |
| bleed | `BleedColorMatrixSaturation` | idem | 1 | 1.2 | 1.2 |
| bleed | `BleedColorMatrixWhite` | idem | 0.5 | 1 | 1 |
| bleed | `BleedDarkenBlend` | idem | false | true | true |
| bleed | `BleedDistance0` | idem | 1 | 1 | 1 |
| bleed | `BleedDistance1` | idem | 0 | 0 | 0 |
| bleed | `BleedHeight` | idem | 56 | 56 | 0 |
| bleed | `BleedOpacity` | idem | 0.8 | 0.5 | 0 |
| shadow | `ShadowAmount` | Clear only; no visible shadow | 0 | 0 | 75 |
| shadow | `ShadowBlurRadius` | Not measured | 0 | 0 | 0 |
| shadow | `ShadowColorMatrixBlack` | Not measured | 0 | 0 | 0 |
| shadow | `ShadowColorMatrixFillColor` | Shadow colour | (0, 0, 0, 0.3) | (0, 0, 0, 0.3) | (0, 0, 0, 0.1) |
| shadow | `ShadowColorMatrixSaturation` | Not measured | 1 | 1 | 1.2 |
| shadow | `ShadowColorMatrixWhite` | Not measured | 1 | 1 | 1 |
| shadow | `ShadowDistanceOffset` | Not measured | 0 | 0 | 0 |
| shadow | `ShadowHeight` | idem | 0 | 0 | 64 |
| shadow | `ShadowOffset` | Offset of the outer shadow (x, y) | (0, 8) | (0, 8) | (0, 8) |
| shadow | `ShadowOpacity` | Strength of the outer shadow (regular) | 0.6 | 0.4 | 0 |
| shadow | `ShadowRadius` | Blur of the outer shadow in points | 24 | 24 | 0 |
| shadow | `ShadowVibrancyContribution` | Not measured | 0 | 0 | 0 |
| ring shadow | `RingShadowBlurRadius` | Blur of the ring | 5 | 5 | 0 |
| ring shadow | `RingShadowMask` | Not measured | 1 | 1 | 0 |
| ring shadow | `RingShadowOffset` | Inner dark ring, pushed downward by this offset | 8 | 8 | 0 |
| ring shadow | `RingShadowOpacity` | 0.06 in the active regular glass; 0 in clear | 0.06 | 0.06 | 0 |
| ring shadow | `RingShadowStrokeWidth` | Width of the ring | 4 | 4 | 0 |
| highlight | `KeyFillHighlightAmount` | Strength of the lobe; 0 turns the side line white | 0.4 | 0.4 | 0.4 |
| highlight | `KeyFillHighlightAngle` | pi/2: the key light is above, the fill below | 1.5708 | 1.5708 | 1.5708 |
| highlight | `KeyFillHighlightColorBias` | Darkens the edge outside the lobe | -0.25 | -0.25 | -0.25 |
| highlight | `KeyFillHighlightEffectOffset` | Not measured | -1 | -1 | -1 |
| highlight | `KeyFillHighlightHeight` | Height of the 1 px key and fill line | 1 | 1 | 1 |
| highlight | `KeyFillHighlightSpread` | Angular width of the lobe | 1.309 | 1.6755 | 1.309 |
| highlight | `KeyFillHighlightSpreadSDR` | SDR spread | 1.309 | 1.85 | 1.309 |
| hdr | `Clamp` | No visible effect in SDR | 1.3083 | 1.0696 | 1.1917 |
| hdr | `ClampPreserveHue` | No visible effect | false | false | false |
| hdr | `MaxHeadroom` | HDR | 9999 | 9999 | 9999 |
| hdr | `SDRGradientDistance0` | HDR | 0 | 0 | 0 |
| hdr | `SDRGradientDistance1` | HDR | 0 | 0 | 0 |
| hdr | `SDRHoldingToneEnabled` | HDR | false | false | false |
| hdr | `SDRHoldingToneWhite` | HDR | 1 | 1 | 1 |
| hdr | `SDRShadowOpacity` | HDR | 0 | 0 | 0 |
| aberration | `AberrationAmount` | nil in every variant read | nil | nil | nil |
| aberration | `AberrationAngle` | nil | nil | nil | nil |
| aberration | `AberrationHeight` | nil | nil | nil | nil |
| aberration | `AberrationOffset` | nil | nil | nil | nil |
| wiring | `SourceSublayerName` | Name of the SDF layer the filter reads | @0 | @0 | @0 |

### 4.1 State

| Look | State | Blur r | Blur shares | White | Black | Sat | Cap | Fill | Lens |
|---|---|---|---|---|---|---|---|---|---|
| regular dark | active | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 |
| regular dark | inactive | 5 | (0.8, 0.8, 1, 1) | 1.125 | 0.08 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 |
| regular dark | Reduce Transparency | 50 | (1, 1, 0.1, 0.1) | 0.2 | 0.2 | 0.7 | 0.45 | (0, 0, 0, 0) | 0/0 |
| regular dark | Increase Contrast | 5 | (0.8, 0.4, 0.5, 1) | 0.3 | 0.1 | 0.8 | 0.45 | (0.12, 0.12, 0.12, 0.4) | -60/20 |
| regular dark | both | 50 | (1, 1, 0.1, 0.1) | 0.3 | 0.1 | 0.8 | 0.45 | (0.12, 0.12, 0.12, 0.4) | 0/0 |
| regular light | active | 5 | (0.8, 0.4, 0.5, 1) | 1.03 | 0.4 | 1.2 | 0.94 | (1, 1, 1, 0) | -60/20 |
| regular light | inactive | 5 | (0.8, 0.8, 1, 1) | 0.96 | 0.4 | 1.2 | 0.94 | (1, 1, 1, 0) | -60/20 |
| regular light | Reduce Transparency | 50 | (1, 1, 0.1, 0.1) | 1.03 | 0.9 | 0.9 | 0.94 | (1, 1, 1, 0) | 0/0 |
| regular light | Increase Contrast | 5 | (0.8, 0.4, 0.5, 1) | 1.03 | 0.5 | 0.8 | 0.94 | (1, 1, 1, 0.45) | -60/20 |
| regular light | both | 50 | (1, 1, 0.1, 0.1) | 1.03 | 0.5 | 0.8 | 0.94 | (1, 1, 1, 0.45) | 0/0 |
| clear dark | active | 0 | (0, 0, 0, 0) | 1.08 | 0.125 | 1.06 | 1 | (1, 1, 1, 0) | -60/20 |
| clear dark | inactive | 10 | (1, 1, 1, 1) | 0.8 | 0.05 | 1 | 1 | (1, 1, 1, 0.05) | -60/20 |
| clear dark | Reduce Transparency | 50 | (1, 1, 1, 1) | 0 | 0.125 | 0.7 | 1 | (0, 0, 0, 0.25) | 0/0 |
| clear dark | Increase Contrast | 0 | (0, 0, 0, 0) | 0.6 | 0.1 | 0.8 | 1 | (0, 0, 0, 0.35) | -60/20 |
| clear dark | both | 50 | (1, 1, 1, 1) | 0.6 | 0.1 | 0.8 | 1 | (0, 0, 0, 0.35) | 0/0 |
| clear light | active | 0 | (0, 0, 0, 0) | 1.08 | 0.125 | 1.06 | 1 | (1, 1, 1, 0) | -60/20 |
| clear light | inactive | 10 | (1, 1, 1, 1) | 0.95 | 0.2 | 1 | 1 | (1, 1, 1, 0.1) | -60/20 |
| clear light | Reduce Transparency | 50 | (1, 1, 1, 1) | 0 | 0.125 | 0.9 | 1 | (1, 1, 1, 0.25) | 0/0 |
| clear light | Increase Contrast | 0 | (0, 0, 0, 0) | 0.6 | 0.1 | 0.8 | 1 | (0, 0, 0, 0.35) | -60/20 |
| clear light | both | 50 | (1, 1, 1, 1) | 0.6 | 0.1 | 0.8 | 1 | (0, 0, 0, 0.35) | 0/0 |

The inactive look reads the same pipeline with other inputs: gray 128 gives 117
(regular dark), 171 (regular light), 116 and 158 (clear), which the face formula
reproduces within 1.5 levels. Reduce Transparency over regular dark is a
constant 51 (`white` = `black` = 0.2); its blur radius is 50 and its blur is
capped. Increase Contrast adds a fill of alpha 0.4 and narrows `white` to
`black`. Clear is the same in light and dark in the active look.
`subdued`, `scrim` and `contentLensing` change inputs too; they are in
the CSV only through the probe's `-set` flags, not captured.

### 4.2 Variants

`NSGlassEffectView._variant` has 23 values; 13 and 15 have no `glassBackground`.
Active look, dark, 200 x 160:

| Variant | Blur r | Blur shares | White | Black | Sat | Cap | Fill (dark) | Lens | Outer lens | Shadow | Seen as |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 | 40/32 | 0.6 | same as 1 |
| 1 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 | 40/32 | 0.6 | `style` regular, `.regular`, real menus |
| 2 | 0 | (0, 0, 0, 0) | 1.08 | 0.125 | 1.06 | 1 | (1, 1, 1, 0) | -60/20 | 32/20 | 0 | `style` clear, `.clear` |
| 3 | 0 | (0, 0, 0, 0) | 0.92 | 0.05 | 1.25 | 0.75 | (0, 0, 0, 0.02) | -28.8/12.8 | 0/0 | 0 | Dock (tone) |
| 4 | 0.5 | (1, 0.5, 0.5, 1) | 0.3 | 0.05 | 0.8 | 1 | (0, 0, 0, 0) | -41.6/9.6 | 0/0 | 0 |  |
| 5 | 0.5 | (1, 0.5, 0.5, 1) | 0.3 | 0.05 | 0.8 | 1 | (0, 0, 0, 0) | -60/20 | 0/0 | 0 |  |
| 6 | 3 | (0.5, 1, 0.5, 1) | 1 | 0.5 | 1 | 1 | nil | -57.733/6 | 0/0 | 0 |  |
| 7 | 0 | (0, 0, 0, 0) | 1.08 | 0.125 | 1.06 | 1 | (1, 1, 1, 0) | -60/20 | 32/20 | 0 |  |
| 8 | 0 | (0, 0, 0, 0) | 1.08 | 0.125 | 1.06 | 1 | (1, 1, 1, 0) | -60/20 | 32/20 | 0 |  |
| 9 | 0 | (0, 0, 0, 0) | 0.8 | 0.125 | 1.2 | 1 | (0, 0, 0, 0) | -80/25 | 11.424/5.712 | 0 |  |
| 10 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 | 40/32 | 0.6 |  |
| 11 | 0 | (0, 0, 0, 0) | 1 | 0 | 1 | 1 | nil | -50/20 | 10/16 | 0 |  |
| 12 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 | 40/32 | 0.6 |  |
| 13 | no `glassBackground` | | | | | | | | | | |
| 14 | 0 | (0, 0, 0, 0) | 1 | 0 | 1 | 1 | (0, 0, 0, 0) | 0/0 | 0/0 | 0 | `.identity` |
| 15 | no `glassBackground` | | | | | | | | | | |
| 16 | 2.5 | (1, 1, 0.32, 1) | 0.5 | 0.1 | 1.4 | 1 | (0.15, 0.15, 0.15, 0.75) | -48/20 | 0/0 | 0 |  |
| 17 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.35 | (0, 0, 0, 0) | -60/20 | 40/32 | 0.6 |  |
| 18 | 5 | (0.8, 0.4, 0.5, 1) | 0.5 | 0.1 | 0.6 | 1 | (0, 0, 0, 0) | -60/20 | 40/32 | 0 | window sidebar chrome |
| 19 | 5 | (0.8, 0.4, 0.5, 1) | 0.5 | 0.1 | 0.6 | 1 | (0, 0, 0, 0) | -60/20 | 40/32 | 0 |  |
| 20 | 0 | (0, 0, 0, 0) | 1 | 0.06 | 1 | 1 | (1, 1, 1, 0) | -48/15.2 | 0/0 | 0.02 |  |
| 21 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/5 | 40/32 | 0.6 |  |
| 22 | 5 | (0.8, 0.4, 0.5, 1) | 1.125 | 0.125 | 1.3 | 0.45 | (0.125, 0.125, 0.125, 0) | -60/20 | 40/32 | 0.6 |  |

The tone formula reproduces the gray ramp of every variant without a blur fill
within 0.6 levels. Which surface uses which variant is known for: regular =
1 (`style` regular, menus and popovers: the application menu reads 32, 122, 146
over 0, 128, 255 as in section 5), clear = 2, the window sidebar = 18 (a read
match: two inputs differ, both size-dependent), `.identity` = 14 and the Dock =
3 (the Dock's gray ramp matches the formula of variant 3 within 2.4 rms; it is a
match of tone, not a read).

## 5. Size

Let `m` be the shorter side of a shape in points. In the active look these
inputs follow `clamp(a x m + b, lo, hi)`; all were read at 11 sizes from
20 x 20 to 560 x 400 and the rules reproduce every reading.

| Input | Regular | Clear |
|---|---|---|
| `InnerRefractionAmount` | `-clamp(m / 2, 0, 60)` | `-clamp(0.65 m, 0, 60)` |
| `InnerRefractionHeight` | `min(m / 4, 20)` | `min(0.36 m, 20)` |
| `BlurOpacity0` | `clamp((m - 64) / 120, 0, 0.8)` | 0 |
| `BlurOpacity1` | half of `BlurOpacity0` | 0 |
| `BlurDistance0` | `-m / 2` | `-m / 2` |
| `FaceColorMatrixMaxLumaSDR` (dark) | `clamp(0.84 - 0.00375 m, 0.45, 0.6)` | 1 |
| `BleedAmount`, `BleedHeight` | `0.35 m` | 0 |
| `OuterRefractionAmount` / `Height` | `max(m / 4, 16)` / `max(m / 5, 16)` | `0.2 m` / `0.125 m` |
| `ShadowOpacity` (dark / light) | `clamp(0.04 + 0.00583 (m - 64), 0.04, 0.6)` / `... 0.00375 ..., 0.4` | 0 |
| `ShadowRadius` | `clamp(4 + 0.2083 (m - 64), 4, 24)` | 0 |
| `ShadowAmount`, `ShadowHeight` | 0 | `min(0.625 m, 75)`, `0.4 m` |

## 6. The model

The model is a pure function of the backdrop, the shape and the look. Its Rust
reference is `ctappearance::liquid_glass`; tokens are
`components.liquid-glass` (Liquid Glass). Values are device
values 0 to 255; distances are points at scale 1; `d` is the signed distance to
the shape (negative inside) and `n` its outward normal.

1. **Half resolution.** `hr = bilinear(box2(backdrop))`: the backdrop averaged
   over 2x2 blocks and read at the texel centres.
2. **Lens** (inside, `0 <= -d < height`): `u = -d / height`,
   `s(u) = (exp(-k u) - exp(-k)) / (1 - exp(-k))` with `k` = 3.462 and the
   displacement `|amount| x 0.831 x s(u)` inward. The sample point is
   `p - n x displacement`.
3. **Blur.** A Gaussian of `sigma = min(2 x r x share(d), 28)` over `hr`, where
   `share` is the piecewise-linear profile through
   `(BlurDistance0, BlurOpacity0)`, `(BlurDistance1, BlurOpacity1)` and
   `(0, BlurOpacity2)`. The compositor reads blurred copies at sigma
   0, 1, 2, 3, 4, 6, 8, 10, 13, 16, 20, 24 and 28 and interpolates.
4. **Face.** `y` is the Rec. 709 luma of the sample;
   `sat = clamp(y + S (c - y), 0, 1)`;
   `tone = black + (white - black) x sat x (1 - (1 - cap) x y)`;
   `out = (1 - a) tone + a fill + delta(y) / 255` with `a` the fill's alpha and
   `delta` the nine-point table of the blur fill (dark `0.1, -6.0, -6.2, -5.3,
   -4.0, -3.1, -2.2, -1.8, -0.6`; light `2.0, 3.3, 4.3, 5.7, 7.0, 7.4, 6.5, 4.6,
   1.0`; others 0).
5. **Tint.** `out = (1 - alpha) glass + alpha T`, where `T` is the tint as the
   glass shows it. Over regular dark, red gives `(254, 4, 4)` at backdrop 32
   and `(251, 22, 22)` at 224; white gives 255 and black 0; over clear, red
   gives `255 x (0.62 + 0.37 g)` for a glass level `g`. The inputs that carry
   it are the `vibrantColorMatrix` of the tint layer (`0.7638 0.2145 0.0217`,
   `0.0638 0.9146 0.0217`, `0.0637 0.2146 0.7217`, bias 0.1 dark and -0.1
   light, clamp 1.2, alpha = the tint's alpha).
6. **Rim, ring and shadow.** `levels(d, angle) = A1(angle) V1(d) + A2(angle)
   V2(d)` added to every channel, for a normal at `angle` degrees folded to
   0 to 90 (0 = a side, 90 = top and bottom). `A` has 12 bins of 7.5 degrees
   and `V` 35 distance bins: 0.5 px from -8 to 4, then 2 px to 26. Over clear
   the top and bottom edges gain up to +66 on the first inside pixel and a tail
   of 23, 13, 9, 5, 3, 2 levels in the next pixels; the sides have a dark line of
   -39 to -85 on the first pixel outside. Over regular dark the edge gains +7 to
   +25 and the shadow lies outside: -15 at 1 px, -10 at 3 px, -6 at 10 px.
   The tables are measured on a 200 px circle; the shadow of smaller shapes is
   weaker by the `ShadowOpacity` rule and is not scaled in the model.
7. **Union.** Two shapes of a container with spacing `s` join through the smooth
   minimum `min(a, b) - h^2 k / 4` with `h = max(k - |a - b|, 0) / k` and
   `k = 0.8 s`.

8. **Slider** (`t` = `NSGlassTintAmount`, clamped to 0..1; the active look only;
   [section 13](#13-the-appearance--liquid-glass-slider-nsglasstintamount-measured-2026-11-22)).
   The backdrop is read through a box of 2, 4 or 8 pixels instead of 2 (the
   layer scale 0.5, 0.25, 0.125 at the thresholds of the tokens). A second
   Gaussian of sigma `2 x BlurFillBlurRadius` = 16 px (the blur fill, over the
   same read) is mixed with the lens-read blur by `BlurFillNormalOpacity` `n`:
   `seen = (1 - n) blur + n fill`. The face reads `seen` with the fill, the cap
   (`max_luma`) and the delta table of `t` (the table of step 4 plus the shift
   table of the position, interpolated every 0.25). The inputs that are linear
   in `t` are the knots of `GlassTint` at `t` = 0, 0.5 and 1.

### 6.1 Error

RMS of the reference against the captures, levels of 255, by distance to the
edge `d`:

| Capture | d < -40 | -40..-20 | -20..-8 | -8..-2 | -2..0 | 0..10 |
|---|---|---|---|---|---|---|
| clear, gray | 0.1 | 0.1 | 0.1 | 0.7 | 17 | 7 |
| clear, white box | 0.1 | 0.1 | 0.1 | 10.5 | 16 | 7 |
| clear, saw (smooth) | 0.3 | 0.3 | 1.3 | 4.3 | 16 | 8 |
| clear, 8 px checker | 0.3 | 0.6 | 38 | 79 | 81 | 10 |
| clear, 16 px grid | 0.3 | 0.9 | 35 | 55 | 59 | 9 |
| clear, gray ramp and colours | 2.2 | 2.2 | 2.0 | 2.6 | 12 | 7 |
| regular dark, gray | 1.5 | 1.5 | 1.2 | 1.6 | 6.7 | 5.8 |
| regular dark, white box | 3.1 | 6.3 | 3.8 | 18.5 | 30 | 1.9 |
| regular dark, edge | 7.6 | 5.9 | 5.0 | 5.7 | 12 | 18.5 |
| regular dark, gray ramp and colours | 6.8 | 4.7 | 4.2 | 5.7 | 12 | 11 |
| regular light, gray | 0.8 | 0.8 | 1.2 | 1.0 | 13 | 8.7 |
| regular light, gray ramp and colours | 12 | 11 | 10 | 11 | 19 | 8 |

The interior of clear is exact. The lens reproduces smooth backdrops down to 3
pixels from the edge and the structure of high-frequency ones (the checker's
bars and corner folds) but not their phase: 8 px cells put every pixel of the
zone within a displacement error of 1 to 2 pixels. The first pixel is the
rim. The regular blur is a Gaussian fitted at four depths (sigma 5.5, 6.5, 8.0,
8.5 against the model's 4.8, 5.2, 6.0, 7.2 at 40, 60, 100, 160 px in a
400 px shape): the model blurs the middle depths up to 2 px less than macOS.
Regular light chroma is the weakest cell: its blur fill lightens per channel.

### 6.2 Lens

Displacement along the inward normal, measured with a sawtooth backdrop
(`2 x (x mod 116)` levels) through clear glass against the same glass without
refraction (slope 0.955 levels per level, resolution 0.5 px). For
`InnerRefractionAmount` -60 and heights 10, 20 and 40 the readings collapse onto
one curve of `u = depth / height`; they are proportional to the amount (-30 gives
half, -120 gives double):

| u | 0.025 | 0.075 | 0.125 | 0.225 | 0.325 | 0.425 | 0.525 | 0.675 | 0.825 | 0.975 |
|---|---|---|---|---|---|---|---|---|---|---|
| displacement / 60 | 0.78 | 0.64 | 0.51 | 0.37 | 0.25 | 0.18 | 0.115 | 0.057 | 0.013 | 0 |

The fit `0.831 (exp(-3.462 u) - exp(-3.462)) / (1 - exp(-3.462))` has rms 0.63
px. The field is isotropic: the left, right, top and bottom edges agree to
0.5 px, and the inward normal at a corner follows the SDF gradient. No
displacement was measured outside the edge (`OuterRefraction*`), over clear
(`RefractionOpacity` 0) or regular (0.6).

## 7. Interaction, merging and morphing

- **Interactive.** `effectIsInteractive` changes no layer input at rest. The
  pointer response goes through `_NSFlexiglassInteractionDriver` and a
  presentation modifier. Forcing `_interactionState` (1 hovered, 2 pressed; 3
  crashes the probe) on the probe's own glass maps every pixel inside the shape
  as `out' = clamp(gain x out + offset)` on the device value, the same for
  regular and clear and with or without `effectIsInteractive` (captures
  `b10-int*`, 2026-11-22):

  | Scheme | Hovered (gain, offset) | Pressed (gain, offset) |
  |---|---|---|
  | dark | 0.9276, +0.0962 | 0.9676, +0.0466 |
  | light | 0.9328, -0.0262 | 0.9678, -0.0124 |

  A clear glass over a 16 px grid (195 to 202 distinct levels from 32 to 249)
  fits with rms 0.17 to 0.24 and at most 1.0 level; the regular glass over gray
  128 lands within 1 level (122 to 137 hovered and 130 pressed in dark; 188 to
  169 and 178 in light). Only gray was measured: the colour matrix is assumed
  to act per channel `[C]`. A real pointer did not trigger the state: `mouse` events (move onto the
  glass, press, release; `NSEvent.mouseLocation` confirmed the position) over a
  key, interactive glass changed no pixel in six captures, regular and clear
  over gray and a grid. The scale, the shimmer and the durations are not
  measured.
- **Merging.** Two 100 x 60 capsules of a clear container: the glass at the
  middle of the gap is 6 rows thick at spacing 0, gap 0 (touching), 32 at
  spacing 20 gap 0, 4 at gap 10, 0 at gap 20; 44 at spacing 40 gap 0, 32 at gap
  10, 2 at gap 20, 0 at gap 30. The smooth minimum above reproduces them within
  8 rows.
- **Morphing.** A shape entering a container with `matchedGeometry` grows from
  an 8.8 px circle at its centre to its frame while its neighbour slides, both
  on the SwiftUI animation (`.smooth`: 90 % at 0.32 s, settled at 0.6 s);
  `materialize` starts at 1.13 x 1.2 times its frame and shrinks into it. The
  glass follows the layer frames; `smoothness` stays at the container's
  spacing `[R]`.
- **Window chrome.** Toolbar buttons are three 36 px circles in one backdrop
  (regular, small: no blur, `max-luma` 0.6); the tab control's pill and the
  scroll-edge bar (`safeAreaInset`, 48 px) are regular glass; the sidebar of a
  `NavigationSplitView` is variant 18 (blur radius 10, share 1, no tone cap).
  The soft scroll edge adds a `variableBlur` (radius 2, 1x128 gradient mask,
  scale 0.5) under the bar; the hard one a `gaussianBlur` of radius 6 at scale
  0.25 `[R]`.

## 8. Parity check

1. Build the backdrop PNG (`~/src/probes/liquidglass/patterns/`) and the window
   with `lgshot -panel -image <png> -glass x,y,w,h [-style 1] [-appearance aqua]`.
2. Capture the window (`screencapture -l`) and read it raw.
3. Render the same backdrop with `ctappearance::liquid_glass::render` and
   compare by distance band as in [section 6.1](#61-error).
4. Tolerances, justified by the measurement noise (one level of 8-bit
   quantisation, 0.5 px for displacement): interior of clear 1 level; gray tone
   of any look 2.5; colours 8 (clear), 32 (regular dark), 70 (regular light);
   the other states 20; the lens 2 px of displacement; the blur 2.5 px of
   sigma; the rim and shadow tables 10 levels; the union 8 rows; the hovered and pressed map 1.5 levels.
5. A result is not at parity where the table above is above these
   tolerances; the checker rows show it for high-frequency content next to
   the edge.

## 9. Shader descriptions

Both take the half-resolution backdrop and its blurred copies as inputs; the
lens, the blur mix, the face and the rim are one pass per glass.

**Compositor (GLSL ES 1.00; not compiled, no GPU here).**

1. Render the backdrop behind the glass to a half-size texture with linear
   filtering (a sample at a texel boundary is the 2x2 box); the dual Kawase
   downsample of the blur pass is not equivalent.
2. Build blurred copies at sigma 0, 2, 4, 8, 16, 28 (or the 13 levels of the
   model) from it.
3. In the fragment shader: `d`, `n` from the rounded-rectangle SDF (a loop over
   the container's elements with the smooth minimum of
   [section 6](#6-the-model)); `p' = p - n x |amount| x 0.831 x s(-d/height)`;
   `c = mix(copy_lo(p'), copy_hi(p'), t)` with `t` from `sigma(d)`; the face of
   step 4; the 2-D rim table sampled by `(angle, d)` and added; for `d >= 0`
   only the table (shadow and outline) over the backdrop.
4. Uniforms are `GlassLook` (blur, shares and distances, white, black,
   saturation, cap, fill, refraction, delta) and the size rules; the shape
   comes from `set_backdrop`'s rects and radius.

**Kit (SkSL, compiled in the container against Skia 0.104.0).**

```sksl
uniform shader sharp;
uniform shader soft;
uniform float4 shape;
uniform float radius;
uniform float4 lens;
uniform float4 blur;
uniform half4 face;
uniform half4 fill;
uniform half tone_delta[9];

const half3 LUMA = half3(0.2126, 0.7152, 0.0722);

float rounded_rect(float2 p) {
    float2 half_size = shape.zw * 0.5;
    float2 q = abs(p - (shape.xy + half_size)) - (half_size - radius);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

half delta_at(half y) {
    float at = clamp(y * 8.0, 0.0, 7.999);
    half below = 0.0;
    half above = 0.0;
    for (int i = 0; i < 8; i++) {
        if (float(i) <= at && at < float(i + 1)) {
            below = tone_delta[i];
            above = tone_delta[i + 1];
        }
    }
    return mix(below, above, half(at - floor(at))) / 255.0;
}

half4 main(float2 p) {
    float d = rounded_rect(p);
    if (d >= 0.0) {
        return half4(0.0);
    }
    float2 normal = normalize(float2(
        rounded_rect(p + float2(0.25, 0.0)) - rounded_rect(p - float2(0.25, 0.0)),
        rounded_rect(p + float2(0.0, 0.25)) - rounded_rect(p - float2(0.0, 0.25))));
    float u = -d / lens.y;
    float falloff = u < 1.0 ? (exp(-lens.w * u) - exp(-lens.w)) / (1.0 - exp(-lens.w)) : 0.0;
    float2 at = p - normal * (abs(lens.x) * lens.z * falloff);
    float depth = clamp((-d - 1.0) / max(blur.z - 1.0, 1.0), 0.0, 1.0);
    float strength = clamp(mix(blur.x, blur.y, depth) / max(blur.w, 0.001), 0.0, 1.0);
    half3 seen = mix(sharp.eval(at).rgb, soft.eval(at).rgb, half(strength));
    half y = dot(seen, LUMA);
    half3 saturated = clamp(y + face.z * (seen - y), 0.0, 1.0);
    half3 tone = face.y + (face.x - face.y) * saturated * (1.0 - (1.0 - face.w) * y);
    half3 shown = mix(tone, fill.rgb, fill.a) + delta_at(y);
    return half4(clamp(shown, 0.0, 1.0), 1.0);
}
```

`sharp` is the half-resolution backdrop and `soft` the same blurred at
`blur.w` pixels; the mix of two copies approximates the Gaussian of an
intermediate sigma (not measured against macOS). The rim is a second pass over
the table. The kit cannot read behind its window, so this applies to content
inside it.

## 10. For Malaysia

1. The compositor can read `GlassSet` tokens through `ctappearance::liquid_glass`
   or copy `components.liquid-glass`; `looks(glass, scheme)` returns the five
   looks (active, inactive, reduced, increased contrast, both) and
   `adapted(look, scale, shorter)` the size-dependent inputs.
2. Protocol version 10 carries the style (`glass_regular`, `glass_clear`), rects
   and radius. For glass it still lacks: the **tint** (an RGBA, or none), the
   **interactive** flag with its pointer state (`hovered` or `pressed`;
   `interacted` maps the glass colour), the container **spacing** with a group id per
   element and a **union** id, and a **variant** for the chrome glass (sidebar
   = 18, Dock = 3 if confirmed). State, scheme, Reduce Transparency and the
   shorter side come from the compositor.
3. The slider: `tint(glass, scheme)` returns the `GlassTint` tokens and
   `tinted(&set, &tint, amount, shorter)` the active look of that position
   (`Tinted`: the look, the read factor 2, 4 or 8, the blur fill opacity and its
   sigma). At 0 it is the look of `adapted`. Only the active look was measured
   under the slider; the other states keep their looks.
4. The blur needs a variable sigma by depth up to 28 px (13 levels); the existing
   Dual Kawase cannot give the two-pixel resolution of the half-resolution read
   but can give the sigmas. The lens needs per-pixel displacement with a
   normal from the SDF.

## 11. Corrections

- [`macos-blur.md`](macos-blur.md) sections 7.1 and 8 and the earlier text of
  this file: "no lensing at 1x".
  True for the Dock, menu, Control Center and banners over uniform and boundary
  backdrops measured there (the blur of the regular glass flattens a
  1 px structure; the white/black boundary keeps its midpoint). False for
  `NSGlassEffectView` and `glassEffect`, whose lens bends a grid by 50 px at
  the edge of a clear glass.
- `glass_blur` as a quadratic of the slider (earlier section 3) is retired
  ([The appearance file](../barrierkit/04-appearance-and-tokens.md#the-appearance-file)): System Settings has a tint slider, `NSGlassTintAmount`, measured in
  section 13 ([`macos-settings.md`](macos-settings.md)), and no blur setting.
- The application menu is regular glass: 32, 122 and 146 over black, gray 128 and
  white, in raw device bytes. The `#a3` over white of the earlier menu tables
  was read through a probe that lifted mid-tones (the correction is in
  [`macos-blur.md`](macos-blur.md#9-corrections-to-the-2026-11-19-research)).

## 12. Not measured

| Cell | What it needs |
|---|---|
| What triggers the hovered and pressed state from a real pointer, its scale, shimmer and durations, and the map over colours | posted `mouse` events changed nothing (cause unknown); a hosted glass button or the user's own pointer; colour backdrops under `_interactionState` |
| Scale 2 | a HiDPI display mode (not authorised) |
| Reduce Transparency and Increase Contrast as system switches | the system switches; the per-process flags were used |
| Tint at every alpha and colour, tint over the inactive look | more captures; red, green, blue, gray, white and black at alpha 0.25 to 1 over regular dark and clear were captured |
| The outer refraction, the bleed and `BlurFill` beyond its delta | none showed an effect above 1.5 levels on the captured backdrops |
| `_contentLensing`, `subdued`, `scrim` | a window that sets them; their inputs are in the CSV |
| The 21 variants other than 1, 2, 3 (Dock tone), 14 and 18 | the surface that uses each |
| Shadow of shapes under 160 px | captures of 44 and 100 px circles |
| The depth profile of the blur between 0 and 40 px | a step at 5 to 30 px from the edge |

### 12.1 Global states

The cells that need a system setting run in `global-states.sh all`, which the user
runs: each of `dark`, `light`, `rt-on`, `ic-on`, `rt-ic-on`, `light-rt-on`,
`light-ic-on`, `light-rt-ic-on`, `hidpi-720` and `light-hidpi-720` has
`~/src/probes/states.d/<state>/70-liquidglass.sh`, which runs
`~/src/probes/liquidglass/lgstate.sh`. It writes
`~/src/captures/liquidglass/states/<state>/`: `live5.json` and `live3.json` (layer
tree and the 77 inputs of four looks and of 44 sizes), and raw window captures of
the regular (`reg-*`) and clear (`clr-*`) glass over `gray128`, `tone`, `grid16`,
`kern`, `sawx` (`reg-c3` and `reg-c7` for colour; `rampd` and `checker8` at scale 2).
`dark` and `light` add the per-process flags (`flag-rt-*`, `flag-ic-*`,
`flag-rtic-*`). The script was run alone in `dark`: 29 captures and 2 live files; its
`reg-gray128` and `clr-gray128` equal the earlier captures to 0 levels, and its
`flag-rt-live5.json` equals `live5-rt.json` in all 12 filter input sets.

| Cell | State | How it is decided |
|---|---|---|
| The system switch of Reduce Transparency and Increase Contrast is the per-process flag | `rt-on`, `ic-on`, `rt-ic-on`, `light-rt-on`, `light-ic-on`, `light-rt-ic-on` | `live5.json` equals `flag-<rt, ic, rtic>-live5.json` of `dark` (and `light`); the `reg-*` and `clr-*` tones equal the `flag-*` ones |
| A light system is a light window | `light` | `live5.json`, `live3.json` and the tones equal the aqua values of the 1x tables |
| Scale 2: blur, lens and size rules in points or in pixels | `hidpi-720`, `light-hidpi-720` | `live3.json` (sizes in points) equals the 1x inputs when the rules are in points; sigma and displacement in the captures are twice the 1x ones |
| Wallpaper adaptation of a window's glass | none | the glass reads the backdrop under it, which `lgshot` draws; the shell's glass over the wallpaper is in [`macos-blur.md`](macos-blur.md) |
| What triggers the hovered and pressed state | none | a hosted glass button or the user's own pointer; no global setting changes it |

After a run, fill the cells above and move them out of the table of this section.

The states `lg-clear` and `lg-tinted` are the system value of the Liquid Glass slider (`NSGlassTintAmount` 0 and 1); they are in [section 15](#15-the-states-the-user-runs).

## 13. The Appearance › Liquid Glass slider (`NSGlassTintAmount`), measured 2026-11-22

System Settings › Appearance has a slider named `Liquid Glass Tint Amount`, range 0 to 1, stored in the global domain as `NSGlassTintAmount` (0 on this Mac;
[`macos-settings.md`](macos-settings.md)). It is a per-process default too: `-NSGlassTintAmount <t>` on the command line of the probe gives that
process the glass of that slider position and changes no system setting. Values outside 0 to 1 clamp (checked at -0.5 and 1.5). With `0` the
live inputs equal those of a run with no argument, and the captures equal the earlier default ones (122 and 154 over gray 128, dark).

**Method.** `lgmulti` (the live inputs of a key window, `plans/live5.json`: regular and clear glass, aqua and darkAqua) at 31 values of `t`
(every input that moves); `lgshot -panel` windows (raw captures, never converted) of a 200 x 160 glass over gray 128 and of a
560 x 400 glass over the gray ramp `tone` and the step edges `kern2` at `t` = 0, 0.25, 0.5, 0.75 and 1, in both appearances and both styles; the kernel is the
step-edge fit of section 7 (`opacity` is the share of the Gaussian over the sharp step). 1x, the probe's own windows (the active look). Captures:
`~/src/captures/liquidglass/tint/`.

### 13.1 The inputs of `glassBackground` as functions of `t` (read)

Every input is piecewise linear in `t`; the ones not listed do not move.

| Look | Input | Value |
|---|---|---|
| Regular, both schemes | `inputBlurFillNormalOpacity` | `t` |
| Regular, dark | `inputBlurFillDarkenOpacity` | `0.675 + 0.45 t` up to `t` 0.5, then 0.9 |
| Regular, light | `inputBlurFillLightenOpacity` | the same |
| Regular, dark | `inputFaceColorMatrixFillColor` | rgb `0.125 \|1 - 2t\|`, alpha `max(0, t - 0.5)` |
| Regular, dark | `inputFaceColorMatrixMaxLuma`, `…SDR` | `0.45 - 0.2 t` up to `t` 0.5, then 0.35 |
| Regular, light | `inputFaceColorMatrixFillColor` alpha | `0.4 t` up to 0.5, then `0.6 t - 0.1` (0.5 at `t` 1) |
| Regular, dark | the backdrop layer `scale` | 0.5 up to `t` 0.40, 0.25 from 0.42 to 0.96, 0.125 from 0.98 |
| Regular, light | the backdrop layer `scale` | 0.5 up to `t` 0.32, 0.25 from 0.34 to 0.96, 0.125 from 0.98 |
| Clear, both schemes | `inputBlurOpacity0..3` | 0, 0, 0, 0 at `t` 0 (no blur); 1, 0.5, 0.5, 1 above |
| Clear | `inputBlurRadius` | `1.5 t` up to 0.5, then 0.75 |
| Clear | `inputBlurFillBlurRadius` | 0 up to `t` 0.5, then 8 |
| Clear | `inputBlurFillNormalOpacity` | `2 max(0, t - 0.5)` |

The lens, rim, shadow, refraction and every other input are the same at every `t`.

### 13.2 What the pixels do (measured)

Interior of the regular glass over gray 128, raw device value (clear is 154 at every `t`):

| `t` | 0 | 0.25 | 0.5 | 0.75 | 1 |
|---|---|---|---|---|---|
| Regular, dark | 122 | 119 | 116 | 91 | 76 |
| Regular, light | 188 | 196 | 203 | 214 | 224 |

Over the ramp `tone` (input 30, 81, 132, 149 green levels): regular dark gives 55, 93, 121, 127 at `t` 0 and 44, 62, 74, 77 at 1; regular light gives
125, 160, 192, 202 at 0 and 195, 210, 223, 227 at 1. Clear gives 61, 109, 159, 175 at 0 and 61, 109, 157, 173 at 1: the clear tone does not follow the slider.

Gaussian sigma of the blur (px at 1x, 100 px in from the rim; 60 and 160 px differ by up to 1.5; `opacity` in brackets), and the contrast a white and black step keeps through the glass (levels, 223 with no glass):

| `t` | 0 | 0.25 | 0.5 | 0.75 | 1 |
|---|---|---|---|---|---|
| Regular, dark: sigma | 6.5 (0.84) | 8.8 (0.80) | 10.2 (0.90) | 11.8 (0.92) | 15.5 (0.91) |
| Regular, dark: contrast | 104 | 94 | 85 | 57 | 36 |
| Regular, light: sigma | 8.2 (0.86) | 10.5 (0.87) | 13.2 (0.88) | 14.8 (0.91) | 17.5 (0.93) |
| Regular, light: contrast | 140 | 120 | 100 | 75 | 51 |
| Clear, both: sigma | none (0.5) | 4.5 (0.07) | 3.8 (0.18) | 14.5 (0.50) | 16.5 (0.97) |
| Clear, both: contrast | 223 | 223 | 223 | 214 | 184 |

So the slider takes the glass from the glass as designed (regular blur of 6.5 px dark and 8.2 px light, clear glass with no blur at all) to a frosted
one: at 1 the regular glass is a tinted panel of 15.5 px (dark) and 17.5 px (light) that keeps 16 % and 23 % of the contrast of a step, and the clear glass
a blur of 16.5 px with its tone unchanged (82 % of the contrast). The regular blur grows about linearly with `t` (0.41 of its range at 0.5 in dark), not with the
square, and the tone does not "hardly move": in light it has covered 42 % of its range at 0.5; in dark it moves late, 13 % at 0.5 and most of it after 0.5, where the fill alpha starts.

### 13.3 The model (2026-11-22)

`ctappearance::liquid_glass::tinted(set, tint, t, shorter)` is the active look at
slider position `t`; `render(set, tint, t, state, backdrop, shape)` is the CPU
reference. The tokens are `components.liquid-glass.tint.<regular|clear>.<light|dark>`
(`GlassTint`, `LIQUID_GLASS_TINT_*`): knots at `t` = 0, 0.5 and 1 for the inputs of
[13.1](#131-the-inputs-of-glassbackground-as-functions-of-t-read) that are linear in
`t`, the `t` at which the read scale halves (dark 0.41 and 0.97, light 0.33 and 0.97:
the middle of the reads that bracket them), and four nine-point tone tables.

What was decided from the pixels, and with what method (2026-11-22, the captures of
13.2 and numpy, no new capture):

- The blur fill is a Gaussian of sigma 16 px: clear at `t` = 1 has a normal opacity of
  1 and its main blur is 0.75 x 2 px, and it measures 16.5 px; regular dark and light
  at 1 measure 15.5 and 17.5. Sigma 12 and 32 fit the bars worse than 16 (rms of the
  difference to `t` = 0: 1.0 to 5.5 against 4 to 12).
- The read scale adds a box of 4 or 8 px; fixing it at 2 changes the width of a step
  by 1 px at most, so the read factor is kept as read.
- The darken and lighten opacity (0.675 to 0.9) is not read by the model: a scale of
  the nine-point table by that opacity left errors of 3 to 5 levels, and by the
  opacity times `1 - n` fitted dark but not light. The tone is fitted instead: for each
  scheme and `t` = 0.25, 0.5, 0.75 and 1 the residual of the face (with the fill and
  cap of that `t`) against the ramp row of the `tone` capture and gray 128 is a
  nine-point table; its difference to the table of `t` = 0 is the shift table, so the
  tone at 0 is the earlier model exactly. The end nodes copy their neighbour's shift
  (the ramp covers levels 26 to 230).
- The cap: the dark size rule `clamp(0.84 - 0.00375 m, 0.45, 0.6)` has its lower end
  moved by the slider (0.45 to 0.35), so the cap moves only where the rule is below
  its top (a 200 px shape moves, 30 to 56 px shapes read 0.6 at every `t`).
- The clear blur opacities become 1, 0.5, 0.5, 1 as soon as `t` > 0; the size rules of
  clear give 0 and are not applied then (read at 200 x 160 and 560 x 400 only).

Error (tests of `ctappearance::liquid_glass`): the tone over gray 128 and the ramp
(5 positions, both schemes, regular and clear; 200 samples) is within 2.25 levels
(regular dark gray 1.9 rms; the ramp 1.5 worst; light 1.0; clear 0.8) against the
captures. The step of a 40 px bar at 100 px from the rim of a 560 x 400 shape
through `render` (25 to 75 % width in pixels, and the contrast in levels; the
sigma of Gaussian is the width over 1.349):

| Look | `t` | Width model / capture | Contrast model / capture |
|---|---|---|---|
| Regular, dark | 0, 0.25, 0.5, 0.75, 1 | 6.1 / 6.5, 7.3 / 7.4, 9.3 / 11.1, 12.7 / 13.3, 17.5 / 17.9 | 114 / 104, 103 / 94, 93 / 85, 68 / 57, 45 / 36 |
| Regular, light | 0, 0.25, 0.5, 0.75, 1 | 7.8 / 8.2, 9.1 / 10.7, 11.4 / 13.3, 15.3 / 16.1, 22.4 / 19.6 | 149 / 140, 127 / 120, 105 / 99, 78 / 74, 54 / 51 |
| Clear, both | 0, 0.25, 0.5, 0.75, 1 | 1.0 / 1.0, 1.3 / 1.1, 1.7 / 1.3, 3.6 / 3.3, 21.5 / 20.2 | 223 / 223, 223 / 223, 223 / 223, 214 / 213, 185 / 183 |

The tolerance is 2.5 px of sigma (3.4 px of width; Liquid Glass) and 0.08 on the contrast
as a share of its value at `t` = 0: the model keeps 5 to 11 levels more contrast than
the captures at every `t` (the bleed is not modelled, section 4), and the regular
blur at `t` = 0 is up to 2 px narrower than macOS (section 6.1), which the slider
inherits. What differs most: regular light at 1 (2.8 px wider), regular dark at 0.5
(1.8 px narrower).

### 13.4 Other surfaces, states and flags (read 2026-11-22)

Per-process reads of the layer tree (`-NSGlassTintAmount <t>` and, where noted,
`-reduceTransparency 1` or `-increaseContrast 1` on the probe's command line; no system
setting changed; no capture, so these are inputs, not pixels). The values at 0, 0.25,
0.5, 0.75 and 1 (0, 0.5, 1 for the key window) were read for every input
of every `glassBackground` that moves, by source (`lgcfg-nonkey`, `lgmulti-key`,
`swiftglass`, `swiftwin`), surface, scheme and flags.

| Surface | Follows the slider? |
|---|---|
| `NSGlassEffectView` in a key window and in a non-key window (the inactive look) | yes, the same inputs as 13.1 |
| SwiftUI `glassEffect` (`.regular`, `.clear`, tints, `.interactive()`, containers, 30 to 300 px) and the glass buttons (`.glass`, `.glassProminent`) | yes, the same inputs; `.identity` does not move |
| The toolbar's button glass and the scroll-edge bar of a `NavigationSplitView` window (soft and hard) | yes, the same inputs as regular glass (their 36 px and 48 px bars) |
| The tab control's pill | only the face fill moves (the blur fill, the cap and the scale do not) |
| The window sidebar (variant 18, 144 x 500) | the blur fill opacity is 0.25 at 0, 0.5 at 0.5 and 1 at 1 (not `t`), the darken or lighten opacity as 13.1, the read scale is 0.5 up to 0.5 and 0.25 from 0.75; its fill does not move |
| The titlebar, toolbar and sidebar backdrops built from `gaussianBlur`, `colorMatrix`, `sdrNormalize`, `vibrantColorMatrix`, `variableBlur` | no input moves |
| Reduce Transparency, regular | the blur fill opacity is `t`; the fill alpha is a tent: dark `1.2 t` to 0.6 at 0.5, then 0.5 at 1 (black fill); light `1.6 t` to 0.8 at 0.5, then 0.5 (white); the cap follows dark as in 13.1; the read scale does not move |
| Reduce Transparency, clear | the blur fill follows 13.1; the main blur radius and opacities do not move |
| Increase Contrast, regular | as 13.1 except the fill: light 0.45 up to 0.75 and 0.5 at 1, dark does not move; the read scale is 0.25 from 0 (light) or from 0.25 (dark) |
| Increase Contrast, clear | as 13.1 |
| Both (key window) | light: the fill alpha is 0.45 at 0, 0.8 at 0.5 and 0.5 at 1, no scale move; dark: the fill does not move, the cap and the blur fill as 13.1, the scale is 0.125 at 0 and 0.5 and 0.25 at 1 |

The cap of dark regular glass does not move below shapes of 64 px (read 0.6 at 30 x 30,
65 x 24 and 74 x 56), moves at 200 x 160 and 300 x 200 (0.45 to 0.35), which the model
reproduces. `tinted` models the active look; the inactive, Reduce Transparency and
Increase Contrast looks keep their looks under the slider (their inputs are read, their
pixels were not captured).

### 13.5 Not measured

| Cell | What it needs |
|---|---|
| Whether Control Center, the notifications, Spotlight, Apps and Mission Control follow the slider (the menu bar, the application menu and the Dock are in 13.6), and the kernel of the menu and of the Dock under it | the system value (a setting change): `~/src/probes/states.d/` batch `liquid-glass-tint-*` and `global-states.sh`, run by the user: `global-states.sh run lg-clear` and `run lg-tinted` ([section 15](#15-the-states-the-user-runs)); the audit is [section 14](#14-which-surfaces-follow-the-slider-audit-2026-11-22) |
| The pixels of the inactive look, Reduce Transparency and Increase Contrast under the slider, and of the chrome glass (toolbar, sidebar, tab pill, scroll edge) inside a window | `lgshot` with the flags and a window that hosts them; only their inputs were read (13.4) |
| Scale 2 at other `t` | a HiDPI mode |
| The tint over colour backdrops and the rim and shadow at other `t` | the inputs of the rim and shadow do not move; colour captures were not taken |
| Why the scale thresholds differ between dark (0.41) and light (0.33) | the scale is probably chosen from the fill's luminance; one value at each end was read |
| The sizes between 64 and 104 px under the slider (cap), clear at sizes other than 200 x 160 and 560 x 400 (blur opacities), and the thresholds of the read scale at other sizes (the 540 x 36 toolbar bar is 0.5 up to 0.75 and 0.125 at 1) | reads at those sizes |
| The mixing order of the blur fill, the darken and lighten blend and the bleed | the filter's code; only its inputs and 1x pixels were available |

### 13.6 The menu bar, the application menu and the Dock under the real slider (measured 2026-11-22)

**Method.** The user moved the slider in System Settings to 1 and back to 0 (the only change to the system; it was left at 0, as found) while
`~/src/probes/lgtint-desktop-wait.sh` read `NSGlassTintAmount` with `defaults read`, waited until the value was stable and captured with `shellblur.sh`
(full-screen raw captures of one surface over `backdrop live:<file>`, [`macos-blur.md`](macos-blur.md) section 14). Dark, Reduce Transparency off, Increase
Contrast off, 2560 x 1440 at scale 1, 14:41 to 14:44. Captures: `~/src/captures/shellblur/dark-tint1` (bar, appmenu and dock: 12 gray levels and 9 colours) and
`dark-tint0` (appmenu and dock, gray levels: the drift check, equal to the earlier dark captures within 0.1 level). The slider spans 0 to 1 (`AXMinValue`, `AXMaxValue`).

Raw device value of the surface plateau for a bare backdrop of the level on the first row:

| Backdrop | 0 | 16 | 32 | 48 | 64 | 96 | 128 | 160 | 192 | 224 | 240 | 255 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Application menu, slider 0 | 32 | 44 | 57 | 70 | 82 | 104 | 122 | 135 | 143 | 147 | 147 | 146 |
| Application menu, slider 1 | 32 | 39 | 46 | 52 | 58 | 68 | 76 | 82 | 85 | 86 | 86 | 86 |
| Dock, slider 0 | 13.0 | 26.1 | 39.1 | 51.7 | 64.0 | 87.0 | 108.1 | 127.6 | 145.0 | 161.0 | 169.0 | 175.4 |
| Dock, slider 1 | 12.1 | 26.1 | 39.1 | 51.1 | 64.1 | 87.1 | 108.1 | 128.0 | 145.0 | 161.0 | 169.0 | 176.0 |

- **The application menu follows the slider** and is the regular glass of 13.2: over gray 128 it gives 122 at 0 and 76 at 1, the same two values as the `NSGlassEffectView` probe.
  Its veil and cap fit goes from `min(143.0, 0.658 in + 36.0)` to `min(83.5, 0.345 in + 34.1)` (max error 6.3 and 2.5 levels). The colours lose gain: a red `(255, 0, 0)`
  comes out `(275, -14, -6)` at 0 and `(168, 24, 15)` at 1, a blue `(0, 0, 255)` `(64, 29, 267)` and `(43, 27, 200)` (values as `shellblur-fit.py color` prints them).
- **The Dock does not follow the slider**: its tone is the same within 0.9 level and its nine colours within 1.4 levels at 0 and at 1, except one channel (the red of a pure blue,
  13.2 and 18.3, outside the sRGB range in both).
- **The menu bar does not follow it**: it is identical to the backdrop (clear) at 0 and at 1, as in [`macos-blur.md`](macos-blur.md) section 14.
- **Not measured under the slider:** the kernel of the application menu and of the Dock (the rim and kernel pass was not captured at 1, so whether the menu's blur widens as
  the regular glass does in 13.2 is open), values between 0 and 1 (the model of 13.3 is assumed), light mode, Reduce Transparency, Increase Contrast and scale 2.
- **Measured 2026-11-26, at 1 only:** the Dock kernel is about 16 pt, against 2.0 px at 0 in [`macos-blur.md`](macos-blur.md) 14.5; that pass does not separate the
  slider from a change of build. Spotlight and Apps have the tone of the application menu to 0 levels ([2026-11-26 measurements, section 5](macos-measurements.md#5-shell-surfaces-light-and-dark-slider-at-1)).
## 14. Which surfaces follow the slider (audit, 2026-11-22)

**Goal:** say, for each surface macOS draws as Liquid Glass, whether the Appearance › Liquid Glass slider changes it, and
how that is known.
**Scope:** the surfaces of applications and of the desktop on this Mac (macOS 27.2.1, one display, scale 1). It stops at what
Malaysia does with each row ([section 14.3](#143-what-malaysia-applies)).
**Reader:** whoever wires the slider into a glass pass, and the user who decides which cells to measure next.
**Input:** [section 13](#13-the-appearance--liquid-glass-slider-nsglasstintamount-measured-2026-11-22), the shell captures of
[`macos-blur.md`](macos-blur.md) section 14 and the Settings pane ([`macos-settings.md`](macos-settings.md) section 5.1).
**Output:** one table per place, each row tagged.

Tags: `[C]` pixels captured; `[R]` read from the layer tree of the probe's own process or from a system resource; `[A]` the
API says it; `[I]` inferred, with the reason; `[N]` not measured.

**Where the value lives.** The key is `NSGlassTintAmount`, a float in the global domain (0 on this Mac; `defaults read -g
NSGlassTintAmount`, `[R]`). `-NSGlassTintAmount <t>` on a probe's command line gives that process the glass of position `t`
(section 13), so the inputs of a glass are computed in the process that owns the layer, from its own defaults. The
Appearance extension has no text for the endpoints: the two ends are icons named `Capsule Shape On A Rectangle With A Liquid
Glass Effect` and `Capsule Shape On A Rectangle` (the accessibility tree of the pane, `[R]`); `Clear` and `Tinted` are the
options of Icon & widget style, which is a different setting. The same extension has the string "When Reduce Transparency is on,
adjusting Liquid Glass may turn this setting off." (`Localizable.loctable`, `[R]`); when it applies was not observed `[N]`.
The two-choice control of macOS 26.1 (Clear, the default, and Tinted) is the earlier form of this slider: Apple's note says
Tinted "increases opacity of the material in apps and notifications on the Lock Screen", and a reviewer found no difference in
the menu bar, the widgets and the Dock in light mode ([MacRumors](https://www.macrumors.com/2025/11/03/apple-releases-macos-tahoe-26-1/),
[Eclectic Light](https://eclecticlight.co/2025/11/05/appearance-revisited-get-tahoe-26-1-looking-in-better-shape/)). Neither names the
Dock or the menus.

### 14.1 In applications

| Surface | Follows the slider | Tag | Evidence |
|---|---|---|---|
| `NSGlassEffectView`, regular and clear, in a key and in a non-key window | Yes: blur, blur fill, fill, cap, read scale and tone | `[R]` `[C]` | section 13.1 to 13.3; pixels at 1x over gray 128, the ramp and the step edges, both schemes |
| SwiftUI `glassEffect` (regular, clear, tint, interactive, containers, 30 to 300 px) and the glass buttons `.glass` and `.glassProminent` | Yes, the same inputs; `.identity` does not move | `[R]` | section 13.4, `swiftglass` reads; no pixels |
| A glass tile (a card or a panel built with `glassEffect`) | Yes, as the two rows above | `[R]` | same |
| The toolbar's button glass (36 px) and the scroll-edge bar of a `NavigationSplitView` window (`safeAreaInset`, 48 px) | Yes, the inputs of the regular glass | `[R]` | section 13.4, `swiftwin` rows; no pixels |
| The tab control's pill | Only the face fill moves | `[R]` | section 13.4 |
| The window sidebar (variant 18) | Yes, by its own rule: blur fill 0.25, 0.5 and 1 at `t` 0, 0.5 and 1, darken or lighten as section 13.1, read scale 0.5 up to 0.5 and 0.25 from 0.75, fill fixed | `[R]` | section 13.4; not modelled (Liquid Glass) |
| The titlebar, toolbar and sidebar backdrops made of `gaussianBlur`, `colorMatrix`, `sdrNormalize`, `vibrantColorMatrix`, and the scroll-edge effect (`variableBlur`) | No: no input moves | `[R]` | section 13.4 |
| The 14 `NSVisualEffectView` materials and the SwiftUI materials | Not measured: nothing was read or captured at another value | `[N]` | `60-materials.sh` of `lg-clear` and `lg-tinted` |
| The application menu (`NSMenu`) | Yes, as the regular glass: over gray 128 it gives 122 at 0 and 76 at 1, the two values of the glass view; its kernel at 1 was not captured | `[C]` | section 13.6, dark, 1x |
| Popovers (`NSPopover`) | Yes, by inference: variant 1 as the menu (section 1 item 11, 4.2) | `[I]` | not captured; Apple's 26.1 note does not name them |
| Alerts and sheets | Not measured | `[N]` | none |
| Tooltips | Not measured | `[N]` | none |
| Whether a running process changes its glass at once when the value changes, or crossfades | Not measured: every read started a new process | `[N]` | a run of `lg-tinted` with the pane open |

### 14.2 On the desktop

The captures of [`macos-blur.md`](macos-blur.md) section 14 are at value 0. At 1 only the menu bar, the application menu and the Dock
were captured ([section 13.6](#136-the-menu-bar-the-application-menu-and-the-dock-under-the-real-slider-measured-2026-11-22), the user
moved the slider).

| Surface | Follows the slider | Tag | Evidence |
|---|---|---|---|
| Application menu panel | Yes, as the regular glass (122 to 76 over gray 128, cap 146 to 86); values between 0 and 1 follow the model of 13.3 by assumption | `[C]` | section 13.6 |
| Spotlight, Apps | Yes, as the menu: they agree with it to 0.5 level at 0 and to 0 levels at 1 | `[C]` | `macos-blur.md` 14.4, [2026-11-26 measurements, section 5](macos-measurements.md#5-shell-surfaces-light-and-dark-slider-at-1) |
| Notification banner | By inference, as the menu: it agrees with it to 0.5 level at 0 and equals the regular dark tone | `[I]` | `macos-blur.md` 14.4 |
| Dock | No: the tone is the same within 0.9 level and the colours within 1.4 at 0 and 1 | `[C]` | section 13.6 |
| Menu bar | No: identical to the backdrop (clear) at 0 and at 1 | `[C]` | section 13.6, `macos-blur.md` 14.2 |
| Notification card of Notification Center | Not measured; another variant (its tone differs from the menu's); Apple's note speaks of notifications on the Lock Screen, which is another surface | `[N]` | `lg-tinted` `20-lg-shell.sh` |
| Control Center, tiles and backing panel | Not measured | `[N]` | same |
| Mission Control's Spaces bar | Not measured | `[N]` | same |
| The kernel of the menu and of the Dock at 1 | Measured at 1 on 2026-11-26 (Dock about 16 pt, against 2.0 px at 0); whether the slider or a change of build makes the difference is not separated | `[N]` | [2026-11-26 measurements, section 5](macos-measurements.md#5-shell-surfaces-light-and-dark-slider-at-1) |
| Lock screen and login window | Not reachable: a locked session captures only the wallpaper | `[N]` | none |

### 14.3 What Malaysia applies

The compositor reads `appearance.liquid_glass_tint` in one function, `look::glass_look`, and applies it to the active look of the
regular and clear glass. A surface that macOS draws as a glass of table 14.1 or 14.2 with a tag `[R]`, `[C]` or `[I]` goes through
that function when Malaysia can draw it with that model; a surface tagged `[N]` keeps the look it has at value 0 at every position
(Malaysia ADR 0095).

| Malaysia | macOS row | Takes the slider |
|---|---|---|
| The glass a window asks for (`glass_regular`, `glass_clear`), within or behind the window | glass views, tiles and buttons | Yes, measured |
| Popup menus and popovers of the kit's windows, dark scheme, Reduce Transparency off, slider above 0 (at 0 the measured menu glass, whose tone the model matches within 1.4 levels) | application menu `[C]`, popovers `[I]` | Yes: the menu's tone at 1 is measured, the positions between are the model's |
| The notification banner | banner | No: the tone is the menu's `[I]`, but its kernel and its size rule at banner size are not measured |
| The Dock | Dock `[C]` | No: it does not follow the slider; today's look at every position |
| The notification cards, Control Center | `[N]` rows | No: today's look; `lg-tinted` decides |
| The menu bar | menu bar `[C]` | No: it does not follow; Malaysia's draws no blur |
| Spotlight, Apps, Mission Control | `[I]` or `[N]` rows | Malaysia draws no blur for them |
| The sidebar, titlebar, HUD, sheet and every other material; the scroll edge | variant 18, backdrops, materials | No: `[R]` says the backdrops do not move, the sidebar rule is not modelled, the materials are `[N]` |
| The inactive look, Reduce Transparency and Increase Contrast | section 13.4 | No: only their inputs were read |

The slider applies on the next frame and without a crossfade: a drag is continuous, and the theme fade is for a change of scheme
or accent. Nothing in a cache is dropped by hand: each blur cache compares its look and redraws when the look changed.

## 15. The states the user runs

**Goal:** fill the `[N]` cells of section 14.2 with one run each, without anyone but the user changing the system value. The
application menu, the Dock and the menu bar were already measured by moving the slider by hand ([section 13.6](#136-the-menu-bar-the-application-menu-and-the-dock-under-the-real-slider-measured-2026-11-22)); these states add
the other surfaces, the kernels at 1 and the application glass and materials at the system value.
**Reader:** the user.
**Input:** the Mac unlocked, in Dark, Reduce Transparency and Increase Contrast off, scale 1; no other session using the screen.
**Output:** captures in `~/src/captures/shellblur/lg-clear` and `lg-tinted`, `~/src/captures/liquidglass/states/lg-*` and
`~/src/captures/materials/states/lg-*`, and the analysis to run on them.

### Steps

1. Read the plan: `~/src/probes/global-states.sh --dry-run all --only lg-clear,lg-tinted`. It changes nothing.
2. Run both states and the restore: `~/src/probes/global-states.sh all --only lg-clear,lg-tinted`, and answer `y`. The runner
   writes `NSGlassTintAmount` (`defaults write -g NSGlassTintAmount -float 0` or `1`), restarts the Dock, Control Center and
   Notification Center so that they read the value again, and writes the original value back at the end.
3. Or, with the slider set by hand in System Settings › Appearance › Liquid Glass, run one state in place:
   `~/src/probes/global-states.sh run lg-tinted` (or `lg-clear`). It refuses when the live value is not the state's and changes no
   setting.
4. Analyse: `shellblur-results.py ~/src/captures/shellblur/lg-tinted appmenu cc ccpanel dock nc banner spotlight mc apps` against
   the same call on `lg-clear`; compare `live5.json` and `live3.json` of `~/src/captures/liquidglass/states/lg-tinted` with
   `lgmulti` at `-NSGlassTintAmount 1`; compare the ramps with `matcompare.py ramp`.
5. Fill the tags of section 14 and the tokens: a surface that moves gets its knots (`components.shell-glass.<surface>`, at 0 and 1);
   one that does not moves to the "No" rows.

Scripts (not in the repository): `states.d/lg-shell.sh` (the desktop surfaces, the banner and the kernel passes of the menu, Control Center and the Dock), `states.d/lg-inapp.sh` (the glass of
an application at the system value) and `states.d/materials-flags.sh` (the materials), linked as `20-lg-shell.sh`, `40-lg-inapp.sh`
and `60-materials.sh` in `states.d/lg-clear` and `states.d/lg-tinted`. About 80 minutes for both.

What the run decides: Control Center, the notification cards and the banner, Spotlight, Apps and the Spaces bar (the cells of 14.2);
the kernel of the menu, the Dock and Control Center at 1; whether the system value equals the per-process one (`live5.json`); the
materials (14.1). It does not decide the
light scheme, Reduce Transparency, Increase Contrast, scale 2, whether a running process changes at once, or when the Reduce
Transparency string of the pane applies.

## 16. For the kit: when the glass moves to the compositor

`GlassContainer` and the per-control materials (`ShapeStyle::Material`) draw a flat fill ([ADR 0091](../decisions.md)). When
they request `glass_regular` or `glass_clear` through `set_backdrop`:

1. **The kit sends no slider value.** The compositor reads `appearance.liquid_glass_tint`, so a glass it draws follows the slider
   with no kit code; the kit draws no blur, tint, fill or rim for it, as `Material` does.
2. **The Skia fallback follows it itself.** With a compositor below version 10, or when a container needs what version 10 lacks (a
   tint colour, the interactive state, merging), `GlassContainer` keeps its SkSL of section 9 and must read the key and apply
   `ctappearance::liquid_glass::tinted(&set, &tint(glass, scheme), amount, shorter)` (the second sampler of the blur fill at `blur_fill_sigma`
   mixed at `blur_fill`, the fill, the cap and the tone shift table), or the two paths differ.
3. **One value of the key, one place.** A glass drawn by the compositor must not also apply the slider in the kit.
4. **Request the glass of the control, not of the window.** The compositor keeps 16 rectangles per request and 4 requesting surfaces
   per toplevel: a row of glass buttons is one request with one rectangle each, a container with a union is one rectangle.
5. **Reduce Transparency and Increase Contrast stay the kit's solid and the compositor's reduced look**; the slider does not change
   them.
6. **The Settings preview** (the card of 285 x 180 with a scrolling article and a glass toolbar, section 14) needs the glass of a
   window to follow the slider while it is dragged: it works when its toolbar requests `glass_regular`.
7. **Goldens at the default position** (value 0) do not change, because at 0 every look is the one of Liquid Glass.

## 17. Controls on their own glass (measured 2026-11-23)

SwiftUI on macOS 27.2.1 puts a toolbar segmented `Picker`, the `.searchable` field and a `.borderedProminent` toolbar button each on
its own `NSGlassEffectView` (default style, `_variant` 0, radius 18, 36 high, `effectIsInteractive`); the prominent one has the accent
as `tintColor`. `.glass` and `.glassProminent` in content are drawn by SwiftUI itself: a rounded rectangle of the bordered radius at
regular size (60 x 24), a capsule from large. The kit gives each the same native view
([15](../barrierkit/15-backdrops-and-media.md#on-macos)).

Probes: `~/src/probes/glassbtn` (`glassbtn.swift` and the kit twin `glassbtn_twin`, an uncommitted example; `cap.sh` launches at a
fixed frame with `RESONANCE_APPEARANCE`, captures rest, hover and press; `ab.py` prints the A/B below; `crops` makes zoomed sheets;
`EXTRA="--env GLASSBTN_SCROLL=1"` puts the content of both twins in a `ScrollView` under the bar; `ab2.py` prints the bar and its
separator too; `checks.sh` drags the window by the bar and enters and leaves full screen; `pop.sh` opens a menu from the bar).

With no scroll view under the bar AppKit draws its title bar background (`NSTitlebarBackgroundView`: a blurred backdrop of the
window with a colour matrix at 82 %, a 30-gray fill with a 5 % wallpaper tint, and a 1 px separator at y 52). The band reads 41 in
dark where the window reads 33, and the toolbar glass over it 69. No public `NSVisualEffectView` material gives it (`titlebar`
reads 57 and 245, `sidebar` 41 and 226; probe `~/src/probes/tbmat`), so the kit lets AppKit draw its own title bar there and puts
its bar row above it in a titlebar accessory ([15](../barrierkit/15-backdrops-and-media.md#on-macos)). Over a `ScrollView` the band
is the window's 33, no separator, and the kit keeps its transparent title bar.

Body of each piece, SwiftUI against the kit, largest channel difference (light, dark):

| Piece | Rest, no scroll view | Rest, over a `ScrollView` | Hover | Press |
|---|---|---|---|---|
| Bar, separator | 0, 0 | 0, 1 | | |
| `.glass` over the window, large `.glass` | 0, 0 | 0, 0 | 0, 1 | 6, 5 |
| `.glass` over orange | 0, 0 | | 6, 20 | 18, 23 |
| `.glassProminent`, both backgrounds | 0, 0 | 0, 0 | 0, 0 | 21, 22 |
| Toolbar segmented glass and thumb | 0, 0 | 1, 2 | 0, 0 | 21, 17 |
| Toolbar prominent circle | 0, 0 | 0, 0 | 0, 12 | 15, 21 |
| Toolbar search capsule | 0, 0 | 0, 0 | 0, 0 | 1, 1 |

The window moves by the same amount when dragged by the bar in SwiftUI and in both kit cases, full screen gives the same bar in both
kit cases and the window's title bar comes back after it, and a menu opened from the bar sits at the same place in both.

What remains different:

1. **Which scroll view counts.** SwiftUI decides per column of a split view; the kit keeps the transparent title bar when any
   `ScrollView` reaches the bar's bottom, and draws AppKit's only for a unified bar with no sidebar.
2. **Hover over a saturated background.** SwiftUI adds a fixed amount (+20 dark, -10 light on every channel); the kit's veil is an
   alpha blend (`GLASS_CONTROL.hover_*`), equal over neutral glass and short over orange.
3. **Press.** SwiftUI draws its own glow on content buttons and a clear lens over a held segment, larger than the capsule; AppKit's
   interactive glow differs in strength. The kit selects a segment on release, SwiftUI on mouse-down.
4. **Hover on the prominent toolbar circle in dark.** SwiftUI lightens it by white 4.8 %; the kit draws no veil on tinted glass.
5. **The search field's focus ring.** SwiftUI's is a soft accent glow outside the capsule; the kit draws the system's solid ring, 3 pt outside.

## 18. Which pieces carry Liquid Glass (measured 2026-12-23)

macOS 27, SwiftUI and AppKit controls in a plain window, at rest. A piece
carries glass when its layer tree holds a `glassBackground` layer.

| Piece | Glass at rest | In the kit |
|---|---|---|
| Sidebar panel | Yes | `Sidebar` |
| `.searchable(placement: .sidebar)`: 28 pt high, 8 pt above the first row | Yes, the whole field | `Sidebar::searchable` |
| Toolbar buttons, search, segmented and prominent button | Yes | `ToolbarItem`, `ToolbarSearch`, `SegmentedControl`, `Button` |
| `.glass` and `.glassProminent` buttons | Yes | `ButtonStyle::glass`, `glass_prominent` |
| The chosen tab of a `TabView` | Yes, the pill only | In a toolbar, native; in the content the kit paints it, as the strip under it is one flat fill |
| Popover | Yes | `Popover` |
| Menu | Yes, the whole panel | Menus |
| Alert | Yes, the whole panel | `Alert` |
| Slider, stepper, date picker | Only while held | `Slider` and `Switch` knobs |
| Sheet | No, opaque | `Sheet` |
| Bordered and prominent buttons, pop-up, segmented picker, text and search fields, combo box, switch, checkbox, control group, group box, progress, all in the content | No | Painted |
| `safeAreaInset` bar | No, a scroll edge | `safe_area_bar` |
| Tooltip | Not probed | — |

A panel of 150 × 180 over gray 128, its raw level in light and dark: a real
`NSMenu` 224 and 76, the `.menu` material the kit used before 205 and 65, the
public `NSGlassEffectView` 213 and 71. The menu's glass shows the colours behind
it as the public one does, so the kit lays white over the public glass:
`GLASS_MENU_VEIL_LIGHT` (0.24) and `_DARK` (0.027). An `NSAlert` sheet needs no
veil: over the same stripes the kit's alert and AppKit's read 229 and 59, within
3 levels.

A sheet's window has an `NSVisualEffectView` of AppKit's in its frame, under the
content view, in both schemes. `NSAlert` has another frame class without it, so
the kit hides that view for an alert.

## Finder inventory

### Inventory: Sources

| Short name | File |
|---|---|
| LG | [macos-liquid-glass.md](macos-liquid-glass.md) |
| MAT | [macos-materials.md](macos-materials.md) |
| GEC | [15-backdrops-and-media.md](../barrierkit/15-backdrops-and-media.md#glass-on-any-view) |
| MC | [macos-motion.md](macos-motion.md#controls) |
| MCO | [macos-motion.md](macos-motion.md#containers-and-navigation) |
| MP | [macos-motion.md](macos-motion.md#presentation) |
| ANI | [macos-motion.md](macos-motion.md#the-desktop) |
| CM | [macos-control-metrics.md](macos-control-metrics.md) |
| COR | [macos-corners.md](macos-corners.md) |
| BLUR | [macos-blur.md](macos-blur.md) |
| SN | [shader-needs.md](shader-needs.md) |
| M26 | [macos-measurements.md](macos-measurements.md) |
| FM | `fushi/docs/finder-behavior/micro-animations.md` |
| FA | `fushi/docs/finder-behavior/animations.md` |
| FW | `fushi/docs/finder-window.md` |
| FP | `fushi/docs/finder-behavior/preview-pane.md` |
| FC | `fushi/docs/finder-behavior/content-under-pane.md` |
| B09, B14 | BK chapters [09-titlebars.md](../barrierkit/09-titlebars.md), [14-animations.md](../barrierkit/14-animations.md) |

### Inventory: Shared model

Every Liquid Glass place below is the same filter: a half-resolution backdrop, a lens along the inward normal, a Gaussian blur by depth, a luma-scaled tone, a rim and shadow table, and a smooth union of a container's shapes (LG §1, §6). Eleven inputs follow the shorter side `m` of the shape (LG §5); below `m` = 64 the regular glass has no blur. The tables give only what differs per place. The compositor's shader is LG §9; the protocol objects are in [Platform](../barrierkit/18-platform.md).

---

### Inventory: Toolbar groups and single toolbar buttons

Finder's toolbar items are glass capsules on the 52 pt unified bar: View, Group, the shared Share/Edit Tags/Action capsule, Keka (third party), Search. Back/Forward, the view switcher, Search and «»» have their own sections.

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Regular glass: an `NSGlassEffectView` capsule inside an `NSToolbarPlatterView` | measured | CM "What fixes each size" 1; LG §7 "Window chrome" |
| Variant number | 0 (default style) for a SwiftUI control on its own glass; the platter's own variant was not read | measured / missing | LG §17 |
| Height and shape | 36 pt capsule, radius 18 (unified bar); 24 and 12 compact; 28 and 14 expanded | measured | CM "What fixes each size" 1; FW "Toolbar" (y 8–43) |
| Width | 36 for one button; 36 N + 1 for N ≥ 2; Finder's shared capsule 113 | measured | CM "What fixes each size" 2; FW "Toolbar" |
| Gap between capsules | 6 pt in Finder; 8 in BK's AppKit probe | measured | FW "Toolbar"; CM "What fixes each size" 1 |
| Blur | None: `m` = 36 < 64 | measured | LG §7 "Window chrome"; LG §5 |
| Tone cap (`max-luma`) | 0.6 | measured | LG §7 "Window chrome" |
| Fill seen | Capsule luma 45 over a band of 35–41 (Dark, inactive window) | measured | FM "How it was measured" 5 |
| Lens | Inner refraction −18 px over a 9 px zone | inferred: LG §5 size rule at `m` = 36 | LG §5 |
| Outer refraction | 16 px over 16 px; no displacement seen outside any edge | inferred: LG §5 rule; LG §6.2 saw none | LG §5, §6.2 |
| Rim | A 1 px key and fill line, key light above (angle π/2), lobe spread 1.309 (dark), 1.6755 (light) | measured | LG §4 "highlight" |
| Rim profile | 140 × 34 capsule over gray 128: outline 1 px (128 → 64); top edge 108 (ring), 191 (specular), 185 … 177 over about 8 px; bottom edge a 1 px highlight of 227 over a ring of 107 | measured | GEC §1 |
| Ring shadow | Opacity 0.06, offset 8, stroke 4, blur 5 (read at 200 × 160; not size-ruled) | measured | LG §4 "ring shadow" |
| Drop shadow | Opacity 0.04, radius 4, offset (0, 8) | inferred: LG §5 rule at `m` = 36; offset read at 200 × 160 | LG §4, §5 |
| Merges with | Adjacent bordered buttons share one platter; a flexible space or an unbordered item ends it | measured | CM "What fixes each size" 2 |
| Dividers | Momentary group: 1 × 20 at 22.4 %, 8 from the platter top; select-one group: none | measured | CM "Groups and dividers" |
| Union of shapes | Smoothness = container spacing; smooth minimum with blend 0.8 × spacing | measured | LG §1 item 10, §6 step 7 |
| Finder's container spacing | About 9 pt, between 8.75 and 10. When the overflow capsule splits off Search, the neck on the line between their centres is still joined at 175 ms, with the edges about 3.5 pt apart, and gone at 197 ms; at rest the two sit 4 pt apart with band between their outlines. With the union above, that neck breaks at a gap of 0.4 × spacing. Other neighbouring capsules rest 8 pt apart, glass to glass | inferred (from the measured frames and gaps) | FM §5 strip; 1x bar capture 2026-11-30 |
| Lens on the content above the glass | `glassForeground`: refraction −16 over 16, aberration −5 over 6.6, on views with `_contentLensing` 2; whether Finder's toolbar sets it | measured / missing | LG §3 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Press under `AXPress` | Fill +20 levels (gain 1, offset +0.078), glyph white (252–255), a capsule of 33–35 × 28 (radius ≈ 14) 4 pt inside the 36 pt one; on and off in one frame; no scale, no lift, no squash | measured | FM §2 "Pressed look" |
| Press with a real pointer: duration, release fade, swell, highlight following the pointer | — | missing | FM "Needs a real pointer" 2; LG §12 |
| Release of a generic glass button | t10 8–35, t50 68–74, t90 146–147, settle 369–370 ms; no single-curve fit | measured (not Finder) | MC §2 |
| Interaction map (forced `_interactionState`) | Hovered: dark gain 0.9276, offset +0.0962; light 0.9328, −0.0262. Pressed: dark 0.9676, +0.0466; light 0.9678, −0.0124 | measured | LG §7 "Interactive" |
| Which map Finder's press equals | The hovered map (within 1.3 levels); the pressed map is 10 levels too dark | measured | FM §2 "Compared with BarrierKit" |
| SwiftUI hover | Adds +20 (dark) or −10 (light) to every channel | measured | LG §17 item 2 |
| Hover in Finder: fill, fade in and out | — | missing | FM "Needs a real pointer" 1 |
| Button's menu-open look | Fill 45 → 64–66 over the whole capsule (Group) or a 30 × 28 disc (Action); one frame | measured | FM §4 |
| Enable and disable | Ink in one frame, 10–22 ms after the selection changes | measured | FM §2 "Disabled to enabled" |
| A group gains or loses a member | Only the glass edge moves: spring ω0 29–33 rad/s, ζ 0.77–0.88 = `Spring(188–214 ms, bounce 0.12–0.23)`; t50 77–95, settle 175–193 ms | measured | FM §5 "Other glass edges" |
| One spring for that family | `Spring(205 ms, bounce 0.15)` | inferred: FM's proposal from the five fits | FM §5 "Compared with BarrierKit" |
| Items leaving or returning, and their neighbours | One frame | measured | FM §5 |
| Items leaving for an opening search field | Each capsule merges into the growing search glass like a drop; its glyph shrinks away (Keka 24 ms, the shared capsule 40–68, Group ≈ 95, View ≈ 151) | measured | FM §1 "Narrow window" |
| Items returning when the field closes | Empty glass capsules first; glyphs fade and grow in over about 100–130 ms; the shared capsule grows 38 → 113 pt from 90 to 290 ms | measured; curve missing | FM §1 "Narrow window" |
| Materialise and dissolve | Not used by Finder's toolbar: items appear in one frame. SwiftUI's generic glass grows from an 8.8 px circle on `.smooth` (90 % at 0.32 s, settled 0.6 s); `materialize` starts at 1.13 × 1.2 of the frame | measured | FM §5; LG §7 "Morphing" |
| Window active ↔ inactive | One frame; enabled glyphs luma 96–116 → 255 | measured | FM §8 |
| Reduce Motion | Glass press and release stop (settle 6–17 ms) | measured (not Finder) | MC §2 |

Token: `GLASS_CONTROL.height` (36), `GLASS_CONTROL.inset` (4); `TOOLGROUP` (`size.toolgroup-h` 38, the item's slot: its glass sits a `HAIRLINE` inside, so the capsule measures 36 from rim to rim, as Finder's does in 1x captures of both bars (2026-11-30); `item-width` 34.5, `separator-w` 1, `separator-h` 20); `TOOLGROUP_PALETTE` (`toolgroup-separator` `#…39` = 22.4 %, `toolgroup-rim`); `TOOLGROUP_BG_*` (`toolbar-glass-bg`); `TOOLBAR_ITEM_HIGHLIGHT` (32 pt hover circle and veils); `GLASS_CONTROL.hover_*`; `SETTINGS.toolbar_item_gap` (6); `BUTTON.pressed_scale` (1); `ICON_BUTTON.toolbar_icon` (21). None for the press offset, the interaction map, the glass release, the group-edge spring and the returning-glyph fade. Added for the compositor: `GLASS_TOOLGROUP_*` (morph spring, pressed offset, returning glyph, container spacing) and `GLASS_INTERACTION_*` (hover and press maps, release).

#### A 36 pt capsule over content (measured 2026-11-30)

The Back/Forward capsule of a lab Finder window at 1x, Dark, with uniform gray pictures scrolled under the bar at nine levels (0 to 255), in a key window and in one that is not key (captures `fushi-lab/qa/glass/tone-<level>-{active,inactive}.png`). The glass does not see the content: it sees the bar's hard scroll-edge band (section 14), which turns black content into luma 35 and white into 76, and the window's own background into 40. The band `b` below is read in the same rows a few points beside the capsule. Values are the captures' stored levels, 0 to 255, which for a gray are sRGB levels (the files are tagged BT.2020 with the sRGB curve); a colour-managed read into device RGB gives other numbers, as the first version of this table did. The band and the glass carry the same +3 to +4 blue as the window.

| Property | Value | Status |
|---|---|---|
| Interior, key window | 31.9 + 0.462 `b`: 47.6 over 35, 50.4 over 40, 52.9 over 45, 55.4 over 51, 57.9 over 56, 60.3 over 61, 62.4 over 66, 64.8 over 71.4, 66.6 over 76; it equals the band at 59.2. Flat across the middle rows, brighter toward the bottom rim over a bright band | measured |
| Tone delta, key window | Interior minus band: +12.6, +10.4, +7.9, +4.4, +1.9, −0.7, −3.6, −6.6, −9.4 at the nine bands above (31.9 − 0.538 `b`) | measured |
| Rim, key window | At the top and bottom (normal at 90°) the outer row inside is 71.3 + 0.39 `b` at the top and 54.7 + 0.78 `b` at the bottom (+34 to +47 over the interior); one pixel in it is +6 to +15, two pixels in +3 to +11. At 45° about +3; at the ends (0°) none | measured |
| Outline, key window | On the first pixel outside: none at the top and bottom; at the ends 0.364 `c` + 0.6, `c` what lies outside (13 over 34, 29 over 78) | measured |
| Shadow | None beyond the outline pixel, key or not: the rows 2 to 7 pixels above and below stay within ±2 of the band | measured |
| Window not key | 27.9 + 0.442 `b`, flat to the edge (43 over 35, 61 over 76; equal to the band at 50.1); no bright rim and no edge brightening. The outline pixel is 0.545 `c` + 4.5 at the top and bottom (23 over 34, 47 over 78) and 0.386 `c` + 4.9 at the ends (18 over 34, 35 over 78) | measured |
| Lens | Not seen: a uniform band shows no displacement | missing |

Token: `GLASS_TOOLGROUP_TONE_DARK` and `GLASS_TOOLGROUP_INACTIVE_DARK`, `[gain, offset]` on 0 to 1 per channel on what the glass captures (key and not key), in place of the generic face, with no saturation and no luma cap; they fit the band's own +3 to +4 blue within 2 levels, and a coloured backdrop was not measured. `GLASS_TOOLGROUP_RIM_DARK`, the share of 255 added on the first three rows inside at the top and bottom of a key window (+39, +10 and +6 levels, the middle of the readings), weighted by sin(angle)^`GLASS_TOOLGROUP_RIM_ANGLE_POWER` from the side (0.09 at 45°), in place of the generic table. `GLASS_TOOLGROUP_OUTLINE_DARK` and `GLASS_TOOLGROUP_INACTIVE_OUTLINE_DARK`, `[gain, offset]` on what lies on the first point outside, at the top and bottom then at the ends, interpolated by the edge's angle, in place of the table's outside part. A window that is not key has no lens and no rim inside. The compositor learns a glass is a toolbar group from `limitless_glass_effect_v1.set_place` (version 2).

### Inventory: Back/Forward pair

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Regular glass capsule of its own: `isNavigational` items sit at the leading edge in their own platter | measured | CM "What fixes each size" 3 |
| Size | 73 × 36 (AppKit unified); Finder draws 75 wide (x 236–311), AX inner group 75 × 38 | measured | CM "What fixes each size" 2; FW "Toolbar" |
| Shape | Capsule, radius 18 | measured | CM "What fixes each size" 1 |
| Seam | Finder's pair has a divider: 1 pt wide and 20 pt tall, centred, 8 pt below the top rim, white at about 25 % over the glass (25 to 28 % in a key window over bands of 35 to 76, 25 % in one that is not key). AppKit's own pair has none (a row at mid-height reads the same on both sides) | measured | 1x Finder captures `fushi-lab/qa/glass/tone-*.png`, 2026-11-30; CM "Groups and dividers" |
| Glyphs | Chevron ink 8.75 × 14.75; centres 36.9 apart (18.1 and 55.0 of 73) | measured | CM "What fixes each size" 2, 4 |
| Blur, lens, rim, shadow | As section 1 (`m` = 36) | inferred: same size and glass | LG §5 |
| Merges with | Nothing: its own platter | measured | CM "What fixes each size" 3 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Press under `AXPress` | No pressed look in 26 navigating presses; content, title, both inks and the path bar swap in one frame, Back at 45–53 ms, Forward at 34–49 ms | measured | FM §3 |
| A press that does not navigate | A filled circle behind the chevron for 100–106 ms in 2 of 10 presses; not seen again in 34 | measured | FA "Back, Forward and opening a folder"; FM §3 |
| Disabled segment pressed | No pixel changes; the call returns in 0.1 ms | measured | FM §3 |
| Enable and disable | One frame, in the content-swap frame | measured | FM §2 "Disabled to enabled" |
| History menu (long press, secondary click) | A menu below the segment, its left edge on the segment's | measured | `fushi/docs/finder-behavior/toolbar-buttons.md` §1 |
| Real click press and release | — | missing | FM "Needs a real pointer" 2 |

Token: `TOOLGROUP` (BK's `NavigationButtons` is 73 × 36 with a 1 pt invisible seam, CM "What the kit does"), `GLASS_CONTROL.height`, `ICON_BUTTON.toolbar_icon`. None for the Finder width 75.

### Inventory: View switcher: segmented control and its collapsed pop-up

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Its own regular glass, `NSGlassEffectView` variant 0, radius 18, 36 high, interactive (SwiftUI toolbar `Picker`) | measured | LG §17 |
| Segmented width | 162 pt (x 656–817 in a 1100 pt window) | measured | FM §1 "Geometry" |
| Pop-up width | 47 pt (AX 47 × 38) | measured | FM §1 "Geometry"; FW "Toolbar" |
| Selected segment | A capsule inset 4 from the glass, 28 high; fill 65 (inactive), 67–70 (active) | measured | CM "Groups and dividers"; FM §2 "Pressed look" |
| Segment minimum | 34 wide with 3 on each end | measured | CM "What fixes each size" 2 |
| Dividers | None (select-one) | measured | CM "Groups and dividers" |
| Blur, lens, rim, shadow | As section 1 (`m` = 36) | inferred: same glass and height | LG §5 |
| Merges with | Nothing: one glass of its own | measured | LG §17 |
| When it collapses | By width: Finder's segments become the pop-up at 1004 pt (sidebar shown) | measured | B09 "Toolbar items" (from FA) |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Selecting a segment | The pill jumps in one frame (no slide) with the content, 34–112 ms; it shows the pressed fill (+20) until the AX call returns (9–72 ms), then the normal fill in one frame | measured | FM §2 "View segments" |
| Segmented ↔ pop-up | One frame; mid-morph at 59 ms (search opening) and ≈ 103 ms (closing) | measured | FM §1 "Opening", "Closing" |
| Pop-up menu | Opens over the button: the checked row's centre 6 pt above the button's centre, left edge 11 pt left of it; one frame | measured | FM §4 "Where the menu opens" |
| Real press on a held segment | SwiftUI draws a clear lens over the held segment, larger than the capsule; size and timing | measured / missing | LG §17 item 3 |
| Hover | — | missing | FM "Needs a real pointer" 1 |

Token: `GLASS_CONTROL` (`height` 36, `inset` 4, `gap` 2, `segment_padding_x` 11, `selected_*`), `CORNER_CONTROLS.segmented` (xl 18), `SEGMENTED` (`xl.radius` 18), `TITLEBAR_TITLE_MIN_WIDTH` (160) and `TITLEBAR_TITLE_RESERVE` (92) for when it collapses. None for the 162 and 47 pt widths (BK lays them out from content).

### Inventory: Toolbar search field and its morph

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Its own regular glass, variant 0, radius 18, 36 high, interactive (SwiftUI `.searchable`) | measured | LG §17 |
| Circle | Drawn 38 pt wide (x 1055–1092); AX button 38 × 38 | measured | FM §1 "Geometry" |
| Field | 242 pt in a 1100 pt window; 327 pt at 1400 pt | measured | FM §1 "Geometry"; FA "Search" |
| Growth side | The trailing edge stays; the field grows to the left | measured | FM §1 "Geometry" |
| Width rule | The field takes 75 % of each extra point up to 327 pt; it opens by width alone at ≥ 1170 pt (sidebar shown) | measured | FA "Rules the bands follow" 6, "Search" |
| Blur, lens, rim, shadow | As section 1 at `m` = 38: inner refraction −19 over 9.5 px | inferred: LG §5 rule at `m` = 38 | LG §5 |
| Merges with | Leaving toolbar items merge into it while it opens (section 1) | measured | FM §1 "Narrow window" |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Circle → field, width | Spring ω0 23.4, ζ 0.81 from 9 ms = `Spring(268 ms, bounce 0.19)`, rms 3.4 pt; t10 28, t50 82, t90 135, settle 170 ms; cubic-bezier (0.63, 0.86, 0.47, 0.90) over 173 ms | measured | FM §1 "Curves" |
| Field → circle, width | Spring ω0 24.7, ζ 0.85 from 10.5 ms = `Spring(255 ms, bounce 0.15)`, rms 2.7 pt; t10 33, t50 75, t90 139, settle 179 ms; cubic-bezier (0.56, 0.43, 0.24, 0.88) over 188 ms | measured | FM §1 "Curves" |
| Overshoot | None visible at whole points (the spring predicts about 2 pt) | measured | FM §1 "Curves" |
| Visible edge holds | 59–131 ms opening and 34–103 ms closing, while the field fills the room the pop-up freed (224 pt) | measured | FM §1 "Curves" |
| Placeholder and leading magnifier | Appear and vanish in one frame at the swap (ink luma 150): no fade | measured | FM §1 "Opening" |
| Trailing magnifier, opening | Half size, fades out from 59 ms: t50 111, gone ≈ 220 ms; `Spring(204 ms, bounce 0.07)` or cubic-bezier (0.24, 0.17, 0.25, 0.85) over 160 ms | measured | FM §1 "Curves" |
| Trailing magnifier, closing | Full size, fades in (opacity, not scale): t50 150–152, settle 256–258 ms; cubic-bezier (0.23, 0, 0.25, 0.94) over 191 ms from 88 ms; spring ω0 27.5–28.2, ζ 0.90–0.91 | measured | FM §1 "Curves" |
| The closing fade as a BK spring | `Spring(≈ 226 ms, bounce ≈ 0.09)` | inferred: 2π / 27.85 and 1 − 0.905 from the measured fit | FM §1 "Curves" |
| Focus ring (active window) | Fades in from 207–212 ms, ease-out cubic-bezier (0, 0, 0.58, 1) over 193 ms; drawn 3 pt outside the field; drops in one frame on blur | measured | FM §1 "Focus ring" |
| SwiftUI's ring | A soft accent glow outside the capsule; its size | measured / missing | LG §17 item 5 |
| Text, cancel button | One frame, 15–21 ms | measured | FM §1 "Typing" |
| Suggestions menu | One frame at 278 ms, 240 × 118 under the field | measured | FM §1 "Typing" |
| Morph starts at mouse-down or mouse-up | — | missing | FM "Needs a real pointer" 2 |
| Escape in the field | — | missing | FM "Needs a real pointer" 3 |

Token: `TOOLBAR_SEARCH_EXPAND_MS` (268) and `_EXPAND_BOUNCE` (0.19), `TOOLBAR_SEARCH_COLLAPSE_MS` (255) and `_COLLAPSE_BOUNCE` (0.15), `TOOLBAR_SEARCH_GLYPH_MS` (204) and `_GLYPH_BOUNCE` (0.07), `TOOLBAR_SEARCH_RING_MS` (193), `TOOLBAR_SEARCH_INK_WIDTH` (100), `TOOLBAR_SEARCH_OPEN_WIDTH` (242), `TOOLBAR_SEARCH_WIDTH` (327), `TOOLBAR_SEARCH_MIN_WIDTH` (162), `TOOLBAR_SEARCH_SHARE` (0.75), `FOCUS_RING.width` (3), `GLASS_CONTROL.search_padding_x` and `search_gap`. The closing fade-in of the magnifier: `GLASS_SEARCH_GLYPH_IN_MS` and `_BOUNCE`, which `ToolbarSearch` reads.

### Inventory: Overflow «»» button

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | A glass circle the size of the Search circle | measured | FA "Overflow button" |
| Size | AX 38 × 38 at y = 7, 2–6 pt left of Search | measured | FA "Overflow button" |
| Glyph | "»", 16 × 14 pt at rest | measured | FM §5 |
| Blur, lens, rim, shadow | As Search (`m` = 38) | inferred: same size and glass | LG §5 |
| Merges with | Splits off the Search capsule: the two fuse into one blob, a neck forms and pinches | measured | FM §5 |
| Union shape | The smooth minimum of LG §6 step 7 | inferred: FM's blob and neck match a smooth union | LG §6 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Appears | 41–59 ms: the capsule is there at its final left edge, reaching under the Search circle, no glyph | measured | FM §5 |
| Fuses, then splits | ≈ 97–108 ms one blob; neck 108–142 ms; the top rows separate at 142 ms | measured | FM §5 |
| Right edge | Spring ω0 30.1, ζ 0.81 = `Spring(209 ms, bounce 0.19)`, rms 0.19 pt; t10 63, t50 95, t90 145, settle 193 ms | measured | FM §5 |
| Glyph slide | Centre slides 23 pt left: cubic-bezier (0.40, 0, 0.58, 1.01) over 250 ms from 39 ms (other runs (0.37, 0, 0.54, 1) over 230 ms) | measured | FM §5 |
| Glyph scale | From a 1–3 px dot to 16 × 14 pt: cubic-bezier (0.48, 0.13, 0.54, 0.89) over 244 ms; t50 156–161, t90 228–236 ms; peak luma 80–96 all along (a scale, not a fade) | measured | FM §5 |
| Settled | 263–286 ms (274 ms on a second window) | measured | FM §5 |
| Leaves (window grows) | One frame, 53–75 ms; no morph | measured | FM §5 "Growing back" |
| Fast resizes | The morph runs once, when the first item leaves | measured | FM §5 "Growing back" |
| Open look | Fill 45 → 64–66 over the whole circle; one frame | measured | FM §4 |
| Its menu | Opens over the button: left edge 29 pt right of the button's left edge, top 6 pt below its top; rows 24 pt | measured | FM §4 "Where the menu opens"; FA "Overflow button" |
| 795–798 pt band | Finder oscillates every frame (a layout loop): do not copy | measured | FM §5 "Growing back" |

Token: `GLASS_CONTROL.height`; the glyph slide is `DURATION_BASE` (250) with Core Animation's ease-in-out (FM §5 "Compared with BarrierKit"). None for the edge spring (`spring.expansion-omega` 25 with damping 1 is critically damped), the glyph scale curve and the menu offset. Added for the compositor: `GLASS_OVERFLOW_*` (edge spring, glyph scale, menu offset).

### Inventory: Sidebar (and the inspector beside the content)

The research does not show a floating sidebar panel on macOS 27.2.1. The sidebar is flat and full height, with no inset, rim or shadow of its own (CM "Sidebar and window (macOS 27)"). Finder's sidebar matches it (FW "Window").

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | `NSGlassEffectView`, `cornerRadius` 0, from x = 0 to its width, top to bottom (AppKit `NSSplitViewItem` sidebar) | measured | CM "Sidebar and window (macOS 27)" |
| Variant | 18 for a `NavigationSplitView` sidebar: blur radius 10, share 1, white 0.5, black 0.1, saturation 0.6, no tone cap | measured | LG §4.2, §7 "Window chrome" |
| Finder's variant | 18 | inferred: the same AppKit sidebar glass ("window sidebar chrome") | LG §4.2 |
| Width | 222 pt (micro-animation window); 229 pt with the splitter at 228 (reference window); BK probe 200 (AppKit) and 220 (SwiftUI) | measured | FM "System"; FW "Window"; CM "Sidebar and window" |
| Shape | Rectangle; only the window's outer corners round it (16, silhouette 16.8) | measured | CM "Sidebar and window"; COR §3 |
| Rim, shadow | None | measured | CM "Sidebar and window" |
| What shows | Dark: rgb(38, 38, 38) (FW), #252629 (FM §6); an AppKit sidebar column reads 37–41 over backdrops 0–192, nearly flat | measured | FW "Window"; FM §6; MAT §13 |
| Behind the window | Shows through, blurred, in the key window | inferred: FP says the preview pane is glass "like the sidebar" | FP "Colours (Dark)" |
| Wallpaper tint | Dark, main window: k = (0.049, 0.032, 0.078), neutral (38.4, 38.2, 37.4); not main: (0.041, 0.032, 0.068), (36.6, 36.1, 35.6); aqua under 0.01 | measured | M26 §4 |
| Merges with | The toolbar band over it: same colour rgb(38, 38, 38); it runs under the traffic lights (y 0–52) | measured | FW "Window" |
| Slider (`NSGlassTintAmount`) | Its own rule: blur fill 0.25 / 0.5 / 1 at 0 / 0.5 / 1, read scale 0.5 then 0.25 from 0.75, fill fixed | measured | LG §13.4 |
| Lens | — | missing | — |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Hide and show | Width 220 ↔ 0 on ease-in-out over 248 ms (t50 128–133, settle 235–241 ms); the glass shrinks in place | measured (AppKit and SwiftUI, not Finder) | MCO §2 "Split views" |
| Finder's hide and show | The same curve | inferred: Finder's sidebar is an AppKit split item | MCO §2 |
| Live divider drag | 1:1 with the pointer, no smoothing | measured (AppKit) | MCO §2 |
| Section expand and collapse (rows, not glass) | Ease-out (0, 0, 0.58, 1) over 200 ms both ways | measured | FM §6 |
| Selection (not glass) | One frame | measured | FM §6 |

The inspector (Finder's preview pane) is the same family of glass over the content:

| Property | Value | Status | Source |
|---|---|---|---|
| Blur of content under it | Gaussian, 9 pt (`MATERIAL_INSPECTOR_BLUR`); FC §2's σ 17–20 was counted in a 2x capture's pixels | measured | FC §2; BK b0cf7351 |
| Mix | About 36 % of the blurred content; the rest a gray of about 42 | measured | FC §2 |
| Saturation | About 1.4 times a plain mix | measured | FC §2 |
| Over empty content | 38–39 active, 37 inactive (content 30) | measured | FC §2 |
| Inactive window | Opaque: (37, 38, 42) in Dark; in Light the sidebar's 242 (`MATERIAL_INSPECTOR_INACTIVE_LIGHT`), since the Dark one equals the sidebar's 37 | measured (Dark); Light not measured | FP "Colours (Dark)"; sidebar-probe INFORME §6 |
| Reduce Transparency | A constant solid, the sidebar's: 247 in Light, 20 in Dark (`MATERIAL_INSPECTOR_REDUCED_*`) | inferred: the pane is of the sidebar's family and the sidebar's solid was measured with `-reduceTransparency YES` | sidebar-probe INFORME §6 |
| Light appearance | — | missing | FC §5 "Proposal" 5 |

Token: `SIDEBAR` (`size.sidebar-w` 220, `rim-width` 1), `SIDEBAR_DARK` (`sidebar-bg` #262626 = 38), `WALLPAPER_TINTING_SIDEBAR` (1.8) and `_LIFT` (0.5, BK's own tint model), `MATERIAL_SIDEBAR_*` (the `NSVisualEffectView` sidebar material, σ 27.6: not what Finder draws, MAT §13), `GLASS` (`components.window.sidebar.glass`, BK's Skia model), `DURATION_BASE` (250) with `ease_in_ease_out` for hide and show, `DURATION_OUTLINE_EXPAND_MS` (200). None for variant 18 in ctdesign, the measured wallpaper k and neutral, and the inspector material. Added for the compositor: `GLASS_SIDEBAR_TINT_K_DARK` and `_TINT_NEUTRAL_DARK`, and the inspector's inactive fill as `GLASS_INSPECTOR_INACTIVE_DARK`; its blur, saturation and tint are `MATERIAL_INSPECTOR_*`.

### Inventory: Tab bar

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | A glass capsule track under the toolbar, and a glass «+» circle (AppKit's `AXTabGroup`) | measured | FM §11 |
| Track | 28 pt tall, from 8–9 pt past the sidebar's edge (x 230) to x 880 in a 920 pt window | measured | FM §11 |
| Track shape | Capsule, radius 14 | inferred: a 28 pt capsule | FM §11 |
| Tabs | 24 pt tall, split the track evenly; unselected 75, selected a darker capsule 62–65; hairlines between unselected tabs | measured | FM §11 |
| «+» | 30 pt glass circle (x 884–913), inside 66–72, rim 104–108 | measured | FM §11 |
| Rim | 91 above and below the track | measured | FM §11 |
| Close button | 18 pt at the tab's leading edge + 4 | measured | FM §11 |
| Content shift | The content moves down 36 pt; the toolbar's hard pocket grows to the bar's bottom (y 80) | measured | FM §11 |
| Tab control pill (SwiftUI) | Regular glass; under the slider only its face fill moves | measured | LG §7 "Window chrome", §13.4 |
| Blur, lens, shadow | Track at `m` = 28: no blur, inner refraction −14 over 7 px | inferred: LG §5 rule | LG §5 |
| Merges with | Track and «+» are separate glass shapes | measured | FM §11 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| New tab | Appended last; grows in from the trailing end while the others shrink: spring ω0 19.0, ζ 0.93 = `Spring(330 ms, bounce 0.07)`, rms 0.87 pt; cubic-bezier (0.33, 0.57, 0.20, 1.00) over 358 ms; t50 86, settled 273 ms | measured | FM §11 |
| Close the selected tab | It goes in one frame; the others widen: spring ω0 20.7, ζ 1.03 = `Spring(303 ms)`; t50 75, settled 300 ms | measured | FM §11 |
| Select a tab | One frame | measured | FM §11 |
| Hover, press | The hovered tab lightens 75 → 85 and shows its ×; the pressed «+» darkens; one frame | measured | FM §11 |
| Bar appears or leaves | — | missing | — |
| Drag | A horizontal drag tears the tab off into a window | measured (steps only) | FM §11 |

Token: `TAB_BAR` (`band` 36, `height` 28, `tab_height` 24, `plus` 30, `close` 18, `close_inset` 4, `spring_ms` 330, `spring_bounce` 0.07, the measured open spring); `TAB_BAR.hover_*`, `selected_*`, `track_*` (fallback colours). None for the close spring. Added for the compositor: `GLASS_TAB_BAR_CLOSE_MS`.

### Inventory: Menus and pop-up menus

Finder's View pop-up, Group, Action, overflow and context menus are `NSMenu` windows.

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Regular glass, variant 1: `NSPopupMenuWindow` with `_NSGlassEffectWindow` (`glassBackground`) | measured | MAT §13; LG §1 item 11, §4.2 |
| Tone (gray ramp 0, 64, 128, 192) | Pop-up, dark: 32, 89, 134, 166; light: 103, 142, 180, 217. Application menu, dark: 32 over 0, 122 over 128, 146 over 255 | measured | MAT §13; LG §11 |
| Corner | 12.5 light, 13.3 dark (`NSMenu.popUp`); 12.3–12.6 for the application menu | measured | COR §4, §5 |
| Outline | A 1 px dark outline | measured | FM §4 |
| Shadow | Application menu: alpha 0.134 · exp(−d / 12.3); 0.114 at 1 px, 0.063 at 10, 0 at 40; it reaches 3 px above the top edge | measured | BLUR §14.6; FM §4 |
| Shadow of a pop-up menu | The same as the application menu | inferred: same window class and shape | COR §5 |
| Rim pixels (application menu over white) | 143, 143, 145, then 66 | measured | BLUR §14.6 |
| Blur, lens | Size-ruled (LG §5) by the menu's shorter side; the menu's kernel under the slider at 1 was not captured | measured / missing | LG §5, §13.6 |
| Rows | 24 pt, first row 5 pt below the top, separator 11 pt, highlight inset 5 with corner 8, accent opaque | measured | FM §4; CM "Menus, scrollers and inactive selection" |
| Placement, pull-down | Top 4 pt under the capsule's bottom rim, left edge 5 pt left of the item | measured | FM §4 "Where the menu opens" |
| Placement, pop-up | The checked row over the button | measured | FM §4 "Where the menu opens" |
| Merges with | Nothing: its own window | measured | MAT §13 |
| Slider (`NSGlassTintAmount`) | Follows it: 122 → 76 over gray 128, cap 146 → 86 | measured | LG §13.6 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Open | Whole menu in one frame, full size and opacity; Finder's toolbar menus 31–88 ms after the call | measured | FM §4; MP §2; ANI §1 |
| Highlight move | Jumps in one frame, 20 ms after the pointer | measured | MP §2 |
| Submenu open | One frame, 212–233 ms after the pointer rests | measured | MP §2 |
| Submenu close | One frame, 13–20 ms | measured | MP §2 |
| Close after a choice | The row blinks (off 47 ms after mouse up, off for 77 ms, on again), then the menu fades: cubic-bezier (0.25, 0.2, 0.3, 0.9) over 205 ms (t50 63, settle 195) | measured | MP §2 |
| Close by Escape or a click outside | Fade cubic-bezier (0.25, 0.3, 0.3, 0.9) over 200 ms (t50 57, t90 134), 74 ms after the key | measured | MP §2 |
| Close by `AXCancel` (Finder) | One frame in 11 of 12 runs; one fade ease-out (0, 0, 0.45, 1) over 183 ms | measured | FM §4 |
| Scale or slide | None | measured | MP §2 |

Token: `MENU_*` palettes (`shell.menu.item.height` 24, `panel.padding` 5, `separator.margin-y` 5, `panel.shadow` → `shadow-float`), `CORNER_MENU` (`radius` 12, `fitted` 12.5), `POPUP` (window style), `MENU_SUBMENU_INTENT_MS` (210), `MENU_SCROLL_TICK_MS`. None for the close fades, the choice blink, the measured shadow profile and the pull-down offset. Added for the compositor: `GLASS_MENU_*` (pull-down offset, close and choice fades, blink, shadow).

Finder's context and toolbar menus, raw levels at 1x, Dark (malaysia-glass's pairs, `fushi-lab/scratch/malaysia/pairs/NOTES.md`): a shadow of 0.173, 0.157, 0.133, 0.110, 0.090, 0.051 and 0.008 at 1, 4, 8, 12, 16, 24 and 40 pt below, 0.110 to 0.016 beside and 0.090 to 0.016 above, which a box shadow of sigma 17, offset 9 and opacity 0.25 fits within 0.007 (`GLASS_MENU_DARK_SHADOW`); the menu bar's application menu keeps `GLASS_MENU_SHADOW_ALPHA` and `_DECAY`. Its rim inside at the top and bottom is +43, 9, 6, 4, 3 (toolbar menu) and +35, 7, 5, 3, 2 (context menu) over the fill; `GLASS_MENU_RIM_DARK` holds their middle as shares of 255, row by row. The outline is a dark pixel at the sides only, black at about 0.89; top and bottom measure `[1, 0]`, no outline. `GLASS_MENU_OUTLINE_DARK` (`[gain, offset]` on what lies outside, top and bottom then the sides) keeps the sides and sets top and bottom to `[0.555, 0]`, half the sides' darkening: the owner's choice of 2026-12-07, so the light rim stays legible over a bright backdrop (`fushi-lab/qa/shots/malaysia-menubar-top-contour-c-*-3x.png`). The rim at the sides reads +3 to +22 and has no token.

### Inventory: Popovers (NSPopover)

Finder's Edit Tags popover is the one measured in Finder.

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | `_NSPopoverWindow` with an `NSVisualEffectView` of material 0 and `glassBackground` layers | measured | MAT §13 |
| Variant | 1, as the menu | inferred: same glass as menus (LG §1 item 11) | LG §14.1 |
| Tone (gray ramp 0, 64, 128, 192) | Dark 34, 82, 122, 143; light 104, 146, 188, 226 | measured | MAT §13 |
| Corner | 19.7 on a 240 × 160 card (20.2 on the arrow's side); 13.4–14.2 on a 112 × 60 card | measured | COR §4 |
| Arrow | Apex 12.41 above the body, 26.17 wide, tip radius 4.46, fillet 4.83 | measured | COR §4 |
| Window margin | 13 pt on every side for the arrow and the shadow | measured | CM "Popovers" |
| Finder's card | 252 × 238 under a 13 pt arrow | measured | `fushi/docs/finder-behavior/toolbar-buttons.md` §5 |
| Shadow | σ 7.0, dy about 4, A 0.188 (aqua), 0.226 (dark) | measured | M26 §1 |
| Merges with | Nothing: its own window | measured | MAT §13 |
| Slider | Follows it | inferred: variant 1 as the menu | LG §14.1 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Appear (Finder, Edit Tags) | Uniform scale about the arrow tip, opacity = scale (1 from s ≈ 0.97); spring ω0 20.1, ζ 0.81 = `Spring(312 ms, bounce 0.19)`; starts 72–80 ms, s 0.57 at 152, 1 at 263–275, overshoot 1.013 at 296–356, settles 452–458 ms | measured | FM §2 "Edit Tags popover" |
| Appear (AppKit probe) | From a 2 pt window at the tip: spring ω0 21.3, ζ 0.85 = `Spring(295 ms, bounce 0.15)`; t50 74; overshoot +1.5 % | measured | MP §2 |
| Dismiss (AppKit `close`) | Scale to the tip, alpha follows: spring ω0 20, ζ 0.90; 240 ms | measured | MP §2 |
| Dismiss as a BK spring | `Spring(314 ms, bounce 0.10)` | inferred: 2π / 20 and 1 − 0.90 | MP §2 |
| Dismiss (Finder, `AXCancel`) | One frame, 25–31 ms | measured | FM §2 |
| Dismiss by Escape or a click outside (Finder) | — | missing | FM "Needs a real pointer" 3 |
| Content resize | Window height in 44 ms, fast ease-out | measured | MP §2 |
| Anchor moved | One frame | measured | MP §2 |
| Interrupted | A `close` at 65 % jumps to full size, then dismisses | measured | MP §2 |

Token: `POPOVER` (`radius` 20, `arrow-width` 26.17, `arrow-height` 12.41, `arrow-tip-radius` 4.46, `arrow-fillet` 4.83, the measured arrow). None for the appear and dismiss springs and the shadow. Added for the compositor: `GLASS_POPOVER_*` (appear and dismiss springs), `GLASS_POPOVER_LIGHT_SHADOW` and `_DARK_SHADOW`.

Finder's Edit Tags popover, raw levels (same pairs): a 1 px outline of luma 4 all around, the arrow included (`GLASS_POPOVER_OUTLINE_DARK`, `[gain, offset]`), and a rim inside of +15 to +17 then +3 (`GLASS_POPOVER_RIM_DARK`). Its shadow, 0.19 to 0.03 from 1 to 12 pt below within ±0.03, agrees with `GLASS_POPOVER_DARK_SHADOW`. A sheet's and an alert's own shadows are `GLASS_SHEET_DARK_SHADOW` (0.32 at 1 pt, 0 at 24) and `GLASS_ALERT_DARK_SHADOW` (0.16 at 1 pt, 0.04 at 24), not a window's (0.59 at 1 pt).

### Inventory: Sheets

A sheet is not Liquid Glass: it holds an `NSVisualEffectView` of material `sheet`.

| Property | Value | Status | Source |
|---|---|---|---|
| Material | `sheet` (11), `behindWindow`, active | measured | MAT §13 |
| Material stack | Light: veil 255 at 1.00 (opaque). Dark: veil 30 at 0.90, chameleon 100 % | measured | MAT §10.3 |
| What shows | 255 light, 30 dark over an opaque parent; fill `ffffff` and `1e1e1e` | measured | MAT §13; CM "Sheets" |
| Increase Contrast with Reduce Transparency | `e6e6e6` light, `2d2d2d` dark | measured | CM "Sheets" |
| Corner | API 16, silhouette 16.8 (continuous, smoothing 0.745) | measured | COR §3.1, §3.2 |
| Shadow | σ 7.5, dy 7, A 0.210 (aqua), 0.401 (dark) | measured | M26 §1 |
| Parent veil | Gray at about 60 %: `aaaaaa` light, `141414` dark | measured | CM "Sheets"; MP §2 |
| Merges with | Its parent window (centred in its frame) | measured | CM "Sheets" |
| Lens, rim | None (not a glass) | measured | MAT §10.2 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Present | Alpha 0 → 1, linear over 130 ms on macOS 27.3 (116 ms, nearly linear, on 27.2.1); y −32 pt → 0, cubic-bezier (0.35, 0.2, 0.6, 0.8) over 215 ms; whole 265–285 ms; first change +13 ms | measured | MP §2 |
| Dismiss | Alpha linear over 259 ms; y 0 → −32 pt, cubic-bezier (0.5, 0.2, 0.55, 0.8) over 235 ms | measured | MP §2 |
| Parent dim | 270 ms, with the sheet's y | measured | MP §2 |
| Content resize (animated) | Height grows about its middle: cubic-bezier (0.4, 0.1, 0.6, 0.9) over 177 ms | measured | MP §2 |
| Reduce Motion | — | missing | MP §4 |

Token: `CORNER_SHEET` (16, fitted 16.8), `CORNER_SMOOTHING`, `DIALOG_SHEET_WIDTH` and `_HEIGHT`, `DIALOG_SOLID_*`, the `scrim` palette entry (`#aaaaaa99`, `#14141499`), `WINDOW_SHADOW_*` (`inactive`: σ 7.75, dy 7, 0.210 / 0.431 — near, not equal, to the sheet's). None for the present, dismiss and resize motion (`SPRING_SHEET_MS` is a Mac Catalyst card). Added for the compositor: `GLASS_SHEET_*` (fades, slides, dim, resize), `GLASS_SHEET_LIGHT_SHADOW` and `_DARK_SHADOW`.

### Inventory: Alerts

| Property | Value | Status | Source |
|---|---|---|---|
| Glass | Frame view `NSGlassContentFrameView`; the glass is invisible to a window capture | measured | COR §3.1 |
| Variant, tone | — | missing | COR §8 |
| Corner | API 26 | measured | COR §3.1 |
| Rendered silhouette | The frame's: radius 26.0 at 1x (circle fit, rms 0.43 px) in three Finder rename alerts, 304 pt wide; the glass itself is not in a window capture | measured | Fushi `item-flows-alert-{exists,dot,extension}.png` (item-flows.md) |
| Edge in a window capture | Top and bottom: the outer row 39 levels above the interior, then 9, 5, 3 and 1 in the next rows; sides: a dark outline pixel 20 levels below what lies outside (8 over 28); the same pattern as a toolbar capsule's (section 1) | measured | idem |
| Glass on screen, light | Setup Assistant's license and location alerts, 1x: the body reads 231–238 over a dimmed white card (204) and shows what it covers blurred; outside, a dark outline pixel at 0.86 of the shadow it lies on above and below and 0.60 at the sides (`GLASS_ALERT_SIDE_OUTLINE_LIGHT`); inside, one bright pixel above and below, 250–255 over a body of 235–239 (`GLASS_ALERT_RIM_LIGHT`), and none at the sides (232–234). The card behind is under the sheet's own veil, `#aaaaaa` at 60% | measured | the screen of a macOS 27 virtual machine |
| Width | 260 pt; Finder's rename alerts, app-modal, 304 pt | measured | CM "Alerts"; Fushi item-flows.md |
| Shadow | σ 16.5, dy 10; A modal / sheet 0.205 / 0.176 (aqua), 0.224 / 0.205 (dark); σ biased low by the small size | measured | M26 §1 |
| Merges with | Nothing (modal) or its parent (sheet style) | measured | MP §2 |
| Slider | — | missing | LG §14.1 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Present, sheet style | Alpha over about 115 ms (cubic-bezier (0, 0.1, 0.05, 0.2) over 118); scale 0.900 at +21, 0.951 at +118, 0.998 at +150, 1.017 at +161 (peak), 1.000 at +244 ms; a spring fits poorly | measured | MP §2 |
| Dismiss, sheet style | Scale 1 → 0.90; alpha cubic-bezier (0.3, 0.3, 0.95, 1) over 250 ms; 241–269 ms | measured | MP §2 |
| Present, `runModal` | About the screen centre: scale 0.03 → 1.19 (+268 ms) → 1.005 (+410); alpha linear over 420 ms; 430 ms | measured | MP §2 |
| Dismiss, `runModal` | One frame | measured | MP §2 |

Token: `CORNER_ALERT` (`components.dialog.radius` 26), `DIALOG_ALERT_WIDTH` (260) and the other `DIALOG_ALERT_*` metrics. None for the motion (`SPRING_ALERT_MS` is not in ctdesign) and the shadow. Added for the compositor: `GLASS_ALERT_*` (scales, present, fade, dismiss), `GLASS_ALERT_*_SHADOW` (modal and sheet). The scale runs from `START_SCALE` at `SCALE_START_MS` (21) to `PEAK_SCALE` at `PEAK_MS` (161) on `SCALE_IN_CURVE` (0.35, 0, 0.6, 0.15), fitted to the three samples between them within 0.002, then settles to 1 by `PRESENT_MS`. The sheet's parent dim has no curve of its own: it moves with the sheet's y, on `GLASS_SHEET_SLIDE_IN_CURVE` and `_SLIDE_OUT_CURVE`.

### Inventory: Tooltips

A tooltip is not Liquid Glass: it holds the `toolTip` material.

| Property | Value | Status | Source |
|---|---|---|---|
| Material | `toolTip`: light blur r30, saturation 2.2, veil 246 at 0.84, cap 233.3; dark blur r30, saturation 2.4, veil 40 at 0.80, floor 35.7; chameleon 5 % | measured | MAT §10.3, §13 |
| Blur | Gaussian σ 27.6 px | measured | MAT §10.2 |
| Composite | Light `e6e6e6` at 90 % (233 over white, 207 over black); dark `2e2e2e` at 82 % (84 and 37) | measured | CM "Tooltips" |
| Reduce Transparency with Increase Contrast | Opaque `fafafa` and `282828` | measured | CM "Tooltips" |
| Corner | 5.2 (circle or smoothed alike); 5.25 for a circle in an earlier fit | measured | COR §4; CM "Tooltips" |
| Size | Text plus 6 on each side and 3 above and below; one line up to about 330 | measured | CM "Tooltips" |
| Edge and shadow | — | missing | CM "Tooltips" |
| Slider | — | missing | LG §14.1 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Show (AppKit) | One frame, alpha 1, 1.52 s after the pointer enters, 19 pt below the pointer | measured | MP §2; CM "Tooltips" |
| Show (SwiftUI `.help`) | One frame, 1.77–1.80 s | measured | MP §2 |
| Hide (AppKit) | One frame, 7–13 ms after the pointer leaves | measured | MP §2 |
| Hide (SwiftUI `.help`) | One run faded 0.9 → 0.1 in 10 steps over 450 ms from 160 ms; the other did not hide for 3.5 s | measured, unclear | MP §2 |

Token: `TOOLTIP` (`delay` 1500, `pointer-gap` 19, `padding-x` 6, `padding-y` 3, `radius` 5.25, `wrap-after` 330, `wrap-width` 250, `bg-*`, `ink-*`), `CORNER_TOOLTIP` (fitted 5.2).

### Inventory: Path bar and status bar strip

Neither bar is Liquid Glass. They lie over the bottom of the scroll view.

| Property | Value | Status | Source |
|---|---|---|---|
| Path bar | 30 pt over the content column only; background rgb(30, 30, 30); segments 28 pt | measured | FW "Path bar" |
| What shows behind the path bar | The scroll view, blurred | measured | FM §9 "Path bar" |
| Its blur and tone | The bottom scroll-edge pocket (section 14) | inferred: content shows blurred under a bar that the scroll view runs under | FM §9 |
| Blur radius behind the path bar | — | missing | — |
| Status bar | 28 pt; top row a black line, then 27 pt of content colour; the path bar's top line is two rows, (49, 51, 48) over (58, 61, 56) | measured | FW "Status bar" |
| Width | Both stop at the preview pane's divider | measured | FW "Status bar"; FC §2 |
| Merges with | The content column, not the sidebar | measured | FW "Path bar" |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Path segments change | One frame; nothing slides, fades or interpolates | measured | FM §9 "Path bar" |
| Path bar show and hide | One frame; the window keeps its size | measured | FM §9 "Path bar" |
| Status bar show and hide | The window height moves ±28 pt, top edge fixed: ease-out cubic-bezier (0, 0, 0.44, 1) over 182 ms (rms 1.0 pt), t50 46, t90 129 ms; or `Spring(272 ms, bounce 0.14)` | measured | FM §9 "Status bar" |
| Status bar contents | No fade or slide: uncovered by the moving edge on show; on hide the text and slider vanish one frame (25–27 ms) before the edge moves | measured | FM §9 "Status bar" |

Token: `PATH_CONTROL` (`height` 22, `hover-ms` 200), `DURATION_OUTLINE_EXPAND_MS` (200) with `ease_out_appkit` stays within 1.5 pt of the status bar motion (FM §9 "Compared with BarrierKit"). None for the bar heights and the 182 ms curve. Added for the compositor: `GLASS_STATUS_BAR_*` (height, resize) and `GLASS_PATH_BAR_HEIGHT`.

### Inventory: Scroll-edge effect under the bars

| Property | Value | Status | Source |
|---|---|---|---|
| What AppKit builds | A `CABackdropLayer` with `variableBlur` (radius 2; 2.4737 with an accessory), `colorMatrix`, `sdrNormalize`; a `gaussianBlur` radius 6 backdrop and one at opacity 0.82; a layer blur radius 20; portals with `destIn` and a gradient | measured | MAT §16 |
| Soft and hard | Soft adds a `variableBlur` (radius 2, 1 × 128 gradient mask, scale 0.5); hard a `gaussianBlur` radius 6 at scale 0.25 | measured | LG §7 "Window chrome" |
| `automatic`, `soft`, `hard` in the probe | The same tree and the same pixels | measured | MAT §16; SN "Not verified" |
| Finder's style under the toolbar | Hard | measured | FM §11 |
| Height | 52 pt (the bar); 88 pt with an accessory; 80 with the tab bar | measured | MAT §16; FM §11 |
| Tone | Light 0.5 m + 136.4; dark 0.4 m + 24.9 (m the content mean) | measured | SN "Not verified" |
| Blur | Gaussian σ 3.3–4.0 | measured | SN "Not verified" |
| Bottom edge | A hard step (14 → 114 levels in one row) | measured | SN "Not verified" |
| Dark band | 38 below a line of 60 at the top edge, over content 30 | measured | MAT §13 |
| Band behind Finder's tab bar | 43 (Fushi draws 53) | measured | FM §11 |
| Merges with | The toolbar glass sits on it | measured | LG §7 "Window chrome" |
| Slider | Does not follow it | measured | LG §14.1 |

Animations:

| Property | Value | Status | Source |
|---|---|---|---|
| Content scrolls under | The separator changes in one frame | measured | AppKit layer tree of a SwiftUI `NavigationSplitView` with a `Form`, 27.3 |
| Pointer over the bar | `NSScrollPocket` has a rollover: its band and separator fade in over 250 ms, out over 400 ms `easeInEaseOut`, at rest or with content too short to scroll, over buttons too. Not over the sidebar, nor over a detail that does not scroll; an inactive window shows the band always | measured | The same |
| Bar shown or hidden (`toggleToolbarShown`) | Title bar height 52 ↔ 32 in one frame | measured | MCO §2 "Tabs, navigation" |

Token: `SCROLL_POCKET_BLUR` (3.4), `SCROLL_POCKET_SCALE_LIGHT` (0.5), `SCROLL_POCKET_OFFSET_LIGHT` (0.5349), `SCROLL_POCKET_SCALE_DARK` (0.4), `SCROLL_POCKET_OFFSET_DARK` (0.0976), `SCROLL_POCKET_HOVER_IN_MS` (250), `SCROLL_POCKET_HOVER_OUT_MS` (400), `SCROLL_EDGE` (`fade-stops`, `pocket-ramp` 30, `pocket-veil` 0.85, `backdrop-scale` 0.5: their source is [04-appearance-and-tokens.md](../barrierkit/04-appearance-and-tokens.md)).

### Inventory: Missing figures

Nobody has measured these yet.

1. **Real pointer on the toolbar glass:** the hover fill and its fade in and out; whether the press lasts the whole click; the release fade; any swell, squash or scale; the highlight that follows the pointer (`_NSFlexiglassInteractionDriver`); whether the search morph starts on mouse-down or mouse-up (FM "Needs a real pointer"; LG §12).
2. **The toolbar platter's variant number**, and Finder's container spacing measured directly rather than bracketed from one split (section 1).
3. **Whether Finder's toolbar sets `_contentLensing`** on the content above its glass (section 1).
4. **The shadow of glass shapes under 160 px** in pixels, except the 36 pt capsule, which has none beyond its one-pixel outline ([section 1](#a-36-pt-capsule-over-content-measured-2026-11-30)); its lens over a patterned backdrop.
5. **SwiftUI's held-segment lens and search focus glow** sizes and timings (sections 3, 4).
6. **Escape, a click outside or a chosen row** for Finder's menus, search field and tags popover (sections 4, 8, 9).
7. **The sidebar's lens**, and Finder's own sidebar hide and show (only AppKit and SwiftUI probes were measured) (section 6).
8. **The inspector material in light** (section 6).
9. **The tab bar appearing and leaving** (section 7).
10. **The menu's kernel under the slider at 1** (section 8).
11. **The alert's glass:** variant and slider; its tone is the public regular glass's ([section 18](#18-which-pieces-carry-liquid-glass-measured-2026-12-23)).
12. **The tooltip's edge and shadow**, and whether tooltips, alerts and sheets follow the slider (sections 10–12).
13. **The blur behind the path bar** (section 13).
14. **Reduce Motion** for sheets, alerts, popovers, menus and every Finder motion; **Light appearance** for every Finder colour; **scale 2** for every glass figure (MP §4; FM "What could not be measured"; LG §2).
