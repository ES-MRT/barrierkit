use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ops::Range;

use ctappearance::icon_plate::{Logo, Plate, logo_matrix, plate};
use ctappearance::icon_style::IconStyle;
use ctdesign::{ICON_PLATE, Rgba, smoothstep};
use freya_core::elements::image::{ImageHandle, SamplingMode};
use freya_core::prelude::{Bytes, Platform};
use freya_engine::prelude::{
    AlphaType, BlendMode, BlurStyle, Canvas, ClipOp, Color, ColorType, Data, ImageInfo, MaskFilter,
    Paint, Path, PathBuilder, RRect, Rect as SkRect, RuntimeEffect, Shader, SkImage, color_filters,
    raster_from_data, raster_n32_premul,
};
use skia_safe::{Blender, blenders};

use crate::icon_document::{Appearance, IconDocument};
use crate::style::linear;
use crate::theme::color;

// The body of a macOS icon on the 1024 grid.
const GRID: f32 = 1024.0;
const BODY_FROM: f32 = 100.0;
const BODY_TO: f32 = 924.0;
const TILE_PLATE_CAPACITY: usize = 64;
const CORNER_SEGMENTS: usize = 18;
const OPAQUE: u8 = 128;
const VISIBLE: u8 = 25;
// The points of a continuous corner (SwiftUI `RoundedRectangle(style: .continuous)`), in radii from its vertex.
const CONTINUOUS: [f32; 7] = [
    1.52866, 1.08849, 0.86840, 0.63149, 0.37282, 0.16906, 0.07491,
];

/// The top left continuous corner of a square `side` wide, from its left edge to its top edge: three cubics.
fn continuous_corner(side: f32, radius: f32) -> [(f32, f32); 10] {
    let [end, k1, k2, k3, k4, k5, k6] = CONTINUOUS.map(|k| (k * radius).min(side / 2.0));
    [
        (0.0, end),
        (0.0, k1),
        (0.0, k2),
        (k6, k3),
        (k5, k4),
        (k4, k5),
        (k3, k6),
        (k2, 0.0),
        (k1, 0.0),
        (end, 0.0),
    ]
}

/// The top left continuous corner as `CORNER_SEGMENTS` straight segments, for the rim's distance to the edge.
fn corner_outline(side: f32, radius: f32) -> impl Iterator<Item = (f32, f32)> {
    let points = continuous_corner(side, radius);
    let steps = CORNER_SEGMENTS / 3;
    let at = |[a, b, c, d]: [(f32, f32); 4], t: f32| {
        let u = 1.0 - t;
        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let mix = |pick: fn((f32, f32)) -> f32| {
            weights
                .iter()
                .zip([a, b, c, d].map(pick))
                .map(|(weight, value)| weight * value)
                .sum()
        };
        (mix(|p| p.0), mix(|p| p.1))
    };
    std::iter::once(points[0]).chain((0..3).flat_map(move |curve| {
        let cubic = [0, 1, 2, 3].map(|index| points[curve * 3 + index]);
        (1..=steps).map(move |step| at(cubic, step as f32 / steps as f32))
    }))
}

/// A square `side` wide from `origin` with continuous corners of `radius`, as macOS 27 cuts an icon.
fn continuous_square(origin: (f32, f32), side: f32, radius: f32) -> Path {
    let top_left = continuous_corner(side, radius);
    let end = top_left[0].1;
    let mut body = PathBuilder::new();
    body.move_to((origin.0 + end, origin.1));
    let corners: [(bool, bool, bool); 4] = [
        (true, false, true),
        (true, true, false),
        (false, true, true),
        (false, false, false),
    ];
    for (mirror_x, mirror_y, reversed) in corners {
        let mut points: Vec<(f32, f32)> = top_left
            .iter()
            .map(|&(x, y)| {
                (
                    origin.0 + if mirror_x { side - x } else { x },
                    origin.1 + if mirror_y { side - y } else { y },
                )
            })
            .collect();
        if reversed {
            points.reverse();
        }
        body.line_to(points[0]);
        for curve in points[1..].chunks(3) {
            body.cubic_to(curve[0], curve[1], curve[2]);
        }
    }
    body.close();
    body.detach()
}

type Bounds = [usize; 4];

struct Pixels {
    bytes: Vec<u8>,
    width: usize,
    bounds: Bounds,
    opaque: Vec<Rgba>,
}

struct Frame {
    center: (f32, f32),
    extent: f32,
}

impl Pixels {
    fn frame(&self) -> Frame {
        let [left, top, right, bottom] = self.bounds.map(|edge| edge as f32);
        Frame {
            center: ((left + right) / 2.0, (top + bottom) / 2.0),
            extent: (right - left).max(bottom - top),
        }
    }
}

