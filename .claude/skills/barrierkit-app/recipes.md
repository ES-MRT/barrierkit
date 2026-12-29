# Recipes

**Goal:** start a program from a whole `src/main.rs` that already compiles.
**Scope:** one program per common task. Each item's reference lives in its
chapter; the names are in the [glossary](../../../docs/barrierkit/20-glossary.md).
**Reader:** an AI agent sent here by [`SKILL.md`](SKILL.md), or a person.
**Input:** a task. **Output:** the closest program, ready to change.

## Steps

1. Find the recipe closest to the task in the list below.
2. Copy its file from [`crates/bk/examples/`](../../../crates/bk/examples/) into `src/main.rs`. Each file is
   an example of `bk`, so `./dev.sh check` builds and lints it; inside the
   kit, `cargo run -p bk --example <name>` opens it.
3. Change only what the task needs.
4. Build it (on Linux, inside `nix develop`) and go through the [checklist](checklist.md).

## 1. Text in a window

SwiftUI: `WindowGroup { Text("Hello, world").font(.title).padding(40) }`

The program is [`crates/bk/examples/hello_world.rs`](../../../crates/bk/examples/hello_world.rs); [chapter 2](../../../docs/barrierkit/02-first-app.md#hello-world) explains it line by line.

## 2. State and a button

SwiftUI: `@State var count = 0` with `VStack { Text("\(count)"); Button("Add one") { count += 1 } }`

The program is [`crates/bk/examples/counter.rs`](../../../crates/bk/examples/counter.rs); [chapter 2](../../../docs/barrierkit/02-first-app.md#adding-state) explains it line by line.

## 3. Rows and columns

SwiftUI: `VStack(alignment: .leading, spacing: 4) { HStack { … } }`

The program is [`crates/bk/examples/rows_and_columns.rs`](../../../crates/bk/examples/rows_and_columns.rs).

## 4. A toggle bound to state

SwiftUI: `Toggle("Wi-Fi", isOn: $wifi)`

The program is [`crates/bk/examples/toggle.rs`](../../../crates/bk/examples/toggle.rs).

## 5. A settings form

SwiftUI: `Form { Section("General") { Toggle("Sounds", isOn: $sounds) } }`

The program is [`crates/bk/examples/settings_form.rs`](../../../crates/bk/examples/settings_form.rs).

For a real preferences window use `SettingsWindow` (chapter
[12](../../../docs/barrierkit/12-patterns.md)).

## 6. A reusable view

SwiftUI: `struct Greeting: View { let name: String; var body: some View { … } }`

The program is [`crates/bk/examples/reusable_view.rs`](../../../crates/bk/examples/reusable_view.rs).

A `Component` must be `PartialEq`: the kit redraws it only when its fields
change. A handler field is a `Callback`
([recipe 22](#22-a-view-that-takes-a-handler)), which never compares equal, so a
component that holds one redraws with its parent every time; a bare closure
field does not compile under `#[derive(PartialEq)]`.

## 7. Drawing the whole window yourself

Use it when the window draws its own bar: a title beside the lights, a sidebar or
toolbar items. `WindowStyle::HiddenTitleBar`
in `.options(..)` leaves out the kit `Titlebar`, so you draw your own beside AppKit's
lights; [recipe 50](#50-every-swiftui-window-design) lists every design ([ADR 0115](../../../docs/decisions.md#0115--standard-menus-by-default-edit-items-reach-the-focused-text-field-macos-menus-are-appkits)).

The program is [`crates/bk/examples/custom_window.rs`](../../../crates/bk/examples/custom_window.rs).

## 8. Translated text

Follow the steps in chapter [17](../../../docs/barrierkit/17-languages.md); then every
literal above becomes `tr!("id")`, as in `Text::new(tr!("hello"))`.

## 9. A stopwatch

SwiftUI: a `Text` fed by `TimelineView(.periodic(from:by:))` with Start/Stop and Lap/Reset buttons.

The program is [`crates/bk/examples/stopwatch.rs`](../../../crates/bk/examples/stopwatch.rs).

`use_timeline(active, every)` renders the window again every `every` while
`active` is true ([8](../../../docs/barrierkit/08-windows.md)), so `Instant::now()`
in the render is the time of each tick.

## 10. Buttons in the title bar over a gradient

SwiftUI: `.toolbar { ToolbarItemGroup { … } }` over a `LinearGradient` background.

The program is [`crates/bk/examples/titlebar_over_gradient.rs`](../../../crates/bk/examples/titlebar_over_gradient.rs).

1. The gradient is a [`Backdrop`](../../../docs/barrierkit/15-backdrops-and-media.md#backdrop),
   not a hand-written `LinearGradient`: it gives the content a legible palette
   and makes the `Titlebar` transparent. Its colors come from a
   `BACKDROP_SCENES` preset or from an image (`BackdropSource::Image`).
2. The content is a `Component`, so it reads the backdrop's palette.
3. `WindowStyle::HiddenTitleBar` leaves out the kit `Titlebar`, because the window
   draws its own with buttons ([ADR 0115](../../../docs/decisions.md#0115--standard-menus-by-default-edit-items-reach-the-focused-text-field-macos-menus-are-appkits)).

## 11. Style one control

SwiftUI: a custom `ButtonStyle` given with `.buttonStyle(_:)` to one view, a stack or the whole app.

The program is [`crates/bk/examples/styled_control.rs`](../../../crates/bk/examples/styled_control.rs).

1. The theme makes every slider square and every button glass
   (`ButtonStyle::glass` is a preset: a function of the style, like SwiftUI's
   `.glass`); the stack turns its two sliders
   vertical; `.style` paints one fill red, grey while pressed, and gives the
   `LevelSlider` the `fat` preset, the Control Center bar. Each override names only what
   changes and ends with `..s`. `Theme::style` and `.control_style` take any
   control's style: the parameter's type (`|s: SliderStyle|`) picks it.
2. `Role` colors follow light, dark and contrast; the kit still applies
   reduce motion, reduce transparency and the focus ring.
3. The levels, fields and value types are in [`styles.md`](styles.md).

## 12. Controls at every size

SwiftUI: `.controlSize(.mini)`, `.small`, `.regular`, `.large` or `.extraLarge` on a button, a toggle or a slider.

The program is [`crates/bk/examples/control_sizes.rs`](../../../crates/bk/examples/control_sizes.rs).

`.control_size(ControlSize)` on a view sizes every control inside it, like SwiftUI's
`.controlSize(_:)`; `.size(ControlSize)` on one control wins over it. Both take one of five
sizes on `Button`, `MenuButton`, `PopUpButton`, `SegmentedControl`, `Checkbox`, `RadioGroup`, `Switch`,
`Slider`, `Stepper`, `TextField`, `SearchField`, `ComboBox` and `DatePicker`; the sizes are in
[chapter 5](../../../docs/barrierkit/05-controls.md#control-size).

## 13. Modifiers on controls

SwiftUI: `Button("Save") { }.padding(8).help("Save the file")` inside an `HStack`.

The program is [`crates/bk/examples/control_modifiers.rs`](../../../crates/bk/examples/control_modifiers.rs).

1. Every control takes `.padding`, `.margin`, `.width`, `.background`,
   `.corner_radius`, `.opacity`, `.help` and `.context_menu`, in any order
   ([chapter 5](../../../docs/barrierkit/05-controls.md#modifiers-on-controls)).
2. A modifier sets a property on that one node; it does not wrap it. Outer
   space is `.margin`: a second `.padding` replaces the first.
3. `.help` uses a hook: call it on every render, never inside a condition or
   a loop.

## 14. A button with a view label

SwiftUI: `Button(action: add) { Label("Add", systemImage: "plus") }`.

The program is [`crates/bk/examples/button_label.rs`](../../../crates/bk/examples/button_label.rs).

1. `.label(|| view)` takes a closure that returns the view; it replaces the
   drawn text. The string given to `Button::new` stays the accessible name
   ([chapter 5](../../../docs/barrierkit/05-controls.md#buttons)).
2. Inside the closure, `Text`, `Label` and `label()` take the button's font and
   the ink of its current state, so the symbol and the title turn white on the
   accent fill of `bordered_prominent`.
3. Use `Label` for a symbol with a title; a bare `Image::system` keeps its own
   color.

## 15. State passed to a child view

SwiftUI: `struct NameField: View { @Binding var name: String … }` used as `NameField(name: $name)`.

The program is [`crates/bk/examples/binding.rs`](../../../crates/bk/examples/binding.rs).

1. A text field takes the `State<String>` it edits. The child holds that
   `State` as a field, and the parent reads the same value.
2. Every other control takes the `State` it edits in `new` the same way, as in
   [recipe 4](#4-a-toggle-bound-to-state): the `State` is SwiftUI's `$name`. For
   a value that is no `State` of its own, see [recipe 69](#69-a-control-bound-to-a-value-kept-elsewhere).

## 16. A value from the environment

SwiftUI: `.environment(\.account, account)` above and `@Environment(\.account) var account` below.

The program is [`crates/bk/examples/environment.rs`](../../../crates/bk/examples/environment.rs).

1. The value is a type that is `Clone + PartialEq + Default`; the type is the
   key. `.environment(value)` on a view gives it to everything inside, and
   `use_environment::<T>()` below returns the nearest one, or `T::default()`.
2. A reader renders again when the value changes. A model with several fields
   holds a `State` for each ([recipe 17](#17-observable-state)).

## 17. Observable state

SwiftUI: `@Observable class Counter { var count = 0; var step = 1 }` shared through the environment.

The program is [`crates/bk/examples/observable.rs`](../../../crates/bk/examples/observable.rs).

1. The model is a `Copy` struct of `State`s. Build it in the render, then give
   it to `use_provide_context`.
2. A view re-renders for the `State`s it reads: `CountLabel` reads `count`, and
   a change to `step` does not touch it.

## 18. Moving the focus

SwiftUI: `@FocusState var field: Field?`, `.focused($field, equals: .email)` and `field = .email`.

The program is [`crates/bk/examples/focus_state.rs`](../../../crates/bk/examples/focus_state.rs).

1. `use_focus_state::<Field>()` returns a `FocusState`; `.focused(focus, value)`
   registers the controls inside a view under a value of your enum.
2. `focus.set(Some(value))` moves the focus, `focus.set(None)` takes it off and
   `focus.get()` is the focused value. `.default_focus(focus, value)` on the
   view that holds the fields focuses one of them once.

## 19. A list from data

SwiftUI: `ForEach(fruits, id: \.id) { Text($0.name) }`

The program is [`crates/bk/examples/for_each.rs`](../../../crates/bk/examples/for_each.rs).

1. `.children(iter)` takes any iterator; `.key(id)` gives each child its
   identity, so its state follows the item when the list changes.
2. A duplicate key among siblings panics in debug builds.

## 20. Views that depend on a condition

SwiftUI: `if signedIn { Text("Welcome back") } else { Button("Sign in") { … } }`

The program is [`crates/bk/examples/if_else.rs`](../../../crates/bk/examples/if_else.rs).

1. Two arms of different types need `.into_element()`.
2. `.maybe_child(opt)` adds a child only when the option is `Some`.

## 21. A command with a shortcut

SwiftUI: `.commands { CommandMenu("Counter") { Button("Add one") { … }.keyboardShortcut("k") } }`

The program is [`crates/bk/examples/actions.rs`](../../../crates/bk/examples/actions.rs).

1. The `Action` is a constant. Its item goes in a `Commands` menu, after the
   standard ones, and the shortcut works only through an enabled menu item
   ([chapter 13](../../../docs/barrierkit/13-app.md#actions-and-shortcuts)).
2. Every handler of the window receives every id, so the handler compares the
   id with `ADD.id`.
3. A button takes its own shortcut: `Button::keyboard_shortcut(Shortcut)`, with no menu
   item ([`crates/bk/examples/keyboard_shortcut.rs`](../../../crates/bk/examples/keyboard_shortcut.rs)). A menu
   item with the same key wins.
4. `.keyboard_shortcut(Shortcut)` on a view gives the shortcut to every button
   inside it that has none; `Shortcut::DEFAULT_ACTION` and `CANCEL_ACTION` are
   Enter and Escape. SwiftUI's `Button(role: .destructive)` is a plain `Button`; in an alert it is `Alert::destructive`.

## 22. A view that takes a handler

SwiftUI: `struct SaveBar: View { let onSave: () -> Void; var body: some View { Button("Save", action: onSave) } }`

The program is [`crates/bk/examples/callback.rs`](../../../crates/bk/examples/callback.rs).

1. The field is a `Callback<A, R>`. It is `Clone`, and a constructor that takes
   `impl Into<Callback<A, R>>` accepts any closure.
2. `call(arg)` runs it. It never compares equal, so `SaveBar` redraws with its
   parent ([recipe 6](#6-a-reusable-view)).
3. A closure that writes a `State` takes it by `move`, and the `State` needs
   `let mut`.

## 23. Views in list rows and table cells

SwiftUI: `List { ForEach(mail) { MailRow($0) } }` and `TableColumn("Enabled") { Toggle(..) }`.

The program is [`crates/bk/examples/list_rows.rs`](../../../crates/bk/examples/list_rows.rs).

1. `List::new(label, names)` keeps the row count and the accessible names;
   `.row(|index| view)` draws each row as a view. `Table::cell(column,
   |row| view)` does it for one column; the other columns draw their strings
   ([chapter 11](../../../docs/barrierkit/11-views.md#views-in-rows-and-cells)).
2. Inside the closure, `Text` takes the font and the ink of the row, so the
   title turns white on a selected row. `Avatar` and `Badge` keep their own
   colors.
3. A control stops the press so the row does not select: wrap it in a `rect()`
   with `.on_press(|event: Event<PressEventData>| event.stop_propagation())`.
4. Rows have a fixed height: set `TableStyle::row_height` for a taller row. The
   closure never compares equal, so the list redraws with its parent.
5. `.list_row_background`, `.list_row_separator` and `.list_row_insets` take a
   closure of the row index ([chapter 11](../../../docs/barrierkit/11-views.md#list-row-modifiers)).

## 24. Disabling a group of controls

SwiftUI: `VStack { TextField(..); Button("Save") { } }.disabled(saving)`.

The program is [`crates/bk/examples/disabled.rs`](../../../crates/bk/examples/disabled.rs).

1. `.disabled(bool)` goes after the children and takes the whole view; every
   control inside is disabled when its own flag or a view above it is.
2. The flag can change on every render: what is inside keeps its state.

## 25. Several windows

SwiftUI: `WindowGroup { }`, `Window("Inspector", id: "inspector") { }`, `Settings { }` and `@Environment(\.openWindow) var openWindow`.

The program is [`crates/bk/examples/scenes.rs`](../../../crates/bk/examples/scenes.rs).

1. `.window(..)` is the window that opens at launch. `.scene(..)` adds a
   `Window`, a `WindowGroup` or `Settings`
   ([chapter 8](../../../docs/barrierkit/08-windows.md#scenes)). A `Settings`
   of toolbar tabs is `HiddenTitleBar` and `ContentSize`: the tabs are its
   `Preference` bar and the window fits each page
   ([chapter 11](../../../docs/barrierkit/11-views.md#style)).
2. `use_open_window()` goes at the top of a component of a scene window. Its
   `open(id)` opens the scene with that id, or fronts it when it is a `Window`
   that is already open; `open_value(7)` opens the `WindowGroup::for_value`
   window with that value.
3. `use_dismiss_window()` closes this window (`dismiss()`) or every window of an
   id (`dismiss_id(id)`).
4. `.commands(Commands::new())` adds the standard menus, with a Window menu
   that lists the open windows and a Settings… item
   ([chapter 13](../../../docs/barrierkit/13-app.md#standard-menus)).

## 26. A grid of labeled rows and a toolbar

SwiftUI: `Grid(alignment: .leading) { GridRow { Text("Name").gridColumnAlignment(.trailing); Text(name) } }`, then `HStack { Button("Reset") { }; Spacer(); Button("Save") { } }`.

The program is [`crates/bk/examples/layout_grid.rs`](../../../crates/bk/examples/layout_grid.rs).

1. A `GridRow` holds the cells of one row. Every column is as wide as its widest
   cell and every row as tall as its tallest ([chapter 11](../../../docs/barrierkit/11-views.md#layout)).
2. `.grid_column_alignment(..)` on one cell aligns its whole column;
   `Grid::alignment` places the other cells.
3. `Spacer::new()` takes the space the other children leave, so the two buttons
   sit at the ends of the row.
4. `.frame()` then `.width(..)` and `.alignment(..)` is
   `.frame(maxWidth: .infinity, alignment: .leading)`.

## 27. Glass over scrolling content

SwiftUI: `ZStack(alignment: .top) { List { … }; Color.clear.frame(height: 52).background(.regularMaterial) }`, with `.scrollEdgeEffectStyle(.soft, for: .top)`.

The program is [`crates/bk/examples/glass_window.rs`](../../../crates/bk/examples/glass_window.rs).

1. `TopGlass::new()` is the first child of the element that holds the title
   bar, and the title bar is its second child: that element is drawn over the
   glass. `Material::new(12.0)` is the first child of the card it sits behind.
2. A compositor that offers `limitless_window_style_v1` 10 blurs what is under
   them and the kit draws no blur; any other makes the kit draw an opaque solid
   ([chapter 15](../../../docs/barrierkit/15-backdrops-and-media.md#who-draws-the-blur)).
3. Do not make the window's only top-level element hold the glass: it needs
   content beside it to blur.
4. To see the compositor's blur, run it under Malaysia as
   [chapter 18](../../../docs/barrierkit/18-platform.md#glass-over-the-windows-content)
   says.

## 28. A window with a sidebar on macOS

SwiftUI: `WindowGroup { NavigationSplitView { List { … } } detail: { … } }` with a `.toolbar`.

The program is [`crates/bk/examples/notes_sidebar.rs`](../../../crates/bk/examples/notes_sidebar.rs). It takes `title-bar` or `plain` to try the
other window styles; without an argument it is a `HiddenTitleBar` window.

1. `WindowOptions::window_style(WindowStyle::HiddenTitleBar)` keeps AppKit's lights and the wallpaper tint, and the
   kit draws the bar beside them, as SwiftUI's window. Linux ignores it; the compositor decides there.
2. `Sidebar::traffic_lights(true)` holds the lights while the sidebar shows, and
   `Titlebar::with_sidebar(true)` puts the title at the start of the detail.
   [`custom_window`](../../../crates/bk/examples/custom_window.rs) and
   [`titlebar_over_gradient`](../../../crates/bk/examples/titlebar_over_gradient.rs) use the same
   option.

## 29. A toolbar window without a sidebar

SwiftUI: `NavigationStack { List { Label(..) } .navigationTitle("Tasks").toolbar { ToolbarItemGroup { Button(..) } } }`.

The program is [`crates/bk/examples/tasks_list.rs`](../../../crates/bk/examples/tasks_list.rs).

1. A `Titlebar` with items is the unified toolbar: 52 high, the lights at their
   place and the title at the start. `.toolbar_style(WindowToolbarStyle::UnifiedCompact)`
   gives the 40 high compact bar, its title also at the start, and `Expanded` a title row over the
   toolbar row ([recipe 50](#50-every-swiftui-window-design)).
2. A `ToolGroup` of two items is a 76 wide capsule and one item is a 38 circle;
   no divider, as in SwiftUI.

## 30. A change that animates only when you say so

SwiftUI: `Button("Show") { withAnimation(.smooth) { expanded.toggle() } }` and a `frame(height:)` that follows `expanded`.

The program is [`crates/bk/examples/with_animation.rs`](../../../crates/bk/examples/with_animation.rs).

1. `use_animated(target, Animation::None)` returns the value that follows
   `target`. With `Animation::None` as its default, it moves only inside a
   transaction.
2. `with_animation(animation, || expanded.toggle())` tags the change with
   `animation`: here the spring of a sheet (`SPRING_SHEET_MS`, `bounce` 0).
   Every `use_animated` whose target changes right after it uses that
   animation, and reduced motion turns it into 0 ms.
3. A change made again while the value moves goes on from the value and the
   velocity it shows.

## 31. Children that fade as one, and a shader that moves

SwiftUI: `ZStack { Circle(); Circle() }.compositingGroup().opacity(0.5)` and `.layerEffect(ShaderLibrary.pulse(.float(time)), maxSampleOffset: .zero)` inside a `TimelineView`.

The program is [`crates/bk/examples/compositing_group.rs`](../../../crates/bk/examples/compositing_group.rs).

1. `CompositingGroup::new(effect).child(..)` draws its children into one layer and
   applies `effect` to the layer: the two discs at `GroupEffect::Opacity(0.5)` show
   no darker seam where they overlap.
2. `GroupEffect::ScrollEdge { depth, progress, dark }` is the pocket under a
   toolbar where content scrolls: a blur and a tone over the first `depth`
   points, shown by `progress`. The button moves `progress` with a spring.
3. `GroupEffect::Shader` runs an SkSL image filter. `uniform shader content;`
   receives the layer. A uniform named `time` is the seconds since the group
   appeared, and the group redraws every frame while the shader has it.

## 32. Pages that push and pop

SwiftUI: `NavigationStack(path: $path) { Home() .navigationDestination(for: Route.self) { Detail($0) } }` with `NavigationLink(value:)`.

The program is [`crates/bk/examples/navigation_stack.rs`](../../../crates/bk/examples/navigation_stack.rs).

1. The app owns the route type and a `State<NavigationPath<Route>>`.
   `NavigationStack::new(path, root, |route| page)` draws the root and one page per route.
2. `NavigationLink::new(label, route)` is a button that pushes `route`. `use_navigation_path::<Route>()`
   gives any page below the stack the path, to pop (`path.write().pop()`) or push from code.
3. A push moves the new page in from the right edge and the old one 30 % of the
   width to the left, dimmed, on the spring measured on Mac Catalyst
   ([UIKit animations](../../../docs/research/macos-motion.md#uikit-motion-table)). Reduced motion
   shows the page at once. Wrap the change in `with_animation` to use another
   animation ([14](../../../docs/barrierkit/14-animations.md#implicit-animation)).

## 33. A tap, a long press and a drag on one view

SwiftUI: `Rectangle().gesture(LongPressGesture().exclusively(before: TapGesture())).simultaneousGesture(DragGesture().updating($offset) { value, state, _ in state = value.translation.width })`.

The program is [`crates/bk/examples/gestures.rs`](../../../crates/bk/examples/gestures.rs).

1. `TapGesture`, `LongPressGesture`, `DragGesture`, `MagnifyGesture` and `RotateGesture` take `.on_changed` and
   `.on_ended`; `.updating(state, |value, state| ..)` is `@GestureState`: it changes while the
   gesture does and goes back when it ends (`use_gesture_state`).
2. `.gesture(g)` attaches one gesture, `.simultaneous_gesture(g)` one that never fails the others and
   `.high_priority_gesture(g)` one that beats those of the views below. A node keeps one handler per
   event: put several gestures on a view with `a.exclusively(b)` (`a` first: while it can still begin,
   `b` waits) or `a.simultaneously(b)`, not with two `.gesture` calls.
3. The deepest view wins a pointer. A tap that has moved 10 points is no tap; a long press fires after
   500 ms in place. Two fingers (two `finger_id`s) drive `MagnifyGesture` and `RotateGesture`; a trackpad
   pinch needs the runner to map it.

## 34. An alert and a popover driven by state

SwiftUI: `.alert("Delete this file?", isPresented: $deleting) { Button("Delete", role: .destructive) { .. } }` and `Button("Info") { info = true }.popover(isPresented: $info) { Text("Updated just now").padding() }`.

The program is [`crates/bk/examples/presentations.rs`](../../../crates/bk/examples/presentations.rs).

1. `.alert(state, || Alert::new(..))` on a container shows the alert while the `State<bool>` is `true`;
   any button, Enter or Escape writes `false` after the callback. `.sheet(state, || content)` works the same,
   but only the app closes a sheet.
2. `.popover(state, size, || content)` opens a popover that points at the view it sits on, so put it on a
   `rect()` around the button, not on the container. A click outside writes `false`. It uses a hook: call it on every render.

## 35. A toolbar by placement

SwiftUI: `.toolbar { ToolbarItem(placement: .navigation) { .. }; ToolbarItem(placement: .principal) { Text(page) }; ToolbarSpacer(.flexible); ToolbarItem(placement: .primaryAction) { Button("New") { .. } } }`.

The program is [`crates/bk/examples/toolbar_items.rs`](../../../crates/bk/examples/toolbar_items.rs).

1. `Titlebar::toolbar(content)` takes one `ToolbarItem::new(placement, view)` or one `ToolbarSpacer`
   per call and lays it by placement: `Navigation` after the sidebar toggle, `Principal` and `Status` in the
   title's place, `PrimaryAction` and `Automatic` on the right.
2. A `ToolbarSpacer::flexible()` sends the `Automatic` items before it to the navigation side;
   `ToolbarSpacer::fixed()` adds one gap. The bar does not measure its items: there is no overflow menu.

## 36. Three columns

SwiftUI: `NavigationSplitView { sidebar } content: { notes } detail: { note }`.

The program is [`crates/bk/examples/three_columns.rs`](../../../crates/bk/examples/three_columns.rs).

1. `SplitView::content(view)` adds the middle column. It has the sidebar's grip and limits, and only the
   sidebar hides.
2. The `Titlebar` goes in the detail. The content column has no bar: leave `sidebar_bar_height()` free at
   its top.

## 37. Scroll to a position, to an id and to an edge

SwiftUI: `ScrollView { ForEach(rows) { Text($0.name).id($0.id) } }.scrollPosition($position)` with `position = .init(edge: .top)`, `position.scrollTo(id: "row-40", anchor: .center)` and `.onScrollGeometryChange(for: CGFloat.self, of: \.contentOffset.y) { offset = $1 }`.

The program is [`crates/bk/examples/scroll_position.rs`](../../../crates/bk/examples/scroll_position.rs).

1. `.id("row-40")` names a view inside the `ScrollView`; the id is a `String`.
2. `ScrollView::scroll_position(state)` takes a `State<ScrollPosition>`. Set it to `ScrollPosition::edge(..)`,
   `::at(x, y)` or `::id(id, anchor)` and the view scrolls; wrap the set in `with_animation(..)` to animate.
   When the user scrolls, the state becomes `ScrollPosition::at(..)` and `is_positioned_by_user()` is true.
3. `ScrollController::scroll_to(position, animation)` does the same from a button, with the `Animation` as
   an argument. `.on_scroll_geometry_change(..)` and `.on_scroll_phase_change(..)` report the offset and the phase.

## 38. Shapes, fills, borders and clips

SwiftUI: `Circle().fill(.tint)`, `RoundedRectangle(cornerRadius: 18).strokeBorder(.tint, lineWidth: 4)` and `LinearGradient(..).clipShape(.capsule)`.

The program is [`crates/bk/examples/shapes.rs`](../../../crates/bk/examples/shapes.rs).

1. `Rectangle`, `RoundedRectangle::new(radius)`, `Capsule`, `Circle`, `Ellipse` and `Path` fill their
   frame: size them with a parent `rect()` or `.width(..)` and `.height(..)`. `.fill(ShapeStyle)` and
   `.stroke_border(ShapeStyle, width)` draw; a `Path` has `.stroke(..)` instead, and `move_to`, `add_line`,
   `add_curve` and `close_subpath` build it.
2. `.clip_shape(Shape::Circle)` (also `Capsule` and `RoundedRectangle { .. }`) clips a view and its
   children. An ellipse or a path cannot clip.

## 39. Full screen, with each window style

SwiftUI: the green light, `View > Enter Full Screen`, and `NSWindow.didEnterFullScreenNotification`.

The program is [`crates/bk/examples/full_screen.rs`](../../../crates/bk/examples/full_screen.rs). It takes `title-bar`, `hidden-title-bar` (the default) or `plain`,
then `unified`, `compact` or `expanded` for its `WindowToolbarStyle`: SwiftUI's `.toolbar { }` with `.windowToolbarStyle(..)`.

1. `WindowControls::get().status.read().fullscreen` is true while the window is in full screen, whichever way it
   got there: the native green light of a `TitleBar` or `HiddenTitleBar` window, the kit's own light of a `Plain`
   one, or `toggle_fullscreen()`. Read it to change the layout; do not keep a copy.
2. `scripts/macos-fullscreen.sh` runs the three styles beside the same SwiftUI windows and fails when the kit
   does not enter, return or tell the app. A SwiftUI `.plain` window does not enter full screen; the kit's does.

## 40. A view that animates in and out

SwiftUI: `if shown { Text("Hello").transition(.move(edge: .leading).combined(with: .opacity)) }` with `withAnimation { shown.toggle() }`, and `Text("\(count)").contentTransition(.opacity)`.

The program is [`crates/bk/examples/transitions.rs`](../../../crates/bk/examples/transitions.rs).

1. Put the view that comes and goes in `Presence::new(condition.then(|| view))` and give it `.transition(..)`:
   `Transition::OPACITY`, `SCALE`, `scale(s)`, `offset(x, y)` and `move_edge(Edge)`, joined with `.combined(..)` or
   `Transition::asymmetric(insertion, removal)`.
2. Change the state inside `with_animation(..)`. Without it the view comes and goes at once. The removed view
   stays mounted until its animation ends.
3. `.content_transition(ContentTransition::Opacity)` on any view fades the old one out and the new one in when it
   changes, also inside `with_animation(..)`. `matchedGeometryEffect` and `numericText` are not built.

## 41. Glass behind any view

SwiftUI: `Text("Capsule").padding().glassEffect(.regular, in: .capsule)`.

The program is [`crates/bk/examples/glass_effect.rs`](../../../crates/bk/examples/glass_effect.rs).

1. `.glass_effect(Glass::REGULAR, Shape::Capsule)` puts glass behind the view; `Glass::CLEAR` is the clear
   variant, and `Shape::RoundedRectangle { .. }` and `Shape::Circle` work too.
2. On macOS 26 and later the glass is the system's. Elsewhere it is the kit's blur, opaque under Reduce Transparency.
3. A window draws at most 8 such glasses on macOS (3 on Linux). Use `GlassContainer` for glasses that merge.

## 42. Text with runs, Markdown and selection

SwiftUI: `Text("Total: ") + Text("42 items").bold()`, `Text("**Bold**, _italic_ and a [link](https://example.org)")` and `Text("Copy me").textSelection(.enabled)`.

The program is [`crates/bk/examples/text_runs.rs`](../../../crates/bk/examples/text_runs.rs).

1. `Text + Text` is one paragraph; each operand keeps its own `bold(true)`, `italic(true)`, `underline(true)`, `strikethrough(true)`,
   `font(..)` and `foreground_style(..)`. A modifier on the sum reaches what the operands did not set.
2. `Text::markdown(..)` reads inline Markdown; `Text::new(..)` shows its string verbatim (SwiftUI reads a literal as Markdown,
   a `String` variable as plain: the kit asks for it by name). A link opens in the browser.
3. `.text_selection(true)` lets the reader select and copy. A link of a selectable text does not open.

## 43. Copy, paste and drag typed data

SwiftUI: `NSPasteboard.general.setString(_, forType: .string)`, `.draggable(transferable)` and a `Transferable` type with `DataRepresentation(contentType: .png)`.

The program is [`crates/bk/examples/pasteboard.rs`](../../../crates/bk/examples/pasteboard.rs).

1. `DragPayload` is the typed value: `Text`, `Html { text, html }`, `Image(png bytes)` and `Files(paths)`.
2. `Pasteboard::general().copy(&value)` replaces the clipboard with any `Transferable` (`String`, `Vec<PathBuf>`, `DragPayload`, or a
   type of the app) and returns false when the platform cannot hold it (images and files on Linux).
   `paste::<T>()` reads the richest item as a `T`.
3. `use_drag_source().attach(element, || value.payload())` drags the same payload to another app. On macOS try it
   against TextEdit (rich text), Preview or Finder (an image, files).

## 44. Layers, a flow layout and a view that fits

SwiftUI: `ZStack(alignment: .bottomLeading) { card; Text("Caption") }`, `Image(systemName: "bell").overlay(alignment: .topTrailing) { badge }`, a custom `Layout`, and `ViewThatFits(in: .horizontal) { full; compact }`.

The program is [`crates/bk/examples/layout_layers.rs`](../../../crates/bk/examples/layout_layers.rs).

1. `ZStack::new().alignment(..).child(..)` draws its children on top of one another;
   `.overlay(alignment, content)` and `.background_view(alignment, content)` do the same
   around one view, which alone sets the size ([chapter 11](../../../docs/barrierkit/11-views.md#zstack-overlay-and-background_view)).
2. A `Layout` returns a `Placement` (the size and one origin per subview) from the space offered and
   the size of each subview; `LayoutContainer::with_layout(layout)` is its view.
3. `ViewThatFits::new(Axis::Horizontal).candidate(extent, view)` shows the first view whose
   `extent` fits the width offered, the last when none does. The extent is yours: nothing is measured.
4. Put the largest child first: the parent sizes the container by its first child.

## 45. A right-to-left interface

SwiftUI: `ContentView().environment(\.layoutDirection, .rightToLeft)`.

The program is [`crates/bk/examples/right_to_left.rs`](../../../crates/bk/examples/right_to_left.rs).

1. `.layout_direction(LayoutDirection::RightToLeft)` mirrors the stacks, frames, grids, `ZStack`s, texts and
   `Form` rows below it, and the controls below it read it
   ([chapter 11](../../../docs/barrierkit/11-views.md#right-to-left)).
2. A view built inside a component under it reads the direction as it is built; one built before it is
   mirrored once by the modifier.
3. Padding is physical: swap `left` and `right` yourself. `List`, `Table` and the window chrome do not mirror yet.

## 46. Accessibility labels, hints and groups

SwiftUI: `Button("+") { }.accessibilityLabel("Add a task").accessibilityHint("Adds one to the list")`.

The program is [`crates/bk/examples/accessibility.rs`](../../../crates/bk/examples/accessibility.rs).

1. `AccessibilityModifiers` (in the prelude) gives every view and control `.accessibility_label`, `.accessibility_hint`,
   `.accessibility_value`, `.accessibility_hidden`, `.accessibility_identifier`,
   `.accessibility_element(AccessibilityChildBehavior::Combine)` and `.accessibility_add_traits(AccessibilityTraits::IS_HEADER)`
   ([chapter 5](../../../docs/barrierkit/05-controls.md#accessibility-modifiers)).
2. On macOS the window publishes the tree to VoiceOver and the AX API; read it with `axdump <pid>`. The label is AXTitle.
3. A `TextField` is named by its `accessibility_label`, else its title, never its `.prompt`; its typed text is the value.

## 47. Choose files in a sheet of the window

SwiftUI: `.fileImporter(isPresented: $importing, allowedContentTypes: [.png], allowsMultipleSelection: true) { .. }`.

The program is [`crates/bk/examples/file_dialogs.rs`](../../../crates/bk/examples/file_dialogs.rs).

1. `.file_importer(State<bool>, vec![ContentType::extension("png")], multiple, |paths| ..)` and
   `.file_exporter(State<bool>, "Name.png", types, |path| ..)` open `NSOpenPanel` and `NSSavePanel` as a sheet of the window.
   The closure runs only when the user chose; the app writes the file.
2. `.file_dialog_default_directory(path)` wraps a view that holds a component using the modifiers: the environment
   is read by the components below it ([chapter 8](../../../docs/barrierkit/08-windows.md#documents-and-file-dialogs)).
3. On Linux the portal dialog takes the filters and the start folder but has no parent window, so it is not a sheet.

## 48. A document window that asks before it closes

SwiftUI: `DocumentGroup(newDocument: Notes()) { .. }` and `.onOpenURL { url in .. }`.

The program is [`crates/bk/examples/documents.rs`](../../../crates/bk/examples/documents.rs).

1. `use_document(|path| write(path))` makes the window a document; call `document.set_edited(..)` when the content differs
   from the file. An edited window shows the dot and, on the native close, asks "Save changes?"
   with Save, Cancel and Don’t Save. Cmd-Q is meant to ask for the first edited window (not run).
2. `document.save().await` is the Save command: it asks for a file when `document.url()` is `None`, then calls your closure.
3. `.on_open_url(|url: OpenedUrl| ..)` receives the files that Finder and `open -a` hand to the app. Declare
   `CFBundleDocumentTypes` in the app's `Info.plist`.
4. On Linux the compositor's close request and `WindowControls::close()` ask with the kit's `Alert` in a sheet window
   (Save, Don’t Save, Cancel), quit asks for the first edited window first, and `org.freedesktop.Application.Open`
   hands each URI to `on_open_url`; there is no dirty dot
   ([chapter 8](../../../docs/barrierkit/08-windows.md#documents-and-file-dialogs)).

## 49. An inspector and a background extension

SwiftUI: `NavigationSplitView { .. } detail: { photo.backgroundExtensionEffect().inspector(isPresented: $shown) { .. } }`.

The program is [`crates/bk/examples/inspector.rs`](../../../crates/bk/examples/inspector.rs).

1. `SplitView::inspector(view, presented)` adds the right pane; toggle `presented` to slide it in and out.
2. `SplitView::background_extension(view)` takes the view that lies behind the detail's leading edge, laid
   out as wide as the detail: it continues under the sidebar and, on macOS, under the inspector, through
   their glass ([10](../../../docs/barrierkit/10-sidebar.md#background-extension)).

## 50. Every SwiftUI window design

SwiftUI: `WindowGroup` with `.windowStyle(.titleBar)` or `.hiddenTitleBar`, and `.toolbar { }` with
`.windowToolbarStyle(.unified)`, `.unified(showsTitle: false)`, `.unifiedCompact`,
`.unifiedCompact(showsTitle: false)` or `.expanded`, and `.windowToolbarFullScreenVisibility(.onHover)`.

The program is [`crates/bk/examples/window_designs.rs`](../../../crates/bk/examples/window_designs.rs). It takes `title-bar`,
`hidden-title-bar`, `unified`, `unified-no-title`, `compact`, `compact-no-title`, `expanded` or
`on-hover`; the `NavigationSplitView` design is [`notes_sidebar`](../../../crates/bk/examples/notes_sidebar.rs).

1. `WindowStyle::TitleBar` is AppKit's own bar; every other design is a `HiddenTitleBar` window with
   native lights and a `Titlebar` drawn by the kit. A `HiddenTitleBar` window with no `Titlebar` keeps
   SwiftUI's bare strip, its lights at (8, 8).
2. `Titlebar::toolbar_style(..)` picks the bar and `.shows_title(false)` drops the title, so the items
   follow the lights. Windowed, in full screen and at the top edge in full screen the bar matches the
   SwiftUI window ([9](../../../docs/barrierkit/09-titlebars.md)).
3. `WindowOptions::window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility::OnHover)`
   leaves the content alone in full screen; the bar comes down with the menu bar at the top edge.

## 51. A setting that survives a relaunch

SwiftUI: `@AppStorage("bold") private var bold = false` and `Toggle("Bold", isOn: $bold)`

The program is [`crates/bk/examples/app_storage.rs`](../../../crates/bk/examples/app_storage.rs). `use_app_storage` gives a `State`
like `use_state`, read from the app's settings file and saved when it changes
([13](../../../docs/barrierkit/13-app.md#settings-and-restoration)).

## 52. A mesh gradient

SwiftUI: `MeshGradient(width: 3, height: 3, points: [..], colors: [..])`

The program is [`crates/bk/examples/mesh_gradient.rs`](../../../crates/bk/examples/mesh_gradient.rs). `MeshGradient` fills
its parent; the points are in unit space and run row by row with the colors
([15](../../../docs/barrierkit/15-backdrops-and-media.md#mesh-gradient)).

## 53. A 3D chart

SwiftUI: `Chart3D { SurfacePlot(x: "X", y: "Y", z: "Z") { x, z in sin(hypot(x, z)) / hypot(x, z) } }`

The program is [`crates/bk/examples/chart_3d.rs`](../../../crates/bk/examples/chart_3d.rs). It needs the
`charts` feature: `cargo run -p bk --features charts --example chart_3d`. `Chart3D` draws a mesh,
a surface or points in an orbit camera ([21](../../../docs/barrierkit/21-charts.md#chart3d)).

## 54. Work for the rows on screen only

SwiftUI: `.onScrollTargetVisibilityChange(idType: File.ID.self) { visible in .. }` and `TableColumn("Size", value: \.size)`

The program is [`crates/bk/examples/visible_rows.rs`](../../../crates/bk/examples/visible_rows.rs). A table of
100,000 rows keeps only their names; `.value` and `.icons` build a cell's text and image when the row is drawn, and
`.on_scroll_target_visibility_change` names the rows on screen, so the app reads what they show and nothing else
([11](../../../docs/barrierkit/11-views.md#table)). A `CollectionView` beside it does the same with `.items`, `.icons`
and `.item_info` for the tiles it mounts ([11](../../../docs/barrierkit/11-views.md#collectionview)).

## 55. Work off the UI thread for a value

SwiftUI: `.task(id: folder) { count = await countItems(in: folder) }`

The program is [`crates/bk/examples/folder_task.rs`](../../../crates/bk/examples/folder_task.rs). `use_task(id, initial, work)`
runs `work(id)` on its own thread each time `id` changes and shows its result in a `State` on the window's thread; a
result for an `id` that changed meanwhile is dropped, and `task_cancelled()` tells the work to stop early ([13](../../../docs/barrierkit/13-app.md#updates-from-another-thread)).

## 56. Search files by name

SwiftUI: `NSMetadataQuery` with `predicate = NSPredicate(format: "kMDItemFSName CONTAINS[cd] %@", text)`

The program is [`crates/bk/examples/search_files.rs`](../../../crates/bk/examples/search_files.rs).
`use_metadata_query` runs a `bk::search::Query` while it stays the same and keeps its live results in a `State`;
Haibara, Malaysia's search service, answers on Linux and Spotlight on macOS ([13](../../../docs/barrierkit/13-app.md#search)).

## 57. Any SF Symbol by name

SwiftUI: `Image(systemName: "hand.wave").font(.largeTitle)` and `Label("Particles", systemImage: "sparkles")`

The program is [`crates/bk/examples/named_symbols.rs`](../../../crates/bk/examples/named_symbols.rs).
`Symbol::Named` goes wherever a `Symbol` does; where the system has no such symbol, as on Linux, the kit's
nearest glyph is drawn ([4](../../../docs/barrierkit/04-appearance-and-tokens.md#symbols)).

## 58. A shader of several passes that moves

SwiftUI: `TimelineView(.animation) { _ in Canvas { context, size in .. } }`, or an `MTKView` with a compute pass

The program is [`crates/bk/examples/shader_passes.rs`](../../../crates/bk/examples/shader_passes.rs).

1. A type implements `Drawing`; `use_drawing` keeps it and `AnimatedCanvas` draws it every frame
   ([5](../../../docs/barrierkit/05-controls.md#canvas)).
2. `texture.pass(..)` runs a `ShaderFunction` that reads the texture as it was, so the light leaves a trail
   ([15](../../../docs/barrierkit/15-backdrops-and-media.md#shader-passes)).

## 59. A canvas that follows the pointer

SwiftUI: `.onContinuousHover { phase in .. }` and `.gesture(DragGesture(minimumDistance: 0).onChanged { .. })`

The program is [`crates/bk/examples/canvas_pointer.rs`](../../../crates/bk/examples/canvas_pointer.rs). The ring
follows the pointer, and pressing or dragging leaves dots
([5](../../../docs/barrierkit/05-controls.md#gestures)).

## 60. A spring you move yourself

SwiftUI: `spring.update(value: &x, velocity: &speed, target: target, deltaTime: delta)`

The program is [`crates/bk/examples/springs.rs`](../../../crates/bk/examples/springs.rs). A `Drawing` keeps the value
and the velocity, and `Spring::update` moves them each frame; a click changes the target on the way. For a view's own
size, place or opacity use `use_animated` instead ([14](../../../docs/barrierkit/14-animations.md#spring)).
## 61. Type a number or step it

SwiftUI: `Stepper("Copies", value: $copies, in: 1...99, format: .number)`

The program is [`crates/bk/examples/number_field.rs`](../../../crates/bk/examples/number_field.rs). `NumberField` holds a
`State<f64>` in `.range`; the arrows, the arrow keys and Page Up and Page Down change it, and typed text counts on
Enter ([5](../../../docs/barrierkit/05-controls.md#text-fields)). `Section::child` makes a row of any view.

## 62. Tags that wrap and move

SwiftUI: a `FlowLayout` that conforms to `Layout`, with `.animation(.snappy, value: tags)`

The program is [`crates/bk/examples/flow_layout.rs`](../../../crates/bk/examples/flow_layout.rs). `FlowLayout` starts a
new line when a subview does not fit; `AnimatedLayout` springs keyed subviews to their new places
([11](../../../docs/barrierkit/11-views.md#flowlayout-and-animatedlayout)).

## 63. Pages with dots

SwiftUI: `TabView(selection: $page) { .. }.tabViewStyle(.page)`

The program is [`crates/bk/examples/pages.rs`](../../../crates/bk/examples/pages.rs) ([11](../../../docs/barrierkit/11-views.md#pageview)).

## 64. A sheet that stops at several heights

SwiftUI: `.sheet(isPresented: $isOpen) { Places().presentationDetents([.medium, .large]) }`

The program is [`crates/bk/examples/bottom_sheet.rs`](../../../crates/bk/examples/bottom_sheet.rs) ([11](../../../docs/barrierkit/11-views.md#bottomsheet)).

## 65. A banner and toasts

The program is [`crates/bk/examples/toasts.rs`](../../../crates/bk/examples/toasts.rs). `Toasts` goes around the
content of the window once; every view inside it shows a message with `use_toasts().show(..)`
([11](../../../docs/barrierkit/11-views.md#toasts)).

## 66. An animation of several steps

SwiftUI: `.keyframeAnimator(initialValue: 1.0, trigger: taps) { .. } keyframes: { _ in LinearKeyframe(0.8, duration: 0.1); SpringKeyframe(1.0, duration: 0.5) }` and `PhaseAnimator([0, 1, 2]) { .. }`

The program is [`crates/bk/examples/keyframes.rs`](../../../crates/bk/examples/keyframes.rs). A press plays the
keyframes once; the dots go from phase to phase for as long as they are active
([14](../../../docs/barrierkit/14-animations.md#keyframes-and-phases)).

## 67. Letters that move one by one

SwiftUI: `context.resolve(Text("Hello").font(.system(size: 40, weight: .bold, design: .serif)))` and a `TextRenderer`

The program is [`crates/bk/examples/canvas_text.rs`](../../../crates/bk/examples/canvas_text.rs). `SystemFont::resolve`
lays the text out once, and the canvas draws each of its glyphs in its own place
([5](../../../docs/barrierkit/05-controls.md#text-on-a-canvas)).

## 68. A small animation that rests between frames

SwiftUI: `TimelineView(.animation(minimumInterval: 1 / 30, paused: !isPlaying)) { _ in Canvas { context, size in .. } }`

The program is [`crates/bk/examples/now_playing.rs`](../../../crates/bk/examples/now_playing.rs). The bars draw 30
times a second, not at every refresh, and stop when nothing plays
([5](../../../docs/barrierkit/05-controls.md#canvas)).

## 69. A control bound to a value kept elsewhere

SwiftUI: `Picker("View", selection: Binding(get: { model.view }, set: { perform($0) }))`

The program is [`crates/bk/examples/value_binding.rs`](../../../crates/bk/examples/value_binding.rs). A menu and a
segmented control change the same view, with no copy and no effect
([16](../../../docs/barrierkit/16-swiftui-to-the-kit.md#state-and-bindings)).
