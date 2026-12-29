//! With `BARRIERKIT_MOCKUP` naming a folder, every layout writes there the layers of the app's windows and popups
//! as `mockup.json` (`.claude/skills/figma-mockup/layers.md`) and a PNG of each.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use accesskit::{Role, Toggled};
use freya_core::data::{Overflow, TextStyleState};
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::{image::Image, label::Label, paragraph::Paragraph, rect::Rect};
use freya_core::node_id::NodeId;
use freya_core::prelude::Color;
use freya_core::render_pipeline::RenderPipeline;
use freya_core::tree::Tree;
use freya_engine::prelude::{
    EncodedImageFormat, FontCollection, FontMgr, Rect as SkRect, SkImage, SkParagraph,
    raster_n32_premul, svg,
};
use serde_json::{Map, Value, json};
use torin::prelude::{LayoutNode, Size2D};

use crate::platform::backdrop::{Declared, Effect};

static FOLDER: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| std::env::var_os("BARRIERKIT_MOCKUP").map(PathBuf::from));

thread_local! {
    static SCENES: RefCell<Vec<Scene>> = const { RefCell::new(Vec::new()) };
    static ENCODED: RefCell<HashMap<u32, (String, String)>> = RefCell::new(HashMap::new());
}

pub(crate) struct Surface<'a> {
    pub(crate) id: u64,
    pub(crate) title: Option<&'a str>,
    pub(crate) tree: &'a Tree,
    pub(crate) size: Size2D,
    pub(crate) scale: f64,
    pub(crate) font_collection: &'a mut FontCollection,
    pub(crate) font_manager: &'a FontMgr,
    pub(crate) background: Color,
}

struct Scene {
    id: u64,
    name: String,
    size: [f64; 2],
    layers: Vec<Layer>,
    svgs: Map<String, Value>,
    images: Map<String, Value>,
}

// `frame` and `opacity` are the window's until `nest` makes them the parent's.
#[derive(Clone)]
struct Layer {
    json: Map<String, Value>,
    frame: [f64; 4],
    opacity: f64,
    order: i16,
    kids: Vec<Layer>,
    control: Option<&'static str>,
    toggled: Option<Toggled>,
    disabled: bool,
    key: u64,
}

impl Layer {
    fn new(json: Value, frame: [f64; 4], opacity: f64, order: i16) -> Self {
        Self {
            json: json.as_object().cloned().unwrap_or_default(),
            frame,
            opacity,
            order,
            kids: Vec::new(),
            control: None,
            toggled: None,
            disabled: false,
            key: 0,
        }
    }

    fn kind(&self) -> &str {
        self.json["k"].as_str().unwrap_or_default()
    }

    fn name(&self) -> &str {
        self.json["n"].as_str().unwrap_or_default()
    }
}

/// The SVG to keep with the symbol's image, while a mockup is being written.
pub(crate) fn source(svg: &[u8]) -> Option<String> {
    FOLDER.as_ref()?;
    String::from_utf8(svg.to_vec()).ok()
}

pub(crate) fn capture(surface: Surface) {
    let Some(folder) = FOLDER.as_ref() else {
        return;
    };
    let scale = surface.scale;
    let size = [
        f64::from(surface.size.width) / scale,
        f64::from(surface.size.height) / scale,
    ];
    let picture = picture(&surface);
    let mut walk = Walk {
        tree: surface.tree,
        scale,
        font_collection: surface.font_collection,
        svgs: Map::new(),
        images: Map::new(),
    };
    let mut layers = walk.node(NodeId::ROOT);
    layers.sort_by_key(|layer| layer.order);
    if surface.title.is_some() {
        let fill = hex(u64::from(u32::from(surface.background)));
        let mut window = Layer::new(
            json!({"k": "F", "n": "Window"}),
            [0.0, 0.0, size[0], size[1]],
            1.0,
            0,
        );
        window
            .json
            .extend(fill.map(|fill| ("f".to_owned(), fill.into())));
        window.kids = layers;
        layers = vec![window];
    }
    nest(&mut layers, [0.0, 0.0], 1.0);
    layers.iter_mut().for_each(|layer| {
        stamp(layer);
    });
    let scene = Scene {
        id: surface.id,
        name: surface
            .title
            .filter(|title| !title.is_empty())
            .map_or_else(|| format!("Popup {}", surface.id), str::to_owned),
        size,
        layers,
        svgs: walk.svgs,
        images: walk.images,
    };
    SCENES.with_borrow_mut(|scenes| {
        let name = scene.name.replace('/', "-");
        match scenes.iter_mut().find(|known| known.id == scene.id) {
            Some(known) => *known = scene,
            None => scenes.push(scene),
        }
        let written = std::fs::create_dir_all(folder)
            .and_then(|()| match &picture {
                Some(png) => std::fs::write(folder.join(format!("{name}.png")), png),
                None => Ok(()),
            })
            .and_then(|()| replace(&folder.join("mockup.json"), &document(scenes).to_string()));
        if let Err(error) = written {
            tracing::warn!(target: "bk::mockup", %error, "the mockup was not written");
        }
    });
}

