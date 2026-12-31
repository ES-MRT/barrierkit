# Files, clipboard and menus

How an app works with the rest of the computer: the files of the person, what they
copy and the menu bar.

## Ask for a file

Two buttons: one opens the system's window to choose pictures, the other asks where to
save one.

![A window called Pictures with the buttons Import and Export over the text Nothing chosen](../assets/examples/file_dialogs.webp)

- **Program:** [`file_dialogs.rs`](../../../crates/bk/examples/file_dialogs.rs)
- **In SwiftUI:** `.fileImporter(isPresented: $importing, allowedContentTypes: [.png]) { … }`

| Do this | What happens |
|---|---|
| Press **Import…** and choose two pictures | The text says **2 picture(s)** |
| Press **Export…** and choose a place | The text says the place. No file is written |
| Press **Cancel** in the window | Nothing changes |

**How it works**

1. `.file_importer(importing, types, true, |paths| …)` shows the window while the state
   is true. The `true` lets the person choose several.
2. `ContentType::extension("png")` leaves the other files gray. An empty list allows
   all.
3. The closure runs only when they choose. You get paths: opening or writing the file
   is up to you.
4. `.file_dialog_default_directory(…)` sets the first folder.

**Read more:** [Documents and file dialogs](../08-windows.md#documents-and-file-dialogs)

## Open and save a document

A note that knows whether it is saved. Close it with changes and it asks first.

![A window called Notes with a text field that holds a note, over a Save button](../assets/examples/documents.webp)

- **Program:** [`documents.rs`](../../../crates/bk/examples/documents.rs)
- **In SwiftUI:** `DocumentGroup(newDocument: Notes()) { … }` and `.onOpenURL { url in … }`

| Do this | What happens |
|---|---|
| Type and press **Save** | It asks for a name the first time, and only then |
| Type and close the window | It asks whether to save |

**How it works**

1. `use_document(|path| fs::write(path, …))` makes the window a document. Your closure
   is the only part that writes. If it fails, the kit says so and keeps the window
   open.
2. `document.set_edited(…)` says whether there are changes: here, whether the text
   differs from the last one saved.
3. `document.save().await` waits for the person to answer, so it runs in
   `spawn(async move { … })`.
4. `.on_open_url(…)` receives a file that the person opens with your app from the file
   manager.

**Read more:** [Documents and file dialogs](../08-windows.md#documents-and-file-dialogs)

## Copy, paste and drag

Three buttons that copy a text, a text with bold words and a picture, one that pastes,
and a text you can drag to another app.

![A window called Pasteboard with three copy buttons, a Paste button and the text Rich text with its HTML](../assets/examples/pasteboard.webp)

- **Program:** [`pasteboard.rs`](../../../crates/bk/examples/pasteboard.rs)
- **In SwiftUI:** `NSPasteboard.general` and `.draggable(transferable)`

| Do this | What happens |
|---|---|
| Press **Copy rich text**, then **Paste** | The text shows what arrived |
| Drag **Drag the rich text** to a text editor | The words land there in bold and italics |

**How it works**

1. `DragPayload` is what travels: a text, a rich text, a picture or files.
2. `Pasteboard::general().copy(&value)` puts it on the clipboard. It answers `false`
   when the system cannot hold it, as a picture on Linux: do not say **Copied** without
   looking.
3. `.paste()` gives back the best that is there, or `None`.
4. `use_drag_source().attach(view, || value)` lets the person drag a view. It is the
   same value as for copying.

Fields already copy and paste by themselves.

**Read more:** [Clipboard](../13-app.md#clipboard)

## Put a command in the menu bar

A **Counter** menu with a command that adds one. It works from the menu and with
Ctrl+K.

![A window called Actions with the text Count 2](../assets/examples/actions.webp)

- **Program:** [`actions.rs`](../../../crates/bk/examples/actions.rs)
- **In SwiftUI:** `.commands { CommandMenu("Counter") { Button("Add one") { … }.keyboardShortcut("k") } }`

| Do this | What happens |
|---|---|
| Press Ctrl+K | The count goes up |
| Choose **Add one** in the **Counter** menu of the menu bar | The same |

**How it works**

1. `const ADD: Action` is the command: an id, a title and a shortcut, written once. The
   title is a function so that it can change with the language.
2. `.commands(Commands::new().menu(Menu::new("Counter", …)))` adds the menu after the
   standard ones.
3. `use_menu_action(|id| …)` hears every command of the window. Compare the id with
   `ADD.id`.
4. `ADD.item(true)` says that it can be used now. With `false` it is gray, and the
   shortcut does nothing.

**Read more:** [Actions and shortcuts](../13-app.md#actions-and-shortcuts),
[Standard menus](../13-app.md#standard-menus)

## Count the files of a folder

Three buttons that count what is in a folder. The window never stops while it counts.

![A window called Folder Task with the text about usr and its items over three buttons](../assets/examples/folder_task.webp)

- **Program:** [`folder_task.rs`](../../../crates/bk/examples/folder_task.rs)
- **In SwiftUI:** `.task(id: folder) { count = await countItems(in: folder) }`

| Do this | What happens |
|---|---|
| Press **/usr** | The text says **Counting…** for a moment and then the number |

**How it works**

1. `use_task(folder, None, |folder| …)` runs the work on another thread and gives the
   answer as a state. Until it arrives, the state holds the first value: `None`.
2. When `folder` changes, it starts again, and an answer for the old folder is thrown
   away.
3. `task_cancelled()` turns true when no one waits for the answer. The count looks at it
   in each step and stops.

Do this with everything that reads the disk or the network. In `render` it would freeze
the window.

**Read more:** [Updates from another thread](../13-app.md#updates-from-another-thread)

## Measure time

A stopwatch with laps, as the one of a phone.

![A window called Stopwatch with the time 00:05.34 over the buttons Lap and Stop, and two laps](../assets/examples/stopwatch.webp)

- **Program:** [`stopwatch.rs`](../../../crates/bk/examples/stopwatch.rs)
- **In SwiftUI:** `TimelineView(.periodic(from: .now, by: 0.01)) { … }`

| Do this | What happens |
|---|---|
| Press **Start** | The time runs, and the buttons turn into **Lap** and **Stop** |
| Press **Lap** | The time of that moment goes to the list |
| Press **Stop**, then **Start** | It goes on from where it was |
| Press **Reset** | It goes back to zero and the laps leave |

**How it works**

1. `started` is the moment of the last start, or `None` while it is stopped, and
   `stored` is the time before it. The time shown is the sum of both.
2. `use_timeline(running, TICK)` draws the view again every 10 milliseconds while
   `running` is true, and never when it is not.
3. The time comes from the clock and not from counting the ticks. A late tick shows a
   later time, so the watch is never slow.
4. `.font_family(MONO.family)` uses letters of one width, so the numbers do not dance.

**Read more:** [Timers](../08-windows.md#timers)

## See also

- [Search files by name](lists.md#search-files-by-name)
- [Remember a setting](state.md#remember-a-setting)
