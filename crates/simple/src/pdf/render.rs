use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, Color4f, ColorType, EncodedImageFormat,
    FilterMode, Image, ImageInfo, M44, Matrix, MipmapMode, Paint, PaintCap, PaintJoin, PaintStyle,
    PathBuilder, PathEffect, PathFillType, Picture, PictureRecorder, Point, Rect, SamplingOptions,
    Shader, TileMode, gradient, surfaces,
};

use crate::pdf::Error;
use crate::pdf::PageNode;
use crate::pdf::color::ColorSpace;
use crate::pdf::content::{Operation, Operations};
use crate::pdf::file::File;
use crate::pdf::filter::decode;
use crate::pdf::font::{Font, Glyph};
use crate::pdf::function::Function;
use crate::pdf::image;
use crate::pdf::layout::{self, TextLayout};
use crate::pdf::limits::{MAX_DECODED, MAX_FORM_DEPTH, MAX_OPERATORS, MAX_STATES};
use crate::pdf::object::{Dict, Object, Stream};
use crate::pdf::text::{Budget, TextFont};
use crate::pdf::tiles::{CancelToken, TILE_SIDE, Tile};

const GRADIENT_STOPS: usize = 64;

/// Renders `node` on white, its longer side `size` pixels, and encodes it as PNG.
pub(crate) fn thumbnail(file: &File, node: &PageNode, size: u32) -> Result<Vec<u8>, Error> {
    let (shown_width, shown_height) = page_size(node);
    let scale = size as f32 / shown_width.max(shown_height);
    let pixels = |extent: f32| ((extent * scale).round() as i32).max(1);
    let mut surface = surfaces::raster_n32_premul((pixels(shown_width), pixels(shown_height)))
        .ok_or(Error::Limit("image size"))?;
    let canvas = surface.canvas();
    canvas.clear(Color::WHITE);
    let shared = Shared::new(file);
    let content = page_content(file, &node.dict);
    let mut interpreter = Interpreter::new(
        &shared,
        canvas,
        device(node, scale),
        node.resources.clone(),
        0,
    );
    interpreter.run(&content)?;
    interpreter.annotations(&node.dict)?;
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .ok_or(Error::Damaged)?;
    Ok(png.as_bytes().to_vec())
}

/// `node` drawn once on white at one unit per point from its top-left corner, to raster at any scale; `cancel`
/// stops it.
pub(crate) fn record(file: &File, node: &PageNode, cancel: CancelToken) -> Result<Picture, Error> {
    let (width, height) = page_size(node);
    let mut recorder = PictureRecorder::new();
    // With a bounding box hierarchy, a tile replays only what touches it.
    let canvas = recorder.begin_recording(Rect::from_wh(width, height), true);
    canvas.draw_color(Color::WHITE, BlendMode::Src);
    let mut shared = Shared::new(file);
    shared.cancel = Some(cancel);
    let mut interpreter = Interpreter::new(
        &shared,
        canvas,
        device(node, 1.0),
        node.resources.clone(),
        0,
    );
    interpreter.run(&page_content(file, &node.dict))?;
    interpreter.annotations(&node.dict)?;
    recorder
        .finish_recording_as_picture(None)
        .ok_or(Error::Damaged)
}

/// The tile `column`, `row` of a recorded page of `size` points at `scale` pixels per point.
pub(crate) fn tile(
    picture: &Picture,
    size: (f32, f32),
    scale: f32,
    column: u32,
    row: u32,
) -> Option<Tile> {
    let (x, y) = (
        column as f32 * TILE_SIDE as f32,
        row as f32 * TILE_SIDE as f32,
    );
    let side = |points: f32, start: f32| {
        ((points * scale).ceil() - start).clamp(0.0, TILE_SIDE as f32) as u32
    };
    let (width, height) = (side(size.0, x), side(size.1, y));
    if width == 0 || height == 0 {
        return None;
    }
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut surface = surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.clear(Color::WHITE);
    canvas.translate((-x, -y));
    canvas.scale((scale, scale));
    canvas.draw_picture(picture, None, None);
    let mut rgba = vec![0; width as usize * height as usize * 4];
    surface
        .read_pixels(&info, &mut rgba, width as usize * 4, (0, 0))
        .then_some(Tile {
            width,
            height,
            rgba,
        })
}

/// The text of `node` with the bounds of each character, in points from the page's top-left corner.
pub(crate) fn text_layout(file: &File, node: &PageNode) -> Result<TextLayout, Error> {
    let mut surface = surfaces::raster_n32_premul((1, 1)).ok_or(Error::Damaged)?;
    let mut shared = Shared::new(file);
    shared.layout = Some(RefCell::new(Layout {
        text: TextLayout::default(),
        fonts: HashMap::new(),
        decoded: Budget(MAX_DECODED),
    }));
    let content = page_content(file, &node.dict);
    Interpreter::new(
        &shared,
        surface.canvas(),
        device(node, 1.0),
        node.resources.clone(),
        0,
    )
    .run(&content)?;
    Ok(shared
        .layout
        .map(|layout| layout.into_inner().text)
        .unwrap_or_default())
}

// The crop box, or the media box when the crop box is degenerate: its corners.
fn page_box(node: &PageNode) -> [f32; 4] {
    let [mx0, my0, mx1, my1] = node.media;
    let [x0, y0, x1, y1] = node.crop.map_or(node.media, |[cx0, cy0, cx1, cy1]| {
        [cx0.max(mx0), cy0.max(my0), cx1.min(mx1), cy1.min(my1)]
    });
    if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
        node.media
    } else {
        [x0, y0, x1, y1]
    }
}

fn rotation(node: &PageNode) -> i64 {
    node.rotate.rem_euclid(360) / 90 * 90
}

/// The page's width and height in points as shown, after its rotation.
pub(crate) fn page_size(node: &PageNode) -> (f32, f32) {
    let [x0, y0, x1, y1] = page_box(node);
    let (width, height) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    if rotation(node) % 180 == 0 {
        (width, height)
    } else {
        (height, width)
    }
}