// A reader never sees half a file.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let draft = path.with_extension("part");
    std::fs::write(&draft, text)?;
    std::fs::rename(draft, path)
}

fn picture(surface: &Surface) -> Option<Vec<u8>> {
    let mut target = raster_n32_premul((
        surface.size.width.ceil() as i32,
        surface.size.height.ceil() as i32,
    ))?;
    crate::group::render(RenderPipeline {
        font_collection: &mut surface.font_collection.clone(),
        font_manager: surface.font_manager,
        canvas: target.canvas(),
        tree: surface.tree,
        scale_factor: surface.scale,
        background: surface.background,
    });
    let png = target
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

struct Walk<'a> {
    tree: &'a Tree,
    scale: f64,
    font_collection: &'a mut FontCollection,
    svgs: Map<String, Value>,
    images: Map<String, Value>,
}

impl Walk<'_> {
    fn node(&mut self, id: NodeId) -> Vec<Layer> {
        let tree = self.tree;
        let (Some(layout), Some(element)) = (tree.layout.get(&id), tree.elements.get(&id)) else {
            return Vec::new();
        };
        if layout.hidden {
            return Vec::new();
        }
        let mut kids: Vec<Layer> = tree
            .children
            .get(&id)
            .into_iter()
            .flatten()
            .flat_map(|kid| self.node(*kid))
            .collect();
        let element = element.as_ref();
        let any = element as &dyn Any;
        let scale = self.scale;
        let area = layout.visible_area();
        let frame = [area.min_x(), area.min_y(), area.width(), area.height()]
            .map(|side| f64::from(side) / scale);
        if frame[2] < 0.3 || frame[3] < 0.3 {
            return kids;
        }
        let effect = tree.effect_state.get(&id);
        let opacity = effect.map_or(1.0, |effect| {
            effect.opacities.iter().copied().map(f64::from).product()
        });
        let order = tree.layer_state.get(&id).map_or(0, |state| state.layer);
        let layer = |json: Value| Layer::new(json, frame, opacity, order);
        let text_style = tree.text_style_state.get(&id).cloned().unwrap_or_default();

        if let Some(label) = Label::try_downcast(element) {
            let lines = layout
                .data
                .as_ref()
                .and_then(|data| data.downcast_ref::<SkParagraph>())
                .map(lines)
                .unwrap_or_default();
            let runs = [(label.text.to_string(), text_style)];
            return text(&runs, &lines, label.max_lines, false, frame, scale)
                .map(|(json, frame)| Layer::new(json, frame, opacity, order))
                .into_iter()
                .collect();
        }
        if let Some(paragraph) = Paragraph::try_downcast(element) {
            let lines = paragraph
                .sk_paragraph
                .0
                .borrow()
                .as_ref()
                .map(|held| lines(&held.paragraph))
                .unwrap_or_default();
            let runs: Vec<_> = paragraph
                .spans
                .iter()
                .map(|span| {
                    (
                        span.text.to_string(),
                        TextStyleState::from_data(&text_style, &span.text_style_data),
                    )
                })
                .collect();
            let centered = format!("{:?}", paragraph.vertical_align) == "Center";
            return text(&runs, &lines, paragraph.max_lines, centered, frame, scale)
                .map(|(json, frame)| Layer::new(json, frame, opacity, order))
                .into_iter()
                .collect();
        }

        let accessibility = element.accessibility();
        let node = &accessibility.builder;
        let mut own = Vec::new();
        if let Some(image) = Image::try_downcast(element) {
            let raster = &image.image_handle.image;
            let symbol = node
                .author_id()
                .and_then(|source| self.symbol(source, raster, frame));
            own.extend(match symbol {
                Some((vector, ink)) => {
                    let mut symbol = layer(json!({"k": "V", "n": "Symbol", "v": vector}));
                    symbol.opacity *= ink;
                    Some(symbol)
                }
                None => self
                    .image(raster, true)
                    .map(|image| layer(json!({"k": "I", "n": "Image", "i": image}))),
            });
        } else if let Some(declared) = any.downcast_ref::<Declared>() {
            let glass = match declared.effect {
                Effect::Glass { radius, .. } => Some(("Glass", radius)),
                Effect::Material { radius, .. } => Some(("Material", radius)),
                _ => None,
            };
            own.extend(
                glass.map(|(name, radius)| {
                    layer(json!({"k": "F", "n": name, "gl": 1, "r": radius}))
                }),
            );
        }
        let style = serde_json::to_value(&*element.style())
            .ok()
            .filter(|style| style["background"].get("Shader").is_none());
        let Some(style) = style.filter(|_| Rect::try_downcast(element).is_some()) else {
            if own.is_empty() {
                own.extend(self.drawing(element, layout, &text_style, frame).map(layer));
            }
            own.extend(kids);
            return own;
        };

        let mut json = Map::new();
        let background = &style["background"];
        let fill = background["Color"].as_u64().and_then(hex);
        let gradient = background
            .as_object()
            .and_then(|fill| fill.iter().next())
            .filter(|(kind, _)| *kind != "Color");
        if let Some((kind, gradient)) = gradient {
            let stops: Vec<Value> = gradient["stops"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|stop| {
                    let color = stop["color"].as_u64().unwrap_or_default();
                    let channel = |shift: u32| (color >> shift & 255) as f64 / 255.0;
                    json!({
                        "position": number(&stop["offset"]),
                        "color": {"r": channel(16), "g": channel(8), "b": channel(0), "a": channel(24)},
                    })
                })
                .collect();
            json.insert(
                "gd".into(),
                json!([kind[..1], number(&gradient["angle"]), stops]),
            );
        }
        json.extend(fill.map(|fill| ("f".to_owned(), fill.into())));
        let radius = &style["corner_radius"];
        let corners =
            ["top_left", "top_right", "bottom_right", "bottom_left"].map(|at| number(&radius[at]));
        if corners.iter().any(|corner| *corner > 0.0) && frame[2] > 1.0 {
            let same = corners.iter().all(|corner| *corner == corners[0]);
            json.insert(
                "r".into(),
                if same {
                    json!(corners[0])
                } else {
                    json!(corners)
                },
            );
            let smoothing = number(&radius["smoothing"]);
            if smoothing > 0.0 {
                json.insert("sm".into(), json!(smoothing));
            }
        }
        let borders: Vec<Value> = style["borders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|border| {
                let color = border["fill"].as_u64().and_then(hex)?;
                let sides =
                    ["top", "right", "bottom", "left"].map(|at| number(&border["width"][at]));
                let width = if sides.iter().all(|side| *side == sides[0]) {
                    json!(sides[0])
                } else {
                    json!(sides)
                };
                Some(json!([color, width, border["alignment"].as_str()?[..1]]))
            })
            .collect();
        let shadows: Vec<Value> = style["shadows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|shadow| {
                let color = shadow["color"].as_u64().and_then(hex)?;
                let mut cast: Vec<Value> = ["x", "y", "blur", "spread"]
                    .map(|at| json!(number(&shadow[at])))
                    .into();
                cast.push(color.into());
                if shadow["position"] == "Inset" {
                    cast.push("I".into());
                }
                Some(cast.into())
            })
            .collect();

        let clipped = effect.is_some_and(|effect| effect.overflow == Overflow::Clip);
        let content = f64::from(layout.inner_sizes.height) / scale;
        let scrolls = clipped && content > frame[3] + 1.0 && frame[3] > 40.0;
        let control = control(node.role()).filter(|_| frame[2] > 1.0 && frame[3] > 1.0);
        let spills = |kid: &Layer| {
            kid.frame[0] < frame[0] - 0.6
                || kid.frame[1] < frame[1] - 0.6
                || kid.frame[0] + kid.frame[2] > frame[0] + frame[2] + 0.6
                || kid.frame[1] + kid.frame[3] > frame[1] + frame[3] + 0.6
        };
        let rounded = corners[0] > 0.0 || corners[2] > 0.0;
        let clips = clipped
            && !scrolls
            && kids
                .iter()
                .any(|kid| kid.kind() != "T" && (rounded || spills(kid)));
        let grown = effect
            .and_then(|effect| effect.scale)
            .map(|scale| f64::from(scale.x))
            .filter(|scale| (scale - 1.0).abs() >= 0.001);
        let painted = !json.is_empty() || !borders.is_empty() || !shadows.is_empty();
        if !(painted || clips || scrolls || control.is_some() || grown.is_some()) {
            own.extend(kids);
            return own;
        }

        kids.sort_by_key(|kid| kid.order);
        let name = match (control, node.label()) {
            (Some(control), Some(label)) if !label.is_empty() => format!("{control} · {label}"),
            (Some(control), _) => control.to_owned(),
            _ if scrolls => "Scroll area".to_owned(),
            _ if json.contains_key("f") && kids.is_empty() => "Background".to_owned(),
            _ if json.contains_key("f") && frame[2] > 300.0 => "Card".to_owned(),
            _ => "Group".to_owned(),
        };
        json.insert("k".into(), "F".into());
        json.insert("n".into(), name.into());
        if !borders.is_empty() {
            json.insert("bd".into(), borders.into());
        }
        if !shadows.is_empty() {
            json.insert("sh".into(), shadows.into());
        }
        if let Some(grown) = grown {
            json.insert("esc".into(), json!(round(grown, 4)));
        }
        if scrolls {
            let scrolled = -(f64::from(layout.offset_y.get()) / scale).min(0.0);
            kids.iter_mut().for_each(|kid| lower(kid, scrolled));
            let mut page = layer(json!({"k": "F", "n": "Content"}));
            page.frame[3] = content.max(frame[3]);
            page.kids = std::mem::take(&mut kids);
            kids.push(page);
            json.insert("sc".into(), 1.into());
        } else if clips {
            json.insert("cl".into(), 1.into());
        }
        let mut frame = layer(Value::Object(json));
        frame.kids = kids;
        frame.control = control;
        frame.toggled = node.toggled();
        frame.disabled = node.is_disabled();
        own.push(frame);
        own
    }

    fn drawing(
        &mut self,
        element: &dyn ElementExt,
        layout: &LayoutNode,
        text_style: &TextStyleState,
        frame: [f64; 4],
    ) -> Option<Value> {
        let area = layout.visible_area();
        let (width, height) = (area.width().ceil(), area.height().ceil());
        if width > 8000.0 || height > 8000.0 {
            return None;
        }
        let mut target = raster_n32_premul((width as i32, height as i32))?;
        target.canvas().translate((-area.min_x(), -area.min_y()));
        element.render(RenderContext {
            font_collection: self.font_collection,
            canvas: target.canvas(),
            layout_node: layout,
            text_style_state: text_style,
            scale_factor: self.scale,
        });
        let raster = target.image_snapshot();
        let image = self.image(&raster, false)?;
        let canvas = svg::Canvas::new(SkRect::from_wh(frame[2] as f32, frame[3] as f32), None);
        let shrink = (1.0 / self.scale) as f32;
        canvas.scale((shrink, shrink));
        canvas.translate((-area.min_x(), -area.min_y()));
        element.render(RenderContext {
            font_collection: self.font_collection,
            canvas: &canvas,
            layout_node: layout,
            text_style_state: text_style,
            scale_factor: self.scale,
        });
        Some(
            match vector(canvas.end().as_bytes()).filter(|svg| !svg.contains("url(#")) {
                Some(svg) => json!({"k": "V", "n": "Drawing", "v": self.keep(svg)}),
                None => json!({"k": "I", "n": "Drawing", "i": image}),
            },
        )
    }

    fn symbol(&mut self, source: &str, raster: &SkImage, frame: [f64; 4]) -> Option<(String, f64)> {
        let (width, height) = (frame[2] as f32, frame[3] as f32);
        let mut dom = svg::Dom::from_bytes(source.as_bytes(), FontMgr::empty()).ok()?;
        dom.set_container_size((width, height));
        let mut root = dom.root();
        root.set_width(svg::Length::new(width, svg::LengthUnit::PX));
        root.set_height(svg::Length::new(height, svg::LengthUnit::PX));
        let mut opacity = 1.0;
        if source.contains("currentColor") {
            // shortcut: the ink is read back from the image, so a symbol thinner than a pixel comes out lighter; keep the color beside the SVG when one shows.
            let pixels = raster.peek_pixels()?;
            let ink = (0..raster.height())
                .flat_map(|y| (0..raster.width()).map(move |x| (x, y)))
                .map(|at| pixels.get_color(at))
                .max_by_key(|color| color.a())?;
            opacity = f64::from(ink.a()) / 255.0;
            root.set_color(ink.with_a(255));
        }
        let canvas = svg::Canvas::new(SkRect::from_wh(width, height), None);
        dom.render(&canvas);
        Some((self.keep(vector(canvas.end().as_bytes())?), opacity))
    }

    fn keep(&mut self, svg: String) -> String {
        let id = id(svg.as_bytes());
        self.svgs.insert(id.clone(), svg.into());
        id
    }

    fn image(&mut self, raster: &SkImage, kept: bool) -> Option<String> {
        let known = ENCODED.with_borrow(|encoded| encoded.get(&raster.unique_id()).cloned());
        let (id, png) = match known {
            Some(known) => known,
            None => {
                let seen = raster
                    .peek_pixels()
                    .and_then(|pixels| pixels.bytes().map(<[u8]>::to_vec))
                    .is_none_or(|bytes| bytes.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 2));
                if !seen {
                    return None;
                }
                let png = raster.encode(None, EncodedImageFormat::PNG, None)?;
                let made = (id(png.as_bytes()), base64(png.as_bytes()));
                if kept {
                    ENCODED.with_borrow_mut(|encoded| {
                        encoded.insert(raster.unique_id(), made.clone())
                    });
                }
                made
            }
        };
        self.images.insert(id.clone(), png.into());
        Some(id)
    }
}

