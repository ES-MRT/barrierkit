# Icons macOS uses by default

**Goal:** list the icons AppKit and SwiftUI draw by default on macOS 27.2.1, say where each one is used, and record what the kit has of them.
**Scope:** the sidebar (Finder and SwiftUI), System Settings tiles, menus, toolbars, common actions, states, files, folders, devices and the symbol variants. It starts at the public names and ends at the kit's `Symbol` enum. It copies no Apple drawing.
**Reader:** whoever adds a `Symbol` to the kit or an icon to the theme.
**Input:** a Mac with macOS 27.2.1 and the probes in `~/src/probes`.
**Output:** the tables below and the decision in [ADR 0081](../decisions.md).

## Steps

1. Read the method and the reference frame (section 1).
2. Find the place you need in section 2: the public name, the ink and the kit column.
3. Read the coverage and the priorities in section 3 before drawing anything.
4. Draw with the rules in [Symbols](../barrierkit/04-appearance-and-tokens.md#symbols).
5. Read section 4 for what is still missing.

## 1. Method and reference frame

Apple's symbols and icons are Apple's work. The kit and the theme never copy an outline, a PDF, a PNG, an ICNS or a table of names from the system. Only numbers leave the Mac: the ink box and the mass of a render, where its parts are and how much of it the kit's drawing covers. They stay in `~/src/captures/icons`, outside the repository.

1. **Names.** `~/src/probes/icon-names.txt` holds 2495 public names, written from Apple's public catalog. `NSImage(systemSymbolName:accessibilityDescription:)` resolves 2386 of them on macOS 27.2.1. Section 4 lists the rest.
2. **Ink.** `~/src/probes/icons symbols` draws each name at 16 pt, regular, medium scale, into a 4x bitmap. It reads the ink box (alpha above 10% of the peak) and the mass (the sum of alpha). `icons ref` repeats it from 14 to 20 pt and keeps the median of ink over point size, because the ink of a symbol jumps between sizes: `chevron.left` is 13.5 pt high at 17 pt and 16.25 at 18 pt.
3. **Captures.** The Finder and System Settings sidebars come from `screencapture` of one window each (`~/src/probes/winid`). Each glyph is matched to the public name whose render has the nearest shape. A glyph with no match below 0.13 is not identified.
4. **Standard actions.** `~/src/probes/menuicons.sh` builds a main menu of standard selectors with no image set. AppKit gives 47 of 58 items an image in `NSMenuItem.image`. Each is rendered and matched the same way.
5. **Constants.** `icons imagenames` resolves the `NSImageName*` C symbols of `NSImage.h` through `dlsym` and `NSImage(named:)`; `icons uttypes` reads the icon sizes of `NSWorkspace.icon(for:)`.
6. **Overlap.** Since 2026-12-24 a drawing is also read against SwiftUI's own render of `Image(systemName:)` at 16 pt (`ImageRenderer`, 8 px a point), the frame's centre on the grid's centre: the ink both share over the ink either has. AppKit's 16 pt `NSImage` is not the reference, because it fits a symbol's ink to whole points (`speaker.fill` is 10.0 x 14.0 there and 9.4 x 13.9 in SwiftUI) and the panels of macOS draw the unfitted outline. The frames of section 3.4 come from the same render, as the median of frame over point size from 10 to 32 pt. A redraw stays the kit's own construction: lines and arcs set from the measured places, radii and angles of the symbol's parts. The bench (`compara2`, `marco`) and its renders stay in the lab, outside the repository.

**Reference frame.** A kit symbol at 20 px on the 16 grid equals the SF Symbol at 16 pt, regular, medium scale. One grid unit is 1.25 px and one em is 12.8 grid units. The SwiftUI sidebar icons (`square.grid.2x2` 15 x 15, `doc` 14 x 18, `network` 17 x 17 px at 1x) and the toolbar glyphs fit it within 1 pt. The kit's sidebar tile is 20 px and its toolbar glyph 21 px.

**Weight, 2026-11-20 (AppKit raster).** `icons weights` drew each symbol with `NSImage.SymbolConfiguration` into a 4x bitmap and read the regular stroke as 1.25 pt at 16 pt: 1.0 grid unit. That is the `SYMBOL.stroke` the 56 symbols of that day were fitted at.

| Weight | Stroke at 16 pt | Weight | Stroke at 16 pt |
|---|---|---|---|
| ultraLight | 0.35 pt | thin | 0.55 pt |
| light | 0.94 pt | regular | 1.23 pt |
| medium | 1.47 pt | semibold | 1.65 pt |
| bold | 1.93 pt | heavy | 2.25 pt |
| black | 2.57 pt | | |

**Weight and scale, 2026-11-21 (SwiftUI vector).** `~/src/probes/iconsui` renders `Image(systemName:)` with `.font(.system(size:weight:))` and `.imageScale(_:)` through `ImageRenderer` at 8x, black on transparent, and reads the stroke as the area of a cross-section (sum of alpha across the bar, no threshold). It reads `minus` (one bar), `circle` (the ring) and `line.3.horizontal` (three bars). Data: `~/src/captures/icons/ui/{stroke,ink,alpha,layers}.json`.

1. At 16 pt, regular, medium scale the stroke is 1.40 pt (`minus`), 1.33 pt (`circle`) and 1.19 pt (`line.3.horizontal`): 1.31 pt on average, 1.05 grid units. Each symbol has its own stroke; the 1.25 pt of 2026-11-20 is the average of the small scale (1.17 pt) and the medium one, not a property of AppKit.
2. The stroke is linear in the point size: 0.0877, 0.0831 and 0.0742 em for the three symbols at every size from 10 to 32 pt (the ink of `circle` is exactly one em).
3. The mean stroke of the three, in points at 16 pt:

| Weight | Small | Medium | Large |
|---|---|---|---|
| ultraLight | 0.36 pt | 0.38 pt | 0.40 pt |
| thin | 0.54 pt | 0.59 pt | 0.64 pt |
| light | 0.90 pt | 1.00 pt | 1.09 pt |
| regular | 1.17 pt | 1.31 pt | 1.43 pt |
| medium | 1.38 pt | 1.59 pt | 1.78 pt |
| semibold | 1.55 pt | 1.80 pt | 2.05 pt |
| bold | 1.76 pt | 2.09 pt | 2.39 pt |
| heavy | 2.07 pt | 2.50 pt | 2.90 pt |
| black | 2.34 pt | 2.87 pt | 3.31 pt |

4. The scale changes the size by a fixed factor, the same for every symbol: small 0.793 and large 1.275 of medium (the mean over 15 symbols and both axes, each within 0.01). On 2026-11-20 an AppKit raster of `circle` gave 0.85 and 1.43; the vector render supersedes it. The stroke grows less than the size: 0.90 and 1.10 of medium at regular weight.
5. A heavier weight grows the ink less than the stroke: `circle` ink grows 1.12 pt from regular to black while its stroke grows 1.45 pt. A kit symbol that keeps its centerline and thickens its stroke overshoots by at most 0.4 pt at black.
6. `SYMBOL.stroke` is 1.0 since 2026-11-21 (it was 1.4). `symbol.weight-stroke-{small,medium,large}` in `components.json` hold the stroke of each weight as a multiple of the regular medium stroke, per grid unit of the scaled box; `symbol.scale-size` holds the size factors.

## 2. Inventory by place

### 2.1 Sidebar: Finder

Measured in a 700 x 600 Finder window in the dark appearance (`~/src/captures/icons/finder-window.png`), window inactive. Rows are 32 px apart, the icon ink starts at x = 18 to 22 and is 14 to 21 px wide, 14 to 19 high. Glyph and text have the same gray (`#909090`) in this capture, so the active color is not measured here: the SwiftUI sidebar below draws its icons in the accent.

| Row | Public name | Ink at 16 pt | Kit | Note |
|---|---|---|---|---|
| Recents | `clock` | 15.8 x 15.8 | `Clock` |  |
| A folder you add to Favorites | `folder` | 17.5 x 14.1 | `Folder` |  |
| Downloads | `arrow.down.circle` | 15.8 x 15.8 | `ArrowDownCircle` (new) |  |
| Desktop | `menubar.dock.rectangle` | 18.4 x 14.4 | `MenubarDockRectangle` |  |
| Documents | `doc` | 13.2 x 16.8 | `Document` |  |
| Movies | `film` | 18.4 x 14.4 | `Film` |  |
| Music | `music.note` | 9.5 x 15.6 | `MusicNote` (new) | match 0.28: the least sure |
| iCloud Drive | `icloud` | 19.7 x 13.6 | `ICloud` (new) |  |
| Home folder | `house` | 18.6 x 16.3 | `House` |  |
| Internal disk | `internaldrive` | 18.4 x 13.3 | `InternalDrive` (new) |  |
| External disk | `externaldrive` | 18.4 x 13.3 | `ExternalDrive` (new) | with an eject glyph at the right, 10 x 9 px |
| Trash | `trash` | 14.7 x 17.3 | `Trash` (new) |  |
| Applications | none public | 17 x 16 px at 1x | — | The best match is 0.24, so the glyph is not a public name |
| AirDrop | none public | — | — | `airdrop` does not resolve; the SwiftUI probe uses `airplayaudio` as a stand-in |
| Tags | `circle.fill` | | `Dot` | A colored dot; not in this sidebar, named from Finder's tag UI |

### 2.2 Sidebar: SwiftUI

`List` with `Label(_, systemImage:)` in a `NavigationSplitView`, read with `~/src/probes/sidebarui` ([metrics](macos-control-metrics.md#sidebar-and-window-macos-27)): rows 32 high, the icon ink starts at x = 21, the text at x = 46, icons in the accent and white when selected.

| Label | Name | Ink at 1x | Ink at 16 pt | Kit |
|---|---|---|---|---|
| AirDrop | `airplayaudio` | 17 x 17 | 15.8 x 15.6 | — |
| Recents | `clock` | selected | 15.8 x 15.8 | `Clock` |
| Applications | `square.grid.2x2` | 15 x 15 | 14.4 x 14.4 | `SquareGrid` |
| Documents | `doc` | 14 x 18 | 13.2 x 16.8 | `Document` |
| iCloud Drive | `icloud` | 21 x 15 | 19.7 x 13.6 | `ICloud` (new) |
| Network | `network` | 17 x 17 | 15.8 x 15.8 | `Network` |

### 2.3 System Settings

The sidebar tiles are 20 x 20 px at x = 19, 32 px apart, with a white glyph. Colors are the capture converted to sRGB through its embedded profile; read raw, a capture of a wide-gamut display gives other values. The kit has ten tile colors (`settings.tile`) and its `SymbolTile` draws the glyph at `SYMBOL.fine_stroke`. The table gives each tile's second pixel row.

| Pane | Tile | Public name | Kit |
|---|---|---|---|
| Wi-Fi | `#008fff` | `wifi` | `Wifi` |
| Bluetooth | `#008fff` | no symbol name; AppKit's `NSImage.bluetoothTemplateName` | `Bluetooth` |
| Network | `#008fff` | `network` | `Network` |
| VPN | `#008fff` | no public name: `network`'s globe on a stem over a line | `Vpn` |
| Battery | `#40cf62` | `bolt.fill` | `Bolt` |
| General | `#9b9b9f` | `gear` | `Gear` |
| Accessibility | `#008fff` | no public match | — |
| Appearance | `#0a0a0a` | no public name: a half-filled circle with an inner disc whose halves are swapped | `Appearance` |
| Menu Bar | `#9b9b9f` | `switch.2` | `Switch2` |
| Desktop & Dock | `#0a0a0a` | no public match | — |
| Wallpaper | `#22c6f0` | no public name: eight line petals about a ring | `Flower` |
| Displays | `#008fff` | no public match | — |
| Notifications | `#ff3d41` | `bell.badge.fill` | `BellBadgeFill` |
| Sound | `#ff325d` | `speaker.wave.3.fill` | `SpeakerWave3Fill` |
| Focus | `#695dff` | `moon.fill` | `MoonFill` |
| Screen Time | `#695dff` | `hourglass` | `Hourglass` |
| Lock Screen | `#0a0a0a` | no public name: a lock over four dots | `LockScreen` |
| Privacy & Security | `#008fff` | `hand.raised.fill` | `HandRaisedFill` |

A row with no public match was not identified by shape at 1x: its glyph is private or too small to tell apart. The Family and Spotlight tiles are not matched either. Network's glyph is `network`, not `globe`: the kit's drawing of it lies on the tile's ink (2026-12-24, below).

**The plate.** A tile is not flat: its fill runs from a lighter top to a darker bottom, its first and last pixel rows carry a light, and a soft shadow lies under it. Measured at 1x on macOS 27, on a Mac mini in dark (2026-12-14) and on a VM in light (2026-12-22). The two agree, and light and dark draw the same tile.

| Color | Panes | Second row | Row before last | `settings.tile` |
|---|---|---|---|---|
| blue | Wi-Fi, Bluetooth, Network, VPN, Accessibility, Displays, Privacy & Security | `#008fff` | `#0084f8` | `#008afc` |
| green | Energy | `#40cf63` | `#35c357` | `#3ac95d` |
| gray | General, Menu Bar, Spotlight | `#9c9ba1` | `#8b8b91` | `#949499` |
| black | Appearance, Desktop & Dock, Lock Screen | `#0a0a0a` | `#000000` | `#050505` |
| cyan | Wallpaper | `#1cc8f0` | `#04bbe2` | `#10c1e9` |
| red | Notifications | `#ff3d41` | `#f9363a` | `#fd393d` |
| pink | Sound | `#ff325d` | `#f92b53` | `#fe2e58` |
| indigo | Focus, Screen Time | `#6a5eff` | `#5e53ef` | `#6458f8` |
| white | Touch ID & Password | `#f8f8f8` | `#ececec` | `#f2f2f2` |

- **Ramp.** `ctappearance::icon_plate::tile` adds `ICON_PLATE.tile_top_lift` to each sRGB channel at the top edge and `tile_bottom_lift` at the bottom edge, 7 of 255 each way. macOS's own ramps differ by color, from 4 each way (red, pink) to 10 (gray); the kit's rows stay within 4 of 255 of them, and within 6 in a channel that the sRGB conversion clips. `orange` has no measured tile.
- **Edge light.** The first row is 12 lighter than the second and the last row 8 lighter than the one before it (`tile_light_top`, `tile_light_bottom`). A black tile carries a ring of 18 on its four sides instead (`tile_ring`, for a color darker than `tile_ring_lightness`).
- **Shadow.** Black at 0.34, 0.5 px down, blurred with a sigma of 1.1 px (`tile_shadow_opacity`, `tile_shadow_offset`, `tile_shadow_blur`): 0.17 on the first pixel under the tile, 0.11 beside it and 0.06 above it. The 48 px tile at the head of the General pane shows half of that; the kit draws one shadow at every size.
- **Selected row.** The tile is the same there: it has no border of its own.

**The glyph's size.** Settings draws each tile's glyph as its own rendition, so no single size fits them all. The ink box of each glyph was measured at 1x, in px, on the same two captures, and the kit's symbol on its 12.8 pt grid in a capture of the same tile. `tile_scale` in `crates/bk/src/symbol/glyphs.rs` holds the ratio, and `SymbolTile` draws the symbol at that scale about the tile's centre, at the same stroke. A symbol with no measured tile draws at 1.

| Pane | Kit | macOS, w x h | Kit at 1, w x h | Scale |
|---|---|---|---|---|
| Wi-Fi | `Wifi` | 14.7 x 11.1 | 14.6 x 10.8 | 1 |
| Bluetooth | `Bluetooth` | 8.5 x 14.0 | 8.8 x 14.8 | 0.935 |
| Network | `Network` | 14.8 x 14.9 | 13.5 x 13.6 | 1.09 |
| VPN | `Vpn` | 12.2 x 16.2 | 12.3 x 16.2 | 1 |
| Battery | `Bolt` | 9.2 x 14.4 | 9.5 x 14.6 | 0.98 |
| General | `Gear` | 15.4 x 15.4 | 14.2 x 14.5 | 1.09 |
| Accessibility | `Accessibility` | 15.0 x 15.0 | 13.6 x 13.6 | 1.09 |
| Appearance | `Appearance` | 14.9 x 14.9 | 13.6 x 13.6 | 1.09 |
| Menu Bar | `Switch2` | 13.0 x 12.9 | 12.9 x 13.0 | 1 |
| Desktop & Dock | `MenubarDockRectangle` | 14.8 x 11.5 | 15.6 x 12.7 | 0.92 |
| Wallpaper | `Flower` | 15.1 x 15.0 | 14.6 x 14.6 | 1 |
| Displays | `SunMaxFill` | 13.4 x 13.3 | 14.2 x 14.3 | 0.95 |
| Spotlight | `MagnifyingGlass` | 12.9 x 12.8 | 13.1 x 13.1 | 1 |
| Sound | `SpeakerWave3Fill` | 15.6 x 11.0 | 18.0 x 12.7 | 0.87 |
| Focus | `MoonFill` | 12.7 x 12.6 | 13.1 x 13.2 | 0.945 |
| Notifications | `BellBadgeFill` | 12.9 x 14.3 | 12.9 x 14.1 | 1 |
| Screen Time | `Hourglass` | 8.9 x 13.4 | 8.5 x 12.7 | 1.1 |
| Lock Screen | `LockScreen` | 12.9 x 13.9 | 12.9 x 13.9 | 1 |
| Privacy & Security | `HandRaisedFill` | 11.2 x 14.2 | 11.0 x 14.0 | 1 |

The rows of Network, VPN and the last four (2026-12-24) take the kit's box from its drawing painted on a 20 px tile, and the scale at which that drawing leaves the least squared difference with the ink of the tile in both captures: 1.09 for `network`, 1.10 for `hourglass`, 1.01 for `bell.badge.fill` and 1.00 for `hand.raised.fill`, which leave 0.03 to 0.05 of a pixel's ink (root mean square). The VPN and Lock Screen glyphs have no public name: the kit draws them from these tiles, a unit of its grid a pixel of the tile, so they stay at 1 (section 3.4). macOS sets the bell 0.4 px and the raised hand 0.15 px higher than a centred frame does; the kit centres each symbol's frame. The renditions also differ in weight, from 10 % under the kit's ink (Wi-Fi) to 22 % over it (Desktop & Dock); the kit keeps one stroke.

The rows of Battery, Accessibility, Appearance and Desktop & Dock were read again the same day, after their symbols were redrawn (section 3.4), by the same least squares on the kit's own tile: 0.98, 1.09, 1.09 and 0.92. They leave 0.02, 0.05, 0.04 to 0.06 and 0.05 to 0.07 of a pixel's ink; Desktop & Dock's rendition is 7 % under the kit's ink since, not 22 % over it. The two black tiles of the dark capture, Appearance and Desktop & Dock, take their top row by hand: their edge is 11 levels from the sidebar's grey, and the earlier read of Desktop & Dock started four rows low. The Appearance tile draws more than `circle.lefthalf.filled`: inside the ring, about the middle, a disc 5 px across with its halves swapped, a hole in the filled half and ink in the open one. No public name tried resolves to it, and the plain symbol leaves 0.23 of a pixel's ink on that tile, so the kit draws the tile's glyph as `Appearance` (section 3.4).

The Wallpaper tile's flower has no public name either: `camera.macro`, the name the kit gave `Flower` until then, is a tulip. `Flower` is drawn from this tile since (section 3.4), a unit of its grid a pixel of the tile, so its scale is 1; it leaves 0.05 of a pixel's ink where the older drawing at 1.045 left 0.14.

### 2.4 Menus

`NSMenuItem.image` is not drawn by a pop-up menu on macOS 27.2.1 ([metrics](macos-control-metrics.md)), but AppKit sets it by default on every item whose action is a standard one. The table lists what it sets; `likely` is a shape distance from 0.035 to 0.06 (the rectangle family is ambiguous). Whether the menu bar draws it was not confirmed: another probe held the focus during the capture.

| Menu | Item | Action | Symbol | Match | Kit |
|---|---|---|---|---|---|
| App | About | `orderFrontStandardAboutPanel:` | `info.circle` | certain | `InfoCircle` (new) |
| App | Hide | `hide:` | `rectangle.dashed` | likely | — |
| App | Hide Others | `hideOtherApplications:` | `rectangle.on.rectangle` | likely | — |
| App | Show All | `unhideAllApplications:` | `macwindow.on.rectangle` | certain | — |
| App | Quit | `terminate:` | `xmark.rectangle` | certain | — |
| File | New | `newDocument:` | `plus` | certain | `Plus` |
| File | Open | `openDocument:` | `arrow.up.forward` | certain | `ArrowUpForward` (new) |
| File | Close | `performClose:` | `xmark` | certain | `XMark` |
| File | Save | `saveDocument:` | `square.and.arrow.down` | likely | `SquareAndArrowDown` (new) |
| File | Move To | `moveDocument:` | `folder` | certain | `Folder` |
| File | Revert | `revertDocumentToSaved:` | `arrow.counterclockwise` | certain | `ArrowCounterclockwise` (new) |
| File | Export | `saveDocumentTo:` | `square.and.arrow.down.on.square` | certain | — |
| File | Page Setup | `runPageLayout:` | `doc.plaintext` | likely | — |
| File | Print | `printDocument:` | `printer` | likely | `Printer` |
| Edit | Undo | `undo:` | `arrow.uturn.backward` | certain | `ArrowUturnBackward` (new) |
| Edit | Redo | `redo:` | `arrow.uturn.forward` | certain | `ArrowUturnForward` (new) |
| Edit | Cut | `cut:` | `scissors` | likely | `Scissors` (new) |
| Edit | Copy | `copy:` | `doc.on.doc` | certain | `DocOnDoc` (new) |
| Edit | Paste | `paste:` | `doc.on.clipboard` | certain | — |
| Edit | Delete | `delete:` | `trash` | likely | `Trash` (new) |
| Edit | Start Dictation | `startDictation:` | `mic` | likely | `Mic` (new) |
| Format | Show Fonts | `orderFrontFontPanel:` | `textformat` | certain | — |
| Format | Bold | `toggleBoldface:` | `bold` | likely | — |
| Format | Italic | `toggleItalics:` | `italic` | certain | — |
| Format | Underline | `underline:` | `underline` | certain | — |
| Format | Align Left | `alignLeft:` | `text.alignleft` | likely | `TextAlignLeft` (new) |
| Format | Center | `alignCenter:` | `text.aligncenter` | likely | `TextAlignCenter` (new) |
| Format | Align Right | `alignRight:` | `text.alignright` | likely | `TextAlignRight` (new) |
| Format | Show Colors | `orderFrontColorPanel:` | `paintpalette` | certain | — |
| View | Customize Toolbar | `runToolbarCustomizationPalette:` | `wrench` | certain | — |
| View | Show Sidebar | `toggleSidebar:` | `sidebar.leading` | certain | `SidebarLeft` |
| View | Show All Tabs | `toggleTabOverview:` | `square.on.square` | likely | `SquareOnSquare` |
| Window | Minimize | `performMiniaturize:` | `plus.rectangle` | likely | — |
| Window | Bring All to Front | `arrangeInFront:` | `square.3.layers.3d` | certain | — |
| Window | (open window) | `makeKeyAndOrderFront:` | `macwindow` | certain | `MacWindow` (new) |

Items with an image whose shape matches no public name (private art): File > Duplicate (`duplicateDocument:`), File > Rename (`renameDocument:`), Edit > Paste and Match Style (`pasteAsPlainText:`), Edit > Select All (`selectAll:`), Edit > Emoji & Symbols (`orderFrontCharacterPalette:`), Format > Justify (`alignJustified:`), View > Zoom In (`zoomIn:`), View > Zoom Out (`zoomOut:`), Window > Zoom (`performZoom:`), Window > Fill (`_zoomFill:`), Window > Center (`_zoomCenter:`), Help > Help (`showHelp:`).

Standard items with no image: Edit > Find, Edit > Spelling and Grammar, Format > Bigger, Format > Smaller, Format > Show Ruler, View > Show Toolbar, View > Show Tab Bar, View > Enter Full Screen, View > Actual Size, Window > Move & Resize.

### 2.5 Toolbar

AppKit and SwiftUI draw a toolbar item's image as given: there is no default glyph for a custom item. The standard `NSToolbarItem.Identifier` items bring their own, read from `NSToolbarItem.image` in a live window:

| Identifier | Label | Symbol | Kit |
|---|---|---|---|
| `.toggleSidebar` | Sidebar | `sidebar.left` | `SidebarLeft` |
| `.toggleInspector` | Inspector | `sidebar.right` | `SidebarRight` (new) |
| `.print` | Print | `printer` | `Printer` |
| `.showFonts` | Fonts | `textformat` | — |
| `.cloudSharing` | Add People | `person.crop.circle.badge.plus` | — |
| `.showColors` | Colors | a bitmap, not a symbol (`NSColorPanel`) | — |

`.space`, `.flexibleSpace` and the two tracking separators have no image. Every toolbar symbol is drawn at the size in [Toolbar items](macos-control-metrics.md#toolbar-items-and-navigation-buttons).

### 2.6 Common actions

Ink is the SF Symbol at 16 pt. The kit column says `(new)` for the symbols drawn in this work.

**Share and export.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `square.and.arrow.up` | Share | 13.9 x 17.6 | `SquareAndArrowUp` (new) |
| `square.and.arrow.down` | Save, download | 13.9 x 16.7 | `SquareAndArrowDown` (new) |
| `square.and.arrow.down.on.square` | Export | 17.2 x 19.9 | — |
| `arrow.up.forward` | Open, external link | 11.7 x 11.7 | `ArrowUpForward` (new) |
| `link` | Copy link | 16.7 x 16.9 | — |
| `paperplane` | Send | 15.9 x 16.6 | `PaperPlane` (new) |
| `envelope` | Mail | 18.7 x 13.6 | `Envelope` (new) |

**Add and remove.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `plus` | Add | 13.0 x 13.1 | `Plus` |
| `plus.circle` | Add (row) | 15.8 x 15.8 | `PlusCircle` (new) |
| `minus` | Remove | 13.0 x 1.4 | `Minus` |
| `trash` | Delete | 14.7 x 17.3 | `Trash` (new) |
| `xmark` | Close | 12.4 x 12.5 | `XMark` |
| `xmark.circle` | Clear | 15.8 x 15.8 | `XMarkCircle` (new) |
| `folder.badge.plus` | New folder | 21.0 x 14.6 | — |
| `doc.badge.plus` | New document | 16.7 x 18.3 | — |

**Edit.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `pencil` | Edit | 12.7 x 12.3 | — |
| `square.and.pencil` | Compose | 15.4 x 15.5 | — |
| `doc.on.doc` | Copy | 15.7 x 19.8 | `DocOnDoc` (new) |
| `doc.on.clipboard` | Paste | 15.7 x 19.8 | — |
| `scissors` | Cut | 20.1 x 15.3 | `Scissors` (new) |
| `arrow.uturn.backward` | Undo | 14.7 x 14.7 | `ArrowUturnBackward` (new) |
| `arrow.uturn.forward` | Redo | 14.7 x 14.7 | `ArrowUturnForward` (new) |
| `arrow.counterclockwise` | Revert | 14.0 x 16.8 | `ArrowCounterclockwise` (new) |
| `arrow.clockwise` | Reload | 14.0 x 16.8 | `ArrowClockwise` (new) |
| `eraser` | Erase | 16.0 x 15.7 | — |

**Find, sort and filter.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `magnifyingglass` | Search | 15.5 x 15.4 | `MagnifyingGlass` |
| `arrow.up.arrow.down` | Sort | 18.4 x 15.2 | `ArrowUpArrowDown` (new) |
| `line.3.horizontal.decrease` | Filter | 15.7 x 9.5 | `Line3HorizontalDecrease` (new) |
| `line.3.horizontal.decrease.circle` | Filter on | 15.8 x 15.8 | — |
| `slider.horizontal.3` | Adjust | 15.5 x 12.9 | — |

**More, information and settings.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `ellipsis` | More | 14.7 x 2.9 | `Ellipsis` |
| `ellipsis.circle` | More (row) | 15.8 x 15.8 | `EllipsisCircle` |
| `info.circle` | Information | 15.8 x 15.8 | `InfoCircle` (new) |
| `questionmark.circle` | Help | 15.8 x 15.8 | `QuestionMarkCircle` (new) |
| `gearshape` | Settings | 16.8 x 16.8 | `GearShape` (new) |

**Navigation.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `chevron.left` | Back | 7.8 x 13.6 | `ChevronLeft` |
| `chevron.right` | Forward, disclosure | 7.8 x 13.6 | `ChevronRight` |
| `chevron.down` | Expand | 13.5 x 7.7 | `ChevronDown` |
| `arrow.left` | Left | 14.3 x 12.1 | `ArrowLeft` (new) |
| `arrow.right` | Right | 14.3 x 12.1 | `ArrowRight` (new) |
| `arrow.up` | Up | 11.9 x 14.7 | `ArrowUp` (new) |
| `arrow.down` | Down | 11.9 x 14.7 | — |
| `house` | Home | 18.6 x 16.3 | `House` |

**Layout and view.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `sidebar.left` | Sidebar | 18.4 x 14.4 | `SidebarLeft` |
| `sidebar.right` | Inspector | 18.4 x 14.4 | `SidebarRight` (new) |
| `list.bullet` | List | 15.5 x 11.5 | `ListBullet` |
| `square.grid.2x2` | Grid | 14.4 x 14.4 | `SquareGrid` |
| `macwindow` | Window | 18.4 x 14.4 | `MacWindow` (new) |
| `rectangle.3.group` | Columns | 22.0 x 14.1 | — |

**Text.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `textformat` | Fonts | 17.8 x 11.7 | — |
| `bold` | Bold | 9.4 x 11.2 | — |
| `italic` | Italic | 8.1 x 11.2 | — |
| `underline` | Underline | 9.0 x 14.1 | — |
| `text.alignleft` | Align left | 15.5 x 13.6 | `TextAlignLeft` (new) |
| `text.aligncenter` | Center | 15.5 x 13.6 | `TextAlignCenter` (new) |
| `text.alignright` | Align right | 15.5 x 13.6 | `TextAlignRight` (new) |
| `text.justify` | Justify | 15.5 x 13.6 | `TextJustify` (new) |

**Media.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `play.fill` | Play | 11.4 x 13.0 | `Play` |
| `pause.fill` | Pause | 9.6 x 13.1 | `Pause` |
| `backward.fill` | Previous | 20.8 x 11.9 | `Backward` |
| `forward.fill` | Next | 20.9 x 11.9 | `Forward` |
| `shuffle` | Shuffle | 17.9 x 14.1 | `Shuffle` |
| `repeat` | Repeat | 16.5 x 14.0 | — |
| `speaker.wave.2` | Volume | 17.4 x 14.0 | `SpeakerWave` |
| `speaker.fill` | Sound panel of the menu bar: the low end of the volume slider (macOS 27.3) | 9.4 x 13.9 | `SpeakerFill` |
| `speaker.wave.3.fill` | Sound panel: the high end of the volume slider | 21.0 x 15.3 | `SpeakerWave3Fill` |
| `speaker.wave.2.fill` | Sound panel: an output that is a speaker, at 14 pt in a circle of 26 | 17.5 x 13.9 | `SpeakerWave2Fill` |
| `speaker.wave.1.fill` | Not seen in a capture | 13.9 x 13.9 | `SpeakerWave1Fill` |
| `speaker.slash.fill` | Not seen in a capture | 14.6 x 14.9 | `SpeakerSlashFill` |
| `macmini.fill` | Sound panel: the Mac mini's own speakers, the chosen output, white on the accent circle | 20.4 x 8.4 | `MacMiniFill` |
| `display` | Sound panel: a display's speakers | 18.6 x 15.8 | `Display` |
| `tv` | Sound panel: a television | 19.6 x 15.6 | `Tv` |
| `headphones` | Not seen in a capture | 16.0 x 16.5 | `Headphones` |
| `hifispeaker.fill` | Not seen in a capture | 12.0 x 16.3 | `HifiSpeakerFill` |
| `mic` | Microphone | 11.3 x 16.8 | `Mic` (new) |
| `camera` | Camera | 19.1 x 15.1 | `Camera` (new) |

**Organize.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `tag` | Tag | 17.6 x 17.6 | `Tag` (new) |
| `flag` | Flag | 14.1 x 15.4 | `Flag` (new) |
| `pin` | Pin | 12.2 x 18.1 | — |
| `star` | Favorite | 17.6 x 16.8 | `Star` |
| `heart` | Like | 15.3 x 14.2 | `Heart` (new) |
| `bookmark` | Bookmark | 10.7 x 16.8 | `Bookmark` |
| `folder` | Folder | 17.5 x 14.1 | `Folder` |
| `person` | Person | 13.6 x 14.5 | `Person` |
| `person.crop.circle` | Account | 15.8 x 15.8 | `PersonCropCircle` (new) |

**Privacy and time.**

| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `lock` | Lock | 10.7 x 15.4 | `Lock` |
| `lock.open` | Unlock | 16.2 x 15.4 | — |
| `key` | Key | 10.5 x 19.7 | `Key` (new) |
| `eye` | Show | 21.7 x 13.3 | — |
| `eye.slash` | Hide | 21.7 x 14.3 | — |
| `clock` | Time | 15.8 x 15.8 | `Clock` |
| `calendar` | Date | 15.5 x 14.4 | `Calendar` (new) |

### 2.7 States


| Name | Use | Ink at 16 pt | Kit |
|---|---|---|---|
| `exclamationmark.triangle` | Warning | 16.4 x 14.7 | `ExclamationMarkTriangle` (new) |
| `exclamationmark.triangle.fill` | Warning (alert) | 16.4 x 14.7 | `ExclamationMarkTriangleFill` (new) |
| `exclamationmark.circle` | Problem | 15.8 x 15.8 | `ExclamationMarkCircle` (new) |
| `exclamationmark.circle.fill` | Problem (filled) | 15.8 x 15.8 | `ExclamationMarkCircleFill` (new) |
| `xmark.circle` | Failure, clear | 15.8 x 15.8 | `XMarkCircle` (new) |
| `xmark.circle.fill` | Clear (search field) | 15.8 x 15.8 | `XMarkCircleFill` (new) |
| `checkmark.circle` | Success | 15.8 x 15.8 | `CheckmarkCircle` (new) |
| `checkmark.circle.fill` | Success (filled) | 15.8 x 15.8 | `CheckmarkCircleFill` (new) |
| `info.circle` | Information | 15.8 x 15.8 | `InfoCircle` (new) |
| `info.circle.fill` | Information (filled) | 15.8 x 15.8 | `InfoCircleFill` (new) |
| `questionmark.circle` | Help | 15.8 x 15.8 | `QuestionMarkCircle` (new) |
| `questionmark.circle.fill` | Help (filled) | 15.8 x 15.8 | `QuestionMarkCircleFill` (new) |
| `plus.circle.fill` | Add (filled) | 15.8 x 15.8 | `PlusCircleFill` (new) |
| `minus.circle.fill` | Remove (filled) | 15.8 x 15.8 | `MinusCircleFill` (new) |
| `nosign` | Not allowed | 15.8 x 15.8 | `NoSign` (new) |
| `tray` | Empty | 18.4 x 13.3 | — |
| `magnifyingglass` | No results | 15.5 x 15.4 | `MagnifyingGlass` |
| `wifi.slash` | Offline | 17.9 x 14.3 | — |
| `icloud.slash` | iCloud off | 19.7 x 15.7 | — |
| `lock.slash` | Locked out | 14.8 x 16.0 | — |

`ContentUnavailableView` and the empty states of `List` and `Table` use a large `tray` or `magnifyingglass` with the title below; the kit's [`ContentUnavailableView`](../barrierkit/20-glossary.md) takes any `Symbol`.

### 2.8 Files, folders and devices

- **File and folder icons** are bitmaps. `NSWorkspace.icon(for:)` returns an `NSImage` of 32 x 32 pt for each of the 29 `UTType`s tried, with representations from 16 to 1024 pt at 1x and 2x. They are colored artwork and cannot be recreated from the public API: the theme draws its own ([ADR 0081](../decisions.md)).
- **Devices** have a monochrome SF Symbol each (below) and a colored bitmap in the system.
- **`NSImage.Name` constants**: 139 of 141 resolve (appendix A). 108 are monochrome templates (bitmaps), 31 are colored.

| Name | Device | Ink at 16 pt | Kit |
|---|---|---|---|
| `desktopcomputer` | Mac mini, iMac | 18.6 x 15.6 | `DesktopComputer` (new) |
| `laptopcomputer` | MacBook | 22.4 x 12.9 | `LaptopComputer` |
| `display` | Display | 18.6 x 15.6 | `Display` |
| `iphone` | iPhone | 10.4 x 16.5 | `Iphone` |
| `ipad` | iPad | 13.1 x 17.8 | — |
| `applewatch` | Apple Watch | 11.4 x 16.8 | — |
| `appletv` | Apple TV | 15.5 x 15.7 | — |
| `homepod` | HomePod | 12.4 x 16.3 | — |
| `airpods` | AirPods | 15.5 x 15.2 | — |
| `keyboard` | Keyboard | 19.7 x 12.2 | `Keyboard` |
| `computermouse` | Mouse | 10.8 x 17.2 | — |
| `printer` | Printer | 17.5 x 16.8 | `Printer` |
| `externaldrive` | External disk | 18.4 x 13.3 | `ExternalDrive` (new) |
| `internaldrive` | Internal disk | 18.4 x 13.3 | `InternalDrive` (new) |
| `opticaldisc` | Disc | 15.8 x 15.8 | — |
| `tv` | Television | 19.6 x 15.6 | `Tv` |
| `hifispeaker` | Speaker | 12.0 x 16.3 | — |

### 2.9 Variants and rendering modes

Probed on the 2386 names that resolve:

| Variant | Names that have it |
|---|---|
| `.fill` | 866 (761 base names with both) |
| `.circle` and `.circle.fill` | 317 each |
| `.square` and `.square.fill` | 82 and 80 |
| `.slash` | 88 |
| `.badge.plus` | 50 |
| `.rtl` | 57 |

| Mode | Names |
|---|---|
| Monochrome | all 2386 |
| Hierarchical (the alpha of layers differs) | 1438 |
| Palette with 2 layers / with 3 layers | 1478 / 19 |
| Multicolor (`preferringMulticolor`) | 474 |
| Variable value (`variableValue`) | 315 |

**Hierarchical alpha, 2026-11-21.** `iconsui alpha` and `iconsui layers` render each name with `.symbolRenderingMode(.hierarchical)` and a black foreground, and read the alpha histogram. The levels are fixed: primary 1.0, secondary 0.5, tertiary 0.25 (`symbol.hierarchy` in `components.json`). 36 of the 122 SF names the kit has draw a second layer:

| Family | Dimmed layer | Alpha |
|---|---|---|
| `*.circle`, `accessibility`, `clock`, `ellipsis.circle`, `exclamationmark.triangle` | the ring or outline | 0.5 |
| `*.circle.fill`, `exclamationmark.triangle.fill` | the disc, under the mark | 0.25 |
| `square.and.arrow.up`, `square.and.arrow.down` | the box | 0.5 |
| `arrow.up.arrow.down` | the right arrow | 0.5 |
| `doc.on.doc`, `square.on.square`, `rectangle.on.rectangle`, `macwindow.on.rectangle`, `capsule.on.rectangle`, `menubar.dock.rectangle`, `captions.bubble` | the back shape or the frame | 0.5 |
| `list.bullet`, `list.bullet.indent` | the bars; the bullets stay full | 0.5 |
| `speaker.wave.1` to `speaker.wave.3` and their `.fill` | the waves (macOS 27.3; on 2026-11-21 only the outer wave of `speaker.wave.2` was read) | 0.5 |
| `speaker.slash`, `speaker.slash.fill` | the speaker; the slash stays full | 0.5 |
| `desktopcomputer`, `display`, `tv`, `laptopcomputer` | the screen, a filled area | 0.25 |
| `hifispeaker.fill` | the ring of each cone | 0.25 |
| `switch.2` | the upper switch's outline; its knob and the lower switch stay full (2026-12-24) | 0.5 |
| `light.max` | the rays and the two side bars; the middle bar stays full (2026-12-24) | 0.5 |
| `rotate.left`, `rotate.right` | the square; the arrow stays full (2026-12-24) | 0.5 |
| `tag.slash` | the tag and its hole; the slash stays full (2026-12-24) | 0.5 |
| `macwindow` | the frame; the three dots stay full | 0.5 |

The other 88 are drawn at 1.0 in both modes (`wifi`, `folder.fill`, `battery.100`, `sidebar.left`). Six of the names drawn on 2026-12-24 (section 3.4) have a second layer, and the kit draws each: at 0.5 the bell of `bell.badge.fill` under its badge, the ring of `safari` round its needle, the two lower sheets of `square.stack.3d.up.fill` and the screwdriver of `wrench.and.screwdriver`; at 0.25 the disc of `star.circle.fill` and of `list.bullet.circle.fill`, as the other `*.circle.fill`. `hourglass` fills its sand at 0.25 in this mode only; the kit leaves it open, as the monochrome mode does. `timer`, redrawn that day, has a second layer too: its ring and the line from its top at 0.5, under a hand that stays full; the kit draws it. So do `rotate.left`, `rotate.right` and `tag.slash`, read that day, and the kit draws each; it also dims the ring of `play.circle`, which it drew whole before. The kit draws monochrome in one color (`currentColor`) and hierarchical for 60 of the 90 kit symbols that have a second layer on macOS 27.3; `printer` has none there. On macOS 27.3 `Image(systemName:)` draws the quarter tint of a screen with no rendering mode set too (alpha 63 of 255 in SwiftUI's render), so the kit paints it in every mode (`Symbol::fills`, 2026-12-24). A `.fill` variant is a second `Symbol` (`StarFill`, `XMarkCircleFill`).

## 3. Kit coverage and priority

The kit had 65 symbols. 2026-11-20 added 56 and 2026-11-21 adds 27. The `Symbol` enum has 227 variants on 2026-12-26.

| Group | In the kit | Of | Priority |
|---|---|---|---|
| Sidebar and Settings | 23 | 27 | P1 |
| Menus (standard actions) | 24 | 35 | P1 |
| Common actions | 71 | 82 | P1 |
| States | 16 | 20 | P1 |
| Devices | 7 | 17 | P3 |

The counts of 2026-11-20 are kept for the groups the new symbols do not touch; Menus gain `xmark.rectangle`, `plus.rectangle`, `rectangle.on.rectangle`, `rectangle.dashed` and `macwindow.on.rectangle`, and Common actions gain `arrow.down`, `link`, `pencil`, `square.and.pencil`, `lock.open`, `repeat`, `tray`, `doc.text`, `speaker.slash` and `speaker.wave.1`.

Priority follows use: the sidebar, the standard menus, the common actions and the states appear in every app (P1); devices and media transport appear in a few (P3).

### 3.1 Symbols drawn in this work

Each new symbol is rendered by the kit at 20 px and 4x and compared with the SF Symbol at 16 pt. The ink box of all 56 is within 0.5 of AppKit's. The mass is within 5% for 28 and within 10% for 51.

| Kit symbol | Apple name | Paint | d box | d mass |
|---|---|---|---|---|
| `ICloud` | `icloud` | stroke | own figure (section 3.4) | |
| `ArrowDownCircle` | `arrow.down.circle` | stroke | 0.06 | -5.4% |
| `MusicNote` | `music.note` | both | 0.15 | +16.5% |
| `InternalDrive` | `internaldrive` | stroke | 0.20 | -4.4% |
| `ExternalDrive` | `externaldrive` | stroke | 0.20 | +3.7% |
| `Trash` | `trash` | stroke | 0.08 | -3.4% |
| `Tag` | `tag` | stroke | 0.15 | +0.9% |
| `SquareAndArrowUp` | `square.and.arrow.up` | stroke | 0.35 | +9.1% |
| `SquareAndArrowDown` | `square.and.arrow.down` | stroke | 0.12 | +3.8% |
| `ArrowUpArrowDown` | `arrow.up.arrow.down` | stroke | 0.13 | -7.2% |
| `Line3HorizontalDecrease` | `line.3.horizontal.decrease` | stroke | 0.03 | -8.0% |
| `InfoCircle` | `info.circle` | stroke | 0.06 | -10.0% |
| `PlusCircle` | `plus.circle` | stroke | 0.06 | -2.7% |
| `MinusCircle` | `minus.circle` | stroke | 0.06 | -5.4% |
| `XMarkCircle` | `xmark.circle` | stroke | 0.06 | -4.9% |
| `CheckmarkCircle` | `checkmark.circle` | stroke | 0.06 | -7.7% |
| `ExclamationMarkCircle` | `exclamationmark.circle` | stroke | 0.06 | -3.0% |
| `QuestionMarkCircle` | `questionmark.circle` | stroke | 0.06 | -1.9% |
| `ExclamationMarkTriangle` | `exclamationmark.triangle` | stroke | 0.07 | +1.8% |
| `NoSign` | `nosign` | stroke | 0.06 | -4.8% |
| `ArrowLeft` | `arrow.left` | stroke | 0.19 | -9.3% |
| `ArrowRight` | `arrow.right` | stroke | 0.19 | -9.3% |
| `ArrowUp` | `arrow.up` | stroke | 0.08 | -9.9% |
| `ArrowUpForward` | `arrow.up.forward` | stroke | 0.32 | -24.9% |
| `Heart` | `heart` | stroke | 0.04 | -1.2% |
| `Key` | `key` | stroke | 0.29 | +1.0% |
| `Mic` | `mic` | stroke | 0.01 | -7.8% |
| `Camera` | `camera` | stroke | 0.11 | -5.9% |
| `Envelope` | `envelope` | stroke | 0.05 | +0.8% |
| `Calendar` | `calendar` | stroke | 0.08 | +1.1% |
| `Flag` | `flag` | stroke | 0.19 | -1.0% |
| `PaperPlane` | `paperplane` | stroke | 0.13 | -0.3% |
| `Scissors` | `scissors` | both | 0.33 | -5.4% |
| `XMarkCircleFill` | `xmark.circle.fill` | solid | 0.06 | -6.1% |
| `PlusCircleFill` | `plus.circle.fill` | solid | 0.06 | -6.8% |
| `MinusCircleFill` | `minus.circle.fill` | solid | 0.06 | -5.2% |
| `CheckmarkCircleFill` | `checkmark.circle.fill` | solid | 0.06 | -5.7% |
| `ExclamationMarkCircleFill` | `exclamationmark.circle.fill` | solid | 0.06 | -5.2% |
| `InfoCircleFill` | `info.circle.fill` | solid | 0.06 | -1.0% |
| `QuestionMarkCircleFill` | `questionmark.circle.fill` | solid | 0.06 | -9.2% |
| `ExclamationMarkTriangleFill` | `exclamationmark.triangle.fill` | solid | 0.07 | +0.4% |
| `GearShape` | `gearshape` | stroke | 0.00 | -3.2% |
| `ArrowClockwise` | `arrow.clockwise` | stroke | 0.50 | +1.5% |
| `ArrowCounterclockwise` | `arrow.counterclockwise` | stroke | 0.50 | -0.3% |
| `TextAlignLeft` | `text.alignleft` | stroke | 0.08 | -0.9% |
| `TextAlignCenter` | `text.aligncenter` | stroke | 0.08 | -0.1% |
| `TextAlignRight` | `text.alignright` | stroke | 0.08 | -1.0% |
| `TextJustify` | `text.justify` | stroke | 0.08 | -2.2% |
| `MacWindow` | `macwindow` | stroke | 0.33 | +17.6% |
| `SidebarRight` | `sidebar.right` | stroke | 0.33 | +5.8% |
| `DocOnDoc` | `doc.on.doc` | stroke | 0.01 | -14.0% |
| `ArrowUturnBackward` | `arrow.uturn.backward` | stroke | 0.09 | -8.9% |
| `ArrowUturnForward` | `arrow.uturn.forward` | stroke | 0.34 | -8.5% |
| `PersonCropCircle` | `person.crop.circle` | solid | 0.06 | -9.3% |
| `Eject` | `eject` | stroke | 0.10 | -2.9% |

The paint is `stroke` (an outline at the stroke of the `Image`), `solid` (filled, no stroke) or `both` (filled and stroked).

### 3.2 Symbols drawn on 2026-11-21

The same bench (`~/src/probes/icons-design`, `d4.py` and `emit4.py`), at stroke 1.0 against the 2026-11-20 targets. `d box` is the larger of the width and height error in grid units. The paint is as in 3.1.

| Kit symbol | Apple name | Paint | d box | d mass |
|---|---|---|---|---|
| `ArrowDown` | `arrow.down` | stroke | 0.06 | -10.0% |
| `Link` | `link` | stroke | 0.29 | -14.8% |
| `Pencil` | `pencil` | solid | 0.07 | -2.3% |
| `SquareAndPencil` | `square.and.pencil` | stroke | 0.09 | +11.6% |
| `LockOpen` | `lock.open` | stroke | 0.05 | +8.1% |
| `LockFill` | `lock.fill` | solid | 0.08 | -0.9% |
| `StopFill` | `stop.fill` | solid | 0.08 | -1.2% |
| `Repeat` | `repeat` | stroke | 0.04 | +9.5% |
| `CheckmarkSquare` | `checkmark.square` | stroke | 0.11 | -1.3% |
| `Tray` | `tray` | stroke | 0.16 | +3.4% |
| `DocText` | `doc.text` | stroke | 0.08 | +0.0% |
| `XMarkRectangle` | `xmark.rectangle` | stroke | 0.27 | -2.9% |
| `PlusRectangle` | `plus.rectangle` | stroke | 0.27 | -2.7% |
| `RectangleOnRectangle` | `rectangle.on.rectangle` | stroke | 0.11 | -10.2% |
| `RectangleDashed` | `rectangle.dashed` | stroke | 0.27 | -5.4% |
| `MacWindowOnRectangle` | `macwindow.on.rectangle` | stroke | 0.11 | -15.9% |
| `ArrowRightCircle` | `arrow.right.circle` | stroke | 0.05 | -4.3% |
| `ArrowLeftCircle` | `arrow.left.circle` | stroke | 0.05 | -4.3% |
| `ArrowUpCircle` | `arrow.up.circle` | stroke | 0.05 | -4.3% |
| `ChevronRightCircle` | `chevron.right.circle` | stroke | 0.05 | -7.8% |
| `ChevronLeftCircle` | `chevron.left.circle` | stroke | 0.05 | -7.8% |
| `PlayCircle` | `play.circle` | stroke | 0.05 | -6.9% |
| `PauseCircle` | `pause.circle` | stroke | 0.05 | -10.3% |
| `HeartFill` | `heart.fill` | both | 0.03 | -6.1% |
| `CameraFill` | `camera.fill` | both | 0.09 | -5.7% |

The lab agrees with the bench: the ink box of all 27 is within 0.36 of AppKit's and the mass is within 10% for 24 (`Link`, `SquareAndPencil`, `MacWindowOnRectangle` and `PauseCircle` are 10.6% to 15.7% off). Of the 83 symbols of the lab, 40 are within 0.5 of the ink box and 5% of the mass and 70 within 10%. `HeartFill` and `CameraFill` share the path of `Heart` and `Camera` and paint it filled and stroked (the lens of the camera is cut out by the even-odd rule). `ArrowDown` was the name of `arrow.down.to.line`; that symbol is now `ArrowDownToLine`.

The frame test of the same day found four of the 56 symbols of 2026-11-20 cut by the 16 grid, and moved them inside: `ICloud` 0.25 right, `Key` scaled to 0.985, `DocOnDoc` 0.12 up, `Scissors` scaled to 0.97 (its box error went from 0.33 to 0.55: SF's own ink is 20.1 pt wide, wider than the 20 px frame).

`Paperclip` (`paperclip`) was tried and left out: the spiral of the SF symbol needs a hand-fitted curve and the first fit did not read as a clip.

### 3.3 The 65 older symbols

The 65 older symbols were drawn before this frame, at the stroke of 1.4. Remeasured on 2026-11-21 at stroke 1.0 against the same targets, 35 of the 63 that have an SF name were more than 1.5 grid units off in the ink box (`Backward`, `Forward`, `Dot`, `ChevronLeftForwardSlashChevronRight` and `Battery` by 4 to 8; `House`, `Folder`, `SidebarLeft`, `Star` and 21 more by 2 to 4), mostly too small, at 0.8 to 0.9 of SF's ink.

**Redrawn on 2026-11-22.** 36 of them are drawn again with the bench (`d5.py`, `emit5.py`) and the lab reads them; `d box` is the larger error in grid units against the SF ink at 16 pt. `ChevronLeftForwardSlashChevronRight`, `Forward`, `Backward` and `Battery` are wider than the grid (17.3, 16.7, 16.7 and 18.5 units): they are fitted to 15.8 units wide with the same proportions, so their `d box` is the cap, not an error.

| Kit symbol | Apple name | Paint | d box | d mass |
|---|---|---|---|---|
| `ChevronLeftForwardSlashChevronRight` | `chevron.left.forwardslash.chevron.right` | stroke | 2.10 | -22.1% |
| `Forward` | `forward.fill` | solid | 1.40 | -11.1% |
| `Backward` | `backward.fill` | solid | 1.33 | -11.2% |
| `Circle` | `circle` | stroke | 0.06 | -7.2% |
| `Square` | `square` | stroke | 0.13 | -2.2% |
| `Battery` | `battery.100` | solid | 3.59 | -30.5% |
| `Captions` | `captions.bubble` | stroke | 0.07 | +2.4% |
| `SquareOnSquare` | `square.on.square` | stroke | 0.06 | -8.1% |
| `GoBackward` | `gobackward` | stroke | 0.17 | -1.0% |
| `GoForward` | `goforward` | stroke | 0.17 | -1.0% |
| `House` | `house` | stroke | 0.08 | -14.5% |
| `SidebarLeft` | `sidebar.left` | stroke | 0.08 | +4.4% |
| `Film` | `film` | stroke | 0.08 | -8.3% |
| `Photo` | `photo` | stroke | 0.08 | -32.7% |
| `Keyboard` | `keyboard` | stroke | 0.24 | -6.5% |
| `Briefcase` | `briefcase` | stroke | 0.11 | -8.4% |
| `Bed` | `bed.double` | stroke | 0.10 | -16.9% |
| `Shuffle` | `shuffle` | stroke | 0.12 | -6.1% |
| `CapsuleOnRectangle` | `capsule.on.rectangle` | stroke | 0.10 | -11.5% |
| `CapsuleOnRectangleFill` | `capsule.on.rectangle.fill` | both | 0.14 | -11.2% |
| `ChevronDoubleRight` | `chevron.forward.2` | stroke | 0.11 | -20.7% |
| `Folder` | `folder` | stroke | 0.11 | +0.5% |
| `SlidersVertical` | `slider.vertical.3` | stroke | 0.13 | +14.7% |
| `Printer` | `printer` | stroke | 0.07 | -18.4% |
| `MenubarDockRectangle` | `menubar.dock.rectangle` | stroke | 0.08 | -21.4% |
| `Ellipsis` | `ellipsis` | both | 0.16 | +5.4% |
| `Pause` | `pause.fill` | solid | 0.08 | -10.8% |
| `Play` | `play.fill` | solid | 0.06 | +4.1% |
| `ArrowDownToLine` | `arrow.down.to.line` | stroke | 0.08 | -11.9% |
| `Bookmark` | `bookmark` | stroke | 0.03 | -4.5% |
| `Document` | `doc` | stroke | 0.10 | -6.3% |
| `MagnifyingGlass` | `magnifyingglass` | stroke | 0.21 | -13.8% |
| `Lock` | `lock` | stroke | 0.09 | -2.9% |

All the others are within 0.25 of the box. The mass is low on the symbols whose SF stroke is thicker than the 1.0 average of a regular symbol (the chevrons and `minus` of SF are 1.12 to 1.2 units): `MagnifyingGlass`, `Printer`, `Bed`, `House`, `ArrowDownToLine`, `ChevronDoubleRight`, `MenubarDockRectangle`. `Tv` and `Display` are 42% under because the AppKit render fills the screen at about 25% alpha, which SwiftUI's monochrome mode does not draw and the kit leaves out; `Photo` is 33% under because SF fills the mountains. Of the 119 symbols of the lab, 49 are within 0.5 of the ink box and 5% of the mass and 88 within 0.5 and 10%.

**Not redrawn: five symbols that a measured control draws.** `Checkmark` (the checkbox mark and the menu check), `Star` and `StarFill` (the rating indicator), `QuestionMark` (the help button) and `Dot` (the date picker's today mark) stand in for art that AppKit draws itself, and their controls were sized to the old shapes. Drawn to the SF frame, the checkbox mark went from 4.1% to 5.6% of pixels off the AppKit one, the three-star rating from 7.5% to 25.4%, and the help button from 4.9% to 5.6% (2026-11-22). They stay as they were until those controls draw their own mark.

**Controls that changed.** The search field and the compact toolbar (`MagnifyingGlass`, `ChevronDoubleRight`), the split view toolbar (`SidebarLeft`) and the rule editor (`Ellipsis`) draw a redrawn symbol. The share of pixels off the AppKit search field moves by 0.1 percentage points and the sidebar bench is unchanged; the overflow chevrons of the compact toolbar, the rule editor's ellipsis and the split view toolbar were not compared with AppKit. The toolbar bench improves the box of `sidebar.left` (from 16.0 x 13.5 to 19.8 x 15.5 against AppKit's 20.3 x 16.0), `ellipsis` (13.5 x 2.0 to 15.8 x 3.5 against 15.8 x 4.0) and `magnifyingglass` (15.8 x 15.8 to 17.0 x 16.5 against 16.5 x 17.3); the mass of `sidebar.left` goes from 7% under to 22% over AppKit's (the toolbar stroke of 1.6 px was fitted to the old shape).

### 3.4 Symbols drawn on 2026-12-24

The speaker family, read with the overlap of section 1 (item 6). Each drawing is one construction: a box with a cone, waves as arcs about a point behind the cone that end at 34 degrees, a slash at 45 degrees that clears 0.9 pt on each side. `Before` is the overlap of the drawing it replaces; `d box` is the larger of the width and height error in points; the paint is as in 3.1.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `SpeakerFill` | `speaker.fill` | solid | new | 0.975 | 0.00 | -0.1% |
| `SpeakerWave1Fill` | `speaker.wave.1.fill` | solid | new | 0.975 | 0.13 | +0.1% |
| `SpeakerWave2Fill` | `speaker.wave.2.fill` | solid | new | 0.972 | 0.00 | +0.3% |
| `SpeakerWave3Fill` | `speaker.wave.3.fill` | solid | 0.360 | 0.980 | 0.13 | +0.8% |
| `SpeakerSlashFill` | `speaker.slash.fill` | solid | new | 0.979 | 0.25 | +1.2% |
| `SpeakerWave1` | `speaker.wave.1` | stroke | 0.702 | 0.961 | 0.13 | +4.6% |
| `SpeakerWave` | `speaker.wave.2` | stroke | 0.306 | 0.956 | 0.00 | +4.6% |
| `SpeakerSlash` | `speaker.slash` | stroke | 0.217 | 0.928 | 0.25 | +3.9% |

`SpeakerWave3Fill` was a glyph of `symbol/named.rs` fitted to 14.2 units; it is a variant now, 16.8 units wide, and draws past the grid by `Symbol::overhang`. The three stroke rows replace those of 3.2 and 3.3, and their frames are read again with the others: the earlier ones were up to 3 % wide.

The devices of the Sound panel's output rows, the same day. Each is boxes with round corners, bars and circles set from the measured edges, thicknesses and radii; the headphones are one outline of a band of three tangent arcs a side and two leaning bars with round ends. A stand, a chin, a base and a tinted screen are filled parts (`Symbol::fills`): solid or tinted at any stroke. A symbol with filled parts is drawn through a mask, so a translucent ink covers it once, as SF tints one flat coverage: without it a stand under its own stroke was darker than the outline (0.98 against 0.85 in a menu's ink, seen on Linux).

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Display` | `display` | stroke, filled parts | 0.575 | 0.991 | 0.25 | +0.5% |
| `Tv` | `tv` | stroke, filled part | 0.638 | 0.969 | 0.25 | +0.6% |
| `DesktopComputer` | `desktopcomputer` | stroke, filled parts | 0.558 | 0.987 | 0.25 | +1.0% |
| `LaptopComputer` | `laptopcomputer` | stroke, filled parts | new | 0.976 | 0.13 | +1.2% |
| `MacMiniFill` | `macmini.fill` | solid | new | 0.991 | 0.13 | +0.9% |
| `HifiSpeakerFill` | `hifispeaker.fill` | solid, tinted rings | new | 0.995 | 0.00 | +0.4% |
| `Headphones` | `headphones` | solid | new | 0.969 | 0.00 | +0.7% |

The three older rows replace those of 3.1 and 3.3; the mass counts the tint. `LaptopComputer` (18.2 units) and `MacMiniFill` (16.3) draw past the grid.

The symbols the menu bar and Control Center show all the time, the same day. Each is circles, arcs between measured centres and radii, capsules and straight bars: the Wi-Fi bands lie between two circles each and end round, over a wedge with a round apex; the moon is two circles; the switches are capsules; the bell's half is a knob, a neck, two shoulder arcs, a straight run, a flare and the rim's corner, each leaving where the last one ended and in its direction. A bar SF draws thicker than the regular stroke (the glass's handle at 1.85 pt and its ring at 1.33, the rays at 1.36) is two strokes side by side, so it stays a stroke at every weight. An arc of about half a turn is written as two quarters: its rounded radius would otherwise decide where its centre falls.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Wifi` | `wifi` | fill and stroke | 0.630 | 0.984 | 0.09 | +0.6% |
| `Moon` | `moon` | stroke | 0.457 | 0.948 | 0.07 | +4.0% |
| `MoonFill` | `moon.fill` | fill and stroke | new | 0.980 | 0.07 | +1.7% |
| `Switch2` | `switch.2` | solid | 0.534 | 0.988 | 0.02 | -0.3% |
| `MagnifyingGlass` | `magnifyingglass` | stroke | 0.730 | 0.989 | 0.01 | -0.2% |
| `Bell` | `bell` | stroke | 0.367 | 0.939 | 0.13 | +3.4% |
| `Mic` | `mic` | stroke | 0.613 | 0.925 | 0.07 | +6.6% |
| `Battery` | `battery.100` | solid | 0.672 | 0.991 | 0.00 | +0.9% |
| `SunMaxFill` | `sun.max.fill` | fill and stroke | 0.871 | 0.991 | 0.03 | +0.8% |
| `LightMax` | `light.max` | stroke | new | 0.996 | 0.01 | +0.0% |

The eight older rows replace those of 3.1 and 3.3. `Battery` (18.5 units) draws past the grid, and `Switch2` is solid now. The microphone's mass is over the aim of 5 %: SF draws its line at 1.18 pt, under the regular stroke. `bluetooth` and `airdrop` are not public names (section 4), so SwiftUI renders neither: `Bluetooth` is read against AppKit's public image, below, and AirDrop has no reference yet.

System Settings' sidebar, the small sun and the Bluetooth mark, the same day. The boxes are set from the measured edges, thicknesses and corner radii; the folder's tab steps down in two equal arcs; the game controller's half is a chain of arcs like the bell's; a calendar's head is a filled part (`Symbol::fills`). `Gear` is solid: its teeth are 0.99 pt, its ring 1.02 and its spokes 1.11, under the regular stroke, so the drawing is the outline of 24 teeth about a root circle, three windows and the hub's hole. A dot larger than the stroke (the small sun's rays, the controller's buttons, the printer's light) is the stroke round a small eight-sided line: an arc tighter than the stroke comes out hollow in CoreGraphics' SVG reader. `GameController` was a glyph of `symbol/named.rs` 14.1 units wide; it is a variant now, 18.1 units, and draws past the grid.

`Bluetooth` has no symbol name, but AppKit's public `NSImage.bluetoothTemplateName` is a symbol image: `withSymbolConfiguration` draws it offscreen at 16 pt like any other, in a frame of 16 by 19 pt, and scaled to 14 pt it lies on the menu bar's own item in a capture (4 % off, as the public symbols are). Its numbers are the reference: a stem 1.35 pt thick and two arms that leave beside the stem's end, turn at the ink's right edge and end round on the left. The line is heavier than a symbol's, so every stroke is drawn twice, a tenth of a point apart.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Gear` | `gear` | solid | 0.378 | 0.963 | 0.01 | -1.2% |
| `Bluetooth` | `NSImage.bluetoothTemplateName` | stroke | 0.743 | 0.957 | 0.04 | +1.0% |
| `Folder` | `folder` | stroke | 0.451 | 0.972 | 0.00 | -0.8% |
| `Calendar` | `calendar` | stroke | 0.393 | 0.974 | 0.01 | -0.4% |
| `Keyboard` | `keyboard` | stroke | 0.443 | 0.959 | 0.01 | -3.8% |
| `Printer` | `printer` | stroke | 0.248 | 0.940 | 0.01 | +5.1% |
| `GameController` | `gamecontroller` | stroke | 0.144 | 0.952 | 0.06 | +0.2% |
| `SunMinFill` | `sun.min.fill` | fill and stroke | new | 0.995 | 0.01 | +0.2% |

The six older rows replace those of 3.1 and 3.3, and their frames are read again. The printer's mass is a tenth of a point over the aim of 5 %: SF draws its level lines at 1.16 pt and the sheet's two lines at 0.97. `WrenchAndScrewdriver` was at 0.311: SF draws it at 1.07 pt with grip lines of 0.6 pt, 0.77 pt apart, which the regular stroke would close; it is solid in the next table.

The symbols of System Settings' Notifications, Screen Time, Privacy & Security and Network tiles, the tools mark and the symbols of the desktop's widgets, the same day. Each is solid: boxes, discs and polygons with round corners set from the measured edges, thicknesses and radii, and where an outline bends (the bell's half, the hourglass's side, the mouse's side, the hand's palm, the wrench's side) a chain of arcs, each leaving where the last one ended and in its direction, its radii and turns found by a downhill search on the overlap. The phone's screen is a tinted part (`Symbol::fills`). Four symbols are lines thinner than the stroke that cross: `network` (a ring 1.07 pt thick, five lines of 0.92 pt, three discs), `globe` (the same ring, two straight lines, an oval band of four arcs and two arcs, each 1.03 pt), `wrench.and.screwdriver` (the wrench 1.02 pt, the screwdriver 1.07 pt, grip lines of 0.58 pt, measured on a render turned 45 degrees) and the VPN glyph below. Each line is a band of its own width; the bands overlap, and the symbol fills by the non-zero rule (`Symbol::parts_join`), so two bands join where they cross and an opening runs the other way. The overlap is read as before, and the kit's own paint of each symbol was laid on the system's render too.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `BellBadgeFill` | `bell.badge.fill` | solid | new | 0.976 | 0.14 | -1.1% |
| `Hourglass` | `hourglass` | solid | new | 0.970 | 0.11 | -0.2% |
| `HandRaisedFill` | `hand.raised.fill` | solid | new | 0.993 | 0.06 | -0.1% |
| `Network` | `network` | solid, joined bands | 0.560 | 0.957 | 0.02 | -1.0% |
| `Globe` | `globe` | solid, joined bands | new | 0.970 | 0.02 | +0.7% |
| `WrenchAndScrewdriver` | `wrench.and.screwdriver` | solid, joined bands | 0.311 | 0.952 | 0.05 | -0.9% |
| `ComputerMouseFill` | `computermouse.fill` | solid | new | 0.992 | 0.06 | -0.4% |
| `KeyboardFill` | `keyboard.fill` | solid | new | 0.991 | 0.01 | +0.6% |
| `Iphone` | `iphone` | solid, tinted screen | 0.470 | 0.974 | 0.04 | +0.5% |
| `SquareStack3dUpFill` | `square.stack.3d.up.fill` | solid | new | 0.980 | 0.15 | -0.9% |
| `BookClosedFill` | `book.closed.fill` | solid | new | 0.987 | 0.00 | +0.8% |
| `Safari` | `safari` | solid | new | 0.988 | 0.01 | +0.1% |
| `StarCircleFill` | `star.circle.fill` | solid | new | 0.991 | 0.02 | +0.6% |
| `ListBulletCircleFill` | `list.bullet.circle.fill` | solid | new | 0.997 | 0.02 | +0.1% |
| `ArrowTriangleUpFill` | `arrowtriangle.up.fill` | solid | new | 0.990 | 0.17 | -0.7% |
| `ArrowTriangleDownFill` | `arrowtriangle.down.fill` | solid | new | 0.994 | 0.05 | -0.3% |

`Network`, `Iphone` and `WrenchAndScrewdriver` are redrawn and their frames read again; `Iphone`'s frame was 0.7 em wide and is 1.0. `Bonjour` draws as `Network` off macOS and follows it. `Network` was a plain globe until this day, and stood for one where System Settings draws `globe`: the Language & Region tile of General, whose globe is 14.0 px across on that row's 22 px tile, the kit's size at 1. `Globe` is that symbol. The Podcasts and Journal marks of the widgets are app marks, not symbols, and are left out.

**Drawn without a reference.** System Settings' VPN and Lock Screen tiles draw glyphs with no public name, so there is no render to lay a drawing on. `Vpn` and `LockScreen` are drawn from the tile itself: the ink of each pixel of the 20 px tile in two captures of macOS 27 at 1x. A unit of the kit's grid is a pixel of the tile. VPN is `network`'s globe 10.9 px across, its ring 0.85 px and its lines 0.53 px thick, on a stem 1.14 px wide over a line 0.99 px thick and 12.0 px long with a disc of radius 1.49 px at its middle. Lock Screen is a lock 6.4 px wide whose shackle is a band 0.96 px thick, over four dots of radius 0.99 px, 3.28 px apart. Their numbers come from a downhill search on the squared difference with the tile's ink. Painted on a 20 px tile, the drawing leaves 0.035 of a pixel's ink (root mean square) for VPN and 0.02 and 0.06 for Lock Screen, and its mass is within 5 % of the tile's. At any other size they are the same drawing: macOS shows no larger one to read. The Appearance tile is a third: `Appearance` is `CircleHalf` with a disc of radius 3.1 pt about the middle of its edge, a hole over the filled half and ink over the open one by the even-odd rule. The radius comes from the same search on the two captures; the ring, the frame and the tile scale are `CircleHalf`'s, and on the kit's own tile the drawing leaves 0.04 and 0.06 of a pixel's ink in the two captures. The Wallpaper tile is a fourth: `Flower` is eight ovals 45 degrees apart, each 3.9 by 5.7 px with its middle 4.1 px from the centre, and a ring of radius 1.5 px, all lines 0.77 px thick, as joined bands; it leaves 0.05 of a pixel's ink in both captures. An oval is written as four quarter arcs: of two half arcs, the rounding of an end point moves the centre.

Six symbols that Fushi and Malaysia name most, the same day and on the same bench. `SquareGrid`, `InternalDrive` and `Photo` are solid: the lines of `square.grid.2x2` are 1.10 pt, the five slots of `internaldrive` are 0.87 pt wide, and the hills of `photo` are filled. `Document`, `Person` and `Camera` keep the stroke, on the measured centre lines: the fold of `doc` is 4.8 units of the grid a side where the kit drew 3.6, the head of `person` is an oval ring 6.7 by 7.2 pt over a dome of three arcs a side on a flat base, and the top of `camera` steps up in the middle, its dot 1.9 pt across. `Camera` and `CameraFill` shared one path; `CameraFill` keeps the old one.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `SquareGrid` | `square.grid.2x2` | solid | 0.606 | 0.966 | 0.00 | +2.3% |
| `Document` | `doc` | stroke | 0.636 | 0.973 | 0.00 | +0.8% |
| `InternalDrive` | `internaldrive` | solid | 0.399 | 0.966 | 0.02 | +0.9% |
| `Photo` | `photo` | solid | 0.504 | 0.991 | 0.00 | +0.1% |
| `Person` | `person` | stroke | 0.442 | 0.954 | 0.01 | +4.4% |
| `Camera` | `camera` | stroke | 0.471 | 0.977 | 0.01 | +0.2% |

These rows replace those of 3.1 and 3.3, and the six frames are read again. The cap-height box of `camera` sits 0.024 of the point size below the middle of its frame, so AppKit sets the symbol that far above the middle of a row; the kit now follows it.

**Fitted and left as they were: the four chevrons.** SF draws `chevron.left`, `.right`, `.up` and `.down` with a line of 1.43 pt, and sets the ink of `chevron.left` 1.06 pt left, and of `chevron.right` 0.94 pt right, of the middle of its frame. As two bars of that width that share an end, a drawing overlaps the render by 0.97 to 0.98. The kit's own controls draw these four (the table, the tree, the form's rows, the menu's submenu mark, the pop-up button, the path control and others), several with a stroke of their own that a solid would ignore, and their rows are measured with the mark in the middle of its frame. So `ChevronLeft`, `ChevronRight`, `ChevronUp` and `ChevronDown` stay strokes of the kit's width in the middle of the frame: 0.31, 0.36, 0.86 and 0.84 in place.

Seven more that either app names, the same day. `ExternalDrive` is the outline of `InternalDrive` with a disc 1.9 pt across in place of the slots, and shares its frame. `Timer` and `InfoCircle` are solid, joined bands: SF's ring is 1.32 pt thick, the line down from the top of `timer` 1.11, the bars of the i 1.10 and its stem 1.24, and the hand of `timer` tapers from 2.5 pt to 0.8. `ListBullet`, `Eject`, `Envelope` and `House` keep the stroke, on the measured centre lines: the dots of `list.bullet` are 1.9 pt across and its lines 11.9 long; the triangle of `eject` is 14.5 pt wide over a bar 4.1 tall; the flap of `envelope` is a V with a round point from the top corners, met by a line from each bottom corner; the roof of `house` passes its walls, its chimney is two strokes wide and its door is filled (`Symbol::fills`).

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `ExternalDrive` | `externaldrive` | solid | 0.417 | 0.964 | 0.02 | +1.1% |
| `ListBullet` | `list.bullet` | stroke | 0.721 | 0.993 | 0.03 | -0.1% |
| `Eject` | `eject` | stroke | 0.431 | 0.964 | 0.10 | +3.2% |
| `Timer` | `timer` | solid, joined bands | 0.606 | 0.970 | 0.02 | -0.7% |
| `InfoCircle` | `info.circle` | solid, joined bands | 0.678 | 0.980 | 0.02 | +0.4% |
| `Envelope` | `envelope` | stroke | 0.643 | 0.964 | 0.05 | +6.1% |
| `House` | `house` | stroke, filled door | 0.628 | 0.973 | 0.14 | -1.8% |

These rows replace those of 3.1 and 3.3. Five frames are read again; `Timer` and `InfoCircle` keep the frame of the circle family. The mass of `Envelope` is a point over the aim of 5 %: SF draws its lines at 1.19 pt and the kit's stroke is 1.25. In the hierarchical mode the ring of `InfoCircle` is two sub-paths, both dimmed, and `Timer` dims its ring and the line from its top (section 2.9).

Five more, the same day, the ones the two apps name most among those left. `MusicNote` and `Accessibility` are solid, joined bands: the note is a tilted oval head 5.2 by 3.9 pt under one outline for the stem, 1.04 pt wide, and a flag 4.2 tall whose edges rise to the right; the figure of `accessibility` is a head 2.0 pt across, arms and legs 0.9 thick with round ends and a body 2.2 wide, inside the ring of `info.circle`. `Lock`, `CapsuleOnRectangle` and `DocOnDoc` keep the stroke: the shackle of `lock` is a half circle of radius 3.3 on two legs; the rectangle of `capsule.on.rectangle` and the back page of `doc.on.doc` run in under the line of the shape in front and end there, with no gap, and each page has the cut corner and the fold of `doc`.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Lock` | `lock` | stroke | 0.730 | 0.963 | 0.07 | +2.7% |
| `CapsuleOnRectangle` | `capsule.on.rectangle` | stroke | 0.282 | 0.973 | 0.03 | -1.5% |
| `DocOnDoc` | `doc.on.doc` | stroke | 0.386 | 0.958 | 0.01 | +2.3% |
| `MusicNote` | `music.note` | solid, joined bands | 0.443 | 0.983 | 0.06 | -0.7% |
| `Accessibility` | `accessibility` | solid, joined bands | 0.623 | 0.976 | 0.02 | +0.1% |

These rows replace those of 3.1 and 3.3, and four frames are read again; `Accessibility` keeps the frame of the circle family. The cap-height box of `lock` sits 0.020 of the point size below the middle of its frame, as that of `lock.fill` does, and the kit follows it. The dimmed layer of the hierarchical mode is the ring of `Accessibility`, the rectangle of `CapsuleOnRectangle` and the back page of `DocOnDoc` with its fold, as before.

Seven more, the same day. `Bolt` is one outline of six corners, the same about its centre: the two long edges of each tip meet outside the ink, and the tip is the round corner between them, of radius 0.58 pt. `PersonCropCircle` is joined bands: the ring of the circle family, an oval head 5.3 by 5.8 pt, and shoulders, what a dome of radius 8.3 leaves of the ring's inside from 12.0 pt down. `CircleHalf` is that family's disc with the right half of its inside open. `MenubarDockRectangle`, `SquareAndArrowUp`, `Waveform` and `Phone` keep the stroke: a frame with the menu bar's line 2.6 pt under its top and a Dock 11.7 by 2.5 pt that the stroke fills; a box open 4.2 pt at its top with an arrow up through the opening; six lines 2.63 pt apart, from 3.6 to 16.3 pt tall; and a handset as one outline of twelve round corners, the same on both sides of the line x + y = 18.4.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Bolt` | `bolt.fill` | solid | 0.771 | 0.978 | 0.04 | -0.4% |
| `PersonCropCircle` | `person.crop.circle` | solid, joined bands | 0.773 | 0.986 | 0.02 | -0.2% |
| `MenubarDockRectangle` | `menubar.dock.rectangle` | stroke | 0.607 | 0.976 | 0.01 | +1.1% |
| `SquareAndArrowUp` | `square.and.arrow.up` | stroke | 0.693 | 0.963 | 0.07 | +0.3% |
| `CircleHalf` | `circle.lefthalf.filled` | solid | 0.705 | 0.997 | 0.02 | +0.5% |
| `Waveform` | `waveform` | stroke | 0.728 | 0.995 | 0.02 | -0.8% |
| `Phone` | `phone` | stroke | 0.297 | 0.926 | 0.10 | +3.7% |

These rows replace those of 3.1 and 3.3, and five frames are read again; `PersonCropCircle` and `CircleHalf` keep the frame of the circle family. The frame of `waveform` is 1.15 by 1.20 em where the kit's older drawing took 1.24 by 1.09. In the hierarchical mode macOS dims the menu bar's line of `menubar.dock.rectangle` with its frame, and the kit now does. The tile scales of `Bolt`, `Accessibility` and `MenubarDockRectangle` are fitted again on these drawings (section 2.3).

Six more, the same day. `FaceSmiling` is joined bands: the ring of the circle family, two oval eyes 1.8 by 2.1 pt, 2.31 pt either side of the middle, and a smile, what lies between two circles of radius 4.6 and 3.4 pt, one under the other, its two tips round. `Bed` is joined bands too: a mattress frame 19.8 pt wide on two legs 1.8 pt wide, its inside open, and behind it a headboard with two openings for the pillows. `Info` is one outline, a serif to the left of the stem's top and a bar under it, with a dot of radius 1.22 pt above: the stem is 1.41 pt wide and the bars 1.24 pt thick, so no single stroke draws both. `Shuffle` is two bands 1.28 pt wide, the same above and below the middle, each level, then down a slope of 49 degrees between two arcs of radius 3 pt, then level again into an arrowhead, a triangle with corners of radius 0.5 and 0.2 pt. `Briefcase` and `PaperPlane` keep the stroke: a case with a handle, a flap whose lower edge is a band across the case with round corners above it, and a clasp 2.6 by 3.7 pt that is also filled; and a dart of four round corners, the same on both sides of the line x + y = 19.0, with the fold from its notch to the middle of its nose's corner.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `FaceSmiling` | `face.smiling` | solid, joined bands | 0.225 | 0.988 | 0.02 | +0.2% |
| `Bed` | `bed.double` | solid, joined bands | 0.305 | 0.991 | 0.04 | -1.0% |
| `Info` | `info` | solid | 0.307 | 0.973 | 0.05 | -1.0% |
| `Briefcase` | `briefcase` | stroke, filled clasp | 0.322 | 0.981 | 0.04 | +0.4% |
| `PaperPlane` | `paperplane` | stroke | 0.369 | 0.946 | 0.03 | +3.7% |
| `Shuffle` | `shuffle` | solid, joined bands | 0.379 | 0.979 | 0.10 | -1.8% |

These rows replace those of 3.1 and 3.3, and five frames are read again; `FaceSmiling` keeps the frame of the circle family. The cap-height box of `info` sits 0.043 em under its frame's centre, so `Info` takes a cap offset. In the hierarchical mode macOS dims the ring of `face.smiling`, and the kit now does; the other five have one layer.

Nine more, the same day, the most named of those still under the aim. `Circle` is the ring of the circle family alone, and `EllipsisCircle` that ring with three dots of radius 1.11 pt, 3.65 pt apart. `Ellipsis` is three dots of radius 1.46 pt, 5.80 pt apart, and `Pause` two bars 3.84 by 12.92 pt with corners of radius 1.0 pt, their middles 5.69 pt apart. `LockFill` is a body 10.66 by 9.08 pt with corners of radius 1.7 pt and, joined to it, a shackle: a band 1.2 pt thick that goes up from the body, round a half circle of radius 3.9 pt and down again. `SquaresBelowRectangle` is a frame 18.1 by 10 pt, its line 1.25 pt and its corners of radius 2.1 pt, over five squares 2.4 pt a side, 3.72 pt apart. `ArrowshapeTurnUpRightFill` is two joined pieces: a head, a triangle of three round corners the same above and below its tip, and a tail, whose upper edge leaves the head's back edge as an arc of radius 7.0 pt, straightens and turns round an end of radius 0.9 pt, and whose lower edge comes back as an arc of radius 5.9 pt. `SquareAndPencil` is a square band 1.26 pt wide with corners of radius 3.9 pt, cut open by two lines that run along the pencil 1.06 pt from it, a pencil 1.48 pt wide at 45 degrees with a point 1.8 pt long, and its eraser 0.8 pt apart. `CircleBadge2` is a ring of radius 5.95 pt, its line 1.32 pt, and behind it, 4.23 pt to the right, what a second ring of that size shows outside the first.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `LockFill` | `lock.fill` | solid, joined | 0.804 | 0.997 | 0.00 | -0.3% |
| `Circle` | `circle` | solid | 0.770 | 0.987 | 0.04 | -0.1% |
| `Ellipsis` | `ellipsis` | solid | 0.766 | 0.975 | 0.04 | -2.3% |
| `Pause` | `pause.fill` | solid | 0.876 | 0.998 | 0.01 | -0.6% |
| `SquaresBelowRectangle` | `squares.below.rectangle` | solid | 0.443 | 0.992 | 0.04 | -1.0% |
| `ArrowshapeTurnUpRightFill` | `arrowshape.turn.up.right.fill` | solid, joined | 0.459 | 0.989 | 0.08 | +0.0% |
| `SquareAndPencil` | `square.and.pencil` | solid | 0.541 | 0.966 | 0.03 | -1.2% |
| `CircleBadge2` | `circlebadge.2` | solid, joined | 0.591 | 0.974 | 0.06 | -1.0% |
| `EllipsisCircle` | `ellipsis.circle` | solid | 0.667 | 0.986 | 0.02 | +0.2% |

These rows replace those of 3.1 and 3.3, and six frames are read again; `Circle`, `EllipsisCircle` and `CircleBadge2` keep theirs. All nine are solid, so a stroke passed to them changes nothing: `Ellipsis` was a fill and a stroke, and its dots grew with the line. In the hierarchical mode macOS dims the ring of `ellipsis.circle`, the frame of `squares.below.rectangle` and the square of `square.and.pencil`, and the kit does. No kit control is sized to `Circle`, `Ellipsis` or `Pause`: none draws the first or the last, and the rule editor's compound button and the color panel's two menu buttons give `Ellipsis` the size they give any symbol.

`Person2Fill` is not redrawn. The ink of `person.2.fill` is 21.4 pt wide in a frame of 25.25 pt, 0.6 of a grid unit past each side of the grid, so a drawing in place needs `Symbol::overhang`, which widens the element in its users.

Fifteen more, the same day: nine still under the aim, the mirror image of one of them, and five that met the overlap but not the box or the mass. Thirteen are solid, bands of the width the system draws, and seven of those are joined pieces. `GearShape` is eight teeth, a band 1.20 pt wide about a line with flat tops at radius 7.84 pt and floors at radius 5.68 pt; its outer edge is round at the tops (radius 1.27 pt) and sharp at the floors, its inner edge the other way round (0.24 and 1.29 pt), and a ring of radius 2.35 pt sits in the middle. `PlayCircle` is the ring of the circle family and a triangle 5.9 by 7.0 pt with corners of radius 0.5 pt at the back and 0.42 pt at the point. `ArrowRight` is a bar 1.40 pt thick with round ends and a head of two arms at 45 degrees, 7.4 pt long and 1.35 pt thick, that meet in a point of radius 0.71 pt. `ExclamationMarkTriangle` is a triangle with corners of radius 2.12 pt, its line 1.23 pt, a bar that narrows from 1.37 to 1.20 pt and a dot of radius 0.80 pt. `RectangleDashed` is four corner pieces of radius 2.29 pt and six dashes, 3.5 pt long above and below and 4.0 pt at the sides, all 1.24 pt thick with square ends. `Film` is a plate 18.4 by 14.4 pt with corners of radius 1.52 pt, two openings 10.3 by 5.3 pt and five openings 1.72 by 1.62 pt down each side. `RotateRight` is a square 11.75 pt a side, its line 1.28 pt and its corners of radius 1.84 pt, a line 0.94 pt thick that leaves upwards and bends to the right through arcs of radius 5.9, 2.05 and 6.16 pt, and a head, a triangle 3.4 by 4.8 pt; `RotateLeft` is its mirror image. `Trash` is a lid 15.0 by 1.17 pt, a handle, a can that narrows from 12.1 to 10.8 pt with corners of radius 1.87 pt, and three lines 0.98 pt thick. `Mic` is a capsule 5.6 by 11.0 pt, a holder of radius 5.02 pt, a stem and a foot, all 1.17 pt thick. `Printer` is a body 17.6 by 11.9 pt, open under the sheet, a tray, a sheet 11.35 by 9.3 pt, two lines 0.96 pt thick and a dot of radius 0.96 pt; its uprights are 1.23 to 1.27 pt thick and its levels 1.14 to 1.19 pt. `TagSlash` is a tag's line 1.26 pt thick, cut away 0.92 pt from a slash 1.20 pt thick on both of its sides, and a dot of radius 1.05 pt. `Play` is a triangle 11.6 by 13.1 pt with corners of radius 1.02 pt at the back and 0.86 pt at the point. `ArrowClockwise` stays a stroke: an arc of radius 6.26 pt from the right, round the bottom, to the top, a run to a point 0.3 pt under the arc's top, and two arms 4.5 pt long at 45 degrees; `ArrowCounterclockwise` is its mirror image.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `GearShape` | `gearshape` | solid | 0.693 | 0.961 | 0.02 | +0.0% |
| `PlayCircle` | `play.circle` | solid | 0.693 | 0.985 | 0.02 | +0.6% |
| `ArrowRight` | `arrow.right` | solid, joined | 0.721 | 0.981 | 0.04 | +0.1% |
| `ExclamationMarkTriangle` | `exclamationmark.triangle` | solid | 0.733 | 0.975 | 0.07 | -1.2% |
| `RectangleDashed` | `rectangle.dashed` | solid | 0.483 | 0.983 | 0.00 | -2.6% |
| `Film` | `film` | solid | 0.510 | 0.976 | 0.00 | +1.2% |
| `ArrowClockwise` | `arrow.clockwise` | stroke | 0.516 | 0.974 | 0.11 | -1.0% |
| `ArrowCounterclockwise` | `arrow.counterclockwise` | stroke | 0.550 | 0.961 | 0.12 | -1.0% |
| `RotateRight` | `rotate.right` | solid, joined | 0.591 | 0.987 | 0.04 | +0.9% |
| `RotateLeft` | `rotate.left` | solid, joined | 0.604 | 0.986 | 0.05 | +0.8% |
| `Trash` | `trash` | solid, joined | 0.908 | 0.976 | 0.08 | -1.0% |
| `Mic` | `mic` | solid, joined | 0.925 | 0.962 | 0.04 | -0.5% |
| `Printer` | `printer` | solid, joined | 0.940 | 0.980 | 0.01 | -0.8% |
| `TagSlash` | `tag.slash` | solid, joined | 0.867 | 0.993 | 0.07 | -0.7% |
| `Play` | `play.fill` | solid | 0.927 | 0.995 | 0.05 | -0.3% |

These rows replace those of 3.1, 3.2 and 3.3, and thirteen frames are read again; `Mic` and `Printer` keep theirs. The ink of `rotate.right` runs 1.9 pt past its frame's left edge, and that of `rotate.left` past its right edge. SwiftUI's render cuts it at the frame, so the two are read against AppKit's render with a margin of 3 pt; both drawings stay inside the grid. macOS draws each mirror image a little off the mirror of its twin, 0.08 pt for `rotate.left` and 0.06 pt for `arrow.counterclockwise`, and the kit does. In the hierarchical mode macOS dims the ring of `play.circle`, the triangle of `exclamationmark.triangle`, the square of `rotate.left` and `rotate.right`, and the tag of `tag.slash` with its hole; the kit does. No kit control draws any of the fifteen.

Another fifteen, the same day, all solid. `MacWindow` is a plate 18.4 by 14.4 pt with corners of radius 3.04 pt, its line 1.26 pt, and three dots of radius 0.68 pt, 2.25 pt apart; before, it had a line across and no dots. `RectangleSplit3x1` is the same plate with corners of radius 2.21 pt and two uprights 1.28 pt thick. `DocumentFill` is a page 13.1 by 16.7 pt with corners of radius 2.22 pt, its top right cut away in a step, and the folded corner, a triangle 1.07 pt from the step's two edges. `CapsuleOnRectangleFill` is a capsule 16.3 by 12.3 pt whose ends are an arc of radius 6.99 pt between two shoulders of radius 5.90 pt, and a plate 15.6 by 12.2 pt cut away 1.06 pt from it. `ExclamationMarkTriangleFill` is a triangle with corners of radius 2.10 pt; its bar narrows from 1.47 to 1.26 pt and its dot has a radius of 0.85 pt. `StopFill` is a square 12.7 pt a side with corners of radius 1.68 pt, and `CircleFill` a disc of radius 7.94 pt. The other circles are the ring of the circle family, 1.35 pt wide, or its disc, with a mark in one outline: a check mark 1.21 pt thick (1.22 pt on the disc), a cross 1.23 pt thick (1.27 pt on the disc), or an arrow 1.22 pt thick with arms of 1.03 pt. `ArrowDown` is a bar 1.36 pt thick with round ends and a head of two arms at 45 degrees, 7.4 pt long, that meet in a point of radius 0.71 pt; `ArrowUp` is its mirror image, and `ArrowLeft` that of `ArrowRight`.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `MacWindow` | `macwindow` | solid | 0.572 | 0.991 | 0.00 | -0.4% |
| `RectangleSplit3x1` | `rectangle.split.3x1` | solid | 0.599 | 0.982 | 0.00 | +0.3% |
| `DocumentFill` | `doc.fill` | solid | 0.715 | 0.995 | 0.00 | -0.4% |
| `CapsuleOnRectangleFill` | `capsule.on.rectangle.fill` | solid | 0.728 | 0.993 | 0.02 | +0.1% |
| `ExclamationMarkTriangleFill` | `exclamationmark.triangle.fill` | solid | 0.918 | 0.994 | 0.07 | -0.4% |
| `StopFill` | `stop.fill` | solid | 0.941 | 0.999 | 0.00 | +0.0% |
| `CircleFill` | `circle.fill` | solid | 0.957 | 0.998 | 0.04 | -0.2% |
| `CheckmarkCircle` | `checkmark.circle` | solid | 0.732 | 0.982 | 0.02 | +0.9% |
| `CheckmarkCircleFill` | `checkmark.circle.fill` | solid | 0.918 | 0.993 | 0.02 | +0.3% |
| `XMarkCircle` | `xmark.circle` | solid | 0.781 | 0.982 | 0.02 | +0.6% |
| `XMarkCircleFill` | `xmark.circle.fill` | solid | 0.912 | 0.997 | 0.02 | +0.3% |
| `ArrowDownCircle` | `arrow.down.circle` | solid, joined | 0.774 | 0.986 | 0.02 | +0.2% |
| `ArrowDown` | `arrow.down` | solid, joined | 0.750 | 0.987 | 0.02 | -1.6% |
| `ArrowUp` | `arrow.up` | solid, joined | 0.723 | 0.984 | 0.02 | -1.6% |
| `ArrowLeft` | `arrow.left` | solid, joined | 0.776 | 0.978 | 0.06 | -0.1% |

These rows replace those of 3.1, 3.2 and 3.3, and fourteen frames are read again; `DocumentFill` keeps the frame of `Document`. In the hierarchical mode macOS dims the frame of `macwindow` under its dots, and the kit now does; the layers of the others are as before. No kit control draws any of the fifteen. Five more stay as they were: `XMark` and `Minus` because the text field's clear button and the mixed checkbox give their size to the drawing they have, `Plus` with them, and `Forward` and `Backward` because the ink of `forward.fill` is 21.25 pt wide and the grid 20 pt, so they need an overhang.

Seventeen more, the same day, all solid. `RectangleOnRectangle` and `MacWindowOnRectangle` are a plate 15.6 by 12.2 pt with a line 1.26 pt wide, and what shows of the same plate 3.9 pt to its left and 3.6 pt above it; the second has three dots of radius 0.65 pt. `SquareOnSquare` is the same with squares 12.7 pt a side. `rectangle.stack` is a plate 16.4 by 12.9 pt under two bars with a flat foot, 13.0 and 9.7 pt long. `SquareGrid3x3` is nine cells 4.43 pt a side with a line of 1.07 pt; `SquareGrid3x1BelowLineGrid1x2` is two bars 1.18 pt thick and six cells 4.75 pt a side. `SidebarLeft` and `SidebarRight` are the plate of `MacWindow` with an upright 1.23 pt thick and three lines 2.52 pt long and 0.88 pt thick. `ListBulletIndent` is three bars 11.9 pt long, each 1.95 pt further right than the one above, with dots of radius 0.97 pt. `LockOpen` is a box 10.7 by 9.1 pt and a bow 7.9 pt wide and 1.22 pt thick that leaves its top. `Key` is a ring of outer radius 5.20 pt that opens into the blade, with two teeth. `OpticalDisc` is a ring of radii 7.96 and 6.62 pt, two rings in its middle and three spokes on each side. `Pc` is a display 15.1 by 13.4 pt with its foot; its screen and its lamp take a quarter of the ink in every mode, as the other screens. `Pencil` is a body 1.9 pt thick with a point, and the rubber. `Contract` and `Expand` are the same two arrows, half a turn apart, each a corner and a bar. `arrow.trianglehead.2.clockwise.rotate.90` is two arcs of radius 7.29 pt that run into triangles.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `RectangleOnRectangle` | `rectangle.on.rectangle` | solid | 0.441 | 0.980 | 0.01 | +0.4% |
| `MacWindowOnRectangle` | `macwindow.on.rectangle` | solid | 0.431 | 0.975 | 0.01 | -0.2% |
| `SquareOnSquare` | `square.on.square` | solid | 0.616 | 0.992 | 0.01 | -0.3% |
| `Named("rectangle.stack")` | `rectangle.stack` | solid | 0.424 | 0.990 | 0.02 | -0.1% |
| `SquareGrid3x3` | `square.grid.3x3` | solid | 0.435 | 0.977 | 0.01 | -0.2% |
| `SquareGrid3x1BelowLineGrid1x2` | `square.grid.3x1.below.line.grid.1x2` | solid | 0.909 | 0.971 | 0.01 | +0.0% |
| `SidebarLeft` | `sidebar.left` | solid | 0.558 | 0.990 | 0.00 | -0.3% |
| `SidebarRight` | `sidebar.right` | solid | 0.653 | 0.991 | 0.00 | -0.2% |
| `ListBulletIndent` | `list.bullet.indent` | solid | 0.552 | 0.972 | 0.01 | +0.0% |
| `LockOpen` | `lock.open` | solid, joined | 0.547 | 0.981 | 0.01 | +1.0% |
| `Key` | `key` | solid | 0.448 | 0.955 | 0.10 | +0.0% |
| `OpticalDisc` | `opticaldisc` | solid | 0.451 | 0.968 | 0.02 | +2.8% |
| `Pc` | `pc` | solid, two parts at 0.25 | 0.533 | 0.985 | 0.01 | +0.1% |
| `Pencil` | `pencil` | solid | 0.791 | 0.951 | 0.06 | -3.2% |
| `Contract` | `arrow.down.right.and.arrow.up.left` | solid, joined | 0.818 | 0.975 | 0.01 | +0.0% |
| `Expand` | `arrow.up.left.and.arrow.down.right` | solid, joined | 0.588 | 0.973 | 0.04 | +0.0% |
| `Named("arrow.trianglehead.2.clockwise.rotate.90")` | `arrow.trianglehead.2.clockwise.rotate.90` | solid | 0.202 | 0.979 | 0.08 | -2.1% |

These rows replace those of 3.1, 3.2 and 3.3, and the frames are read again; `Symbol::Named` has the frame of `Circle`, and `rectangle.stack` its own. The ink of `arrow.trianglehead.2.clockwise.rotate.90` runs 0.13 pt past its frame's left edge, so it is read against AppKit's render with a margin of 3 pt. In the hierarchical mode macOS dims the plate behind in `rectangle.on.rectangle` and `macwindow.on.rectangle`, and the bars of `list.bullet.indent`; the kit now does. The split view's sidebar button draws `SidebarLeft` at the size of any toolbar symbol; no other kit control draws one of these. `Bonjour` stays drawn as `Network`, since Apple's glyph is a logo, and `GearShape2` and `ChevronLeftForwardSlashChevronRight` stay as they were, since their ink is wider than the grid.

`Square2Layers3dFill` (`square.2.layers.3d.fill`) is new, the same day: a sheet 15.9 by 9.9 pt, a rhombus with round corners, over a second one 6.4 pt below it and cut away 1.1 pt from the first. It is solid, covers 0.989 of the system's render in place, with the ink box within 0.04 pt and the mass within 0.1%, and its lower sheet is dimmed at 0.5 in the hierarchical mode, as on macOS. It is the public symbol nearest to the glyph of macOS's Shortcuts widget, whose corners are rounder and whose lower sheet has round tips: that one has no public name, and the kit does not draw it.

Two more come from Control Center's small modules, read on captures of macOS 27.2.1 and 27.3 at 1x. `SquaresLeadingRectangle` (`squares.leading.rectangle`) is Stage Manager's: three squares of 3.1 pt and a window's outline, solid, 0.977 of the system's render in place, with the ink box within 0.02 pt and the mass within 0.5%; the hierarchical mode dims the window at 0.5. `AppearanceInverse` is `Appearance` with its halves swapped. Control Center draws Dark Mode with `Appearance` while it is on, in black on white, and with `AppearanceInverse` while it is off, in white on the glass, so the left half is the dark one in both. Neither has a public name.

The same captures name two more modules: Capture Screen is `menubar.dock.rectangle` and Screen Mirroring `rectangle.on.rectangle`. Stage Manager and Capture Screen are hierarchical there, and a small module draws its symbol at 22 pt in medium weight. The kit's solid symbols take no weight, so their lines are thinner there than macOS's.

`ICloud` is a figure of the kit's own since the same day: a cloud of four bumps on a flat base, the largest on the left, where Apple's has it on the right. It does not aim at `icloud`, whose symbol Apple keeps for its service, and shares 0.281 of its ink; it keeps that name's frame and, since 2026-12-28, its ink box (34.5 x 24 at 28 pt).

`Power` (`power`) and `Restart` (`restart`) are new on 2026-12-25, for the alerts of Shut Down and Restart. Both are strokes, so they take the nine weights, and neither has a second layer or a note in macOS's `symbol_restrictions.strings`. `Power` is a ring of radius 7.31 pt open 42 degrees on each side of its top, and an upright 7.0 pt long from above the opening to just over the centre. `Restart` is a triangle pointing left, 10.8 pt wide and 12.7 pt tall at the middle of its line, with corners of 0.4 and 0.45 pt; its ink sits 0.9 pt left of its frame's centre, as Apple's does.

| Kit symbol | Apple name | Paint | Before | Overlap | d box | d mass |
|---|---|---|---|---|---|---|
| `Power` | `power` | stroke | new | 0.942 | 0.06 | -4.6% |
| `Restart` | `restart` | stroke | new | 0.965 | 0.08 | -0.6% |
| `PersonCropCircleFill` | `person.crop.circle.fill` | solid | new | 0.993 | 0.02 | +0.2% |

`PersonCropCircleFill` (`person.crop.circle.fill`) is new the same day, for the alert of Log Out: the disc of the circle family with an oval head and shoulders open in it, the shoulders what a dome of 6.85 pt leaves of a circle of 6.77 inside the disc. It has no note in `symbol_restrictions.strings`; in the hierarchical mode macOS draws its disc at 0.25 and fills the person at full ink, and so does the kit.

`GearBadge` (`gear.badge`) is new on 2026-12-26, for System Settings' Software Update: the drawing of `Gear` with a disc of 2.3 on the grid at its top right and 0.95 of air around it. It has no note in `symbol_restrictions.strings`.

Three are drawn again on 2026-12-28, against AppKit's render at 64 pt on macOS 27.3; none has a note in `symbol_restrictions.strings`. The filled parts of `Eye` and `Folder` keep their size at every weight, as SF's nearly do.

| Kit symbol | Apple name | What changes | Overlap | d box | d mass |
|---|---|---|---|---|---|
| `Eye` | `eye` | as wide as SF's (17 units, past the grid), a pupil of radius 3.5 with a hole of 1.17 | 0.975 | 0.05 | -1.1% |
| `Tray` | `tray` | shoulders in diagonal and a round notch of radius 2 | 0.868 | 0.10 | +4.7% |
| `Folder` | `folder` | its bar is a filled 10.65 by 1, so it stays visible in ultralight and open in black | 0.836 | 0.10 | +1.8% |

## 4. Left out

- **Wider than the grid.** 301 of the 2386 symbols are wider than 1.25 em, so their ink does not fit the 16 grid at 20 px: `person.2`, `person.2.fill`, `folder.badge.plus`, `gearshape.2`, `forward.fill`, `backward.fill`, `chevron.left.forwardslash.chevron.right`, `macbook`, `ipad.landscape`, `tv.and.mediabox`. They need a symbol box wider than 16: `Symbol::overhang` gives one (2026-12-24) and `SpeakerWave3Fill`, `LaptopComputer`, `MacMiniFill`, `Battery`, `GameController` and `Eye` use it; the others are still fitted narrower.
- **Letter symbols.** `bold`, `italic`, `underline`, `textformat`: they need glyphs, not strokes.
- **Heavy detail.** `pin`, `wrench`, `hand.raised`, `lightbulb`, `doc.on.clipboard`, `person.crop.rectangle` and the `.badge` variants but `folder.badge.plus` and `bell.badge.fill`.
- **Private glyphs.** AirDrop, Applications, VPN, Lock Screen, Appearance, Wallpaper, Spotlight and the Family tile have no public name; VPN, Lock Screen, Appearance and Wallpaper are drawn from System Settings' tile (section 3.4). Bluetooth has no symbol name either, but AppKit's public `NSImage.bluetoothTemplateName` draws it at any size (section 3.4).
- **Environment weights and scales.** `Image::font_weight` and `Image::image_scale` draw the nine weights and three scales of section 1 (2026-11-21). SwiftUI's `.fontWeight(_:)` and `.imageScale(_:)` also work on a whole subtree; the kit has no such environment value, so a control that draws a symbol keeps regular weight and medium scale.
- **Rendering modes.** Palette and multicolor are not drawn. Hierarchical is, for 59 of the 89 kit symbols that have it on macOS 27.3 (section 2.9); `variableValue` is not.
- **Names that do not resolve** on macOS 27.2.1 (of 2495): `airdrop`, `bell.and.waves.left.and.right.circle`, `bell.and.waves.left.and.right.circle.fill`, `bluetooth`, `calendar.today`, `chevron.down.to.line`, `chevron.up.to.line`, `circle.righthalf.striped.horizontal`, `clock.arrow.trianglehead.clockwise.rotate.90`, `doc.badge.arrow`, `doc.badge.bolt`, `doc.badge.bookmark`, `doc.badge.checkmark`, `doc.badge.envelope`, `doc.badge.heart`, `doc.badge.lock`, `doc.badge.paperclip`, `doc.badge.person`, `doc.badge.phone`, `doc.badge.pin`, `doc.badge.plus.fill`, `doc.badge.sparkle`, `doc.badge.star`, `doc.badge.tag`, `doc.badge.xmark`, `doc.on.doc.circle`, `doc.on.doc.circle.fill`, `flower`, `folder.badge.arrow`, `folder.badge.arrow.down`, and the rest of the 109 in `icon-names.txt`.
- **SwiftUI built-ins.** `ShareLink`, `PasteButton`, `EditButton` and the like draw their own symbols inside the framework. They were not probed.
- **Menu bar.** Whether the menu bar draws `NSMenuItem.image` for a standard item was not confirmed.

## Appendix A. `NSImage.Name` constants

Size is in points. A template is a monochrome bitmap tinted by the control.

| Constant | Size | Kind |
|---|---|---|
| `ActionTemplate` | 19 x 19 | template |
| `AddTemplate` | 18 x 16 | template |
| `Advanced` | 32 x 32 | color |
| `ApplicationIcon` | 128 x 128 | color |
| `BluetoothTemplate` | 16 x 20 | template |
| `Bonjour` | 32 x 32 | color |
| `BookmarksTemplate` | 22 x 17 | template |
| `Caution` | 32 x 32 | color |
| `ColorPanel` | 32 x 32 | color |
| `ColumnViewTemplate` | 24 x 17 | template |
| `Computer` | 32 x 32 | color |
| `DotMac` | 32 x 32 | color |
| `EnterFullScreenTemplate` | 20 x 18 | template |
| `Everyone` | 32 x 32 | color |
| `ExitFullScreenTemplate` | 20 x 18 | template |
| `FlowViewTemplate` | 18 x 10 | template |
| `Folder` | 32 x 32 | color |
| `FolderBurnable` | 32 x 32 | color |
| `FolderSmart` | 32 x 32 | color |
| `FollowLinkFreestandingTemplate` | 19 x 19 | template |
| `FontPanel` | 32 x 32 | color |
| `GoBackTemplate` | 12 x 16 | template |
| `GoForwardTemplate` | 12 x 16 | template |
| `GoLeftTemplate` | 12 x 16 | template |
| `GoRightTemplate` | 12 x 16 | template |
| `HomeTemplate` | 24 x 20 | template |
| `IChatTheaterTemplate` | 15 x 13 | template |
| `IconViewTemplate` | 19 x 17 | template |
| `Info` | 32 x 32 | color |
| `InvalidDataFreestandingTemplate` | 19 x 19 | template |
| `LeftFacingTriangleTemplate` | 12 x 16 | template |
| `ListViewTemplate` | 21 x 14 | template |
| `LockLockedTemplate` | 16 x 18 | template |
| `LockUnlockedTemplate` | 21 x 18 | template |
| `MenuMixedStateTemplate` | 18 x 4 | template |
| `MenuOnStateTemplate` | 18 x 16 | template |
| `MobileMe` | 32 x 32 | color |
| `MultipleDocuments` | 32 x 32 | color |
| `Network` | 32 x 32 | color |
| `PathTemplate` | 25 x 14 | template |
| `PreferencesGeneral` | 32 x 32 | color |
| `QuickLookTemplate` | 27 x 16 | template |
| `RefreshFreestandingTemplate` | 19 x 19 | template |
| `RefreshTemplate` | 17 x 20 | template |
| `RemoveTemplate` | 18 x 4 | template |
| `RevealFreestandingTemplate` | 19 x 19 | template |
| `RightFacingTriangleTemplate` | 12 x 16 | template |
| `ShareTemplate` | 19 x 22 | template |
| `SlideshowTemplate` | 24 x 17 | template |
| `SmartBadgeTemplate` | 14 x 14 | template |
| `StatusAvailable` | 16 x 16 | color |
| `StatusNone` | 16 x 16 | color |
| `StatusPartiallyAvailable` | 16 x 16 | color |
| `StatusUnavailable` | 16 x 16 | color |
| `StopProgressFreestandingTemplate` | 19 x 19 | template |
| `StopProgressTemplate` | 17 x 15 | template |
| `TouchBarAddDetailTemplate` | 19 x 19 | template |
| `TouchBarAddTemplate` | 18 x 16 | template |
| `TouchBarAlarmTemplate` | 18 x 19 | template |
| `TouchBarAudioInputMuteTemplate` | 17 x 20 | template |
| `TouchBarAudioInputTemplate` | 16 x 20 | template |
| `TouchBarAudioOutputMuteTemplate` | 17 x 20 | template |
| `TouchBarAudioOutputVolume` | — | does not resolve |
| `TouchBarAudioOutputVolumeHighTemplate` | 26 x 18 | template |
| `TouchBarAudioOutputVolumeLowTemplate` | 19 x 17 | template |
| `TouchBarAudioOutputVolumeMediumTemplate` | 23 x 17 | template |
| `TouchBarAudioOutputVolumeOffTemplate` | 16 x 17 | template |
| `TouchBarBookmarksTemplate` | 22 x 17 | template |
| `TouchBarColorPickerFill` | 18 x 30 | color |
| `TouchBarColorPickerFont` | 13 x 30 | color |
| `TouchBarColorPickerStroke` | 18 x 30 | color |
| `TouchBarCommunicationAudioTemplate` | 20 x 18 | template |
| `TouchBarCommunicationVideoTemplate` | 24 x 16 | template |
| `TouchBarComposeTemplate` | 21 x 20 | template |
| `TouchBarDeleteTemplate` | 18 x 21 | template |
| `TouchBarDownloadTemplate` | 19 x 19 | template |
| `TouchBarEnterFullScreenTemplate` | 20 x 18 | template |
| `TouchBarExitFullScreenTemplate` | 20 x 18 | template |
| `TouchBarFastForwardTemplate` | 24 x 15 | template |
| `TouchBarFolderCopyToTemplate` | 25 x 18 | template |
| `TouchBarFolderMoveToTemplate` | 23 x 17 | template |
| `TouchBarFolderTemplate` | 23 x 17 | template |
| `TouchBarGetInfoTemplate` | 19 x 19 | template |
| `TouchBarGoBackTemplate` | 12 x 16 | template |
| `TouchBarGoDownTemplate` | 18 x 10 | template |
| `TouchBarGoForwardTemplate` | 12 x 16 | template |
| `TouchBarGoUpTemplate` | 18 x 10 | template |
| `TouchBarHistoryTemplate` | 19 x 19 | template |
| `TouchBarIconViewTemplate` | 19 x 17 | template |
| `TouchBarListViewTemplate` | 21 x 14 | template |
| `TouchBarMailTemplate` | 24 x 16 | template |
| `TouchBarNewFolderTemplate` | 25 x 19 | template |
| `TouchBarNewMessageTemplate` | 21 x 18 | template |
| `TouchBarOpenInBrowserTemplate` | 19 x 19 | template |
| `TouchBarPauseTemplate` | 14 x 16 | template |
| `TouchBarPlayPauseTemplate` | 28 x 15 | template |
| `TouchBarPlayTemplate` | 14 x 16 | template |
| `TouchBarPlayheadTemplate` | 7 x 30 | color |
| `TouchBarQuickLookTemplate` | 27 x 16 | template |
| `TouchBarRecordStartTemplate` | 19 x 19 | template |
| `TouchBarRecordStopTemplate` | 18 x 16 | template |
| `TouchBarRefreshTemplate` | 17 x 20 | template |
| `TouchBarRemoveTemplate` | 18 x 4 | template |
| `TouchBarRewindTemplate` | 24 x 15 | template |
| `TouchBarRotateLeftTemplate` | 19 x 20 | template |
| `TouchBarRotateRightTemplate` | 19 x 20 | template |
| `TouchBarSearchTemplate` | 20 x 19 | template |
| `TouchBarShareTemplate` | 19 x 22 | template |
| `TouchBarSidebarTemplate` | 24 x 17 | template |
| `TouchBarSkipAhead15SecondsTemplate` | 19 x 21 | template |
| `TouchBarSkipAhead30SecondsTemplate` | 19 x 21 | template |
| `TouchBarSkipAheadTemplate` | 30 x 15 | template |
| `TouchBarSkipBack15SecondsTemplate` | 19 x 21 | template |
| `TouchBarSkipBack30SecondsTemplate` | 19 x 21 | template |
| `TouchBarSkipBackTemplate` | 30 x 15 | template |
| `TouchBarSkipToEndTemplate` | 19 x 15 | template |
| `TouchBarSkipToStartTemplate` | 19 x 15 | template |
| `TouchBarSlideshowTemplate` | 24 x 17 | template |
| `TouchBarTagIconTemplate` | 23 x 21 | template |
| `TouchBarTextBoldTemplate` | 14 x 14 | template |
| `TouchBarTextBoxTemplate` | 25 x 17 | template |
| `TouchBarTextCenterAlignTemplate` | 21 x 16 | template |
| `TouchBarTextItalicTemplate` | 13 x 14 | template |
| `TouchBarTextJustifiedAlignTemplate` | 21 x 16 | template |
| `TouchBarTextLeftAlignTemplate` | 21 x 16 | template |
| `TouchBarTextListTemplate` | 21 x 14 | template |
| `TouchBarTextRightAlignTemplate` | 21 x 16 | template |
| `TouchBarTextStrikethroughTemplate` | 18 x 15 | template |
| `TouchBarTextUnderlineTemplate` | 14 x 17 | template |
| `TouchBarUserAddTemplate` | 22 x 20 | template |
| `TouchBarUserGroupTemplate` | 27 x 18 | template |
| `TouchBarUserTemplate` | 18 x 17 | template |
| `TouchBarVolume` | — | does not resolve |
| `TouchBarVolumeDownTemplate` | 19 x 17 | template |
| `TouchBarVolumeUpTemplate` | 26 x 18 | template |
| `TrashEmpty` | 32 x 32 | color |
| `TrashFull` | 32 x 32 | color |
| `User` | 32 x 32 | color |
| `UserAccounts` | 32 x 32 | color |
| `UserGroup` | 32 x 32 | color |
| `UserGuest` | 32 x 32 | color |
