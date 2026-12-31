//! The kit's Colors panel, for a system without its own: on macOS AppKit composes it (ADR 0118).

// shortcut: sRGB only; no user color lists nor the «…» menu of the lists mode; they wait for an app that needs them.
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use ctdesign::{
    APPLE_COLORS, BODY, COLOR_PANEL, CRAYON_COLORS, ControlSize, HAIRLINE, Rgba, SUBHEADLINE,
    SYSTEM_COLORS, SYSTEM_COLORS_DARK, WEB_SAFE_COLORS,
};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use freya_engine::prelude::{
    AlphaType, ColorType, Data, EncodedImageFormat, Image, ImageInfo, Paint, Rect as SkRect,
    raster_n32_premul,
};
use torin::prelude::{Alignment, CursorPoint, Direction, Position, Size};

use crate::accessibility::adjustable;
use crate::app::windows::window_root;
use crate::app::{UtilityWindow, defaults::app_id, use_app_storage};
use crate::buttons::MenuButton;
use crate::controls::{SearchField, TextField};
use crate::file_dialog::{ContentType, FileDialog, use_file_dialog};
use crate::i18n::text;
use crate::image_well::IMAGE_TYPES;
use crate::interaction::{Interaction, use_interaction};
use crate::level::{KNOB_ABOVE_FILL, on_drag};
use crate::menu::{CheckState, MenuItem};
use crate::modifiers::ViewModifiers;
use crate::platform::{PanelBehavior, WindowOptions, WindowResizability, app_folders};
use crate::popup_button::PopUpButton;
use crate::scroll::{ScrollView, use_scroll_controller};
use crate::search_popover::list_keys;
use crate::style::{Palette, text};
use crate::styles::{MenuButtonStyle, TextFieldStyle};
use crate::symbol::{Symbol, stroked_symbol, svg_viewer};
use crate::theme::color;

const WHITE: Rgba = Rgba {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const BLACK: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

// The macOS lists Apple and Crayons (NSColorList), in their order; the values are ctdesign's.
fn apple_names() -> [&'static str; 11] {
    [
        text!("black"),
        text!("blue"),
        text!("brown"),
        text!("cyan"),
        text!("green"),
        text!("magenta"),
        text!("orange"),
        text!("purple"),
        text!("red"),
        text!("yellow"),
        text!("white"),
    ]
}
const CRAYON_NAMES: [&str; 48] = [
    "Licorice",
    "Lead",
    "Tungsten",
    "Iron",
    "Steel",
    "Tin",
    "Nickel",
    "Aluminum",
    "Magnesium",
    "Silver",
    "Mercury",
    "Snow",
    "Cayenne",
    "Mocha",
    "Asparagus",
    "Fern",
    "Clover",
    "Moss",
    "Teal",
    "Ocean",
    "Midnight",
    "Eggplant",
    "Plum",
    "Maroon",
    "Maraschino",
    "Tangerine",
    "Lemon",
    "Lime",
    "Spring",
    "Sea Foam",
    "Turquoise",
    "Aqua",
    "Blueberry",
    "Grape",
    "Magenta",
    "Strawberry",
    "Salmon",
    "Cantaloupe",
    "Banana",
    "Honeydew",
    "Flora",
    "Spindrift",
    "Ice",
    "Sky",
    "Orchid",
    "Lavender",
    "Bubblegum",
    "Carnation",
];
#[derive(Clone, PartialEq)]
struct Shared {
    color: Rgba,
    hsb: (f32, f32, f32),
    open: bool,
}

thread_local! {
    // One panel per app, as `NSColorPanel.shared`; the kit's windows share the main thread.
    static PANEL: State<Shared> = State::create_global(Shared {
        color: WHITE,
        hsb: (0.0, 0.0, 1.0),
        open: false,
    });
    static SHOWN: Cell<bool> = const { Cell::new(false) };
}

fn shared() -> State<Shared> {
    PANEL.with(|panel| *panel)
}

pub(super) fn shown() -> bool {
    SHOWN.with(Cell::get)
}

/// The panel with `color`: opened when it is not, recolored when it is.
pub(super) fn present(color: Rgba) {
    let mut panel = shared();
    let was_open = {
        let mut shared = panel.write();
        shared.color = color;
        shared.hsb = hsb_keeping_hue(shared.hsb, color);
        std::mem::replace(&mut shared.open, true)
    };
    if was_open {
        return;
    }
    let height =
        COLOR_PANEL.toolbar + COLOR_PANEL.wheel_picker + COLOR_PANEL.divider + COLOR_PANEL.bottom;
    let options = WindowOptions::new(text!("colors"), app_id())
        .size((COLOR_PANEL.width as u32, height as u32))
        .window_resizability(WindowResizability::ContentSize)
        .panel(PanelBehavior::COLOR);
    let root = options.clone();
    UtilityWindow::new(text!("colors"), app_id(), move || {
        window_root(&root, AppComponent::from(|| PanelView))
    })
    .options(|_| options)
    .open();
}

fn set(color: Rgba) {
    {
        let mut panel = shared();
        let mut shared = panel.write();
        shared.color = color;
        shared.hsb = hsb_keeping_hue(shared.hsb, color);
    }
    crate::color_panel::set(color);
}

// A gray has no hue and black no saturation either; the panel keeps the last ones, as NSColorPanel.
fn hsb_keeping_hue(last: (f32, f32, f32), color: Rgba) -> (f32, f32, f32) {
    match color.to_hsb() {
        (_, _, 0.0) => (last.0, last.1, 0.0),
        (_, 0.0, brightness) => (last.0, 0.0, brightness),
        hsb => hsb,
    }
}

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    Wheel,
    Sliders,
    Palettes,
    Image,
    Pencils,
}

#[derive(PartialEq)]
struct PanelView;

impl Component for PanelView {
    fn render(&self) -> impl IntoElement {
        use_hook(|| SHOWN.set(true));
        use_drop(|| {
            SHOWN.set(false);
            shared().write().open = false;
            crate::color_panel::closed();
        });
        let mode = use_app_storage("NSColorPanelMode", Mode::Wheel);
        let palette = Palette::current();
        let current = shared().read().color;
        rect()
            .width(Size::px(COLOR_PANEL.width))
            .background(color(palette.window_background))
            .child(Toolbar { mode })
            .child(match *mode.read() {
                Mode::Wheel => WheelPicker { current }.into_element(),
                Mode::Sliders => SliderPicker { current }.into_element(),
                Mode::Palettes => PalettePicker { current }.into_element(),
                Mode::Image => SpectrumPicker { current }.into_element(),
                Mode::Pencils => PencilPicker { current }.into_element(),
            })
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(COLOR_PANEL.divider))
                    .center()
                    .child(
                        rect()
                            .width(Size::px(COLOR_PANEL.width - 2.0 * COLOR_PANEL.margin))
                            .height(Size::px(HAIRLINE))
                            .background(color(palette.separator)),
                    ),
            )
            .child(BottomRow { current })
    }
}

#[derive(PartialEq)]
struct Toolbar {
    mode: State<Mode>,
}

impl Component for Toolbar {
    fn render(&self) -> impl IntoElement {
        let mode = self.mode;
        let icon = |svg: String| {
            svg_viewer(svg)
                .width(Size::px(COLOR_PANEL.mode_icon))
                .height(Size::px(COLOR_PANEL.mode_icon))
                .into_element()
        };
        rect()
            .width(Size::fill())
            .height(Size::px(COLOR_PANEL.toolbar))
            .direction(Direction::Horizontal)
            .main_align(Alignment::Center)
            .child(mode_button(
                mode,
                Mode::Wheel,
                text!("color-wheel"),
                wheel_disc(20.0, 1.0).into_element(),
            ))
            .child(mode_button(
                mode,
                Mode::Sliders,
                text!("color-sliders"),
                sliders_icon(),
            ))
            .child(mode_button(
                mode,
                Mode::Palettes,
                text!("color-palettes"),
                icon(palettes_icon()),
            ))
            .child(mode_button(
                mode,
                Mode::Image,
                text!("image-palettes"),
                icon(image_icon()),
            ))
            .child(mode_button(
                mode,
                Mode::Pencils,
                text!("pencils"),
                icon(pencils_icon()),
            ))
    }
}

