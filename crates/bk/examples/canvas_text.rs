use bk::canvas::{
    AnimatedCanvas, CanvasContext, Drawing, FontDesign, ResolvedText, SystemFont, use_drawing,
};
use bk::prelude::*;
use skia_safe::{Color4f, Paint, Point};

struct Wave {
    text: ResolvedText,
    time: f32,
}

impl Drawing for Wave {
    fn draw(&mut self, context: &mut CanvasContext, delta: f32) {
        self.time += delta;
        let mut paint = Paint::new(Color4f::new(1.0, 0.58, 0.0, 1.0), None);
        paint.set_anti_alias(true);
        let corner = Point::new((context.width - self.text.width) / 2.0, 20.0);
        for (index, glyph) in self.text.glyphs().enumerate() {
            let rise = 8.0 * (self.time * 4.0 - index as f32 * 0.5).sin();
            let place = glyph.at + Point::new(0.0, rise);
            (context.canvas).draw_glyphs_at(&[glyph.id], &[place][..], corner, glyph.font, &paint);
        }
    }
}

fn view() -> impl IntoElement {
    let wave = use_drawing(|| Wave {
        text: SystemFont::new(40.0)
            .weight(700)
            .design(FontDesign::Serif)
            .resolve("Hello, letters", f32::INFINITY),
        time: 0.0,
    });
    AnimatedCanvas::new(wave)
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.CanvasText")
        .window("Canvas Text", view)
        .run()
}
