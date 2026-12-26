use std::time::Duration;

use bk::canvas::{AnimatedCanvas, CanvasContext, Drawing, use_drawing};
use bk::prelude::*;
use skia_safe::{Color4f, Paint, Rect};

const BARS: usize = 4;

struct Bars(f32);

impl Drawing for Bars {
    fn draw(&mut self, context: &mut CanvasContext, delta: f32) {
        self.0 += delta;
        let paint = Paint::new(Color4f::new(1.0, 0.18, 0.33, 1.0), None);
        let step = context.width / BARS as f32;
        for bar in 0..BARS {
            let level = 0.6 + 0.4 * (self.0 * (5.0 + bar as f32)).sin();
            let height = context.height * level;
            let place = (step * bar as f32, context.height - height);
            context.canvas.draw_rect(
                Rect::from_point_and_size(place, (step * 0.6, height)),
                &paint,
            );
        }
    }
}

fn view() -> impl IntoElement {
    let playing = use_state(|| true);
    let bars = use_drawing(|| Bars(0.0));
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            rect().width(Size::px(18.0)).height(Size::px(14.0)).child(
                AnimatedCanvas::new(bars)
                    .minimum_interval(Duration::from_millis(33))
                    .paused(!*playing.read()),
            ),
        )
        .child(Switch::new("Playing", playing))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.NowPlaying")
        .window("Now Playing", view)
        .run()
}
