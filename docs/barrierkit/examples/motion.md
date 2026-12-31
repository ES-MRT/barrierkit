# Make things move

A view that slides in, a number that fades into the next, a star that jumps. Motion
shows where something came from; use it for that.

People who turn on Reduce Motion in the system see almost none of it: the kit does
that for you ([Reduced motion](../14-animations.md#reduced-motion)).

## Which one do you need?

| You want to | Use |
|---|---|
| Change a size or a place smoothly | `with_animation` and `use_animated` |
| Show and hide a view | `Presence` and `.transition(…)` |
| Fade one value into the next | `.content_transition(…)` |
| Play a few steps, once | `use_keyframe_animator` |
| Repeat steps for as long as something lasts | `use_phase_animator` |
| Move something you draw | `Spring` |

## Open and close a detail

A button that opens a space under it. The height grows on a spring instead of
jumping.

![A window called Details with a Hide button over the text Details](../assets/examples/with_animation.webp)

- **Program:** [`with_animation.rs`](../../../crates/bk/examples/with_animation.rs)
- **In SwiftUI:** `Button("Show") { withAnimation(.smooth) { expanded.toggle() } }`

| Do this | What happens |
|---|---|
| Press **Show** | The detail opens, and the button says **Hide** |
| Press it again before it ends | It turns back from where it is, without a jump |

**How it works**

1. `expanded` is a plain state: open or closed.
2. `use_animated(target, Animation::None)` gives a number that follows the target. The
   program multiplies it by the height.
3. `with_animation(spring, || expanded.toggle())` says that *this* change moves. A
   change outside it happens at once.
4. `SPRING_SHEET_MS` is the time of a sheet of the system. Use the kit's times: your
   app then moves as the rest of the desktop.

**Read more:** [Implicit animation](../14-animations.md#implicit-animation)

## Show and hide with an animation

A blue label that comes in from the left and leaves by fading, and a count whose
number fades into the next.

![A window called Transitions with a blue label that says Inserted from the left, removed by fading, over a Count button](../assets/examples/transitions.webp)

- **Program:** [`transitions.rs`](../../../crates/bk/examples/transitions.rs)
- **In SwiftUI:** `if shown { Text("Hello").transition(.move(edge: .leading).combined(with: .opacity)) }`

| Do this | What happens |
|---|---|
| Press **Toggle** | The label slides in |
| Press it again | It fades and shrinks |
| Press **Count** | The old number fades out over the new one |

**How it works**

1. `Presence::new(shown.then(|| view))` holds a view that comes and goes. It keeps the
   view alive until its animation ends; a plain `if` would remove it at once.
2. `.transition(…)` says how. `Transition::asymmetric(in, out)` uses one way to come and
   another to leave, and `.combined(…)` joins two.
3. Change the state inside `with_animation`, or nothing moves.
4. `.content_transition(ContentTransition::Opacity)` is for a view that stays and
   changes what it says.

**Read more:** [Transitions](../14-animations.md#transitions)

## Change a badge

A badge that counts unread messages. The old number shrinks while the new one
grows.

![A window called Unread with a round blue badge with the number 4 over the buttons Receive and Read All](../assets/examples/content_transition.webp)

- **Program:** [`content_transition.rs`](../../../crates/bk/examples/content_transition.rs)
- **In SwiftUI:** `Text("\(unread)").contentTransition(…)` with a transition of its own

| Do this | What happens |
|---|---|
| Press **Receive** | The badge bounces to the next number |
| Press **Read All** | It shrinks until it is gone |

**How it works**

1. `use_content_transition(value)` gives a list with the value that leaves and the one
   that stays, and for each how much of it there is, from 0 to 1.
2. The program draws a badge for each and uses that amount as its size and its opacity.
3. `None` means that there is no badge.

Use this when `.content_transition` of [the example above](#show-and-hide-with-an-animation)
is not enough because you draw the change yourself.

**Read more:** [Transitions](../14-animations.md#transitions)

## Play an animation of several steps

A star that shrinks, turns and springs back when you press a button, over three dots
that light up in turns, as when someone is writing to you.

![A window called Keyframes with a star over three blue dots, one brighter than the others, and a Bounce button](../assets/examples/keyframes.webp)

- **Program:** [`keyframes.rs`](../../../crates/bk/examples/keyframes.rs)
- **In SwiftUI:** `.keyframeAnimator(initialValue: 1.0, trigger: taps) { … }` and `PhaseAnimator([0, 1, 2]) { … }`

| Do this | What happens |
|---|---|
| Press **Bounce** | The star plays its steps once |

**How it works**

1. A **keyframe** is a value and how long it takes to get there. The first track is the
   size of the star: down to 0.8 in a tenth of a second, then back to 1 on a spring. The
   second is how much it turns.
2. `use_keyframe_animator(initial, taps, bounce)` plays them each time `taps` changes.
3. `use_phase_animator(true, 3, 0.34, …)` goes through three phases, round and round,
   while its first argument is true. `phase.mix(…)` gives a value between one phase and
   the next.

**Change it:** pass a state in place of `true`, so the dots stop when no one writes.

**Read more:** [Keyframes and phases](../14-animations.md#keyframes-and-phases)

## Move a ball on a spring

A ball that crosses the window and bounces a little at the end. Press again while it
moves: it turns around with the speed it has.

![A window called Springs with an orange ball at the right over a Move button](../assets/examples/springs.webp)

- **Program:** [`springs.rs`](../../../crates/bk/examples/springs.rs)
- **In SwiftUI:** `spring.update(value: &x, velocity: &speed, target: target, deltaTime: delta)`

**How it works**

1. `Spring::new(0.6, 0.4)` is a spring: how long it takes and how much it bounces. A
   bounce of 0 stops without passing the end.
2. The drawing keeps the place and the speed, and `.update(…)` moves both a little in
   each frame.
3. The button only changes the target. The spring does the rest, also when it is
   already moving.

For the size, the place or the opacity of a view, `use_animated` of
[the first example](#open-and-close-a-detail) is shorter. Use a `Spring` for what you
draw yourself.

**Read more:** [Spring](../14-animations.md#spring)

## Answer to taps, holds and drags

A square that counts taps, notices when you hold it and follows a drag, all at once.

![A window called Gestures with the text 2 taps over a blue square and the text held](../assets/examples/gestures.webp)

- **Program:** [`gestures.rs`](../../../crates/bk/examples/gestures.rs)
- **In SwiftUI:** `.gesture(LongPressGesture().exclusively(before: TapGesture()))` and `.simultaneousGesture(DragGesture().updating($offset) { … })`

| Do this | What happens |
|---|---|
| Click the square | It counts one more tap |
| Hold it for half a second | The text says **held** |
| Drag it | It follows the pointer and goes back when you let go |

**How it works**

1. `a.exclusively(b)` tries `a` first. While the press may still be a long one, the tap
   waits: a hold does not count as a tap.
2. `.simultaneous_gesture(…)` runs beside the others, so you can drag it in any case.
3. `.updating(offset, …)` writes the drag in a `GestureState`, a value that goes back
   to its start by itself when the gesture ends.

Give every gesture a button that does the same: a person who uses the keyboard or a
screen reader cannot drag.

**Read more:** [Gestures](../05-controls.md#gestures)

## See also

- [Wrap tags and move them](layout.md#wrap-tags-and-move-them)
- [Animations](../14-animations.md)
