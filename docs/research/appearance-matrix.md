# Appearance matrix: light and dark, with blur and without

**Goal:** know how each surface looks in light and dark, with the system's blur and with Reduce Transparency on, and how far it is from SwiftUI or AppKit.
**Scope:** macOS arm64, the kit's examples (`crates/bk/examples`) against probes in `~/src/probes`, measured 2026-11-22 at scale 1 on a 2560 x 1440 display.
**Reader:** whoever changes a material, a glass, a title bar or a popup in `platform/macos/`.
**Input:** a Mac in an unlocked session, `cargo build -p bk --examples`, `~/src/probes`, numpy and Pillow.
**Output:** the share of pixels that differ per element, in each cell, and the ceiling each one is held to.

## Steps

1. Light and dark are per process: the probe sets `NSAppearance`, the kit reads `appearance.domain` from a temporary `MALAYSIA_CONFIG_DIR`. No system setting changes.
2. Blur is the system's default. Reduce Transparency is the system's switch: the script reads it, refuses to run when it differs from `--transparency`, and never changes it. The user turns it on and off in System Settings > Accessibility > Display.
3. Run `scripts/appearance-matrix.py --transparency blur`. It opens each probe and each example as an app bundle, captures their windows (`screencapture -l`, through the sRGB profile) and prints the share of pixels that differ by more than 8 levels, per element. A window that is not key (its red light is gray) is captured again.
4. With Reduce Transparency on: start `--live-capture DIR` before the flip (it waits for the user, then captures the same running examples again), then run `scripts/appearance-matrix.py --transparency rt --live-compare DIR` as one batch. Ask the user to turn the switch back off.

## Cells

| Surface | Probe | Example | Elements |
|---|---|---|---|
| Notes, title bar drawn by the kit (`Plain`) | `csdtwin` | `notes_sidebar plain` | lights, sidebar toggle and rows, title, toolbar group, edges, empty state |
| Notes, native lights (`HiddenTitleBar`) | `csdtwin` | `notes_sidebar hidden-title-bar` | the same |
| Toolbar glass over scrolling rows | `glasstwin` | `glass_toolbar` | toolbar group, title bar veil, rows |
| `GlassContainer`, regular and clear | `glasscontainer` | `glass_container` | the two pairs, rows |
| Popover and its arrow | `matrixpopups popover` | `popups` | arrow, body |
| Sheet and its veil | `matrixpopups sheet` | `popups sheet` | sheet, veil |

## Blur, light and dark (2026-11-22)

| Surface | Element | Light | Dark | Ceiling | Cause of what is left |
|---|---|---|---|---|---|
| Notes, both frames | lights (`Plain`) | 8.3 | 10.9 | 12 | the kit draws its own lights; with native lights (`HiddenTitleBar`) 0.0 |
| | sidebar toggle | 23.5 | 20.5 | 26 | the toggle has no ring; the glass of SwiftUI's capsule |
| | sidebar rows | 7.5 | 7.7 | 10 | icon badges and glyph weight |
| | title | 9.0 | 8.6 | 11 | glyph weight (SF Pro against Inter) |
| | toolbar group | 13.9 | 13.9 | 16 | glass lens and rim |
| | backgrounds and the edge under the title bar | 0.0 | 0.0 | 1 | |
| | empty state | 3.0 | 3.0 | 5 | |
| Toolbar glass | toolbar group | 64 | 99 | 100 | see below |
| | title bar veil | 99 | 99 | 100 | see below |
| | rows | 10.1 | 10.1 | 12 | SwiftUI draws a scroller the kit does not |
| `GlassContainer` | regular pair | 30 | 27 | 32 | the glyph ink of `IconButton` and the lens highlight; varies between runs with the key state |
| | clear pair | 16 | 28 | 30 | the same |
| Popover | arrow | 23 | 24 | 26 | the probe's button is wider and has a focus ring inside the arrow's box; below the button 0.0 and 2.0 |
| | body | 4 | 4 | 6 | the label sits 33 px lower in the probe; the glass is the same (254 light, 60 dark) |
| Sheet | sheet and veil | 0.0 | 0.0 | 2 | |

## Reduce Transparency on (2026-11-22)

Measured with the system switch on, turned on by the user for one batch (`--transparency rt --live-compare`).

