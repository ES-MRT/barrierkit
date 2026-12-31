# Decisions

**Goal:** know why BarrierKit is built this way before you change it.
**Reader:** anyone who changes the kit's structure, render stack, look or public names.

Each entry is an architecture decision as it holds today, with its ADR number.
The list is closed: no entry is added. The why of a new feature is one line in
the chapter that documents it, or in its commit. When a decision changes, edit
its entry; when it no longer holds, delete it. Git keeps the history. The compositor, session and shell decisions are in
[Malaysia's decisions](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md).

## 0011 — Design values as Rust constants
Decision: every design value is a public compile-time constant of `ctdesign`, and no other crate defines one. A color that changes with window focus is a `FocusPair`.
Why: each value has one typed source; a missing token fails the build instead of hiding as a literal.
Code: `crates/ctdesign/build.rs`, `crates/ctdesign/src/lib.rs`, `scripts/check-design-tokens.sh`

## 0032 · 0046 — Tengen as the design source
Decision:
- The visual language is Tengen. Its source is `crates/ctdesign/tengen/tokens.json` and `components.json`.
- They hold colors, radii, spacing, typography, shadows and component metrics.
- `ctdesign/build.rs` generates `$OUT_DIR/tengen.rs` from them.
- The themes are `light` (default), `dark` and `dark-tint`.
- The kit draws the look itself; no alias keeps an old name or path.
Why: the kit, the shell and the compositor read the same values from one place.
Code: `crates/ctdesign/tengen/`, `crates/ctdesign/build.rs`, [Tengen](barrierkit/tengen.md)

## 0033 · 0034 · 0056 — Render stack
Decision:
- `bk` uses Freya's core crates pinned `=0.5.4`: `freya-core`, `freya-components` (no default features), `freya-edit`, `freya-animation`, `freya-engine`, `freya-clipboard`, `torin`, `ragnarok`.
- Never `freya`, `freya-winit` or any `otto-*` crate.
- Its own Wayland runner on smithay-client-toolkit and `calloop`.
- Skia runs only in clients. `ctdesign`, `ctappearance` and `limitless` pull no Freya or Skia, so the compositor never links them.
- The runner draws with Vulkan through `ash`, with no GL fallback. `freya-engine` builds Skia with only `vulkan`.
- One shared device and `DirectContext`, one swapchain per surface, `MAILBOX` when offered, else `FIFO`.
Why: winit would own the Wayland connection, and Freya's Vulkan driver lives in `freya-winit`. Frame callbacks already pace redraws, so `FIFO` would throttle twice.
Rejected: a kit from `otto-kit`; Skia on EGL/GLES.
Code: `crates/bk/src/platform/linux/vulkan.rs`, `scripts/check-client-only-deps.sh`, [Platform](barrierkit/18-platform.md)

## 0035 — Own app identification and CSD
Decision: a window's `app_id` is the reverse-DNS id the app passes to `Application::new` or `WindowOptions::new`; the kit adds no prefix. Every window requests client-side decoration; if the compositor answers server-side, the kit turns off its edge resizing.
Why: an app built on the kit is not Malaysia's, so its id, settings folder and bus name are its own (2026-11-24).
Code: `crates/bk/src/platform/window.rs`

## 0039 — Limitless v1
Decision: `limitless` holds the private Wayland protocols that apps speak (`limitless_window_style_v1`, `limitless_focus_manager_v1`, `limitless_effects_v1`): the client side with feature `client` and the server side with feature `server`, used by the compositor. `limitless_expansion_v1`, `limitless_arrange_v1` and `limitless_backdrop_v1` are there for Malaysia's own tools; the kit does not bind them.
Why: the standard protocols do not cover what apps ask of the compositor, and a toolkit repository carries only what its apps use.
Code: `crates/limitless/protocols/`

## 0047 — BarrierKit in layers
Decision: `bk` is one crate in four layers (platform, primitives, views, patterns) plus a cross-cutting `app`. A module uses only its own layer and the ones below it, which `scripts/check-layers.sh` checks, and patterns compose only the public API of views. Code only a desktop shell uses lives outside the repository and reaches the runner through `bk`'s hidden `shell` feature.
Why: the kit must build any desktop app, like AppKit or libadwaita, without each app rebuilding sidebars, search fields and controls.
Pending: nothing is built until an app needs it. Partial damage waits for Freya: 0.5.4 repaints the whole tree every frame.
Code: `crates/bk/src/lib.rs`, `scripts/check-layers.sh`, [Layers](barrierkit/03-layers.md)

## 0048 — BarrierKit in its own repository
Decision: [the crates](barrierkit/01-what-is-barrierkit.md#the-crates) live in `github.com/ES-MRT/barrierkit`. malaysia pins them by one git `rev` in `Cargo.toml` and takes barrierkit as a flake input, reusing its prebuilt Skia. `./dev.sh kit-local` in malaysia tests a local checkout before publishing.
Why: the toolkit carries its style and its reading of the appearance; keeping them in malaysia would make the two repos depend on each other.
Code: `flake.nix`

## 0061 · 0062 · 0063 — SwiftUI-shaped API
Decision:
- An app depends only on `bk` and writes `use bk::prelude::*;`. What the prelude leaves out of Freya's core, its engine and torin comes from `bk::freya_core`, `bk::freya_engine` and `bk::torin`, so an app never pins them.
- `Application::new(id).window(title, content).run()` opens a window with background and `Titlebar`; `run_window` stays for a bare window; an app that draws its own bar sets `HiddenTitleBar` or `Plain` (ADR 0115).
- Prose says BarrierKit; the code names [the crates](barrierkit/01-what-is-barrierkit.md#the-crates).
- Every public view is a type built with `Type::new(..)` that forwards Freya's traits. Modifiers are methods of `ViewModifiers` (`.help`, `.context_menu`, `.focus_ring`).
- Low-level primitives stay functions, like `text(..)`, `rect()` and `label()`.
- Names follow SwiftUI, then AppKit, then plain English; the glossary lists each one.
Why: the common case needs one import and one expression, and the code reads like its SwiftUI version.
Code: `crates/bk/src/prelude.rs`, `crates/bk/src/app/scene.rs`, [Glossary](barrierkit/20-glossary.md)

## 0064 — Styles and themes
Decision:
- Each control has a style struct (`SliderStyle`) that implements `ControlStyle`. Its `tengen()` builds the default from `ctdesign`.
- An override is a closure from the inherited style to a new one.
- Levels, later wins: Tengen, `Theme` (`Application::theme`, `WindowOptions::theme`), `.control_style` on a container, `.style` on the instance.
- Paint is a `ShapeStyle`; `Role`, `Accent` and `Backdrop` follow the system, `Color` does not.
- The user's accessibility settings apply last: reduce motion, reduce transparency and the focus ring.
Why: an app changes any visual property, or builds a whole theme, without copying Tengen's numbers.
Code: `crates/bk/src/styles/theme.rs`, `crates/bk/src/styles.rs`, `crates/bk/src/modifiers.rs`

## 0081 — Icons: glyphs in the kit, icon files in the theme
Date: 2026-11-20
Decision:
- A glyph is a one-color symbol the kit draws inside a control, menu, toolbar, sidebar, list, form or state. It is a `Symbol`: SVG paths on a 16 grid in `currentColor`, named after its SwiftUI name, fitted to AppKit at 16 pt (20 px).
- An icon is a file with a freedesktop name that other apps, the shell and malaysia load by name: apps, places and folders, MIME types, devices, and the `-symbolic` actions and status. It lives in `malaysia-icon-theme`.
- Neither repository holds a file from Apple. The paths and the theme files are drawings made for the project; the ink boxes and masses they were fitted to stay out of the repository.
- The kit does not read the theme and the theme does not read the kit. A glyph moves to the theme only when the theme lacks its freedesktop name and its owner asks for it.
Why: the kit draws a glyph at any size, stroke and color from one path, which a file lookup by name and size cannot do. The theme already ships the macOS-style set the desktop's apps need: about 3,700 symbolic icons, 50 folders, 235 file types, 63 devices; every freedesktop name that matches a kit glyph was found in it (50 checked). Copying the glyphs would draw each twice and mix the kit's MIT with the theme's LGPL, CC BY-SA and GPL licenses.
Rejected: every glyph in the theme (the kit would load files at run time or embed GPL art, and lose the stroke and the state colors); every icon in the kit (Linux apps look icons up by name and the kit is not an icon theme); drawing the theme's symbols from the kit's paths (it would replace the MacTahoe copies, which is the theme's decision).
Code: `crates/bk/src/symbol.rs`, [Macos icons](research/macos-icons.md)

## 0083 — What the kit does not cover
Date: 2026-11-21
Decision:
- Out of scope, so the [SwiftUI API gap](research/swiftui-api-gap.md) counts them apart and no backlog row asks for them:
  - Core Data: `FetchRequest`, `FetchedResults`, `SectionedFetchRequest`, `SectionedFetchResults`. The app owns its data and hands `List` its rows.
  - Network: `bk` fetches no URL. `AsyncImage` shows files and bytes (`use_artwork`); `asyncImageURLSession` has no counterpart.
  - HDR: `allowedDynamicRange` (modifier and environment value), `Color.headroom`, `Color.exposureAdjust`, `Image.DynamicRange`. The kit draws in SDR.
- Not out of scope: `Shader`, `ShaderLibrary`, `colorEffect`, `layerEffect`, `distortionEffect` and `MeshGradient`. Skia runs them in the app ([Shader needs](research/shader-needs.md)); the Metal libraries SwiftUI loads do not port, so the kit takes SkSL.
- Not a decision: WidgetKit, control widgets, visionOS spaces and the other Apple-only API are `n/a` in the gap study. Linux has no such host or hardware.
Why: before this entry no decision excluded an API, so every absent item counted as work. The first two are frameworks beside the toolkit that an app already has a better source for (its database, its HTTP client). HDR needs `wp_color_manager_v1`, an HDR swapchain and compositor support; malaysia does not advertise the protocol. ADR 0047 says "not yet"; this entry says "not in the kit".
Rejected: excluding `Shader` and `MeshGradient` as graphics frameworks, since Skia draws both and a plan exists; listing the Apple-only API here, since the platform already rules it out.
Pending: the document model (`DocumentGroup`, `FileDocument` and 24 more types). The [coverage matrix](research/swiftui-api-gap.md) puts document frameworks outside its scope. HDR returns when malaysia advertises `wp_color_manager_v1`.
Code: [SwiftUI API gap](research/swiftui-api-gap.md), [Shader needs](research/shader-needs.md)

## 0085 — `Binding` for a value kept elsewhere, no action routing or app lifecycle callbacks
Date: 2026-11-21
Decision:
- Since 2026-11-24 every control takes the `State<T>` it edits in `new`, as a SwiftUI control takes a binding, and lists and tables take `.selection(state)`.
- Since 2026-12-28 `Binding::new(get, set)` stands for a value that is no `State` of its own: `SegmentedControl`, `PopUpButton` and the `.tag` of the sidebar rows take `impl Into<Binding<T>>`, so a `State` still goes in as it is. Another control takes one when an app needs it.
- An action reaches every handler of the window: `use_menu_action` registers a handler and `dispatch` calls them all. The kit adds no routing to the focused view, no close veto (`windowShouldClose`), no quit call (`applicationShouldTerminate`) and no open-URL event (`application(_:open:)`). A close request closes the window at once, except a sheet's; closing the last window ends the process on Linux, while on macOS an `Application` keeps running ([13](barrierkit/13-app.md#quit)).
- The action routing is a non-goal until an app asks for it; for documents the close veto, the quit and the open-URL event are built ([Documents and file dialogs](barrierkit/08-windows.md#documents-and-file-dialogs)). [SwiftUI to the kit](barrierkit/16-swiftui-to-the-kit.md) tells the app author the same.
Why: Freya 0.5.3 has `Writable<T>` and `IntoWritable` (`freya-core-0.5.3/src/lifecycle/writable.rs`), but its `PartialEq` returns `true` for any two values (line 60), so a component that holds one cannot show the diff that its source changed. Neither malaysia (working tree of 2026-11-21) nor curseterm (`1375c72`) uses `Writable`, `IntoWritable` or `use_radio` (grep). A grep of both for a close veto, a quit call and an open-URL event finds none; the only hits are winit's `CloseRequested` and `infinity_force_quit` in malaysia's compositor, which are not kit apps. The three repositories have no issue that asks for any of them (`gh issue list`, 2026-11-21). AGENTS.md rule 2 forbids adding what nobody uses.
`Binding` came when Fushi's view switcher needed it: its mode lives in the window's state and a menu changes it too, and the copy it kept with two effects undid a change from the menu that landed before they ran. A `Binding` of closures never equals another, as a `Callback`, so its control draws again with its parent.
Rejected: controls taking Freya's `Writable`, for that `PartialEq` and because it writes through a reference, where an app stores the new value with a command; the change callbacks removed on 2026-11-24.
Pending: the action routing and `quit` return when an app of the kit needs one.
Code: `crates/bk/src/binding.rs`, `crates/bk/src/app/action.rs`, `crates/bk/src/platform/window.rs`, [Swift syntax in Rust](research/swift-syntax-in-rust.md)

## 0091 — The compositor composes every blur and glass
Date: 2026-11-21
Decision:
- Malaysia's compositor composes every blur, as macOS's render server does: behind a window, behind a layer surface and inside a BarrierKit window. An app declares a material and a style and draws no backdrop blur. The protocol carries no blur radius, saturation or tint: the compositor takes them from `ctdesign` per material and appearance. Malaysia's [decisions](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md) hold its side.
- The kit declares glass with the objects of `limitless_effects_v1` (visual effect, glass effect, glass container, scroll edge). Requests change before the buffer that carries them, and only when they changed.
- A glass window is its content surface (the `xdg_toplevel`, which keeps popups, geometry, scale, input and focus) and a synchronized chrome sub-surface above it per glass container, so material and content change in one frame. A window opens at most `MOST_CHROMES` chromes ([15](barrierkit/15-backdrops-and-media.md#who-draws-the-blur), [18](barrierkit/18-platform.md#glass-over-the-windows-content)).
- Without `limitless_effects_v1` and `wl_subcompositor`, or under Reduce Transparency outside Malaysia, the kit draws a flat fill. It keeps no blur of its own.
Why: macOS composes the blur outside the app in both blending modes and the app declares the material (measured on macOS 27.2.1). One place then decides the radius, the tint and Reduce Transparency. A buffer that holds content and chrome cannot be blurred under the chrome by the compositor, so the window needs two surfaces, and a sub-surface above an unchanged root changes the least of what already works.
Rejected: a blur drawn by the client (two places for Reduce Transparency, two blur algorithms); `ext-background-effect-v1` on sub-surfaces (KWin, Hyprland and niri ignore their regions, and it has no material, strength or soft edge); one surface with partial alpha (the compositor cannot tell chrome from content); a chrome below the root (every path that relies on the root would have to learn a transparent shell); forking Freya's `RenderPipeline` to split the render.
Code: `crates/limitless/protocols/limitless-effects-v1.xml`, `crates/bk/src/platform/backdrop.rs`, `crates/bk/src/platform/linux/chrome_surface.rs`, `crates/bk/src/glass.rs`

## 0103 — A compositing group draws its subtree into one layer; the kit paints the tree
Date: 2026-11-22
Decision:
- `bk::group::render` is Freya's `RenderPipeline::render` copied into the kit and called from `platform::backdrop::render_pass`, the one place the kit paints a tree (T7: no fork, [Shader needs](research/shader-needs.md#p1-plan)). A scene without a group paints byte for byte as Freya does (a test compares both).
- A group is a container with a marker child (`CompositingGroup`). The loop finds the markers, takes the descendants of each parent as its members (an overlay and what hangs from it stay in the main pass) and paints them, in layer order, between one `save_layer` and its restore, at the place of the root. The root's own clips, rotations and scales apply once outside the layer; each member applies the entries of its inherited lists after the root's (`beyond`), which holds because those lists only grow by pushing. The root's inherited opacity multiplies the layer's.
- Effects: `Opacity`, `Blur`, `ColorMatrix` and an SkSL `Shader` image filter bound through the registry of P2; a uniform named `time` is the seconds since the group appeared, driven by a Freya animation that restarts every second so the tree redraws each frame.
Why: Freya paints breadth-first per node with each ancestor's opacity applied again, so no effect on a container could be built; the kit already owned the call.
Rejected: forking Freya; reading a shadow's reach (its fields are `pub(crate)`: a node with a shadow takes an unbounded layer); a `Layout` wrapper element for the group (the marker leaves every container's layout alone); `Timers` for the clock (they need the compositor's ping and do not run in tests).
- `GroupEffect::ScrollEdge` is the pocket of a scroll view under a toolbar, from stock image filters (blur, color matrix, crop, merge) because what macOS draws is a blur and a tone; `progress` is a uniform the app moves each frame. The numbers are fitted to the pixels of macOS 27.2.1 (`scrolledge` probe): the pocket tones a mean `m` to `0.5 m + 136.4` in light and `0.4 m + 24.9` in dark (three input means, linear within 0.4), blurs an 8 px checker as a Gaussian of sigma 3.4 (variable: 4.0 to 3.3 light, 3.8 to 3.0 dark from the top of the pocket to its edge; not modelled) and ends in a hard step. The `GlassContainer` shader mixes the `from` and `to` frames by the progress it receives, as the CPU did (a test compares both within 1 level).
- `scripts/check-render-loop.sh` fails when the pinned `freya-core` version or its `render_pipeline.rs` is not the one `group.rs` copies; `./dev.sh check` runs it. The groups also draw on a Vulkan device: with Mesa's lavapipe in the container the ignored test `vulkan::groups_draw_on_vulkan_as_on_the_raster` matches the raster within 10 levels (the Gaussians differ).
Pending: the variable blur of the pocket; its fade in and out as content scrolls under (the `progress` curve is not measured: the apps move it with a spring); the cost per frame of a layer on a real GPU; incremental rendering; `blend_mode` and `mask` as effects.
Code: `crates/bk/src/group.rs`, `crates/bk/src/shader.rs`, `crates/bk/src/glass_container.rs`, `crates/bk/src/platform/backdrop.rs`, `scripts/check-render-loop.sh`, `crates/ctdesign/tengen/components.json` (`scroll-pocket`), [Backdrops and media](barrierkit/15-backdrops-and-media.md#compositing-groups)

## 0114 — The kit follows the system's light or dark
Date: 2026-11-23
Decision:
- **Rule.** The desktop decides light or dark; an app built with the kit follows it, live. `ctappearance::set_system_scheme(Option<ColorScheme>)` records the system's choice, and `load_appearance()` applies it over `color_scheme`, so the runners, `resolved()` and `use_appearance` all read the same answer. `None` (no preference, no portal) leaves the domain's scheme.
- **Dark Tint.** A `dark_tint` domain stays `dark_tint` when the system asks for dark. The system's scheme turns `automatic_scheme` off.
- **macOS.** `platform/macos/system.rs` reads `NSApp.effectiveAppearance` (best match of Aqua and Dark Aqua) and observes it by key-value observing, as Apple documents for Dark Mode. A change re-resolves the appearance and gives every `NSWindow` the new `NSAppearance`.
- **Linux.** `platform/linux/system.rs` reads `org.freedesktop.appearance` `color-scheme` with the Settings portal's `ReadOne` before the first frame, as GTK does, and a thread follows `SettingChanged` and pings the event loop. The `shell` feature skips the portal: Malaysia's shell is the desktop, and its portal backend serves the domain's `color_scheme`, so other apps under Malaysia see the same scheme.
Why: macOS apps follow the system unless they opt out, and the freedesktop portal is the cross-desktop equivalent (GNOME, KDE and Malaysia serve it). A kit app on a dark Mac drew light because it read only `appearance.domain`.
Rejected: a per-app opt-in (the owner asked for a default every app gets); `AppleInterfaceThemeChangedNotification` (undocumented); reading `gsettings` or KDE files (desktop-specific; the portal covers them).
Pending: Reduce Transparency, Increase Contrast and Reduce Motion from the portal (`contrast`, `reduced-motion`) on Linux; the accent colour (`accent-color`); popups already open when the scheme changes keep the old `NSAppearance` until they close.
Code: `crates/ctappearance/src/config.rs`, `crates/bk/src/platform/macos/system.rs`, `crates/bk/src/platform/macos/mod.rs`, `crates/bk/src/platform/linux/system.rs`, `crates/bk/src/platform/linux/runtime.rs`, [The system's light or dark](barrierkit/04-appearance-and-tokens.md#the-systems-light-or-dark)

## 0115 — Standard menus by default; Edit items reach the focused text field; macOS menus are AppKit's
Date: 2026-11-23
Decision:
- **Default.** `Application::new` starts with `Commands::new()`, as SwiftUI builds its menus always; `.commands(..)` replaces them, and a scene with its own `WindowOptions::menu` keeps it. Standard View menu: Enter Full Screen (`TOGGLE_FULL_SCREEN`, F11; the kit toggles full screen).
- **Own title bar.** An `Application` window whose `window_style` is `HiddenTitleBar` or `Plain` gets no kit `Titlebar`: the app draws its own, as with SwiftUI's `.hiddenTitleBar`. So an app with its own bar has the scenes, the menus and their handlers without `run_window`.
- **Edit items.** Undo, Redo, Cut, Copy, Paste and Select All go to a focused text field before the app's handlers, as AppKit's responder chain sends them to the first responder (`main_menu::field_edit_key`, `AppInstance::edit_focused_field`). The field gets its own shortcut, pressed with Freya's `ctrl_or_meta()`: Command on macOS. The edit context menu used Ctrl and typed the letter into the field on macOS; it now uses the same key.
- **macOS.** The app menu carries the bundle's `CFBundleName` and the items of the window's app menu (the first one, holding `ABOUT` or `QUIT`), with AppKit's Services, Hide, Hide Others and Show All before Quit, or last without it; the kit's own app-name menu is not repeated. Submenus auto-enable: an item's tag holds the kit's enabled state and `validateMenuItem:` also enables the Edit items a focused field serves. Enter Full Screen, Minimize, Zoom, Bring All to Front and an unserved Help are AppKit's own selectors (`toggleFullScreen:`, `performMiniaturize:`, `performZoom:`, `arrangeInFront:`, `showHelp:`), so AppKit validates them, retitles full screen, adds Minimize All, Zoom All and Arrange in Front and places its tiling items. The Window and Help menus are `NSApp.windowsMenu` and `helpMenu` (Fill, Center, Move & Resize, Full Screen Tile; the search field). Windows are excluded from AppKit's window list, because the kit lists them.
Why: the owner asked for the menus a Swift app has, by default and working. Measured against the Swift twin of the Resonance notes app with the accessibility menu tree: before, the kit app had only the app menu, titled with the app id; after, it has the same menus and items except those below.
Rejected: AppKit's `cut:`/`copy:` selectors on the Edit items (Freya's editor is not an `NSTextView`, so the responder chain would not reach it); a routing layer for every command (ADR 0085 keeps its rule for the app's own commands).
Pending: Cut, Copy and Undo enabled by the field's selection and history rather than by its focus; Close All and the tab items; AutoFill and Dictation need an `NSTextView` (AppKit adds them, disabled); Edit items on Linux stay disabled until the app enables them, since the menu does not learn the focus; the Spanish title of Enter Full Screen on Linux is not measured.
Code: `crates/bk/src/app/commands.rs`, `crates/bk/src/app/scene.rs`, `crates/bk/src/app/windows.rs`, `crates/bk/src/main_menu.rs`, `crates/bk/src/platform/app.rs`, `crates/bk/src/platform/main_menu_export.rs`, `crates/bk/src/platform/macos/menu.rs`, `crates/bk/src/platform/macos/mod.rs`, [Standard menus](barrierkit/13-app.md#standard-menus)

## 0118 — On macOS AppKit composes every blur and glass, and SwiftUI is the reference
Date: 2026-11-23
Decision:
- On macOS the kit draws no blur or glass of its own. Each declaration that [ADR 0091](decisions.md) sends to Malaysia as a request becomes the native view that composes the same effect in WindowServer: an `NSVisualEffectView` for a material, an `NSGlassEffectView` (in an `NSGlassEffectContainerView` when shapes merge) for Liquid Glass, an `NSSplitViewItem` for the sidebar and inspector panes, an `NSPopover` for a popover, AppKit's own window background, and AppKit's own title bar under a bar that no scroll view reaches. [Backdrops and media](barrierkit/15-backdrops-and-media.md#on-macos) lists each one.
- The kit's Metal layer draws the content and the ink over the glass: text, symbols, and the selection, hover and pressed colors. Those colors are measured against a SwiftUI twin on the same macOS, in light and dark.
- SwiftUI on the running macOS is the reference. Each piece is compared with its SwiftUI twin at the same frame. What no public AppKit API reproduces is recorded as a ceiling, not imitated with a shader.
- The kit calls AppKit from Rust through `objc2` and holds no Swift code. Interactive glass (`effectIsInteractive`) needs macOS 27. Before macOS 26 there is no `NSGlassEffectView`, and the controls paint their own fill.
- An app may still add its own effects on top of the system's (`GroupEffect`, a Skia shader). They are extras; the system's materials are never redrawn by the kit.
Why: the kit gives apps the look and behavior of their desktop, as SwiftUI does on macOS. When one owner, the compositor, draws every blur, every app stays in step with the desktop. The radius, the wallpaper tint, Reduce Transparency, Increase Contrast and the look of each new release come from the system, the same in every app, and the glass never lags the content. macOS offers that owner through public views. Malaysia offers it on Linux through `limitless_effects_v1` ([ADR 0091](decisions.md)). So one declaration in the kit maps to the same model on both systems, and the macOS port is the test that the model holds. Liquid Glass recreated in Skia would drift with each macOS release and could not match the lens, the wallpaper tint or the system settings.
Rejected: Freya or Skia shaders for the system's materials (a second implementation that drifts from the system); Swift or SwiftUI code inside the kit (a second language and build step for what AppKit already gives). Swift is to be considered again only for an effect that exists only in SwiftUI, such as `glassEffectID`, `glassEffectUnion` and `glassEffectTransition`.
Pending: the ceilings measured on 2026-11-23:
- a held knob's lens fills with the track;
- the scroll edge under a bar over kit content (2026-11-27): from macOS 26.1 the content view is the fixed document of an `NSScrollView` in a split item, so the pockets of the title bar and of the item's bottom accessory are AppKit's own, with Finder's values (white 119 under the toolbar, 64 under the path bar with its 47/56 line). In full screen the title bar is another window's and its pocket stays off, so a top bar there keeps the split accessory's hard edge (white 76 over 38); under a tab bar the bottom bar does, since the sidebar split's collapsed item the tab bar needs takes the scroll view's bottom pocket away. No public API puts the soft style over content that is not a scroll view's, so `TopGlass` keeps the faded material. Malaysia renders both styles from `limitless_scroll_edge_effect_v1` ([Who draws the blur](barrierkit/15-backdrops-and-media.md#who-draws-the-blur));
- the glass morph transitions.

The press feedback on macOS 26 is not verified.
Code: `crates/bk/src/platform/macos/blur.rs`, `crates/bk/src/platform/macos/view.rs`, `crates/bk/src/platform/macos/mod.rs`, `crates/bk/src/platform/macos/popups.rs`, [Backdrops and media](barrierkit/15-backdrops-and-media.md#on-macos), [Liquid Glass measurements](research/macos-liquid-glass.md), [Who composes the blur](barrierkit/15-backdrops-and-media.md#who-draws-the-blur)