fn mode_button(mut mode: State<Mode>, this: Mode, label: &'static str, icon: Element) -> Element {
    let palette = Palette::current();
    let interaction = use_interaction();
    let selected = *mode.read() == this;
    let fill = if selected {
        palette.system_fill
    } else {
        Rgba {
            a: 0.0,
            ..palette.system_fill
        }
    };
    let button = interaction
        .attach(rect(), true)
        .width(Size::px(COLOR_PANEL.mode_width))
        .height(Size::px(COLOR_PANEL.toolbar - 1.0))
        .corner_radius(COLOR_PANEL.mode_radius)
        .background(color(fill))
        .center()
        .a11y_role(AccessibilityRole::Button)
        .a11y_alt(label)
        .a11y_builder(move |node| node.set_toggled(selected.into()))
        .child(icon)
        .on_press(move |_| mode.set(this));
    interaction
        .focus_ring(button, COLOR_PANEL.mode_radius)
        .into_element()
}

// Which way an arrow goes, right and down as the panel's points grow.
fn arrow(key: &Key) -> Option<(i8, i8)> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some((-1, 0)),
        Key::Named(NamedKey::ArrowRight) => Some((1, 0)),
        Key::Named(NamedKey::ArrowUp) => Some((0, -1)),
        Key::Named(NamedKey::ArrowDown) => Some((0, 1)),
        _ => None,
    }
}

// GtkColorPlane's steps: a hundredth of the way, and ten of them with Alt.
fn on_arrows(
    pane: Rect,
    interaction: Interaction,
    corner_radius: f32,
    moved: impl Fn(f32, f32) + 'static,
) -> Rect {
    let pane = pane.on_key_down(move |event: Event<KeyboardEventData>| {
        if let Some((across, down)) = arrow(&event.key) {
            event.stop_propagation();
            let coarse = event.modifiers.contains(Modifiers::ALT);
            let step = COLOR_PANEL.keyboard_step * if coarse { 10.0 } else { 1.0 };
            moved(f32::from(across) * step, f32::from(down) * step);
        }
    });
    interaction.focus_ring(pane, corner_radius)
}

fn sliders_icon() -> Element {
    let line = |tint: Rgba, knob: f32| {
        rect()
            .width(Size::px(20.0))
            .height(Size::px(COLOR_PANEL.icon_line))
            .corner_radius(COLOR_PANEL.icon_line / 2.0)
            .background(color(tint))
            .child(
                rect()
                    .position(
                        Position::new_absolute()
                            .left(knob)
                            .top((COLOR_PANEL.icon_line - COLOR_PANEL.icon_knob) / 2.0),
                    )
                    .width(Size::px(COLOR_PANEL.icon_knob))
                    .height(Size::px(COLOR_PANEL.icon_knob))
                    .corner_radius(COLOR_PANEL.icon_knob / 2.0)
                    .background(color(WHITE)),
            )
    };
    rect()
        .spacing(3.0)
        .child(line(Rgba::from_hsb(0.0, 0.7, 0.95), 4.0))
        .child(line(Rgba::from_hsb(0.36, 0.7, 0.8), 11.0))
        .child(line(Rgba::from_hsb(0.6, 0.7, 0.95), 7.0))
        .into_element()
}

fn palettes_icon() -> String {
    let gray = SYSTEM_COLORS[12];
    let square = |index: usize, x: f32, y: f32| {
        format!(
            r#"<rect x="{x}" y="{y}" width="4" height="4" fill="{}"/>"#,
            APPLE_COLORS[index].to_hex()
        )
    };
    format!(
        r#"<svg viewBox="0 0 24 24"><rect x="8.5" y="7.5" width="12" height="13" rx="1.5" fill="{gray}"/><rect x="3.5" y="3.5" width="12" height="13" rx="1.5" fill="white" stroke="{gray}"/>{}{}{}{}</svg>"#,
        square(8, 5.5, 5.5),
        square(4, 9.5, 5.5),
        square(1, 5.5, 9.5),
        square(9, 9.5, 9.5),
        gray = gray.to_hex(),
    )
}

fn image_icon() -> String {
    format!(
        r#"<svg viewBox="0 0 24 24"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><rect x="3" y="5" width="18" height="14" fill="url(#s)" stroke="{}"/><path d="M3.5 18.5 9 12l3 3 3-4 5.5 7.5z" fill="{}"/></svg>"#,
        CRAYON_COLORS[44].to_hex(),
        CRAYON_COLORS[36].to_hex(),
        SYSTEM_COLORS[12].to_hex(),
        CRAYON_COLORS[21].to_hex(),
    )
}

