use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use freya_engine::prelude::{ImageFilter, RuntimeEffect, image_filters};
use skia_safe::runtime_effect::{ChildPtr, RuntimeShaderBuilder};
use skia_safe::{
    AlphaType, BlendMode, Canvas as SkCanvas, Color, ColorType, Data, FilterMode, Image as SkImage,
    ImageInfo, Matrix, MipmapMode, Paint, SamplingOptions, Shader, Surface, TileMode,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    pub(crate) name: String,
    pub(crate) floats: usize,
}

#[derive(Debug, PartialEq)]
pub(crate) enum BindError {
    Unknown(String),
    Missing(String),
    Size {
        name: String,
        expected: usize,
        got: usize,
    },
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(name) => write!(f, "the shader has no uniform `{name}`"),
            Self::Missing(name) => write!(f, "the uniform `{name}` was not bound"),
            Self::Size {
                name,
                expected,
                got,
            } => write!(f, "the uniform `{name}` takes {expected} floats, not {got}"),
        }
    }
}

// A uniform nobody binds is an error: Skia would read zeros and the effect would draw wrong without a sign.
pub(crate) fn pack(slots: &[Slot], arguments: &[(&str, &[f32])]) -> Result<(), BindError> {
    let mut bound = vec![false; slots.len()];
    for (name, values) in arguments {
        let index = slots
            .iter()
            .position(|slot| slot.name == *name)
            .ok_or_else(|| BindError::Unknown((*name).to_string()))?;
        let slot = &slots[index];
        if values.len() != slot.floats {
            return Err(BindError::Size {
                name: slot.name.clone(),
                expected: slot.floats,
                got: values.len(),
            });
        }
        bound[index] = true;
    }
    match bound.iter().position(|bound| !bound) {
        Some(index) => Err(BindError::Missing(slots[index].name.clone())),
        None => Ok(()),
    }
}

/// A compiled SkSL shader. Its `main` takes the position where it is drawn: points on a canvas, pixels in a [`Texture`].
pub struct ShaderFunction {
    effect: RuntimeEffect,
    slots: Vec<Slot>,
}

type Compiled = HashMap<(usize, usize), Option<Rc<ShaderFunction>>>;

thread_local! {
    static PROGRAMS: RefCell<Compiled> = RefCell::new(HashMap::new());
}

impl ShaderFunction {
    /// Compiles `source`; the error is the compiler's own text.
    pub fn new(source: &str) -> Result<Self, String> {
        let effect = RuntimeEffect::make_for_shader(source, None)?;
        let slots = effect
            .uniforms()
            .iter()
            .map(|uniform| Slot {
                name: uniform.name().to_string(),
                floats: uniform.size_in_bytes() / 4,
            })
            .collect();
        Ok(Self { effect, slots })
    }

    /// The function with its uniforms by name and its `uniform shader`s in the order it declares them; `None`, logged,
    /// when one is missing, unknown or of another size.
    pub fn shader(&self, uniforms: &[(&str, &[f32])], children: &[Shader]) -> Option<Shader> {
        self.bind(uniforms)?;
        let expected = self.effect.children().len();
        if children.len() != expected {
            tracing::warn!(
                expected,
                got = children.len(),
                "BarrierKit: a shader misses children"
            );
            return None;
        }
        let mut bytes = vec![0; self.effect.uniform_size()];
        for uniform in self.effect.uniforms() {
            let (_, values) = uniforms.iter().find(|(name, _)| *name == uniform.name())?;
            let (places, _) = bytes[uniform.offset()..].as_chunks_mut();
            for (place, value) in places.iter_mut().zip(*values) {
                *place = value.to_ne_bytes();
            }
        }
        let children: Vec<ChildPtr> = children.iter().cloned().map(ChildPtr::from).collect();
        self.effect
            .make_shader(Data::new_copy(&bytes), &children, None)
    }

    fn bind(&self, arguments: &[(&str, &[f32])]) -> Option<()> {
        pack(&self.slots, arguments)
            .inspect_err(|error| tracing::warn!(%error, "BarrierKit: a shader was not bound"))
            .ok()
    }

    // The program of `source`, compiled the first time; `None` after a compile error, which is logged once.
    pub(crate) fn get(source: &'static str) -> Option<Rc<Self>> {
        PROGRAMS.with(|programs| {
            programs
                .borrow_mut()
                .entry((source.as_ptr() as usize, source.len()))
                .or_insert_with(|| {
                    Self::new(source)
                        .inspect_err(
                            |error| tracing::warn!(%error, "BarrierKit: a shader did not compile"),
                        )
                        .ok()
                        .map(Rc::new)
                })
                .clone()
        })
    }