| Surface | Element | Light | Dark | Ceiling | Cause of what is left |
|---|---|---|---|---|---|
| Notes | sidebar background | 0.0 | 0.0 | 1 | was 100% before the token change below |
| | toggle, rows, title, toolbar group, lights | 17, 8, 9, 11, 8 | 22, 9, 9, 17, 11 | as blur (toolbar group 18) | as in blur |
| Toolbar glass | toolbar group | 25 | 74 | 76 | dark: SwiftUI's capsule is 51, the kit's was 63 (changed to 51; not measured again, the switch was off by then) |
| | title bar veil | 17 | 17 | 20 | the veil is a solid white band; SwiftUI's is 52 deep, the kit's 96 |
| | rows | 4 | 4 | 6 | the scroller |
| `GlassContainer` | pairs | 29 | 29 | 32 | the kit's solid is the media material tint (dark); SwiftUI's is light |
| Popover | arrow, body | 23, 4 | 60, 86 | as blur | measured with the kit's own popover; the `NSPopover` (2026-11-23) follows the switch itself and was not captured |
| Sheet | sheet and veil | 0.0 | 0.0 | 2 | |

- **Sidebar and toolbar group.** With the switch on, SwiftUI's window sidebar is `#f7f7f7` in light and `#141414` in dark (blur: `#ededed`, `#262626`), and its toolbar capsule `#ffffff` and `#333333` (kit: 252 and 63). `sidebar-bg-reduced` and `toolbar-glass-bg-reduced` in `tokens.json` replace the flattened translucent colors in the `_OPAQUE` constants. The notes twin went from 56 to 100% differing in the sidebar to 0.0%.
- **Dark title bar.** Under the switch SwiftUI's dark title bar is 30, the window color; the kit's is 38. Not changed.

## Live path

`scripts/appearance-matrix.py --live-capture DIR` opens four kit examples, captures them, waits for the user to flip the switch and captures them again in the same processes (the kit hears `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`); `--live-compare DIR` compares those captures with fresh ones.

| Example | Blur to Reduce Transparency | Reduce Transparency to blur |
|---|---|---|
| Notes with native lights | the sidebar, the toggle and the toolbar group follow (0.0% against a cold start); the rows and the lights differ by 35% and 20% because the window was not the key window | not captured |
| Popover | follows (0.0 and 1.9%) | not captured |
| Toolbar glass | **the veil is missing**: the native veil goes and the kit's solid one does not appear (84% against a cold start) | follows: the veil and the glass come back |
| `GlassContainer` | **the glasses disappear**: the native ones go and the Skia ones do not appear | not captured |

The cause of the first direction is not found: the same code draws the solid veil in a cold start, and the reverse direction works. It needs the system switch to reproduce (the macOS runner does not watch `appearance.domain`). Open.

## What the numbers say

- **Sheet veil.** AppKit already veils the window under `beginSheet`: the kit drew its own scrim over it, so a light parent was 184 where AppKit's is 204. The kit now draws no scrim when the platform veils (`Host::native_sheets`, `NativeSheets`). Sheet and veil are 0.0% in light and dark.
- **Toolbar glass.** SwiftUI's scroll-edge effect under a toolbar is hard and as deep as the bar (52 px, an 8 px blend); `TopGlass` is the full-screen bar glass of Malaysia, soft and 96 px deep (`FULLSCREEN_GLASS`). A window-toolbar variant of `TopGlass` (hard edge, depth of the title bar) is not built. In dark the kit's veil is also lighter (143 against 116 over the red row). Held at a ceiling until then.
- **Popover.** The popover of macOS 26 is Liquid Glass, and `NSGlassEffectView` takes no arrow. The kit now shows a real `NSPopover` with its Metal layer, clear, as the content view (2026-11-23): body and arrow match the probe and a SwiftUI `.popover` (`~/src/probes/swiftpopover`) in both appearances. Measured with the kit forced to light by `RESONANCE_APPEARANCE=light` (`~/src/probes/resonance/libdump.dylib`): the kit's `appearance.domain` no longer sets its scheme on macOS (ADR 0114), so the script's own light cell captures a dark kit. Reduce Transparency is AppKit's and was not measured again.
- **GlassContainer.** With the media `RoundButton` the glass was doubled (the button paints its own); `IconButton` is the SwiftUI twin of the probe. What is left is the ink and the lens.

## Not in the matrix

| Surface | Why |
|---|---|
| Sidebar vibrancy, any window that shows what lies behind it | The material blurs the screen behind the window, and the Mac in use keeps an always-on-top app there: a backdrop window cannot go behind the compared windows. The material is the same `NSVisualEffectView` on both sides by construction |
| Menus | The kit's menus on macOS are the Dock-style `MenuView`, not `NSMenu`: its shape is the popover's `Menu` shape |
| Tooltips | They need a hover; `~/src/probes/tooltip.sh` does it and the kit's `.help` has no equivalent driver yet |
| Title bar `TitleBar` (SSD) | The native bar is taller than the twin's full-size content: the sizes differ |
