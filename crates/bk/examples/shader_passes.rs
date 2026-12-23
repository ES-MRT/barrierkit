use bk::animation::use_reduced_motion;
use bk::canvas::{AnimatedCanvas, CanvasContext, Drawing, use_drawing};
use bk::prelude::*;
use bk::shader::{ShaderFunction, Texture};
use skia_safe::{ColorType, FilterMode};

const FADE: &str = "
    uniform shader before;
    uniform float2 light;
    half4 main(float2 p) {
        half4 trail = before.eval(p) * 0.97;
        return max(trail, half4(1.0, 0.6, 0.2, 1.0) * smoothstep(12.0, 0.0, distance(p, light)));
    }";

struct Trail {
    fade: Option<ShaderFunction>,
    texture: Option<Texture>,
    time: f32,
}

impl Drawing for Trail {
    fn draw(&mut self, context: &mut CanvasContext, delta: f32) {
        self.time += delta;
        let light = [
            128.0 + 90.0 * (self.time * 2.0).cos(),
            128.0 + 90.0 * (self.time * 3.0).sin(),
        ];
        if self.texture.is_none() {
            self.texture = Texture::new(context.canvas, 256, 256, ColorType::RGBAF16);
        }
        let (Some(fade), Some(texture)) = (&self.fade, &mut self.texture) else {
            return;
        };
        let before = texture.sampler(FilterMode::Nearest);
        texture.pass(fade.shader(&[("light", &light)], before.as_slice()));
        context.canvas.draw_image(texture.image(), (0.0, 0.0), None);
    }
}

fn view() -> impl IntoElement {
    let trail = use_drawing(|| Trail {
        fade: ShaderFunction::new(FADE).ok(),
        texture: None,
        time: 0.0,
    });
    rect()
        .width(Size::px(256.0))
        .height(Size::px(256.0))
        .child(AnimatedCanvas::new(trail).paused(*use_reduced_motion().read()))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.ShaderPasses")
        .window("Shader Passes", view)
        .run()
}
