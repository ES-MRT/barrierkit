use std::collections::BTreeMap;
use std::path::Path;

use ctdesign::{ICON_PLATE, Rgba};
use freya_core::elements::image::SamplingMode;
use freya_core::prelude::Bytes;
use freya_engine::prelude::{
    BlendMode, Canvas, Color4f, Data, ImageFilter, Paint, Rect as SkRect, RuntimeEffect,
    SaveLayerRec, Shader, SkImage, image_filters, raster_n32_premul,
};
use serde::Deserialize;
use skia_safe::runtime_effect::RuntimeShaderBuilder;

use crate::app_icon::subtract;
use crate::style::linear;
use crate::symbol::{is_svg, pixel_size, rasterize_svg};

// Icon Composer draws macOS icons on a canvas of 1024 points.
const CANVAS: f32 = 1024.0;
// Stops of the eased ramps Icon Composer draws its gradients and translucency with.
const RAMP_STOPS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Appearance {
    Light,
    Dark,
    // Icon Composer's mono look, which clear and tinted icons share.
    Tinted,
}

impl Appearance {
    fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Tinted => "tinted",
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct Document {
    fill: Option<Fill>,
    fill_specializations: Vec<Specialized<Fill>>,
    groups: Vec<Group>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct Group {
    layers: Vec<Layer>,
    shadow: Option<Shadow>,
    shadow_specializations: Vec<Specialized<Shadow>>,
    translucency: Option<Translucency>,
    translucency_specializations: Vec<Specialized<Translucency>>,
    specular: Option<bool>,
    specular_specializations: Vec<Specialized<bool>>,
    #[serde(flatten)]
    look: Look,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct Layer {
    image_name: Option<String>,
    image_name_specializations: Vec<Specialized<String>>,
    fill: Option<Fill>,
    fill_specializations: Vec<Specialized<Fill>>,
    glass: Option<bool>,
    glass_specializations: Vec<Specialized<bool>>,
    blend_mode: Option<String>,
    blend_mode_specializations: Vec<Specialized<String>>,
    #[serde(flatten)]
    look: Look,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct Look {
    hidden: Option<bool>,
    hidden_specializations: Vec<Specialized<bool>>,
    opacity: Option<f32>,
    opacity_specializations: Vec<Specialized<f32>>,
    position: Option<Position>,
    position_specializations: Vec<Specialized<Position>>,
}

#[derive(Deserialize)]
struct Specialized<T> {
    appearance: Option<String>,
    idiom: Option<String>,
    value: T,
}

#[derive(Deserialize)]
struct Shadow {
    // `neutral`, `layer-color` or `none`.
    kind: String,
    opacity: f32,
}

#[derive(Deserialize)]
struct Translucency {
    enabled: bool,
    value: f32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Fill {
    Paint(FillPaint),
    // `automatic`, `none`, `system-light` or `system-dark`.
    Keyword(String),
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case", default)]
struct FillPaint {
    solid: Option<String>,
    linear_gradient: Vec<String>,
    automatic_gradient: Option<String>,
    orientation: Option<Orientation>,
}

#[derive(Deserialize, Clone, Copy)]
struct Orientation {
    start: Point,
    stop: Point,
}

#[derive(Deserialize, Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "kebab-case", default)]
struct Position {
    scale: f32,
    translation_in_points: [f32; 2],
}

impl Default for Position {
    fn default() -> Self {
        Self {
            scale: 1.0,
            translation_in_points: [0.0, 0.0],
        }
    }
}

fn on_mac<T>(specializations: &[Specialized<T>]) -> impl Iterator<Item = &Specialized<T>> + Clone {
    specializations.iter().filter(|specialization| {
        specialization
            .idiom
            .as_deref()
            .is_none_or(|idiom| matches!(idiom, "macOS" | "square"))
    })
}

/// The value for `appearance`: its own specialization for the Mac, else the one without an appearance, else `base`.
fn resolve<'a, T>(
    base: &'a Option<T>,
    specializations: &'a [Specialized<T>],
    appearance: Appearance,
) -> Option<&'a T> {
    let mac = on_mac(specializations);
    let named = mac
        .clone()
        .find(|s| s.appearance.as_deref() == Some(appearance.key()));
    named
        .or_else(|| mac.clone().find(|s| s.appearance.is_none()))
        .map(|s| &s.value)
        .or(base.as_ref())
}

/// An Icon Composer color such as `srgb:1,0.5,0,1`, `display-p3:…` or `gray:0.5,1`, in sRGB; none for another space.
fn color(text: &str) -> Option<Rgba> {
    let (space, values) = text.split_once(':')?;
    let values: Vec<f32> = values
        .split(',')
        .map(|value| value.trim().parse().ok())
        .collect::<Option<_>>()?;
    match (space, values.as_slice()) {
        ("srgb" | "extended-srgb", &[r, g, b, a]) => Some(Rgba { r, g, b, a }),
        ("gray" | "extended-gray", &[white, a]) => Some(Rgba {
            r: white,
            g: white,
            b: white,
            a,
        }),
        ("display-p3" | "extended-display-p3", &[r, g, b, a]) => {
            let p3 = Rgba { r, g, b, a }.to_linear();
            let row = |m: [f32; 3]| m[0] * p3.r + m[1] * p3.g + m[2] * p3.b;
            Some(Rgba::from_linear(Rgba {
                r: row([1.2249, -0.2247, 0.0]),
                g: row([-0.0420, 1.0419, 0.0]),
                b: row([-0.0197, -0.0786, 1.0979]),
                a,
            }))
        }
        _ => None,
    }
}

/// `base` with its linear light scaled by `gain`, as Icon Composer shades an automatic gradient.
fn lit(base: Rgba, gain: f32) -> Rgba {
    let linear = base.to_linear();
    Rgba::from_linear(Rgba {
        r: linear.r * gain,
        g: linear.g * gain,
        b: linear.b * gain,
        a: linear.a,
    })
}

fn gray(value: f32) -> Rgba {
    Rgba {
        r: value,
        g: value,
        b: value,
        a: 1.0,
    }
}

impl FillPaint {
    /// The colors at the start and the stop of its gradient.
    fn colors(&self) -> Option<(Rgba, Rgba)> {
        if let Some(solid) = self.solid.as_deref().and_then(color) {
            return Some((solid, solid));
        }
        if let Some(base) = self.automatic_gradient.as_deref().and_then(color) {
            return Some((
                lit(base, ICON_PLATE.automatic_top),
                lit(base, ICON_PLATE.automatic_bottom),
            ));
        }
        let first = color(self.linear_gradient.first()?)?;
        Some((first, color(self.linear_gradient.last()?)?))
    }
}

impl Fill {
    /// Its paint across `bounds`, top to bottom unless `oriented`; none for `automatic` and `none`.
    fn paint(&self, bounds: SkRect, oriented: bool) -> Option<Paint> {
        let (colors, orientation) = match self {
            Self::Paint(paint) => (paint.colors()?, paint.orientation),
            Self::Keyword(keyword) => match keyword.as_str() {
                "system-light" => (
                    (
                        gray(ICON_PLATE.system_light_top),
                        gray(ICON_PLATE.system_light_bottom),
                    ),
                    None,
                ),
                "system-dark" => (
                    (
                        gray(ICON_PLATE.system_dark_top),
                        gray(ICON_PLATE.system_dark_bottom),
                    ),
                    None,
                ),
                _ => return None,
            },
        };
        let orientation = orientation.filter(|_| oriented).unwrap_or(Orientation {
            start: Point { x: 0.5, y: 0.0 },
            stop: Point { x: 0.5, y: 1.0 },
        });
        let point = |p: Point| {
            (
                bounds.left + p.x * bounds.width(),
                bounds.top + p.y * bounds.height(),
            )
        };
        let stops: Vec<(f32, Rgba)> = ramp()
            .map(|(at, eased)| (at, colors.0.mix(colors.1, eased)))
            .collect();
        let mut paint = Paint::default();
        paint.set_shader(linear(
            point(orientation.start),
            point(orientation.stop),
            &stops,
        ));
        Some(paint)
    }
}

// Core Graphics' plus-darker, max(0, s + d - 1) on straight colors, composited as the separable blend modes are.
const PLUS_DARKER_SOURCE: &str = "
half4 main(half4 src, half4 dst) {
    half both = src.a * dst.a;
    half3 blended = max(half3(0.0), src.rgb * dst.a + dst.rgb * src.a - both);
    return half4(blended + src.rgb * (1.0 - dst.a) + dst.rgb * (1.0 - src.a), src.a + dst.a - both);
}
";

thread_local! {
    static PLUS_DARKER: Option<RuntimeEffect> = RuntimeEffect::make_for_blender(PLUS_DARKER_SOURCE, None)
        .inspect_err(|error| tracing::warn!(%error, "BarrierKit: the plus-darker blender did not compile"))
        .ok();
}

// The near-white pixels, each channel at `white` or more, as alpha.
const WHITE_MASK_SOURCE: &str = "
uniform float white;

half4 main(half4 color) {
    half3 straight = color.rgb / max(color.a, 0.0001);
    half lowest = min(straight.r, min(straight.g, straight.b));
    return half4(0.0, 0.0, 0.0, color.a * step(half(white), lowest));
}
";

thread_local! {
    static WHITE_MASK: Option<RuntimeEffect> = RuntimeEffect::make_for_color_filter(WHITE_MASK_SOURCE, None)
        .inspect_err(|error| tracing::warn!(%error, "BarrierKit: the white mask did not compile"))
        .ok();
}

/// Icon Composer's blend mode by name.
fn blend(paint: &mut Paint, mode: &str) {
    let mode = match mode {
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        "overlay" => BlendMode::Overlay,
        "darken" => BlendMode::Darken,
        "lighten" => BlendMode::Lighten,
        "soft-light" => BlendMode::SoftLight,
        "hard-light" => BlendMode::HardLight,
        "plus-lighter" => BlendMode::Plus,
        "plus-darker" => {
            paint.set_blender(
                PLUS_DARKER.with(|effect| effect.as_ref()?.make_blender(Data::new_empty(), None)),
            );
            return;
        }
        _ => BlendMode::SrcOver,
    };
    paint.set_blend_mode(mode);
}

// A glass layer's specular rim from its blurred alpha: light on the edges that face up or down, which the caller cuts
// to the layer and dodges onto it, or with `look.z` the shade outside the edges that face the sides.
// look = (strength, power, shade).
const SPECULAR: &str = "
uniform shader art;
uniform float3 look;

half4 main(float2 p) {
    float b = art.eval(p).a;
    float2 slope = float2(
        art.eval(p + float2(1.0, 0.0)).a - art.eval(p - float2(1.0, 0.0)).a,
        art.eval(p + float2(0.0, 1.0)).a - art.eval(p - float2(0.0, 1.0)).a);
    float steep = length(slope);
    if (steep < 0.0001) {
        return half4(0.0);
    }
    float2 normal = slope / steep;
    if (look.z > 0.0) {
        float outside = clamp((0.5 - b) * 40.0, 0.0, 1.0);
        half shade = half(look.z * clamp((b - 0.1) / 0.4, 0.0, 1.0) * outside * pow(abs(normal.x), look.y));
        return half4(shade, shade, shade, 0.0);
    }
    half light = half(look.x * clamp(2.0 * (1.0 - b), 0.0, 1.0) * pow(abs(normal.y), look.y));
    return half4(light, light, light, 1.0);
}
";

thread_local! {
    static SPECULAR_EFFECT: Option<RuntimeEffect> = RuntimeEffect::make_for_shader(SPECULAR, None)
        .inspect_err(|error| tracing::warn!(%error, "BarrierKit: the specular shader did not compile"))
        .ok();
}

/// The specular light of a layer drawn `side` pixels wide, or its shade with `shade`.
fn specular_rim(side: f32, shade: f32) -> Option<ImageFilter> {
    let effect = SPECULAR_EFFECT.with(Clone::clone)?;
    let mut builder = RuntimeShaderBuilder::new(effect);
    builder
        .set_uniform_float(
            "look",
            &[
                ICON_PLATE.specular_strength,
                ICON_PLATE.specular_power,
                shade,
            ],
        )
        .ok()?;
    let sigma = ICON_PLATE.specular_blur * side;
    let blurred = image_filters::blur((sigma, sigma), None, None, None);
    image_filters::runtime_shader_with_options(&builder, 1.0, "art", blurred, false)
}

/// A drawn layer, `side` pixels square, with what its group asks of it.
struct Art<'a> {
    image: SkImage,
    layer: &'a Layer,
    glass: bool,
    opacity: f32,
}

/// An Icon Composer `.icon` document: a folder with `icon.json` and its layers' pictures in `Assets`.
pub(crate) struct IconDocument {
    pub(crate) key: Bytes,
    document: Document,
    assets: BTreeMap<String, Bytes>,
}

impl PartialEq for IconDocument {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl IconDocument {
    /// None when `path` holds no `icon.json` or it does not parse.
    pub(crate) fn open(path: &Path) -> Option<Self> {
        let json = std::fs::read(path.join("icon.json")).ok()?;
        let document: Document = serde_json::from_slice(&json)
            .inspect_err(|error| {
                tracing::warn!(%error, path = %path.display(), "BarrierKit: the .icon document did not parse");
            })
            .ok()?;
        let assets: BTreeMap<String, Bytes> = document
            .groups
            .iter()
            .flat_map(|group| &group.layers)
            .flat_map(|layer| {
                let named = layer.image_name_specializations.iter().map(|s| &s.value);
                layer.image_name.iter().chain(named)
            })
            // A name is a file in `Assets`, never a path out of the document.
            .filter(|name| Path::new(name).file_name() == Some(name.as_ref()))
            .filter_map(|name| {
                let bytes = std::fs::read(path.join("Assets").join(name)).ok()?;
                Some((name.clone(), Bytes::from(bytes)))
            })
            .collect();
        let key = assets.values().fold(json, |mut key, bytes| {
            key.extend_from_slice(bytes);
            key
        });
        Some(Self {
            key: Bytes::from(key),
            document,
            assets,
        })
    }

    /// The background's paint on the canvas, always top to bottom as macOS draws it; none in the tinted look and for
    /// `automatic` and `none`. Dark takes its own specialization, else `system-dark`, as macOS darkens every icon.
    pub(crate) fn background(&self, appearance: Appearance) -> Option<Paint> {
        let document = &self.document;
        let system_dark = Fill::Keyword("system-dark".into());
        let fill = match appearance {
            Appearance::Tinted => return None,
            Appearance::Dark => self.own_dark().unwrap_or(&system_dark),
            Appearance::Light => {
                resolve(&document.fill, &document.fill_specializations, appearance)?
            }
        };
        fill.paint(SkRect::from_wh(CANVAS, CANVAS), false)
    }

    fn own_dark(&self) -> Option<&Fill> {
        on_mac(&self.document.fill_specializations)
            .find(|s| s.appearance.as_deref() == Some("dark"))
            .map(|s| &s.value)
    }

    /// The light background, which takes the place of near-white layers when macOS darkens an icon itself.
    fn darkened_white(&self, appearance: Appearance) -> Option<Paint> {
        if appearance != Appearance::Dark || self.own_dark().is_some() {
            return None;
        }
        let document = &self.document;
        resolve(
            &document.fill,
            &document.fill_specializations,
            Appearance::Light,
        )?
        .paint(SkRect::from_wh(CANVAS, CANVAS), false)
    }

    /// The background, then the groups and their layers back to front, `side` pixels square.
    pub(crate) fn layers(&self, side: u32, appearance: Appearance) -> Option<SkImage> {
        let mut surface = raster_n32_premul((side as i32, side as i32))?;
        let canvas = surface.canvas();
        let scale = side as f32 / CANVAS;
        if let Some(background) = self.background(appearance) {
            canvas.save();
            canvas.scale((scale, scale));
            canvas.draw_paint(&background);
            canvas.restore();
        }
        let white = self.darkened_white(appearance);
        // icon.json lists groups and layers front to back.
        for group in self.document.groups.iter().rev() {
            self.draw_group(canvas, group, side, appearance, white.as_ref());
        }
        Some(surface.image_snapshot())
    }

    fn draw_group(
        &self,
        canvas: &Canvas,
        group: &Group,
        side: u32,
        appearance: Appearance,
        white: Option<&Paint>,
    ) {
        let look = &group.look;
        if resolve(&look.hidden, &look.hidden_specializations, appearance) == Some(&true) {
            return;
        }
        let opacity = resolve(&look.opacity, &look.opacity_specializations, appearance)
            .copied()
            .unwrap_or(1.0);
        let translucency = resolve(
            &group.translucency,
            &group.translucency_specializations,
            appearance,
        )
        .filter(|translucency| translucency.enabled)
        .map(|translucency| translucency.value);
        let arts: Vec<Art> = group
            .layers
            .iter()
            .rev()
            .filter_map(|layer| self.art(group, layer, side, appearance, translucency, white))
            .collect();
        let shadow = resolve(&group.shadow, &group.shadow_specializations, appearance);
        if let Some(shadow) = shadow {
            for art in arts.iter().filter(|art| art.glass) {
                cast(canvas, art, shadow, opacity * art.opacity, side as f32);
            }
        }
        let specular =
            resolve(&group.specular, &group.specular_specializations, appearance) == Some(&true);
        canvas.save_layer_alpha_f(None, opacity);
        for art in &arts {
            let mut paint = Paint::default();
            paint.set_alpha_f(art.opacity);
            let layer = art.layer;
            if let Some(mode) = resolve(
                &layer.blend_mode,
                &layer.blend_mode_specializations,
                appearance,
            ) {
                blend(&mut paint, mode);
            }
            canvas.draw_image(&art.image, (0, 0), Some(&paint));
            if specular && art.glass {
                let mut dodge = Paint::default();
                dodge.set_blend_mode(BlendMode::ColorDodge);
                canvas.save_layer(&SaveLayerRec::default().paint(&dodge));
                let mut light = Paint::default();
                light.set_image_filter(specular_rim(side as f32, 0.0));
                canvas.draw_image(&art.image, (0, 0), Some(&light));
                let mut inside = Paint::default();
                inside.set_blend_mode(BlendMode::DstIn);
                canvas.draw_image(&art.image, (0, 0), Some(&inside));
                canvas.restore();
            }
        }
        canvas.restore();
        if specular {
            for art in arts.iter().filter(|art| art.glass) {
                let mut shade = Paint::default();
                shade.set_image_filter(specular_rim(side as f32, ICON_PLATE.specular_shade));
                shade.set_blender(subtract());
                shade.set_alpha_f(opacity * art.opacity);
                canvas.draw_image(&art.image, (0, 0), Some(&shade));
            }
        }
    }

    /// `layer` drawn alone with its fill and its group's position; a glass layer fades with `translucency`, and
    /// near-white pixels of a layer without a gradient take `white`.
    fn art<'a>(
        &self,
        group: &Group,
        layer: &'a Layer,
        side: u32,
        appearance: Appearance,
        translucency: Option<f32>,
        white: Option<&Paint>,
    ) -> Option<Art<'a>> {
        let name = resolve(
            &layer.image_name,
            &layer.image_name_specializations,
            appearance,
        )?;
        let bytes = self.assets.get(name)?;
        let look = &layer.look;
        if resolve(&look.hidden, &look.hidden_specializations, appearance) == Some(&true) {
            return None;
        }
        let mut surface = raster_n32_premul((side as i32, side as i32))?;
        let canvas = surface.canvas();
        let scale = side as f32 / CANVAS;
        canvas.scale((scale, scale));
        group.look.place(canvas, appearance);
        look.place(canvas, appearance);
        let bounds = draw_asset(canvas, bytes, scale)?;
        let fill = resolve(&layer.fill, &layer.fill_specializations, appearance);
        if let Some(mut paint) = fill.and_then(|fill| fill.paint(bounds, true)) {
            paint.set_blend_mode(BlendMode::SrcIn);
            canvas.draw_paint(&paint);
        }
        let gradient =
            matches!(fill, Some(Fill::Paint(paint)) if !paint.linear_gradient.is_empty());
        if let Some(white) = white
            && !gradient
        {
            let drawn = surface.image_snapshot();
            let canvas = surface.canvas();
            canvas.save();
            canvas.reset_matrix();
            canvas.save_layer(&SaveLayerRec::default());
            let mut mask = Paint::default();
            mask.set_color_filter(WHITE_MASK.with(|effect| {
                effect
                    .as_ref()?
                    .make_color_filter(Data::new_copy(&ICON_PLATE.dark_white.to_ne_bytes()), None)
            }));
            canvas.draw_image(&drawn, (0, 0), Some(&mask));
            canvas.scale((scale, scale));
            let mut swap = white.clone();
            swap.set_blend_mode(BlendMode::SrcIn);
            canvas.draw_paint(&swap);
            canvas.restore();
            canvas.restore();
        }
        let canvas = surface.canvas();
        let glass = resolve(&layer.glass, &layer.glass_specializations, appearance) == Some(&true);
        if glass && let Some(value) = translucency {
            let mut fade = Paint::default();
            fade.set_shader(translucency_ramp(bounds, value));
            fade.set_blend_mode(BlendMode::DstIn);
            canvas.draw_paint(&fade);
        }
        Some(Art {
            image: surface.image_snapshot(),
            layer,
            glass,
            opacity: resolve(&look.opacity, &look.opacity_specializations, appearance)
                .copied()
                .unwrap_or(1.0),
        })
    }
}

/// The shadow a glass layer casts down onto what lies under its group: black for `neutral`, the layer's own colors
/// multiplied for `layer-color`.
fn cast(canvas: &Canvas, art: &Art, shadow: &Shadow, opacity: f32, side: f32) {
    let sigma = ICON_PLATE.layer_shadow_blur * side;
    let drop = (0.0, ICON_PLATE.layer_shadow_offset * side);
    let strength = ICON_PLATE.layer_shadow_opacity * shadow.opacity * opacity;
    let mut paint = Paint::default();
    match shadow.kind.as_str() {
        "neutral" => {
            let black = Color4f::new(0.0, 0.0, 0.0, strength);
            paint.set_image_filter(image_filters::drop_shadow_only(
                drop,
                (sigma, sigma),
                black,
                None,
                None,
                None,
            ));
        }
        "layer-color" => {
            let blurred = image_filters::blur((sigma, sigma), None, None, None);
            paint.set_image_filter(image_filters::offset(drop, blurred, None));
            paint.set_blend_mode(BlendMode::Multiply);
            paint.set_alpha_f((strength * ICON_PLATE.layer_shadow_chromatic).min(1.0));
        }
        _ => return,
    }
    canvas.draw_image(&art.image, (0, 0), Some(&paint));
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Positions down a gradient, each with its smoothstep: Icon Composer eases its gradients.
fn ramp() -> impl Iterator<Item = (f32, f32)> {
    (0..RAMP_STOPS).map(|stop| {
        let at = stop as f32 / (RAMP_STOPS - 1) as f32;
        (at, smoothstep(at))
    })
}

/// The alpha down `bounds` of a glass layer with `translucency`: macOS lets `smoothstep(translucency × depth)` of
/// what lies under show through at each depth, 0 at the top and 1 at the bottom.
fn translucency_ramp(bounds: SkRect, translucency: f32) -> Option<Shader> {
    let stops: Vec<(f32, Rgba)> = (0..RAMP_STOPS)
        .map(|stop| {
            let depth = stop as f32 / (RAMP_STOPS - 1) as f32;
            let alpha = 1.0 - smoothstep(translucency * depth);
            (
                depth,
                Rgba {
                    a: alpha,
                    ..Rgba::TRANSPARENT
                },
            )
        })
        .collect();
    linear(
        (bounds.left, bounds.top),
        (bounds.left, bounds.bottom),
        &stops,
    )
}

impl Look {
    /// Moves `canvas` by the look's position.
    fn place(&self, canvas: &Canvas, appearance: Appearance) {
        if let Some(position) = resolve(&self.position, &self.position_specializations, appearance)
        {
            let [x, y] = position.translation_in_points;
            let center = CANVAS / 2.0;
            canvas.translate((center + x, center + y));
            canvas.scale((position.scale, position.scale));
            canvas.translate((-center, -center));
        }
    }
}

// shortcut: a picture sits centered at its own size in points, as Icon Composer imports it; layers moved in the editor carry a position.
/// Draws the picture and gives the rectangle it covers on the canvas.
fn draw_asset(canvas: &Canvas, bytes: &[u8], scale: f32) -> Option<SkRect> {
    let (width, height) = pixel_size(bytes)?;
    let (width, height) = (width as f32, height as f32);
    // `rasterize_svg` draws into a square, centered.
    let (image, size) = if is_svg(bytes) {
        let side = width.max(height);
        (
            rasterize_svg(bytes, (side.min(CANVAS) * scale).round() as u32),
            (side, side),
        )
    } else {
        (
            SkImage::from_encoded(Data::new_copy(bytes)),
            (width, height),
        )
    };
    let rect = SkRect::from_xywh(
        (CANVAS - size.0) / 2.0,
        (CANVAS - size.1) / 2.0,
        size.0,
        size.1,
    );
    canvas.draw_image_rect_with_sampling_options(
        &image?,
        None,
        rect,
        SamplingMode::Mitchell.sampling_options(),
        &Paint::default(),
    );
    let drawn = SkRect::from_xywh(
        (CANVAS - width) / 2.0,
        (CANVAS - height) / 2.0,
        width,
        height,
    );
    Some(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACE: &str = r#"{
        "fill": {"linear-gradient": ["srgb:1,0,0,1", "srgb:0,0,1,1"]},
        "fill-specializations": [{"appearance": "dark", "value": "system-dark"}],
        "groups": [{"layers": [{
            "image-name": "face.svg",
            "fill-specializations": [
                {"appearance": "dark", "value": {"solid": "gray:0.25,1"}},
                {"appearance": "tinted", "value": {"solid": "srgb:1,1,1,1"}},
                {"appearance": "tinted", "idiom": "watchOS", "value": {"solid": "srgb:0,1,0,1"}}
            ]
        }]}]
    }"#;

    fn solid(fill: Option<&Fill>) -> Option<Rgba> {
        match fill? {
            Fill::Paint(paint) => paint.colors().map(|(top, _)| top),
            Fill::Keyword(_) => None,
        }
    }

    #[test]
    fn a_specialization_wins_for_its_appearance_on_the_mac_and_the_base_stays_for_the_others() {
        let document: Document = serde_json::from_str(FACE).unwrap();
        let layer = &document.groups[0].layers[0];
        let fill = |appearance| {
            solid(resolve(
                &layer.fill,
                &layer.fill_specializations,
                appearance,
            ))
        };
        assert_eq!(fill(Appearance::Light), None);
        assert_eq!(fill(Appearance::Dark).map(|c| c.r), Some(0.25));
        assert_eq!(fill(Appearance::Tinted).map(|c| c.g), Some(1.0));
        assert_eq!(fill(Appearance::Tinted).map(|c| c.r), Some(1.0));
    }

    fn icon(json: &str) -> IconDocument {
        IconDocument {
            key: Bytes::new(),
            document: serde_json::from_str(json).unwrap(),
            assets: BTreeMap::new(),
        }
    }

    #[test]
    fn dark_takes_its_own_background_else_system_dark_and_the_tinted_look_none() {
        let own = icon(FACE);
        assert!(own.background(Appearance::Light).is_some());
        assert!(own.darkened_white(Appearance::Dark).is_none());
        let plain = icon(r#"{"fill": {"solid": "srgb:0.1,0.35,0.9,1"}}"#);
        assert!(plain.background(Appearance::Dark).is_some());
        assert!(plain.darkened_white(Appearance::Dark).is_some());
        assert!(plain.darkened_white(Appearance::Light).is_none());
        assert!(plain.background(Appearance::Tinted).is_none());
        assert!(
            icon(r#"{"fill": "automatic"}"#)
                .background(Appearance::Light)
                .is_none()
        );
    }

    #[test]
    fn an_automatic_gradient_lightens_its_color_at_the_top_and_keeps_it_at_the_bottom() {
        let fill: FillPaint =
            serde_json::from_str(r#"{"automatic-gradient": "srgb:0.1,0.35,0.9,1"}"#).unwrap();
        let (top, bottom) = fill.colors().unwrap();
        assert!(top.g > 0.35 && top.r > 0.1);
        assert!((bottom.g - 0.35).abs() < 0.01);
    }

    #[test]
    fn colors_read_srgb_gray_and_display_p3_and_refuse_other_spaces() {
        assert_eq!(
            color("srgb:0.5,0.25,1,1"),
            Some(Rgba {
                r: 0.5,
                g: 0.25,
                b: 1.0,
                a: 1.0
            })
        );
        assert_eq!(
            color("extended-gray:0.5,0.5").map(|c| (c.g, c.a)),
            Some((0.5, 0.5))
        );
        let white = color("display-p3:1,1,1,1").unwrap();
        assert!(
            [white.r, white.g, white.b]
                .iter()
                .all(|c| (c - 1.0).abs() < 0.002)
        );
        let red = color("display-p3:0.9553,0.383,0.2394,1").unwrap();
        assert!(red.r > 0.99 && red.g < 0.383 && red.b < 0.2394);
        assert_eq!(color("lab:50,0,0,1"), None);
    }
}