fn read(raster: &SkImage) -> Option<Pixels> {
    let (width, height) = (raster.width(), raster.height());
    let mut surface = raster_n32_premul((width, height))?;
    surface.canvas().draw_image(raster, (0, 0), None);
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut bytes = vec![0; width as usize * height as usize * 4];
    surface
        .read_pixels(&info, &mut bytes, width as usize * 4, (0, 0))
        .then_some(())?;
    let width = width as usize;
    let bounds = visible_bounds(&bytes, width)?;
    let opaque: Vec<Rgba> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] >= OPAQUE)
        .map(|pixel| Rgba::rgb8(pixel[0], pixel[1], pixel[2]))
        .collect();
    (!opaque.is_empty()).then_some(Pixels {
        bytes,
        width,
        bounds,
        opaque,
    })
}

/// Left, top, right and bottom of the pixels that show, on RGBA bytes `width` pixels wide.
fn visible_bounds(bytes: &[u8], width: usize) -> Option<Bounds> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[3] > VISIBLE)
        .map(|(index, _)| (index % width, index / width))
        .fold(None, |bounds, (x, y)| {
            Some(match bounds {
                None => [x, y, x + 1, y + 1],
                Some([left, top, right, bottom]) => {
                    [left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)]
                }
            })
        })
}

/// The body of the macOS grid on a canvas `side` wide: its path, origin, side and corner radius.
fn grid_body(side: f32) -> (Path, (f32, f32), f32, f32) {
    let scale = side / GRID;
    let body_side = (BODY_TO - BODY_FROM) * scale;
    let origin = (BODY_FROM * scale, BODY_FROM * scale);
    let radius = ICON_PLATE.corner * body_side;
    (
        continuous_square(origin, body_side, radius),
        origin,
        body_side,
        radius,
    )
}

/// The share of the grid body's area by which an icon's alpha differs from it, on a square canvas `width` wide.
fn grid_mismatch(bytes: &[u8], width: usize) -> Option<f32> {
    (bytes.len() / 4 == width * width).then_some(())?;
    let mut surface = raster_n32_premul((width as i32, width as i32))?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    surface
        .canvas()
        .draw_path(&grid_body(width as f32).0, &paint);
    let grid = read(&surface.image_snapshot())?.bytes;
    let alpha = |bytes: &[u8], index: usize| f32::from(bytes[index * 4 + 3]);
    let (mismatch, area) = (0..width * width).fold((0.0, 0.0), |(mismatch, area), index| {
        let expected = alpha(&grid, index);
        (
            mismatch + (alpha(bytes, index) - expected).abs(),
            area + expected,
        )
    });
    Some(mismatch / area)
}

/// An icon drawn on the macOS grid, whose opaque shape is the grid's continuous-corner body, fills the plate's body;
/// a full-bleed square, a round or odd shape and a small glyph go on the plate.
fn on_grid(bytes: &[u8], width: usize) -> bool {
    grid_mismatch(bytes, width).is_some_and(|mismatch| mismatch <= ICON_PLATE.grid_mismatch)
}

/// Whether a pixel lies in the ring along the edge of `bounds`, where an own plate shows.
fn in_ring(x: usize, y: usize, [left, top, right, bottom]: Bounds) -> bool {
    let ring = (ICON_PLATE.plate_seed_ring * (right - left).max(bottom - top) as f32) as usize;
    x < left + ring || y < top + ring || x + ring >= right || y + ring >= bottom
}

/// An own plate's colors in its top and bottom halves of the ring along its edge: the mean of each half's pixels near
/// the ring's most common color, counted with its neighbours so that a gradient stays one color.
fn plate_colors(bytes: &[u8], width: usize, bounds: Bounds) -> Option<(Rgba, Rgba)> {
    let [left, top, right, bottom] = bounds;
    let ring = |rows: Range<usize>| {
        rows.flat_map(move |y| (left..right).map(move |x| (x, y)))
            .filter(move |&(x, y)| in_ring(x, y, bounds))
            .map(move |(x, y)| (y * width + x) * 4)
            .filter(|&at| bytes[at + 3] >= OPAQUE)
    };
    let bin = |at: usize| [bytes[at] >> 5, bytes[at + 1] >> 5, bytes[at + 2] >> 5].map(i16::from);
    let near =
        |a: [i16; 3], b: [i16; 3]| (0..3).all(|channel| (a[channel] - b[channel]).abs() <= 1);
    let counts = ring(top..bottom).fold(HashMap::new(), |mut counts, at| {
        *counts.entry(bin(at)).or_insert(0_usize) += 1;
        counts
    });
    let mode = counts
        .keys()
        .max_by_key(|&&candidate| {
            counts
                .iter()
                .filter(|&(&other, _)| near(candidate, other))
                .map(|(_, count)| count)
                .sum::<usize>()
        })
        .copied()?;
    let mean = |rows: Range<usize>| {
        let (sum, count) = ring(rows).filter(|&at| near(bin(at), mode)).fold(
            ([0.0_f32; 3], 0_usize),
            |(sum, count), at| {
                let sum =
                    std::array::from_fn(|channel| sum[channel] + f32::from(bytes[at + channel]));
                (sum, count + 1)
            },
        );
        (count > 0).then(|| {
            let [r, g, b] = sum.map(|total| total / count as f32 / 255.0);
            Rgba { r, g, b, a: 1.0 }
        })
    };
    let middle = (top + bottom) / 2;
    match (mean(top..middle), mean(middle..bottom)) {
        (Some(upper), Some(lower)) => Some((upper, lower)),
        (one, other) => one.or(other).map(|color| (color, color)),
    }
}

