# 14. Animations

**Goal:** animate a value with the kit's durations and spring, and respect
reduced motion.
**Scope:** `bk::animation` and how the kit uses `freya-animation`. Duration
tokens are in [4](04-appearance-and-tokens.md#motion); controls that animate on
their own are in their chapters.
**Reader:** anyone who adds motion to an app or a control.
**Input:** a `State` whose change should animate. **Output:** a value that
moves to the new state, or jumps under reduced motion.

## Steps

1. Add `freya-animation` to the app's `Cargo.toml`; the kit does not
   re-export it.
2. For a change the kit should animate, use
   [`with_animation` and `use_animated`](#implicit-animation), or
   [`Presence`](#transitions) for a view that comes and goes.
3. For your own Freya animation, time it with a [duration token](#durations),
   0 under [reduced motion](#reduced-motion):

   ```rust
   let reduced_motion = use_reduced_motion();
   let target = use_state(|| 0.0f32);
   let motion = use_animation_transition(target, move |from, to| {
       let ms = if *reduced_motion.peek() { 0 } else { DURATION_BASE };
       SpringAnimation::new(from, to, Duration::from_millis(ms), 0.0)
   });
   ```

4. Read `motion.get().current()` for a `SpringAnimation`, `motion.get().value()` for an
   `AnimNum`, and change the state (`target.set(1.0)`).

## Durations

The kit times its animations with these `ctdesign` tokens; springs are in
[Spring](#spring). A component token (`SWITCH.transition_ms`,
`PROGRESS.indeterminate_ms`) wins over them.

| Token | Use |
|---|---|
| `DURATION_FAST_MS` | Quick feedback: pressed states, `Slider` clicks |
| `DURATION_BASE` | Showing, hiding, collapsing, morphing |
| `DURATION_SLOW_MS` | Fading between backdrops |
| `DURATION_LIST_ROW_MS` | `List` or `Table` rows inserted, removed or moved inside `with_animation` |

✗ `.time(250)`
✓ `.time(DURATION_BASE)`, 0 under reduced motion

## What animates in the kit

The evidence for each curve is in
[controls](../research/macos-motion.md#controls-animated) and
[containers](../research/macos-motion.md#containers-motion-table).

| Element | Duration | Curve |
|---|---|---|
| `Switch` knob sliding and its track fading between off and on; also under Reduce Motion | `SWITCH.transition_ms` | `Spring`, bounce `SWITCH.transition_bounce` |
| `Switch` knob growing into glass as it is pressed; it shrinks back on the spring of the slide. Under Reduce Motion it does not grow | `SWITCH.press_ms` | Bézier `SWITCH.press_curve` |
| `SidebarSection` expanding and collapsing; the chevron flips at once | `DURATION_OUTLINE_EXPAND_MS` | `ease_out_appkit` both ways |
| `DisclosureGroup` expanding and collapsing; the chevron turns 90° and the rows stay mounted until the end | `SPRING_DEFAULT_MS` | `Animation::default()` |
| The same in a `List`; the chevron flips at once | `DURATION_DISCLOSURE_MS` | `ease_default` |
| `OutlineView` expanding or collapsing a row; the chevron is instant (`OutlineViewStyle.animation`) | `DURATION_OUTLINE_EXPAND_MS` | `ease_out_appkit` |
| Sidebar shown or hidden by its toggle or inside `with_animation`; the inspector always | `DURATION_BASE` | `ease_in_ease_out` |
| Sidebar width while dragging, by keys or by a double click | none | One frame |
| `Slider` and `LevelSlider` on a click on the track; a drag, a key and a value set in code are instant | `SLIDER.click_ms` | `Spring`, bounce `SLIDER.click_bounce` |
| `Slider` and `LevelSlider` knob stretching along the track on that click, `SLIDER.knob_stretch` per point of lead over a slower spring, at most `SLIDER.knob_stretch_max`; none on a drag or under Reduce Motion | `SLIDER.knob_stretch_ms` | `Spring`, bounce `SLIDER.knob_stretch_bounce` |
| `Slider` and `LevelSlider` knob growing and shrinking; it keeps its size under Reduce Motion | `SLIDER.press_ms` | `ctdesign::slider_press` |
| [`List` or `Table` rows](11-views.md#rows-inserted-removed-and-moved) inside `with_animation` (`TableStyle.animation`) | `DURATION_LIST_ROW_MS` | `ease_default`; instant without `with_animation` |
| [`NavigationStack`](11-views.md#navigationstack) push and pop inside `with_animation`; a cross-fade under Reduce Motion | The transaction's `Animation` | Instant without `with_animation` |
| Pill of a [`TabView`](11-views.md#tabview) strip | `SPRING_SHEET_MS` | `Spring`, no bounce |
| Revealing hidden title bars, the focus bar | `DURATION_BASE` | Ease out, cubic |
| [`Chart`](21-charts.md#animation) data change inside `with_animation` | The transaction's `Animation` | Instant without `with_animation` |
| Scroll bar fade in and out (`ScrollViewStyle.fade_in`, `fade_out`) | `SCROLL_BAR.fade_in_ms`, `fade_out_ms`; hidden `SCROLL_BAR.hide_delay_ms` after the last scroll; ignores `with_animation` | `ease_in_ease_out` |
| `scroll_to` and `.scroll_position(..)` inside `with_animation` | The transaction's `Animation` | Instant without `with_animation` |
| Determinate `ProgressView` fill; ignores `with_animation`, and a value that arrives while it moves waits for it to end | `PROGRESS.fill_ms` | `PROGRESS.fill_curve` |
| Indeterminate `ProgressView`: a segment with a fading tail crosses the bar, rests, comes back and rests | `PROGRESS.indeterminate_ms` both ways, `PROGRESS.indeterminate_travel_ms` each crossing | `ease_in_ease_out` each way, looping |
| Open `Gauge` marker, only inside `with_animation`; `ProgressRing` jumps | The transaction's `Animation` | The transaction's |
| `Spinner` | `PROGRESS.spinner_ms` | Linear, `PROGRESS.spinner_frames` steps a turn, drawn only when a step changes |
| Fade between [`Backdrop`](15-backdrops-and-media.md#backdrop) colors | `DURATION_SLOW_MS` | In-out, cubic |
| Collapsed `ToolbarSearch` opening and closing: the glass circle grows into the field and the bar relays out each frame ([9](09-titlebars.md#toolbar-items)); the magnifiers swap once the field is `TOOLBAR_SEARCH_INK_WIDTH` wide | `TOOLBAR_SEARCH_EXPAND_MS`, `_COLLAPSE_MS`, `_GLYPH_MS` and their `_BOUNCE` | `Spring`; the width never overshoots |
| Its focus ring, once the width rests; it drops at once on blur | `TOOLBAR_SEARCH_RING_MS` | `ease_out_appkit` |
| `Interaction::focus_ring` of any other control, from the moment it shows; it drops at once on blur | `FOCUS_RING.click_ms` | The same curves as the next row |
| Focus ring of a clicked `TextField`, `SecureField`, `SearchField` or `ComboBox`: it fades in while it shrinks from `FOCUS_RING.click_width` to `FOCUS_RING.width`; it drops at once on blur, and a focus from code or a key shows it at once | `FOCUS_RING.click_ms` | Bézier `FOCUS_RING.click_opacity_curve` and `FOCUS_RING.click_width_curve` |

Pressing a button changes its fill; it does not scale, as in AppKit.

The kit's clock decides every frame in pure code (`use_animated` and the
tokens above), and the backends only draw it. A glass that changes shape
follows each frame: on macOS AppKit reshapes its glass views in place; on Linux
the kit sends the glass's new shape with each commit of its chrome sub-surface,
so the compositor needs no transition of its own.

## Spring

`Spring` is SwiftUI's `Spring`: a pure function of time, in seconds, for what you
draw or move yourself ([`springs.rs`](../../crates/bk/examples/springs.rs)).

![Five frames of a ball that a spring carries across a window](assets/pieces/springs.png)

| Item | What it does |
|---|---|
| `Spring::new(duration, bounce)` | `duration` is the period `2π / ω0`. `bounce` 0 is `ζ` 1 and 1 never stops; under 0 it is overdamped. `Spring::default()` is 0.5 s without bounce |
| `Spring { mass, stiffness, damping }` | The same spring by its physics, also overdamped |
| `.value(target, initial_velocity, time)`, `.velocity(..)` | The value and its rate at `time`, from 0 toward `target` |
| `.update(&mut value, &mut velocity, target, delta)` | Moves both on by `delta`. It is exact, so the frame rate does not change the motion and `target` may change at any time |
| `.settling_duration(target, initial_velocity, epsilon)` | When it rests, at SwiftUI's times; infinite without damping |

`SpringAnimation` runs one between two numbers. It implements Freya's
`AnimatedValue`, so it works in `use_animation` and `use_animation_transition`
like `AnimNum`, and it carries its velocity, which a timed curve cannot.

| Item | What it does |
|---|---|
| `SpringAnimation::new(from, to, duration, bounce)` | `duration` is the period `2π / ω0`; `bounce` is `1 − ζ`, clamped to 0–0.95 |
| `.settling_duration()` | When the value is within 0.001 of the travel; from then on it is `to` |
| `.value(elapsed)`, `.velocity(elapsed)` | The value and its rate after `elapsed` |
| `.current()` | The value at the animation's current time |

- `bounce` 0 is critically damped, with no overshoot; more bounce overshoots.
  Every measured system spring is critically damped: the `SPRING_*_MS` tokens
  ([UIKit animations](../research/macos-motion.md#uikit-motion-table),
  [containers](../research/macos-motion.md#containers-motion-table)).
- A spring started from another's value and velocity goes on as the first
  would have, so an interrupted change keeps moving without a jump.
- In reverse it runs from `to` to `from`, from rest.
- `UnitCurve` is SwiftUI's: `Linear`, `EaseIn`, `EaseOut`, `EaseInOut`,
  `CircularEaseIn`, `CircularEaseOut`, `CircularEaseInOut` and
  `Bezier { start, end }`; `.value(progress)` gives the change at a part of its
  time. `Animation::Custom` takes one as `|at| UnitCurve::EaseIn.value(at)`.
- The curves of the kit's own controls are in `ctdesign`: `ease_out` and `ease_in_out` (cubic,
  shared by the kit, the shell and the compositor), `ease_in_ease_out`,
  `ease_default` and `ease_out_appkit` (Core Animation's Béziers), and
  `cubic_bezier` for any other.

## Implicit animation

SwiftUI animates what changes inside `withAnimation`. The kit does the same:

| Item | What it does |
|---|---|
| `with_animation(animation, body)` | Runs `body` and tags the changes that follow with `animation`. `Animation::default()` is the spring of a bare `withAnimation`, `Animation::None` is `withAnimation(nil)` |
| `use_animated(target, animation)` | Returns a value that follows `target`. A change within 100 ms of a `with_animation` uses that animation; otherwise `animation` |
| `use_animated_opacity(target, animation)` | The same for an opacity; it keeps its animation under [reduced motion](#reduced-motion) |

```rust
let progress = use_animated(f32::from(u8::from(*expanded.read())), Animation::None);
Button::new("Show").on_press(move |_| {
    with_animation(Animation::Spring { duration_ms: SPRING_SHEET_MS, bounce: 0.0 }, || expanded.toggle())
})
```

- Reduced motion turns every animation into `Animation::None`, but for `use_animated_opacity` and the slide and the track of a `Switch`, which macOS 27.3 keeps.
- A target that changes mid-way starts a new animation from the value and
  velocity shown. A spring keeps the velocity. An `Ease` or a `Custom` in
  `with_animation` runs over what is left of the timed one before it, as
  SwiftUI adds them; outside it, it starts from rest.
- `use_animated` reads the elapsed time, so it lasts the same at any refresh
  rate. `AnimNum` and `SpringAnimation` in an app's own `use_animation` add whole
  milliseconds per frame: at 180 Hz they run about 10 % long.
- On macOS animations step at the start of a display refresh, before the draw.
- The outermost `with_animation` of a turn decides; an inner one is ignored,
  because a Freya `State` has one write path the kit cannot tag.

## Keyframes and phases

A change made of several steps is a `KeyframeTimeline`, SwiftUI's: one track of
keyframes for each value. `use_keyframe_animator` plays it once after each change
of its trigger ([`keyframes.rs`](../../crates/bk/examples/keyframes.rs)):

```rust
let [scale] = use_keyframe_animator([1.0], *taps.read(), || {
    KeyframeTimeline::new([KeyframeTrack::new(
        1.0,
        [
            Keyframe::Linear(0.8, 0.1, UnitCurve::EaseOut),
            Keyframe::Spring(1.0, 0.5, Spring::new(0.3, 0.5)),
        ],
    )])
});
```

![Five frames of a star that shrinks and springs back, over three dots that take turns](assets/pieces/keyframes.png)

| Item | What it does |
|---|---|
| `Keyframe::Move(to)` | At `to` at once |
| `Keyframe::Linear(to, duration, curve)` | To `to` in `duration` seconds along a `UnitCurve` |
| `Keyframe::Spring(to, duration, spring)` | Toward `to` on a [`Spring`](#spring). It starts at the speed of the spring before it, and stops where it is after `duration` |
| `KeyframeTrack::new(initial, keyframes)`, `KeyframeTimeline::new(tracks)` | `.value(time)` and `.duration()`, for a drawing that keeps its own time |
| `use_keyframe_animator(initial, trigger, keyframes)` | The values while the timeline plays, and `initial` before and after |
| `use_phase_animator(active, count, duration, curve)` | SwiftUI's `PhaseAnimator` without a trigger: `count` phases, round and round. `phase.mix(\|phase\| value)` is a value between those of two phases; `None` while it is not `active` |

- Under [reduced motion](#reduced-motion) the first stays at `initial` and the
  second gives `None`.
- Not built: `CubicKeyframe`, a `PhaseAnimator` with a trigger or with another
  animation for each phase.

## Transitions

A view that comes and goes animates when it is wrapped in `Presence` and the
state changes inside `with_animation`. It moves as any other change does:

```rust
Presence::new((*shown.read()).then(|| Text::new("Hello")))
    .transition(Transition::move_edge(Edge::Leading).combined(Transition::OPACITY))
```

| Item | What it does |
|---|---|
| `Presence::new(Option<view>)` | `Some` shows the view, `None` removes it; the removed view stays mounted until its animation ends. Without `with_animation` it comes and goes at once |
| `.transition(t)` | Default `Transition::OPACITY` |
| `Transition::OPACITY`, `SCALE`, `IDENTITY` | A view that is gone: transparent, scaled to 0, or unchanged |
| `Transition::scale(s)`, `offset(x, y)`, `move_edge(edge)` | Scaled to `s`, shifted by `x, y`, or one of its sizes beyond `edge` |
| `.combined(other)` | Both: opacities and scales multiply, offsets add |
| `Transition::asymmetric(insertion, removal)` | One on the way in, the other on the way out |
| `Image::system(..)` | A symbol that changes inside `with_animation` crossfades, as SwiftUI's `Image(systemName:)` swap; a spring's fade ends at about three fifths of its duration. Outside it swaps at once. `.content_transition(ContentTransition::Identity)` turns it off |
| `.content_transition(ContentTransition::Opacity)` | Any view: the old one fades out over the new one |
| `use_content_transition(value)` | The same for a value a canvas draws: the value that leaves and the one shown, each with how much of it there is ([`content_transition.rs`](../../crates/bk/examples/content_transition.rs)) |

![Four frames of a badge that goes from 3 to 4](assets/pieces/content-transition.png)

- A spring may overshoot a scale; a toggle mid-way goes on from the value and
  velocity shown.
- A leaving view takes no pointer events. An absent `Presence` takes no room
  in a stack, spacing included.
- Glass buttons add no animation: on macOS 26 and later the native glass plays
  the press; without it the button changes its fill only.
- Not built: `matchedGeometryEffect`, `ContentTransition::numericText` and
  `interpolate`, `slide`, `push`, `blurReplace`, a transition on a view removed
  without `Presence`, `CollectionView` tiles inserted, removed or moved, the
  height of a `List` section that gains rows, and `.symbolEffect` (the kit draws
  a symbol as one SVG, with no layers). The gaps are in
  [the SwiftUI gap](../research/swiftui-api-gap.md).

## Reduced motion

`reduced_motion = true` in `appearance.domain`, the system's Reduce Motion on
macOS, or the `reduced-motion` key of the settings portal on Linux asks for no
motion. Every kit animation but the fades and the slide of a `Switch` then takes 0 ms. The loops (indeterminate
progress, spinner) go on, as on macOS 27.3. An app's own animation uses:

| Item | What it does |
|---|---|
| `use_reduced_motion()` | A `State<bool>` that follows the preference live |
| `use_animated_opacity(target, animation)` | A fade that stays under reduced motion, which swaps a zoom or a slide for a dissolve |

Freya builds an animation's closure once, so read the preference inside it:

✗ `let ms = if *use_reduced_motion().read() { 0 } else { DURATION_BASE };`
captured in the closure.
✓ `if *reduced_motion.peek() { 0 } else { DURATION_BASE }` inside the closure.

## Helpers

| Item | What it does |
|---|---|
| `use_switch_progress(on, animation)` | 0–1 that follows `on: State<bool>` with an [`Animation`](../../.claude/skills/barrierkit-app/styles.md#value-types); it jumps with `Animation::None` and under reduced motion |

```rust
let expanded = use_state(|| false);
let progress = use_switch_progress(expanded, Animation::Ease { duration_ms: DURATION_BASE });
rect().height(Size::px(progress * content_height))
```

Next: [15. Backdrops and media](15-backdrops-and-media.md).
