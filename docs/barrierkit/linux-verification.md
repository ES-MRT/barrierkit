# Linux verification

**Goal:** tell, feature by feature, whether the Linux backend works.
**Scope:** from a clean checkout on Linux to a filled result table: it starts
at `nix develop` and ends when every row has a result. Who provides each
feature is in
[Who provides what on each platform](18-platform.md#who-provides-what-on-each-platform).
**Reader:** whoever checks a change on Linux, with a GPU and Vulkan.
**Inputs:** this checkout; a Malaysia session for the rows marked *Malaysia*;
a GNOME or KDE session for the rows marked *portal*.
**Output:** a result for each row of the table in step 5, the compiler and clippy
output of step 2, and the logs of the rows that failed.

## Steps

1. Enter the dev shell at the root of the checkout:

   ```sh
   nix develop
   ```

2. Run the checks. `./dev.sh check` runs clippy with `-D warnings` over the
   whole workspace, the Linux backend and the `shell` feature included:

   ```sh
   ./dev.sh check
   cargo test --workspace
   ```

   A compile error stops here: fix it before step 3, since the recipes build
   the same code.
3. Open a session for the row: *Malaysia* rows under Malaysia
   ([Try it under Malaysia](18-platform.md#try-it-under-malaysia) says how to
   point `WAYLAND_DISPLAY` at it), *portal* rows under GNOME or KDE, *any*
   rows under either.
4. Launch the recipe of the row, with the log on. The recipes install no
   logger: add `bk::init_tracing();` as the first line of the recipe's `main`,
   and do not commit it.

   ```sh
   RUST_LOG=bk=debug,ctappearance=debug cargo run -p bk --example <recipe>
   ```

5. Do what the row says, compare with the expected result, and write the
   row's result: pass, or what differed.

| Feature | Session | Recipe | Do and look | Expected |
|---|---|---|---|---|
| Window, title bar, traffic lights | any | `hello_world` | Open, drag by the bar, minimize, maximize, close | The kit draws the bar and lights; each light acts |
| Window styles | any | `window_designs`, `full_screen` | Open each window style | `TitleBar` shows the kit's bar; `HiddenTitleBar` and `Plain` show only what the app draws |
| App id | any | `hello_world` | Look at the app id the compositor shows (Malaysia's Dock, `WAYLAND_DEBUG=1` `set_app_id`) | `com.example.hello`, with no Malaysia prefix |
| Settings and restoration | any | `app_storage` | Tick Bold, resize the window, quit, open again | Bold stays ticked; the size comes back; `~/.config/com.example.hello/com.example.hello.domain` and `~/.local/share/com.example.hello/com.example.hello.window.state` exist |
| Settings changed outside | any | none | Use an app that reads its settings with `use_defaults` ([13](13-app.md#settings-and-restoration)); while it runs, edit its `.domain` file. `app_storage` cannot show it: `use_app_storage` reads once | The view shows the new value without a restart |
| Full screen | any | `full_screen` | Press the green light, then again | The window fills the output and comes back to its size |
| Focus mode | Malaysia | `full_screen` | Enter full screen; move the pointer to the top | Malaysia's bar slides down over the window; the title bar follows `focus_bar` ([9](09-titlebars.md#full-screen-and-focus-mode)) |
| Sidebar glass | Malaysia | `notes_sidebar` | Look at the sidebar over the wallpaper | Malaysia draws the sidebar material (a `behind_window` visual effect of `limitless_effects_v1`) |
| In-window glass, scroll edge | Malaysia | `glass_window`, `glass_toolbar` | Follow [Try it under Malaysia](18-platform.md#try-it-under-malaysia) | As that section says |
| Glass container, glass effect | Malaysia | `glass_container`, `glass_effect` | Look at the glass shapes over the content | The compositor blurs each shape; on another compositor they are solid |
| Inspector | any | `inspector` | Show the inspector | Under Malaysia the compositor blurs the detail under it with the `inspector` material; elsewhere it is solid |
| Popover | any | `popups` | Open the popover | An `xdg_popup` beside its anchor; under Malaysia it has its arrow shape |
| Sheets and alerts | any | `presentations` | Open the alert | Under Malaysia, a modal sheet window over its parent, on the compositor's `sheet` material; elsewhere the sheet inside the window with its shadow and a veil that keeps the window's corners; the parent takes no input |
| Documents | any | `documents` | Type, then close the window | The kit's "Save changes?" alert, buttons Save, Don't Save, Cancel |
| File dialogs | portal | `file_dialogs` | Press Import…, then Export… | The portal's chooser opens in the temporary folder; Import shows only `png` and `jpg` files, in any case; Export offers `Picture.png` |
| Pasteboard | any | `pasteboard` | Copy the text, paste it in another app; copy the image, then press Paste; copy two files in Nautilus, then press Paste | Text pastes; after Copy image, Paste still shows the text: Linux holds no images, so the image copy changes nothing; after the Nautilus copy, Paste shows "2 file(s)" |
| Drag picture | any | none | In an app with a `CollectionView` or `Table` and `.drag_preview` (Fushi's icon or list view), drag one item, then two | Each item's icon and name, translucent, follow the pointer where they were picked; two show a red badge with 2; the picture goes when the drop ends |
| Drop on a folder | any | none | In Fushi's icon view, drag a file onto a folder of the same window, then onto a second window showing another folder | The file moves into that folder each time |
| Light and dark | portal | `hello_world` | Switch the desktop between light and dark | The window follows while it runs |
| High contrast, reduced motion | portal | `with_animation` | Turn on the desktop's high contrast, then reduced motion, and press the button | The colors take the increased-contrast palette; the change jumps with no animation |
| Accessibility | any | `accessibility` | Read the window with Orca or Accerciser | Each control has its role and label |
| Keyboard, text input | any | `documents` | Type, use an input method, right-click the field | Text and composed text arrive; the edit menu opens |
| Single instance, notifications, secrets, status item | any | none | Use an app that calls `app::launch`, `notifications::post`, `Secrets` or `StatusItem` ([13](13-app.md#single-instance)) | A second launch raises the first window; a banner; a stored secret; an icon in the status area |
| Shell surfaces | Malaysia | none | Run Malaysia's menu bar and Dock built at this rev | They draw and take input |

6. Send back the table, the output of step 2, and the log of each failed row.
