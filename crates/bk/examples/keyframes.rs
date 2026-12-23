use bk::animation::{
    Keyframe, KeyframeTimeline, KeyframeTrack, Spring, UnitCurve, use_keyframe_animator,
    use_phase_animator,
};
use bk::prelude::*;

fn bounce() -> KeyframeTimeline<2> {
    let spring = Spring::new(0.3, 0.5);
    KeyframeTimeline::new([
        KeyframeTrack::new(
            1.0,
            [
                Keyframe::Linear(0.8, 0.1, UnitCurve::EaseOut),
                Keyframe::Spring(1.0, 0.6, spring),
            ],
        ),
        KeyframeTrack::new(
            0.0,
            [
                Keyframe::Linear(-12.0, 0.1, UnitCurve::EaseOut),
                Keyframe::Spring(0.0, 0.6, spring),
            ],
        ),
    ])
}

fn view() -> impl IntoElement {
    let mut taps = use_state(|| 0u32);
    let [scale, degrees] = use_keyframe_animator([1.0, 0.0], *taps.read(), bounce);
    let typing = use_phase_animator(true, 3, 0.34, UnitCurve::EaseInOut);
    let dots = (0..3).map(|dot| {
        let lit = typing.map_or(0.0, |phase| {
            phase.mix(|phase| f64::from(u8::from(phase == dot)))
        });
        rect()
            .width(Size::px(10.0))
            .height(Size::px(10.0))
            .corner_radius(5.0)
            .opacity(0.3 + 0.7 * lit as f32)
            .background_style(ShapeStyle::Accent)
            .into_element()
    });
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            rect()
                .scale(scale as f32)
                .rotate(degrees as f32)
                .child(Image::system(Symbol::StarFill).font_size(40.0)),
        )
        .child(rect().horizontal().spacing(SPACE_2).children(dots))
        .child(Button::new("Bounce").on_press(move |_| *taps.write() += 1))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.Keyframes")
        .window("Keyframes", view)
        .run()
}