    pub(crate) fn has_uniform(&self, name: &str) -> bool {
        self.slots.iter().any(|slot| slot.name == name)
    }

    pub(crate) fn filter(&self, arguments: &[(&str, &[f32])], child: &str) -> Option<ImageFilter> {
        self.bind(arguments)?;
        let mut builder = RuntimeShaderBuilder::new(self.effect.clone());
        for (name, values) in arguments {
            builder.set_uniform_float(name, values).ok()?;
        }
        image_filters::runtime_shader(&builder, child, None)
    }
}

/// A picture a pass writes and the next one reads: two surfaces that swap, on the GPU when the canvas is.
pub struct Texture {
    front: Surface,
    back: Surface,
    pub width: i32,
    pub height: i32,
}

impl Texture {
    /// `RGBAF16` holds any number, `RGBA8888` holds 0 to 1. Both start at zero.
    pub fn new(canvas: &SkCanvas, width: i32, height: i32, format: ColorType) -> Option<Self> {
        let (width, height) = (width.max(1), height.max(1));
        let info = ImageInfo::new((width, height), format, AlphaType::Premul, None);
        let surface = || {
            let mut surface = canvas.new_surface(&info, None)?;
            surface.canvas().clear(Color::TRANSPARENT);
            Some(surface)
        };
        Some(Self {
            front: surface()?,
            back: surface()?,
            width,
            height,
        })
    }

    /// Runs `shader` for every pixel. It may read this same texture: it sees what was there before.
    pub fn pass(&mut self, shader: Option<Shader>) {
        let Some(shader) = shader else { return };
        let mut paint = Paint::default();
        paint.set_shader(shader).set_blend_mode(BlendMode::Src);
        self.back.canvas().draw_paint(&paint);
        std::mem::swap(&mut self.front, &mut self.back);
    }

    /// Draws over what is there, in pixels.
    pub fn draw(&mut self, draw: impl FnOnce(&SkCanvas)) {
        draw(self.front.canvas());
    }

    pub fn image(&mut self) -> SkImage {
        self.front.image_snapshot()
    }

    /// The texture as a child of the next pass, in its own pixels, clamped at its edges and with its numbers untouched.
    pub fn sampler(&mut self, filter: FilterMode) -> Option<Shader> {
        sampler(&self.image(), filter, TileMode::Clamp, None)
    }
}

/// `image` as a child of a [`ShaderFunction`], without colour management. `matrix` moves it into the space it is read in.
pub fn sampler(
    image: &SkImage,
    filter: FilterMode,
    tile: TileMode,
    matrix: Option<&Matrix>,
) -> Option<Shader> {
    image.to_raw_shader(
        (tile, tile),
        SamplingOptions::new(filter, MipmapMode::None),
        matrix,
    )
}

#[cfg(test)]
mod tests {
    use skia_safe::surfaces;

    use super::*;

    #[test]
    fn a_pass_reads_what_the_last_one_wrote() {
        let mut surface = surfaces::raster_n32_premul((4, 4)).unwrap();
        let mut texture = Texture::new(surface.canvas(), 4, 4, ColorType::RGBAF16).unwrap();
        let add = ShaderFunction::new(
            "uniform shader before; uniform float amount;
             half4 main(float2 p) { return before.eval(p) + half4(amount, 0, 0, 1); }",
        )
        .unwrap();
        for _ in 0..3 {
            let before = texture.sampler(FilterMode::Nearest).unwrap();
            texture.pass(add.shader(&[("amount", &[1.5])], &[before]));
        }
        let info = ImageInfo::new((1, 1), ColorType::RGBAF32, AlphaType::Premul, None);
        let mut pixel = [0u8; 16];
        let image = texture.image();
        assert!(image.read_pixels(
            &info,
            &mut pixel,
            16,
            (2, 2),
            skia_safe::image::CachingHint::Allow
        ));
        assert_eq!(f32::from_ne_bytes(pixel[..4].try_into().unwrap()), 4.5);
    }

    #[test]
    fn a_missing_uniform_draws_nothing() {
        let function =
            ShaderFunction::new("uniform float a; half4 main(float2 p) { return half4(a); }")
                .unwrap();
        assert!(function.shader(&[], &[]).is_none());
        assert!(function.shader(&[("a", &[1.0, 2.0])], &[]).is_none());
        assert!(function.shader(&[("a", &[1.0])], &[]).is_some());
    }
}
