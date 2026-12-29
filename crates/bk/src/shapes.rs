use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use freya_core::prelude::*;
use freya_engine::prelude::{
    ArcSize, BlendMode, ClipOp, Paint, PaintCap, PaintJoin, PaintStyle, Path as SkPath,
    PathBuilder, PathDirection, PathEffect, PathFillType, RRect, Rect as SkRect, SaveLayerRec,
    SkCorner,
};
use torin::prelude::{Area, Size};

use crate::canvas::{Canvas, CanvasContext};
use crate::elements::forward_element;
use crate::styles::{
    ControlState, CornerStyle, LayoutDirection, Paints, Shape, ShapeStyle, StateValue,
};

// Skia scales radii down to fit the frame, so a capsule or a circle clips with a radius no frame reaches.
pub(crate) const UNBOUNDED: f32 = 16_384.0;

type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Move(Point),
    Line(Point),
    Curve(Point, Point, Point),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
enum Outline {
    Rounded(Shape),
    Ellipse,
    Path(Vec<Segment>),
}

impl Outline {
    fn path(&self, width: f32, height: f32) -> SkPath {
        match self {
            Self::Rounded(shape) => rounded_path(*shape, width, height),
            Self::Ellipse => PathBuilder::new()
                .add_oval(SkRect::from_xywh(0.0, 0.0, width, height), None, None)
                .detach(),
            Self::Path(segments) => segments
                .iter()
                .fold(PathBuilder::new(), |mut path, segment| {
                    match *segment {
                        Segment::Move(to) => path.move_to(to),
                        Segment::Line(to) => path.line_to(to),
                        Segment::Curve(to, first, second) => path.cubic_to(first, second, to),
                        Segment::Close => path.close(),
                    };
                    path
                })
                .detach(),
        }
    }

    // The outline that a border of `by` on each side leaves inside, with the corner that stays concentric.
    fn inset(&self, by: f32) -> Self {
        match self {
            Self::Rounded(Shape::RoundedRectangle { radius, style }) => {
                Self::Rounded(Shape::RoundedRectangle {
                    radius: (radius - by).max(0.0),
                    style: *style,
                })
            }
            other => other.clone(),
        }
    }
}

fn rounded_path(shape: Shape, width: f32, height: f32) -> SkPath {
    let corner = shape.corner_radius(width, height, LayoutDirection::LeftToRight);
    let frame = if shape == Shape::Circle {
        let side = width.min(height);
        SkRect::from_xywh((width - side) / 2.0, (height - side) / 2.0, side, side)
    } else {
        SkRect::from_xywh(0.0, 0.0, width, height)
    };
    let round = |radius: f32| (radius, radius).into();
    let rrect = RRect::new_rect_radii(
        frame,
        &[
            round(corner.top_left()),
            round(corner.top_right()),
            round(corner.bottom_right()),
            round(corner.bottom_left()),
        ],
    );
    if corner.smoothing() > 0.0 {
        continuous_path(&rrect, corner.smoothing())
    } else {
        PathBuilder::new().add_rrect(rrect, None, None).detach()
    }
}

// Core Animation shortens the tail along each side by that side's own length; Freya's `smoothed_path` cuts both by the shorter one (docs/research/macos-corners.md).
fn continuous_path(rrect: &RRect, smoothing: f32) -> SkPath {
    let (width, height) = (rrect.width(), rrect.height());
    let corners = [
        (SkCorner::UpperLeft, (0.0, 0.0), true),
        (SkCorner::UpperRight, (width, 0.0), false),
        (SkCorner::LowerRight, (width, height), true),
        (SkCorner::LowerLeft, (0.0, height), false),
    ];
    let inward = |edge: f32, by: f32| if edge > 0.0 { edge - by } else { by };
    let mut path = PathBuilder::new();
    path.move_to((0.0, height / 2.0));
    for (corner, (x, y), enters_upright) in corners {
        let radius = rrect.radii(corner).x.min(width.min(height) / 2.0);
        let tail = |upright: bool| {
            let side = if upright { height } else { width };
            corner_tail(radius, side, smoothing).map(|(along, depth)| {
                let (across, down) = if upright {
                    (depth, along)
                } else {
                    (along, depth)
                };
                (inward(x, across), inward(y, down))
            })
        };
        let (enter, leave) = (tail(enters_upright), tail(!enters_upright));
        path.line_to(enter[0])
            .cubic_to(enter[1], enter[2], enter[3])
            .r_arc_to(
                (radius, radius),
                0.0,
                ArcSize::Small,
                PathDirection::CW,
                (leave[3].0 - enter[3].0, leave[3].1 - enter[3].1),
            )
            .cubic_to(leave[2], leave[1], leave[0]);
    }
    path.close().detach()
}