fn pencils_icon() -> String {
    let pencils: String = [24, 25, 26, 28, 32, 33]
        .iter()
        .enumerate()
        .map(|(i, &crayon)| pencil(3.0 + i as f32 * 3.0, 3.0, 3.0, 18.0, CRAYON_COLORS[crayon]))
        .collect();
    format!(r#"<svg viewBox="0 0 24 24">{pencils}</svg>"#)
}

// A pencil drawn from scratch: a body, a wooden cone and a lead of its color, `width` × `height` from (x, y).
fn pencil(x: f32, y: f32, width: f32, height: f32, tint: Rgba) -> String {
    let (cone, mid, ink) = (height * 0.32, x + width / 2.0, tint.to_hex());
    let lead = cone * 0.4;
    format!(
        r#"<rect x="{x}" y="{body}" width="{width}" height="{rest}" fill="{ink}"/><rect x="{x}" y="{body}" width="{shine}" height="{rest}" fill="white" fill-opacity="0.3"/><path d="M{x} {body}L{mid} {y}L{right} {body}z" fill="{wood}"/><path d="M{lead_left} {lead_y}L{mid} {y}L{lead_right} {lead_y}z" fill="{ink}"/>"#,
        body = y + cone,
        rest = height - cone,
        shine = width * 0.3,
        right = x + width,
        lead_left = mid - width * lead / cone / 2.0,
        lead_right = mid + width * lead / cone / 2.0,
        lead_y = y + lead,
        wood = CRAYON_COLORS[37].to_hex(),
    )
}

fn wheel_disc(diameter: f32, brightness: f32) -> Rect {
    // AppKit puts red at 3 o'clock and turns counterclockwise; Freya's conic turns clockwise from 12.
    let stops = (0..=12).map(|step| {
        let hue = (0.25 - step as f32 / 12.0).rem_euclid(1.0);
        GradientStop::new(
            color(Rgba::from_hsb(hue, 1.0, 1.0)),
            step as f32 * 100.0 / 12.0,
        )
    });
    let layer = |background: Fill| {
        rect()
            .expanded()
            .corner_radius(diameter / 2.0)
            .background(background)
    };
    rect()
        .width(Size::px(diameter))
        .height(Size::px(diameter))
        .corner_radius(diameter / 2.0)
        .background(ConicGradient::new().stops(stops))
        .child(
            layer(
                RadialGradient::new()
                    .stops([
                        GradientStop::new(color(WHITE), 0.0),
                        GradientStop::new(color(Rgba { a: 0.0, ..WHITE }), 100.0),
                    ])
                    .into(),
            )
            .child(layer(
                color(Rgba {
                    a: 1.0 - brightness,
                    ..BLACK
                })
                .into(),
            )),
        )
}

// NSColorPanel's ⊕ marker centred on (x, y).
fn crosshair(x: f32, y: f32) -> Rect {
    let (ring, arm) = (COLOR_PANEL.crosshair, COLOR_PANEL.crosshair_arm);
    let ink = color(Rgba { a: 0.8, ..BLACK });
    let line = |width: f32, height: f32| {
        rect()
            .position(
                Position::new_absolute()
                    .left((arm - width) / 2.0)
                    .top((arm - height) / 2.0),
            )
            .width(Size::px(width))
            .height(Size::px(height))
            .background(ink)
    };
    rect()
        .position(
            Position::new_absolute()
                .left(x - arm / 2.0)
                .top(y - arm / 2.0),
        )
        .width(Size::px(arm))
        .height(Size::px(arm))
        .child(
            rect()
                .position(
                    Position::new_absolute()
                        .left((arm - ring) / 2.0)
                        .top((arm - ring) / 2.0),
                )
                .width(Size::px(ring))
                .height(Size::px(ring))
                .corner_radius(ring / 2.0)
                .border(Border::new().width(1.0).fill(ink)),
        )
        .child(line(arm, 1.0))
        .child(line(1.0, arm))
}

// The hue and saturation at a point of the wheel, or at the rim nearest to it.
fn wheel_color(x: f32, y: f32) -> (f32, f32) {
    let radius = COLOR_PANEL.wheel / 2.0;
    let (across, up) = (x - radius, radius - y);
    (
        up.atan2(across).rem_euclid(TAU) / TAU,
        (across.hypot(up) / radius).min(1.0),
    )
}

#[derive(PartialEq)]
struct WheelPicker {
    current: Rgba,
}

impl Component for WheelPicker {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let (hue, saturation, brightness) = shared().read().hsb;
        let alpha = current.a;
        let radius = COLOR_PANEL.wheel / 2.0;
        let angle = hue * TAU;
        let x = radius + saturation * radius * angle.cos();
        let y = radius - saturation * radius * angle.sin();
        let interaction = use_interaction();
        let pick = move |(hue, saturation): (f32, f32)| {
            // A black wheel cannot show a hue: AppKit lifts brightness off zero when you pick on it.
            set(Rgba {
                a: alpha,
                ..Rgba::from_hsb(hue, saturation, brightness.max(1.0 / 255.0))
            })
        };
        let wheel = on_drag(
            interaction.attach(wheel_disc(COLOR_PANEL.wheel, brightness), true),
            interaction,
            use_state(Default::default),
            use_state(|| 0u8),
            move |point: CursorPoint| wheel_color(point.x as f32, point.y as f32),
            pick,
        )
        .a11y_role(AccessibilityRole::ColorWell)
        .a11y_alt(text!("color-wheel"))
        .a11y_builder(move |node| node.set_value(current.to_hex()))
        .child(crosshair(x, y));
        let wheel = on_arrows(wheel, interaction, radius, move |across, down| {
            pick(wheel_color(
                x + across * COLOR_PANEL.wheel,
                y + down * COLOR_PANEL.wheel,
            ))
        });
        let margin = COLOR_PANEL.margin;
        rect()
            .width(Size::fill())
            .height(Size::px(COLOR_PANEL.wheel_picker))
            .padding((margin + 10.0, margin, 0.0, margin))
            .child(rect().width(Size::fill()).center().child(wheel))
            .child(rect().height(Size::px(20.0)))
            .child(ColorSlider {
                label: text!("brightness"),
                shown: format!("{}%", (brightness * 100.0).round()),
                full_first: true,
                width: COLOR_PANEL.width - 2.0 * margin,
                stops: vec![Rgba::from_hsb(hue, saturation, 1.0), BLACK],
                value: 1.0 - brightness,
                on_change: Callback::new(move |value: f32| {
                    set(Rgba {
                        a: alpha,
                        ..Rgba::from_hsb(hue, saturation, 1.0 - value)
                    })
                }),
                checkered: false,
            })
            .child(opacity_row(current))
    }
}

fn opacity_row(current: Rgba) -> Element {
    let opaque = Rgba { a: 1.0, ..current };
    labelled_row(
        ColorSlider {
            label: text!("opacity"),
            shown: format!("{}%", (current.a * 100.0).round()),
            full_first: false,
            width: COLOR_PANEL.short_track,
            stops: vec![Rgba { a: 0.0, ..opaque }, opaque],
            value: current.a,
            on_change: Callback::new(move |a: f32| set(Rgba { a, ..opaque })),
            checkered: true,
        },
        move |typed| percent(&typed).map(|a| Rgba { a, ..opaque }),
    )
}

