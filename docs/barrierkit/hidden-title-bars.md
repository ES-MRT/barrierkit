# Hidden and transparent title bars

**Goal:** copy a Mac window with a hidden or transparent title bar, so it looks
and behaves as on macOS.
**Scope:** from the SwiftUI or AppKit code of the design to the kit code that
opens it, on macOS and on Linux. The designs, the bar and the lights are
described in [9. Titlebars](09-titlebars.md), the window styles in
[8. Windows](08-windows.md#window-style).
**Reader:** anyone who ports a Mac window design to the kit.
**Input:** the SwiftUI or AppKit code of the design.
**Output:** a window opened with a `WindowStyle` and a `Titlebar`, checked
against its twin on both systems.

## Steps

1. Find the design by its SwiftUI code in
   [9, Window designs](09-titlebars.md#window-designs). For AppKit code, map
   each property with [AppKit and SwiftUI in the kit](#appkit-and-swiftui-in-the-kit).
2. Open the window with the `WindowStyle` of its row. Every design but the
   title bar and the plain window is `WindowStyle::HiddenTitleBar`.
3. Put the `Titlebar` of its row at the top of the root view
   ([9, Each design and its code](09-titlebars.md#each-design-and-its-code)),
   or over the content for [full-size content](#full-size-content).
4. Run its example with `cargo run -p bk --example <name>` on macOS and on
   Linux, and compare it with the twin.
5. Check [Gaps](#gaps) before you promise a pixel match.

## AppKit and SwiftUI in the kit

| AppKit or SwiftUI | Kit |
|---|---|
| [`fullSizeContentView`](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/fullsizecontentview), [`titlebarAppearsTransparent`](https://developer.apple.com/documentation/appkit/nswindow/titlebarappearstransparent), [`titleVisibility = .hidden`](https://developer.apple.com/documentation/appkit/nswindow/titlevisibility-swift.property) together | `WindowStyle::HiddenTitleBar` |
| [`.windowStyle(.hiddenTitleBar)`](https://developer.apple.com/documentation/swiftui/windowstyle/hiddentitlebar), [`.titleBar`](https://developer.apple.com/documentation/swiftui/windowstyle/titlebar), [`.plain`](https://developer.apple.com/documentation/swiftui/windowstyle/plain) | `HiddenTitleBar`, `TitleBar`, `Borderless` |
| [`NSWindow.ToolbarStyle`](https://developer.apple.com/documentation/appkit/nswindow/toolbarstyle-swift.enum), [`.windowToolbarStyle(_:)`](https://developer.apple.com/documentation/swiftui/scene/windowtoolbarstyle(_:)) | `Titlebar::toolbar_style` and `.shows_title` |
| [`.unifiedTitleAndToolbar`](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/unifiedtitleandtoolbar) | Nothing: AppKit ignores it too |
| [`titlebarSeparatorStyle`](https://developer.apple.com/documentation/appkit/nswindow/titlebarseparatorstyle) | `.line` is `.hairline(true)`; `.none` is a hidden background |
| [`.toolbarBackgroundVisibility(_:for:)`](https://developer.apple.com/documentation/swiftui/view/toolbarbackgroundvisibility(_:for:)) | `.toolbar_background_visibility(Visibility::Hidden)` |
| [`.containerBackground(_:for: .window)`](https://developer.apple.com/documentation/swiftui/containerbackgroundplacement/window) | A `Backdrop` under the content ([15](15-backdrops-and-media.md#backdrop)) |
| [`.windowToolbarFullScreenVisibility(_:)`](https://developer.apple.com/documentation/swiftui/view/windowtoolbarfullscreenvisibility(_:)) | `WindowOptions::window_toolbar_full_screen_visibility` |
| [Scroll edge effect](https://developer.apple.com/documentation/swiftui/scrolledgeeffectstyle) under a bar | `ScrollView` with `.edge_effect(true)` ([5](05-controls.md#scrolling)) |
| `NSPanel` with [`.utilityWindow` or `.hudWindow`](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/hudwindow) | [`UtilityWindow`](08-windows.md#utility-windows) or [`WindowOptions::hud(true)`](08-windows.md#hud-windows) |
| A centred title, as before macOS 26 | `TitlebarStyle::title_alignment` set to `Some(Alignment::Center)` |

On Linux the `Titlebar` declares its bar to Malaysia, which rounds the window
([9, Linux and Malaysia](09-titlebars.md#linux-and-malaysia)).

## Full-size content

The content fills the window and the bar floats over it with no fill, as in a
media window. Lay the `Titlebar` over the content with an absolute position:

```rust
rect()
    .expanded()
    .child(artwork)
    .child(
        rect()
            .position(Position::new_absolute().top(0.0).left(0.0))
            .width(Size::fill())
            .child(
                Titlebar::new()
                    .shows_title(false)
                    .toolbar_background_visibility(Visibility::Hidden),
            ),
    )
```

`Position` is torin's. Open the window with `run_window`: an `Application`
keeps `TITLEBAR.thickness` free above the view of a `HiddenTitleBar` window
with no `Titlebar` ([8](08-windows.md#window-style)). The overlaid `Titlebar`
gives both systems the lights and a drag area. The program is
[`hidden_title_bar.rs`](../../crates/bk/examples/hidden_title_bar.rs).

## Gaps

1. **No `ignoresSafeArea`.** Full-size content needs `run_window` and an
   overlaid `Titlebar`.
2. **Bare hidden bar on Linux.** The kit's lights sit at the titled bar's
   place, a point from SwiftUI's; a `run_window` window with no `Titlebar` has
   no lights.
3. **HUD on macOS.** Not compared on screen; the kit paints the dark window
   background over AppKit's HUD material.
4. **No `windowBackgroundDragBehavior`.** Only the bar moves the window; add
   `titlebar::use_window_drag(fixed)` to your own areas.
5. **No title bar accessory.** The kit uses `NSTitlebarAccessoryViewController`
   for its own row; an app cannot add one.
6. **`titlebarSeparatorStyle`:** `.shadow` and `.automatic` have no form.
7. **`.toolbarBackgroundVisibility(.visible)`** has no effect: only `Hidden`
   changes the bar.