/// The plate's color at `row`: `top` and `bottom` are the colors of the halves of `bounds`, so they sit at a quarter
/// and three quarters of its height and the gradient runs on past them.
fn plate_at(row: usize, bounds: Bounds, (top, bottom): (Rgba, Rgba)) -> Rgba {
    let span = (bounds[3] - bounds[1]).max(1) as f32;
    let along = 2.0 * (row as f32 - bounds[1] as f32) / span - 0.5;
    let channel = |top: f32, bottom: f32| (top + (bottom - top) * along).clamp(0.0, 1.0);
    Rgba {
        r: channel(top.r, bottom.r),
        g: channel(top.g, bottom.g),
        b: channel(top.b, bottom.b),
        a: 1.0,
    }
}

/// The plate made transparent: the pixels in its color, which runs from `top` to `bottom` down `bounds`, that reach
/// `in_ring` through pixels of that color. A mark in the plate's color inside the art stays.
fn without_plate(bytes: &[u8], width: usize, bounds: Bounds, colors: (Rgba, Rgba)) -> Vec<u8> {
    let pixels = bytes.as_chunks::<4>().0;
    let key = ICON_PLATE.plate_key_to - ICON_PLATE.plate_key_from;
    let kept: Vec<f32> = pixels
        .iter()
        .enumerate()
        .map(|(index, &[r, g, b, _])| {
            let plate = plate_at(index / width, bounds, colors);
            let distance = [(r, plate.r), (g, plate.g), (b, plate.b)]
                .iter()
                .map(|&(channel, plate)| (f32::from(channel) / 255.0 - plate).abs())
                .fold(0.0, f32::max);
            let kept = ((distance - ICON_PLATE.plate_key_from) / key).clamp(0.0, 1.0);
            kept * kept * (3.0 - 2.0 * kept)
        })
        .collect();
    let plate_like = |index: usize| kept[index] < 1.0 && pixels[index][3] >= OPAQUE;
    let mut reached = vec![false; pixels.len()];
    let mut queue: Vec<usize> = (0..pixels.len())
        .filter(|&index| in_ring(index % width, index / width, bounds) && plate_like(index))
        .collect();
    queue.iter().for_each(|&index| reached[index] = true);
    while let Some(index) = queue.pop() {
        for next in neighbours(index, width, pixels.len()) {
            if !reached[next] && plate_like(next) {
                reached[next] = true;
                queue.push(next);
            }
        }
    }
    pixels
        .iter()
        .enumerate()
        .flat_map(|(index, &[r, g, b, a])| {
            let kept = if reached[index] { kept[index] } else { 1.0 };
            [r, g, b, (f32::from(a) * kept).round() as u8]
        })
        .collect()
}

/// The 4-connected neighbours of pixel `index` in an image `width` pixels wide with `len` pixels.
fn neighbours(index: usize, width: usize, len: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (index % width, index / width);
    [
        (x > 0).then(|| index - 1),
        (x + 1 < width).then(|| index + 1),
        (y > 0).then(|| index - width),
        (index + width < len).then(|| index + width),
    ]
    .into_iter()
    .flatten()
}

/// `drawn` is `bytes` without its plate. Its dark pixels, luma under `dark_mark_to` and wholly white under
/// `dark_mark_from`, turn white where the nearest pixel that is not dark is removed plate: a mark drawn on the plate
/// stays readable without it, and a mark inside an opaque shape, or the part of one that runs into it, keeps its color.
fn dark_on_plate_as_white(bytes: &[u8], drawn: &[u8], width: usize) -> Vec<u8> {
    let (before, pixels) = (bytes.as_chunks::<4>().0, drawn.as_chunks::<4>().0);
    let span = ICON_PLATE.dark_mark_to - ICON_PLATE.dark_mark_from;
    let whiteness: Vec<f32> = pixels
        .iter()
        .map(|&[r, g, b, a]| {
            let luma = Rgba::rgb8(r, g, b).luma();
            let dark = ((ICON_PLATE.dark_mark_to - luma) / span).clamp(0.0, 1.0);
            if a >= OPAQUE { smoothstep(dark) } else { 0.0 }
        })
        .collect();
    let keyed = |index: usize| pixels[index][3] < before[index][3];
    // A blend of mark and plate along a mark's edge is kept by the key, yet it lies on the plate.
    let mut on_plate: Vec<Option<bool>> = (0..pixels.len())
        .map(|index| {
            (keyed(index) || whiteness[index] == 0.0)
                .then(|| keyed(index) || neighbours(index, width, pixels.len()).any(keyed))
        })
        .collect();
    let mut queue: VecDeque<usize> = (0..pixels.len())
        .filter(|&index| on_plate[index].is_some())
        .collect();
    while let Some(index) = queue.pop_front() {
        for next in neighbours(index, width, pixels.len()) {
            if on_plate[next].is_none() {
                on_plate[next] = on_plate[index];
                queue.push_back(next);
            }
        }
    }
    pixels
        .iter()
        .zip(whiteness.iter().zip(on_plate))
        .flat_map(|(&[r, g, b, a], (&whiteness, on_plate))| {
            let white = if on_plate == Some(true) {
                whiteness
            } else {
                0.0
            };
            let lift = |channel: u8| {
                (f32::from(channel) + (255.0 - f32::from(channel)) * white).round() as u8
            };
            [lift(r), lift(g), lift(b), a]
        })
        .collect()
}

