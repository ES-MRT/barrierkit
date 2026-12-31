use bk::backdrop::{Backdrop, BackdropSource};
use bk::prelude::*;
use bk::torin::prelude::Position;
use ctdesign::BACKDROP_SCENES;

#[derive(PartialEq)]
struct NowPlaying;

impl Component for NowPlaying {
    fn render(&self) -> impl IntoElement {
        rect()
            .expanded()
            .child(
                VStack::new()
                    .expanded()
                    .center()
                    .spacing(SPACE_3)
                    .child(Text::new("Now Playing").font(LARGE_TITLE))
                    .child(Button::new("Play")),
            )
            .child(
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .child(
                        Titlebar::new()
                            .shows_title(false)
                            .toolbar_background_visibility(Visibility::Hidden),
                    ),
            )
    }
}

fn main() -> Result<(), RunError> {
    run_window(
        || Backdrop::new(BackdropSource::Colors(BACKDROP_SCENES.dusk), NowPlaying),
        WindowOptions::new("Now Playing", "com.example.now-playing")
            .size((560, 360))
            .window_style(WindowStyle::HiddenTitleBar),
    )
}
