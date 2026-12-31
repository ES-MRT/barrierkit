# Documentation images

**Goal:** know where each image of the BarrierKit chapters comes from.
**Scope:** the folders under `docs/barrierkit/assets/`. Which chapter
shows each image is in that chapter.
**Reader:** whoever updates the documentation after changing how the kit looks.
**Input:** none. **Output:** images that are real renders of the kit, never
retouched.

## Folders

| Folder | Holds | Produced by |
|---|---|---|
| `examples/` | One picture per program of [the examples](../examples/README.md), in use | Each program, as [below](#take-the-picture-of-an-example) |
| `controls/` | One picture per control of [Interactive elements](../examples/interactive-elements.md), and `color-panel`, which the well of `color_picker` opens | `cargo run -p bk --example control_gallery -- <name>` |
| `window-designs/` | One window per design of [9. Titlebars](../09-titlebars.md#each-design-and-its-code) | `window_designs -- <name>`, and `notes_sidebar` for `sidebar` |
| `pieces/` | One row of frames per animation of the chapters | The program of the same name while it moves, one capture of the screen after another |
| `compositor/` | The same program with the compositor's glass and without it ([why](../compositor-effects.md)) | `glass_effect` and `glass_toolbar` in Malaysia and in plain Sway; `sidebar` is a cut of the whole screen |
| `focus-mode/` | A window, the same in full screen, and with the menu bar down ([Focus mode](../focus-mode.md)) | `full_screen`, the whole screen |
| `states/` | The picture that [`pasteboard.rs`](../../../crates/bk/examples/pasteboard.rs) copies; no page shows it | An old render of the kit |
| `brand/` | The BarrierKit banner, as SVG | Drawn by hand |

All of them but `brand/` and `states/` were taken in Malaysia, in Light, with its own wallpaper. The windows
use the default appearance: the lights take their color from the wallpaper
([9](../09-titlebars.md#color)).

## Take the picture of an example

1. Log in to Malaysia, in Light, and open the program:
   `cargo run -p bk --example counter`.
2. Bring it to the state its page describes: press the button, type the name. Use
   invented names, never your own.
3. Press Alt+Print and click the window. Malaysia saves it alone, with its shadow on a
   clear background.
4. Turn it into `docs/barrierkit/assets/examples/counter.webp`:

   ```sh
   cwebp -q 84 -m 6 screenshot.png -o docs/barrierkit/assets/examples/counter.webp
   ```

5. Write in its page what the picture shows, in words, for a person who cannot see it.
