# 7. Menus and popovers

**Goal:** show a context menu, open a popover and add a tooltip.
**Scope:** `MenuItem`, `MenuView` and its keys, shortcuts, mnemonics, submenus,
the view modifiers `.context_menu`, `.help`, `.popover`, `.focus_ring`, and
`Popover`. The menu bar menu is in [13. App](13-app.md), `PopUpButton` in
[5. Controls](05-controls.md), popups in general in [8. Windows](08-windows.md#popups).
**Reader:** anyone who adds a menu, a popover or a tooltip to an app.
**Input:** a window that runs with `Application` ([2](02-first-app.md)).
**Output:** a view with a context menu, a popover and a tooltip.

## Steps

1. Build the items ([Menu items](#menu-items)). Each action has an `id` that
   comes back when it is chosen:

   ```rust
   use bk::menu::{CheckState, MenuItem};

   let items = vec![
       MenuItem::action("open", tr!("open")).with_shortcut("Ctrl+O"),
       MenuItem::action("hidden", tr!("hidden-files")).with_check(CheckState::Checkbox(true)),
       MenuItem::Separator,
       MenuItem::submenu(tr!("share"), vec![MenuItem::action("mail", tr!("mail"))]),
   ];
   ```

2. Call `.context_menu` on the element that receives the secondary click:

   ```rust
   Text::new(tr!("file-name")).context_menu(items, |id: String| {
       // run the action `id`
   })
   ```

3. For a popover, keep a `State<bool>` and call `.popover` on the view it
   points at:

   ```rust
   let mut showing = use_state(|| false);
   rect()
       .child(Button::new(tr!("info")).on_press(move |_| showing.set(true)))
       .popover(showing, (264.0, 56.0), || {
           rect().padding(12.0).child(Text::new(tr!("hello"))).into()
       })
   ```

4. Add a tooltip with `.help`:

   ```rust
   IconButton::new(Symbol::Plus, tr!("add")).help(tr!("add-folder"))
   ```

## Menu items

`MenuItem` (`bk::menu`) is an enum. Build it with the constructors and adjust
it with the `with_*` methods; a method that does not apply to the variant does
nothing.

| Constructor | Variant | What it is |
|---|---|---|
| `MenuItem::action(id, label)` | `Action` | A command: enabled, no check, no icon |
| `MenuItem::submenu(label, items)` | `Submenu` | A row that opens `items` in a child menu |
| `MenuItem::header(label)` | `Header` | A section title, not selectable. With `.with_icon(..)` or `.with_detail(text)` it is the summary row of a share menu |
| `MenuItem::Separator` | `Separator` | A line between groups, from the text column to the trailing inset, as macOS 27's |
| `MenuItem::placeholder(label)` | `Action` | A disabled action with an empty `id`, for rows such as "No Items" |
| `MenuItem::palette(items)` | `Palette` | The actions of `items` as one row of icons, as `NSMenu.PresentationStyle.palette`. ← and → walk it |
| `MenuItem::search(placeholder)` | `Search` | The search field atop AppKit's Help menu, focused when the menu opens. It edits `MenuDelegate::query`, so it draws only in a delegated menu, and the delegate's `items` give the results. Space types, ← and → move the caret while it holds text, ↑ and ↓ light the results while the field keeps the caret, Return chooses the lit row or the first result, and Escape clears the text, keeping the field focused, before a second Escape closes the menu |

| Method | Applies to | Effect |
|---|---|---|
| `.with_shortcut(text)` | `Action` | Shows the [shortcut](#shortcuts) at the right. It only shows it: the menu bar menu or the app handles the key |
| `.with_enabled(bool)` | `Action`, `Submenu` | A disabled row is gray and the keyboard skips it |
| `.with_alternate(bool)` | `Action` | AppKit's `isAlternate`: the item replaces the one above it while Option is held. Its shortcut differs from that item's only by modifiers |
| `.with_check(CheckState)` | `Action` | `None` (default), `Checkbox(bool)`, `Radio(bool)`, `Mixed` or `Minimized`: a check, a dot, a dash or a minimized window's diamond in the leading column |
| `.with_icon(MenuIcon)` | `Action`, `Submenu` | An icon before the label |
| `.with_badge(text)` | `Action` | A counter before the shortcut, as `NSMenuItemBadge` |
| `.with_id(id)` | `Submenu` | An id, so `MainMenu` can find the submenu |
| `.label()` | all | The label, or `None` for `Separator` and `Palette` |

| `MenuIcon` | What it draws |
|---|---|
| `MenuIcon::svg(text)` | An SVG tinted with the row color, as tall as the other icons |
| `MenuIcon::Swatch(color)` | A color circle |
| `MenuIcon::System(Symbol::Trash)` | A symbol, as SwiftUI's `Label(_, systemImage:)` in a menu; the macOS menu bar sets it as `NSMenuItem.image` |
| `MenuIcon::Image(png)` | A PNG, JPEG or SVG in its own colors, such as an app icon in Open With |

The macOS menu bar draws no `Svg` or `Swatch` icon. Only the rows
with an icon take the icon column, which fits the widest icon,
`MENU_ICON_TEXT_GAP` before the title; the other titles start at the edge, as
in Finder.

An app action from [13. App](13-app.md) becomes an item with
`action.item(enabled)` or `action.item_with(enabled, check)`.

## Menu view

`MenuView` draws a list of items. `.context_menu` and `PopUpButton` create it
for you; build one only for a menu surface of your own:

```rust
MenuView::new(items, |id: String| { /* chosen */ }, || { /* close every level */ })
```

`on_activate` receives the chosen `id`; then `on_dismiss_all` runs.

| Method | Effect |
|---|---|
| `.with_popover_metrics()` | The `MENU_POPOVER` sizes of an app menu on macOS |
| `.with_popup_spec(spec)` | The `PopupSpec` a submenu opened with; the menu resizes its popup with it |
| `.style(\|s\| ..)` | Changes the `MenuStyle` of this menu and its submenus ([Style](#style)) |

`MenuView::preferred_size(&items, palette)` returns the `(width, height)` to
open the popup with: the widest title plus the widest shortcut or submenu
arrow, as AppKit's columns. Long labels are cut in the middle. An empty list shows a
disabled "No Items" row. A menu taller than the screen opens in a shorter
popup and scrolls: with the wheel, with the ↑ and ↓ keys, and with arrows at
its ends, one step every `MENU_SCROLL_TICK_MS`.

| Key | Effect |
|---|---|
| ↑, ↓ | Previous or next selectable row |
| Home, End | First or last selectable row |
| Enter, Space | Chooses the action or opens the submenu, on its first row |
| → | Opens the submenu on its first row; in one the pointer opened, lights the first row |
| Letters | Light the first row whose title starts with what was typed without a pause (`COLLECTION.type_select_ms`), ignoring case and accents; not in a menu with a search field |
| ← | Closes this submenu; a top menu stays open |
| Esc | Closes this menu |
| Alt (held) | Underlines the [mnemonics](#mnemonics) |

An assistive app finds a menu whose rows have their whole title, position,
shortcut and state: a checkmark is a `MenuItemCheckBox`, a radio dot a
`MenuItemRadio`, and a submenu says whether it is open. Its press chooses the
row.

### Style

Menus, pop-up menus and popovers draw from a
[`MenuStyle`](../../.claude/skills/barrierkit-app/styles.md#menustyle), resolved
through the theme and the containers of the view that opened them:

```rust
VStack::new()
    .child(PopUpButton::new("Sort", sort).item("Name").item("Date"))
    .control_style(|s: MenuStyle| MenuStyle { item_radius: 0.0, ..s })
```

## Shortcuts

A shortcut is text: modifiers and a key joined with `+`, in any case.

| Part | Accepted names | Linux, key names | Linux, Apple keyboard | macOS |
|---|---|---|---|---|
| Control | `Ctrl`, `Control`, `Primary` | `Ctrl+` | ⌃ | ⌘ |
| Alt | `Alt`, `Option`, `Opt`, `Mod1` | `Alt+` | ⌥ | ⌥ |
| Shift | `Shift` | `Shift+` | ⇧ | ⇧ |
| Super | `Super`, `Meta`, `Cmd`, `Command` | `Super+` | ⌘ | ⌃ |
| Named keys | X keysym names and aliases: `Esc`, `Enter`, `Tab`, `space`, `BackSpace`, `Delete`, arrows, `Home`, `End`, `Page_Up`, `Page_Down`, `comma`, `period`, `minus`, `plus`, `slash` and other punctuation names | `Esc` `Enter` `Tab` `Space` `Backspace` `Del` `Home` `End` `PgUp` `PgDn`, ← → ↑ ↓ or the character | ⎋ ↩ ⇥ ␣ ⌫ ⌦ ← → ↑ ↓ ↖ ↘ ⇞ ⇟ or the character | the same |
| Any other character | itself | upper case | upper case | upper case |

Modifiers show in the native menu bar's order, ⌃ ⌥ ⇧ ⌘. On Linux the appearance's
`mac_key_labels` chooses between the two columns
([4](04-appearance-and-tokens.md)): Malaysia turns it on while the keyboard in
use is Apple's, so a shortcut reads `⌥⌘⎋` there and `Alt+Super+Esc` on any
other keyboard.

| Function | What it does |
|---|---|
| `format_shortcut(text)` | `"Ctrl+Shift+G"` → `"Ctrl+Shift+G"` on Linux (`"⌃⇧G"` with `mac_key_labels`), `"⇧⌘G"` on macOS; a sequence of chords split by spaces, `"Ctrl+K Ctrl+O"`, shows each in turn |
| `shortcut_matches(text, modifiers, &key)` | `true` when a key event is that shortcut; only Control, Alt, Shift and Super count |

## Mnemonics

A mnemonic is the letter that Alt underlines. Put `MNEMONIC_MARK` (U+2063,
never drawn) right before it:

```rust
let label = format!("{}Open", bk::menu::MNEMONIC_MARK);
```

Pressing the letter does not choose the row. `strip_mnemonic(label)` returns
the label without the mark.

## Submenus

A `Submenu` row opens its items in a child popup, to the right or, without
room, to the left, after the pointer rests `MENU_SUBMENU_INTENT_MS` on it.
Rows the pointer crosses on its way to an open submenu do not close it.
Submenus open only when the `MenuView` lives in a popup.

## View modifiers

`ViewModifiers` (`bk::modifiers`, in the prelude) returns the same element, as
SwiftUI's view modifiers. It is implemented for every type with Freya's
`EventHandlersExt`: `rect`, `label`, the kit's views and every control
([modifiers on controls](05-controls.md#modifiers-on-controls)). The others
(`.sheet`, `.alert`, `.file_importer`…) are in their chapters; the
[glossary](20-glossary.md) lists them.

| Method | SwiftUI | What it adds |
|---|---|---|
| `.context_menu(items, on_activate)` | `.contextMenu` | A menu at the pointer on secondary click |
| `.help(text)` | `.help(_:)` | A tooltip |
| `.popover(is_presented, size, content)` | `.popover(isPresented:content:)` | A [`Popover`](#popover) at the element while the `State<bool>` is `true` |
| `.focus_ring(corner_radius, color)` | — | A ring around the element |
| `.foreground_style(ShapeStyle)` | `.foregroundStyle(_:)` | The text color of `Text`, `label` or `paragraph` |
| `.background_style(ShapeStyle)` | `.background(_:)` | A background paint, blurred for a material |
| `.shadows(Vec<ShadowStyle>)` | `.shadow(color:radius:x:y:)` | Shadows |

The last three are in
[Styles and themes](../../.claude/skills/barrierkit-app/styles.md#paint-on-views).

A modifier sets Freya event handlers: `.context_menu` sets `on_secondary_down`;
`.help` the pointer enter, move, leave and down handlers; `.popover` `on_sized`.
A handler for the same event set on the element replaces the other. On a
control the handlers sit on a wrapper node, so they never replace the
control's own.

### `.context_menu`

On a secondary press the element opens a `MenuView` at the pointer, with the
popover metrics, as a grabbing popup that flips and slides to stay on screen.
Choosing an action calls `on_activate(id)` and closes the menu; a click
outside, Escape or the window losing focus closes it.

- One menu is open at a time; a secondary click elsewhere moves it.
- Nested views with menus: the innermost one opens.
- As in AppKit, a menu that opens under the pointer lights no row until the
  pointer moves.
- Text fields and `TextEditor` have their own edit menu
  ([6](06-text-and-editing.md)).

The menu is clear (`theme::over_glass`) where the system draws the menu glass
under it, and solid where the kit draws [the surface](#the-popup-surface-on-linux).
Its ink follows the panel, not the color scheme
([Glass over a backdrop](04-appearance-and-tokens.md#glass-over-a-backdrop));
with Increase Contrast it keeps a solid fill with the contrast inks. On macOS
26 and later the menu is Liquid Glass, as `NSMenu`'s: an `NSGlassEffectView`
under `GLASS_MENU_VEIL_LIGHT` or `_DARK`
([measured](../research/macos-liquid-glass.md#18-which-pieces-carry-liquid-glass-measured-2026-12-23));
before, the menu material, in dark under `TITLEBAR_SYSTEM_VEIL`. Under
Reduce Transparency a dark menu with no arrow draws Finder's rim instead,
`GLASS_MENU_REDUCED_OUTLINE_DARK` and `GLASS_MENU_REDUCED_HIGHLIGHT_DARK`
([Reduce Transparency](../research/reduce-transparency.md)). The corner is
`CORNER_MENU`.

### `.help` (tooltips)

`element.help(text)` shows `text` as a tooltip and gives it to a screen reader
as the element's hint, unless the element's label says the same or it has a
hint of its own. `.help` calls a hook: call it on every render, never inside a
condition.

1. The pointer rests on the element for `TOOLTIP.delay_ms`.
2. The tooltip opens as a popup without a grab, `TOOLTIP.pointer_gap` below
   the pointer.
3. It closes when the pointer leaves, a button is pressed or the component is
   dropped.

It draws `SUBHEADLINE` text in the `TOOLTIP` padding, corner and colors
(opaque with Increase Contrast), wrapping at `TOOLTIP.wrap_width` past
`wrap_after`. The system draws its edge and shadow, or the kit does
([The popup surface on Linux](#the-popup-surface-on-linux)). The evidence is
in [the metrics](../research/macos-control-metrics.md#tooltips).

### `.focus_ring`

`element.focus_ring(corner_radius, color)` draws a `FOCUS_RING.width` ring in
`color` just outside the element, following its corners or `corner_radius`
when it has none. It needs a styled element (`rect`, `VStack`, `HStack`), not
`label` or `Text`. Controls use it as a selection mark.

The keyboard focus ring is another one, `Interaction::focus_ring`
([5](05-controls.md#building-a-new-control)): translucent as in macOS, and
with Increase Contrast opaque and moved to 3:1 against the window
([4. Accents](04-appearance-and-tokens.md#accents)). This modifier's `color`
is never changed.

## Popovers

### `Popover`

`popover::Popover` is `NSPopover`. Use it only for an anchor of your own;
`.popover` tracks the view's area for you.

```rust
Popover::new((200.0, 120.0), || content())
    .arrow_edge(Edge::Trailing) // `styles::Edge`; `Bottom` by default
    .on_dismissed(|| { /* closed */ })
    .show(anchor) // an `Area` in window coordinates; returns the `PopupId`
```

`size` is the whole card, as `NSPopover.contentSize`; pad the content in the
closure. The popover draws the background. It opens with a grab on the anchor's
`arrow_edge`, or on the opposite side when there is no room, slides along that
edge to stay on screen, and closes on a click outside or Escape. `.popover`
always opens below.

The content of `.popover` follows the state it reads and the view it opens from: it takes the
values of `.environment`, `.disabled` and the layout direction around that view, and changes with
them while it is open.

- **macOS:** a transient `NSPopover` whose content is the kit's layer drawn
  clear; AppKit draws the glass, arrow, shadow and placement. A popup opened
  from it keeps it open. An anchor under the titlebar points from the
  titlebar's own view, as an `NSToolbarItem`'s popover does.
- **Linux:** the popup adds a `POPOVER.arrow_height` band on the side that faces
  the anchor and sits `POPOVER.gap` from it. The app asks Malaysia for the `POPOVER`
  shape with `limitless_window_style_v1.set_popover` (version 2), and the
  compositor clips, borders and shadows it
  ([Malaysia ADR 0059](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md)).
  Without version 2 the kit draws a plain card with no arrow
  ([The popup surface on Linux](#the-popup-surface-on-linux)).

### The popup surface on Linux

AppKit draws every popup's surface on macOS, and Malaysia frames the popups of
`limitless_window_style_v1` version 2 clients. Elsewhere (GNOME, KDE Plasma,
sway) the kit draws it. `SystemPopupFrames` holds that decision;
`PopupMaterials` says whether the system draws a material under the popup.

1. **Fill.** With `limitless_effects_v1` each popup sends a `behind_window`
   effect (`menu`, `popover`, `tool_tip` or `sheet`) shaped to its rectangle,
   and the kit leaves the fill out; the compositor also draws the Reduce
   Transparency solid. Without it the fill is solid: the menu palette, the
   tooltip color made opaque or the popover's `popover_style()` fill.
2. **Corner.** The content is clipped to `CORNER_MENU`, the metrics' radius (a
   menu with a tail), `POPOVER.radius` or `CORNER_TOOLTIP`. A sheet popup
   paints its own panel unless the compositor frames it.
3. **Outline.** The window's `FRAME_LINES_*` tokens
   ([Frame lines](09-titlebars.md#frame-lines-outside-malaysia)).
4. **Shadow.** `WINDOW_SHADOW_*.inactive` and `WINDOW_SHADOW_SPREAD`, in a
   margin around the popup. The window geometry and input region stay the
   popup's rectangle, so clicks on the shadow go through.
5. **Closing.** The compositor ends a grabbed popup on a click outside the
   app; a click on any window or layer surface of the app closes its grabbed
   popups and goes no further, as in AppKit. A menu bar keeps its clicks, which
   switch menus (`ExtensionRole::keeps_popups_on_click`).

### Other popover shapes

`Popups::open_popover(spec, content, shape, metrics)` opens any popup with a
popover's corner and arrow. The arrow sits on the edge that faces the anchor;
add the arrow height on that edge to `spec.size` and leave that band empty.
`metrics` is a `ctdesign::PopoverMetrics`: its radius, arrow size, tip radius
and fillet shape the popup.

| `PopoverShape` | Corner | Arrow | Used by |
|---|---|---|---|
| `Popover` | `POPOVER.radius` | `POPOVER` | `Popover` |
| `Menu` | the metrics' radius | the metrics' arrow width, height, tip radius and fillet | Malaysia's Dock menu, with the Dock's values from `malaysia-design` |
| `Label` | the metrics' radius | the metrics' arrow width, height, tip radius and fillet | the name over a Dock icon, on the menu material and with no input region |

`Menu` and `Label` need `limitless_window_style_v1.set_popover_shape`
(version 7); without it the popup keeps a plain frame. On macOS the runner
draws them as one outline that masks the material, the shadow and the content
(`platform/macos/arrow.rs`); a `Popover` is an `NSPopover`.

`Popups::open_capsule(spec, content)` opens a popup on the menu material with
no arrow and half its shorter side as its corner: a capsule, or a circle when
it is square, as the names and icon backings of a Dock stack's fan. It takes
input and needs no window-style request. `PopupSpec::turn` tilts it clockwise
by that many degrees, as the fan's rows lean on macOS: on Linux the surface
grows about the material's centre to hold the tilted shape, the compositor
turns the material, its lines and its shadow (`limitless_effects_v1` 5), and the
content draws itself turned at the surface's centre; macOS keeps it upright.

`Popups::open_menu_bar_extra(spec, content)` opens a popup on a menu's surface,
with its material, frame and closing fade, and `CORNER_MENU_BAR_EXTRA` (16) as
its corner: the panel under a status item of the menu bar, as Wi‑Fi or Sound.
A menu opened with `open` keeps `CORNER_MENU`.

## Helpers

| Function | What it does |
|---|---|
| `pop_up(items, control, on_activate)` | Opens `items` below `control` (a frame from its `on_sized`) and sends the chosen id, as `NSMenu.popUp(positioning:at:in:)`. Call it from a component or an effect, not a menu bar action |
| `pop_up_tracking(items, control, on_activate, did_close)` | As `pop_up`, and calls `did_close` once the menu closes, chosen from or dismissed, as `NSMenuDelegate.menuDidClose(_:)`: a menu-bar title shows its pill until then. It returns the menu's `PopupId`, which `Popups::close` cancels as `NSMenu.cancelTracking()`, so a second click on a status item closes its menu |
| `pop_up_delegated(control, on_activate, did_close, delegate)` | As `pop_up_tracking`, with a `MenuDelegate` instead of fixed items, as a menu-bar menu: the open menu and its submenus read `delegate.items` on every draw (`menuNeedsUpdate(_:)`) and find a submenu by its `with_id`; `will_open` gets that id before a submenu opens (`menuWillOpen(_:)`), `step` gets -1 or 1 when Left or Right goes past the menu's edge, so the bar opens the next title, and `query` holds the text of a `MenuItem::search` field |
| `pop_up_centered(items, control, on_activate)` | The same, centred under `control`, as Finder's Share menu |
| `normalize_separators(&mut items)` | Removes leading, trailing and repeated separators, submenus included |
| `measure_text(text, size)`, `measure_text_weight(text, size, weight)` | Width of `text` in the system font |
| `measure_wrapped(text, size, weight, width)` | `(widest line, line count)` of `text` wrapped at `width` |
| `truncate_middle(text, width, measure)` | `text` cut in the middle to `width`, as `NSLineBreakByTruncatingMiddle` |

Next: [8. Windows](08-windows.md).
