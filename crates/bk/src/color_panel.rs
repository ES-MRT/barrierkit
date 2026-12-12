// shortcut: wheel and slider modes only (gray, RGB, HSB); color lists, image palettes, pencils, CMYK and the color space menu wait for an app that needs them.

use std::cell::Cell;
use std::f32::consts::TAU;

use ctdesign::{COLOR_PANEL, HAIRLINE, Rgba, SUBHEADLINE};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, CursorPoint, Direction, Position, Size};

use crate::app::{UtilityWindow, defaults::app_id, use_app_storage, window_root};
use crate::color_picker::{hex, hsb_to_rgb, rgb_to_hsb};
use crate::controls::TextField;
use crate::i18n::text;
use crate::interaction::use_interaction;
use crate::level::{KNOB_ABOVE_FILL, on_drag};
use crate::platform::{PanelBehavior, WindowOptions, WindowResizability};
use crate::popup_button::PopUpButton;
use crate::style::{Palette, text};
use crate::symbol::{Symbol, stroked_symbol};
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

#[derive(Clone)]
pub(crate) struct Target {
    pub(crate) id: u64,
    pub(crate) on_change: Callback<Rgba, ()>,
}

impl PartialEq for Target {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Shared {
    pub(crate) color: Rgba,
    hsb: (f32, f32, f32),
    pub(crate) target: Option<Target>,
    open: bool,
}

thread_local! {
    // One panel per app, as `NSColorPanel.shared`; the kit's windows share the main thread.
    static PANEL: State<Shared> = State::create_global(Shared {
        color: WHITE,
        hsb: (0.0, 0.0, 1.0),
        target: None,
        open: false,
    });
    static NEXT_TARGET: Cell<u64> = const { Cell::new(1) };
}

pub(crate) fn shared() -> State<Shared> {
    PANEL.with(|panel| *panel)
}

pub(crate) fn next_target_id() -> u64 {
    NEXT_TARGET.with(|next| next.replace(next.get() + 1))
}

/// Shows the panel with `color`; `target` gets every change until another well takes the panel.
pub(crate) fn present(color: Rgba, target: Option<Target>) {
    let mut panel = shared();
    let was_open = {
        let mut shared = panel.write();
        shared.color = color;
        shared.hsb = hsb_keeping_hue(shared.hsb, color);
        shared.target = target;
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
    let mut panel = shared();
    let target = {
        let mut shared = panel.write();
        shared.color = color;
        shared.hsb = hsb_keeping_hue(shared.hsb, color);
        shared.target.clone()
    };
    if let Some(target) = target {
        target.on_change.call(color);
    }
}

// A gray has no hue and black no saturation either; the panel keeps the last ones, as NSColorPanel.
fn hsb_keeping_hue(last: (f32, f32, f32), color: Rgba) -> (f32, f32, f32) {
    match rgb_to_hsb(color) {
        (_, _, 0.0) => (last.0, last.1, 0.0),
        (_, 0.0, brightness) => (last.0, 0.0, brightness),
        hsb => hsb,
    }
}

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    Wheel,
    Sliders,
}

#[derive(PartialEq)]
struct PanelView;

impl Component for PanelView {
    fn render(&self) -> impl IntoElement {
        use_drop(|| {
            let mut panel = shared();
            let mut shared = panel.write();
            shared.open = false;
            shared.target = None;
        });
        let mode = use_app_storage("NSColorPanelMode", Mode::Wheel);
        let sliders = use_app_storage("NSColorPanelSliders", 0usize);
        let palette = Palette::current();
        let current = shared().read().color;
        rect()
            .width(Size::px(COLOR_PANEL.width))
            .background(color(palette.window_background))
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(COLOR_PANEL.toolbar))
                    .direction(Direction::Horizontal)
                    .main_align(Alignment::Center)
                    .child(mode_button(
                        mode,
                        Mode::Wheel,
                        wheel_disc(20.0, 1.0).into_element(),
                        &palette,
                    ))
                    .child(mode_button(mode, Mode::Sliders, sliders_icon(), &palette)),
            )
            .child(match *mode.read() {
                Mode::Wheel => WheelPicker { current }.into_element(),
                Mode::Sliders => slider_picker(current, sliders),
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

fn mode_button(mut mode: State<Mode>, this: Mode, icon: Element, palette: &Palette) -> Element {
    let selected = *mode.read() == this;
    let fill = if selected {
        palette.system_fill
    } else {
        Rgba {
            a: 0.0,
            ..palette.system_fill
        }
    };
    rect()
        .width(Size::px(COLOR_PANEL.mode_width))
        .height(Size::px(COLOR_PANEL.toolbar - 1.0))
        .corner_radius(COLOR_PANEL.mode_radius)
        .background(color(fill))
        .center()
        .a11y_role(AccessibilityRole::Button)
        .child(icon)
        .on_press(move |_| mode.set(this))
        .into_element()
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
        .child(line(hsb_to_rgb(0.0, 0.7, 0.95), 4.0))
        .child(line(hsb_to_rgb(0.36, 0.7, 0.8), 11.0))
        .child(line(hsb_to_rgb(0.6, 0.7, 0.95), 7.0))
        .into_element()
}

fn wheel_disc(diameter: f32, brightness: f32) -> Rect {
    // AppKit puts red at 3 o'clock and turns counterclockwise; Freya's conic turns clockwise from 12.
    let stops = (0..=12).map(|step| {
        let hue = (0.25 - step as f32 / 12.0).rem_euclid(1.0);
        GradientStop::new(color(hsb_to_rgb(hue, 1.0, 1.0)), step as f32 * 100.0 / 12.0)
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
        let wheel = on_drag(
            interaction.attach(wheel_disc(COLOR_PANEL.wheel, brightness), true),
            interaction,
            use_state(Default::default),
            use_state(|| 0u8),
            move |point: CursorPoint| {
                let (dx, dy) = (point.x as f32 - radius, radius - point.y as f32);
                (
                    dy.atan2(dx).rem_euclid(TAU) / TAU,
                    (dx.hypot(dy) / radius).min(1.0),
                )
            },
            move |(hue, saturation): (f32, f32)| {
                // A black wheel cannot show a hue: AppKit lifts brightness off zero when you pick on it.
                set(Rgba {
                    a: alpha,
                    ..hsb_to_rgb(hue, saturation, brightness.max(1.0 / 255.0))
                })
            },
        )
        .child(
            rect()
                .position(
                    Position::new_absolute()
                        .left(x - COLOR_PANEL.crosshair / 2.0)
                        .top(y - COLOR_PANEL.crosshair / 2.0),
                )
                .width(Size::px(COLOR_PANEL.crosshair))
                .height(Size::px(COLOR_PANEL.crosshair))
                .corner_radius(COLOR_PANEL.crosshair / 2.0)
                .border(
                    Border::new()
                        .width(1.5)
                        .fill(color(Rgba { a: 0.8, ..BLACK })),
                ),
        );
        let margin = COLOR_PANEL.margin;
        rect()
            .width(Size::fill())
            .height(Size::px(COLOR_PANEL.wheel_picker))
            .padding((margin + 10.0, margin, 0.0, margin))
            .child(rect().width(Size::fill()).center().child(wheel))
            .child(rect().height(Size::px(20.0)))
            .child(ColorSlider {
                width: COLOR_PANEL.width - 2.0 * margin,
                stops: vec![hsb_to_rgb(hue, saturation, 1.0), BLACK],
                value: 1.0 - brightness,
                on_change: Callback::new(move |value: f32| {
                    set(Rgba {
                        a: alpha,
                        ..hsb_to_rgb(hue, saturation, 1.0 - value)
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
        text!("opacity"),
        ColorSlider {
            width: COLOR_PANEL.short_track,
            stops: vec![Rgba { a: 0.0, ..opaque }, opaque],
            value: current.a,
            on_change: Callback::new(move |a: f32| set(Rgba { a, ..opaque })),
            checkered: true,
        },
        format!("{}%", (current.a * 100.0).round()),
        move |typed| percent(&typed).map(|a| Rgba { a, ..opaque }),
    )
}

fn percent(typed: &str) -> Option<f32> {
    let value: f32 = typed.trim().trim_end_matches('%').trim().parse().ok()?;
    Some((value / 100.0).clamp(0.0, 1.0))
}

fn channel(typed: &str) -> Option<f32> {
    let value: f32 = typed.trim().parse().ok()?;
    Some((value / 255.0).clamp(0.0, 1.0))
}

fn parse_hex(typed: &str) -> Option<Rgba> {
    let digits = typed.trim().trim_start_matches('#');
    if digits.len() != 6 {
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

fn labelled_row(
    caption: &'static str,
    slider: ColorSlider,
    shown: String,
    parse: impl Fn(String) -> Option<Rgba> + 'static,
) -> Element {
    rect()
        .width(Size::fill())
        .padding((9.0, 0.0, 0.0, 0.0))
        .child(text(caption, SUBHEADLINE, Palette::current().label))
        .child(
            rect()
                .width(Size::fill())
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .spacing(8.0)
                .child(slider)
                .child(ValueField {
                    shown,
                    parse: Callback::new(parse),
                }),
        )
        .into_element()
}

fn slider_row(
    caption: &'static str,
    stops: Vec<Rgba>,
    value: f32,
    shown: String,
    to_color: impl Fn(f32) -> Rgba + Copy + 'static,
    parse: impl Fn(&str) -> Option<f32> + 'static,
) -> Element {
    labelled_row(
        caption,
        ColorSlider {
            width: COLOR_PANEL.short_track,
            stops,
            value,
            on_change: Callback::new(move |value: f32| set(to_color(value))),
            checkered: false,
        },
        shown,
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
            rect()
                .width(Size::px(COLOR_PANEL.gray_well))
                .height(Size::px(COLOR_PANEL.gray_well))
                .background(color(Rgba { a: 1.0, ..well }))
                .border(
                    Border::new()
                        .width(HAIRLINE)
                        .fill(color(Palette::current().separator)),
                )
                .a11y_role(AccessibilityRole::ColorWell)
                .on_press(move |_| set(well))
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

fn rgb_rows(current: Rgba) -> Vec<Element> {
    let row = |caption, value: f32, with: fn(Rgba, f32) -> Rgba| {
        slider_row(
            caption,
            vec![
                with(Rgba { a: 1.0, ..current }, 0.0),
                with(Rgba { a: 1.0, ..current }, 1.0),
            ],
            value,
            format!("{}", (value * 255.0).round()),
            move |value| with(current, value),
            channel,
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
            .child(text(
                text!("hex-color"),
                SUBHEADLINE,
                Palette::current().label,
            ))
            .child(ValueField {
                shown: hex(current).trim_start_matches('#').to_owned(),
                parse: Callback::new(move |typed: String| {
                    parse_hex(&typed).map(|c| Rgba { a: alpha, ..c })
                }),
            })
            .into_element(),
    ]
}

fn hsb_rows(current: Rgba) -> Vec<Element> {
    let (hue, saturation, brightness) = shared().read().hsb;
    let alpha = current.a;
    let hsb = move |h: f32, s: f32, b: f32| Rgba {
        a: alpha,
        ..hsb_to_rgb(h, s, b)
    };
    vec![
        slider_row(
            text!("hue"),
            (0..=6)
                .map(|step| hsb_to_rgb(step as f32 / 6.0, 1.0, 1.0))
                .collect(),
            hue,
            format!("{}°", (hue * 360.0).round()),
            move |h| hsb(h, saturation, brightness),
            |typed| {
                Some(
                    typed
                        .trim()
                        .trim_end_matches('°')
                        .parse::<f32>()
                        .ok()?
                        .rem_euclid(360.0)
                        / 360.0,
                )
            },
        ),
        slider_row(
            text!("saturation"),
            vec![
                hsb_to_rgb(hue, 0.0, brightness),
                hsb_to_rgb(hue, 1.0, brightness),
            ],
            saturation,
            format!("{}%", (saturation * 100.0).round()),
            move |s| hsb(hue, s, brightness),
            percent,
        ),
        slider_row(
            text!("brightness"),
            vec![BLACK, hsb_to_rgb(hue, saturation, 1.0)],
            brightness,
            format!("{}%", (brightness * 100.0).round()),
            move |b| hsb(hue, saturation, b),
            percent,
        ),
    ]
}

fn slider_picker(current: Rgba, kind: State<usize>) -> Element {
    let rows = match *kind.read() {
        0 => gray_rows(current),
        1 => rgb_rows(current),
        _ => hsb_rows(current),
    };
    rect()
        .width(Size::fill())
        .height(Size::px(COLOR_PANEL.slider_picker))
        .padding((
            COLOR_PANEL.margin,
            COLOR_PANEL.margin,
            0.0,
            COLOR_PANEL.margin,
        ))
        .child(
            rect().width(Size::px(COLOR_PANEL.popup_width)).child(
                PopUpButton::new(text!("color-sliders"), kind)
                    .item(text!("gray-scale-slider"))
                    .item(text!("rgb-sliders"))
                    .item(text!("hsb-sliders")),
            ),
        )
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(COLOR_PANEL.slider_rows))
                .children(rows),
        )
        .child(opacity_row(current))
        .into_element()
}

#[derive(PartialEq)]
struct BottomRow {
    current: Rgba,
}

impl Component for BottomRow {
    fn render(&self) -> impl IntoElement {
        let current = self.current;
        let palette = Palette::current();
        let count = (COLOR_PANEL.columns * COLOR_PANEL.rows) as usize;
        let mut favorites = use_app_storage("NSColorPanelFavorites", vec![None::<[f32; 4]>; count]);
        let separator = palette.separator;
        let outline = Border::new()
            .width(HAIRLINE)
            .alignment(BorderAlignment::Inner)
            .fill(color(separator));
        let saved_colors = favorites.read().clone();
        let swatch_outline = outline.clone();
        let swatch = move |index: usize, saved: Option<[f32; 4]>| {
            let fill = saved.map(|[r, g, b, a]| Rgba { r, g, b, a });
            rect()
                .width(Size::px(COLOR_PANEL.swatch))
                .height(Size::px(COLOR_PANEL.swatch))
                .corner_radius(COLOR_PANEL.swatch_radius)
                .background(color(fill.unwrap_or(Rgba {
                    a: 0.0,
                    ..separator
                })))
                .border(swatch_outline.clone())
                .a11y_role(AccessibilityRole::ColorWell)
                .on_press(move |_| match fill {
                    Some(fill) => set(fill),
                    // shortcut: a click on an empty favorite keeps the panel's color; AppKit takes a drag from the well.
                    None => {
                        let Rgba { r, g, b, a } = shared().read().color;
                        if let Some(slot) = favorites.write().get_mut(index) {
                            *slot = Some([r, g, b, a]);
                        }
                    }
                })
                .into_element()
        };
        let columns = COLOR_PANEL.columns as usize;
        let grid = saved_colors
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
            });
        let eyedropper = rect()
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
                            .border(outline.clone())
                            .a11y_role(AccessibilityRole::ColorWell)
                            .a11y_alt(hex(current)),
                    )
                    .child(eyedropper),
            )
            .child(rect().spacing(COLOR_PANEL.swatch_gap).children(grid))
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

#[derive(PartialEq)]
struct ColorSlider {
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
        let columns = (width / square).ceil() as usize;
        // Squares are the track's own children, so the gradient one layer up covers them and the knob covers both.
        let checker = (0..3 * columns).filter(|_| self.checkered).map(move |i| {
            let (row, column) = (i / columns, i % columns);
            let level = if (row + column) % 2 == 0 { 0.55 } else { 0.95 };
            rect()
                .position(
                    Position::new_absolute()
                        .left(column as f32 * square)
                        .top(row as f32 * square),
                )
                .width(Size::px(square))
                .height(Size::px(square))
                .background(color(Rgba {
                    r: level,
                    g: level,
                    b: level,
                    a: 1.0,
                }))
                .into_element()
        });
        on_drag(
            interaction
                .attach(rect(), true)
                .a11y_role(AccessibilityRole::Slider)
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
            move |value: f32| on_change.call(value),
        )
    }
}

#[derive(PartialEq)]
struct ValueField {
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
        TextField::new(typed, "")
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
    use super::*;

    #[test]
    fn value_fields_read_what_appkit_shows() {
        assert_eq!(percent("50%"), Some(0.5));
        assert_eq!(percent(" 120 "), Some(1.0));
        assert_eq!(channel("255"), Some(1.0));
        assert_eq!(parse_hex("#337FE5").map(hex), Some("#337FE5".to_owned()));
        assert_eq!(parse_hex("337FE"), None);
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
        let red = hsb_keeping_hue(last, hsb_to_rgb(0.0, 1.0, 1.0));
        assert_eq!((red.1, red.2), (1.0, 1.0));
    }
}