/// Near-white pixels, each channel at `dark_white` or more, in the plate's color down `bounds`: macOS darkens an icon
/// by giving its white parts the color of the plate it takes away.
fn white_as_plate(bytes: &[u8], width: usize, bounds: Bounds, colors: (Rgba, Rgba)) -> Vec<u8> {
    let white = (ICON_PLATE.dark_white * 255.0) as u8;
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .flat_map(|(index, &[r, g, b, a])| {
            if r.min(g).min(b) < white {
                return [r, g, b, a];
            }
            let [r, g, b, _] = plate_at(index / width, bounds, colors).to_rgba8();
            [r, g, b, a]
        })
        .collect()
}

fn image(bytes: &[u8], width: usize) -> Option<SkImage> {
    let height = bytes.len() / 4 / width;
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    raster_from_data(&info, Data::new_copy(bytes), width * 4)
}

/// `raster` is an app icon; the result is the same icon on a plate, on the 1024 grid, in the user's icon style. An icon
/// with its own plate fills the plate's body: its own colors by default and dark, what it draws on its plate in clear
/// and tinted. With `glass_plate` the compositor draws the plate, so only the logo is drawn.
pub(crate) fn plated(
    raster: &SkImage,
    side: u32,
    style: IconStyle,
    dark: bool,
    tint: Rgba,
    glass_plate: bool,
) -> Option<ImageHandle> {
    let pixels = read(raster)?;
    let plate = plate(style, dark, tint, &Logo::from_colors(&pixels.opaque));
    let matrix = logo_matrix(style, dark, tint);
    let (bytes, width, bounds) = (&pixels.bytes, pixels.width, pixels.bounds);
    let own = on_grid(bytes, width)
        .then(|| plate_colors(bytes, width, bounds))
        .flatten();
    match own {
        None => on_plate(
            raster,
            pixels.frame(),
            Art::Logo,
            &plate,
            side,
            matrix,
            glass_plate,
        ),
        Some(colors)
            if matches!(style, IconStyle::Clear | IconStyle::Tinted)
                || dark && colors.0.luma() >= ICON_PLATE.dark_mark_to =>
        {
            let drawn = without_plate(bytes, width, bounds, colors);
            let drawn = dark_on_plate_as_white(bytes, &drawn, width);
            let drawn = if dark && matrix.is_none() {
                white_as_plate(&drawn, width, bounds, colors)
            } else {
                drawn
            };
            let drawn = image(&drawn, width)?;
            on_plate(
                &drawn,
                pixels.frame(),
                Art::OwnPlate,
                &plate,
                side,
                matrix,
                glass_plate,
            )
        }
        Some((top, bottom)) => {
            let plate = Plate {
                top,
                bottom,
                ..plate
            };
            on_plate(
                raster,
                pixels.frame(),
                Art::OwnPlate,
                &plate,
                side,
                matrix,
                glass_plate,
            )
        }
    }
}

