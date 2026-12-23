use bk::canvas::{Canvas, CanvasContext};
use bk::gesture::{DragGesture, DragValue, HoverPhase, Point};
use bk::prelude::*;
use skia_safe::{Color4f, Paint, PaintStyle};

fn view() -> impl IntoElement {
    let mut pointer = use_state(|| None::<Point>);
    let mut dots = use_state(Vec::<Point>::new);
    let mut revision = use_state(|| 0u64);
    let (ring, drawn) = (*pointer.read(), dots.read().clone());
    rect()
        .expanded()
        .on_continuous_hover(move |phase| {
            pointer.set(match phase {
                HoverPhase::Active(location) => Some(location),
                HoverPhase::Ended => None,
            });
            *revision.write() += 1;
        })
        .gesture(
            DragGesture::new()
                .minimum_distance(0.0)
                .on_changed(move |drag: DragValue| {
                    dots.write().push(drag.location);
                    *revision.write() += 1;
                }),
        )
        .child(Canvas::new(
            *revision.read(),
            move |context: &mut CanvasContext| {
                let mut paint = Paint::new(Color4f::new(0.0, 0.48, 1.0, 1.0), None);
                paint.set_anti_alias(true);
                for dot in &drawn {
                    context.canvas.draw_circle(*dot, 4.0, &paint);
                }
                paint.set_style(PaintStyle::Stroke);
                if let Some(ring) = ring {
                    context.canvas.draw_circle(ring, 10.0, &paint);
                }
            },
        ))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.CanvasPointer")
        .window("Canvas Pointer", view)
        .run()
}
