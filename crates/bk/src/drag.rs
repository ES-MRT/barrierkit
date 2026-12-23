use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

pub use ctdesign::DRAG;
use ctdesign::{Font, Rgba};
use freya_core::elements::image::SamplingMode;
use freya_core::integration::default_fonts;
use freya_core::prelude::*;
use freya_engine::prelude::{
    AlphaType, ColorType, FontStyle, ImageInfo, Paint, Paragraph, ParagraphBuilder, ParagraphStyle,
    RRect, SkColor, SkData, SkImage, SkRect, Slant, Surface, TextStyle, Width, raster_from_data,
    raster_n32_premul,
};
use torin::prelude::CursorPoint;

use crate::theme::color;

pub const URI_LIST: &str = "text/uri-list";

#[derive(Clone, Debug, PartialEq)]
pub enum DragPayload {
    Files(Vec<PathBuf>),
    Text(String),
    /// Rich text: the markup and the plain text a reader that does not take it gets.
    Html {
        text: String,
        html: String,
    },
    /// A PNG file's bytes.
    Image(Vec<u8>),
}

/// How a drag the app started ended, as AppKit's `draggingSession:endedAtPoint:operation:`: what the place it landed
/// on did with it, and where in the window, when the system says (Wayland tells the source no place).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragEnd {
    pub operation: DragOperation,
    pub location: Option<(f64, f64)>,
}

/// What a drop did with a drag, as AppKit's `NSDragOperation` and Wayland's `dnd_action`; `None` when nothing took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragOperation {
    None,
    Copy,
    Move,
    Link,
}

// One operation from the flags a system reports: a move wins over a copy, a copy over a link.
pub(crate) fn operation_of(copied: bool, moved: bool, linked: bool) -> DragOperation {
    match (moved, copied, linked) {
        (true, ..) => DragOperation::Move,
        (false, true, _) => DragOperation::Copy,
        (false, false, true) => DragOperation::Link,
        (false, false, false) => DragOperation::None,
    }
}

// A drag's end runs on the system's thread of events, outside Freya's: the callback waits for the runner's next turn.
pub(crate) type DragEnding = Rc<dyn Fn(DragEnd)>;

#[derive(Clone)]
pub(crate) struct StartDrag {
    pub(crate) payload: DragPayload,
    pub(crate) picture: Option<DragPicture>,
    /// A sidebar row's drag: no other app may take it, so a drop outside ends it untaken, as Finder's removes the row.
    pub(crate) reference: bool,
    pub(crate) on_end: Option<DragEnding>,
}

impl StartDrag {
    pub(crate) fn new(payload: DragPayload, picture: Option<DragPicture>) -> Self {
        Self {
            payload,
            picture,
            reference: false,
            on_end: None,
        }
    }
}

/// One item of a drag's picture, from the pointer, as the view draws it selected: the icon's left,
/// top and side, the name's lines with their widths, and the backing behind them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DragTile {
    pub(crate) icon: (f32, f32, f32),
    pub(crate) image: Option<Bytes>,
    pub(crate) lines: Vec<(String, f32)>,
    pub(crate) backing: (f32, f32, f32, f32),
}

/// Finder's drag picture: each dragged item's icon and name where the view draws them, at
/// `DRAG.picture_opacity`, and a count badge by the pointer when there are several.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DragPicture {
    pub(crate) tiles: Vec<DragTile>,
    pub(crate) font: Font,
    pub(crate) backing: Rgba,
    pub(crate) ink: Rgba,
    pub(crate) radius: f32,
    pub(crate) badge: Rgba,
}

// A left, top, width and height in points.
pub(crate) type Area = (f32, f32, f32, f32);
// A square icon: its side in pixels and its premultiplied RGBA.
pub(crate) type Icon = (i32, Vec<u8>);

impl DragPicture {
    // `image` alone, `side` points on each side, its center on the pointer.
    fn image(image: Bytes, side: f32) -> Self {
        let corner = -side / 2.0;
        Self {
            tiles: vec![DragTile {
                icon: (corner, corner, side),
                image: Some(image),
                lines: Vec::new(),
                backing: (corner, corner, 0.0, 0.0),
            }],
            font: DRAG.badge_font,
            backing: Rgba::TRANSPARENT,
            ink: Rgba::TRANSPARENT,
            radius: 0.0,
            badge: Rgba::TRANSPARENT,
        }
    }

    fn badge_area(&self) -> Option<Area> {
        let side = DRAG.badge_size;
        (self.tiles.len() > 1).then_some((
            DRAG.badge_x - side / 2.0,
            DRAG.badge_y - side / 2.0,
            side,
            side,
        ))
    }

