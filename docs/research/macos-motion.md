# macOS motion

**Goal:** one table per family of the animations macOS plays by default, with a
duration and a curve the kit can copy.
**Scope:** an app's windows, its controls, containers and navigation, presented
elements, the SwiftUI core, the desktop shell and UIKit on Mac Catalyst. It ends
at the tables and what is not measured; it designs no kit API.
**Reader:** whoever changes a duration, spring or transition token, or
`bk::animation`.
**Input:** 60 to 180 fps captures of probes kept outside the repository, on
macOS 27.2.1 on an Apple-silicon Mac.
**Output:** the tables below; the tokens are in
[chapter 4](../barrierkit/04-appearance-and-tokens.md) and the curves in
[chapter 14](../barrierkit/14-animations.md).

## Windows

### Windows: Host and method

macOS 27.2.1, display 2560x1440 at 180 Hz and 1x, Reduce Motion off
(`NSWorkspace.accessibilityDisplayShouldReduceMotion` is false; no setting was
changed), Dock `mineffect` unset. Four sensors, no video is stored:

- **WindowServer:** `CGWindowListCopyWindowInfo` of the probe's own windows
  every 1 ms. It gives bounds (integer points) and `kCGWindowAlpha`; it sees
  open, close, minimize, zoom and `setFrame`, not the full-screen transition.
- **`NSWindow.frame`** on a `CADisplayLink`.
- **Pixels:** a ScreenCaptureKit stream of a rect at 120 fps. It keeps only
  numbers per frame: centre pixel, bounding box of the probe colour, mean
  luma. Frames arrive only when pixels change.
- **Core Animation hook:** a swizzle of `CALayer.addAnimation:forKey:` logs
  the public `CASpringAnimation` and `CABasicAnimation` fields.

Time 0 is the first changed sample minus 4 ms (half the poll interval); times
carry about 5 ms of error. Bounds are integer points, so a 2 % scale on a
500 pt window moves in 1 pt steps; shapes were fitted on an 1800 pt window.
Fits are pure Python (`fit.py`). "Spring" is a unit-mass damped spring from
rest, `omega0` in rad/s; "sine" is `p = (1 - cos(pi t / T)) / 2`, which is
`cubic-bezier(0.37, 0, 0.63, 1)`. "rms" is the residual in progress units
(0 to 1). Every row has Reduce Motion "not measured".

### Windows: Table

Kit column: on macOS the kit asks AppKit (`makeKeyAndOrderFront`, `zoom`,
`miniaturize`, `toggleFullScreen`), so these rows play without kit code; on
Linux the compositor owns them. Kit tokens today: `duration.fast` 120,
`duration.base` 250, `duration.slow` 420 and `spring.*`
([`tokens.json`](../../crates/ctdesign/tengen/tokens.json)); none is named for
a window.

| # | Element and trigger | Property | Duration | Curve | Delay | Interruptible | Source | Kit |
|---|---|---|---|---|---|---|---|---|
| 1 | Open: `orderFront` on a titled window, `animationBehavior` default (= `documentWindow`) | Scale 0.98 to 1 about the centre. Alpha stays 1 from the first frame | Last step at 165 to 170 ms (1800 pt window) | Spring omega0 25 to 29, zeta 0.77 to 0.82, overshoot 0.1 %, rms 0.02 | 8 to 20 ms after the call | No: `orderOut` at 40 ms snaps the scale to 1, then fades | Measured, 15 runs, 1 pixel run | AppKit; no token |
| 2 | Close: `orderOut` or `close()` on the same window | Alpha 1 to 0 and scale 1 to 0.98 | Alpha under 0.01 at 150 ms, 0 at about 230 ms; scale 1800 to 1764 pt in about 130 ms (t90 85 ms) | Alpha: critically damped spring omega0 44 (42.9 to 46.0), rms 0.004 to 0.015; scale follows the same curve | 7 to 14 ms | No: `orderFront` at 70 ms shows the window at once while the old image fades on | Measured, 12 runs | AppKit; no token |
| 3 | `animationBehavior = .documentWindow` | Same as rows 1 and 2 | Same | Same | Same | Same | Measured, 6 runs | AppKit |
| 4 | `animationBehavior = .utilityWindow`: open | None (1 sample) | 0 | none | none | n/a | Measured, 6 runs | AppKit |
| 5 | `.utilityWindow`: close | Alpha only, no scale | 0.97 to 0.02 in about 140 ms | Near linear with a slight ease-in: `cubic-bezier(0.5, 0.5, 0.9, 0.9)`, T 145 ms, rms 0.009 | 9 to 12 ms | Not measured | Measured, 6 runs | AppKit |
| 6 | `.alertPanel`: open | Scale 0.108 to 1.2 to 1 about the centre, alpha 0.18 to 1 | About 330 ms | Phase 1 (0 to 168 ms) ease-in `cubic-bezier(0.32, 0.10, 0.62, 0.32)`; phase 2 (168 to 330 ms) ease-out `cubic-bezier(0.25, 0.35, 0.65, 0.95)`, each rms under 0.01; alpha linear, T 328 ms, rms 0.004 | 8 to 10 ms | Not measured | Measured, 4 runs | AppKit |
| 7 | `.alertPanel`: close | None | 0 | none | none | n/a | Measured, 2 runs | AppKit |
| 8 | `.none`: open and close | None | 0 | none | none | n/a | Measured, 6 runs | AppKit |
| 9 | `NSPanel` with default behavior: HUD and utility style | Open and close: none | 0 | none | none | n/a | Measured, 2 runs each | AppKit |
| 10 | `NSPanel` titled, default behavior | Open: scale 0.98 to 1 as row 1. Close: none | Open about 80 ms (1 pt steps) | As row 1 (not fitted) | none | Not measured | Measured, 2 runs | AppKit |
| 11 | `NSApp.hide` and `unhide` | None: the window leaves and returns in one sample | 0 | none | none | n/a | Measured, 3 runs | AppKit |
| 12 | Minimize: `miniaturize` (default effect) | The window warps into its Dock tile; the bounding box widens to 2.17x, then converges to 56x47 | 498 to 499 ms first to last change; `willMiniaturize` to `didMiniaturize` 529 to 536 ms | Warp, not a scale; the bounds are not a curve. Width peaks at 270 ms | Width from 14 ms, position from 190 to 207 ms | Not measured | Measured, 2 runs | AppKit |
| 13 | Deminiaturize | Reverse warp from the Dock tile | 507 to 510 ms; `didDeminiaturize` 520 ms after the call | As row 12 | 13 to 33 ms | Not measured | Measured, 2 runs | AppKit |
| 14 | Zoom: `zoom(nil)`, green button, title-bar double click, `ToggleMaximize` | Frame to the visible frame (here `0,30 2560x1410`) and back | 339 to 350 ms for a 2000 pt move (the 0.35 s cap, row 16) | Sine: T 339 to 349 ms, rms 0.002 to 0.006; same both ways | 10 to 22 ms | No: synchronous, a second call waits for the first | Measured, 6 runs | AppKit |
| 15 | `setFrame(_:display:animate: true)` | Frame | `animationResizeTime`: 44 ms at 20 pt, 98 at 50, 167 at 100, 265 at 200, 350 from 326 pt | Sine, T within 6 ms of row 16 in 15 of 16 runs (one run stalled), rms 0.002 to 0.006 above 20 pt | 9 to 20 ms | No: it blocks the main thread | Measured, 16 runs | AppKit |
| 16 | `NSWindow.animationResizeTime(_:)` | The duration rule of rows 14 and 15 | `T = min(0.35, 0.24133 * ln(1 + d / 100))` s, `d = max(abs(dx), abs(dy), abs(dw), abs(dh))` in pt | n/a | n/a | n/a | Measured: 10 points and 18 combinations, fit residual 0.0000 | None |
| 17 | `setFrame(animate: false)` and a live resize step | None: one WindowServer frame, content laid out in the same frame | 0 | none | none | n/a | Measured, 1 run | AppKit |
| 18 | `window.animator().setFrame` in a default `NSAnimationContext` (`duration` 0.25, `timingFunction` nil) | Frame | t10 24, t50 70, t90 150, last step 220 ms (0.5 s context: 49, 143, 306, 450 ms) | Spring scaled by the duration: omega0 x T = 5.6, zeta 0.89 (omega0 21 to 24 at 0.25 s, 11.2 at 0.5 s), rms 0.005 | 9 to 12 ms | Not measured | Public default plus measured, 6 runs | AppKit; `duration.base` 250 matches the context |
| 19 | Full screen enter and exit: `toggleFullScreen`, green button | Window grows from its frame to the screen (700x450 to 2560x1440); a Space transition | `willEnter` to `didEnter` 538 to 546 ms (5 runs); exit 524 to 544 ms | Width: `cubic-bezier(0.24, 0.02, 0, 1)`, T 500 ms, rms 0.0009 (2 runs); exit `cubic-bezier(0.25, -0.03, 0, 1)`, T 506 ms, rms 0.002. Spring alternative omega0 25, zeta 1.4, rms 0.009 | 15 to 45 ms | No: a second toggle at +200 ms is ignored; the window stays in full screen | Measured, 6 runs, 3 pixel runs | AppKit; kit Plain windows use the same call |
| 20 | Full screen: title strip after enter | Strip waits at `y -32`, alpha 0 | 0 | none | none | n/a | Measured, 3 runs | AppKit |
| 21 | Full screen: strip reveal at the top edge (pointer at `y 2`) | Strip slides down with the menu bar | Dwell about 150 ms, slide about 140 ms; hide: about 70 ms, slide about 165 ms | Near linear in luma (rms 0.025); finer shape not resolved | about 150 ms in, 70 ms out | Not measured | Measured, 1 run each, strip luma | AppKit; see [full-screen title bars](fullscreen-titlebars.md) |
| 22 | Traffic lights: pointer enters the group | Glyphs appear on the three lights (luma of the close light) | 90 % in 40 ms, settled in 100 ms | Fast ease-out, exponential tau about 18 ms (spring fit rms 0.016) | none after the pointer arrives | Not measured | Measured, 1 run | AppKit |
| 23 | Traffic lights: pointer leaves | Glyphs fade | 150 to 170 ms | Spring omega0 70, zeta 1.1, rms 0.0065 | none | Not measured | Measured, 2 runs | AppKit |
| 24 | Traffic lights: press | The pressed light jumps to its pressed tone in the first frame, then relaxes | Relaxes in 134 ms | `cubic-bezier(0.21, 0.92, 0.17, 0.99)`, T 132 ms, rms 0.003 | 0 | Not measured | Measured, 1 run | AppKit |
| 25 | Traffic lights: release outside the button | Pressed tone relaxes | About 500 ms | `cubic-bezier(0.39, 1.37, 0.24, 0.80)`, T 493 ms, rms 0.004 | 8 ms | Not measured | Measured, 1 run | AppKit |
| 26 | Key state: window becomes inactive or active | Lights go colour to gray, shadow shrinks (luma 189 to 240 below the window), title bar fill unchanged (luma change 0.01) | One captured frame (5.5 to 11 ms), no fade | none | none | n/a | Measured, 3 runs, 6 transitions each (shadow on a white backdrop, 5 seen) | AppKit |
| 27 | Tabs: second tab added | Tab bar appears inside the same frame; window frame unchanged | One or two frames | none | none | n/a | Measured, 1 run | AppKit |
| 28 | Tabs: third tab added | Tab buttons resize (285 to 193 pt); the new button grows from 8 to 193 pt | Span 483 to 489 ms | Critically damped spring omega0 21.5, zeta 1.04, rms 0.0025 (3 buttons); the layer holds a `CASpringAnimation` with mass 1, stiffness 400 (omega0 = 20) | about 0 | Not measured | Measured, 1 run | Missing |
| 29 | Tabs: a tab closes | Remaining buttons widen (192 to 290 pt) | Span 504 ms | Critically damped spring omega0 20.0, zeta 1.00, rms 0.0004 | 5 ms | Not measured | Measured, 1 run | Missing |
| 30 | Tabs: select, last extra tab closes, `toggleTabBar` | Content or tab bar swaps | One or two frames | none | none | n/a | Measured, 1 run each | AppKit |
| 31 | Toolbar: `toggleToolbarShown` hide and show | Toolbar row collapses, content moves | 122 ms hide, 123 ms show (12 to 15 frames) | Not fitted (luma) | 17 to 23 ms | Not measured | Measured, 1 run each | Missing |
| 32 | Toolbar: `insertItem`, `removeItem` | Item appears or disappears in place; no slide | One frame | none | none | n/a | Measured, 1 run each | Missing |
| 33 | Toolbar: window narrows so an item no longer fits | Item opacity 1 to 0 in place; positions do not move | 200 ms | Spring omega0 28, zeta 0.89, rms 0.004 (bezier `cubic-bezier(0.23, 0.09, 0.24, 1.01)`, T 199 ms) | 23 ms | Not measured | Measured, 4 items, 1 run | Missing |
| 34 | Toolbar: window widens again | Item is back at alpha 1 in the first sample | One frame | none | none | n/a | Measured, 1 run | Missing |
| 35 | Toolbar style `unified` to `unifiedCompact` and back | Bar height and items jump | One frame | none | none | n/a | Measured, 1 run each | AppKit |
| 36 | Title and subtitle change | Text swaps; no crossfade, no `CAAnimation` of the text | One frame | none | none | n/a | Measured, 3 runs | AppKit |
| 37 | Toolbar customization palette opens and closes | Sheet slides over the window | About 220 ms in, 260 ms out | Not fitted | 100 ms in | Not measured | Measured, 1 run (presentation family) | n/a |
| 38 | Sheet `beginSheet`, `endSheet` | The parent frame never changes; the sheet window moves 32 pt | About 230 ms each way | Not fitted | 25 to 30 ms | Not measured | Measured, 4 runs | n/a |
| 39 | Tiling through Window > Fill and Window > Move & Resize > Left | Frame to the tile | t10 30, t50 60, t90 140, t99 240 ms (both) | Overdamped, dominant rate 19.2 per s (tau 52 ms): spring omega0 45, zeta 1.38, rms 0.011 (Left); omega0 151, zeta 4.0, rms 0.016 (Fill). Not the sine of row 14 | 3 ms | Not measured | Measured, 2 runs | AppKit; kit uses the same menu |
| 40 | Reduce Motion for every row above | Not changed on the host | Not measured | Not measured | Not measured | Not measured | Not measured | None |

Row 3 equals rows 1 and 2 because a titled `NSWindow` resolves `default` to
`documentWindow`. Rows 12 and 13 were seen as the bounds of the warp; the
genie shape needs pixels of the Dock tile and was not captured.