struct Line {
    start: usize,
    end: usize,
    left: f64,
    width: f64,
    height: f64,
}

fn lines(paragraph: &SkParagraph) -> Vec<Line> {
    paragraph
        .get_line_metrics()
        .iter()
        .map(|line| Line {
            start: line.start_index,
            end: line.end_index,
            left: line.left,
            width: line.width,
            height: line.height,
        })
        .collect()
}

fn text(
    runs: &[(String, TextStyleState)],
    lines: &[Line],
    max_lines: Option<usize>,
    centered: bool,
    frame: [f64; 4],
    scale: f64,
) -> Option<(Value, [f64; 4])> {
    let whole: String = runs.iter().map(|(text, _)| text.as_str()).collect();
    if whole.trim().is_empty() {
        return None;
    }
    let styles: Vec<Value> = runs
        .iter()
        .map(|(_, style)| serde_json::to_value(style).unwrap_or_default())
        .collect();
    let height = match lines {
        [] => frame[3],
        lines => lines.iter().map(|line| line.height).sum::<f64>() / scale,
    };
    let line_height = lines.first().map_or(frame[3], |line| line.height / scale);
    // A label taller than its lines shows them in its middle.
    let top = if centered || frame[3] > height + 3.0 {
        (frame[3] - height) / 2.0
    } else {
        0.0
    };
    let mut json = json!({
        "k": "T",
        "n": whole.trim().chars().take(60).collect::<String>(),
        "al": styles[0]["text_align"].as_str().unwrap_or("L")[..1],
        "lh": round(line_height, 2),
        "s": runs.iter().zip(&styles).filter(|((text, _), _)| !text.is_empty()).map(|((text, _), style)| json!([
            text,
            style["font_size"],
            style["font_weight"],
            style["color"]["Color"].as_u64().and_then(hex).unwrap_or_else(|| "00000000".to_owned()),
            number(&style["letter_spacing"]),
            u8::from(style["text_decoration"] == "Underline"),
            u8::from(style["font_slant"] == "Italic"),
        ])).collect::<Vec<_>>(),
    });
    if let [_, rest @ ..] = lines
        && !rest.is_empty()
    {
        json["br"] = rest.iter().map(|line| line.start).collect();
    }
    if let Some(last) = lines.last() {
        let widest = lines.iter().map(|line| line.width).fold(0.0, f64::max);
        let left = lines.iter().map(|line| line.left).fold(f64::MAX, f64::min);
        json["lw"] = json!(round(widest / scale, 2));
        json["ll"] = json!(round(left / scale, 2));
        if last.end < whole.encode_utf16().count() {
            json["tr"] = json!(max_lines);
        }
    }
    if json["tr"].is_null() {
        json.as_object_mut()?.remove("tr");
    }
    Some((json, [frame[0], frame[1] + top, frame[2], height]))
}

