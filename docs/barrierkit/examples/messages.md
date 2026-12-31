# Tell the person something

Alerts, popovers, sheets and short messages. From the one that stops everything to
the one that goes away by itself.

## Which one do you need?

| You want to | Use |
|---|---|
| Ask before something that cannot be undone | An alert |
| Say that something is done, and offer to undo it | A toast |
| Say something that stays true for a while | A banner |
| Show a detail of what was pressed | A popover |
| Ask for a few answers before going on | A sheet |
| Show more of a page over the same page | A bottom sheet |

Prefer a toast with **Undo** to an alert. People press OK without reading.

## Ask before deleting

A file with three buttons: one asks for a new name, one shows a small note and one
asks **Delete this file?**

![A window called Presentations with an alert that asks Delete this file? and offers Cancel and Delete](../assets/examples/presentations.webp)

- **Program:** [`presentations.rs`](../../../crates/bk/examples/presentations.rs)
- **In SwiftUI:** `.sheet(isPresented: $renaming) { … }`, `.popover(isPresented: $info) { … }` and `.alert("Delete this file?", isPresented: $deleting) { … }`

| Do this | What happens |
|---|---|
| Press **Rename…** | A sheet opens over the window with the name ready to change |
| Type a name and press Enter | The sheet closes and the window shows the new name |
| Press **Info** | A note opens beside the button; a click outside closes it |
| Press **Delete…** | The alert opens |
| Press **Delete** in it | It closes, and the name changes to **Deleted** |
| Press Escape in the sheet or the alert | It closes and nothing changes |

**How it works**

1. Each one shows while a state is true: `.alert(deleting, || …)`. The button sets it
   to true. The kit sets it back to false for the alert and the popover. **A sheet
   closes only when your code writes false**, here in both of its buttons.
2. `Alert::new(title, detail)` says what will happen. `.destructive()` paints the
   button red, and `.confirm("Delete", …)` runs only when they press it.
3. The sheet edits `draft`, a copy of the name, so Cancel loses nothing.
   `SheetButtons` are its two buttons, and `.keyboard_shortcut(Shortcut::DEFAULT_ACTION)`
   makes Enter press the second.
4. `.popover(state, size, || …)` points at the view it is on, so it goes on the
   `rect()` around the button and not on the whole column.

Name the button after what it does, **Delete**, never OK. The three dots of
**Delete…** say that a question comes first.

**Read more:** [Alerts](../11-views.md#alert), [Popover](../07-menus-and-popovers.md#popover)

## Open a popover or a sheet yourself

The two views of the example above without a state: a popover at a place you name, or
a sheet.

![A popover under a Show button; it points at the button and says Popover content](../assets/examples/popups.webp)

- **Program:** [`popups.rs`](../../../crates/bk/examples/popups.rs). Run it with `-- sheet` for
the sheet.
- **In SwiftUI:** nothing alike; AppKit has `NSPopover.show(relativeTo:of:preferredEdge:)`

| Do this | What happens |
|---|---|
| Press **Show** | The popover opens under the button |
| Press outside or press Escape | It closes |

**How it works**

1. `Popover::new(size, || content).show(area)` opens one that points at a rectangle of
   the window.
2. `Sheet::new(content)` is the sheet as a view: it is there while you draw it.

Use `.popover(…)` and `.sheet(…)` in an app: they know where they are. This program is
for a case they do not reach, such as a point of a canvas.

**Read more:** [Popover](../07-menus-and-popovers.md#popover)

## Say it is done and offer to undo

A message at the bottom that goes away by itself, and a banner at the top that stays.

![A window called Files with a banner that says You are offline and a message at the bottom that says Notes deleted, with an Undo button](../assets/examples/toasts.webp)

- **Program:** [`toasts.rs`](../../../crates/bk/examples/toasts.rs)
- **In SwiftUI:** nothing alike; the kit adds both

| Do this | What happens |
|---|---|
| Press **Delete** | The message comes up with **Undo** |
| Press **Undo** | Another takes its place: **“Notes” is back** |
| Leave the pointer on it | It waits |
| Press **Try Again** | The banner leaves |

**How it works**

1. `Toasts::new(Files)` goes once, around everything in the window.
2. Any view inside asks for it with `use_toasts()` and calls `.show("Saved")`.
3. `Toast::new(…).button("Undo", …)` adds a button. `.interrupt(…)` shows one at once,
   before the ones that wait.
4. `Banner` is for a state, not for an event: it stays while `.is_presented(…)` is
   true.

**Read more:** [`Toasts`](../11-views.md#toasts), [`Banner`](../11-views.md#banner)

## Slide a sheet over a page

A map with a bar at the bottom. Drag the bar up and a list of places covers half of
it, or all.

![A window called Map with a sheet called Places that covers its lower half](../assets/examples/bottom_sheet.webp)

- **Program:** [`bottom_sheet.rs`](../../../crates/bk/examples/bottom_sheet.rs)
- **In SwiftUI:** `.sheet(isPresented: $isOpen) { … }.presentationDetents([.medium, .large])`

| Do this | What happens |
|---|---|
| Press **Places** or drag it up | The sheet opens to half |
| Drag it up again | It opens whole |
| Drag it down, press outside or press Escape | It closes |

**How it works**

1. `BottomSheet::new(label, is_open, places).child(map)` puts the sheet over the map.
2. `.presentation_detents([Medium, Large])` are the heights where it stops.
3. `.bar("Places")` leaves a bar in sight while it is closed, so people know that there
   is something.
4. Escape works because the **Close** button has `Shortcut::CANCEL_ACTION`.

**Read more:** [`BottomSheet`](../11-views.md#bottomsheet)

## See also

- [Ask before closing a window with changes](files-and-menus.md#open-and-save-a-document)
- [Offer other ways to do the same thing](controls.md#offer-other-ways-to-do-the-same-thing)