// Rust also parses "nan" and "inf", which no field shows and NaN survives clamp.
fn number(typed: &str) -> Option<f32> {
    typed
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

fn percent(typed: &str) -> Option<f32> {
    let value = number(typed.trim().trim_end_matches('%'))?;
    Some((value / 100.0).clamp(0.0, 1.0))
}

// «Show color value as»: 8-bit fields read 0–255, floating point ones 0–1, as AppKit's RGB sliders.
fn channel(typed: &str, floating: bool) -> Option<f32> {
    let value = number(typed)?;
    let scale = if floating { 1.0 } else { 255.0 };
    Some((value / scale).clamp(0.0, 1.0))
}

fn shown_channel(value: f32, floating: bool) -> String {
    if floating {
        format!("{value:.3}")
    } else {
        format!("{}", (value * 255.0).round())
    }
}

fn parse_hex(typed: &str) -> Option<Rgba> {
    let digits = typed.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let byte = |shift: u32| ((value >> shift) & 0xFF) as f32 / 255.0;
    Some(Rgba {
        r: byte(16),
        g: byte(8),
        b: byte(0),
        a: 1.0,
    })
}

// shortcut: the naive device formula; AppKit converts through the Generic CMYK profile, so its percentages differ.
fn rgb_to_cmyk(rgba: Rgba) -> [f32; 4] {
    let black = 1.0 - rgba.r.max(rgba.g).max(rgba.b);
    if black >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let ink = |channel: f32| (1.0 - channel - black) / (1.0 - black);
    [ink(rgba.r), ink(rgba.g), ink(rgba.b), black]
}

fn cmyk_to_rgb([cyan, magenta, yellow, black]: [f32; 4], a: f32) -> Rgba {
    let channel = |ink: f32| (1.0 - ink) * (1.0 - black);
    Rgba {
        r: channel(cyan),
        g: channel(magenta),
        b: channel(yellow),
        a,
    }
}

fn caption(content: &'static str) -> Label {
    text(content, SUBHEADLINE, Palette::current().secondary_label)
}

fn labelled_row(slider: ColorSlider, parse: impl Fn(String) -> Option<Rgba> + 'static) -> Element {
    let label = slider.label;
    let field = ValueField {
        label,
        shown: slider.shown.clone(),
        parse: Callback::new(parse),
    };
    rect()
        .width(Size::fill())
        .padding((9.0, 0.0, 0.0, 0.0))
        .child(caption(label))
        .child(
            rect()
                .width(Size::fill())
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .spacing(8.0)
                .child(slider)
                .child(field),
        )
        .into_element()
}

fn slider_row(
    label: &'static str,
    stops: Vec<Rgba>,
    value: f32,
    shown: String,
    to_color: impl Fn(f32) -> Rgba + Copy + 'static,
    parse: impl Fn(&str) -> Option<f32> + 'static,
) -> Element {
    labelled_row(
        ColorSlider {
            label,
            shown,
            full_first: false,
            width: COLOR_PANEL.short_track,
            stops,
            value,
            on_change: Callback::new(move |value: f32| set(to_color(value))),
            checkered: false,
        },
        move |typed| parse(&typed).map(to_color),
    )
}

fn gray_rows(current: Rgba) -> Vec<Element> {
    let alpha = current.a;
    let gray = (current.r + current.g + current.b) / 3.0;
    let level = move |level: f32| Rgba {
        r: level,
        g: level,
        b: level,
        a: alpha,
    };
    let wells = rect()
        .direction(Direction::Horizontal)
        .width(Size::px(COLOR_PANEL.short_track))
        .main_align(Alignment::SpaceBetween)
        .padding((6.0, 1.0, 0.0, 1.0))
        .children((0..5).map(|step| {
            let well = level(step as f32 / 4.0);
            Swatch {
                size: COLOR_PANEL.gray_well,
                corner_radius: 0.0,
                fill: Some(Rgba { a: 1.0, ..well }),
                on_press: Callback::new(move |()| set(well)),
            }
            .into_element()
        }));
    vec![
        slider_row(
            text!("brightness"),
            vec![BLACK, WHITE],
            gray,
            format!("{}%", (gray * 100.0).round()),
            level,
            percent,
        ),
        wells.into_element(),
    ]
}

fn rgb_rows(current: Rgba, floating: bool) -> Vec<Element> {
    let row = |caption, value: f32, with: fn(Rgba, f32) -> Rgba| {
        slider_row(
            caption,
            vec![
                with(Rgba { a: 1.0, ..current }, 0.0),
                with(Rgba { a: 1.0, ..current }, 1.0),
            ],
            value,
            shown_channel(value, floating),
            move |value| with(current, value),
            move |typed| channel(typed, floating),
        )
    };
    let alpha = current.a;
    vec![
        row(text!("red"), current.r, |c, r| Rgba { r, ..c }),
        row(text!("green"), current.g, |c, g| Rgba { g, ..c }),
        row(text!("blue"), current.b, |c, b| Rgba { b, ..c }),
        rect()
            .width(Size::fill())
            .padding((24.0, 0.0, 0.0, 0.0))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .main_align(Alignment::End)
            .spacing(8.0)
            .child(caption(text!("hex-color")))
            .child(ValueField {
                label: text!("hex-color"),
                shown: current.to_hex().trim_start_matches('#').to_owned(),
                parse: Callback::new(move |typed: String| {
                    parse_hex(&typed).map(|c| Rgba { a: alpha, ..c })
                }),
            })
            .into_element(),
    ]
}

fn cmyk_rows(current: Rgba) -> Vec<Element> {
    let inks = rgb_to_cmyk(current);
    let alpha = current.a;
    [
        text!("cyan"),
        text!("magenta"),
        text!("yellow"),
        text!("black"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, caption)| {
        let with = move |value: f32| {
            let mut changed = inks;
            changed[index] = value;
            cmyk_to_rgb(changed, alpha)
        };
        slider_row(
            caption,
            vec![
                Rgba {
                    a: 1.0,
                    ..with(0.0)
                },
                Rgba {
                    a: 1.0,
                    ..with(1.0)
                },
            ],
            inks[index],
            format!("{}%", (inks[index] * 100.0).round()),
            with,
            percent,
        )
    })
    .collect()
}

fn hsb_rows(current: Rgba) -> Vec<Element> {
    let (hue, saturation, brightness) = shared().read().hsb;
    let alpha = current.a;
    let hsb = move |h: f32, s: f32, b: f32| Rgba {
        a: alpha,
        ..Rgba::from_hsb(h, s, b)
    };
    vec![
        slider_row(
            text!("hue"),
            (0..=6)
                .map(|step| Rgba::from_hsb(step as f32 / 6.0, 1.0, 1.0))
                .collect(),
            hue,
            format!("{}°", (hue * 360.0).round()),
            move |h| hsb(h, saturation, brightness),
            |typed| Some(number(typed.trim().trim_end_matches('°'))?.rem_euclid(360.0) / 360.0),
        ),
        slider_row(
            text!("saturation"),
            vec![
                Rgba::from_hsb(hue, 0.0, brightness),
                Rgba::from_hsb(hue, 1.0, brightness),
            ],
            saturation,
            format!("{}%", (saturation * 100.0).round()),
            move |s| hsb(hue, s, brightness),
            percent,
        ),
        slider_row(
            text!("brightness"),
            vec![BLACK, Rgba::from_hsb(hue, saturation, 1.0)],
            brightness,
            format!("{}%", (brightness * 100.0).round()),
            move |b| hsb(hue, saturation, b),
            percent,
        ),
    ]
}

fn popup_row(popup: PopUpButton, more: Option<Element>) -> Element {
    rect()
        .width(Size::fill())
        .direction(Direction::Horizontal)
        .main_align(Alignment::SpaceBetween)
        .child(popup.width(Size::px(COLOR_PANEL.popup_width)))
        .maybe_child(more)
        .into_element()
}

fn picker(height: f32, top: f32) -> Rect {
    rect()
        .width(Size::fill())
        .height(Size::px(height))
        .padding((top, COLOR_PANEL.margin, 0.0, COLOR_PANEL.margin))
}

#[derive(PartialEq)]
struct SliderPicker {
    current: Rgba,
}

impl Component for SliderPicker {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let kind = use_app_storage("NSColorPanelSliders", 0usize);
        let mut floating = use_app_storage("NSColorPanelFloatingPoint", false);
        let is_floating = *floating.read();
        let rows = match *kind.read() {
            0 => gray_rows(current),
            1 => rgb_rows(current, is_floating),
            2 => cmyk_rows(current),
            _ => hsb_rows(current),
        };
        let more = MenuButton::system_image(
            text!("show-color-value-as"),
            Symbol::Ellipsis,
            vec![
                MenuItem::header(text!("show-color-value-as")),
                MenuItem::action("8-bit", text!("eight-bit"))
                    .with_check(CheckState::Checkbox(!is_floating)),
                MenuItem::action("floating", text!("floating-point"))
                    .with_check(CheckState::Checkbox(is_floating)),
                MenuItem::Separator,
                MenuItem::header(text!("color-profile")),
                MenuItem::action("srgb", text!("srgb-profile"))
                    .with_check(CheckState::Checkbox(true)),
            ],
        )
        .style(|style: MenuButtonStyle| MenuButtonStyle {
            icon_only_background: style.background.clone(),
            ..style
        })
        .on_activate(move |id: String| match id.as_str() {
            "8-bit" => floating.set(false),
            "floating" => floating.set(true),
            _ => {}
        });
        picker(COLOR_PANEL.slider_picker, COLOR_PANEL.margin)
            .child(popup_row(
                PopUpButton::new(text!("color-sliders"), kind)
                    .item(text!("gray-scale-slider"))
                    .item(text!("rgb-sliders"))
                    .item(text!("cmyk-sliders"))
                    .item(text!("hsb-sliders")),
                Some(more.into_element()),
            ))
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(COLOR_PANEL.slider_rows))
                    .children(rows),
            )
            .child(opacity_row(current))
    }
}

// The Developer list: the kit's semantic colors under their AppKit names, as they look here and now.
fn developer_colors(palette: &Palette) -> Vec<(Cow<'static, str>, Rgba)> {
    let system = if crate::theme::resolved().scheme == ctappearance::ColorScheme::Light {
        SYSTEM_COLORS
    } else {
        SYSTEM_COLORS_DARK
    };
    let named = [
        ("labelColor", palette.label),
        ("secondaryLabelColor", palette.secondary_label),
        ("tertiaryLabelColor", palette.tertiary_label),
        ("systemRedColor", system[0]),
        ("systemGreenColor", system[3]),
        ("systemBlueColor", system[7]),
        ("systemOrangeColor", system[1]),
        ("systemYellowColor", system[2]),
        ("systemBrownColor", system[11]),
        ("systemPinkColor", system[10]),
        ("systemPurpleColor", system[9]),
        ("systemTealColor", system[5]),
        ("systemIndigoColor", system[8]),
        ("systemMintColor", system[4]),
        ("systemCyanColor", system[6]),
        ("systemGrayColor", system[12]),
        ("separatorColor", palette.separator),
        ("textBackgroundColor", palette.text_background),
        ("windowBackgroundColor", palette.window_background),
        ("controlBackgroundColor", palette.control_background),
        ("selectedContentBackgroundColor", palette.selected_content),
        ("systemFillColor", palette.system_fill),
        ("controlAccentColor", palette.accent),
    ];
    named
        .into_iter()
        .map(|(name, value)| (Cow::Borrowed(name), value))
        .collect()
}