fn control(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Button | Role::DefaultButton => "Button",
        Role::Switch => "Toggle",
        Role::CheckBox => "Checkbox",
        Role::RadioButton => "Radio Button",
        Role::RadioGroup => "Picker",
        Role::ComboBox => "Pop-up Button",
        Role::Slider => "Slider",
        Role::SpinButton => "Stepper",
        Role::TextInput | Role::MultilineTextInput => "Text Field",
        Role::PasswordInput => "Secure Field",
        Role::DateInput => "Date Picker",
        Role::ColorWell => "Color Well",
        Role::Tab => "Tab",
        Role::TabList => "Segmented Control",
        Role::ListItem | Role::Row | Role::TreeItem => "Row",
        Role::Navigation => "Sidebar",
        Role::Toolbar => "Toolbar",
        Role::Figure => "Chart",
        Role::ProgressIndicator => "Progress Indicator",
        Role::Meter => "Level Indicator",
        Role::DisclosureTriangle => "Disclosure",
        Role::Link => "Link",
        Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio => "Menu Item",
        Role::Menu => "Menu",
        Role::Tooltip => "Tooltip",
        Role::Dialog => "Sheet",
        Role::AlertDialog => "Alert",
        _ => return None,
    })
}

fn lower(layer: &mut Layer, by: f64) {
    layer.frame[1] += by;
    layer.kids.iter_mut().for_each(|kid| lower(kid, by));
}

