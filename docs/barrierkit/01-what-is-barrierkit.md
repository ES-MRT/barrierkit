# 1. What BarrierKit is

**Goal:** know what the kit is, what it needs to run and which level of it to
start from.
**Scope:** from the crates in the repository to the choice of a level. The
first program is in [2](02-first-app.md); the modules of each level are in
[3](03-layers.md).
**Reader:** anyone who starts with the kit.
**Input:** nothing. **Output:** the crates to depend on and the level to build
with.

## Steps

1. Check that the machine has [what it needs](#what-it-needs).
2. Depend on the crates you need ([The crates](#the-crates)).
3. Pick the level to build with ([Which level to use](#which-level-to-use)).
4. Open the first window: [2. Your first app](02-first-app.md).

## In one sentence

BarrierKit is to Malaysia what AppKit is to macOS and GTK with libadwaita is to
GNOME: the toolkit for its apps. An app asks the kit for a button or a sidebar;
it does not draw one, so every app looks and behaves the same.

The public API follows SwiftUI and AppKit: their names, their defaults and
their shape ([ADR 0061](../decisions.md#0061--0062--0063--swiftui-shaped-api)).
The [glossary](20-glossary.md) gives the Apple equivalent of each name.

## Equivalents

| Concept | SwiftUI / AppKit | libadwaita | BarrierKit |
|---|---|---|---|
| App and window | `App`, `WindowGroup` / `NSApplication` | `AdwApplication` | `app::Application`, `app::Scene` |
| Text | `Text` / `NSTextField` | `GtkLabel` | `elements::Text` |
| Stacks | `VStack`, `HStack` / `NSStackView` | `GtkBox` | `elements::VStack`, `elements::HStack` |
| Button | `Button` / `NSButton` | `GtkButton` | `controls::Button` |
| Sidebar and detail | `NavigationSplitView` / `NSSplitView` | `AdwNavigationSplitView` | `views::split::SplitView` |
| Source list | `List` with `.sidebar` style / `NSOutlineView` | `GtkListBox` `.navigation-sidebar` | `sidebar::Sidebar` |
| Form | `Form` | `AdwPreferencesGroup` | `views::form::Form` |
| Settings window | `Settings` | `AdwPreferencesWindow` | `patterns::settings::SettingsWindow` |
| Actions and shortcuts | `Commands` / `NSMenuItem` | `GAction` | `app::Action` |
| App preferences | `@AppStorage` / `UserDefaults` | `GSettings` | `app::use_app_storage`, `app::load_defaults`, `app::set_default` |
| System colors | `Color` / `NSColor.labelColor`… | CSS variables | `style::Palette` |

## The crates

The [`barrierkit`](https://github.com/ES-MRT/barrierkit) repository is a
Cargo workspace with five library crates. They need Rust 1.98 (edition 2024).

| Crate | What it is | Who depends on it |
|---|---|---|
| `bk` | **BarrierKit**, the kit: macOS and Wayland runners, style, controls, views, patterns and app services. | Apps. |
| `ctdesign` | **CTDesign** (CT = Curse Techniques): **Tengen**, the design system, as Rust constants ([4](04-appearance-and-tokens.md#tokens-ctdesign)). An app adds it only for a token the prelude does not re-export. | The kit and the desktop. |
| `ctappearance` | **CTAppearance**: reads the user's appearance and the wallpaper color and resolves them into colors ([4](04-appearance-and-tokens.md#user-appearance-ctappearance)). It also reads the desktop around an app: `.desktop` files, icon themes, XDG folders, mounts and search queries. An app adds it only for these. | The kit and the desktop. |
| `limitless` | Private Wayland protocol between the apps and the Malaysia compositor ([18](18-platform.md)). | The kit and the compositor. |
| `simple` | Optional tools, one Cargo feature each: `pdf` and `text` read the text of a document, `mime` tells a file's type, `thumbnailing` renders thumbnails (and builds the `bk-thumbnailer` program), `launch` starts an installed app, `recents` lists the files apps opened, `disks` mounts and ejects, and `sound` gives the spectrum bars of what plays. | Apps that need them. |

`bk` builds on Freya's core crates and its own runners, never on `freya` or
`freya-winit`; the pinned crates are in
[ADR 0034](../decisions.md#0033--0034--0056--render-stack).

To turn on a feature of `bk`, list it in the app's dependency:
`bk = { …, features = ["charts"] }`.

| Feature | Default | What it adds |
|---|---|---|
| `charts` | off | The `charts` module and `ChartStyle` ([21](21-charts.md)). |
| `color-picker` | off | The `color_picker` module (`ColorPicker`, `ColorPanel`) and `ColorPickerStyle` ([5](05-controls.md#color-picker)). |
| `shell` | off | `bk::extension`, for the desktop shell; an app does not enable it ([18](18-platform.md)). |
| `tracy` | off | `init_tracing`, which logs to stdout and sends the traces to Tracy ([19](19-profiling.md)). |
| `testing` | off | `testing::TestWindow`, a window in `cargo test` ([18](18-platform.md#a-window-in-a-test)). |
| `mockup` | off | With `BARRIERKIT_MOCKUP` naming a folder, writes there the layers of each window for a Figma mockup ([`figma-mockup`](../../.claude/skills/figma-mockup/SKILL.md)). |

## Does it use the GPU or the CPU?

| Work | Where it runs |
|---|---|
| Layout with `torin` | CPU |
| Drawing with Skia | GPU: Vulkan on Linux, Metal on macOS ([ADR 0056](../decisions.md#0033--0034--0056--render-stack)) |
| Presentation | Linux: a Vulkan swapchain ([18](18-platform.md#vulkan-and-skia)). macOS: a `CAMetalLayer` ([18](18-platform.md#the-macos-runner)) |

There is no EGL and no `wl_shm` path. The Vulkan device can be a GPU or a
software driver such as lavapipe. Freya 0.5.4 repaints the whole tree on every
frame ([ADR 0047](../decisions.md#0047--barrierkit-in-layers), «Pending»).

## What it needs

| Need | Why |
|---|---|
| A Wayland compositor with `wl_compositor` and `xdg_wm_base`, or macOS 15 or later on arm64 | The window. Every other protocol is optional ([18](18-platform.md#wayland-protocols)). |
| On Linux, `libvulkan` and a Vulkan driver (ICD) | Drawing and presentation. macOS has Metal. |
| On Linux, `nix develop` | The dev shell ships the Skia binaries, the fonts and the Mesa Vulkan drivers; `./dev.sh` refuses to run outside it. On macOS, see [Build and check on macOS](18-platform.md#build-and-check-on-macos). |

When one is missing, `run_window` returns a `RunError` ([8](08-windows.md#errors)).

## Which level to use

The kit has four levels, each built on the one below
([3](03-layers.md#the-map)). Start from the highest level that fits.

| If you want… | Use | Level |
|---|---|---|
| A settings app with a sidebar, search field and panes | `SettingsWindow` | 3 · Patterns |
| An app with its own navigation (a player, a file browser) | `SplitView`, `Sidebar` and `Titlebar` | 2 · Views |
| A small window or a dialog | `Application`, `VStack` and the controls | 1 · Primitives |
| A window that draws its own title bar | `Application` with `WindowStyle::HiddenTitleBar` ([ADR 0115](../decisions.md#0115--standard-menus-by-default-edit-items-reach-the-focused-text-field-macos-menus-are-appkits)) | 1 · Primitives |
| A component that does not exist | Freya's `rect` and `label`, `use_interaction` and the `Palette`. If other apps need it, it goes into the kit ([3](03-layers.md#rules)). | 1 · Primitives |

Next: [2. Your first app](02-first-app.md).
