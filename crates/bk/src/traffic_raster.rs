use std::cell::RefCell;
use std::collections::HashMap;

use ctappearance::traffic::{self, ButtonVisual, Glyph};
use ctdesign::{Rgba, TRAFFIC_GLOW, TRAFFIC_GLYPHS, TRAFFIC_MARGIN, TrafficHalo};
use freya_core::elements::image::ImageHandle;
use freya_core::prelude::{Bytes, Platform};
use freya_engine::prelude::{
    BlendMode, BlurStyle, Canvas, ClipOp, Color4f, Data, FilterMode, MaskFilter, Paint, PaintCap,
    PaintStyle, Path, PathBuilder, Rect, RuntimeEffect, SaveLayerRec, Shader, raster_n32_premul,
    shaders,
};

use crate::style::{linear, radial};

const CAPACITY: usize = 96;

// Core Animation's `plusD` on premultiplied colors: what is not light in the source is taken from the backdrop.
const PLUS_DARKER_SOURCE: &str = "
half4 main(half4 src, half4 dst) {
    half both = src.a * dst.a;
    return half4(max(half3(0.0), src.rgb + dst.rgb - both), src.a + dst.a - both);
}
";

thread_local! {
    static PLUS_DARKER: Option<RuntimeEffect> = RuntimeEffect::make_for_blender(PLUS_DARKER_SOURCE, None)
        .inspect_err(|error| tracing::warn!(%error, "BarrierKit: the traffic lights' plus-darker blender did not compile"))
        .ok();
    static LIGHTS: RefCell<HashMap<Vec<u32>, Option<ImageHandle>>> = RefCell::new(HashMap::new());
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layers {
    All,
    Disc,
    GlyphOnly,
}

/// A light of `diameter` points, drawn as macOS draws it: a vertical gradient disc with a glow, a ring along its edge, a halo
/// outside it and, when hovered, its `glyph`, blended with plus darker when the look has a `glyph_darker`. A pressed light is enlarged, below 2x by resampling its raster as macOS
/// does, and brightened as it sits on `backdrop`.
/// `layers` keeps the disc or the glyph apart so that a glyph can cross-fade into another.
/// The image is `diameter` plus `TRAFFIC_MARGIN` on every side, rasterized once per look at the window's scale.
pub(crate) fn light(
    visual: &ButtonVisual,
    halo: TrafficHalo,
    backdrop: Rgba,
    ring_width: f32,
    diameter: f32,
    glyph: Glyph,
    layers: Layers,
) -> Option<ImageHandle> {
    let scale = *Platform::get().current_window().scale_factor.read() as f32;
    let colors = visual
        .fill
        .iter()
        .chain(&visual.ring)
        .chain(&visual.glow)
        .chain([&visual.glyph_darker])
        .chain(visual.glyph.iter())
        .chain([&halo.color, &backdrop]);
    let key: Vec<u32> = colors
        .flat_map(|c| [c.r, c.g, c.b, c.a])
        .chain([
            visual.scale,
            visual.dodge,
            halo.blur,
            halo.dy,
            ring_width,
            diameter,
            scale,
        ])
        .map(f32::to_bits)
        .chain([
            u32::from(visual.glyph.is_some()),
            glyph as u32,
            layers as u32,
        ])
        .collect();
    LIGHTS.with_borrow_mut(|cache| {
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
        let image = draw(
            visual,
            halo,
            backdrop,
            ring_width,
            diameter,
            (glyph, layers),
            scale,
        );
        if cache.len() >= CAPACITY {
            cache.clear();
        }
        cache.insert(key, image.clone());
        image
    })
}

fn paint(color: Rgba) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(Color4f::new(color.r, color.g, color.b, color.a), None);
    paint
}

fn draw(
    visual: &ButtonVisual,
    halo: TrafficHalo,
    backdrop: Rgba,
    ring_width: f32,
    diameter: f32,
    (glyph, layers): (Glyph, Layers),
    scale: f32,
) -> Option<ImageHandle> {
    let side = diameter + 2.0 * TRAFFIC_MARGIN;
    let pixels = (side * scale).round() as i32;
    let mut surface = raster_n32_premul((pixels, pixels))?;
    let canvas = surface.canvas();
    let center = side / 2.0;
    canvas.scale((scale, scale));
    let grown = Path::circle((center, center), diameter / 2.0 * visual.scale, None);
    let dodged = layers != Layers::GlyphOnly && visual.dodge > 0.0;
    if dodged {
        canvas.draw_path(&grown, &paint(backdrop));
    }
    canvas.save();
    canvas.translate((center, center));
    canvas.scale((visual.scale, visual.scale));
    canvas.translate((-center, -center));
    if visual.scale != 1.0 && scale < 2.0 {
        let mut resting = raster_n32_premul((pixels, pixels))?;
        resting.canvas().scale((scale, scale));
        draw_resting(
            resting.canvas(),
            visual,
            halo,
            ring_width,
            diameter,
            (glyph, layers),
        )?;
        canvas.draw_image_rect_with_sampling_options(
            resting.image_snapshot(),
            None,
            Rect::from_wh(side, side),
            FilterMode::Linear,
            &Paint::default(),
        );
    } else {
        draw_resting(canvas, visual, halo, ring_width, diameter, (glyph, layers))?;
    }
    canvas.restore();
    if dodged {
        let mut dodge = paint(Rgba {
            r: visual.dodge,
            g: visual.dodge,
            b: visual.dodge,
            a: 1.0,
        });
        dodge.set_blend_mode(BlendMode::ColorDodge);
        canvas.draw_path(&grown, &dodge);
    }
    Some(ImageHandle::new(surface.image_snapshot(), Bytes::new()))
}