fn named(names: &[&'static str], colors: &[Rgba]) -> Vec<(Cow<'static, str>, Rgba)> {
    names
        .iter()
        .zip(colors)
        .map(|(name, value)| (Cow::Borrowed(*name), *value))
        .collect()
}

#[derive(PartialEq)]
struct PalettePicker {
    current: Rgba,
}

impl Component for PalettePicker {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let list = use_app_storage("NSColorPanelList", 3usize);
        let query = use_state(String::new);
        let palette = Palette::current();
        let entries = match *list.read() {
            0 => WEB_SAFE_COLORS
                .iter()
                .map(|value| (Cow::Owned(value.to_hex().split_off(1)), *value))
                .collect(),
            1 => named(&CRAYON_NAMES, &CRAYON_COLORS),
            2 => developer_colors(&palette),
            _ => named(&apple_names(), &APPLE_COLORS),
        };
        let wanted = query.read().to_lowercase();
        let entries: Vec<(Cow<'static, str>, Rgba)> = entries
            .into_iter()
            .filter(|(name, _)| name.to_lowercase().contains(&wanted))
            .collect();
        let chosen = entries
            .iter()
            .position(|(_, value)| Rgba { a: 1.0, ..*value } == Rgba { a: 1.0, ..current });
        let choose = move |value: Rgba| {
            set(Rgba {
                a: current.a,
                ..value
            })
        };
        let interaction = use_interaction();
        let scroll = use_scroll_controller();
        let values: Vec<Rgba> = entries.iter().map(|(_, value)| *value).collect();
        let pane = list_keys(
            interaction.attach(rect(), true),
            (chosen, values.len()),
            (COLOR_PANEL.pane_gap, COLOR_PANEL.list_row),
            scroll,
            move |index| choose(values[index]),
        )
        .a11y_role(AccessibilityRole::ListBox)
        .a11y_alt(text!("color-palettes"));
        let rows = entries
            .into_iter()
            .enumerate()
            .map(|(index, (name, value))| {
                let selected = chosen == Some(index);
                let (fill, ink) = if selected {
                    (palette.selected_content, palette.on_selected_content)
                } else {
                    (
                        Rgba {
                            a: 0.0,
                            ..palette.selected_content
                        },
                        palette.label,
                    )
                };
                rect()
                    .width(Size::fill())
                    .height(Size::px(COLOR_PANEL.list_row))
                    .padding((0.0, 0.0, 0.0, COLOR_PANEL.list_inset))
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(COLOR_PANEL.list_gap)
                    .background(color(fill))
                    .a11y_role(AccessibilityRole::ListBoxOption)
                    .a11y_builder(move |node| node.set_selected(selected))
                    .child(
                        rect()
                            .width(Size::px(COLOR_PANEL.list_swatch))
                            .height(Size::px(COLOR_PANEL.list_swatch))
                            .corner_radius(COLOR_PANEL.swatch_radius)
                            .background(color(value))
                            .border(
                                Border::new()
                                    .width(HAIRLINE)
                                    .alignment(BorderAlignment::Inner)
                                    .fill(color(palette.separator)),
                            ),
                    )
                    .child(text(name, BODY, ink))
                    .on_press(move |_| choose(value))
                    .into_element()
            });
        picker(COLOR_PANEL.palette_picker, COLOR_PANEL.margin)
            .spacing(COLOR_PANEL.pane_gap)
            .child(popup_row(
                PopUpButton::new(text!("color-palettes"), list)
                    .item(text!("web-safe-colors"))
                    .item(text!("crayons"))
                    .item(text!("developer"))
                    .item(text!("apple-colors")),
                None,
            ))
            .child(SearchField::new(query, text!("search")))
            .child(
                interaction.focus_ring(
                    pane.width(Size::fill())
                        .height(Size::px(COLOR_PANEL.pane_height))
                        .corner_radius(COLOR_PANEL.pane_radius)
                        .overflow(Overflow::Clip)
                        .background(color(palette.content_background))
                        .border(outline(palette.separator))
                        .child(
                            ScrollView::new()
                                .controller(scroll)
                                .expanded()
                                .child(rect().height(Size::px(COLOR_PANEL.pane_gap)))
                                .children(rows),
                        ),
                    COLOR_PANEL.pane_radius,
                ),
            )
            .child(opacity_row(current))
    }
}

// AppKit's Spectrum image: hue from top to bottom, white fading in on the left half and black on the right.
fn spectrum_color(across: f32, down: f32) -> Rgba {
    let across = across.clamp(0.0, 1.0);
    let (saturation, brightness) = if across < 0.5 {
        (across * 2.0, 1.0)
    } else {
        (1.0, 2.0 - across * 2.0)
    };
    Rgba::from_hsb(down.clamp(0.0, 1.0), saturation, brightness)
}

fn spectrum_point((hue, saturation, brightness): (f32, f32, f32)) -> (f32, f32) {
    let across = if brightness >= 1.0 {
        saturation / 2.0
    } else {
        1.0 - brightness / 2.0
    };
    (across, hue)
}

struct ImagePalette {
    png: Bytes,
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl ImagePalette {
    fn color_at(&self, across: f32, down: f32) -> Rgba {
        let column = (across.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as usize;
        let row = (down.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as usize;
        let at = (row * self.width + column) * 4;
        let channel = |offset: usize| f32::from(self.pixels[at + offset]) / 255.0;
        Rgba {
            r: channel(0),
            g: channel(1),
            b: channel(2),
            a: 1.0,
        }
    }
}

thread_local! {
    static IMAGE_PALETTES: RefCell<HashMap<String, Rc<ImagePalette>>> = RefCell::default();
}

// As `NSColorList`'s files in ~/Library/Colors: the app's own folder keeps each image, the defaults keep its name.
fn image_palette_path(name: &str) -> PathBuf {
    app_folders(app_id())
        .1
        .join("Colors")
        .join(format!("{name}.png"))
}

fn image_palette(name: &str) -> Option<Rc<ImagePalette>> {
    if let Some(cached) = IMAGE_PALETTES.with_borrow(|cache| cache.get(name).cloned()) {
        return Some(cached);
    }
    let png = std::fs::read(image_palette_path(name)).ok()?;
    let image = Image::from_encoded(Data::new_copy(&png))?;
    let (width, height) = (image.width(), image.height());
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut surface = raster_n32_premul((width, height))?;
    surface.canvas().draw_image(&image, (0, 0), None);
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    surface
        .read_pixels(&info, &mut pixels, width as usize * 4, (0, 0))
        .then_some(())?;
    let palette = Rc::new(ImagePalette {
        png: Bytes::from(png),
        width: width as usize,
        height: height as usize,
        pixels,
    });
    IMAGE_PALETTES.with_borrow_mut(|cache| cache.insert(name.to_owned(), palette.clone()));
    Some(palette)
}

/// Copies `path` as a palette the size of the panel's image box, cropped to fill it; none for a file Skia cannot read
/// or whose sides pass `COLOR_PANEL.image_max_side`.
fn import_image_palette(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let name = unused_name(&stem, |name| image_palette_path(name).exists());
    let image = Image::from_encoded(Data::new_copy(&std::fs::read(path).ok()?))?;
    let (width, height) = (image.width() as f32, image.height() as f32);
    if width < 1.0 || height < 1.0 || width.max(height) > COLOR_PANEL.image_max_side {
        return None;
    }
    let scale = COLOR_PANEL.image_scale;
    let (box_width, box_height) = (
        (COLOR_PANEL.width - 2.0 * COLOR_PANEL.margin) * scale,
        COLOR_PANEL.pane_height * scale,
    );
    let fill = (box_width / width).max(box_height / height);
    let (filled_width, filled_height) = (width * fill, height * fill);
    let mut surface = raster_n32_premul((box_width as i32, box_height as i32))?;
    surface.canvas().draw_image_rect(
        &image,
        None,
        SkRect::from_xywh(
            (box_width - filled_width) / 2.0,
            (box_height - filled_height) / 2.0,
            filled_width,
            filled_height,
        ),
        &Paint::default(),
    );
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    let target = image_palette_path(&name);
    std::fs::create_dir_all(target.parent()?).ok()?;
    std::fs::write(&target, png.as_bytes()).ok()?;
    IMAGE_PALETTES.with_borrow_mut(|cache| cache.remove(&name));
    Some(name)
}

// Pictures named alike in two folders keep both palettes, «photo» then «photo 2», as NSColorList names them.
fn unused_name(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(stem.to_owned())
        .chain((2..).map(|number| format!("{stem} {number}")))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

#[derive(PartialEq)]
struct SpectrumPicker {
    current: Rgba,
}

impl Component for SpectrumPicker {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let mut images = use_app_storage("NSColorPanelImages", Vec::<String>::new());
        let mut image = use_state(|| 0usize);
        let mut choosing = use_state(|| false);
        let picked = use_state(|| (0.5f32, 0.5f32));
        let interaction = use_interaction();
        let add = Callback::new(move |paths: Vec<PathBuf>| {
            for name in paths.iter().filter_map(|path| import_image_palette(path)) {
                let index = {
                    let mut list = images.write();
                    if !list.contains(&name) {
                        list.push(name.clone());
                    }
                    list.iter().position(|listed| *listed == name).unwrap_or(0) + 1
                };
                image.set(index);
            }
        });
        use_file_dialog(
            choosing,
            FileDialog::open().allowed_content_types(
                IMAGE_TYPES
                    .iter()
                    .map(|kind| ContentType::extension(*kind))
                    .collect(),
            ),
            add.clone(),
        );
        let selected = image
            .read()
            .checked_sub(1)
            .and_then(|index| images.read().get(index).cloned());
        let palette = selected.as_deref().and_then(image_palette);
        let (width, height) = (
            COLOR_PANEL.width - 2.0 * COLOR_PANEL.margin,
            COLOR_PANEL.pane_height,
        );
        let (across, down) = match &palette {
            Some(_) => *picked.read(),
            None => spectrum_point(shared().read().hsb),
        };
        let hues = (0..=6).fold(LinearGradient::new().angle(0.0), |gradient, step| {
            gradient.stop((
                color(Rgba::from_hsb(step as f32 / 6.0, 1.0, 1.0)),
                step as f32 * 100.0 / 6.0,
            ))
        });
        let shades = LinearGradient::new()
            .angle(270.0)
            .stop((color(WHITE), 0.0))
            .stop((color(Rgba { a: 0.0, ..WHITE }), 50.0))
            .stop((color(Rgba { a: 0.0, ..BLACK }), 50.0))
            .stop((color(BLACK), 100.0));
        let pane = interaction
            .attach(rect(), true)
            .width(Size::px(width))
            .height(Size::px(height));
        let pane = match &palette {
            Some(palette) => pane.child(Element::from(
                crate::symbol::Image::data(palette.png.clone()).frame(width, height),
            )),
            None => pane
                .background(hues)
                .child(rect().expanded().background(shades)),
        };
        let label = selected.clone().unwrap_or_else(|| text!("spectrum").into());
        let sampled = palette.clone();
        let pick = move |(across, down): (f32, f32)| {
            let picked_color = match &sampled {
                Some(palette) => {
                    let mut picked = picked;
                    picked.set((across.clamp(0.0, 1.0), down.clamp(0.0, 1.0)));
                    palette.color_at(across, down)
                }
                None => spectrum_color(across, down),
            };
            set(Rgba {
                a: current.a,
                ..picked_color
            })
        };
        let spectrum = on_drag(
            pane,
            interaction,
            use_state(Default::default),
            use_state(|| 0u8),
            move |point: CursorPoint| (point.x as f32 / width, point.y as f32 / height),
            pick.clone(),
        )
        .a11y_role(AccessibilityRole::ColorWell)
        .a11y_alt(label)
        .a11y_builder(move |node| node.set_value(current.to_hex()))
        .child(crosshair(across * width, down * height));
        let spectrum = on_arrows(spectrum, interaction, 0.0, move |right, lower| {
            pick((across + right, down + lower))
        })
        .drop_destination(move |paths: Vec<PathBuf>| add.call(paths));
        let more = MenuButton::system_image(
            text!("image-palettes"),
            Symbol::Ellipsis,
            vec![
                MenuItem::action("new", text!("new-from-file")),
                MenuItem::action("remove", text!("remove")).with_enabled(selected.is_some()),
            ],
        )
        .style(|style: MenuButtonStyle| MenuButtonStyle {
            icon_only_background: style.background.clone(),
            ..style
        })
        .on_activate(move |id: String| match id.as_str() {
            "new" => choosing.set(true),
            "remove" => {
                if let Some(name) = &selected {
                    let _ = std::fs::remove_file(image_palette_path(name));
                    IMAGE_PALETTES.with_borrow_mut(|cache| cache.remove(name));
                    images.write().retain(|listed| listed != name);
                    image.set(0);
                }
            }
            _ => {}
        });
        let popup = images.read().iter().fold(
            PopUpButton::new(text!("image-palettes"), image).item(text!("spectrum")),
            |popup, name| popup.item(name.clone()),
        );
        picker(COLOR_PANEL.image_picker, COLOR_PANEL.margin)
            .spacing(COLOR_PANEL.pane_gap)
            .child(popup_row(popup, Some(more.into_element())))
            .child(spectrum)
            .child(opacity_row(current))
    }
}

static PENCILS: LazyLock<Bytes> = LazyLock::new(|| {
    let columns = COLOR_PANEL.pencil_columns as usize;
    let (width, row) = (
        COLOR_PANEL.width - 2.0 * COLOR_PANEL.margin,
        COLOR_PANEL.slider_rows / (CRAYON_COLORS.len() / columns) as f32,
    );
    let pitch = width / columns as f32;
    let pencils: String = CRAYON_COLORS
        .iter()
        .enumerate()
        .map(|(index, crayon)| {
            let (row_index, column) = (index / columns, index % columns);
            pencil(
                column as f32 * pitch + 1.5,
                row_index as f32 * row + 2.0,
                pitch - 3.0,
                row - 2.0,
                *crayon,
            )
        })
        .collect();
    Bytes::from(format!(
        r#"<svg viewBox="0 0 {width} {height}">{pencils}</svg>"#,
        height = COLOR_PANEL.slider_rows
    ))
});

fn pencil_at(across: f32, down: f32) -> usize {
    let columns = COLOR_PANEL.pencil_columns as usize;
    let rows = CRAYON_COLORS.len() / columns;
    let column = ((across.clamp(0.0, 0.999)) * columns as f32) as usize;
    let row = ((down.clamp(0.0, 0.999)) * rows as f32) as usize;
    row * columns + column
}

// The pencil an arrow goes to; past the ends of the box it stays.
fn pencil_beside(index: usize, (across, down): (i8, i8)) -> usize {
    let row = COLOR_PANEL.pencil_columns as isize;
    index
        .checked_add_signed(isize::from(across) + isize::from(down) * row)
        .filter(|next| *next < CRAYON_COLORS.len())
        .unwrap_or(index)
}

#[derive(PartialEq)]
struct PencilPicker {
    current: Rgba,
}

impl Component for PencilPicker {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let interaction = use_interaction();
        let (width, height) = (
            COLOR_PANEL.width - 2.0 * COLOR_PANEL.margin,
            COLOR_PANEL.slider_rows,
        );
        let chosen = CRAYON_COLORS
            .iter()
            .position(|crayon| *crayon == Rgba { a: 1.0, ..current });
        let name = chosen.map_or("", |index| CRAYON_NAMES[index]);
        let pick = move |index: usize| {
            set(Rgba {
                a: current.a,
                ..CRAYON_COLORS[index]
            })
        };
        let pencils = on_drag(
            interaction.attach(rect(), true).child(
                svg_viewer(PENCILS.clone())
                    .width(Size::px(width))
                    .height(Size::px(height)),
            ),
            interaction,
            use_state(Default::default),
            use_state(|| 0u8),
            move |point: CursorPoint| pencil_at(point.x as f32 / width, point.y as f32 / height),
            pick,
        )
        .a11y_role(AccessibilityRole::ColorWell)
        .a11y_alt(text!("pencils"))
        .a11y_builder(move |node| node.set_value(name))
        .on_key_down(move |event: Event<KeyboardEventData>| {
            if let Some(by) = arrow(&event.key) {
                event.stop_propagation();
                pick(chosen.map_or(0, |index| pencil_beside(index, by)));
            }
        });
        picker(COLOR_PANEL.slider_picker, 0.0)
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(COLOR_PANEL.pencil_header))
                    .center()
                    .child(text(name, SUBHEADLINE, Palette::current().label)),
            )
            .child(interaction.focus_ring(pencils, 0.0))
            .child(opacity_row(current))
    }
}

#[derive(PartialEq)]
struct BottomRow {
    current: Rgba,
}

impl Component for BottomRow {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let palette = Palette::current();
        let interaction = use_interaction();
        let eyedropper = interaction
            .attach(rect(), true)
            .width(Size::px(COLOR_PANEL.well_width))
            .height(Size::px(COLOR_PANEL.eyedropper_height))
            .center()
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(text!("pick-color"))
            .child(stroked_symbol(
                Symbol::Eyedropper,
                20.0,
                1.2,
                palette.secondary_label,
            ))
            .on_press(|_| {
                spawn(async {
                    if let Some(picked) = crate::portal::pick_color().await {
                        set(picked);
                    }
                });
            });
        rect()
            .width(Size::fill())
            .height(Size::px(COLOR_PANEL.bottom))
            .padding((2.0, COLOR_PANEL.margin, 0.0, COLOR_PANEL.margin))
            .direction(Direction::Horizontal)
            .spacing(5.0)
            .child(
                rect()
                    .child(
                        rect()
                            .width(Size::px(COLOR_PANEL.well_width))
                            .height(Size::px(COLOR_PANEL.well_height))
                            .corner_radius(COLOR_PANEL.well_radius)
                            .background(color(current))
                            .border(outline(palette.separator))
                            .a11y_role(AccessibilityRole::ColorWell)
                            .a11y_alt(current.to_hex()),
                    )
                    .child(interaction.focus_ring(eyedropper, COLOR_PANEL.well_radius)),
            )
            .child(Favorites)
    }
}