/// An Icon Composer document as an app icon, drawn as `plated` draws an icon with its own plate: its fill and layers
/// cover the plate; clear and tinted draw the layers' tinted look on their own plate.
pub(crate) fn icon_plated(
    document: &IconDocument,
    side: u32,
    style: IconStyle,
    dark: bool,
    tint: Rgba,
    glass_plate: bool,
) -> Option<ImageHandle> {
    let appearance = match style {
        IconStyle::Clear | IconStyle::Tinted => Appearance::Tinted,
        _ if dark => Appearance::Dark,
        _ => Appearance::Light,
    };
    let layers = document.layers(side, appearance)?;
    let plate = plate(
        style,
        dark,
        tint,
        &Logo::from_colors(&read(&layers)?.opaque),
    );
    let plate = if document.background(appearance).is_some() {
        Plate {
            top: Rgba::TRANSPARENT,
            bottom: Rgba::TRANSPARENT,
            ..plate
        }
    } else {
        plate
    };
    let frame = Frame {
        center: (side as f32 / 2.0, side as f32 / 2.0),
        extent: side as f32,
    };
    let matrix = logo_matrix(style, dark, tint);
    on_plate(
        &layers,
        frame,
        Art::Layers,
        &plate,
        side,
        matrix,
        glass_plate,
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Art {
    Logo,
    OwnPlate,
    // An Icon Composer document's layers, which cast their own shadows.
    Layers,
}

/// `art` centered on `frame`'s center over the plate: a logo at `logo_scale` of the body under the kit's shadow, or
/// the whole body clipped to it.
fn on_plate(
    art: &SkImage,
    frame: Frame,
    kind: Art,
    plate: &Plate,
    side: u32,
    matrix: Option<[f32; 20]>,
    glass_plate: bool,
) -> Option<ImageHandle> {
    let fills_body = kind != Art::Logo;
    let side = side as f32;
    let scale = side / GRID;
    let (body, origin, body_side, radius) = grid_body(side);
    let mut surface = raster_n32_premul((side as i32, side as i32))?;
    let canvas = surface.canvas();
    let lit = || edge(canvas, &body, origin, body_side, radius, plate);
    if !glass_plate {
        let mut shadow = Paint::default();
        shadow.set_anti_alias(true);
        shadow.set_color(color(Rgba {
            a: ICON_PLATE.shadow_opacity,
            ..Rgba::TRANSPARENT
        }));
        shadow.set_mask_filter(MaskFilter::blur(
            BlurStyle::Normal,
            ICON_PLATE.shadow_blur * side,
            false,
        ));
        canvas.save();
        canvas.translate((0.0, ICON_PLATE.shadow_offset * side));
        canvas.draw_path(&body, &shadow);
        canvas.restore();
        let mut fill = Paint::default();
        fill.set_anti_alias(true);
        fill.set_shader(linear(
            (0.0, BODY_FROM * scale),
            (0.0, BODY_TO * scale),
            &[(0.0, plate.top), (1.0, plate.bottom)],
        ));
        canvas.draw_path(&body, &fill);
        if !fills_body {
            lit();
        }
    }

    let share = if fills_body {
        1.0
    } else {
        ICON_PLATE.logo_scale
    };
    let fit = share * ICON_PLATE.body * side / frame.extent;
    let sampling = SamplingMode::Mitchell.sampling_options();
    let draw = |paint: &Paint, drop: f32| {
        canvas.save();
        canvas.translate((
            side / 2.0 - frame.center.0 * fit,
            side / 2.0 - frame.center.1 * fit + drop,
        ));
        canvas.scale((fit, fit));
        canvas.draw_image_with_sampling_options(art, (0, 0), sampling, Some(paint));
        canvas.restore();
    };
    if fills_body {
        canvas.save();
        canvas.clip_path(&body, ClipOp::Intersect, true);
    }
    if kind != Art::Layers {
        let mut cast = Paint::default();
        cast.set_anti_alias(true);
        cast.set_color_filter(color_filters::blend(Color::BLACK, BlendMode::SrcIn));
        cast.set_alpha_f(ICON_PLATE.logo_shadow_opacity);
        draw(&cast, ICON_PLATE.logo_shadow_offset * side);
    }
    let mut logo = Paint::default();
    logo.set_anti_alias(true);
    if let Some(matrix) = matrix {
        logo.set_color_filter(color_filters::matrix_row_major(
            &matrix,
            color_filters::Clamp::Yes,
        ));
    }
    draw(&logo, 0.0);
    if fills_body {
        canvas.restore();
        if !glass_plate {
            lit();
        }
    }
    Some(ImageHandle::new(surface.image_snapshot(), Bytes::new()))
}

// The light of a plate's rim at its distance d from the edge and the angle of the edge, from macOS 27's renders:
// rim = (decay, power, band, band fade); tail = (share, decay, angle from, angle to); a band keeps the light whole
// for its width over the angles of the ramp, else it falls off exponentially and with the power of the edge's slope.
// With `side_shade` the shader gives the gray taken from the sides instead. d is measured to the continuous corner
// itself, flattened into `corner`, and both are averaged over four depths across the pixel: the rim is thinner than a
// pixel at Dock sizes, and a circle's distance or a single sample steps along the curved edge.
const EDGE: &str = "
uniform float4 frame;
uniform float4 rim;
uniform float4 tail;
uniform half4 top;
uniform half4 bottom;
uniform float side_shade;
uniform float2 corner[19];

float amount(float d, float2 normal) {
    if (side_shade > 0.0) {
        return side_shade * normal.x * exp(-d / rim.x);
    }
    if (rim.z > 0.0) {
        float past = d - rim.z - rim.w;
        float radial = past > 0.0 ? tail.x * exp(-past / tail.y)
            : mix(1.0, tail.x, clamp((d - rim.z) / rim.w, 0.0, 1.0));
        return radial * smoothstep(tail.z, tail.w, degrees(asin(clamp(normal.y, 0.0, 1.0))));
    }
    return exp(-d / rim.x) * pow(normal.y, rim.y);
}

half4 main(float2 p) {
    float2 half_side = frame.zw * 0.5;
    float2 local = p - frame.xy - half_side;
    float2 v = half_side - abs(local);
    float end = corner[0].y;
    float d = v.y >= end ? v.x : length(v - float2(0.0, end));
    float2 normal = float2(1.0, 0.0);
    float across = v.x >= end ? v.y : length(v - float2(end, 0.0));
    if (across < abs(d)) {
        d = across;
        normal = float2(0.0, 1.0);
    }
    for (int i = 0; i < 18; i++) {
        float2 a = corner[i];
        float2 along = corner[i + 1] - a;
        float2 inward = normalize(float2(along.y, -along.x));
        inward = inward.x + inward.y < 0.0 ? -inward : inward;
        float reach = length(v - a - along * clamp(dot(v - a, along) / dot(along, along), 0.0, 1.0));
        if (reach < abs(d)) {
            d = dot(v - a, inward) < 0.0 ? -reach : reach;
            normal = inward;
        }
    }
    float sum = 0.0;
    float inside = 0.0;
    for (int i = 0; i < 4; i++) {
        float at = d + (float(i) - 1.5) * 0.25;
        if (at >= 0.0) {
            sum += amount(at, normal);
            inside += 1.0;
        }
    }
    half lit = half(inside > 0.0 ? sum / inside : amount(0.0, normal));
    if (side_shade > 0.0) {
        return half4(lit, lit, lit, 0.0);
    }
    return (local.y < 0.0 ? top : bottom) * lit;
}
";

fn edge_shader(frame: [f32; 4], radius: f32, plate: &Plate, side_shade: f32) -> Option<Shader> {
    let side = frame[3];
    let premultiplied = |c: Rgba| [c.r * c.a, c.g * c.a, c.b * c.a, c.a];
    let mut values = frame.to_vec();
    values.extend([
        ICON_PLATE.rim_decay * side,
        ICON_PLATE.rim_power,
        plate.band * side,
        ICON_PLATE.rim_band_fade * side,
        ICON_PLATE.rim_tail,
        ICON_PLATE.rim_tail_decay * side,
        ICON_PLATE.rim_angle_from,
        ICON_PLATE.rim_angle_to,
    ]);
    values.extend(premultiplied(plate.light.0));
    values.extend(premultiplied(plate.light.1));
    values.push(side_shade);
    values.extend(corner_outline(side, radius).flat_map(|(x, y)| [x, y]));
    let bytes: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect();
    EDGE_EFFECT.with(|effect| {
        effect
            .as_ref()?
            .make_shader(Data::new_copy(&bytes), &[], None)
    })
}

thread_local! {
    static EDGE_EFFECT: Option<RuntimeEffect> = RuntimeEffect::make_for_shader(EDGE, None)
        .inspect_err(|error| tracing::warn!(%error, "BarrierKit: the plate edge shader did not compile"))
        .ok();
}

/// A plate's rim inside `body`, whose square frame starts at `origin`, measures `side` and turns its corners on
/// `radius`: the light along its top and bottom edges, added to the plate or laid over it in a band, and the shade
/// of its sides.
pub(crate) fn edge(
    canvas: &Canvas,
    body: &Path,
    origin: (f32, f32),
    side: f32,
    radius: f32,
    plate: &Plate,
) {
    let frame = [origin.0, origin.1, side, side];
    canvas.save();
    canvas.clip_path(body, ClipOp::Intersect, true);
    if let Some(shader) = edge_shader(frame, radius, plate, 0.0) {
        let mut paint = Paint::default();
        paint.set_shader(shader);
        if plate.band == 0.0 {
            paint.set_blend_mode(BlendMode::Plus);
        }
        canvas.draw_paint(&paint);
    }
    if plate.shade != 0.0
        && let Some(shader) = edge_shader(frame, radius, plate, plate.shade.abs())
    {
        let mut paint = Paint::default();
        paint.set_shader(shader);
        if plate.shade > 0.0 {
            paint.set_blender(subtract());
        } else {
            paint.set_blend_mode(BlendMode::Plus);
        }
        canvas.draw_paint(&paint);
    }
    canvas.restore();
}

/// The blender that takes the source's color from the destination.
pub(crate) fn subtract() -> Option<Blender> {
    blenders::arithmetic(0.0, -1.0, 1.0, 0.0, true)
}

type TilePlateKey = (u32, u32, [[u32; 4]; 5]);

thread_local! {
    static TILE_PLATES: RefCell<HashMap<TilePlateKey, Option<ImageHandle>>> =
        RefCell::new(HashMap::new());
}

/// A symbol tile's plate, `size` points square with corners of `radius`, rasterized once per look, and the points
/// its shadow adds on each side of the image.
pub(crate) fn tile_plate(plate: &Plate, size: f32, radius: f32) -> Option<(ImageHandle, f32)> {
    let scale = *Platform::get().current_window().scale_factor.read() as f32;
    let side = (size * scale).round().max(1.0);
    let radius = radius * scale;
    let margin = tile_margin(scale);
    let bits = |c: Rgba| [c.r, c.g, c.b, c.a].map(f32::to_bits);
    let colors = [
        plate.top,
        plate.bottom,
        plate.light.0,
        plate.light.1,
        Rgba {
            r: plate.shade,
            g: plate.band,
            ..Rgba::TRANSPARENT
        },
    ];
    let key = (side.to_bits(), radius.to_bits(), colors.map(bits));
    let handle = TILE_PLATES.with_borrow_mut(|cache| {
        if let Some(handle) = cache.get(&key) {
            return handle.clone();
        }
        let handle = draw_tile_plate(plate, side, radius, scale)
            .map(|image| ImageHandle::new(image, Bytes::new()));
        if cache.len() >= TILE_PLATE_CAPACITY {
            cache.clear();
        }
        cache.insert(key, handle.clone());
        handle
    })?;
    Some((handle, margin / scale))
}

/// The pixels a tile's shadow reaches past its plate.
fn tile_margin(scale: f32) -> f32 {
    ((ICON_PLATE.tile_shadow_offset + 3.0 * ICON_PLATE.tile_shadow_blur) * scale).ceil()
}

fn draw_tile_plate(plate: &Plate, side: f32, radius: f32, scale: f32) -> Option<SkImage> {
    let margin = tile_margin(scale);
    let whole = (side + 2.0 * margin) as i32;
    let mut surface = raster_n32_premul((whole, whole))?;
    let canvas = surface.canvas();
    canvas.translate((margin, margin));
    let body = Path::rrect(
        RRect::new_rect_xy(SkRect::from_wh(side, side), radius, radius),
        None,
    );
    let mut shadow = Paint::default();
    shadow.set_anti_alias(true);
    shadow.set_color(color(Rgba {
        a: ICON_PLATE.tile_shadow_opacity,
        ..Rgba::TRANSPARENT
    }));
    shadow.set_mask_filter(MaskFilter::blur(
        BlurStyle::Normal,
        ICON_PLATE.tile_shadow_blur * scale,
        false,
    ));
    canvas.save();
    canvas.clip_path(&body, ClipOp::Difference, true);
    canvas.translate((0.0, ICON_PLATE.tile_shadow_offset * scale));
    canvas.draw_path(&body, &shadow);
    canvas.restore();
    let mut fill = Paint::default();
    fill.set_anti_alias(true);
    fill.set_shader(linear(
        (0.0, 0.0),
        (0.0, side),
        &[(0.0, plate.top), (1.0, plate.bottom)],
    ));
    canvas.draw_path(&body, &fill);
    edge(canvas, &body, (0.0, 0.0), side, radius, plate);
    Some(surface.image_snapshot())
}

#[cfg(test)]
mod tests {
    use ctappearance::icon_plate::tile;
    use ctdesign::SETTINGS;

    use super::*;

    const SIDE: usize = 20;

    fn bitmap(pixel: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..SIDE * SIDE)
            .flat_map(|index| pixel(index % SIDE, index / SIDE))
            .collect()
    }

    fn red_plate_with_white_card(x: usize, y: usize) -> [u8; 4] {
        let inner = 2..SIDE - 2;
        let corner = !inner.contains(&x) && !inner.contains(&y);
        match (corner, (8..14).contains(&x) && (6..16).contains(&y)) {
            (true, _) => [0, 0, 0, 0],
            (false, true) => [255, 255, 255, 255],
            (false, false) => [255, 84, 43, 255],
        }
    }

    const CANVAS: usize = 64;

    fn drawn(shape: impl Fn(&Canvas, &Paint)) -> Vec<u8> {
        let mut surface = raster_n32_premul((CANVAS as i32, CANVAS as i32)).unwrap();
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(Color::from_rgb(40, 40, 46));
        shape(surface.canvas(), &paint);
        read(&surface.image_snapshot()).unwrap().bytes
    }

    #[test]
    fn a_tile_plate_ramps_down_lights_its_top_and_bottom_rows_and_drops_a_shadow_below() {
        let drawn = |tint: Rgba| {
            let (plate, _) = tile(IconStyle::Default, false, Rgba::TRANSPARENT, tint);
            let image = draw_tile_plate(&plate, 20.0, 4.5, 1.0).unwrap();
            (read(&image).unwrap().bytes, image.width() as usize)
        };
        let (gray, width) = drawn(SETTINGS.tile_gray);
        let margin = (width - 20) / 2;
        let at = |bytes: &[u8], x: usize, y: usize, channel: usize| {
            i32::from(bytes[(y * width + x) * 4 + channel])
        };
        let red = |row: usize| at(&gray, margin + 10, margin + row, 0);
        assert!((10..=16).contains(&(red(0) - red(1))));
        assert!((5..=10).contains(&(red(19) - red(18))));
        assert!((10..=14).contains(&(red(1) - red(18))));
        assert_eq!(red(10), at(&gray, margin, margin + 10, 0));
        let shadow = |x: usize, y: usize| at(&gray, x, y, 3);
        assert!((38..=48).contains(&shadow(margin + 10, margin + 20)));
        assert!((12..=20).contains(&shadow(margin + 10, margin - 1)));
        assert!((20..=30).contains(&shadow(margin - 1, margin + 10)));
        let (black, _) = drawn(SETTINGS.tile_black);
        let ring = at(&black, margin, margin + 10, 0) - at(&black, margin + 1, margin + 10, 0);
        assert!((15..=21).contains(&ring));
    }

    #[test]
    fn only_the_continuous_body_on_the_macos_grid_fills_the_plate() {
        let side = CANVAS as f32;
        let (body, origin, body_side, radius) = grid_body(side);
        let grid = drawn(|canvas, paint| {
            canvas.draw_path(&body, paint);
        });
        assert!(on_grid(&grid, CANVAS));
        let full_bleed = drawn(|canvas, paint| {
            let tile = SkRect::from_xywh(origin.0, origin.1, body_side, body_side);
            canvas.draw_rrect(
                RRect::new_rect_xy(tile, 0.077 * body_side, 0.077 * body_side),
                paint,
            );
        });
        assert!(!on_grid(&full_bleed, CANVAS));
        let edge_to_edge = drawn(|canvas, paint| {
            canvas.draw_path(
                &continuous_square((0.0, 0.0), side, ICON_PLATE.corner * side),
                paint,
            );
        });
        assert!(!on_grid(&edge_to_edge, CANVAS));
        let round = drawn(|canvas, paint| {
            canvas.draw_circle((side / 2.0, side / 2.0), body_side / 2.0, paint);
        });
        assert!(!on_grid(&round, CANVAS));
        let glyph = drawn(|canvas, paint| {
            canvas.draw_path(&continuous_square((24.0, 24.0), 16.0, radius / 3.0), paint);
        });
        assert!(!on_grid(&glyph, CANVAS));
        assert!(!on_grid(&grid[..CANVAS * 4 * 60], CANVAS));
    }

    #[test]
    fn a_mark_in_the_plate_color_inside_the_art_stays() {
        let white = [255, 255, 255, 255];
        let plate = bitmap(|x, y| {
            let reach = (x as f32 - 10.0).hypot(y as f32 - 10.0);
            if (3.0..6.0).contains(&reach) {
                [20, 90, 220, 255]
            } else {
                white
            }
        });
        let bounds = [0, 0, SIDE, SIDE];
        let colors = (Rgba::rgb8(255, 255, 255), Rgba::rgb8(255, 255, 255));
        let drawn = without_plate(&plate, SIDE, bounds, colors);
        let alpha = |x: usize, y: usize| drawn[(y * SIDE + x) * 4 + 3];
        assert_eq!(alpha(10, 10), 255);
        assert_eq!(alpha(14, 10), 255);
        assert_eq!(alpha(1, 10), 0);
    }

    #[test]
    fn the_plate_color_is_the_most_common_one_and_only_what_is_drawn_on_it_stays() {
        let plate = bitmap(red_plate_with_white_card);
        let bounds = [0, 0, SIDE, SIDE];
        let colors = plate_colors(&plate, SIDE, bounds).unwrap();
        assert_eq!(colors.0.to_rgba8(), [255, 84, 43, 255]);
        assert_eq!(colors.1.to_rgba8(), [255, 84, 43, 255]);
        let drawn = without_plate(&plate, SIDE, bounds, colors);
        let alpha = |x: usize, y: usize| drawn[(y * SIDE + x) * 4 + 3];
        assert_eq!(alpha(10, 10), 255);
        assert_eq!(alpha(3, 10), 0);
    }

    #[test]
    fn a_dark_mark_on_the_removed_plate_turns_white_and_one_inside_a_card_stays_dark() {
        let ink = [20, 20, 23, 255];
        let plate = bitmap(|x, y| match (x, y) {
            (4, 10) | (11, 10) => ink,
            _ => red_plate_with_white_card(x, y),
        });
        let bounds = [0, 0, SIDE, SIDE];
        let drawn = without_plate(
            &plate,
            SIDE,
            bounds,
            plate_colors(&plate, SIDE, bounds).unwrap(),
        );
        let lit = dark_on_plate_as_white(&plate, &drawn, SIDE);
        let pixel = |x: usize, y: usize| lit[(y * SIDE + x) * 4..][..4].to_vec();
        assert_eq!(pixel(4, 10), [255, 255, 255, 255]);
        assert_eq!(pixel(11, 10), ink);
    }
}