fn nest(layers: &mut [Layer], origin: [f64; 2], opacity: f64) {
    for layer in layers {
        let (left, top, own) = (layer.frame[0], layer.frame[1], layer.opacity);
        layer.frame = [
            left - origin[0],
            top - origin[1],
            layer.frame[2],
            layer.frame[3],
        ]
        .map(|side| round(side, 2));
        layer.opacity = if opacity > 0.0 { own / opacity } else { 1.0 };
        nest(&mut layer.kids, [left, top], own);
    }
}

// Two layers with one key are one component: all but the name, the place and the opacity.
fn stamp(layer: &mut Layer) -> u64 {
    let mut hasher = DefaultHasher::new();
    for (name, value) in &layer.json {
        if !matches!(name.as_str(), "n" | "lw" | "ll") {
            (name, value.to_string()).hash(&mut hasher);
        }
    }
    [layer.frame[2], layer.frame[3]]
        .map(f64::to_bits)
        .hash(&mut hasher);
    for kid in &mut layer.kids {
        let place = [kid.frame[0], kid.frame[1], kid.opacity].map(f64::to_bits);
        (place, stamp(kid)).hash(&mut hasher);
    }
    layer.key = hasher.finish();
    layer.key
}

fn document(scenes: &[Scene]) -> Value {
    let mut pieces = Pieces::default();
    for scene in scenes {
        for layer in &scene.layers {
            pieces.count(layer, &scene.name);
        }
    }
    let mut names: HashMap<&str, usize> = HashMap::new();
    let drawn: Vec<Value> = scenes
        .iter()
        .map(|scene| {
            let taken = names.entry(&scene.name).or_default();
            *taken += 1;
            let name = match *taken {
                1 => scene.name.clone(),
                taken => format!("{} {taken}", scene.name),
            };
            let layers: Vec<Value> = scene
                .layers
                .iter()
                .map(|layer| pieces.draw(layer, false))
                .collect();
            json!({"n": name, "size": scene.size, "c": layers})
        })
        .collect();
    let merged = |part: fn(&Scene) -> &Map<String, Value>| -> Map<String, Value> {
        scenes
            .iter()
            .flat_map(|scene| part(scene).clone())
            .collect()
    };
    json!({
        "page": scenes.first().map(|scene| scene.name.as_str()),
        "scenes": drawn,
        "components": pieces.named(),
        "svgs": merged(|scene| &scene.svgs),
        "images": merged(|scene| &scene.images),
    })
}

