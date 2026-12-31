# Tools for AI agents

An AI agent such as Claude Code can design, write, translate and check a BarrierKit
app for you. The kit carries its own guides for them, so the agent works from the
real names of the kit and does not invent any.

## Use it

### Which tool for what

| You want to | Use | You get |
|---|---|---|
| Write or change an app | [`barrierkit-app`](#write-an-app) | Rust that builds |
| See an app before it exists, or redesign one | [`figma-mockup`](#draw-it-in-figma) | A Figma page with layers you can edit |
| A quick picture of a window | [An HTML page](#draw-it-as-a-web-page) | One HTML file with the colors and sizes of the kit |
| Bring a SwiftUI app | [`swift-to-bk`](#translate-a-swiftui-app) | A Rust program and a list of what is missing |
| Change the kit itself | [The five agents](#change-the-kit) | Research, a change and its checks |
| Know whether an app or the kit is well made | [An audit](#audit-an-app-or-the-kit) | A list of problems with their proof |
| Try the finished app | [Malaysia's tools](#let-an-ai-use-the-app) | An agent that opens it and presses its buttons |

### Start

1. Clone BarrierKit beside your app.
2. Open the agent in the folder of your app and give it the kit too:

   ```sh
   claude --add-dir ../barrierkit
   ```

   Claude Code then loads the guides by itself. To work on the kit, open it in the
   folder of the kit; nothing more is needed.
3. For another agent, begin with this sentence: *Read
   `../barrierkit/.claude/skills/barrierkit-app/SKILL.md` and follow it.*

### Write an app

1. Say what the app does, not how to build it. Name the windows, what each one shows
   and what happens when a person presses something:

   > Write a reading list. A window with a sidebar with three places: All, Unread and
   > Finished. The list shows title and author. A plus button in the bar opens a sheet
   > with two fields. Ctrl+Shift+N does the same. Remember the list after quitting.

2. The agent follows the steps of [`SKILL.md`](../../.claude/skills/barrierkit-app/SKILL.md):
   it thinks of the SwiftUI version, looks up each name in the
   [glossary](20-glossary.md), starts from the nearest [example](examples/README.md) and
   builds.
3. Ask for the answers of the [checklist](../../.claude/skills/barrierkit-app/checklist.md).
   They say what it ran and what it could not.
4. Open the app and use it. An agent that cannot see a window has not checked how it
   looks.

| If the answer has | Say |
|---|---|
| A color or a size as a number | Use `Palette`, a `Role` and the `SPACE_*` sizes (hard rule 2) |
| A control made from `rect()` | Look for the kit's control in the glossary (hard rule 5) |
| Text written in the code | Put it in `i18n/` and read it with `tr!` (hard rule 3) |
| A name that does not build | Look it up in the glossary; do not guess |

### Draw it in Figma

The agent does not draw from memory. The app runs, the kit writes down every layer it
drew, and a local plugin makes them again in Figma: real text, real vectors and
components with their states.

1. Ask, for example: *Make a Figma mockup of the settings window, light and dark.* The
   agent follows [`figma-mockup`](../../.claude/skills/figma-mockup/SKILL.md).
2. It runs the app with a folder to write in. You can do the same by hand:

   ```sh
   BARRIERKIT_MOCKUP=/tmp/counter cargo run -p bk --features mockup --example counter
   ```

   The folder gets one PNG for each window and `mockup.json`, with every layer.
3. It turns them into a plugin and tests it without Figma:

   ```sh
   cd .claude/skills/figma-mockup
   node pack.js /tmp/counter/mockup.json /tmp/counter/plugin
   node test.js /tmp/counter/mockup.json
   ```

   It ends with how many scenes, components and links it made. The test cannot measure
   letters, so "texts off by more than 3 pt" means nothing here; in Figma it does.

4. In Figma, choose **Plugins ▸ Development ▸ Import plugin from manifest…**, pick
   `/tmp/counter/plugin/manifest.json` and run it. It saves a version first, makes the
   page and leaves your own layers alone.
5. Compare one scene with its PNG.

For a **proposal** the order is the opposite: first the mockup, with the window as it is
today beside each option; the code, after you choose.

### Draw it as a web page

For a picture to talk about, in a claude.ai artifact or in a browser. Ask: *Draw this
window as an artifact, following `docs/barrierkit/artifacts.md`.* Every color and size
comes from [`tengen.css`](tengen.css), so it looks like the kit, but it is only a
picture: no control works.

[Artifacts](artifacts.md) has the rules.

### Translate a SwiftUI app

On a Mac with Xcode:

```sh
python3 -I scripts/swift-to-bk/translate.py MyApp.swift > src/main.rs
```

It reads one file and writes one program. What it cannot translate becomes a `TODO`,
and the list of them is at the end. The program builds also with some left. Give that
list to the agent: *Finish the TODOs, with the `barrierkit-app` skill.*

[`swift-to-bk`](../../scripts/swift-to-bk/README.md) says what it reads, and
[Programs translated from SwiftUI](examples/translated.md) shows five results.

### Change the kit

In the folder of the kit, Claude Code has five agents. You do not call them by hand:
ask for the work and say which one leads.

| Agent | Does | Changes files |
|---|---|---|
| `researcher` | Finds how Apple, GTK and Wayland solve it, with links | No |
| `the-senior` | Doubts a plan or a change before it goes in | No |
| `builder` | Large work with many steps | Yes |
| `executor` | A small, clear change | Yes |
| `scout` | Searches and lists | Only what you ask |

The usual order is `researcher`, then `the-senior`, then `builder` or `executor`. All of
them follow [`AGENTS.md`](../../AGENTS.md).

### Audit an app or the kit

An audit looks for problems and proves them. It changes nothing.

1. Let the machine speak first. In an app:

   ```sh
   cargo clippy -- -D warnings
   cargo fmt --check
   cargo test
   ```

   In the kit, `./dev.sh check` runs all of its own, and `./dev.sh advisories` asks for
   known problems in the libraries.
2. Ask for the rest: *Audit this app against
   `.claude/skills/barrierkit-app/checklist.md`. For each problem give the file, the
   line, a case where it goes wrong and the smallest fix. Change nothing.*
3. Ask for proof of each one: a test that fails, or a command and what it printed. An
   agent can be sure and be wrong; drop what it cannot show.
4. Choose what to fix, and only then let it write.

| Script of `./dev.sh check` | Finds |
|---|---|
| `check-design-tokens.sh` | A color, a radius or a time written as a number |
| `check-layers.sh` | A part of the kit that uses one above it |
| `check-links.sh` | A link in the documentation that goes nowhere |
| `check-recipes.sh` | An example without its page or its picture, a program in a page that is not a real file, or code of [Interactive elements](examples/interactive-elements.md) that no program has |
| `check-render-loop.sh` | A new version of Freya whose drawing loop the kit's copy does not follow yet |
| `check-platform-cfg.sh` | System code outside `platform/` |
| `check-client-only-deps.sh` | A library that must not reach an app, such as the server half of Wayland |

### Let an AI use the app

Every control of the kit has a name for screen readers, and an agent can use the same
names. Inside [Malaysia](https://github.com/ES-MRT/malaysia), with its Assistant turned
on, an agent opens your app, reads what is in the window and presses a button by its
name. It needs no picture and no coordinates.

1. Give a name to what has none, as in
   [Describe a window to a screen reader](examples/layout.md#describe-a-window-to-a-screen-reader).
2. Connect the agent as
   [Malaysia's guide](https://github.com/ES-MRT/malaysia/blob/the-culling-branch/docs/ai-tools.md)
   says.
3. Ask: *Open my app, press Add one three times and tell me the number.*

If the agent cannot find a button, a person with a screen reader cannot either.

### When it goes wrong

| What you see | Do |
|---|---|
| The agent writes React, GTK or names that do not exist | It has no guide: start it with `--add-dir`, or tell it to read `SKILL.md` |
| `linker` or `pkg-config` errors on Linux | Work inside `nix develop` |
| `mockup.json` is not written | The program needs `--features mockup` (`bk/mockup` in an app of yours) and the variable `BARRIERKIT_MOCKUP` |
| A symbol of the mockup is a picture and not a vector | macOS draws that symbol; run the app on Linux |
| `node test.js` fails | It names what is missing: a component, a vector, an image or the scene of a link |
| The plugin stops in Figma | It puts the page back as it was. Install the font that `mockup.json` names |

## How it is built

```mermaid
flowchart LR
  person["You"]
  agent["AI agent"]
  skill["barrierkit-app"]
  figma["figma-mockup"]
  swift["swift-to-bk"]
  docs["Chapters, glossary, examples"]
  app["Your app"]
  mockup["mockup.json"]
  plugin["Figma plugin"]
  check["Clippy, tests, dev.sh check"]
  person --> agent
  agent --> skill --> docs
  skill --> app
  agent --> swift --> app
  agent --> figma
  app -->|"BARRIERKIT_MOCKUP"| mockup --> plugin
  figma --> mockup
  app --> check --> agent
```

| Path | What it is |
|---|---|
| `.claude/skills/barrierkit-app/SKILL.md` | The guide to write an app: steps, hard rules and what to read when |
| `.claude/skills/barrierkit-app/checklist.md` | The questions before handing in |
| `.claude/skills/barrierkit-app/styles.md` | How the look of each control changes |
| `.claude/skills/figma-mockup/` | The guide to draw in Figma, the format of `mockup.json` and the three scripts |
| `.claude/agents/` | The five agents |
| `crates/bk/src/mockup.rs` | Writes the layers of a window that is running |
| `scripts/swift-to-bk/` | The translator |
| `docs/barrierkit/artifacts.md`, `tengen.css` | The rules and the values for a web page |

**Why the guides are short:** an agent reads all of `SKILL.md` each time. It holds the
rules and the way to the rest; the facts stay in the chapters, in one place.

## Limits

- The guides are written for Claude Code. Another agent can read them, but does not
  load them by itself.
- `swift-to-bk` reads one file, and neither AppKit nor UIKit.
- `mockup.json` keeps one state for each run. For another sheet or another page, run the
  app again and bring it there.
- An agent does not hear a screen reader or feel an animation. A person has to try
  both.

## See also

- [Examples](examples/README.md): what the agent copies from
- [Your first app](02-first-app.md)
- [Contributing rules](../../AGENTS.md)