fn outline(separator: Rgba) -> Border {
    Border::new()
        .width(HAIRLINE)
        .alignment(BorderAlignment::Inner)
        .fill(color(separator))
}

// A color to take with a click, Return or the space bar; none in an empty place.
#[derive(PartialEq)]
struct Swatch {
    size: f32,
    corner_radius: f32,
    fill: Option<Rgba>,
    on_press: Callback<(), ()>,
}

impl Component for Swatch {
    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let separator = Palette::current().separator;
        let on_press = self.on_press.clone();
        let empty = Rgba {
            a: 0.0,
            ..separator
        };
        let name = self
            .fill
            .map_or_else(|| text!("empty-color").to_owned(), Rgba::to_hex);
        let swatch = interaction
            .attach(rect(), true)
            .width(Size::px(self.size))
            .height(Size::px(self.size))
            .corner_radius(self.corner_radius)
            .background(color(self.fill.unwrap_or(empty)))
            .border(outline(separator))
            .a11y_role(AccessibilityRole::ColorWell)
            .a11y_alt(name)
            .on_press(move |_| on_press.call(()));
        interaction.focus_ring(swatch, self.corner_radius)
    }
}

#[derive(PartialEq)]
struct Favorites;

impl Component for Favorites {
    fn render(&self) -> impl IntoElement {
        let count = (COLOR_PANEL.columns * COLOR_PANEL.rows) as usize;
        let mut favorites = use_app_storage("NSColorPanelFavorites", vec![None::<[f32; 4]>; count]);
        let saved_colors = favorites.read().clone();
        let swatch = move |index: usize, saved: Option<[f32; 4]>| {
            let fill = saved.map(|[r, g, b, a]| Rgba { r, g, b, a });
            Swatch {
                size: COLOR_PANEL.swatch,
                corner_radius: COLOR_PANEL.swatch_radius,
                fill,
                on_press: Callback::new(move |()| match fill {
                    Some(fill) => set(fill),
                    // shortcut: a click on an empty favorite keeps the panel's color; AppKit takes a drag from the well.
                    None => {
                        let Rgba { r, g, b, a } = shared().peek().color;
                        if let Some(slot) = favorites.write().get_mut(index) {
                            *slot = Some([r, g, b, a]);
                        }
                    }
                }),
            }
            .into_element()
        };
        let columns = COLOR_PANEL.columns as usize;
        rect().spacing(COLOR_PANEL.swatch_gap).children(
            saved_colors
                .chunks(columns)
                .enumerate()
                .map(|(row, saved)| {
                    rect()
                        .direction(Direction::Horizontal)
                        .spacing(COLOR_PANEL.swatch_gap)
                        .children(
                            saved
                                .iter()
                                .enumerate()
                                .map(|(column, saved)| swatch(row * columns + column, *saved)),
                        )
                        .into_element()
                }),
        )
    }
}