/// PDF user space to `scale` pixels per point from the top-left corner of the page as shown.
fn device(node: &PageNode, s: f32) -> Matrix {
    let [x0, y0, x1, y1] = page_box(node);
    match rotation(node) {
        90 => Matrix::new_all(0.0, s, -s * y0, s, 0.0, -s * x0, 0.0, 0.0, 1.0),
        180 => Matrix::new_all(-s, 0.0, s * x1, 0.0, s, -s * y0, 0.0, 0.0, 1.0),
        270 => Matrix::new_all(0.0, -s, s * y1, -s, 0.0, s * x1, 0.0, 0.0, 1.0),
        _ => Matrix::new_all(s, 0.0, -s * x0, 0.0, -s, s * y1, 0.0, 0.0, 1.0),
    }
}

fn page_content(file: &File, page: &Dict) -> Vec<u8> {
    let streams = match file.get(page, b"Contents") {
        Some(Object::Array(items)) => items.iter().map(|item| file.resolve(item)).collect(),
        Some(single) => vec![single],
        None => Vec::new(),
    };
    let mut content = Vec::new();
    for stream in streams.iter().filter_map(Object::stream) {
        if let Ok(data) = decode(&stream.dict, &stream.data, Some(file)) {
            // Each stream is capped, but a page can list the same one many times.
            if content.len() + data.len() > MAX_DECODED {
                break;
            }
            content.extend_from_slice(&data);
            content.push(b'\n');
        }
    }
    content
}

struct Shared<'f> {
    file: &'f File<'f>,
    fonts: RefCell<HashMap<u32, Option<Rc<Font>>>>,
    images: RefCell<HashMap<u32, Option<Image>>>,
    operators: Cell<u64>,
    hidden: HashSet<u32>,
    layout: Option<RefCell<Layout>>,
    cancel: Option<CancelToken>,
}

/// What `text_layout` gathers: the text so far and each font's Unicode mapping.
struct Layout {
    text: TextLayout,
    fonts: HashMap<u32, Option<Rc<LayoutFont>>>,
    decoded: Budget,
}

/// A font's Unicode mapping and the em box its glyphs fill, from its descriptor's `Descent` and `Ascent`.
struct LayoutFont {
    text: TextFont,
    descent: f32,
    ascent: f32,
}

impl LayoutFont {
    fn load(file: &File, dict: &Dict, decoded: &mut Budget) -> Self {
        let descriptor = file.get(dict, b"FontDescriptor").or_else(|| {
            let descendant = file.get(dict, b"DescendantFonts")?;
            let first = file.resolve(descendant.array()?.first()?);
            file.get(first.dict()?, b"FontDescriptor")
        });
        let metric = |key: &[u8], default: f32| {
            descriptor
                .as_ref()
                .and_then(Object::dict)
                .and_then(|descriptor| file.get(descriptor, key))
                .and_then(|value| value.float())
                .filter(|value| *value != 0.0 && value.abs() <= 2000.0)
                .map_or(default, |value| value / 1000.0)
        };
        Self {
            text: TextFont::load(file, dict, decoded),
            descent: metric(b"Descent", -0.2),
            ascent: metric(b"Ascent", 0.8),
        }
    }
}

impl<'f> Shared<'f> {
    fn new(file: &'f File<'f>) -> Self {
        file.restart_clock();
        let hidden = (|| {
            let catalog = file.catalog()?;
            let properties = file.get(catalog.dict()?, b"OCProperties")?;
            let defaults = file.get(properties.dict()?, b"D")?;
            let off = file.get(defaults.dict()?, b"OFF")?;
            Some(
                off.array()?
                    .iter()
                    .filter_map(|item| match item {
                        Object::Ref(number, _) => Some(*number),
                        _ => None,
                    })
                    .collect(),
            )
        })()
        .unwrap_or_default();
        Self {
            file,
            fonts: RefCell::default(),
            images: RefCell::default(),
            operators: Cell::new(0),
            hidden,
            layout: None,
            cancel: None,
        }
    }

    fn tick(&self) -> Result<(), Error> {
        let count = self.operators.get() + 1;
        self.operators.set(count);
        if count > MAX_OPERATORS {
            return Err(Error::Limit("operator count"));
        }
        self.file.in_time()?;
        if self.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }

    /// Whether optional content `object` (an OCG or a membership dictionary) is on in the default configuration.
    fn visible(&self, object: Option<&Object>) -> bool {
        match object {
            Some(Object::Ref(number, _)) if self.hidden.contains(number) => false,
            Some(object) => {
                let resolved = self.file.resolve(object);
                let Some(groups) = resolved.dict().and_then(|dict| dict.get(&b"OCGs"[..])) else {
                    return true;
                };
                let on = |group: &Object| match group {
                    Object::Ref(number, _) => !self.hidden.contains(number),
                    _ => true,
                };
                match self.file.resolve(groups) {
                    Object::Array(groups) => groups.is_empty() || groups.iter().any(on),
                    _ => on(groups),
                }
            }
            None => true,
        }
    }
}

#[derive(Clone)]
struct Ink {
    space: Rc<ColorSpace>,
    values: Vec<f32>,
    pattern: Option<Object>,
}

impl Ink {
    fn black() -> Self {
        Self {
            space: Rc::new(ColorSpace::Gray),
            values: vec![0.0],
            pattern: None,
        }
    }

    fn set_space(&mut self, space: ColorSpace) {
        self.values = space.initial();
        self.space = Rc::new(space);
        self.pattern = None;
    }
}

#[derive(Clone)]
struct State {
    ctm: Matrix,
    fill: Ink,
    stroke: Ink,
    line_width: f32,
    cap: PaintCap,
    join: PaintJoin,
    miter: f32,
    dash: (Vec<f32>, f32),
    fill_alpha: f32,
    stroke_alpha: f32,
    blend: BlendMode,
    font: Option<Rc<Font>>,
    text_font: Option<Rc<LayoutFont>>,
    font_size: f32,
    char_spacing: f32,
    word_spacing: f32,
    horizontal_scale: f32,
    leading: f32,
    rise: f32,
    render_mode: i64,
}

