# BarrierKit documentation

**Goal:** find the page that answers your question about the kit.
**Scope:** BarrierKit from the first window to the macOS and Wayland runners.
Decisions are in [`docs/decisions.md`](../decisions.md), measurements in
[`docs/research/`](../research/).
**Reader:** anyone who writes an app with the kit or works inside it, with
basic Rust.
**Input:** a question. **Output:** the page, or the glossary row, that
answers it.

## Steps

1. New to the kit: follow the tutorial, [Your first app](02-first-app.md).
2. If you know the SwiftUI or AppKit name of what you need, look it up in the
   [glossary](20-glossary.md); each row links to its chapter.
3. If you have SwiftUI syntax rather than a name (`$x`, `@Environment`,
   `ForEach`), read [SwiftUI to the kit](16-swiftui-to-the-kit.md).
4. Otherwise, pick the page in the tables below.
5. An AI agent starts from
   [`.claude/skills/barrierkit-app/SKILL.md`](../../.claude/skills/barrierkit-app/SKILL.md).

## Tutorial

| Page | You learn |
|---|---|
| [2. Your first app](02-first-app.md) | Open a window with text and state |

## How-to guides

| Page | Goal |
|---|---|
| [SwiftUI to the kit](16-swiftui-to-the-kit.md) | Write SwiftUI's property wrappers, loops and effects in Rust |
| [Hidden and transparent title bars](hidden-title-bars.md) | Copy a Mac window with a hidden or transparent title bar |
| [Languages](17-languages.md) | Translate an app |
| [Profiling](19-profiling.md) | Find where a frame's time goes |
| [Linux verification](linux-verification.md) | Check each Linux feature by hand |
| [Artifacts](artifacts.md) | Draw an HTML mock-up of a kit window (for AI agents) |
| [Styles](../../.claude/skills/barrierkit-app/styles.md) | Change how a control looks |

## Reference

| Page | Covers |
|---|---|
| [4. Appearance and tokens](04-appearance-and-tokens.md) | Colors, fonts, symbols, icons, appearance settings, tokens |
| [5. Controls](05-controls.md) | Buttons, toggles, choices, sliders, fields, pickers, progress |
| [6. Text and editing](06-text-and-editing.md) | Text editor, rich text, font panel, spelling, token field |
| [7. Menus and popovers](07-menus-and-popovers.md) | Menus, shortcuts, context menus, tooltips, popovers |
| [8. Windows](08-windows.md) | Window options, state and styles, scenes, tabs, popups, timers |
| [9. Titlebars](09-titlebars.md) | Window designs, toolbar, traffic lights |
| [10. Sidebar and split view](10-sidebar.md) | Sidebar, split view, inspector |
| [11. Views](11-views.md) | Layout, forms, tables, collections, trees, tabs, sheets, alerts |
| [12. Patterns](12-patterns.md) | Settings window, About window, language picker |
| [13. App infrastructure](13-app.md) | Actions, standard menus, settings, undo, clipboard, drag and drop |
| [14. Animations](14-animations.md) | Durations, springs, transitions, reduced motion |
| [15. Backdrops and media](15-backdrops-and-media.md) | Backdrops, glass, compositing groups, mesh gradients |
| [18. Platform](18-platform.md) | Runners, Wayland protocols, accessibility, desktop services |
| [20. Glossary](20-glossary.md) | Every public name and its SwiftUI and AppKit equivalent |
| [21. Charts](21-charts.md) | Series, sector, heat map and 3D charts |
| [Tengen](tengen.md) | The design tokens' sources and `tengen.css` |

## Explanation

| Page | Answers |
|---|---|
| [1. What BarrierKit is](01-what-is-barrierkit.md) | What the kit is, its crates, GPU or CPU, which level to use |
| [3. Layers](03-layers.md) | How the kit is organized and what each layer may use |
| [Decisions](../decisions.md) | Why the kit is built as it is (ADRs) |

## Single sources

Each fact lives in one place; the rest link to it.

- Names and their SwiftUI and AppKit equivalents: the [glossary](20-glossary.md).
- Token values: `crates/ctdesign/tengen/tokens.json` and `components.json`.
- Appearance options: `AppearanceConfig` in `crates/ctappearance/src/config.rs`.
- Screenshots: [`assets/README.md`](assets/README.md).
- How to check a change: `check()` in [`dev.sh`](../../dev.sh);
  `./dev.sh advisories` asks which crates of the lock have a known problem.