fn mix(stops: &[Rgba], value: f32) -> Rgba {
    let at = value.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let (low, high) = (
        at.floor() as usize,
        (at.ceil() as usize).min(stops.len() - 1),
    );
    let t = at - at.floor();
    let (a, b) = (stops[low], stops[high]);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

// One row of the opacity checker as a hard-stop gradient: three elements for the track instead of one per square.
fn checker_row(row: usize, width: f32, square: f32, light: bool) -> LinearGradient {
    let (even, odd) = if light {
        (WHITE, COLOR_PANEL.checker_light)
    } else {
        (COLOR_PANEL.checker_dark, WHITE)
    };
    let columns = (width / square).ceil() as usize;
    (0..columns).fold(LinearGradient::new().angle(270.0), |gradient, column| {
        let shade = if (row + column).is_multiple_of(2) {
            even
        } else {
            odd
        };
        let start = column as f32 * square / width * 100.0;
        let end = ((column + 1) as f32 * square / width * 100.0).min(100.0);
        gradient
            .stop((color(shade), start))
            .stop((color(shade), end))
    })
}

#[derive(PartialEq)]
struct ColorSlider {
    label: &'static str,
    shown: String,
    // Its full end is the left one, as the brightness under the wheel.
    full_first: bool,
    width: f32,
    stops: Vec<Rgba>,
    value: f32,
    on_change: Callback<f32, ()>,
    checkered: bool,
}

impl Component for ColorSlider {
    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let track = COLOR_PANEL.track;
        let knob = track - 2.0;
        let travel = self.width - knob;
        let width = self.width;
        let on_change = self.on_change.clone();
        let value = self.value;
        let change = move |value: f32| on_change.call(value.clamp(0.0, 1.0));
        let stepped = change.clone();
        let nudged = change.clone();
        let (upward, level) = if self.full_first {
            (-1.0, 1.0 - value)
        } else {
            (1.0, value)
        };
        let shown = self.shown.clone();
        let last = (self.stops.len() - 1) as f32;
        let gradient = self
            .stops
            .iter()
            .enumerate()
            // Freya's 90° runs from the right; AppKit's tracks start at the left.
            .fold(LinearGradient::new().angle(270.0), |gradient, (i, stop)| {
                gradient.stop((color(*stop), i as f32 * 100.0 / last))
            });
        let square = track / 3.0;
        let light = crate::theme::resolved().scheme == ctappearance::ColorScheme::Light;
        // The rows are the track's own children, so the gradient one layer up covers them and the knob covers both.
        let checker = (0..3).filter(|_| self.checkered).map(move |row| {
            rect()
                .position(Position::new_absolute().top(row as f32 * square))
                .width(Size::px(width))
                .height(Size::px(square))
                .background(checker_row(row, width, square, light))
                .into_element()
        });
        let slider = on_drag(
            interaction
                .attach(rect(), true)
                .a11y_role(AccessibilityRole::Slider)
                .a11y_alt(self.label)
                .a11y_builder(move |node| {
                    node.set_numeric_value(f64::from(level));
                    node.set_min_numeric_value(0.0);
                    node.set_max_numeric_value(1.0);
                    node.set_numeric_value_step(f64::from(COLOR_PANEL.keyboard_step));
                    node.set_value(shown);
                })
                .child(
                    rect()
                        .width(Size::px(width))
                        .height(Size::px(track))
                        .corner_radius(track / 2.0)
                        .overflow(Overflow::Clip)
                        .children(checker)
                        .child(rect().expanded().background(gradient).layer(1)),
                )
                .child(
                    rect()
                        .position(
                            Position::new_absolute()
                                .left(1.0 + self.value.clamp(0.0, 1.0) * travel)
                                .top(1.0),
                        )
                        .width(Size::px(knob))
                        .height(Size::px(knob))
                        .corner_radius(knob / 2.0)
                        .background(color(mix(&self.stops, self.value)))
                        .border(
                            Border::new()
                                .width(COLOR_PANEL.knob_ring)
                                .alignment(BorderAlignment::Inner)
                                .fill(color(WHITE)),
                        )
                        .layer(KNOB_ABOVE_FILL + 1),
                ),
            interaction,
            use_state(Default::default),
            use_state(|| 0u8),
            move |point: CursorPoint| ((point.x as f32 - knob / 2.0) / travel).clamp(0.0, 1.0),
            change,
        );
        let slider = adjustable(slider, move |by| {
            stepped(value + by * upward * COLOR_PANEL.keyboard_step)
        });
        on_arrows(slider, interaction, track / 2.0, move |across, down| {
            nudged(value + across - down * upward)
        })
    }
}