impl State {
    fn new(ctm: Matrix) -> Self {
        Self {
            ctm,
            fill: Ink::black(),
            stroke: Ink::black(),
            line_width: 1.0,
            cap: PaintCap::Butt,
            join: PaintJoin::Miter,
            miter: 10.0,
            dash: (Vec::new(), 0.0),
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            blend: BlendMode::SrcOver,
            font: None,
            text_font: None,
            font_size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            render_mode: 0,
        }
    }
}

struct Interpreter<'a, 'f> {
    shared: &'a Shared<'f>,
    canvas: &'a Canvas,
    state: State,
    stack: Vec<State>,
    resources: Object,
    base: Matrix,
    depth: usize,
    path: PathBuilder,
    clip: Option<PathFillType>,
    text: Matrix,
    line: Matrix,
    text_clip: Option<PathBuilder>,
    marked: Vec<bool>,
}

fn numbers(operands: &[Object]) -> Vec<f32> {
    operands.iter().filter_map(Object::float).collect()
}

fn matrix_of(values: &[f32]) -> Option<Matrix> {
    match values {
        [a, b, c, d, e, f] => Some(Matrix::new_all(*a, *c, *e, *b, *d, *f, 0.0, 0.0, 1.0)),
        _ => None,
    }
}

fn finite(matrix: &Matrix) -> bool {
    (0..6).all(|index| matrix[index].is_finite()) && matrix.invert().is_some()
}

fn blend_mode(name: &[u8]) -> BlendMode {
    match name {
        b"Multiply" => BlendMode::Multiply,
        b"Screen" => BlendMode::Screen,
        b"Overlay" => BlendMode::Overlay,
        b"Darken" => BlendMode::Darken,
        b"Lighten" => BlendMode::Lighten,
        b"ColorDodge" => BlendMode::ColorDodge,
        b"ColorBurn" => BlendMode::ColorBurn,
        b"HardLight" => BlendMode::HardLight,
        b"SoftLight" => BlendMode::SoftLight,
        b"Difference" => BlendMode::Difference,
        b"Exclusion" => BlendMode::Exclusion,
        b"Hue" => BlendMode::Hue,
        b"Saturation" => BlendMode::Saturation,
        b"Color" => BlendMode::Color,
        b"Luminosity" => BlendMode::Luminosity,
        _ => BlendMode::SrcOver,
    }
}

impl<'a, 'f> Interpreter<'a, 'f> {
    fn new(
        shared: &'a Shared<'f>,
        canvas: &'a Canvas,
        ctm: Matrix,
        resources: Object,
        depth: usize,
    ) -> Self {
        Self {
            shared,
            canvas,
            state: State::new(ctm),
            stack: Vec::new(),
            resources,
            base: ctm,
            depth,
            path: PathBuilder::new(),
            clip: None,
            text: Matrix::new_identity(),
            line: Matrix::new_identity(),
            text_clip: None,
            marked: Vec::new(),
        }
    }

    fn file(&self) -> &'f File<'f> {
        self.shared.file
    }