    /// The picture's left, top, width and height from the pointer.
    pub(crate) fn bounds(&self) -> Area {
        let areas = self
            .tiles
            .iter()
            .flat_map(|tile| {
                [
                    (tile.icon.0, tile.icon.1, tile.icon.2, tile.icon.2),
                    tile.backing,
                ]
            })
            .chain(self.badge_area());
        let (left, top, right, bottom) = areas.fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(left, top, right, bottom), (x, y, width, height)| {
                (
                    left.min(x),
                    top.min(y),
                    right.max(x + width),
                    bottom.max(y + height),
                )
            },
        );
        (left, top, right - left, bottom - top)
    }

    /// The picture drawn at `scale` pixels a point, with `icons[i]` (a square's side in pixels and
    /// its premultiplied RGBA) in tile `i`'s square when the tile has no image, and its bounds from
    /// the pointer.
    pub(crate) fn raster(&self, icons: &[Option<Icon>], scale: f32) -> Option<(Surface, Area)> {
        let (left, top, width, height) = self.bounds();
        let size = (
            (width * scale).ceil() as i32,
            (height * scale).ceil() as i32,
        );
        let mut surface = raster_n32_premul(size)?;
        let canvas = surface.canvas();
        canvas.clear(SkColor::TRANSPARENT);
        canvas.scale((scale, scale));
        canvas.translate((-left, -top));
        canvas.save_layer_alpha_f(None, DRAG.picture_opacity);
        let line = self.font.line_height as f32;
        for (tile, icon) in self.tiles.iter().zip(icons) {
            let (x, y, side) = tile.icon;
            let previewed = tile.image.as_ref().and_then(|bytes| {
                SkImage::from_encoded(SkData::new_copy(bytes))
                    .or_else(|| crate::symbol::rasterize_svg(bytes, (side * scale).ceil() as u32))
            });
            if let Some(image) = previewed.or_else(|| {
                icon.as_ref().and_then(|(pixels, rgba)| {
                    let info = ImageInfo::new(
                        (*pixels, *pixels),
                        ColorType::RGBA8888,
                        AlphaType::Premul,
                        None,
                    );
                    raster_from_data(&info, SkData::new_copy(rgba), *pixels as usize * 4)
                })
            }) {
                let sampling = SamplingMode::Mitchell.sampling_options();
                let square = SkRect::from_xywh(x, y, side, side);
                canvas.draw_image_rect_with_sampling_options(
                    &image,
                    None,
                    square,
                    sampling,
                    &Paint::default(),
                );
            }
            let (x, y, width, height) = tile.backing;
            let mut fill = Paint::default();
            fill.set_anti_alias(true).set_color(color(self.backing));
            let rounded = RRect::new_rect_xy(
                SkRect::from_xywh(x, y, width, height),
                self.radius,
                self.radius,
            );
            canvas.draw_rrect(rounded, &fill);
            let text_top = y + (height - tile.lines.len() as f32 * line) / 2.0;
            for (index, (text, text_width)) in tile.lines.iter().enumerate() {
                let at = (
                    x + (width - text_width) / 2.0,
                    text_top + index as f32 * line,
                );
                paragraph(text, self.font, self.ink).paint(canvas, at);
            }
        }
        canvas.restore();
        if let Some((x, y, side, _)) = self.badge_area() {
            let mut fill = Paint::default();
            fill.set_anti_alias(true).set_color(color(self.badge));
            canvas.draw_circle((x + side / 2.0, y + side / 2.0), side / 2.0, &fill);
            let count = self.tiles.len().to_string();
            let face = DRAG.badge_font;
            let count_width = crate::menu::measure_face(&count, face);
            let at = (
                x + (side - count_width) / 2.0,
                y + (side - face.line_height as f32) / 2.0,
            );
            paragraph(&count, face, self.ink).paint(canvas, at);
        }
        Some((surface, (left, top, width, height)))
    }
}

