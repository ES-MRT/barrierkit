use bk::animation::Spring;
use bk::canvas::{AnimatedCanvas, CanvasContext, Drawing, use_drawing};
use bk::prelude::*;
use skia_safe::{Color4f, Paint};

struct Ball {
    spring: Spring,
    x: f64,
    velocity: f64,
    target: f64,
}

impl Drawing for Ball {
    fn draw(&mut self, context: &mut CanvasContext, delta: f32) {
        self.spring
            .update(&mut self.x, &mut self.velocity, self.target, delta.into());
        let mut paint = Paint::new(Color4f::new(1.0, 0.58, 0.0, 1.0), None);
        paint.set_anti_alias(true);
        let place = (self.x as f32, context.height / 2.0);
        context.canvas.draw_circle(place, 20.0, &paint);
    }
}

fn view() -> impl IntoElement {
    let ball = use_drawing(|| Ball {
        spring: Spring::new(0.6, 0.4),
        x: 40.0,
        velocity: 0.0,
        target: 40.0,
    });
    let moved = ball.clone();
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            rect()
                .width(Size::px(300.0))
                .height(Size::px(60.0))
                .child(AnimatedCanvas::new(ball)),
        )
        .child(Button::new("Move").on_press(move |_| {
            let mut ball = moved.borrow_mut();
            ball.target = 300.0 - ball.target;
        }))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.Springs")
        .window("Springs", view)
        .run()
}