    /// An interpreter for a form, a pattern cell or a Type 3 glyph: the current state at `ctm`, its own resources.
    fn child<'b>(&self, canvas: &'b Canvas, ctm: Matrix, resources: Object) -> Interpreter<'b, 'f>
    where
        'a: 'b,
    {
        let mut child = Interpreter::new(self.shared, canvas, ctm, resources, self.depth + 1);
        child.state = State {
            ctm,
            ..self.state.clone()
        };
        child
    }

    fn resource(&self, category: &[u8], name: &[u8]) -> Option<Object> {
        let file = self.file();
        let resources = self.resources.dict()?;
        file.get(file.get(resources, category)?.dict()?, name)
    }

    fn run(&mut self, content: &[u8]) -> Result<(), Error> {
        let saved = self.canvas.save_count();
        let mut result = Ok(());
        for operation in Operations::new(content) {
            result = self.shared.tick().and_then(|()| self.operate(operation));
            if result.is_err() {
                break;
            }
        }
        self.canvas.restore_to_count(saved);
        result
    }

    fn hidden(&self) -> bool {
        self.marked.iter().any(|hidden| *hidden)
    }

    fn apply_matrix(&self, matrix: &Matrix) -> bool {
        if !finite(matrix) {
            return false;
        }
        self.canvas.set_matrix(&M44::from(matrix));
        true
    }

    fn operate(&mut self, operation: Operation) -> Result<(), Error> {
        let (operator, operands) = match operation {
            Operation::InlineImage(dict, data) => {
                if !self.hidden() {
                    let fill = self.fill_color();
                    let resources = self.resources.dict().cloned();
                    if let Ok(pixels) =
                        image::decode(self.file(), &dict, data, resources.as_ref(), fill)
                        && let Some(image) = pixels.image()
                    {
                        self.draw_image(&image);
                    }
                }
                return Ok(());
            }
            Operation::Operator(operator, operands) => (operator, operands),
        };
        let values = numbers(&operands);
        let number = |index: usize| values.get(index).copied().unwrap_or(0.0);
        match operator {
            b"q" => {
                if self.stack.len() >= MAX_STATES {
                    return Err(Error::Limit("saved states"));
                }
                self.stack.push(self.state.clone());
                self.canvas.save();
            }
            b"Q" => {
                if let Some(state) = self.stack.pop() {
                    self.state = state;
                    self.canvas.restore();
                }
            }
            b"cm" => {
                if let Some(matrix) = matrix_of(&values) {
                    self.state.ctm = Matrix::concat(&self.state.ctm, &matrix);
                }
            }
            b"w" => self.state.line_width = number(0).abs(),
            b"J" => {
                self.state.cap = match number(0) as i32 {
                    1 => PaintCap::Round,
                    2 => PaintCap::Square,
                    _ => PaintCap::Butt,
                }
            }
            b"j" => {
                self.state.join = match number(0) as i32 {
                    1 => PaintJoin::Round,
                    2 => PaintJoin::Bevel,
                    _ => PaintJoin::Miter,
                }
            }
            b"M" => self.state.miter = number(0).max(1.0),
            b"d" => {
                let pattern = operands
                    .first()
                    .and_then(Object::array)
                    .map(numbers)
                    .unwrap_or_default();
                self.state.dash = (
                    pattern,
                    operands.get(1).and_then(Object::float).unwrap_or(0.0),
                );
            }
            b"gs" => {
                if let Some(state) = operands
                    .first()
                    .and_then(Object::name)
                    .and_then(|name| self.resource(b"ExtGState", name))
                {
                    self.graphics_state(&state);
                }
            }
            b"m" => {
                self.path.move_to((number(0), number(1)));
            }
            b"l" => {
                self.path.line_to((number(0), number(1)));
            }
            b"c" => {
                self.path.cubic_to(
                    (number(0), number(1)),
                    (number(2), number(3)),
                    (number(4), number(5)),
                );
            }
            b"v" => {
                let current = self.path.get_last_pt().unwrap_or_default();
                self.path
                    .cubic_to(current, (number(0), number(1)), (number(2), number(3)));
            }
            b"y" => {
                self.path.cubic_to(
                    (number(0), number(1)),
                    (number(2), number(3)),
                    (number(2), number(3)),
                );
            }
            b"h" => {
                self.path.close();
            }
            b"re" => {
                let (x, y, w, h) = (number(0), number(1), number(2), number(3));
                self.path.move_to((x, y));
                self.path.line_to((x + w, y));
                self.path.line_to((x + w, y + h));
                self.path.line_to((x, y + h));
                self.path.close();
            }
            b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"n" => {
                self.paint_path(operator)
            }
            b"W" => self.clip = Some(PathFillType::Winding),
            b"W*" => self.clip = Some(PathFillType::EvenOdd),
            b"BT" => {
                self.text = Matrix::new_identity();
                self.line = Matrix::new_identity();
            }
            b"ET" => self.end_text(),
            b"Tc" => self.state.char_spacing = number(0),
            b"Tw" => self.state.word_spacing = number(0),
            b"Tz" => self.state.horizontal_scale = number(0) / 100.0,
            b"TL" => self.state.leading = number(0),
            b"Ts" => self.state.rise = number(0),
            b"Tr" => self.state.render_mode = number(0) as i64,
            b"Tf" => {
                self.state.font = operands
                    .first()
                    .and_then(Object::name)
                    .and_then(|name| self.font(name));
                if self.shared.layout.is_some() {
                    self.state.text_font = operands
                        .first()
                        .and_then(Object::name)
                        .and_then(|name| self.text_font(name));
                }
                self.state.font_size = operands.get(1).and_then(Object::float).unwrap_or(0.0);
            }
            b"Td" => self.move_line(number(0), number(1)),
            b"TD" => {
                self.state.leading = -number(1);
                self.move_line(number(0), number(1));
            }
            b"Tm" => {
                if let Some(matrix) = matrix_of(&values) {
                    self.text = matrix;
                    self.line = matrix;
                }
            }
            b"T*" => self.move_line(0.0, -self.state.leading),
            b"Tj" => {
                if let Some(bytes) = operands.first().and_then(Object::string) {
                    self.show(bytes)?;
                }
            }
            b"'" => {
                self.move_line(0.0, -self.state.leading);
                if let Some(bytes) = operands.first().and_then(Object::string) {
                    self.show(bytes)?;
                }
            }
            b"\"" => {
                self.state.word_spacing = number(0);
                self.state.char_spacing = number(1);
                self.move_line(0.0, -self.state.leading);
                if let Some(bytes) = operands.get(2).and_then(Object::string) {
                    self.show(bytes)?;
                }
            }
            b"TJ" => {
                for item in operands.first().and_then(Object::array).unwrap_or_default() {
                    match item {
                        Object::String(bytes) => self.show(bytes)?,
                        other => {
                            let adjust =
                                -other.float().unwrap_or(0.0) / 1000.0 * self.state.font_size;
                            let vertical =
                                self.state.font.as_ref().is_some_and(|font| font.vertical);
                            let step = if vertical {
                                (0.0, adjust)
                            } else {
                                (adjust * self.state.horizontal_scale, 0.0)
                            };
                            self.text = Matrix::concat(&self.text, &Matrix::translate(step));
                        }
                    }
                }
            }
            b"CS" | b"cs" => {
                let file = self.file();
                let resources = self.resources.dict().cloned();
                if let Some(space) = operands
                    .first()
                    .and_then(|name| ColorSpace::named(file, resources.as_ref(), name))
                {
                    let ink = if operator == b"CS" {
                        &mut self.state.stroke
                    } else {
                        &mut self.state.fill
                    };
                    ink.set_space(space);
                }
            }
            b"SC" | b"SCN" | b"sc" | b"scn" => {
                let pattern = operands
                    .last()
                    .and_then(Object::name)
                    .and_then(|name| self.resource(b"Pattern", name));
                let ink = if operator[0] == b'S' {
                    &mut self.state.stroke
                } else {
                    &mut self.state.fill
                };
                if !values.is_empty() {
                    ink.values = values;
                }
                ink.pattern = pattern;
            }
            b"G" | b"g" => self.device_color(operator == b"G", ColorSpace::Gray, values),
            b"RG" | b"rg" => self.device_color(operator == b"RG", ColorSpace::Rgb, values),
            b"K" | b"k" => self.device_color(operator == b"K", ColorSpace::Cmyk, values),
            b"sh" => {
                if let Some(shading) = operands
                    .first()
                    .and_then(Object::name)
                    .and_then(|name| self.resource(b"Shading", name))
                {
                    self.paint_shading(&shading);
                }
            }
            b"Do" => {
                if let Some(name) = operands.first().and_then(Object::name) {
                    self.xobject(name)?;
                }
            }
            b"BMC" => self.marked.push(false),
            b"BDC" => {
                let hidden = operands.first().is_some_and(|tag| tag.is_name(b"OC"))
                    && match operands.get(1) {
                        Some(Object::Name(name)) => !self
                            .shared
                            .visible(self.raw_resource(b"Properties", name).as_ref()),
                        Some(inline) => !self.shared.visible(Some(inline)),
                        None => false,
                    };
                self.marked.push(hidden);
            }
            b"EMC" => {
                self.marked.pop();
            }
            _ => {}
        }
        Ok(())
    }

    fn raw_resource(&self, category: &[u8], name: &[u8]) -> Option<Object> {
        let file = self.file();
        let resources = self.resources.dict()?;
        file.get(resources, category)?.dict()?.get(name).cloned()
    }

    fn device_color(&mut self, stroke: bool, space: ColorSpace, values: Vec<f32>) {
        let ink = if stroke {
            &mut self.state.stroke
        } else {
            &mut self.state.fill
        };
        if !matches!(
            (&*ink.space, &space),
            (ColorSpace::Gray, ColorSpace::Gray)
                | (ColorSpace::Rgb, ColorSpace::Rgb)
                | (ColorSpace::Cmyk, ColorSpace::Cmyk)
        ) {
            ink.space = Rc::new(space);
        }
        ink.values = values;
        ink.pattern = None;
    }

    fn graphics_state(&mut self, object: &Object) {
        let file = self.file();
        let Some(dict) = object.dict() else {
            return;
        };
        for (key, value) in dict {
            let value = file.resolve(value);
            match &key[..] {
                b"LW" => self.state.line_width = value.float().unwrap_or(1.0).abs(),
                b"LC" => {
                    self.state.cap = [PaintCap::Butt, PaintCap::Round, PaintCap::Square]
                        [value.int().unwrap_or(0).clamp(0, 2) as usize]
                }
                b"LJ" => {
                    self.state.join = [PaintJoin::Miter, PaintJoin::Round, PaintJoin::Bevel]
                        [value.int().unwrap_or(0).clamp(0, 2) as usize]
                }
                b"ML" => self.state.miter = value.float().unwrap_or(10.0).max(1.0),
                b"D" => {
                    if let Some([pattern, phase]) = value.array() {
                        self.state.dash = (
                            file.resolve(pattern)
                                .array()
                                .map(numbers)
                                .unwrap_or_default(),
                            phase.float().unwrap_or(0.0),
                        );
                    }
                }
                b"CA" => self.state.stroke_alpha = value.float().unwrap_or(1.0).clamp(0.0, 1.0),
                b"ca" => self.state.fill_alpha = value.float().unwrap_or(1.0).clamp(0.0, 1.0),
                b"BM" => {
                    let name = value
                        .name()
                        .or_else(|| value.array()?.first()?.name())
                        .unwrap_or_default();
                    self.state.blend = blend_mode(name);
                }
                b"Font" => {
                    if let Some([font, size]) = value.array() {
                        self.state.font = self.load_font(font);
                        self.state.font_size = size.float().unwrap_or(0.0);
                    }
                }
                _ => {}
            }
        }
    }

    fn font(&self, name: &[u8]) -> Option<Rc<Font>> {
        self.load_font(&self.raw_resource(b"Font", name)?)
    }

    fn load_font(&self, object: &Object) -> Option<Rc<Font>> {
        let file = self.file();
        let Object::Ref(number, _) = object else {
            return Font::load(file, &file.resolve(object)).map(Rc::new);
        };
        if let Some(found) = self.shared.fonts.borrow().get(number) {
            return found.clone();
        }
        let font = Font::load(file, &file.load(*number)).map(Rc::new);
        self.shared.fonts.borrow_mut().insert(*number, font.clone());
        font
    }

    fn text_font(&self, name: &[u8]) -> Option<Rc<LayoutFont>> {
        let layout = self.shared.layout.as_ref()?;
        let object = self.raw_resource(b"Font", name)?;
        let file = self.file();
        let number = match object {
            Object::Ref(number, _) => Some(number),
            _ => None,
        };
        if let Some(found) = number.and_then(|number| layout.borrow().fonts.get(&number).cloned()) {
            return found;
        }
        let resolved = file.resolve(&object);
        let mut layout = layout.borrow_mut();
        let font = resolved
            .dict()
            .map(|dict| Rc::new(LayoutFont::load(file, dict, &mut layout.decoded)));
        if let Some(number) = number {
            layout.fonts.insert(number, font.clone());
        }
        font
    }

    fn fill_color(&self) -> [f32; 4] {
        let [r, g, b] = self.state.fill.space.rgb(&self.state.fill.values);
        [r, g, b, self.state.fill_alpha]
    }

    fn paint(&self, stroke: bool) -> Option<Paint> {
        let (ink, alpha) = if stroke {
            (&self.state.stroke, self.state.stroke_alpha)
        } else {
            (&self.state.fill, self.state.fill_alpha)
        };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_blend_mode(self.state.blend);
        let [r, g, b] = ink.space.rgb(&ink.values);
        paint.set_color4f(Color4f::new(r, g, b, alpha), None);
        if let Some(pattern) = &ink.pattern {
            match self.pattern_shader(pattern, ink) {
                Some(PatternPaint::Shader(shader)) => {
                    paint.set_shader(shader);
                    paint.set_alpha_f(alpha);
                }
                Some(PatternPaint::Color(color)) => {
                    paint.set_color4f(Color4f::new(color[0], color[1], color[2], alpha), None);
                }
                None => return None,
            }
        }
        if stroke {
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(self.state.line_width);
            paint.set_stroke_cap(self.state.cap);
            paint.set_stroke_join(self.state.join);
            paint.set_stroke_miter(self.state.miter);
            let (pattern, phase) = &self.state.dash;
            if !pattern.is_empty()
                && pattern.iter().any(|length| *length > 0.0)
                && pattern.iter().all(|length| *length >= 0.0)
            {
                let intervals: Vec<f32> = if pattern.len() % 2 == 1 {
                    pattern.repeat(2)
                } else {
                    pattern.clone()
                };
                paint.set_path_effect(PathEffect::dash(&intervals, *phase));
            }
        }
        Some(paint)
    }

    fn paint_path(&mut self, operator: &[u8]) {
        if matches!(operator, b"s" | b"b" | b"b*") {
            self.path.close();
        }
        let even_odd = matches!(operator, b"f*" | b"B*" | b"b*");
        let mut path = self.path.detach();
        path.set_fill_type(if even_odd {
            PathFillType::EvenOdd
        } else {
            PathFillType::Winding
        });
        let ctm = self.state.ctm;
        if !self.hidden() && self.apply_matrix(&ctm) {
            if matches!(operator, b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*")
                && let Some(paint) = self.paint(false)
            {
                self.canvas.draw_path(&path, &paint);
            }
            if matches!(operator, b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*")
                && let Some(paint) = self.paint(true)
            {
                self.canvas.draw_path(&path, &paint);
            }
        }
        if let Some(rule) = self.clip.take()
            && self.apply_matrix(&ctm)
        {
            path.set_fill_type(rule);
            self.canvas.clip_path(&path, ClipOp::Intersect, true);
        }
    }

    fn move_line(&mut self, x: f32, y: f32) {
        self.line = Matrix::concat(&self.line, &Matrix::translate((x, y)));
        self.text = self.line;
    }

    fn end_text(&mut self) {
        if let Some(mut clip) = self.text_clip.take() {
            self.canvas.reset_matrix();
            self.canvas
                .clip_path(&clip.detach(), ClipOp::Intersect, true);
        }
    }

    fn show(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let Some(font) = self.state.font.clone() else {
            return Ok(());
        };
        let state = &self.state;
        let size = state.font_size;
        let scale = state.horizontal_scale;
        let parameters =
            Matrix::new_all(size * scale, 0.0, 0.0, 0.0, size, state.rise, 0.0, 0.0, 1.0);
        let mode = state.render_mode;
        let mut outlines = PathBuilder::new();
        for glyph in font.glyphs(bytes) {
            self.shared.tick()?;
            let rendering = Matrix::concat(&self.text, &parameters);
            self.lay_out(&glyph, &rendering, font.vertical);
            if let Some(type3) = &font.type3 {
                if mode != 3 && mode != 7 {
                    self.type3_glyph(type3, glyph.code, &rendering)?;
                }
            } else if let Some(outline) =
                (glyph.glyph != 0).then(|| font.path(glyph.glyph)).flatten()
            {
                outlines.add_path(&outline.with_transform(&rendering), None);
            }
            let spacing = self.state.char_spacing
                + if glyph.single_space {
                    self.state.word_spacing
                } else {
                    0.0
                };
            let step = if font.vertical {
                (0.0, -size + spacing)
            } else {
                ((glyph.width * size + spacing) * scale, 0.0)
            };
            self.text = Matrix::concat(&self.text, &Matrix::translate(step));
        }
        let mut outlines = outlines.detach();
        if outlines.is_empty() {
            return Ok(());
        }
        let ctm = self.state.ctm;
        if !self.hidden() && self.apply_matrix(&ctm) {
            if matches!(mode, 0 | 2 | 4 | 6)
                && let Some(paint) = self.paint(false)
            {
                self.canvas.draw_path(&outlines, &paint);
            }
            if matches!(mode, 1 | 2 | 5 | 6)
                && let Some(paint) = self.paint(true)
            {
                self.canvas.draw_path(&outlines, &paint);
            }
        }
        if mode >= 4 {
            outlines.set_fill_type(PathFillType::Winding);
            self.text_clip
                .get_or_insert_with(PathBuilder::new)
                .add_path(&outlines.with_transform(&ctm), None);
        }
        Ok(())
    }

    fn lay_out(&self, glyph: &Glyph, rendering: &Matrix, vertical: bool) {
        let (Some(layout), Some(text_font)) = (&self.shared.layout, &self.state.text_font) else {
            return;
        };
        if self.hidden() {
            return;
        }
        let (x0, x1) = if vertical {
            (-0.5, 0.5)
        } else {
            (0.0, glyph.width)
        };
        let em = Rect::new(x0, text_font.descent, x1, text_font.ascent);
        let (bounds, _) = Matrix::concat(&self.state.ctm, rendering).map_rect(em);
        if !bounds.is_finite() {
            return;
        }
        layout.borrow_mut().text.push(
            text_font.text.unicode(glyph.code),
            layout::Rect {
                min_x: bounds.left,
                min_y: bounds.top,
                max_x: bounds.right,
                max_y: bounds.bottom,
            },
        );
    }

    fn type3_glyph(
        &mut self,
        type3: &crate::pdf::font::Type3,
        code: u32,
        rendering: &Matrix,
    ) -> Result<(), Error> {
        let file = self.file();
        let Some(Some(name)) = type3.names.get(code as usize) else {
            return Ok(());
        };
        let Some(procedure) = file.get(&type3.procs, name) else {
            return Ok(());
        };
        let Some(stream) = procedure.stream() else {
            return Ok(());
        };
        if self.depth >= MAX_FORM_DEPTH {
            return Ok(());
        }
        let ctm = Matrix::concat(&self.state.ctm, &Matrix::concat(rendering, &type3.matrix));
        let resources = if type3.resources == Object::Null {
            self.resources.clone()
        } else {
            type3.resources.clone()
        };
        let content = decode(&stream.dict, &stream.data, Some(file)).unwrap_or_default();
        self.canvas.save();
        let mut child = self.child(self.canvas, ctm, resources);
        child.state.render_mode = 0;
        let result = child.run(&content);
        self.canvas.restore();
        result
    }

    fn xobject(&mut self, name: &[u8]) -> Result<(), Error> {
        let file = self.file();
        let Some(reference) = self.raw_resource(b"XObject", name) else {
            return Ok(());
        };
        let object = file.resolve(&reference);
        let Some(stream) = object.stream() else {
            return Ok(());
        };
        if self.hidden() || !self.shared.visible(stream.dict.get(&b"OC"[..])) {
            return Ok(());
        }
        match file
            .get(&stream.dict, b"Subtype")
            .as_ref()
            .and_then(Object::name)
        {
            Some(b"Form") => self.form(stream, self.state.ctm),
            Some(b"Image") if self.shared.layout.is_some() => Ok(()),
            Some(b"Image") => {
                let number = match reference {
                    Object::Ref(number, _) => Some(number),
                    _ => None,
                };
                let stencil = file.get(&stream.dict, b"ImageMask") == Some(Object::Bool(true));
                let cached = number
                    .filter(|_| !stencil)
                    .and_then(|number| self.shared.images.borrow().get(&number).cloned());
                let image = match cached {
                    Some(image) => image,
                    None => {
                        let resources = self.resources.dict().cloned();
                        let image = match image::decode(
                            file,
                            &stream.dict,
                            &stream.data,
                            resources.as_ref(),
                            self.fill_color(),
                        ) {
                            Ok(pixels) => pixels.image(),
                            Err(Error::Limit(limit)) => return Err(Error::Limit(limit)),
                            Err(_) => None,
                        };
                        if let (Some(number), false) = (number, stencil) {
                            self.shared
                                .images
                                .borrow_mut()
                                .insert(number, image.clone());
                        }
                        image
                    }
                };
                if let Some(image) = image {
                    self.draw_image(&image);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn form(&mut self, stream: &Rc<Stream>, ctm: Matrix) -> Result<(), Error> {
        let file = self.file();
        if self.depth >= MAX_FORM_DEPTH {
            return Ok(());
        }
        let values =
            |key: &[u8]| -> Vec<f32> { file.floats(&stream.dict, key).unwrap_or_default() };
        let matrix = matrix_of(&values(b"Matrix")).unwrap_or_default();
        let ctm = Matrix::concat(&ctm, &matrix);
        if !finite(&ctm) {
            return Ok(());
        }
        let content = decode(&stream.dict, &stream.data, Some(file)).unwrap_or_default();
        let resources = file
            .get(&stream.dict, b"Resources")
            .unwrap_or_else(|| self.resources.clone());
        self.canvas.save();
        if let [x0, y0, x1, y1] = values(b"BBox")[..] {
            self.canvas.set_matrix(&M44::from(&ctm));
            self.canvas.clip_rect(
                Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)),
                ClipOp::Intersect,
                true,
            );
        }
        let mut child = self.child(self.canvas, ctm, resources);
        let result = child.run(&content);
        self.canvas.restore();
        result
    }

    fn draw_image(&mut self, image: &Image) {
        let flip = Matrix::new_all(1.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 1.0);
        let matrix = Matrix::concat(&self.state.ctm, &flip);
        if self.hidden() || !self.apply_matrix(&matrix) {
            return;
        }
        let mut paint = Paint::default();
        paint.set_alpha_f(self.state.fill_alpha);
        paint.set_blend_mode(self.state.blend);
        paint.set_anti_alias(true);
        let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear);
        self.canvas.draw_image_rect_with_sampling_options(
            image,
            None,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            sampling,
            &paint,
        );
    }

    fn paint_shading(&mut self, shading: &Object) {
        let ctm = self.state.ctm;
        if self.hidden() || !self.apply_matrix(&ctm) {
            return;
        }
        let Some(painted) = shading_paint(self.file(), shading, &Matrix::new_identity()) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_blend_mode(self.state.blend);
        match painted {
            PatternPaint::Shader(shader) => {
                paint.set_shader(shader);
            }
            PatternPaint::Color([r, g, b]) => {
                paint.set_color4f(Color4f::new(r, g, b, 1.0), None);
            }
        }
        paint.set_alpha_f(self.state.fill_alpha);
        self.canvas.save();
        if let Some(dict) = shading.dict() {
            let bounds: Vec<f32> = self
                .file()
                .get(dict, b"BBox")
                .as_ref()
                .and_then(Object::array)
                .map(numbers)
                .unwrap_or_default();
            if let [x0, y0, x1, y1] = bounds[..] {
                self.canvas.clip_rect(
                    Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)),
                    ClipOp::Intersect,
                    true,
                );
            }
        }
        self.canvas.draw_paint(&paint);
        self.canvas.restore();
    }

    fn pattern_shader(&self, pattern: &Object, ink: &Ink) -> Option<PatternPaint> {
        let file = self.file();
        let dict = pattern.dict()?;
        let matrix = file
            .get(dict, b"Matrix")
            .as_ref()
            .and_then(Object::array)
            .and_then(|items| matrix_of(&numbers(items)))
            .unwrap_or_default();
        let to_pattern = Matrix::concat(&self.base, &matrix);
        let local = Matrix::concat(&self.state.ctm.invert()?, &to_pattern);
        match file.get(dict, b"PatternType")?.int()? {
            2 => shading_paint(file, &file.get(dict, b"Shading")?, &local),
            1 => self.tiling(pattern, ink, &local),
            _ => None,
        }
    }

    fn tiling(&self, pattern: &Object, ink: &Ink, local: &Matrix) -> Option<PatternPaint> {
        let file = self.file();
        let stream = pattern.stream()?;
        let dict = &stream.dict;
        let bounds: Vec<f32> = file.get(dict, b"BBox")?.array().map(numbers)?;
        let [x0, y0, x1, y1] = bounds[..] else {
            return None;
        };
        let x_step = file.get(dict, b"XStep")?.float()?.abs();
        let y_step = file.get(dict, b"YStep")?.float()?.abs();
        let uncolored = file.get(dict, b"PaintType").and_then(|kind| kind.int()) == Some(2);
        let under_color = || match &*ink.space {
            ColorSpace::Pattern(Some(under)) => under.rgb(&ink.values),
            _ => [0.0; 3],
        };
        if x_step < 1e-3 || y_step < 1e-3 || self.depth >= MAX_FORM_DEPTH {
            return Some(PatternPaint::Color(under_color()));
        }
        let content = decode(dict, &stream.data, Some(file)).ok()?;
        let resources = file.get(dict, b"Resources").unwrap_or(Object::Null);
        let cell = Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
        let mut recorder = PictureRecorder::new();
        {
            let canvas = recorder.begin_recording(cell, false);
            let mut child = Interpreter::new(
                self.shared,
                canvas,
                Matrix::new_identity(),
                resources,
                self.depth + 1,
            );
            if uncolored {
                let [r, g, b] = under_color();
                let flat = Ink {
                    space: Rc::new(ColorSpace::Rgb),
                    values: vec![r, g, b],
                    pattern: None,
                };
                child.state.fill = flat.clone();
                child.state.stroke = flat;
            }
            child.run(&content).ok()?;
        }
        let picture = recorder.finish_recording_as_picture(None)?;
        let tile = Rect::new(cell.left, cell.top, cell.left + x_step, cell.top + y_step);
        Some(PatternPaint::Shader(picture.to_shader(
            (TileMode::Repeat, TileMode::Repeat),
            FilterMode::Linear,
            local,
            &tile,
        )))
    }

    fn annotations(&mut self, page: &Dict) -> Result<(), Error> {
        let file = self.file();
        let Some(annotations) = file.get(page, b"Annots") else {
            return Ok(());
        };
        for annotation in annotations.array().unwrap_or_default() {
            self.shared.tick()?;
            let annotation = file.resolve(annotation);
            let Some(dict) = annotation.dict() else {
                continue;
            };
            let flags = file
                .get(dict, b"F")
                .and_then(|flags| flags.int())
                .unwrap_or(0);
            let popup = file
                .get(dict, b"Subtype")
                .is_some_and(|kind| kind.is_name(b"Popup"));
            if flags & (2 | 32) != 0 || popup || !self.shared.visible(dict.get(&b"OC"[..])) {
                continue;
            }
            let Some(appearance) = file
                .get(dict, b"AP")
                .and_then(|appearance| file.get(appearance.dict()?, b"N"))
            else {
                continue;
            };
            let appearance = match appearance {
                Object::Stream(_) => appearance,
                Object::Dict(states) => {
                    let Some(state) = file.get(dict, b"AS") else {
                        continue;
                    };
                    let Some(chosen) = state.name().and_then(|state| file.get(&states, state))
                    else {
                        continue;
                    };
                    chosen
                }
                _ => continue,
            };
            let Some(stream) = appearance.stream() else {
                continue;
            };
            let rect = file.floats(dict, b"Rect").unwrap_or_default();
            let [rx0, ry0, rx1, ry1] = rect[..] else {
                continue;
            };
            let target = Rect::new(rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
            let values =
                |key: &[u8]| -> Vec<f32> { file.floats(&stream.dict, key).unwrap_or_default() };
            let form_matrix = matrix_of(&values(b"Matrix")).unwrap_or_default();
            let [bx0, by0, bx1, by1] = values(b"BBox")[..] else {
                continue;
            };
            let shown = form_matrix
                .map_rect(Rect::new(
                    bx0.min(bx1),
                    by0.min(by1),
                    bx0.max(bx1),
                    by0.max(by1),
                ))
                .0;
            if shown.width() <= 0.0 || shown.height() <= 0.0 {
                continue;
            }
            let Some(fit) = Matrix::rect_2_rect(shown, target, None) else {
                continue;
            };
            self.form(stream, Matrix::concat(&self.base, &fit))?;
        }
        Ok(())
    }
}

enum PatternPaint {
    Shader(Shader),
    Color([f32; 3]),
}

/// A shading (§8.7.4.5) as a Skia shader in shading space mapped by `local`: axial and radial ones as gradients
/// sampled from their function; the others as one flat colour.
fn shading_paint(file: &File, shading: &Object, local: &Matrix) -> Option<PatternPaint> {
    let dict = shading.dict()?;
    let space = ColorSpace::named(file, None, &file.get(dict, b"ColorSpace")?)?;
    let floats = |key: &[u8]| -> Vec<f32> { file.floats(dict, key).unwrap_or_default() };
    let function = file
        .get(dict, b"Function")
        .and_then(|function| Function::parse(file, &function, 0));
    let kind = file.get(dict, b"ShadingType")?.int()?;
    let background = || {
        let values = floats(b"Background");
        (!values.is_empty()).then(|| PatternPaint::Color(space.rgb(&values)))
    };
    if !(2..=3).contains(&kind) {
        let function = function?;
        let domain = floats(b"Domain");
        let center = match domain[..] {
            [x0, x1, y0, y1] => vec![(x0 + x1) / 2.0, (y0 + y1) / 2.0],
            _ => vec![0.5, 0.5],
        };
        return (kind == 1)
            .then(|| PatternPaint::Color(space.rgb(&function.eval(&center))))
            .or_else(background);
    }
    let function = function?;
    let domain = match floats(b"Domain")[..] {
        [t0, t1] => [t0, t1],
        _ => [0.0, 1.0],
    };
    let extend: Vec<bool> = file
        .get(dict, b"Extend")
        .as_ref()
        .and_then(Object::array)
        .map(|items| {
            items
                .iter()
                .map(|item| file.resolve(item) == Object::Bool(true))
                .collect()
        })
        .unwrap_or_default();
    let mode = if extend.iter().any(|extended| *extended) {
        TileMode::Clamp
    } else {
        TileMode::Decal
    };
    let colors: Vec<Color4f> = (0..GRADIENT_STOPS)
        .map(|stop| {
            file.in_time().ok()?;
            let t = domain[0] + (domain[1] - domain[0]) * stop as f32 / (GRADIENT_STOPS - 1) as f32;
            let [r, g, b] = space.rgb(&function.eval(&[t]));
            Some(Color4f::new(r, g, b, 1.0))
        })
        .collect::<Option<_>>()?;
    let positions: Vec<f32> = (0..GRADIENT_STOPS)
        .map(|stop| stop as f32 / (GRADIENT_STOPS - 1) as f32)
        .collect();
    let ramp = gradient::Gradient::new(
        gradient::Colors::new(&colors, Some(&positions), mode, None),
        gradient::Interpolation::default(),
    );
    let coords = floats(b"Coords");
    let shader = match (kind, &coords[..]) {
        (2, [x0, y0, x1, y1]) => gradient::shaders::linear_gradient(
            (Point::new(*x0, *y0), Point::new(*x1, *y1)),
            &ramp,
            local,
        ),
        (3, [x0, y0, r0, x1, y1, r1]) => gradient::shaders::two_point_conical_gradient(
            (Point::new(*x0, *y0), *r0),
            (Point::new(*x1, *y1), *r1),
            &ramp,
            local,
        ),
        _ => None,
    };
    shader.map(PatternPaint::Shader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_matrices_map_to_skia_order() {
        let matrix = matrix_of(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).unwrap();
        let point = matrix.map_point((1.0, 1.0));
        assert_eq!((point.x, point.y), (9.0, 12.0));
    }

    #[test]
    fn a_degenerate_matrix_is_not_drawn() {
        assert!(!finite(&Matrix::scale((0.0, 0.0))));
        assert!(!finite(&Matrix::new_all(
            f32::NAN,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            1.0
        )));
        assert!(finite(&Matrix::new_identity()));
    }
}
