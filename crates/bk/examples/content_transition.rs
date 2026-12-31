use bk::animation::with_animation;
use bk::prelude::*;
use bk::torin::prelude::Position;
use bk::transition::use_content_transition;

const BOUNCY: Animation = Animation::Spring {
    duration_ms: 500,
    bounce: 0.3,
};

fn view() -> impl IntoElement {
    let mut unread = use_state(|| 3u32);
    let count = *unread.read();
    let shares = use_content_transition((count > 0).then_some(count));
    let badges = shares.into_iter().map(|(count, share)| {
        rect()
            .key(count)
            .position(Position::new_absolute())
            .width(Size::px(40.0))
            .height(Size::px(40.0))
            .corner_radius(20.0)
            .center()
            .background_style(ShapeStyle::Accent)
            .scale(share)
            .opacity(share.clamp(0.0, 1.0))
            .child(
                Text::new(count.to_string()).color(bk::theme::color(Palette::current().on_accent)),
            )
            .into_element()
    });
    let change = move |count| with_animation(BOUNCY, move || unread.set(count));
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            rect()
                .width(Size::px(40.0))
                .height(Size::px(40.0))
                .children(badges),
        )
        .child(
            HStack::new()
                .spacing(SPACE_2)
                .child(Button::new("Receive").on_press(move |_| change(count + 1)))
                .child(Button::new("Read All").on_press(move |_| change(0))),
        )
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.ContentTransition")
        .window("Unread", view)
        .run()
}