fn draw_resting(
    canvas: &Canvas,
    visual: &ButtonVisual,
    halo: TrafficHalo,
    ring_width: f32,
    diameter: f32,
    (glyph, layers): (Glyph, Layers),
) -> Option<()> {
    let radius = diameter / 2.0;
    let center = radius + TRAFFIC_MARGIN;
    let disc = Path::circle((center, center), radius, None);

    if layers != Layers::GlyphOnly && halo.color.a > 0.0 {
        let mut shadow = paint(halo.color);
        shadow.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, halo.blur, true));
        canvas.save();
        canvas.clip_path(&disc, ClipOp::Difference, true);
        canvas.draw_circle((center, center + halo.dy), radius, &shadow);
        canvas.restore();
    }

    let (top, bottom) = (center - radius, center + radius);
    let stops = |colors: &[Rgba]| -> Vec<(f32, Rgba)> {
        let last = (colors.len() - 1) as f32;
        colors
            .iter()
            .enumerate()
            .map(|(index, &color)| (index as f32 / last, color))
            .collect()
    };
    if layers != Layers::GlyphOnly {
        let mut fill = Paint::default();
        fill.set_anti_alias(true);
        fill.set_shader(shaders::blend(
            BlendMode::Plus,
            linear((0.0, top), (0.0, bottom), &stops(&visual.fill))?,
            glow(visual.glow, top, center, diameter)?,
        ));
        canvas.draw_path(&disc, &fill);

        let mut ring = Paint::default();
        ring.set_anti_alias(true);
        ring.set_style(PaintStyle::Stroke);
        ring.set_stroke_width(ring_width);
        ring.set_shader(linear((0.0, top), (0.0, bottom), &stops(&visual.ring)));
        canvas.draw_circle((center, center), radius - ring_width / 2.0, &ring);
    }

    if let Some(color) = visual.glyph.filter(|_| layers != Layers::Disc) {
        let darker = layers == Layers::All && visual.glyph_darker.a > 0.0;
        if darker {
            let mut blend = Paint::default();
            blend.set_alpha_f(visual.glyph_darker.a);
            blend.set_blender(
                PLUS_DARKER.with(|effect| effect.as_ref()?.make_blender(Data::new_empty(), None)),
            );
            canvas.save_layer(&SaveLayerRec::default().paint(&blend));
        } else {
            canvas.save();
        }
        canvas.translate((TRAFFIC_MARGIN, TRAFFIC_MARGIN));
        // The glyphs are drawn for the window's light; a utility panel's smaller light scales them down.
        let shrink = diameter / ctdesign::TITLEBAR.buttons.diameter as f32;
        canvas.scale((shrink, shrink));
        let mut ink = paint(match darker {
            true => Rgba {
                a: 1.0,
                ..visual.glyph_darker
            },
            false => color,
        });
        // A transparent glyph is cut out of the disc, as on a panel's window buttons.
        if color.a == 0.0 {
            ink.set_blend_mode(BlendMode::Clear);
        }
        draw_glyph(canvas, glyph, ink);
        canvas.restore();
    }
    Some(())
}

fn glow([core, rim]: [Rgba; 2], top: f32, center: f32, diameter: f32) -> Option<Shader> {
    let shrink = diameter / ctdesign::TITLEBAR.buttons.diameter as f32;
    radial(
        (center, top + TRAFFIC_GLOW.center_y * shrink),
        TRAFFIC_GLOW.radius * shrink,
        &[
            (0.0, core),
            (TRAFFIC_GLOW.middle, rim),
            (1.0, Rgba { a: 0.0, ..rim }),
        ],
    )
}

fn draw_glyph(canvas: &Canvas, glyph: Glyph, mut ink: Paint) {
    let strokes = |canvas: &Canvas, ink: &mut Paint, cap, segments: &[ctdesign::Segment]| {
        ink.set_style(PaintStyle::Stroke);
        ink.set_stroke_width(TRAFFIC_GLYPHS.stroke);
        ink.set_stroke_cap(cap);
        for segment in segments {
            canvas.draw_line(segment.a, segment.b, ink);
        }
    };
    let triangles = match glyph {
        Glyph::Close => return strokes(canvas, &mut ink, PaintCap::Round, TRAFFIC_GLYPHS.close),
        Glyph::Minimize => {
            return strokes(canvas, &mut ink, PaintCap::Butt, TRAFFIC_GLYPHS.minimize);
        }
        Glyph::Plus => return strokes(canvas, &mut ink, PaintCap::Butt, TRAFFIC_GLYPHS.plus),
        Glyph::ZoomEnter => TRAFFIC_GLYPHS.zoom,
        Glyph::ZoomExit => TRAFFIC_GLYPHS.zoom_exit,
    };
    for triangle in triangles {
        let [first, second, third] = traffic::rounded(triangle);
        let mut outline = PathBuilder::new();
        outline.move_to(first.exit);
        for corner in [second, third, first] {
            outline
                .line_to(corner.enter)
                .quad_to(corner.vertex, corner.exit);
        }
        outline.close();
        canvas.draw_path(&outline.detach(), &ink);
    }
}