#[derive(Default)]
struct Pieces {
    seen: HashMap<u64, (usize, String)>,
    made: Vec<(Layer, Value)>,
}

impl Pieces {
    fn count(&mut self, layer: &Layer, around: &str) {
        let label = layer.name().split_once(" · ").map(|(_, label)| label);
        let around = label
            .or_else(|| {
                let text = layer.kids.iter().find(|kid| kid.kind() == "T")?;
                Some(text.name())
            })
            .unwrap_or(around);
        let seen = self
            .seen
            .entry(layer.key)
            .or_insert_with(|| (0, around.to_owned()));
        seen.0 += 1;
        for kid in &layer.kids {
            self.count(kid, around);
        }
    }

    fn repeats(&self, layer: &Layer) -> bool {
        let times = self.seen.get(&layer.key).map_or(0, |seen| seen.0);
        let [.., width, height] = layer.frame;
        let fits = !(width > 500.0 && height > 200.0)
            && !["sc", "esc"]
                .iter()
                .any(|key| layer.json.contains_key(*key));
        match layer.kind() {
            "V" => times >= 2,
            "F" if !fits || layer.kids.is_empty() => false,
            "F" if layer.control.is_some() => layer.toggled.is_some() || times >= 2,
            "F" => times >= 3 && layer.name() != "Content",
            _ => false,
        }
    }