#[derive(PartialEq)]
struct ValueField {
    label: &'static str,
    shown: String,
    parse: Callback<String, Option<Rgba>>,
}

impl Component for ValueField {
    fn render(&self) -> impl IntoElement {
        let mut typed = use_state(|| self.shown.clone());
        use_side_effect_with_deps(&self.shown, move |shown| {
            typed.set_if_modified(shown.clone())
        });
        let parse = self.parse.clone();
        TextField::new(typed, self.label)
            .prompt("")
            .autocorrection_disabled(true)
            .size(ControlSize::Small)
            .style(|style: TextFieldStyle| TextFieldStyle {
                text_align: TextAlign::Center,
                ..style
            })
            .width(Size::px(COLOR_PANEL.field))
            .on_submit(move |entered: String| {
                if let Some(color) = parse.call(entered) {
                    set(color);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    fn pane(of: fn(Rgba) -> Element, color: Rgba) -> TestingRunner {
        *shared().write() = Shared {
            color,
            hsb: color.to_hsb(),
            open: true,
        };
        let app = move || of(shared().read().color);
        let size = Size2D::new(COLOR_PANEL.width, 600.0);
        let (mut window, _) = TestingRunner::new(app, size, |_| {}, 1.0);
        window.sync_and_update();
        window
    }

    const PANES: [fn(Rgba) -> Element; 5] = [
        |current| WheelPicker { current }.into_element(),
        |current| SliderPicker { current }.into_element(),
        |current| PalettePicker { current }.into_element(),
        |current| SpectrumPicker { current }.into_element(),
        |current| PencilPicker { current }.into_element(),
    ];

    #[test]
    fn the_arrow_keys_change_the_color_of_every_pane() {
        // How many times Tab is pressed until the pane's own control: the menus and the search field come first.
        for (of, tabs) in PANES.into_iter().zip([1, 3, 3, 3, 1]) {
            let blue = APPLE_COLORS[1];
            let mut window = pane(of, blue);
            for key in std::iter::repeat_n(NamedKey::Tab, tabs).chain([NamedKey::ArrowDown]) {
                window.press_key(Key::Named(key));
                window.sync_and_update();
            }
            assert_ne!(shared().peek().color, blue, "{tabs} tabs");
        }
    }

    #[test]
    fn everything_the_tab_key_reaches_in_the_panel_has_a_name() {
        let toolbar = |_| {
            let mode = use_state(|| Mode::Wheel);
            Toolbar { mode }.into_element()
        };
        let bottom = |current| BottomRow { current }.into_element();
        for of in PANES.into_iter().chain([toolbar as fn(_) -> _, bottom]) {
            let named = pane(of, WHITE).find_many(|_, element| {
                let node = element.accessibility();
                (node.a11y_focusable == Focusable::Enabled)
                    .then(|| node.builder.label().is_some_and(|name| !name.is_empty()))
            });
            assert!(!named.is_empty() && named.iter().all(|named| *named));
        }
    }

    #[test]
    fn an_arrow_past_the_last_pencil_stays_on_it() {
        assert_eq!(pencil_beside(0, (1, 0)), 1);
        assert_eq!(pencil_beside(0, (0, 1)), 12);
        assert_eq!(pencil_beside(0, (-1, 0)), 0);
        assert_eq!(pencil_beside(3, (0, -1)), 3);
        assert_eq!(pencil_beside(47, (0, 1)), 47);
    }

    #[test]
    fn value_fields_read_what_appkit_shows() {
        assert_eq!(percent("50%"), Some(0.5));
        assert_eq!(percent(" 120 "), Some(1.0));
        assert_eq!(channel("255", false), Some(1.0));
        assert_eq!(channel("0.5", true), Some(0.5));
        assert_eq!(shown_channel(0.2, true), "0.200");
        assert_eq!(shown_channel(0.2, false), "51");
        assert_eq!(
            parse_hex("#337FE5").map(Rgba::to_hex),
            Some("#337FE5".to_owned())
        );
        assert_eq!(parse_hex("337FE"), None);
        assert_eq!(parse_hex("+12345"), None);
        assert_eq!(percent("nan"), None);
        assert_eq!(channel("inf", true), None);
    }

    #[test]
    fn an_image_palette_named_like_another_gets_the_next_number() {
        let taken = ["photo", "photo 2"];
        assert_eq!(
            unused_name("photo", |name| taken.contains(&name)),
            "photo 3"
        );
        assert_eq!(unused_name("sea", |name| taken.contains(&name)), "sea");
    }

    #[test]
    fn a_knob_takes_the_color_of_the_track_under_it() {
        let gray = mix(&[BLACK, WHITE], 0.5);
        assert!((gray.r - 0.5).abs() < 1e-6 && gray.a == 1.0);
        assert_eq!(mix(&[BLACK, WHITE], 2.0), WHITE);
    }

    #[test]
    fn black_and_gray_keep_the_last_hue_and_saturation() {
        let last = (0.6, 0.8, 0.9);
        assert_eq!(hsb_keeping_hue(last, BLACK), (0.6, 0.8, 0.0));
        assert_eq!(hsb_keeping_hue(last, WHITE), (0.6, 0.0, 1.0));
        let red = hsb_keeping_hue(last, Rgba::from_hsb(0.0, 1.0, 1.0));
        assert_eq!((red.1, red.2), (1.0, 1.0));
    }

    #[test]
    fn cmyk_round_trips_and_black_has_no_inks() {
        let blue = Rgba {
            r: 0.2,
            g: 0.5,
            b: 0.9,
            a: 0.4,
        };
        let back = cmyk_to_rgb(rgb_to_cmyk(blue), 0.4);
        assert!((back.r - 0.2).abs() < 1e-5 && (back.g - 0.5).abs() < 1e-5 && back.a == 0.4);
        assert_eq!(rgb_to_cmyk(BLACK), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_spectrum_marker_sits_where_its_color_was_picked() {
        for (across, down) in [(0.25, 0.3), (0.75, 0.6), (0.5, 0.1)] {
            let (x, y) = spectrum_point(spectrum_color(across, down).to_hsb());
            assert!(
                (x - across).abs() < 1e-3 && (y - down).abs() < 1e-3,
                "{x} {y}"
            );
        }
    }

    #[test]
    fn a_point_on_the_pencils_picks_its_pencil() {
        assert_eq!(pencil_at(0.0, 0.0), 0);
        assert_eq!(pencil_at(1.0, 0.0), 11);
        assert_eq!(pencil_at(0.0, 1.0), 36);
        assert_eq!(CRAYON_NAMES.len(), CRAYON_COLORS.len());
        assert_eq!(apple_names().len(), APPLE_COLORS.len());
    }
}