**Re-read 2026-11-26.** The scale of row 1 was not seen: the window is at its
final size in its first frame, and the cause is unknown. The close of row 2
fits a spring omega0 55 to 68, zeta 1.2 to 1.4 in that pass
([2026-11-26 measurements, section 3](macos-measurements.md#3-animations)).

### Windows: Surprises

- Open does not fade. It is a 2 % scale spring with an alpha of 1 from the
  first frame; close is the fade (alpha 1 to 0 over 230 ms).
- Key state is instant: lights, shadow and title bar change inside one
  captured frame. There is no fade to copy.
- `animationResizeTime` is a logarithm of the largest edge delta, capped at
  0.35 s. Zoom and animated `setFrame` use it with a sine curve; tiling uses
  a 240 ms overdamped curve instead.

### Windows: Not measured

- Reduce Motion: the host setting stays off and was never changed.
- The genie shape and the `scale` minimize effect (`mineffect` stays default).
- Drag-to-edge snap, the green-button hover menu and Option-drag tiling:
  only the Window menu route was driven.
- Live resize by dragging an edge, window move by dragging, title-bar drag.
- Tab merge (`mergeAllWindows`), tab drag out and reorder, tab bar toggle
  effect on content height.
- `NSPanel.hidesOnDeactivate` fade (the app cannot be deactivated from the
  probe without the shell).
- The overflow chevron and its menu, and the customization palette contents.
- Interruption of close, minimize, tiling and the toolbar fades.

## Controls

**Snapshot:** macOS 27.2.1 (26B131), Apple-silicon Mac, 2560x1440 display at 1x
and 180 Hz, Light appearance, 2026-11-25. System Reduce Motion is off; it was
never changed (see [Reduce Motion](#27-reduce-motion)).

### Controls: Method

One Swift process builds a borderless 320x120 pt window and, per case, places one
control (AppKit, or SwiftUI in `NSHostingView`). A step changes one state. The
probe then reads three things:

- **Pixels.** `CGWindowListCreateImage` of the window on every display-link tick.
  The link ticks at 180 Hz (5.6 ms). The progress `p` of a frame is its projection
  on the difference between the frame before the step and the last frame of the
  step; `t10`, `t50`, `t90` are the first times `p` reaches 0.1, 0.5 and 0.9,
  and `settle` is the last time `p` is farther than 0.01 from 1. A delay of
  6 ms or less is the capture latency: **instant** below means the change fits
  between two captures.
- **Layers.** The presentation layer of every layer under the control, to get
  one clean value (a knob position) instead of a blend.
- **Core Animation.** `CALayer add:forKey:` is hooked to read every
  `CAAnimation`. Almost no control uses one: AppKit steps its own values, so the
  pixels are the source for nearly every row.

Input is real: `CGEvent` mouse and key events posted from the shell into the
probe window (hover, press, drag, type), the window made key, another window
ordered front for "key window inactive". A case is repeated when the window
lost key status or the pointer was moved by another process.

**Limits.**

- Pointer events have 6 to 12 ms of latency; a press that reads "first 40 ms"
  is the control, not the event.
- A blend `p` mixes every moving part (knob, track, shadow). Fits of `p`
  are poor for multi-part motions (glass buttons); then only `t10`/`t50`/`t90`/`settle`
  are given. A fit is a delay plus a damped spring (`ω0`, `ζ`) or a delay plus a
  duration and a cubic Bézier; the one with the smaller rmse is shown.
- A click is a press at 0 ms and a release 60 to 80 ms later; rows say which.
- The window is 1x and not on a scrolling backdrop. Dark appearance, Increase
  Contrast and a second refresh rate were not measured.
- Reduce Motion is set per process by the launch argument `-reduceMotion 1`
  (`NSWorkspace.accessibilityDisplayShouldReduceMotion` reads `true`); the
  system setting is untouched. The argument was applied to a subset only.

### Controls: Animated

`RM` is the behaviour with `-reduceMotion 1`; "same" means unchanged. Kit status
is checked against `crates/bk` and `crates/ctdesign`.

| Element | Trigger | Property | Duration and curve | Delay | Interruptible | RM | Source | Kit |
|---|---|---|---|---|---|---|---|---|
| **Switch** (`NSSwitch`, SwiftUI `.switch`; the same control) | Value changes: click release, `animator()`, SwiftUI binding with or without `withAnimation` | Knob x (travels 18 pt: 19.9 to 1.9), track color, knob shadow | Knob: spring fit `ω0` 15.0, `ζ` 0.75 (rmse 0.010), 2.6 % overshoot; layer t10 58, t50 125, t90 214, settle 303 ms. Pixels, AppKit click release: t50 158, settle 252; SwiftUI on: t50 137, settle 415; off: t50 98, settle 304 | 26 to 42 ms | Yes: two clicks 80, 150 and 300 ms apart reverse from the shown value with no jump (peak change 12.6, 18.0, 22.6 of 22.5) | Same | measured, 3 runs | `SWITCH.transition_ms` 419, bounce `SWITCH.transition_bounce` 0.25 (`ω0` 15.0, `ζ` 0.75); the track fades on the same spring, also when a drag passes the middle (2026-12-28, macOS 27.3: t10 45 to 53, t50 117 to 125, t90 204 to 217, settle 245 to 257 ms); both kept under Reduce Motion; matches |
| Switch press | Mouse down, mouse up | Knob grows and turns to glass: the opacity of the glass follows the width | Layers, macOS 27.3, SDK 27.3, 2026-12-28: 32 × 20 to 50 × 31 (1.56; 21 to 33, 26 to 40, 38 to 58 and 47 to 73 wide at the other sizes), Bézier (0.41, 0.02, 0.59, 1.01) over 197 ms, no overshoot, t10 81, t50 137, t90 198, settle 221 ms. Release after a click: spring `ω0` 15.9, `ζ` 0.81, t50 117, t90 204, settle 245 ms; release after a drag that already changed the value: the press curve | 36 to 42 ms | Yes, from the shown size | Gone: no lift, the knob stays white | measured | `SwitchStyle::press_animation`: `SWITCH.press_curve` over `SWITCH.press_ms` 197, scale `SWITCH.knob_pressed_scale` 1.56; the release runs on `SwitchStyle::animation`, also after a drag; no lift under Reduce Motion; matches |
| **Glass button** release (`.glass` bezel or `buttonStyle(.glass)`) | Mouse up after a press | Glass lift, shadow | t10 8 to 35, t50 68 to 74, t90 146 to 147, settle 369 to 370 ms; no single-curve fit (rmse 0.025) | 8 to 29 ms | Not measured | Gone: settle 6 to 17 ms | measured, 3 runs | Native glass: the kit hosts an interactive `NSGlassEffectView` (macOS 27) and adds nothing; macOS plays the lift. Without it (before macOS 26, Reduce Transparency) the fill changes only |
| Glass button, accent tint (AppKit `bezelColor`) release | Mouse up | Same | t50 72, t90 106, settle 122 ms; Bézier fit (0.69, 0.57, 0.43, 0.79) over 107 ms (rmse 0.013) | 22 ms | Not measured | Gone | measured | Native glass: the kit hosts an interactive `NSGlassEffectView` (macOS 27) and adds nothing; macOS plays the lift. Without it (before macOS 26, Reduce Transparency) the fill changes only |
| **Prominent glass** (`.glassProminent`) press | Mouse down | Glass squash | t10 15, t50 37 to 40, t90 78 to 81, settle 226 to 229 ms | 10 ms | Not measured | Gone | measured, 2 runs | Native glass: the kit hosts an interactive `NSGlassEffectView` (macOS 27) and adds nothing; macOS plays the lift. Without it (before macOS 26, Reduce Transparency) the fill changes only |
| Prominent glass release | Mouse up | Same | t10 23, t50 62, t90 95, settle 140 ms | 10 ms | Not measured | Gone | measured, 2 runs | Native glass: the kit hosts an interactive `NSGlassEffectView` (macOS 27) and adds nothing; macOS plays the lift. Without it (before macOS 26, Reduce Transparency) the fill changes only |
| **Slider** thumb press and release (`NSSlider`, SwiftUI `Slider`) | Mouse down, mouse up on the thumb | Thumb grows, then shrinks | 20 × 16 to 25 × 20 and back at a constant speed over 96 ms (macOS 27.3, SDK 27.3, 2026-12-28): press t50 77, t90 116; release t50 72, t90 109 | about 20 ms | Continues from the size it shows | No growth | measured | `SliderStyle::press_animation`: `Custom` with `slider_press` over `SLIDER.press_ms` 96 ms, scale `SLIDER.knob_pressed_scale` 1.25; the delay is not copied |
| Slider click on the track | Click away from the thumb | Thumb and fill move to the click | t10 45 to 53, t50 100 to 109, t90 205 to 212, settle 333 to 345 ms; spring fit `ω0` 21.2, `ζ` 1 (rmse 0.009; macOS 27.3, SDK 27.3, 2026-12-28) | 5 to 23 ms | Turns back without a jump | The same | measured, 2 runs | `SliderStyle::animation`: `Spring` of `SLIDER.click_ms` 296 ms, bounce `SLIDER.click_bounce` 0; a drag is 1:1; jumps under Reduce Motion ([chapter 14](../barrierkit/14-animations.md#reduced-motion)) |
| Slider thumb stretch on that click | The same click, released | Thumb scaled 1 + s along the track and 1 − s across | s peaks at 5.6 % about 108 ms into a 151 pt travel, is gone by 290 ms and undershoots 0.6 %; up to 7.9 % when a second click turns it back (macOS 27.3, SDK 27.3, 2026-12-28). With the button held, AppKit's tracking loop freezes it and lets it drop to 0.86 on arrival: not copied | none | Stays positive | None | measured, 2 runs | `SLIDER.knob_stretch` 0.0012 per point of lead over a spring of `SLIDER.knob_stretch_ms` 598 ms, bounce 0.3 (rmse 0.0023), at most `SLIDER.knob_stretch_max` 9 % |
| Slider value set in code | `doubleValue =` (AppKit), binding change (SwiftUI) | Thumb, fill | Instant (see [No animation](#controls-no-animation)). Only an explicit animation animates it: `NSAnimationContext` 0.25 s with `animator()`: settle 242 ms, Bézier (0.15, 0.22, 1, 0.91) over 241 ms (rmse 0.011); SwiftUI `withAnimation {}`: the default animation below | 5 to 34 ms | Not measured | Not measured | measured | instant: the kit animates only inside `with_animation`; key presses are not measured and stay instant; matches |
| **Progress bar**, determinate (`NSProgressIndicator`, SwiftUI `ProgressView(value:)`) | The value changes, with or without `withAnimation` | Fill width | t10 113, t50 253 to 292, t90 392 to 431, settle 453 to 498 ms; Bézier fit (0.51, 0.29, 0.56, 0.91) over 428 ms (SwiftUI, rmse 0.005), (0.57, 0.47, 0.45, 1.00) over 489 ms and (0.48, 0.25, 0.48, 0.74) over 406 ms (AppKit, rmse 0.005 to 0.008) | 45 to 90 ms | Not measured | Same; read from the layers with `-reduceMotion 1` (2026-12-28, macOS 27.3): `overallDeterminateAnimation`, 0.5 s on (0.42, 0, 0.58, 1), in both | measured, 5 runs | `PROGRESS.fill_ms` 500 ms along `PROGRESS.fill_curve` (0.42, 0, 0.58, 1), as filmed on macOS 27.3 (2026-12-28), on every value change and ignoring `with_animation`. A value that arrives half way waits for the running one to end and then takes its own 500 ms, as macOS does; the delay is not copied. The same under Reduce Motion |
| **Progress bar**, indeterminate | The view is shown and animating | A blue segment about 40 % of the width crosses left to right and then right to left (read from AppKit's own animation, macOS 27.3, 2026-12-28) | Loop: 1900 ms, 950 ms each way: 830 ms on (0.42, 0, 0.58, 1) and 120 ms at rest | none | n/a | The same animation with `-reduceMotion 1`, also in SwiftUI's `ProgressView()` (SDK 27.3, 2026-12-28) | measured | The same, also under Reduce Motion, from the keys of AppKit's animation (`PROGRESS.indeterminate_*`): over each 830 ms the left end goes from −0.24 W + h/2 to W − h/2, the segment grows from 0.4 W to W in the first 20 % and shrinks in the last 10 %, its height drops to 70 % and recovers by 58 %, and its tail fades out and in; the way back is the mirror image |
| **Spinner** (`NSProgressIndicator` spinning, SwiftUI `.circular` indeterminate) | The view is shown and animating | Sprite frame | `CAKeyframeAnimation` on `contentsRect`, 0.8 s, 24 stepped keyframes (33.3 ms each, read from the hook); the pixels repeat every 800 ms | none | n/a | The same animation with `-reduceMotion 1`, also in SwiftUI's `ProgressView()` (SDK 27.3, 2026-12-28) | measured (read) | The same, also under Reduce Motion: `PROGRESS.spinner_ms` 800 ms, 8 spokes, `spinner_frames` 24: the fade moves one third of a spoke per step, and a late step does not delay the next ones |
| Level indicator | `animator().doubleValue` | Fill | t50 91, t90 214, settle 208 ms (fit poor, rmse 0.04) | 12 ms | Not measured | Not measured | measured | `LevelSlider` is a slider, not a level indicator, and follows the slider rows; the capacity indicators set the value instantly, as does `NSLevelIndicator` without `animator()`; not applied |
| **Outline view** row expand (`NSOutlineView`) | `animator().expandItem`, click on the triangle | Rows slide in (`NSTableRowsClipView.bounds` is animated), the triangle turns | `animator()` t10 52, t50 102, t90 230, settle 242 ms; a click: settle 270 to 287 | 12 ms | Not measured | Same (settle 242) | measured, 2 runs | `OutlineView`: expansion `ease_out_appkit` 200 ms, collapse and chevron instant; matches |
| **SwiftUI default animation** (`withAnimation {}`) | Any change inside `withAnimation` with no argument: a view appearing or leaving, text swap, a slider value | Opacity, content, fill | Critically damped spring fit `ω0` 13.5 to 16, `ζ` 1.05 to 1.20 (rmse 0.008 to 0.011): t10 47, t50 136 to 145, t90 314 to 324, settle 509 to 514 ms. Apple documents `spring(duration: 0.5, bounce: 0)` (`ω0` 12.57, settle 528 ms); the fit agrees within 10 to 25 % of `ω0` | 7 to 23 ms | Yes, SwiftUI retargets (not re-measured here) | Not applied: Reduce Motion does not shorten it (settle 509 ms) | measured, 6 runs; doc | `Spring` and `with_animation` ([animations](../barrierkit/14-animations.md#spring)); the kit's `SPRING_*_MS` differ |
| **`DisclosureGroup`** | Expanded state set inside `withAnimation` | Chevron turns 90 degrees, content appears or leaves | Same curve as the default animation: t50 145 to 153, t90 318 to 320, settle 546 to 548 ms (the content size drives the pixels) | 25 to 28 ms | Not measured | Not applied (settle 546 ms) | measured | `DisclosureGroup`: content and chevron on `Animation::default()`; macOS 27.3 settles in 549 to 553 ms (2026-12-28) |
| **SF Symbol swap** (`Image(systemName:)` changes) | Inside `withAnimation {}` | Cross-fade of the two glyphs | t10 46, t50 140, t90 252, settle 290 ms | 18 ms | Not measured | Not measured | measured | `Image::system` crossfades inside `with_animation`, instant outside. On macOS 27.3 (2026-12-28, `circle` to `minus` at 28 pt, 3 runs) `default` gives t10 54 to 62, t50 148 to 150, t90 261, end 302 to 310 ms, where the spring itself is at 0.88; it fits a spring of 1.3 times the duration aimed 1.3 times as far and cut at the target (`SPRING_CROSSFADE_REACH`). Springs of 0.25 and 0.35 s end at 144 and 196 ms; `linear` keeps its own time. A `Text` follows the whole spring |
| Symbol `.contentTransition(.symbolEffect(.replace))` | The symbol name changes, no `withAnimation` | Replace effect | t10 28, t50 46 to 50, t90 69 to 73, settle 74 to 78 ms (7 intermediate frames) | 10 to 19 ms | Not measured | Not measured | measured, 2 runs | Not built: per-layer glyph rendering and blur (a 78 ms blur and scale of the glyph layers); not faked |
| Symbol with `variableValue` | The value changes, with or without `withAnimation` | Number of filled waves | t10 63 to 69, t50 163 to 169, t90 269 to 275, settle 302 to 342 ms | 18 to 36 ms | Not measured | Not measured | measured, 2 runs | Not built: per-layer glyph rendering and blur (one SVG per symbol has no waves) |
| Symbol `.symbolEffect(.bounce, value:)` | The value changes | Scale and offset, then back | A transient: the change from rest peaks about 219 ms after the trigger and ends at rest | n/a | Not measured | Not measured | measured, 2 runs | Not built: per-layer glyph rendering and blur (the glyph's layers cannot be scaled and offset apart) |
| Symbol `.symbolEffect(.pulse, isActive:)` | `isActive` true | Opacity loop | Period 2000 ms | n/a | n/a | Not measured | measured | Not built: nothing in the kit loops a symbol; a 2000 ms opacity loop would be the whole effect |
| **Gauge**, circular (`.accessoryCircular`) | The value changes inside `withAnimation` | Arc | t10 30, t50 64, t90 475, settle 598 ms; no single-curve fit | 24 ms | Not measured | Not measured | measured | `GaugeStyle::animation` is `None`: the marker of the open ring follows a new value only inside `with_animation`, with the app's animation (approximation: the measured curve has no single-curve fit) |
| **Text caret** (`NSTextInsertionIndicator`, read from the hook) | A text field has the focus | Opacity loop | `CAAnimationGroup` 1.0 s: opacity 0 to 1 in 5 steps over 0.65 s, then 1 to 0 in 5 steps over 0.35 s; the kit does the same since 2026-12-28 ([steps](macos-control-metrics.md#text-caret)) | none | n/a | Not measured | measured (read) | not checked |
| **Focus ring** (`NSTextField`, SwiftUI `TextField`) | Focus by a click | Ring opacity and size | A click: t10 125 to 156, t50 223 to 231, t90 296 to 303, settle 290 to 297 ms (the caret is masked out; one run each). SwiftUI `@FocusState` set in code: the ring is there within 35 ms, no fade (strip, one run). AppKit `makeFirstResponder`: the ring shows at 40 ms, drops out at about 200 ms, then a larger soft ring contracts to the tight ring from 260 to 460 ms; not reproduced in SwiftUI and not explained. A click on macOS 27.3: the same fade in both fields, [frame by frame](macos-focus-ring.md#1-measured-values); `makeFirstResponder` on macOS 27.3 (2026-12-28): the same fade, 82 to 282 ms. `@FocusState` was not repeated on 27.3 | 35 to 90 ms | Not measured | The same fade with `-reduceMotion 1` (2026-12-28, macOS 27.3) | measured, one run each | `FOCUS_RING.appear_ms`, however the focus arrives and under Reduce Motion too; matches |

### Controls: No animation

Each of these changed between two captures (about 6 to 17 ms, the latency of the
probe); no intermediate frame was seen. They are findings: the kit must not add a
transition.

| Element | Trigger | Finding | Kit |
|---|---|---|---|
| Bordered, prominent, borderless, plain, link, toolbar, accessory-bar, circular, help, badge buttons (AppKit and SwiftUI) | Enabled to disabled and back | Instant fill and text change | Matches |
| The same buttons | Mouse down and up | Instant tint; no scale (`NSButton` has none) | `BUTTON.pressed_scale` 1, matches |
| The same buttons | Pointer enters and leaves | No visible change: standard push, bordered, borderless, link and SwiftUI buttons have no hover state. Only the glass buttons and `showsBorderOnlyWhileMouseInside` change, in one frame | Matches |
| Default button (`keyEquivalent` return, `.keyboardShortcut(.defaultAction)`) | 3 s idle | No pulse: the pixels did not change at all | Matches |
| All controls above | The window loses or regains key | Tint changes in one frame; no cross-fade (checked on buttons, default button, switch, segmented, slider, stepper, radio, checkbox, prominent and glass) | Matches |
| Checkbox and radio (`NSButton`, SwiftUI `.checkbox`, radio group) | Click, state set in code, mixed state | Mouse down tints, mouse up draws the mark in one frame; no check drawing animation | Matches |
| Toggle button style, push-on-push-off | Click | Instant | Matches |
| **Segmented control** (`NSSegmentedControl` automatic, capsule, rounded; SwiftUI `.segmented`) | Click a segment, set in code, with or without `withAnimation` | The selection jumps to the new segment in one frame: no slide. The pressed segment tints at mouse down | Matches |
| Stepper, `Menu`, pop-up and pull-down button, `ControlGroup`, `ColorPicker`, `DatePicker` field | Disable, enable, press, hover, arrow key | Instant | Matches |
| `NSOutlineView` | Programmatic expand and collapse; `animator()` collapse; a click on the triangle to collapse | Corrected on macOS 27.3 (2026-12-28): a collapse animates too, 188 ms, also with the triangle | Matches since 2026-12-28 |
| Slider, progress (circular determinate), level indicator, switch | Value set in code (slider, level, circular progress) | Instant; `NSSwitch` too with `state =`, in one frame in a visible window (2026-12-28, macOS 27.3), while a SwiftUI binding animates it (see above) | Slider and level: matches |
| `Gauge` (linear capacity) | Value change, even inside `withAnimation` | Instant | Matches (`Gauge::capacity(true)` and `ProgressRing` never animate) |
| SwiftUI view appearing or text swapping | Change with no `withAnimation` | Instant | Matches |
| Symbol swap | Change with no `withAnimation` | Instant | Matches |
| Text field | Typing, deleting, placeholder | No fade of the placeholder seen; the clear button of a search field was behind the mask and is not measured | n/a |
| Text field focus lost | Blur, in code | The ring vanishes in one frame | Matches |
| `DisclosureGroup`, `NSButton` disclosure triangle | State set in code (no animation) | Instant. The triangle button turns instantly on mouse up (one frame) | Matches |

### Controls: What the table says

1. **Controls are not animated by default.** Most state changes are one frame. The
   kit's press, hover, disabled and inactive handling already matches.
2. **Five things animate, and the kit has only some of them.** The switch (about 300
   ms, spring-like, with a lift), the glass button release (about 370 ms),
   the slider thumb, the determinate progress bar (about 450 ms) and the
   expanding outline row.
3. **The kit's switch is too fast and too stiff.** 120 ms with no overshoot
   against 300 ms with 2.6 % overshoot. The progress loops differ too: 1900 ms
   for the bar and 800 ms for the spinner, against 1200 and 1000.
4. **Reduce Motion is not uniform.** Glass press and release animations stop.
   The switch, the progress bar, the outline expansion and everything
   SwiftUI drives with `withAnimation` do not. The kit maps Reduce Motion to 0 ms
   for everything but the switch, the fades, the indeterminate bar and the spinner,
   which is stricter than AppKit and SwiftUI.
5. **The default SwiftUI animation is a critically damped spring of about 0.5 s.**
   It is what a bare `withAnimation {}` does to a symbol, a text, a slider fill
   and a disclosure group.

### Controls: Not measured

- Increase Contrast, Dark appearance, other refresh rates.
- Reduce Motion for the slider, symbol
  effects and the gauge (the launch argument was applied to the buttons, switch,
  progress bar, outline, disclosure, segmented, view and text swaps only).
- Click on the SwiftUI `DisclosureGroup` (the click on its label did not toggle
  in the probe) and the chevron turn alone.
- Search field: expansion (needs a toolbar), the clear button fade (hidden by the
  mask), `SecureField` beyond the text-field cases.
- `NSColorWell`, `NSDatePicker` calendar and clock, `NSPathControl`, toolbar item
  states and `ControlGroup` in a toolbar, stepper hold-to-repeat.
- Velocity carry-over when a spring is interrupted (the switch shows no jump; the
  slope was not fitted).
- Whether `Animation.default` is exactly `spring(duration: 0.5)`: the SDK interface
  documents the spring defaults but not `default`.
- Tooltips (another family).

## Containers and navigation

### Containers: Method and limits

Snapshot: macOS 27.2.1, Apple-silicon Mac, 2560x1440 at 1x, probe windows
forced Aqua, Reduce Motion off (`NSWorkspace.accessibilityDisplayShouldReduceMotion`
reads false), 2026-11-25. One run per row unless a range is shown.

- **Sampling.** A 2 ms timer on the main run loop reads the model frame and
  the `presentationLayer` of the views (and, for SwiftUI content, of every
  layer under the hosting view: opacity, x, y, width). No video. The state
  change is made by the probe, so no pointer is involved, except for the drag
  rows, where `NSEvent`s posted into the probe window drive the divider.
- **Hook.** `CALayer.add(_:forKey:)` is swizzled and logs every `CAAnimation`.
  Most container motion does **not** go through it: `NSSplitView`, the
  `NSScroller` fade and the SwiftUI springs change the model value each
  display refresh, so the curve is read from the samples.
- **Words.** `t10`, `t50`, `t90` are the times after the trigger at which the
  travel reaches 10, 50 and 90 %; `settle` is the last time it is 1 % away
  from the end. A **fit** is a curve fitted to the samples, searched over a
  delay and a duration; it describes the motion, it is not Apple's parameter.
  `ease-in-out` is the Bézier (0.42, 0, 0.58, 1), `ease-out` is (0, 0, 0.58,
  1), `CA default` is (0.25, 0.1, 0.25, 1). Springs are critically damped
  (`ζ` = 1) and given by `ω0` in rad/s; SwiftUI `Spring(duration:, bounce: 0)`
  has `duration = 2π / ω0`.
- **Delay.** Every fit has a delay of 0 to 12 ms: one display frame between
  the call and the first changed frame. It is not part of the curve.
- **Not tested.** Interruption (retargeting in flight) was not tried on any
  row. Reduce Motion was only read, never changed: its effect on every row is
  unmeasured.
- **Selection colours** were read with `cacheDisplay`, which draws the model
  state, so a Core Animation fade of a highlight would not show; the hook saw
  no animation on those rows.
- **Screen.** The probe windows were on screen while the probe ran, under the
  shared lock `/tmp/barrierkit-screen.lock`. No capture and no recording.
- **Earlier notes.** The memory note on tab view, scroller and table probes
  holds layouts only, no motion; nothing was reused from it.

### Containers: Motion table

Widths are points. "Rows below" means the views under the changed row.

#### Split views, sidebar, inspector

| Element and trigger | Animated | Duration and curve | Source | Kit status |
|---|---|---|---|---|
| SwiftUI `NavigationSplitView` sidebar hide and show, binding changed inside `withAnimation` | Width of the sidebar pane 220 to 0 and back (the pane keeps its place, the glass shrinks) | `ease-in-out` over 248 ms, delay 10 ms; t10 66, t50 133, t90 205, settle 241 ms; rmse 0.004 (2 runs, 0.004 to 0.005) | measured | `split_view.rs` `animation`: `DURATION_BASE` 250, `ease_in_ease_out`: matches |
| The same, binding changed **without** `withAnimation` | Same property | None: hidden in one frame | measured | `SplitViewStyle::animation` is the default of `with_animation` only: the sidebar is instant unless the toggle (`SidebarControl::toggle`) or `with_animation` asks: matches |
| The toolbar toggle, `toggleSidebar:` sent through the responder chain to a SwiftUI split | Same | Same curve, settle 235 to 241 ms (2 runs) | measured | matches |
| AppKit `NSSplitViewController.toggleSidebar(_:)`, `splitViewItem.animator().isCollapsed` | Width of the sidebar 300 to 0 and back; the content item grows by the same amount on the same curve | `ease-in-out` over 248 ms; t50 128, t90 200, settle 238 ms; rmse 0.007 (4 runs) | measured | matches |
| AppKit `splitViewItem.isCollapsed = true` (no animator) | Same | None, one frame | measured | n/a |
| The same with `NSAnimationContext.runAnimationGroup { duration = 0.5 }` | Same | Still 248 ms: the split view item ignores the context duration | measured | A kit duration token is the only knob |
| `NSAnimationContext.current.duration` | n/a | 0.25 s (read) | doc and read | `duration.base` 250 |
| AppKit `splitView.setPosition(_:ofDividerAt:)`, with and without `animator()` | Divider position | None, one frame in both | measured | The kit's key resize (← and →) is one frame: matches |
| AppKit live drag of the divider (posted events, 400 ms drag) | Width of the sidebar | Follows the pointer 1:1, within one 8 ms event (width 300 to 379 for pointer 303 to 380); no smoothing | measured | `resize_animation` removed; the width follows the pointer 1:1 in `SplitView`: matches (not run against a native pair) |
| Drag past the maximum (pointer 700, maximum 400) | Width | Clamps at 400 in the frame the pointer passes it; no animation | measured | `resize_to` clamps to `sidebar_range`: matches (not run against a native pair) |
| Drag below the minimum (minimum 160, pointer 300 to 40 in 400 ms) | Width | Holds 160 until the pointer is at about 76 to 71, then goes to 0 in one frame (no animation, the content takes the space in that frame) | measured | hides in one frame below half the minimum and shows again above it: matches (threshold is half, not 71 to 76 of 160; not run against a native pair) |
| Double-click on the divider of an expanded sidebar (events posted) | Width | 300 to 160, the minimum, in one frame | measured (1 run) | `ColumnGrip` double click sets the minimum in one frame: matches |
| SwiftUI `.inspector(isPresented:)` show and hide | Width of the inspector pane 0 to 260 and back | `ease-in-out` over 248 ms, settle 233 to 245 ms; rmse 0.004 to 0.007 (4 runs). **It animates with and without `withAnimation`** | measured | `animation` of the split view: matches the curve; the inspector always animates: matches |
| AppKit inspector item, `animator().isCollapsed` | Width 0 to 300 and back | Same curve, settle 238 to 240 ms | measured | matches |
| AppKit inspector item, `isCollapsed` (no animator) | Width | None | measured | n/a |

#### Rows, selection, outline

| Element and trigger | Animated | Duration and curve | Source | Kit status |
|---|---|---|---|---|
| `NSTableView.insertRows` and `removeRows`, options `.effectFade`, `.effectGap`, `.slideDown`, `.slideUp` | `position` of the rows below by one row (24 pt); `.effectFade` also fades the new row 0 to 1 (remove: 1 to 0) | `ease-out` over 200 ms, delay 4 to 10 ms; t10 19, t50 75, t90 153, settle 189 to 194 ms; rmse 0.005 to 0.008 (8 runs). The four options move the rows alike | measured | differs: `Table` follows SwiftUI's list (next rows); ease-out 200 ms only through `TableStyle.animation` |
| `NSTableView` insert or remove with no options (`[]`) | Rows below | None, one frame | measured | n/a |
| `NSTableView.moveRow(at: 2, to: 6)` | Rows between | `ease-out`, 400 ms for a move of 4 rows (t50 143, t90 305, settle 375 ms; rmse 0.002). The duration for other distances was not measured | measured (1 run) | differs: a moved row slides (FLIP) along SwiftUI's 248 ms CA default |
| `NSTableView.reloadData()` | Rows | No row moves; a cross-fade `CATransition` is added to the table layer (its duration reads 0 in the hook) | measured | n/a |
| SwiftUI `List` insert, remove, move inside `withAnimation` | `position` of the rows below | `CA default` over 248 ms, delay 6 to 10 ms; t50 80 to 85, t90 163 to 165, settle 221 to 227 ms; rmse 0.005 to 0.008 (3 runs). `.smooth` and `.easeInOut` give the same curve: the list ignores the SwiftUI curve | measured | matches: `List` and `Table` rows, `ease_default` over `DURATION_LIST_ROW_MS` 248, keyed by the row strings. Films of macOS 27.3 (2026-12-28): every row stays whole while it moves; the views keep their old stacking, so a row that goes down passes under the others and one that goes up over them, also when the move turns back midway; inserted rows, one or two, slide out from under the row before as one block with the opacity of their progress, and removed rows the reverse |
| The same without `withAnimation` | Rows | None, one frame | measured | n/a |
| SwiftUI `List(children:)` (outline), click on the disclosure triangle (event posted) | Rows below the group | `CA default` over 248 ms; t50 80 to 87, settle 222 to 229 ms; rmse 0.0045. Collapse keeps the child rows mounted until about 250 ms | measured | `DisclosureGroup` (the kit's tree of them): `ease_default`, `DURATION_DISCLOSURE_MS` 248, both ways, child rows mounted until the end; matches |
| SwiftUI `DisclosureGroup` in a `List`: binding in `withAnimation`; click | Rows below | `CA default`, 248 ms (rmse 0.005); same for expand and collapse | measured | `DisclosureGroup`: matches (`DisclosureGroupStyle::animation`); the chevron flips in one frame, as on macOS 27.3 (2026-12-28) |
| The same, binding without `withAnimation` | Rows | None | measured | n/a |
| SwiftUI `Section(isExpanded:)` in a sidebar `List`, `withAnimation` | Rows below | `CA default`, 248 ms (rmse 0.004); without `withAnimation`, one frame | measured | `SidebarSection`: Finder's 200 ms, not SwiftUI's 248 |
| `NSOutlineView.animator().expandItem` and `collapseItem` (also `expandChildren: true`) | Rows below | `ease-out` over 200 ms, delay 8 to 12 ms; t50 78 to 83, t90 158 to 164, settle 191 to 196 ms; rmse 0.007 (4 runs). The scroll clip bounds animate on the same curve | measured | `OutlineView`: matches both ways, `ease_out_appkit` (CA `easeOut`, matches t50 and t90) over `DURATION_OUTLINE_EXPAND_MS` 200 by a drawer of the folder's rows; a press midway turns them from where they are, another 200 ms, as macOS 27.3. The scroll clip is not animated; the delay of 8 to 12 ms is not copied |
| `NSOutlineView.expandItem` (no animator) | Rows | None | measured | n/a: the kit animates a press on the chevron, as a click does |
| Selection of a row: `NSTableView` styles inset, source list, plain; SwiftUI sidebar `List` | Highlight | None: the highlight changes in one sample; no `CAAnimation` is added | measured | not checked |
| The window loses and regains the key state (inactive tint) | Highlight colour | None seen (one step; see the limit on `cacheDisplay`); no animation on SwiftUI layers either | measured | not checked |
| Pointer moving over rows of a SwiftUI `List` (events posted) | Row | No layer changes in 1 s: a plain `List` has no hover effect | measured (1 run) | not checked |
| Table header click (sort indicator) | Indicator | One step; no `CAAnimation` | measured | not checked |
| Table column reorder by dragging a header | Header cells | `CABasicAnimation` on `position` and `bounds` of the other header cells (CA default function) and an opacity 0.6 on the dragged cell; the duration was not read | measured (hook only, 1 run) | missing |

#### Tabs, navigation, scrolling, toolbar

| Element and trigger | Animated | Duration and curve | Source | Kit status |
|---|---|---|---|---|
| SwiftUI `TabView(selection:)`, tab changed with and without `withAnimation` | Content | None: no cross-fade, content replaced in one frame; no layer of the first ten varying ones moves more than 1 pt | measured | kit has no tab animation: matches |
| AppKit `NSTabView` (classic tabs), `selectTabViewItem(at:)` | The selection pill of the tab strip, x 2 to 47 then 47 to 91 | Spring `ζ` 1, `ω0` 18.0, delay 8 ms (rmse 0.007 to 0.008); t10 38 to 43, t50 98 to 103, settle 380 ms. No effect on the content | measured (2 runs) | `StripPill` in `tabs.rs`: one pill slides on `TabViewStyle::animation`, `SPRING_SHEET_MS` 344 (`ω0` 18.3, no 8 ms delay): matches |
| `NSTabViewController`, `selectedTabViewItemIndex` | Content | None. `transitionOptions` defaults to `.allowUserInteraction` (4096): no `.crossfade` unless the app sets it | measured and read | matches |
| SwiftUI `NavigationStack` push and pop inside `withAnimation` | The pushed view slides in from the right edge by its own width (x 400 to 0) and out again on pop; the root view stays, with no parallax and no dimming | Spring `ζ` 1, `ω0` 12.5 (rmse 0.005); t10 54, t50 147, t90 327, settle 540 ms (3 runs) | measured | `navigation_stack.rs`: the animation of `with_animation`, 500 ms by default (`ω0` 12.6), `NAVIGATION_PARALLAX` and `NAVIGATION_DIM` 0; matches. Under Reduce Motion (2026-12-28, macOS 27.3) the pages cross-fade in place on the same spring; the kit does too |
| The same without `withAnimation`, and a click on a `NavigationLink` | Views, title and back button | None: one frame, 58 ms after the click, in a visible window (2026-12-28, macOS 27.3) | measured | matches |
| SwiftUI `withAnimation { }` with no curve and `.smooth`, a width 100 to 300 | Frame | Identical: spring `ζ` 1, `ω0` 12.5 (duration 0.5, bounce 0; rmse 0.005); t50 148, t90 325, settle 551 ms. `.snappy`: settle 376 ms, overshoot 0.3 % | measured | `Animation::Spring` exists |
| Overlay scroll bar, `flashScrollers()` (`-AppleShowScrollBars WhenScrolling`, 2 runs) | Opacity of the scroller layer | Fade in 0 to 1: t10 115, t50 253, t90 394, full at 501 ms (S curve). Holds 1 until 1008 ms. Fade out: t90 1060, t50 1128, t10 1201, 0 at 1257 ms | measured | `SCROLL_BAR.fade_in_ms` 501 and `fade_out_ms` 249 along `ease_in_ease_out`, hidden `hide_delay_ms` 1008 after the last scroll: matches |
| `NSClipView.animator().setBoundsOrigin` (a 800 pt jump) | Scroll offset | `CA default` over 244 ms; t50 76 to 84, settle 218 to 226 ms; rmse 0.007 to 0.008 (2 runs) | measured | `scroll_to` animates with the `Animation` the app gives: no default curve; `Animation::Custom` of 244 ms with `ease_in_ease_out` approximates it |
| `NSClipView.scroll(to:)` | Scroll offset | None | measured | n/a |
| SwiftUI `ScrollViewReader.scrollTo` inside `withAnimation` (a 600 pt jump) | Scroll offset | Default curve: `ease-in-out` over 212 ms, rmse 0.009; t50 108 to 111, settle 190 to 191 ms (2 runs). It follows the curve given: `.linear(duration: 0.5)` runs 500 ms linear (rmse 0.003); `.snappy` settles in 362 ms with 0.7 % overshoot | measured | `move_to` follows the `with_animation` curve and duration, through `effective` (speed, Reduce Motion): matches; the 212 ms default is not a kit default, the app passes it |
| The same, no `withAnimation` | Scroll offset | None | measured | matches: `Animation::None` without a transaction |
| `NSToolbar.isVisible`, `NSWindow.toggleToolbarShown(_:)` | Title bar height 52 to 32 and the content top | None: one frame, both ways | measured | not checked |

### Containers: Kit comparison

Kit tokens are in `crates/ctdesign/tengen/tokens.json`; the durations are
listed in [Animations](../barrierkit/14-animations.md#durations).

1. **Matches.** Sidebar and inspector show and hide (`ease-in-out`, 250 ms),
   no tab cross-fade, the tab strip pill (`ω0` 18.3) and the navigation push
   and pop (`ω0` 12.5, no parallax, no dimming). Selection and hover were not
   checked in the kit.
2. **Differs.** Sidebar drag eases over 120 ms where AppKit follows the pointer
   1:1. A programmatic `NavigationPath` change animates in the kit; SwiftUI
   without `withAnimation` is instant. Sidebar section collapse uses the 344 ms sheet spring;
   SwiftUI uses a 250 ms `CA default` curve.
3. **Missing.** Row insert, remove and move (AppKit: 200 ms `ease-out`;
   SwiftUI: 250 ms `CA default`), outline and disclosure expand.
4. The two list timings differ because SwiftUI's `List` sets its own
   transaction: a SwiftUI `List` is not the `NSTableView` default.

### Containers: Not measured

- **Reduce Motion** for every row. The setting is the owner's; it was only
  read.
- **Interruption** of every row (retarget in flight).
- **Swipe actions.** A phased horizontal scroll built with
  `NSEvent(cgEvent:)` and sent to the window revealed nothing in 1.5 s (12
  events); a real trackpad is needed.
- **Table column resize by dragging the header boundary.** Two attempts with
  posted events changed no width. Column reorder moved the other header cells
  with a Core Animation animation whose duration was not read.
- **`NavigationLink` press.** The accessibility tree of the hosted view gave no
  element to press; only the binding path was measured.
- **Form and `GroupBox`.** A `DisclosureGroup` in a grouped `Form` gave
  layer motion that came 800 ms late in the `withAnimation` run and could not
  be read; `GroupBox` has no state of its own to animate and was not probed.
- **New row in a SwiftUI `List`.** The probe could not tell whether the
  inserted row fades.
- **Sidebar and content column widths of a three-column `NavigationSplitView`**
  (live drag, divider double-click reset, snap) in SwiftUI. Only AppKit was
  driven. The SwiftUI detail pane did not resize while the sidebar moved
  (its frame stayed 900 wide; the content is inset by the safe area).
- **`NSScrollView.scrollRowToVisible`** (the table was too short to scroll),
  **real scroll-wheel** scroll bar fade, legacy (always visible) scrollers.
- **Drag-to-reorder of list rows**, `Table` sort animation, dragging a sidebar
  collapse back open.
- A Catalyst row exists for list insert and remove (0.3 s, `ease-in-out`) in
  [UIKit animations](#uikit-motion-table); it is a different
  platform.

## Presentation

**Snapshot:** macOS 27.2.1, Xcode 27.2, Apple-silicon Mac, 2560x1440 at 180 Hz,
Dark appearance, Reduce Motion off (`NSWorkspace.accessibilityDisplayShouldReduceMotion`),
2026-11-25.

### Presentation: Method

**Window server, not video.** The probe is one AppKit app (`pres.swift`; the
popover, menu, alert and sheet are real AppKit windows of that process; the
SwiftUI rows host a `View` in an `NSHostingView`). A background thread polls
`CGWindowListCopyWindowInfo` for the windows of the process about every 5 ms and
logs every change of bounds, alpha and visibility. That sees animations the
`NSWindow` model hides: AppKit sets the final frame at once and the window
server plays the motion. The kit's `NSWindow.frame` stays constant during a
sheet; the polled bounds do not.

**Pixels where the window does not change.** For highlights, the find bar and
the drag image, a second thread captures a rect of the screen with
`CGWindowListCreateImage` at about 65 frames per second (16 ms steps) and a
script reads pixels. A `CAAnimation` hook on `CALayer.add(_:forKey:)` saw no animation that
carries a window's motion: it is in the window server.

**Pointer and keys** are posted by a second binary (`mouse.swift`) with
`CGEvent`. The probe logs the pointer position every millisecond, so delays are
counted from the pointer entering a view, not from the tool's start.

**Words.** `t10`, `t50` and `t90` are the times after the first change at which
the value has travelled 10 %, 50 % and 90 % of its way. `settle` is the last
time it is farther than 1 % from its end. `cb(x1,y1,x2,y2)` is a cubic Bézier
fitted to the samples, with its length; `spring` is a fitted damped spring
(`ω0` in rad/s, `ζ`); a SwiftUI `Spring(duration:bounce:)` has `duration` 2π/ω0
and `bounce` 1 − ζ. A fit describes the motion; it is not Apple's parameter.
`alpha` is the window alpha of the window server. 1 frame is at most 16 ms.

**Limits.**

- Window bounds are whole points, so a 32 pt travel has 32 levels. Alpha and
  scale are continuous.
- The window server starts a motion about 13 ms after the call.
- One screen, one pointer, shared with other sessions: the probe held the
  `/tmp/barrierkit-screen.lock` lock for every run.
- Reduce Motion, Increase Contrast and Reduce Transparency were not changed (the
  brief forbids it), so no row has a reduced-motion value.
- `beginSheet` and `beginSheetModal` keep the main thread busy until the present
  animation ends (a 120 ms timer fired 280 ms late), so an app cannot interrupt
  a sheet or sheet alert while it appears.

### Presentation: Motion table

Window-server rows give the animated property of the window itself. "RM" is the
behavior with Reduce Motion; no row was measured with it on.
Source: **M(n)** measured in n runs, **doc** public header or documentation,
**NM** not measured.

| Element | Trigger | Animated property | Duration | Curve | Delay | Interruptible | RM | Source | Kit |
|---|---|---|---|---|---|---|---|---|---|
| Sheet present | `beginSheet`, SwiftUI `.sheet` | window alpha 0 to 1; window y -32 pt to 0 (slides down); parent window dims | alpha 116 ms (130 on macOS 27.3); y 215 ms; whole 265 to 285 ms | alpha almost linear (t10 5, t50 54, t90 104); on macOS 27.3 (2026-12-28, one run, read from the window server every 5.6 ms) linear over 130 (rmse 0.007), and the same y; y ease in-out `cb(0.35,0.2,0.6,0.8)` over 215 (t10 27, t50 104, t90 181) | first change +13 ms; parent dim runs the same 270 ms | No: the call blocks the main thread until the end | NM | M(4) | Missing: `Sheet` has no motion |
| Sheet dismiss | `endSheet`, `isPresented = false` | alpha 1 to 0; window y 0 to -32 pt (slides up); dim recedes | 250 to 260 ms | alpha almost linear `cb(0,0,0.95,1)` over 259; on macOS 27.3 linear over 259 (rmse 0.003, against 0.007 for that curve), and the same y; y `cb(0.5,0.2,0.55,0.8)` over 235 | +5 ms; the window leaves the screen about 10 ms after the last frame | No (same block) | NM | M(4) | Missing |
| Sheet parent dim | with present and dismiss | parent content darkens | 270 ms | follows the sheet y | with the sheet | No | NM | M(1): content 240 to 106 over a green fill, 30 to 24 over a dark one: a dark-gray veil of alpha about 0.6 | `Sheet` scrim exists, static (`styles/sheet.rs`) |
| Sheet content resize | `setFrame(_, animate: true)` | sheet window height, 201 to 320 pt; it grows about its middle (top moves up 60 pt for +120 pt) | 178 ms | ease in-out `cb(0.4,0.1,0.6,0.9)` over 177 | 0 | NM | NM | M(1) | Missing |
| Sheet content resize | `animate: false`, SwiftUI content grows (80 to 217 pt) | sheet window height | 1 frame | none: jumps | 0 | n/a | NM | M(2) | Matches (no motion) |
| Alert present (sheet style) | `beginSheetModal`, SwiftUI `.alert`, `.confirmationDialog` | alpha 0 to 1; scale 0.90 to 1.017 to 1 (410 pt wide alert) | 245 ms | alpha almost linear, 115 ms (`cb(0,0.1,0.05,0.2)` over 118). Scale starts slow, peaks +1.7 % at 165 ms and settles: 0.900 at +21, 0.920 at +76, 0.951 at +118, 0.998 at +150, 1.017 at +161, 1.010 at +194, 1.000 at +244. A spring fit is poor (rmse 0.1). On macOS 27.3 (2026-12-28, one run) the same within its error: the scale from 370 to 418 pt, where these give 369 and 417, on the same steps about 6 ms later, one frame; the alpha fits a line over 130 as well as this curve does | first change +20 ms | No (main thread blocked) | NM | M(4) | Missing: tokens `SPRING_ALERT_MS` 274 (Catalyst) unused |
| Alert dismiss (sheet style) | end of the sheet | scale 1 to 0.90 (410 to 369 pt); alpha 1 to 0; a shadow window shrinks with it | 241 to 269 ms | alpha `cb(0.3,0.3,0.95,1)` over 250 (t10 24, t50 121, t90 220); scale linear-ish `cb(0.1,0.1,0.95,1)`. On macOS 27.3 (2026-12-28, one run) both are linear over 259: alpha rmse 0.002, against 0.018 for the curve of 250; scale to 0.90 within 1 pt | +5 ms | No | NM | M(3) | Missing |
| Alert present (`runModal`) | `NSAlert.runModal` | alpha 0 to 1; scale 0.03 to 1.19 to 1 about the screen centre | 430 ms | alpha linear over 420. Scale accelerates, overshoots and relaxes: 0.03 at +46, 0.13 at +101, 0.34 at +158, 0.71 at +212, 1.19 at +268 (peak), 1.14 at +296, 1.05 at +351, 1.005 at +410 | first change +16 ms | Not tried | NM | M(3) | Missing |
| Alert dismiss (`runModal`) | Return key, `orderOut` | window disappears | 1 frame | none | 0 | n/a | NM | M(2) | Matches (no motion) |
| Alert shake or beep | invalid input, default button | none | none | none | none | n/a | NM | doc: no shake API in the AppKit headers (`shake` only names the pointer locator); beep not recorded | n/a |
| Popover present | `NSPopover.show`, SwiftUI `.popover` | whole window scales from the anchor tip (a 2 pt window) to full size; alpha follows the scale (alpha = scale, capped at 1) | settle 260 ms; the last 1 pt change at 410 ms | spring `ω0` 21.3, `ζ` 0.85 (rmse 0.007): `Spring(duration: 0.295, bounce: 0.15)`; t10 23, t50 74, t90 150; overshoot +1.5 % (272 for 268 pt) | first change +13 ms (AppKit); +330 ms for the first SwiftUI popover | Reverse: a `close` at 65 % of the present makes the window jump to full size and then dismiss from there | NM | M(9) | `Popover` is an `NSPopover` on macOS (native motion). Tokens `DURATION_POPOVER_IN_MS` 210 unused |
| Popover dismiss | `close`, `performClose`, `isPresented = false` | scale to the anchor tip, alpha follows | 240 ms | spring `ω0` 20, `ζ` 0.90 (rmse 0.007); t10 24, t50 79, t90 170. On macOS 27.3 (2026-12-28, one run) 352 ms with bounce 0.15 fits best (rmse 0.005, against 0.011), never more than 2% of the width away from this one | +10 ms | `show` during a dismiss starts a full present about 250 ms after the dismiss ends | NM | M(7) | `DURATION_POPOVER_OUT_MS` 120 is half of this |
| Popover `animates = false` | `NSPopover.animates` | none | 1 frame | none | 0 | n/a | NM | M(2) | n/a |
| Popover `.transient` and `.semitransient` | behavior | same motion as above | same | same | same | same | NM | M(2) | n/a |
| Popover content size | `contentSize` 166 to 286 pt tall | window height | 44 ms (7 samples) | fast ease out | +10 ms | NM | NM | M(4) | NM |
| Popover anchor moved | `positioningRect` | window x 147 to 197 | 1 frame | none: jumps | 0 | n/a | NM | M(3) | NM |
| Menu open | click on a pop-up button, right click, SwiftUI `Menu`, `.contextMenu` | menu and shadow windows appear at their final place | 1 frame | none | 0 | n/a | NM | M(9) | Matches ([macOS animations](#desktop-what-is-reliable)) |
| Menu highlight move | pointer to another item | the accent fill jumps to the item (24 pt rows); colour fixed at (92,121,245) | 1 frame | none; no fade, no slide | 20 ms after the pointer | n/a | NM | M(4 runs, 12 moves) | Not checked |
| Submenu open | pointer rests on an item with a submenu | submenu window appears at its final place, no animation | 1 frame | none | 212 to 233 ms after the pointer arrives (3 runs: 233, 215, 210) | n/a | NM | M(4) | `MENU_SUBMENU_INTENT_MS` 300: 90 ms longer |
| Submenu close | pointer jumps to another item or out | submenu window disappears, no fade | 1 frame | none | 13 to 20 ms | n/a | NM | M(3) | NM |
| Menu close after a choice | click on a leaf item | the chosen row blinks (off 47 ms after the mouse up, off for 77 ms, on again), then the whole menu fades alpha 1 to 0 | blink about 125 ms, then 232 to 239 ms | fade `cb(0.25,0.2,0.3,0.9)` over 205 (t10 19, t50 63, t90 140, settle 195); spring `ω0` 26, `ζ` 0.95 | fade starts about 30 ms after the blink | NM | NM | M(4) | `DURATION_MENU_CLOSE_MS` 200 exists, unused |
| Menu close without a choice | Escape key, click outside | the menu fades alpha 1 to 0 (submenu with it); no blink | 224 to 230 ms | `cb(0.25,0.3,0.3,0.9)` over 200 (t50 57, t90 134) | +74 ms after the key | NM | NM | M(4) | same token |
| Combo box drop-down | click on the arrow | list appears in 1 frame; highlight moves in 1 frame; a choice blinks (off for 45 ms) and the list vanishes about 70 ms after it is back on, with no fade | open 1 frame; close about 120 ms | none | 0 | n/a | NM | M(1) | Not checked |
| Tooltip show (AppKit `toolTip`) | pointer rests in the view | window appears at once, alpha 1, 19 pt below the pointer at the pointer x | 1 frame, no fade | none | 1.52 s after the pointer enters (1520, 1521, 1527, 1519, 1518 ms: five hovers); no shorter delay when it re-enters 1.2 s after a hide; leaving after 0.45 s shows nothing | n/a | NM | M(5) | `TOOLTIP.delay_ms` 1500 and `pointer_gap` 19 match |
| Tooltip hide (AppKit) | pointer leaves | window disappears at once | 1 frame | none | 7 to 13 ms | n/a | NM | M(4) | Matches (no fade) |
| Tooltip (SwiftUI `.help`) | pointer rests on the view | window appears at once | 1 frame | none | 1.77 to 1.80 s after the pointer enters (2 runs) | n/a | NM | M(2) | `TOOLTIP.delay_ms` 1500 is 0.3 s shorter |
| Tooltip hide (SwiftUI `.help`) | pointer leaves | one run: no hide for 3.5 s; the other: alpha 0.9 to 0.1 in 10 steps over 450 ms starting 160 ms after leaving | 450 ms | steps of 0.1 about every 45 ms | 160 ms | NM | NM | M(2), unclear | NM |
| Find bar | `showFindInterface` on an `NSTextView` in an `NSScrollView` | the content moves down 30 pt | 1 frame (16 ms) | none: no slide | at most 41 ms after the call | n/a | NM | M(1) | No find bar |
| Drag image lift | drag starts | the 100x50 pt image appears at the source at full size and opacity; the pointer moves it 1:1 | 1 frame | none: no scale, no fade | `beginDraggingSession` 77 ms after the mouse down | n/a | NM | M(2) | `DragSource` exists, no image motion |
| Drop accepted | release on an accepting view | the image disappears | 1 frame | none | 0 | n/a | NM | M(2) | NM |
| Drop refused (snap-back) | release where nothing accepts | the image slides back to the source | 225 ms | `cb(0.05,0,0.3,0.5)` over 222: almost constant speed, then a short ease out (t10 17, t50 94, t90 188); the source gets `drag ended` 300 ms later | starts within about 50 ms of the release | NM | NM | M(1) | Missing |
| Spring loading | drag rests over an `NSSpringLoadingDestination` | `springLoadingEntered` at 0; highlight 1 (standard) at +19 ms; highlight 2 (emphasized) at +534 ms; then 1, 2, 1 every 100 ms; `springLoadingActivated` at +902 ms | 902 ms | steps | 0.5 s before the blink (`com.apple.springing.delay` = 0.5 on this host) | n/a | NM | M(1) + doc (the default key) | Missing |
| Quick Look open | `QLPreviewPanel.makeKeyAndOrderFront` | panel frame grows from the source frame to its final size, alpha constant 1 | 235 ms (settle), t50 29, t90 103 | decelerating `cb(0.15,1.3,0.9,0.9)` over 246 | the first panel needed 510 ms to appear; then the panel jumps to the image size (810x543 to 370x223 pt) in 60 ms | NM | NM | M(1) | Missing |
| Quick Look close | `close` | panel frame shrinks to the source frame, alpha constant 1 | 175 ms (settle 172) | `cb(0.35,0.1,0.6,0.9)` over 181 (t10 31, t50 86, t90 146) | +7 ms | NM | NM | M(1) | Missing |
| Completion list | `NSTextView.complete` | list window appears, alpha 0.88 | 1 frame (8 ms) | none | 0 | n/a | NM | M(1); the close was not seen | Missing |
| Color panel | `ColorPicker` click | the color panel appears | 1 frame | none | 153 ms after the click | n/a | NM | M(1) | `color_picker.rs` exists, NM |
| Date picker pop-up | compact `DatePicker` click | a 139x172 pt window appears | 1 frame | none: no scale | 160 ms after the click starts | n/a | NM | M(1); its close was not seen | `date_picker.rs` exists, NM |
| Validation bubble, banner or undo toast | invalid text, undo | no such element in AppKit or SwiftUI | none | none | none | n/a | NM | doc: `control(_:didFailToFormatString:errorDescription:)` only lets the app respond; no bubble in the headers | n/a |

### Presentation: Kit comparison

| Token or code | Kit today | macOS here | Gap |
|---|---|---|---|
| `TOOLTIP.delay_ms` | 1500 | 1520 (AppKit), 1790 (SwiftUI `.help`) | None for AppKit |
| `TOOLTIP.pointer_gap` | 19 | 19 below the pointer, same x | None |
| `MENU_SUBMENU_INTENT_MS` | 300 | 212 to 233 ms to open; 13 to 20 ms to close | Open 90 ms late; a diagonal path to a submenu was not measured, so the close side may keep it |
| `DURATION_MENU_CLOSE_MS` | 200, unused | fade 224 to 239 ms, settle 195 | Matches; wire it to every menu close |
| Menu open and highlight | instant | instant | None |
| Menu blink before the fade | none | off 45 ms, off for 77 ms, on, fade | Missing |
| `DURATION_POPOVER_IN_MS` and `_OUT_MS` | 210 and 120, unused | spring `ω0` 21.3 and 20, `ζ` 0.85 and 0.90, scale from the anchor tip | Out is half of macOS; the curve is a scale from the tip, not a fade |
| `SPRING_SHEET_MS` | 344, a Catalyst card | AppKit sheet: ease in-out slide of 32 pt in 215 ms plus a 130 ms fade | Different motion; the kit `Sheet` has none |
| `SPRING_ALERT_MS` | 274 (Catalyst) | AppKit alert: 245 ms fade and a 0.9 scale with 1.7 % overshoot (sheet style) or 430 ms and 1.19 overshoot (`runModal`) | Different motion; the kit alert has none |
| Drag image and snap-back | image only | 225 ms near-linear slide back | Missing |
| Spring loading, Quick Look, find bar slide | none | 0.5 s delay then blink; 235 ms zoom; instant | Missing or nothing to copy |

### Presentation: Not measured

- **Reduce Motion, Increase Contrast, Reduce Transparency** on every row. The
  flag reads off and the settings were not changed.
- **Inline rename** (`editColumn` in a table): one run, no pixel changed in the
  captured rect, so the field editor and focus ring motion are not known.
- **Search suggestions** (SwiftUI `.searchable`): the Command-F and typing keys
  opened no window in the one run.
- **Sheet or alert interruption** and a sheet or alert with the Return key: the
  `beginSheet` call blocks the main thread; the default button press flash was
  not isolated.
- **Menu with a diagonal pointer path** to a submenu (the intent triangle),
  slow pointer moves, and the highlight of a menu opened with the keyboard.
- **Quick Look alpha**, the completion list close, the date picker close, and
  whether the 139x172 pt date picker window is a popover.
- **Beep sounds** of an invalid default or a refused input (audio, not motion).
- **Toast, banner and undo toast** of an app: AppKit and SwiftUI have none by
  default (see the last row).
- **TipKit popovers**, `NSAlert` button press highlight, the pop-up button and
  combo box button press tint.

## The SwiftUI core

### SwiftUI: Method and limits

**Sources.** `doc` is the public SwiftUI interface in the SDK
(`SwiftUICore.swiftinterface`). `measured` is a probe run; the number after it
is the run count.

**Value curves** (`probe.swift`). An `Animatable` view records its animated
`Double` on every body evaluation (about 180 per second). The series is fitted
with a critically or under-damped spring (`ω0`, `ζ`, time shift) or a cubic
Bézier (duration, shift). `rmse` is in fractions of the travel.

**Layers** (`layers.swift`). A `CADisplayLink` samples `presentation()` of every
layer in the `NSHostingView` tree: opacity, bounds, position, transform, blur
radius and background color. SwiftUI drives these itself; the layer hook of the
brief sees no `CAAnimation` (`animationKeys()` is empty for every transition).

**Pixels** (`pixels.swift`). Text and symbols are drawn into one layer, so the
probe grabs its own window with `CGWindowListCreateImage` on every frame (about
175 per second, no permission needed for an own window) and reduces each frame
to ink (dark area), sharpness (sum of squared horizontal gradients; a blur lowers
it), extents and centroid. Only own-window, white-background captures; no clip
or frame is kept.

**Reduce Motion.** The probes never change a system setting. The argument
`-reduceMotion 1` makes `NSWorkspace.accessibilityDisplayShouldReduceMotion`
and SwiftUI's `\.accessibilityReduceMotion` read `true` in that one process
(`NSUserDefaults` argument domain). The host itself reads `false`.

**Limits.**

- The first visible change comes 8-28 ms after the call: one frame plus the
  commit. It is not a delay; the Delay column is 0 unless it says otherwise.
- The fit shift (0-7 ms) absorbs that frame; durations are fit values.
- The documented `Spring(duration: 0.5, bounce: b)` fits every spring row
  within `rmse` 0.0033. Free fits drift by up to 2 % in `ω0` because of frame
  quantization; use the documented parameters.
- Pixel rows are one run (two when Reduce Motion repeated them); scale is
  derived from ink as `sqrt(ink / ink0)`, which holds for a filled symbol
  (bounding box 39 to 49 pt for ink 1.00 to 1.56).
- Retarget fits use finite differences; they say "carried or reset", not the
  exact velocity.

### SwiftUI: Table

Kit parameters: `Spring(d)` is `Animation::Spring { duration_ms: d, bounce }`
and `SpringAnimation::new(from, to, Duration::from_millis(d), bounce)`; `period = 2π/ω0`
and `bounce = 1 − ζ` (ch. 14). `ζ` is 1 for every `bounce` 0 row.

#### 2.1 Animation values

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| `Animation.default`, `withAnimation {}` | any animatable change | Spring, `ω0` 12.48 `ζ` 1.000 (rmse 0.0024); documented 0.5 s, bounce 0 is `ω0` 12.57. t10 53, t50 142, t90 321, settle 1 % 540 ms | 0 | Yes, velocity kept | Same curve | measured 4 | No `default`. Use `Animation::Spring { duration_ms: 500, bounce: 0.0 }` |
| `.spring()`, `.smooth`, `.interpolatingSpring()` | same | All three equal `default`: fits 12.53, 12.48-12.54 and 12.57 (rmse 0.0026, 0.0026, 0.0000) | 0 | Yes | Same | measured 1, 3, 1; doc (`Spring.smooth` is `Spring(duration: 0.5, bounce: 0)`) | `Spring { 500, 0.0 }` |
| `.snappy` | same | Spring, `ω0` 12.80 `ζ` 0.866 (rmse 0.0024); documented bounce 0.15: `ζ` 0.85 (rmse 0.0032). Peak 1.004, settle 1 % 367 ms | 0 | Yes | Same | measured 3; doc | `Spring { 500, 0.15 }` |
| `.bouncy` | same | Spring, `ω0` 12.76 `ζ` 0.711 (rmse 0.0022); documented bounce 0.3: `ζ` 0.70 (rmse 0.0030). Peak 1.042, settle 1 % 520 ms | 0 | Yes | Same | measured 2; doc | `Spring { 500, 0.3 }` |
| `.bouncy(duration: 0.8)` | same | `ω0` 7.93 `ζ` 0.707 (rmse 0.0003) | 0 | Yes | Same | measured 1 | `Spring { 800, 0.3 }` |
| `.interactiveSpring()` | same | Spring, `ω0` 44.8 `ζ` 0.906 (rmse 0.0061); documented response 0.15, damping 0.86 is `ω0` 41.9 `ζ` 0.86 (rmse 0.0074). Settle 1 % 121 ms | 0 | Yes | Same | measured 1; doc | `Spring { 140, 0.09 }` (fit) or `{ 150, 0.14 }` (doc) |
| `.easeIn`, `.easeOut`, `.easeInOut`, `.linear` | same | 350 ms each; Bézier (0.42, 0, 1, 1), (0, 0, 0.58, 1), (0.42, 0, 0.58, 1), linear (rmse 0.0000-0.0001) | 0 | Yes, additive (2.2) | Same | measured 1 each | `Animation::Custom { 350, curve }`. `ease_in_ease_out` is exact for `easeInOut`; `Animation::Ease` is a cubic `1 − (1 − p)³`, not the (0, 0, 0.58, 1) Bézier; no named `easeIn`, `easeOut`, `linear` curve |
| `.linear(duration: 1)`, `.easeInOut(duration: 1)`, `.timingCurve(0.2, 0.1, 0.3, 1, duration: 1)` | same | Exactly 1000 ms; Bézier as given (rmse 0.00001) | 0 | Yes | Same | measured 1 each | `Custom { 1000, curve }` |
| `.animation(_, value:)` | the value changes | Same curve as `withAnimation` (`default:implicit` `ω0` 11.93 `ζ` 0.985, rmse 0.0038; `smooth:implicit` 11.80) | 0 | Yes | Same | measured 2 | `use_animated(target, animation)` |

#### 2.2 Retarget

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| Spring retargeted midway (`smooth`, `snappy`, `bouncy`, explicit and implicit) | target changes at 40-126 ms | New spring starts from the shown value and velocity: fit with the velocity carried rmse 0.0020-0.0041, with it reset 0.0074-0.0202 (6 runs); same direction keeps the old speed (4.16 against 4.27 per s) | 0 | Yes | Same | measured 6 | Matches: `use_animated` keeps spring velocity |
| Timed curve retargeted midway (`easeInOut`, 120 ms in, back to 0) | target changes | Animations add: the old curve runs to its end while the new one subtracts. The value rises to 0.591 114 ms after the retarget, then ends at 0 after 320 ms. Additive model rmse 0.018; restart from rest 0.258 | 0 | Yes | Same | measured 1 | Matches inside `with_animation`: `old(t) + (new − old target) × new(t − t1)`. The kit's own controls restart from the shown value, as AppKit's |

#### 2.3 Transitions

`p` is the animation's progress (0 to 1). Every row moves in step with `p`
(linear under `.linear(duration: 1)`: t10 113, t50 513, t90 914 ms). The view
is 60 by 40 pt in a 200 by 120 pt container.

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| `if`/`else` with no `.transition` | insert, remove: opacity | `p` in and `1 − p` out. With `default`, t50 145 ms | 0 | Yes | Same | measured 2 (insert, remove) | `Transition::OPACITY`, the default of `Presence` |
| `.transition(.opacity)` | same | Same as the default | 0 | Yes | Same | measured 2 | `Transition::OPACITY` |
| `.scale` | scale 0 to 1 about the center; opacity stays 1 | `p` | 0 | Yes | Opacity only (0 to 1) | measured 2; Reduce Motion 2 | `Transition::SCALE` |
| `.scale(scale: 0.5)` | scale 0.5 to 1 | `p` | 0 | Yes | Opacity only | measured 1 | `Transition::scale(0.5)` |
| `.slide` | x from `−width` to 0 in; 0 to `+width` out; no opacity | `p` | 0 | Yes | Opacity only | measured 2; Reduce Motion 2 | Not built. `Transition::asymmetric(move_edge(Leading), move_edge(Trailing))` is exact |
| `.move(edge: .leading)` | x from `−width` to 0 in; 0 to `−width` out; no opacity | `p` | 0 | Yes | Opacity only | measured 2; Reduce Motion 1 | `Transition::move_edge(Edge::Leading)` |
| `.push(from: .trailing)` | in: x `+width` to 0 and opacity 0 to 1; out: x 0 to `−width` and opacity 1 to 0 | `p` | 0 | Yes | Opacity only | measured 2; Reduce Motion 2 | Not built. `asymmetric(move_edge(Trailing).combined(OPACITY), move_edge(Leading).combined(OPACITY))` is exact |
| `.blurReplace` | opacity 0 to 1, scale 0.90 to 1, blur radius 7 to 0 (out is the reverse) | `p` | 0 | Yes | Opacity only | measured 2; Reduce Motion 1 | Not built; the kit has no blur. `scale(0.9).combined(OPACITY)` drops the blur |
| `.identity` | none | The view appears and goes at once | 0 | n/a | Same | measured 2 | `Transition::IDENTITY` |
| `.asymmetric(insertion: .scale, removal: .opacity)` | in as `.scale`, out as `.opacity` | `p` | 0 | Yes | Opacity only both ways | measured 2; Reduce Motion 2 | `Transition::asymmetric` |
| `.offset(x: 30)` | x from +30 to 0 on insertion | `p` | 0 | Yes | Opacity only | measured 1; Reduce Motion 1 | `Transition::offset(30.0, 0.0)` |
| `matchedGeometryEffect`, one view that moves between two places | x 10 to 150 | `p` (the layout moves it) | 0 | Yes | Same | measured 2 | Not built (ch. 14) |
| `matchedGeometryEffect`, two different views with the same id | both layers move by (+30, +60) pt while opacity crosses 1 to 0 and 0 to 1; sizes do not scale | `p` | 0 | Yes | Same | measured 3 | Not built |
| `matchedTransitionSource` | only with `.navigationTransition(.zoom)` | `ZoomNavigationTransition` is `@available(macOS, unavailable)`: nothing plays on macOS | n/a | n/a | n/a | doc | Not needed |

#### 2.4 Layout and values

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| Stack reflow when a child appears | siblings' x (55 to 30, 105 to 130 pt) | `p`; the new child fades in at its final place (opacity 0 to 1) | 0 | Yes | Same | measured 2 | Missing: an absent `Presence` takes no room, so siblings jump |
| `.frame` and `.padding` change | width 40 to 120, x 80 to 40 | `p` | 0 | Yes | Same | measured 2 | App-level: `use_animated` on the size |
| `.opacity`, `.scaleEffect`, `.rotationEffect`, `.blur` | opacity 1 to 0.2; scale 1 to 2; angle 0 to 90 degrees; blur radius 0 to 10 | `p`, linear in the value | 0 | Yes | Same | measured 1 each | `use_animated`; kit draws no blur |
| `Color`, `fill`, `foregroundStyle` change | fill color | `p` in Oklab: rmse 0.0043 against 0.104 in sRGB and 0.055 in linear light (blue to red, 40 samples) | 0 | Yes | Same | measured 1 | Gap: mix colors in Oklab, not sRGB |

#### 2.5 Content transitions and symbols

Pixel rows use a 60 pt font. Times are after the change; "ink" is dark area.

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| `Text` change, no modifier | text string | Glyphs interpolate (ink stays 600 to 680, sharpness dips 71 to 40 at mid-way); follows the transaction: ends +511 ms with `default`, +1006 ms with `linear(1)`. Same stats as `.contentTransition(.interpolate)` | 0 | Yes | Same | measured 5 | Missing (`ContentTransition::Opacity` is a true crossfade) |
| `.contentTransition(.opacity)` | text string | Crossfade: ink dips 600 to 506 at +447 ms of `linear(1)`, sharpness min 29 | 0 | Yes | Same | measured 1 | `ContentTransition::Opacity` |
| `.contentTransition(.numericText())`, `numericText(value:)` | digit 5 to 6 | Own timing, **not** the transaction's: identical under `default` and `linear(1)`. Motion +25 to +395 ms. Ink falls to 51 % of the start at +80 to +105 ms and sharpness to 0.7 (fully blurred); of the final ink it is 72 % at +193, 86 % at +246, 94 % at +302, 99 % at +420 ms; of the final sharpness 37 % at +246, 92 % at +302. The ink centroid moves within 58.5 to 63.1 pt (about ±2.3 pt, up first) | 0 | Yes | Same | measured 4 (two with Reduce Motion) | Missing (`numericText`, per-glyph) |
| `numericText` 9 to 10 | width grows | Motion +25 to +560 ms; ink min 32 % of the start at +136 ms; of the final ink 54 % at +247, 98 % at +468; width 31 to 68 to 63 pt | 0 | Yes | Same | measured 1 | Missing |
| `numericText(countsDown: true)`, 5 to 6 | digit | Same timing (+23 to +402 ms), rolls down (centroid up to 65.1) | 0 | Yes | Same | measured 1 | Missing |
| `Image(systemName:)` swap, no modifier | symbol | Crossfade on the transaction: ink 787 to 2257 in 330 ms with `default`; settles 1 % at +815 ms | 0 | Yes | Same | measured 2 | Built: `Image::system` crossfades inside `with_animation` by default (`ContentTransition::Opacity` over the transaction's spring) |
| `.contentTransition(.symbolEffect(.replace))`, `.replace.magic` | symbol | About 100 ms and independent of the transaction: ink 787 to 2257 between +35 and +100 ms; sharpness min 42 at +56 ms. `.magic` the same for heart to heart.fill | 0 | Yes | Same | measured 3 | Not built: a blur and scale of the glyph layers, which the kit's one-SVG symbol cannot draw |
| `.symbolRenderingMode` change | rendering mode | One frame (+13 ms), no animation under `default` or `linear(1)` | 0 | n/a | Same | measured 2 | Equal (no animation) |
| `Image(systemName:variableValue:)` change | variable value | Follows the transaction: t90 about 290 ms with `default` | 0 | Yes | Same | measured 1 | Not built: the symbol has no waves to fill |
| `.symbolEffect(.bounce)`, `.bounce.up` | trigger value | Scale 1 to 1.25 at +232 ms, 0.91 at +455 ms, 1 at +650 ms; starts +64 ms | 0 | Not tested | Same | measured 2 each | Not built: scale and offset of glyph layers |
| `.symbolEffect(.pulse)` (discrete) | trigger value | Opacity 1 to 0.30 at +1011 ms, back to 1 at +1940 ms; starts +91 ms | 0 | Not tested | Same | measured 2 | Missing |
| `.symbolEffect(.wiggle)` | trigger value | x offset +2.4, −1.6, +1.2, −1.0 pt at +181, +348, +515, +683 ms (period about 334 ms, decaying); ends +880 ms | 0 | Not tested | Same | measured 2 | Missing |
| `.symbolEffect(.rotate)` | trigger value | One turn lasting about 1.85 s (starts +69 ms, ends +1845 ms); the angle was not extracted | 0 | Not tested | Same | measured 2 | Missing |
| `.symbolEffect(.scale.up)` (active) | `isActive` | Scale 1.056 at +92, 1.186 at +181, 1.251 at +270 ms; holds 1.25 | 0 | Not tested | Same | measured 2 | Missing |
| `.symbolEffect(.appear)`, `.disappear` | `isActive` | Appear: ink 0 to 1 over +42 to +275 ms with scale 0.8 to 1 (ink 0.14 at +88, 0.67 at +177). Disappear: +29 to +176 ms, ink 0.75 at +65, 0.17 at +130 | 0 | Not tested | Same | measured 2 each | Missing |
| `.symbolEffect(.breathe)`, `.pulse` (active), `.variableColor.iterative` | `isActive` | Looping; first change +155 ms (breathe), +92 ms (pulse), +347 ms (variable color). Breathe: ink 0.92 at +460, 0.46 at +1350 ms with the box growing 39 to 47 pt; periods not resolved in a 2 s window. Active pulse: one 2 s dip (ink 0.30 at +1005 ms) in the window | 0 | Not tested | Same | measured 1 each | Missing |

#### 2.6 Controls, timelines and scrolling

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| `ProgressView(value:)` linear, value 0 to 1 | value | AppKit-driven: ignores the transaction (equal under `default` and `linear(1)`). Cubic Bézier (0.42, 0, 0.58, 1) over 531 ms, rmse 0.0043; visible +51 to +490 ms | 0 | Not tested | Same | measured 2 | `Animation::Custom { 530, ease_in_ease_out }` |
| `ProgressView()` linear, indeterminate | continuous | A segment grows from one end, crosses the track and shrinks away at the other: 0.95 s each way, cycle 1.9 s, it holds about 0.1 s at each end; peak ink at mid-way | 0 | n/a | Not tested | measured 1 | `PROGRESS.indeterminate`: the same, back and forth |
| `ProgressView()` circular (spinner) | continuous | One revolution in 0.78 s (repeat at 0.766 and 0.803 s); 24 distinct images per revolution (about 32.5 ms each) | 0 | n/a | Not tested | measured 1 | `PROGRESS.spinner`: 1000 ms, 12 spokes. Gap: 780 ms |
| `TimelineView(.animation)` | frame ticks | 123 ticks per s (mean 8.3 ms, min 5.4, max 11.4) while animated bodies run at the 180 Hz display rate; `.animation(minimumInterval: 1/30)` gives 33.4 ms, `.periodic(by: 0.1)` 100.1 ms | 0 | n/a | Same | measured 3 | Missing |
| `PhaseAnimator`, default `animation` | trigger | Each phase uses `Animation.default`: 0 to 1 `ω0` 12.47 `ζ` 1.000 (rmse 0.0034), 1 to 0 `ω0` 12.32. The next phase starts at +504 ms; with `.linear(duration: 0.4)` it starts at +407 ms | 0 | Not tested | Same | measured 2; doc (default is `{ _ in .default }`) | Missing |
| `KeyframeAnimator`, `SpringKeyframe(1)` | trigger | `Spring(duration: 0.5, bounce: 0)`: `ω0` 12.57 `ζ` 1.000 (rmse 0.0001) | 0 | Not tested | Same | measured 1 | `Spring { 500, 0.0 }` |
| `CubicKeyframe(1, duration: 1)`, `LinearKeyframe` | trigger | Cubic: Bézier (1/3, 0, 2/3, 1), 1000 ms (rmse 0.00003). Linear: linear | 0 | Not tested | Same | measured 1 each | `Custom { 1000, curve }` |
| `scrollPosition(id:)` set in `withAnimation(.default)` | programmatic scroll, 240 pt | Ignores the spring: Bézier (0.42, 0, 0.58, 1) over 213 ms (rmse 0.0022); t10 51, t50 112, t90 168 ms. With `.linear(duration: 1)` or no animation the page did not scroll in 2.2 s (seen twice, not explained) | +17 ms | Not tested | Same | measured 2 | Missing |
| `.scrollTransition(.animated)` | page leaves the identity phase | Starts 67 ms after the scroll starts; uses the given animation (`linear(1)`: linear, t50 579 ms). Default is `.default` (doc). Probe effect: opacity 1 to 0.2, scale 1 to 0.5 | 0 (waits for the phase change) | Not tested | Same | measured 2; doc | Missing |

#### 2.7 Reduce Motion

| Element | Trigger, property | Duration and curve | Delay | Interruptible | Reduce Motion | Source | Kit |
|---|---|---|---|---|---|---|---|
| `Animation` values (every curve of 2.1) | any change | Unchanged: the same springs and Béziers (4 runs) | 0 | Yes | n/a | measured 4 | The kit sets 0 ms instead (ch. 14): a gap |
| Built-in transitions (`.scale`, `.slide`, `.move`, `.push`, `.blurReplace`, `.offset`, `.asymmetric`) | insert, remove | Geometry and blur are dropped; opacity 0 to 1 and 1 to 0 stay, on the same animation (t50 519 ms of `linear(1)`) | 0 | Yes | Opacity crossfade | measured 10 | Gap: reduced motion should map each `Transition` to `OPACITY`, not to 0 ms |
| Layout, frame, matched geometry, user `scrollTransition`, `numericText`, symbol effects, `replace`, `ProgressView(value:)` | as above | Unchanged in all measured rows (`env accessibilityReduceMotion` read `true` in the probe) | 0 | Yes | Same | measured 18 | Gap: the system keeps these; the kit stops them, but for `ProgressView(value:)` |

The `-reduceMotion 1` override is process-local; it reaches SwiftUI's
environment but not necessarily every private check of the real system setting.

### SwiftUI: Not measured

- The real system Reduce Motion setting (only the process-local override); a
  change of system settings is out of bounds.
- Paging snap and deceleration after a user fling, and `.scrollTransition(.interactive)`
  (no input was posted; documented curve is `.easeInOut` over the scroll distance).
- Why `scrollPosition(id:)` did not scroll under `.linear(duration: 1)` and under no animation.
- `.contentTransition(.identity)`; the angle of `.symbolEffect(.rotate)`; the
  periods of `.breathe`, `.pulse` (active) and `.variableColor`; the
  interruption of a symbol effect; `.symbolEffect(.replace)` directions.
- A glyph morph for `.interpolate`: its ink and sharpness equal the default
  text change, so a difference was not detected.
- `blendDuration` of `.spring(duration:bounce:blendDuration:)`, `repeatForever`,
  `Transaction.disablesAnimations`.
- `numericText` blur radius and roll distance in points (only the ink and
  centroid curves).
- `ProgressView` with other control sizes, and Increase Contrast.
- Navigation, sheets, popovers, menus and toolbar items (other families).

## The desktop

### Desktop: What is reliable

| Animation | Observation | Reliability |
|---|---|---|
| Menu panel open | Appears between two consecutive 60 fps frames | Measured; effectively instant |
| Menu panel close | Fade of about 183 ms in a Catalyst menu ([UIKit animations](#uikit-motion-table)) | Measured, one run |
| Window open and close | `NSAnimationContext` default 250 ms | Measured default; curve not measured |
| Dock magnification | About 1.3x at rest under the pointer | Measured size; timing not reliable |
| Notification enter | Not measured | Unknown |
| Notification exit | Not measured | Unknown |
| Mission Control open | Not measured | Unknown |
| Space slide | Not measured | Malaysia only |
| Launcher open and close | Not measured | Malaysia only |
| Lock fade and rise | Not measured | Malaysia only |

The menu panel is the clean result: it does **not** animate. A 60 fps
recording showed the panel in the first frame and absent in the previous one.
The earlier note about `0.53 s` is the time from the recorder start to the
action, not the animation duration.

### Desktop: Window default

`NSAnimationContext` reports a default duration of **250 ms** on this host.
That is the value AppKit uses for window open, close and many implicit
animations unless an app overrides it.

No frame-by-frame window recording was captured, so the curve is unknown. Do
not assume a spring. AppKit's default is not the same as a SwiftUI spring.

### Desktop: Dock magnification

The Dock measured about **1.3x** under the pointer; the icon geometry lives
in
[macos-dock.md](macos-dock.md#4-icons-magnification-and-label). The scale
matches Malaysia's `DOCK_MAGNIFY_MIN = 1.3`, so this file only needs the
timing.

The timing is not reliable:

- `record.swift` starts about 1.5 s after the command.
- The cursor was moved after the recording started in some runs.
- One recording showed the icon at 88x102 at 0.5 s and 87x102 at 1.167 s.
  That is not enough to fit a curve.
- Another run showed no magnification at all because the cursor had moved
  back before the action frame.

Conclusion: the **scale floor** is known; the **duration, curve and
overshoot** are not.

### Desktop: Other surfaces

- **Notification:** the banner was captured still. The slide, bounce and
  fade were not recorded.
- **Mission Control:** the overview was captured still. The open and close
  transitions were not recorded.
- **Spaces:** the slide duration and easing are Malaysia values, not
  measured macOS values.
- **Launcher:** Spotlight and Launchpad open and close were not recorded.
- **Lock:** not captured.

### Desktop: What not to copy

- Apple's private animation implementations.
- Apple's exact spring constants without measuring the public result.
- A duration without its curve and its reduced-motion fallback.
- A capture rate below 60 fps for a short transition.

## UIKit on Mac Catalyst

**Snapshot:** macOS 27.2.1, Xcode 27.2, Apple-silicon Mac, 2560x1440 display at
1x, system appearance Dark (the probe window is forced Light), Reduce Motion
off (`shellstate`), 2026-11-22.

### UIKit: Method and limits

**Catalyst, not iOS.** Every row of the table is Mac Catalyst code on macOS, with
the Mac idiom (`UIDeviceFamily` 6 and the `UIUserInterfaceIdiomMac` keys that
Maps carries; `UIDevice.userInterfaceIdiom` reads 5). The scaled-iPad idiom of a
bare Catalyst bundle (idiom 1, window scaled to 77 %) is not measured. Whether
an iPhone or iPad uses the same timings is not verified.

**Two sources**, as decision T6 asks.

| Source | What it gives | What it cannot give |
|---|---|---|
| Own probe: a UIKit app on views we build. It reads every `CAAnimation` (class, duration, timing points, spring mass, stiffness, damping) and samples the presentation layer of every layer every 2 ms | The exact curve of position, size and opacity, and the public parameters when UIKit uses a `CASpringAnimation` or a `CABasicAnimation` | Anything drawn by AppKit outside the UIKit layers (popover window, menu, button press) |
| 60 fps recording (`record.swift`) of the probe, Maps, Weather and the desktop | The pixels the user sees, with the real frame times (`framedump.swift`) | Parameters; the frame step is 16.7 ms |

**Calibration of the probe.** A `CASpringAnimation` set by the probe itself
(mass 1 with stiffness 100 and damping 10, 333.33 and 36.515, 400 and 20)
matches the textbook spring within 0.003 of the travel. A spring with damping above critical (mass 3,
stiffness 1000, damping 500) moves exactly as a critically damped one: Core
Animation clamps it, as SwiftUI's `Spring(mass:stiffness:damping:)` does (it
reads `dampingRatio` 1.0). So every spring below is reported by natural
frequency `ω0 = sqrt(stiffness / mass)` in rad/s and damping ratio `ζ`.

**Words.** `t10`, `t50` and `t90` are the times after the first motion at which
the travel reaches 10 %, 50 % and 90 %. `settle` is the last time the value is
farther than 1 % from its end. A **fit** is a curve fitted to samples (a cubic
Bézier or a damped spring); it describes the motion and is not Apple's
parameter. A **read** is a public `CAAnimation` or `Spring` property. A
recording row is the blend progress of the frames (the projection of each frame
on the first-to-last difference), so a window with shadow or reflowing content
is approximate.

**Limits.**

- One run per row unless a range is shown. A first sheet or alert in a process
  stalls the main thread about 0.3 s before it moves; that latency is not part of
  the curve.
- A recording has 16.7 ms steps. The cross-check of push and pop against the
  recording agrees within 10 ms (t50 54 against 62 ms, t90 155 against 165 ms,
  settle 300 against 291 ms).
- The Hz of the display, the effect of Increase Contrast and the Reduce Motion
  setting on UIKit (it is off here) are not measured.
- The probe sources stay outside the repo; the files are named in
  [Reproduce](#uikit-on-mac-catalyst).

### UIKit: Motion table

Spring rows give `ω0` and `ζ`. For `ζ = 1`, SwiftUI's
`Spring(duration: 2π / ω0, bounce: 0)` has the same `ω0` (checked with the
`springmap` probe: duration 0.344 gives ω0 18.27, duration 0.274 gives 22.93).
A critically damped spring with `ω0` 18.26 has t10 29 ms, t50 92 ms, t90 213 ms
and settle 364 ms; with 22.93, 23, 73, 170 and 290 ms.

| Transition | Platform | Motion | Source | Reliability |
|---|---|---|---|---|
| **Push** (`UINavigationController`) | Mac Catalyst, Mac idiom | The new view slides in from the right edge, 700 pt over its width; the old view moves 30 % of the width to the left (-210 of 700 pt) on the same curve; a dimming layer fades 0 to 1 and an edge shadow 1 to 0 on it. Curve: critically damped spring, fit `ζ` 1.10, `ω0` 25.3 rad/s (rmse 0.004); t10 12, t50 62, t90 165, settle 291 ms. Bézier fit (0.26, 0.76, 0.26, 1.0) over 368 ms. The coordinator reports `transitionDuration` 0.35 s | Own probe: presentation-layer samples; `CAAnimation` read (a linear pacing animation with speed 0, so the curve is the animator's, not read); recording cross-check | Measured (curve is a fit) |
| **Pop** | Mac Catalyst | The same layers in reverse, same 0.35 s: spring fit `ζ` 1.17, `ω0` 27.8 (rmse 0.008); t10 13, t50 60, t90 159, settle 290 ms; recording t50 64, t90 177, settle 283 ms | Own probe and recording | Measured (fit) |
| **Sheet present** (`pageSheet`) | Mac Catalyst | `CASpringAnimation` on the card position: mass 3, stiffness 1000, damping 500, initial velocity 0, duration 0.5 s, settling 0.6 s (read). Behaves as `ζ` 1, `ω0` 18.26; the samples fit `ζ` 1.00, `ω0` 18.2 (rmse 0.0002); SwiftUI equivalent duration 0.344, bounce 0. A dimming layer runs beside it | Own probe: `CAAnimation` read and samples | Measured |
| **Sheet dismiss** | Mac Catalyst | The same spring read (mass 3, stiffness 1000, damping 500); fit `ζ` 0.99, `ω0` 18.2 (rmse 0.0005). Motion began about 0.28 s after the call in this run (main-thread work, not understood) | Own probe | Measured; the latency is unexplained |
| **Sheet detent change** (medium to large and back, `animateChanges`) | Mac Catalyst | `CASpringAnimation` on the card, its grabber and its height: mass 1, stiffness 333.33, damping 36.515, initial velocity 0, duration 0.506 s, settling 0.6 s (read); fit `ζ` 1.00, `ω0` 18.3 (rmse 0.0001); t10 29, t50 92, t90 213, settle 359 ms; card height 295 to 468 pt. Detents animated in the first sheet of a run; a second sheet in the same process came up at its large size and was not investigated | Own probe | Measured (one process) |
| **Popover** | Mac Catalyst | A second window drawn by AppKit; no `CAAnimation` in the UIKit layers. Present: about 0.2 s with 1 % overshoot, t10 24, t50 74, t90 136, settle 267 ms; Bézier fit (0.25, 0.08, 0.49, 1.16) over 209 ms. Dismiss: a fade, t50 16, t90 89, settle 133 ms | Recording of the probe | Measured (one run each, window shadow included) |
| **Menu** (`UIButton.menu`, pull-down) | Mac Catalyst | Open: the menu appears between two consecutive 60 fps frames (at most 16.7 ms). Close: a fade, t10 8, t50 52, t90 132, settle 183 ms; Bézier fit (0, 0, 0.35, 1) over 200 ms (rmse 0.009) | Recording of the probe | Measured (one run) |
| **Alert** (`UIAlertController`) | Mac Catalyst | Present: alpha 0 to 1 and scale 1.2 to 1 on one curve, fit `ζ` 1.00, `ω0` 22.9 (rmse 0.0001); t10 22, t50 72, t90 169, settle 285 ms; SwiftUI equivalent duration 0.274, bounce 0. Dismiss: alpha 1 to 0, no scale; t50 73 to 86, t90 170 to 182, settle 287 to 296 ms in two runs; fit `ζ` 0.9 to 1.0, `ω0` 18 to 23 | Own probe: samples (the layers carry no readable spring) | Measured (fit) |
| **Press** (`UIButton` filled, highlight on and off) | Mac Catalyst | Both changes happen inside one 60 fps frame (at most 16.7 ms); the face goes from (253, 0, 0) to (224, 5, 0). The button is drawn by AppKit; no `CAAnimation` | Recording of the probe | Measured (one run) |
| **Hover** (pointer over a `UIButton`, `UIHoverGestureRecognizer` fires) | Mac Catalyst | No animation and no pixel change in about 2 s of hover | Recording of the probe | Measured (one run); the pointer effects of iOS are not shown on the Mac |
| **List insert and remove** (`UITableView`, styles `.automatic`, `.fade`, `.left`, `.top`) | Mac Catalyst | `CABasicAnimation`, 0.3 s, timing function cubic Bézier (0.42, 0, 0.58, 1) (ease in-out, points read). Rows below move 60 pt (one row) on `position`; `.fade` adds opacity 0 to 1 (remove: 1 to 0); `.left` adds a slide of the table width (700 pt) and opacity; `.top` moves the new row from above. Insert and remove use the same duration and curve; measured settle 264 to 275 ms | Own probe: `CAAnimation` read and samples | Measured |
| **Weather: sidebar collapse** (the toolbar button) | Mac Catalyst (Weather links UIKit, E2) | About 0.38 s: t10 10, t50 100, t90 242, settle 383 ms; Bézier fit (0, 0.13, 0.55, 1) over 354 ms (rmse 0.017). The content reflows in the same frames, so this mixes sidebar width and content. Re-opening was not captured | 60 fps recording of Weather | Measured (one run, approximate) |
| **Maps: card page open** (the Favourites guide, from the home card) | Mac Catalyst (Maps links UIKit, E2) | t10 31, t50 110, t90 374, settle 533 ms: a fast first 100 ms, then a long tail; fits are poor (rmse 0.015 to 0.025) | 60 fps recording of Maps | Measured (one run, approximate) |
| **Maps: card page close** (the X) | Mac Catalyst | t10 8, t50 80, t90 199, settle 350 ms; spring fit `ζ` 1.02, `ω0` 17.7 (rmse 0.025), the same family as the sheet spring | 60 fps recording of Maps | Measured (one run, approximate) |
| Sheet detent drag, interactive pop, rubber band, card drag of Maps | Mac Catalyst | Not measured: the pointer driver sends no drag | none | **Unmeasured** |
| Popover or alert with Increase Contrast or Reduce Motion on | Mac Catalyst | Not measured | none | **Unmeasured** |

Whether Maps and Weather draw these with `UIView` animation or with SwiftUI is
not verified (roadmap, Not verified). The recordings of Maps and Weather were
deleted after the numbers were taken.

### UIKit: What the table says

1. **Every measured UIKit motion is critically damped or near it.** The sheet,
   the detents, the alert and (by fit) the push and pop are springs with
   `ζ` of 1 and `ω0` from 18 to 28 rad/s. Only the popover overshoots, by 1 %.
   None is a duration with a cubic ease.
2. **The kit's `Spring` is not that spring.** With `bounce` 0 it is
   `ease_out`, `1 - (1 - t)^3`, over `duration` ([animation.rs](../../crates/bk/src/animation.rs)).
   At 250 ms that reaches 10 %, 50 %, 90 % and 99 % at 9, 52, 134 and 196 ms; the
   critical spring with `ω0` 18.26 reaches them at 29, 92, 213 and 364 ms. The
   kit starts faster and stops harder.
3. **Velocity matters.** The detent spring has initial velocity 0 and no
   interruption was measured; whether UIKit carries velocity when a transition
   is reversed mid-way is not measured.
4. **Three transitions are not springs.** List rows use ease in-out, 300 ms; a
   press and a menu open take no time; a hover takes no time.
5. **Reduced motion** is not measured for UIKit. The kit already maps it to 0 ms
   (`use_reduced_motion`).

### UIKit: Proposed tokens

None is added to `crates/ctdesign/tengen/tokens.json`. The roadmap's option O3
(a), beside the existing `duration` tokens, fits, and nobody edits that file now.
But `ctdesign/src/lib.rs` and `components.json` are edited by another session at
the time of writing, `build.rs` generates the constants from the file, and the
spring model (O2) is the decision of phase U2, so a token of `ω0` or `ζ` would fix
the model before it is chosen. The proposal for U2 to enter, with the SwiftUI
equivalent of each spring (Mac Catalyst values, not iOS):

| Token | Value | Source row |
|---|---|---|
| `duration.sheet` spring | `ω0` 18.26, `ζ` 1 (SwiftUI duration 0.344, bounce 0) | Sheet, detent |
| `duration.alert` spring | `ω0` 22.9, `ζ` 1 (duration 0.274, bounce 0) | Alert present |
| `duration.push` spring | `ω0` 25, `ζ` 1 (duration 0.25, bounce 0); parallax 0.3 of the width | Push, pop (fit) |
| `duration.list-row` | 300 ms, cubic Bézier (0.42, 0, 0.58, 1) on Catalyst; the token now holds macOS SwiftUI's 248 ms ([containers](#rows-selection-outline)) | List insert and remove |
| `duration.popover-in` | 210 ms, Bézier (0.25, 0.08, 0.49, 1.16) | Popover (fit) |
| `duration.popover-out` | 120 ms, fast ease out | Popover dismiss (fit) |
| `duration.menu-close` | 200 ms, Bézier (0, 0, 0.35, 1) | Menu |
| `duration.menu-open`, press, hover | 0 ms | Menu, Press, Hover |
| `duration.launcher-open`, `-close` | 100 ms and 80 ms (t90 81 and 64 ms) | Spotlight |

### UIKit: Scroll

**What was driven.** A Mac Catalyst `UIScrollView` (700 x 500 pt, Mac idiom) and an
`NSScrollView` of the same size, fed with continuous scroll events that carry a
gesture phase (began, changed, ended), posted with `CGEvent` at 8 to 10 ms steps
(`wheel` in `~/src/probes`). `UIScrollView` turns them into a pan: it calls
`willEndDragging` with a velocity and a target, then decelerates by itself. The
sample is `contentOffset` read every millisecond in the process
(`uikitscroll.swift`, `appscroll.swift`, `scrollfit.py`). A mouse drag does not
pan a Catalyst scroll view (the touches arrive as `indirectPointer` and the pan
ignores them), a finger path cannot be posted, and the system generates the
momentum of a real trackpad, so **the touch path of iOS and the momentum of a real
trackpad are not measured**. The recordings of Weather were not made.

**Deceleration** after a release at velocity `v` (points per millisecond, the
`velocity` of `willEndDragging`), four flicks:

| `v` (pt/ms) | 0.70 | 2.00 | 4.64 | 13.11 |
|---|---|---|---|---|
| Stop distance `D` (pt) | 97.0 | 396.6 | 1218.2 | 4868.5 |
| `D / v^(4/3)` | 157.5 | 157.5 | 157.5 | 157.5 |
| Duration `T` (ms) | 559 | 797 | 1050 | 1489 |
| `4 D / v` (ms) | 558 | 794 | 1051 | 1486 |

1. The target UIKit reports equals the stop (within 1 pt), and
   `D = 157.5 v^(4/3)` holds exactly: the distance is **not** linear in the
   velocity. An exponential with the documented rate 0.998 would give
   `D = 499 v`, 997 pt for the 2.00 flick instead of 397.
2. The path is a quartic ease-out, `y(t) = D (1 - (1 - t/T)^4)` with
   `T = 4 D / v`, so the speed at the release is exactly `v` and the motion stops
   at `T`. At 0.1, 0.2, 0.5 and 0.8 of `T` the three recorded runs read
   0.35, 0.60, 0.93 and 1.00 of `D` (the model: 0.34, 0.59, 0.94, 1.00); the
   rmse of the model is 0.5 to 1.8 % of `D`, under the 0.056 floor.
3. `decelerationRate` has **no effect** on this path: `.fast` gave
   `D / v^(4/3)` 157.5 as well (0.80 pt/ms to 116 pt, 2.58 to 557, 7.86 to 2463).
   The rate 0.998 is only reported by `willBeginDecelerating`.

**Rubber band** while the finger moves beyond an edge (`contentSize` 900 in a
500 pt view, the pan moves 1:1 inside): an input of 240, 600 and 1800 pt gives an
overscroll of 16, 39 and 103 pt on `UIScrollView`, 41 pt for 600 on
`NSScrollView`. The three UIKit points fit
`over = d (1 - 1 / (1 + c x / d))` with `d` the view height (500) and `c` 0.069,
0.071 and 0.072: **`c` = 0.07**, not the 0.55 often quoted for iOS touch. One view
size was measured, so `d` is the view length by assumption.

**Return** after a release beyond the edge (no velocity: the finger stopped):
a critically damped spring, `over(t) = o0 (1 + w t) e^(-w t)`, `w` 10.5 to 11.5
rad/s on UIKit and 12.0 on AppKit, rmse 0.02 to 0.05 of `o0`; a power ease-out
fits worse (0.05 to 0.075) and an exponential much worse (0.09 to 0.12). It
settles in 0.4 to 0.6 s.

**Edge hit while decelerating** (the content is 900 high, the release at 2.85
pt/ms, 112 pt from the end): the motion reaches the edge at about 2.5 pt/ms,
overshoots 23 pt at 75 ms and returns by `over(t) = u t e^(-w t)` with `w` 13 and
`u` 0.83 pt/ms (checked at 0.12, 0.25 and 0.30 s after the hit, within 1 pt): the
band takes **0.30 to 0.33 of the arrival speed**. Overshoot is `u / (w e)`.

**Pull to refresh** (`UIRefreshControl` on the Catalyst scroll view, 900 pt content,
rest offset -32): `valueChanged` fires while the finger is still down, when the
stretch reaches about 81 pt (offsets -104 and -113 straddle it); the adjusted top
inset grows by 60 (32 to 92) and the content settles on it, 60 pt down, in about
0.4 s as the return spring (from 96 pt at the release). With the control the pull
is looser than the band above: an input of 120 and 240 pt gave 63 and 72 pt, 600
pt gave 96 pt (the first 5 events jump to about 55 pt), and the stretch past the
held edge is the stiff band again. Three pulls only; the mapping is not fitted.

**Model for the kit** (`crates/bk/src/scroll_physics.rs`, [Scrolling](../barrierkit/05-controls.md#scrolling)):

| Constant | Value | Source |
|---|---|---|
| Stop distance | `157.5 v^(4/3)` pt, `v` in pt/ms | deceleration |
| Curve and duration | `D (1 - (1 - t/T)^4)`, `T = 4 D / v` | deceleration |
| Rubber band | `d (1 - 1 / (1 + 0.07 x / d))` | rubber band |
| Return | critically damped, `w` 12 rad/s | return, edge hit |
| Velocity into the band | 0.3 of the arrival speed | edge hit |
| Smallest fling | 0.05 pt/ms (50 pt/s, Freya's) | not measured |
| Refresh | trigger 80 pt, hold 60 pt | pull to refresh |
| Band of the pull to a refresh | 0.5 (the iOS touch constant; not fitted) | not measured |

The values are `scroll-physics` in `components.json` and
`ctdesign::SCROLL_PHYSICS`.

Not measured here: the loose band of the pull to refresh (three pulls only), the minimum velocity that starts a deceleration, the
velocity window that UIKit averages for the release, a horizontal axis, two
view sizes, `UIRefreshControl` on the Mac, and the same flick through a real
trackpad (the Mac adds its own momentum events, so on the kit's macOS runner a
release already follows the system's momentum).

### UIKit: Not measured and not verified

- Any iPhone or iPad value; the scaled-iPad idiom; Reduce Motion, Increase
  Contrast and a 120 Hz display.
- Interruption and velocity: a push reversed mid-way, a sheet dragged between
  detents, a pop by edge swipe.
- Whether a second sheet in one process drops its detents, and the 0.28 s
  latency of the sheet dismiss.
- Maps and Weather beyond the three transitions above, and which of them use
  SwiftUI inside.
- The touch path of `UIScrollView`, the system momentum of a trackpad, and Weather's
  scroll: [section 6](#uikit-scroll) lists what was measured through posted scroll events.
- Every Malaysia row marked unverified in [the comparison](#uikit-on-mac-catalyst).