// From a straight side into the arc of a corner: distances along the side and away from it.
fn corner_tail(radius: f32, side: f32, smoothing: f32) -> [Point; 4] {
    let reach = side / 2.0;
    let start = ((1.0 + smoothing) * radius).min(reach);
    let room = (2.0 * (1.0 - radius / reach)).clamp(0.0, 1.0);
    let angle = std::f32::consts::FRAC_PI_4 * smoothing * room;
    let bend = radius * (1.0 - (angle / 2.0).tan());
    [
        (start, 0.0),
        (bend + (start - bend) / 3.0, 0.0),
        (bend, 0.0),
        (radius * (1.0 - angle.sin()), radius * (1.0 - angle.cos())),
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeStyle {
    pub line_width: f32,
    pub line_cap: LineCap,
    pub line_join: LineJoin,
}

impl StrokeStyle {
    fn paint(&self, paint: &mut Paint) {
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(self.line_width);
        paint.set_stroke_cap(match self.line_cap {
            LineCap::Butt => PaintCap::Butt,
            LineCap::Round => PaintCap::Round,
            LineCap::Square => PaintCap::Square,
        });
        paint.set_stroke_join(match self.line_join {
            LineJoin::Miter => PaintJoin::Miter,
            LineJoin::Round => PaintJoin::Round,
            LineJoin::Bevel => PaintJoin::Bevel,
        });
    }
}

#[derive(Clone)]
struct Drawing {
    outline: Outline,
    fill: Option<Fill>,
    stroke: Option<(Fill, StrokeStyle)>,
    trim: (f32, f32),
}

fn fill_of(style: ShapeStyle) -> Fill {
    Paints::current(ControlState::default()).fill(&StateValue::new(style))
}

// A gradient or backdrop is a render callback that fills everything; the path's coverage keeps part of it.
fn ink(
    context: &mut CanvasContext,
    path: &SkPath,
    fill: &Fill,
    stroke: Option<&StrokeStyle>,
    trim: (f32, f32),
) {
    let size = (context.width, context.height);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if let Some(stroke) = stroke {
        stroke.paint(&mut paint);
    }
    if trim != (0.0, 1.0) {
        paint.set_path_effect(PathEffect::trim(trim.0, trim.1, None));
    }
    let Fill::Callback(callback) = fill else {
        fill.apply_to_paint(&mut paint, Area::new((0.0, 0.0).into(), size.into()));
        context.canvas.draw_path(path, &paint);
        return;
    };
    context.canvas.save_layer(&SaveLayerRec::default());
    context.canvas.draw_path(path, &paint);
    let mut within = Paint::default();
    within.set_blend_mode(BlendMode::SrcIn);
    context
        .canvas
        .save_layer(&SaveLayerRec::default().paint(&within));
    callback.call(&mut FillRenderContext {
        target: RenderTarget::Background {
            canvas: context.canvas,
            font_collection: &mut *context.fonts,
        },
        scale_factor: f64::from(context.scale),
        origin: (0.0, 0.0).into(),
        size: size.into(),
        text_style_state: &TextStyleState::default(),
    });
    context.canvas.restore();
    context.canvas.restore();
}

impl Drawing {
    fn revision(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        format!("{:?}", self.outline).hash(&mut hasher);
        self.fill.hash(&mut hasher);
        self.stroke
            .as_ref()
            .map(|(fill, stroke)| {
                (
                    fill,
                    stroke.line_width.to_bits(),
                    stroke.line_cap,
                    stroke.line_join,
                )
            })
            .hash(&mut hasher);
        (self.trim.0.to_bits(), self.trim.1.to_bits()).hash(&mut hasher);
        hasher.finish()
    }

    fn canvas(&self) -> Canvas {
        let drawing = self.clone();
        Canvas::new(self.revision(), move |context| drawing.paint(context))
    }

    fn paint(&self, context: &mut CanvasContext) {
        let (width, height) = (context.width, context.height);
        if let Some(fill) = &self.fill {
            ink(
                context,
                &self.outline.path(width, height),
                fill,
                None,
                self.trim,
            );
        }
        if let Some((ink_fill, stroke)) = &self.stroke {
            let line_width = stroke.line_width;
            // A path keeps its own coordinates; the others sit inside the frame, which the canvas clips to.
            let inset = if matches!(self.outline, Outline::Path(_)) {
                0.0
            } else {
                line_width / 2.0
            };
            let path = self
                .outline
                .inset(inset)
                .path(width - 2.0 * inset, height - 2.0 * inset)
                .with_offset((inset, inset));
            ink(context, &path, ink_fill, Some(stroke), self.trim);
        }
    }
}

fn frame_of(drawing: &Drawing) -> Rect {
    rect()
        .width(Size::fill())
        .height(Size::fill())
        .child(drawing.canvas())
}

macro_rules! shape_view {
    ($name:ident, $stroke:ident) => {
        #[derive(Clone)]
        pub struct $name(Rect, Drawing);

        forward_element!($name);

        impl $name {
            fn of(outline: Outline) -> Self {
                let drawing = Drawing {
                    outline,
                    fill: None,
                    stroke: None,
                    trim: (0.0, 1.0),
                };
                Self(frame_of(&drawing), drawing)
            }

            fn drawn(self, drawing: Drawing) -> Self {
                let mut frame = self.0;
                *frame.children_mut() = vec![drawing.canvas().into()];
                Self(frame, drawing)
            }

            pub fn fill(self, style: ShapeStyle) -> Self {
                let drawing = Drawing {
                    fill: Some(fill_of(style)),
                    ..self.1.clone()
                };
                self.drawn(drawing)
            }

            pub fn $stroke(self, style: ShapeStyle, line_width: f32) -> Self {
                self.stroked(
                    style,
                    StrokeStyle {
                        line_width,
                        line_cap: LineCap::Butt,
                        line_join: LineJoin::Miter,
                    },
                )
            }

            fn stroked(self, style: ShapeStyle, stroke: StrokeStyle) -> Self {
                let drawing = Drawing {
                    stroke: Some((fill_of(style), stroke)),
                    ..self.1.clone()
                };
                self.drawn(drawing)
            }

            pub fn trim(self, from: f32, to: f32) -> Self {
                let drawing = Drawing {
                    trim: (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0)),
                    ..self.1.clone()
                };
                self.drawn(drawing)
            }
        }
    };
}

macro_rules! unit_shape {
    ($name:ident, $outline:expr) => {
        impl $name {
            pub fn new() -> Self {
                Self::of($outline)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

shape_view!(Rectangle, stroke_border);
shape_view!(RoundedRectangle, stroke_border);
shape_view!(Capsule, stroke_border);
shape_view!(Circle, stroke_border);
shape_view!(Ellipse, stroke_border);
shape_view!(Path, stroke);

unit_shape!(Rectangle, Outline::Rounded(Shape::Rectangle));
unit_shape!(Capsule, Outline::Rounded(Shape::Capsule));
unit_shape!(Circle, Outline::Rounded(Shape::Circle));
unit_shape!(Ellipse, Outline::Ellipse);
unit_shape!(Path, Outline::Path(Vec::new()));

impl RoundedRectangle {
    pub fn new(corner_radius: f32) -> Self {
        Self::of(Outline::Rounded(Shape::RoundedRectangle {
            radius: corner_radius,
            style: CornerStyle::Continuous,
        }))
    }
}

impl Path {
    fn with(self, segment: Segment) -> Self {
        let mut segments = match &self.1.outline {
            Outline::Path(segments) => segments.clone(),
            _ => Vec::new(),
        };
        segments.push(segment);
        let drawing = Drawing {
            outline: Outline::Path(segments),
            ..self.1.clone()
        };
        self.drawn(drawing)
    }

    pub fn move_to(self, to: Point) -> Self {
        self.with(Segment::Move(to))
    }

    pub fn add_line(self, to: Point) -> Self {
        self.with(Segment::Line(to))
    }

    pub fn add_curve(self, to: Point, control1: Point, control2: Point) -> Self {
        self.with(Segment::Curve(to, control1, control2))
    }

    pub fn close_subpath(self) -> Self {
        self.with(Segment::Close)
    }

    pub fn stroke_style(self, style: ShapeStyle, stroke: StrokeStyle) -> Self {
        self.stroked(style, stroke)
    }
}

pub trait ShapeModifiers: DecorationExt + EffectExt + Sized {
    fn clip_shape(mut self, shape: Shape) -> Self {
        let continuous = matches!(
            shape,
            Shape::RoundedRectangle {
                style: CornerStyle::Continuous,
                ..
            }
        );
        let background = &mut self.style_mut().background;
        if continuous && *background != Fill::default() {
            *background = clipped_fill(std::mem::take(background), shape);
        }
        self.corner_radius(shape.corner_radius(UNBOUNDED, UNBOUNDED, LayoutDirection::LeftToRight))
            .overflow(Overflow::Clip)
    }
}

impl<T: DecorationExt + EffectExt> ShapeModifiers for T {}

// Freya fills its own `smoothed_path`; where its tails do not fit, the fill leaves out what that path has over the continuous corner.
fn clipped_fill(fill: Fill, shape: Shape) -> Fill {
    Fill::Callback(RenderCallback::new(
        move |context: &mut FillRenderContext| {
            let size = context.size;
            if let RenderTarget::Background { canvas, .. } = &context.target {
                let corner =
                    shape.corner_radius(size.width, size.height, LayoutDirection::LeftToRight);
                let radius = corner.top_left();
                if (1.0 + corner.smoothing()) * radius > size.width.min(size.height) / 2.0 {
                    let frame = SkRect::from_wh(size.width, size.height);
                    let mut excess = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
                    excess.add_path(
                        &corner.smoothed_path(RRect::new_rect_xy(frame, radius, radius)),
                        None,
                    );
                    excess.add_path(&rounded_path(shape, size.width, size.height), None);
                    canvas.clip_path(&excess.detach(), ClipOp::Difference, true);
                }
            }
            match &fill {
                Fill::Callback(callback) => callback.call(context),
                fill => {
                    let mut paint = Paint::default();
                    fill.apply_to_paint(&mut paint, Area::from_size(size));
                    context.set_paint(&paint);
                }
            }
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn continuous(radius: f32) -> Shape {
        Shape::RoundedRectangle {
            radius,
            style: CornerStyle::Continuous,
        }
    }

    // The edge of a CALayer with `cornerCurve = .continuous`, drawn by CARenderer at 8x on macOS 27.3.
    #[test]
    fn a_corner_that_nearly_fills_a_side_keeps_its_tail_along_the_other() {
        let path = rounded_path(continuous(26.0), 100.0, 60.0);
        for (y, start) in [(0.19, 30.0), (0.44, 24.9), (0.94, 20.8), (5.06, 10.6)] {
            for (x, inside) in [(start - 0.9, false), (start + 0.9, true)] {
                for at in [(x, y), (100.0 - x, y), (x, 60.0 - y), (100.0 - x, 60.0 - y)] {
                    assert_eq!(path.contains(at), inside, "{at:?}");
                }
            }
        }
    }

    #[cfg(feature = "testing")]
    #[test]
    fn clip_shape_keeps_a_background_to_the_kits_corner() {
        use freya_engine::prelude::{Color as SkColor, Image, raster_n32_premul};
        let clipped = || {
            rect().expanded().background((255, 255, 255)).child(
                rect()
                    .width(Size::px(100.0))
                    .height(Size::px(60.0))
                    .background((0, 0, 0))
                    .clip_shape(continuous(26.0)),
            )
        };
        let (mut window, ()) =
            freya_testing::TestingRunner::new(clipped, (400.0, 240.0).into(), |_| {}, 4.0);
        window.sync_and_update();
        let image = Image::from_encoded(window.render()).expect("a picture");
        let mut surface = raster_n32_premul(image.dimensions()).expect("a surface");
        surface.canvas().draw_image(image, (0, 0), None);
        let pixels = surface.peek_pixels().expect("pixels");
        let color = |x: i32, y: i32| pixels.get_color((x, y));
        assert_eq!(color(108, 0), SkColor::WHITE);
        assert_eq!(color(180, 0), SkColor::BLACK);
        assert_eq!(color(200, 120), SkColor::BLACK);
    }

    #[test]
    fn a_corner_with_room_on_both_sides_is_freyas() {
        let kit = rounded_path(continuous(12.0), 100.0, 60.0);
        let rrect = RRect::new_rect_xy(SkRect::from_xywh(0.0, 0.0, 100.0, 60.0), 12.0, 12.0);
        let freya = crate::style::continuous_corner(12.0).smoothed_path(rrect);
        for step in 0..400 {
            let at = ((step % 20) as f32 + 0.5, (step / 20) as f32 + 0.5);
            assert_eq!(kit.contains(at), freya.contains(at), "{at:?}");
        }
    }
}
