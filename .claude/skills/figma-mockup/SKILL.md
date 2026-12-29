---
name: figma-mockup
description: Create, update or redesign a detailed Figma mockup of a BarrierKit app or of the kit's own controls, structured like Apple's UI kit and drawn from the real code. Use it before making a mockup, a design proposal or a comparison with macOS in Figma.
---

# Figma mockups

**Goal:** a Figma file that shows an app or the kit as the code draws it,
detailed enough to design on.
**Scope:** from a request to a Figma page made of editable layers. It starts
at the code and ends when the page passes the checks below.
**Reader:** an AI agent. Claude Code loads it as the `figma-mockup` skill;
another agent reads this file first.
**Input:** what to draw, the job and the commit. **Output:** the Figma page,
its `mockup.json`, and a report of what is simulated and what was not checked.

The code wins: where the mockup and the code differ, the mockup is wrong. A
proposal is the one exception: the mockup comes first, and the code follows
once the person approves it.

## Files

| File | What it does |
|---|---|
| [`layers.md`](layers.md) | The format of `mockup.json` |
| [`builder.js`](builder.js) | Turns layers into Figma nodes |
| [`mount.js`](mount.js) | Makes the variables, text styles, components, scenes and prototype links, and replaces only what it made before |
| [`pack.js`](pack.js) | Writes a local Figma plugin from `mockup.json` |
| [`test.js`](test.js) | Runs that plugin against a stand-in for Figma's API |

They need Node and nothing else; run them in this folder. The plugin runs from a local folder, so it
needs no Figma connector and no network.

## Structure of the Figma file

One file per product. Pages in this order; leave out a page that would be
empty.

1. **Cover:** product, commit, date and what was not checked.
2. **Foundations:** colors, materials, text styles, spacing, radii, shadows
   and symbols. The values come from the tokens in the code
   ([chapter 4](../../../docs/barrierkit/04-appearance-and-tokens.md)).
3. **One page per family of controls,** with Apple's names: Alerts, Buttons,
   Color Wells, Combo Boxes, Dialogs, Disclosure Controls, Forms, Group Boxes,
   Image Wells, Menus, Notifications, Pop-up and Pull-down Buttons, Popovers,
   Progress Indicators, Scrollbars, Search Fields, Segmented Controls,
   Sidebars, Sliders, Steppers, Text Fields, Titlebars and Toolbars, Toggles,
   Tooltips, Windows. A control macOS does not have goes last, marked "own".
4. **One page per app,** with every section, menu, sheet and alert, linked as
   a prototype.
5. **Proposals:** one page per proposal.
6. **Changes:** date, commit and what changed.

Each control is one component set. Use only the properties the code has:

| Property | Values |
|---|---|
| Size | mini, small, regular, large, extra large |
| State | normal, hover, pressed, focus, disabled |
| Window | active, inactive |
| Value | off, on, mixed |
| Surface | content, glass |

Light and dark are two pages, each with its own color variables.

Each screen is made of named, editable layers and of instances of the
components. A picture of the whole screen is never the result; images are
for photos, wallpapers and app icons only. Draw every state the code can
show: empty, loading, full, error, no permission, offline, and the service
or the device missing.

## Steps

1. **Settle the request.** Ask only for what is missing and changes the
   result.

   | Question | Answers |
   |---|---|
   | What | the kit, a whole app, one section or one control |
   | Job | create, update, propose or compare |
   | Commit | the exact one; the last pushed one by default |
   | Appearance | light, dark or both |
   | Language | one of the app's `i18n` languages |

2. **Take the inventory from the code.** List every control, screen, menu,
   sheet, alert and state. This list is what "complete" means. Name each
   control as the [glossary](../../../docs/barrierkit/20-glossary.md) does.
3. **Write the layers.** Build the app with the kit's `mockup` feature and
   run it with `BARRIERKIT_MOCKUP` naming a folder:

   ```sh
   BARRIERKIT_MOCKUP=/tmp/counter cargo run -p bk --features mockup --example counter
   ```

   An app of its own takes `--features bk/mockup`. After each layout the kit
   writes there `mockup.json`, as [`layers.md`](layers.md) says, and one PNG
   per scene. Each window and each open popup is one scene, named by its
   title, and the file keeps the last layout of each. Without the variable
   the feature does nothing.

   - **One run, one state.** For another section, sheet or state, bring the
     app to it, run again into another folder and join the files: the
     scenes one after another, `components`, `svgs` and `images` by id.
   - **Out of sight.** The app needs a real window. On Linux run it in a
     headless compositor (`WLR_BACKENDS=headless WLR_RENDERER=pixman sway`).
   - **On Linux for symbols.** The kit's own drawings are vectors. A symbol
     that macOS draws itself comes out as an image there.
   - **Add by hand** `font`, `colors`, `texts` and the links (`go`, `open`,
     `back`, `close`): the kit does not write them.

   A screen that needs a service or a device that is missing is drawn with
   stand-in data, and the report says so. Use invented names, never the
   person's own data.
4. **Look at every PNG.** Draw again what came out empty, dimmed or in the
   middle of an animation.
5. **Check the components.** The kit makes one component of each piece
   that repeats and of each control whose value it knows, and names the
   variants `Control/Value=on, State=normal`, with `Label` or `Size` when
   two share both. After joining files, name again the ones that are one
   control: `Toggle` from one run and `Toggle` from another are two variants.
6. **Pack and test.**

   ```sh
   node pack.js mockup.json plugin
   node test.js mockup.json
   ```

   The test builds every scene against the stand-in and fails on a missing
   component, vector, image or link target. `node test.js` alone checks the
   tools themselves.
7. **Run it in Figma.** Open the file, then Plugins ▸ Development ▸ Import
   plugin from manifest…, choose `plugin/manifest.json` and run it. This uses
   the person's screen: ask first. The plugin saves a version, builds the
   page and tells what it made. If it fails, it leaves the page as it was.
8. **Compare.** In Figma, check one scene of each family against its PNG:
   sizes, colors, text and that the links open the right scene. Fill the
   Cover and Changes pages.
9. **Report.** Give the link, what is simulated, what was not checked and
   every text the plugin reported as off by more than 3 pt.

## By job

| Job | What changes |
|---|---|
| Create | Every step |
| Update | Compare the inventory with the commit on the Cover. Draw again what changed; all of it when the kit changed. The plugin replaces the layers it made and leaves the person's own layers alone |
| Propose | A new page, never the main mockup. Show the scene as it is today, one mockup per option, what each one costs, and what macOS does. No code before the person approves |
| Compare | Put each control beside the real macOS control with the same text, size and state. Where Apple's UI kit and the running macOS differ, the running macOS wins. Each row says the kit's value, macOS's value, how much it shows and where the number comes from: measured, code, documentation or by eye |

Measured values of macOS live in
[`docs/research/macos-control-metrics.md`](../../../docs/research/macos-control-metrics.md).

## Limits

- Apple's UI kit is a reference for measurements. Do not copy its drawings or
  SF Symbols into a mockup or into a repository. Its license is the person's
  to accept.
- Capturing opens no window on the person's screen, plays no sound, prints
  nothing and signs in to no real account.
- The font named in `mockup.json` must be installed in Figma with the styles
  Light, Regular, Medium, Semi Bold, Bold, Extra Bold and Italic.

## Done when

- Every item of the inventory is in Figma, or in the report with the reason
  it is not.
- `node test.js mockup.json` passes and step 8 was done in Figma.
- The Cover names the commit.