    fn draw(&mut self, layer: &Layer, whole: bool) -> Value {
        let mut json = layer.json.clone();
        if !whole && self.repeats(layer) {
            if !self.made.iter().any(|(made, _)| made.key == layer.key) {
                let body = self.draw(layer, true);
                self.made.push((layer.clone(), body));
            }
            json = json!({"k": "C", "n": layer.name(), "id": format!("{:016x}", layer.key)})
                .as_object()
                .cloned()
                .unwrap_or_default();
        } else if !layer.kids.is_empty() {
            let kids: Vec<Value> = layer.kids.iter().map(|kid| self.draw(kid, false)).collect();
            json.insert("c".into(), kids.into());
        }
        let [left, top, width, height] = layer.frame;
        if whole {
            json.insert("b".into(), json!([0, 0, width, height]));
        } else {
            json.insert("b".into(), json!([left, top, width, height]));
            if layer.opacity < 0.999 {
                json.insert("o".into(), json!(round(layer.opacity, 3)));
            }
        }
        Value::Object(json)
    }

    fn named(&self) -> Vec<Value> {
        let around = |layer: &Layer| -> String {
            let around = self.seen.get(&layer.key).map_or("", |seen| seen.1.as_str());
            around
                .replace(['/', '=', ','], " ")
                .trim()
                .chars()
                .take(48)
                .collect()
        };
        let variants: Vec<Option<[String; 3]>> = self
            .made
            .iter()
            .map(|(layer, _)| {
                let value = match layer.toggled? {
                    Toggled::True => "on",
                    Toggled::False => "off",
                    Toggled::Mixed => "mixed",
                };
                let state = if layer.disabled { "disabled" } else { "normal" };
                let plain = format!("{}/Value={value}, State={state}", layer.control?);
                let labelled = format!("{plain}, Label={}", around(layer));
                let [.., width, height] = layer.frame;
                let sized = format!("{labelled}, Size={width}x{height}");
                Some([plain, labelled, sized])
            })
            .collect();
        let mut sets: HashMap<&str, Vec<&[String; 3]>> = HashMap::new();
        for ((layer, _), variant) in self.made.iter().zip(&variants) {
            if let (Some(control), Some(variant)) = (layer.control, variant) {
                sets.entry(control).or_default().push(variant);
            }
        }
        let detail = |set: &[&[String; 3]]| {
            let distinct = |detail: usize| {
                set.iter()
                    .map(|names| &names[detail])
                    .collect::<HashSet<_>>()
                    .len()
                    == set.len()
            };
            (0..2).find(|&detail| distinct(detail)).unwrap_or(2)
        };
        let mut taken: HashMap<String, usize> = HashMap::new();
        self.made
            .iter()
            .zip(&variants)
            .map(|((layer, body), variant)| {
                let name = match (layer.control, variant) {
                    (Some(control), Some(variant)) => match &sets[control][..] {
                        [_] => control.to_owned(),
                        set => variant[detail(set)].clone(),
                    },
                    (Some(control), None) => format!("{control}/{}", around(layer)),
                    (None, _) if layer.kind() == "V" => format!("Symbol/{}", around(layer)),
                    (None, _) => format!("Piece/{}", around(layer)),
                };
                let taken = taken.entry(name.clone()).or_default();
                *taken += 1;
                let name = match *taken {
                    1 => name,
                    taken => format!("{name} {taken}"),
                };
                json!({"id": format!("{:016x}", layer.key), "n": name, "w": body})
            })
            .collect()
    }
}