// One line in `face`, laid out as the kit's text draws it.
fn paragraph(text: &str, face: Font, ink: Rgba) -> Paragraph {
    let size = face.size as f32;
    let (family, spacing) = crate::fonts::optical(crate::fonts::system_family(face.family), size);
    let families: Vec<Cow<'static, str>> = std::iter::once(family).chain(default_fonts()).collect();
    let mut style = TextStyle::default();
    style
        .set_font_size(size)
        .set_font_style(FontStyle::new(
            i32::from(face.weight).into(),
            Width::NORMAL,
            Slant::Upright,
        ))
        .set_font_families(&families)
        .set_color(color(ink))
        .set_height_override(true)
        .set_half_leading(true)
        .set_height(face.line_height as f32 / size);
    if let Some(spacing) = spacing {
        style.set_letter_spacing(spacing);
    }
    let mut paragraph_style = ParagraphStyle::default();
    paragraph_style.set_text_style(&style);
    let mut builder = ParagraphBuilder::new(&paragraph_style, crate::fonts::collection());
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout(f32::MAX);
    paragraph
}

#[derive(Clone, Copy)]
pub struct DragSource {
    origin: State<Option<CursorPoint>>,
}

pub fn use_drag_source() -> DragSource {
    DragSource {
        origin: use_state(|| None),
    }
}

impl DragSource {
    pub fn attach(self, element: Rect, payload: impl Fn() -> DragPayload + 'static) -> Rect {
        self.attach_with(element, payload, || None, None)
    }

    /// `attach` with the PNG or SVG bytes the drag shows, `side` points on each side and centered on the pointer.
    /// macOS shows them for `DragPayload::Files`.
    pub fn attach_with_image(
        self,
        element: Rect,
        payload: impl Fn() -> DragPayload + 'static,
        image: impl Fn() -> Option<Bytes> + 'static,
        side: f32,
    ) -> Rect {
        let picture = move || image().map(|image| DragPicture::image(image, side));
        self.attach_with(element, payload, picture, None)
    }

    // A sidebar row's drag, which hears how it ended.
    pub(crate) fn attach_reference(
        self,
        element: Rect,
        payload: impl Fn() -> DragPayload + 'static,
        on_end: Callback<DragEnd, ()>,
    ) -> Rect {
        let timers = crate::platform::Timers::get();
        let ending: DragEnding = Rc::new(move |end| {
            let on_end = on_end.clone();
            timers.after(Duration::ZERO, move || on_end.call(end));
        });
        self.attach_with(element, payload, || None, Some(ending))
    }

    fn attach_with(
        self,
        element: Rect,
        payload: impl Fn() -> DragPayload + 'static,
        picture: impl Fn() -> Option<DragPicture> + 'static,
        on_end: Option<DragEnding>,
    ) -> Rect {
        let mut origin = self.origin;
        let runtime = crate::platform::KitSender::get();
        element
            .on_pointer_down(move |event: Event<PointerEventData>| {
                if event.is_primary() {
                    origin.set(Some(event.global_location()));
                }
            })
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let Some(start) = *origin.peek() else {
                    return;
                };
                if (event.global_location() - start).length() as f32 > DRAG.threshold {
                    origin.set(None);
                    runtime.send(StartDrag {
                        payload: payload(),
                        picture: picture(),
                        reference: on_end.is_some(),
                        on_end: on_end.clone(),
                    });
                }
            })
            .on_global_pointer_up(move |_| {
                if origin.peek().is_some() {
                    origin.set(None);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_alone_centers_on_the_pointer_without_name_or_badge() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#;
        let picture = DragPicture::image(Bytes::from_static(svg.as_bytes()), 48.0);
        assert_eq!(picture.bounds(), (-24.0, -24.0, 48.0, 48.0));
        let (raster, _) = picture.raster(&[None], 2.0).unwrap();
        assert_eq!((raster.width(), raster.height()), (96, 96));
    }

    fn tile(left: f32, top: f32) -> DragTile {
        DragTile {
            icon: (left, top, 64.0),
            image: None,
            lines: vec![("a.txt".into(), 30.0)],
            backing: (left + 13.0, top + 70.0, 38.0, 17.0),
        }
    }

    #[test]
    fn a_drag_picture_holds_its_tiles_and_a_badge_only_for_several_items() {
        let picture = DragPicture {
            tiles: vec![tile(-32.0, -40.0)],
            font: ctdesign::CALLOUT,
            backing: Rgba::TRANSPARENT,
            ink: Rgba::TRANSPARENT,
            radius: 4.0,
            badge: Rgba::TRANSPARENT,
        };
        assert_eq!(picture.bounds(), (-32.0, -40.0, 64.0, 87.0));
        let several = DragPicture {
            tiles: vec![tile(-32.0, -40.0), tile(80.0, -40.0)],
            ..picture
        };
        let badge = DRAG.badge_y + DRAG.badge_size / 2.0;
        assert_eq!(
            several.bounds(),
            (-32.0, -40.0, 176.0, 87.0f32.max(badge + 40.0))
        );
    }
}