fn vector(svg: &[u8]) -> Option<String> {
    let svg = std::str::from_utf8(svg).ok()?;
    let svg = &svg[svg.find("<svg")?..];
    let has = |tags: &[&str]| tags.iter().any(|tag| svg.contains(tag));
    let shapes = has(&[
        "<path",
        "<rect",
        "<circle",
        "<ellipse",
        "<line",
        "<polygon",
        "<polyline",
    ]);
    (shapes && !has(&["<image", "<pattern", "<text"])).then(|| svg.to_owned())
}

fn hex(color: u64) -> Option<String> {
    (color >> 24 != 0).then(|| format!("{color:08x}"))
}

fn number(value: &Value) -> f64 {
    round(value.as_f64().unwrap_or_default(), 3)
}

fn round(value: f64, places: i32) -> f64 {
    let unit = 10f64.powi(places);
    (value * unit).round() / unit
}

fn id(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let bits = chunk
                .iter()
                .fold(0u32, |bits, byte| bits << 8 | u32::from(*byte))
                << (8 * (3 - chunk.len()));
            (0..4).map(move |digit| match digit <= chunk.len() {
                true => DIGITS[(bits >> (18 - 6 * digit) & 63) as usize] as char,
                false => '=',
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use freya_core::integration::Runner;
    use freya_core::prelude::*;
    use ragnarok::NodesState;
    use torin::prelude::Size;

    use super::*;

    fn switch(on: bool) -> Rect {
        rect()
            .width(Size::px(26.0))
            .height(Size::px(15.0))
            .background(if on { Color::BLUE } else { Color::GRAY })
            .a11y_role(Role::Switch)
            .a11y_builder(move |node| node.set_toggled(on.into()))
            .child(
                rect()
                    .width(Size::px(13.0))
                    .height(Size::px(13.0))
                    .background(Color::WHITE),
            )
    }

    fn drawn(view: fn() -> Element) -> Value {
        let mut runner = Runner::new(view);
        let mut tree = Tree::default();
        tree.apply_mutations(runner.sync_and_update(), 1.0);
        let mut font_collection = FontCollection::new();
        tree.measure_layout(
            Size2D::new(200.0, 100.0),
            &mut font_collection,
            &FontMgr::default(),
            &futures_channel::mpsc::unbounded().0,
            &mut NodesState::default(),
            1.0,
            &[],
        );
        let mut walk = Walk {
            tree: &tree,
            scale: 1.0,
            font_collection: &mut font_collection,
            svgs: Map::new(),
            images: Map::new(),
        };
        let mut layers = walk.node(NodeId::ROOT);
        nest(&mut layers, [0.0, 0.0], 1.0);
        layers.iter_mut().for_each(|layer| {
            stamp(layer);
        });
        document(&[Scene {
            id: 0,
            name: "Window".to_owned(),
            size: [200.0, 100.0],
            layers,
            svgs: walk.svgs,
            images: walk.images,
        }])
    }

    #[test]
    fn switches_become_one_component_per_value_and_an_instance_per_use() {
        let mockup = drawn(|| {
            rect()
                .expanded()
                .child(switch(true))
                .child(switch(false))
                .child(switch(true))
                .into_element()
        });
        let names: Vec<&str> = mockup["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|component| component["n"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Toggle/Value=on, State=normal",
                "Toggle/Value=off, State=normal"
            ]
        );
        let uses = mockup["scenes"][0]["c"].as_array().unwrap();
        assert_eq!(uses.len(), 3);
        assert!(uses.iter().all(|layer| layer["k"] == "C"));
        assert_eq!(uses[0]["id"], uses[2]["id"]);
        assert_eq!(uses[1]["b"], json!([0.0, 15.0, 26.0, 15.0]));
    }

    #[test]
    fn a_lone_switch_is_a_component_without_variants() {
        let mockup = drawn(|| rect().expanded().child(switch(true)).into_element());
        assert_eq!(mockup["components"][0]["n"], "Toggle");
    }

    #[test]
    fn one_switch_in_two_sizes_is_a_variant_per_size() {
        let mockup = drawn(|| {
            rect()
                .expanded()
                .child(switch(true))
                .child(switch(true).width(Size::px(40.0)))
                .into_element()
        });
        assert_eq!(
            mockup["components"][1]["n"],
            "Toggle/Value=on, State=normal, Label=Window, Size=40x15"
        );
    }

    #[test]
    fn base64_pads_what_does_not_fill_three_bytes() {
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b"Man"), "TWFu");
    }
}
