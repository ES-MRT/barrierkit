use ctdesign::{Font, GAUGE, HAIRLINE, LEVEL_INDICATOR, Rgba};
use freya_components::cache::AssetAge;
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Direction, Gaps, Position, Size};

use crate::animation::use_animated;
use crate::controlled::commit;
use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_is_enabled;
use crate::fonts::measure_face;
use crate::interaction::{control_state, use_interaction};
use crate::style::sized_font;
use crate::styles::{
    CapacityIndicatorStyle, ControlState, GaugeStyle, Painted, Paints, RatingIndicatorStyle,
    RelevancyIndicatorStyle, ShapeStyle, StateValue, Theme, resolve,
};
use crate::symbol::{Symbol, svg_viewer, symbol};
use crate::theme::color;

#[derive(PartialEq)]
pub struct CapacityIndicator {
    label: Cow<'static, str>,
    value: f32,
    segments: Option<u32>,
    warning_value: Option<f32>,
    critical_value: Option<f32>,
    style: Theme,
    overrides: Overrides,
}

impl CapacityIndicator {
    pub fn new(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value,
            segments: None,
            warning_value: None,
            critical_value: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(CapacityIndicatorStyle) -> CapacityIndicatorStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn discrete(mut self, segments: u32) -> Self {
        self.segments = Some(segments.max(1));
        self
    }

    /// The bar turns yellow from this value on.
    pub fn warning_value(mut self, value: f32) -> Self {
        self.warning_value = Some(value);
        self
    }

    /// The bar turns red from this value on, or down from it when it is under `warning_value`.
    pub fn critical_value(mut self, value: f32) -> Self {
        self.critical_value = Some(value);
        self
    }

    fn level<'a>(&self, style: &'a CapacityIndicatorStyle) -> &'a StateValue<ShapeStyle> {
        let falling = self
            .warning_value
            .zip(self.critical_value)
            .is_some_and(|(warning, critical)| critical < warning);
        let reached = |limit: Option<f32>| {
            limit.is_some_and(|limit| {
                if falling {
                    self.value <= limit
                } else {
                    self.value >= limit
                }
            })
        };
        if reached(self.critical_value) {
            &style.critical
        } else if reached(self.warning_value) {
            &style.warning
        } else {
            &style.fill
        }
    }
}

fn soft_cell(style: &CapacityIndicatorStyle, filled: bool, border: Rgba, fill: Rgba) -> Rect {
    let step = HAIRLINE / 2.0;
    let softness = style.edge_softness;
    let [filled_thin, edge, spill, empty_thin] = style.bottom;
    let thin = if filled { filled_thin } else { empty_thin };
    let rings = [
        border,
        border.blend(fill, softness),
        fill.blend(border, softness),
    ];
    let center = rect()
        .width(Size::fill())
        .height(Size::fill())
        .corner_radius(style.ring_radii[rings.len()])
        .background(color(fill));
    let cell = rings
        .iter()
        .enumerate()
        .rev()
        .fold(center, |inner, (index, ring)| {
            let width = BorderWidth {
                top: step,
                right: step,
                bottom: if index == 0 { step - thin } else { step },
                left: step,
            };
            rect()
                .width(Size::fill())
                .height(if index == 0 {
                    Size::px(style.height)
                } else {
                    Size::fill()
                })
                .padding(Gaps::new_all(step))
                .corner_radius(style.ring_radii[index])
                .border(
                    Border::new()
                        .width(width)
                        .alignment(BorderAlignment::Inner)
                        .fill(color(*ring)),
                )
                .child(inner)
        });
    let inset = style.ring_radii[0];
    let line = |top: f32, opacity: f32| {
        rect()
            .position(Position::new_absolute().top(top).left(inset))
            .layer(1)
            .width(Size::func_data(
                move |context| Some(context.parent - 2.0 * inset),
                &inset.to_bits(),
            ))
            .height(Size::px(step))
            .background(color(Rgba {
                a: border.a * opacity,
                ..border
            }))
    };
    cell.maybe(filled, |cell| {
        cell.child(line(style.height - 2.0 * step, edge))
            .child(line(style.height - step, spill))
    })
}

forward_overrides!(CapacityIndicator);

impl Component for CapacityIndicator {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: CapacityIndicatorStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let value = self.value.clamp(0.0, 1.0);
        let fill = self.level(&style);
        let height = style.height;
        let border = style
            .border
            .as_ref()
            .map_or(Rgba::TRANSPARENT, |(paint, _)| paints.color(paint));
        let shade = style.cell_border_shade;
        let track_cell = || {
            soft_cell(
                &style,
                false,
                border,
                paints.color(style.track.resolve(ControlState::default())),
            )
        };
        let filled_cell = |level: Rgba| {
            let rim = Rgba {
                r: level.r * shade,
                g: level.g * shade,
                b: level.b * shade,
                ..level
            };
            soft_cell(&style, true, rim, level)
        };
        let bar = rect()
            .a11y_role(AccessibilityRole::Meter)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_numeric_value(f64::from(value)))
            .width(Size::fill())
            .height(Size::px(height));
        let level = paints.color(fill.resolve(ControlState::default()));
        let mut width = use_state(|| 0.0f32);
        let filled = *width.read() * value;
        let end_radius = if filled < 3.0 * style.ring_radii[0] {
            0.0
        } else {
            style.ring_radii[0]
        };
        let bar = match self.segments {
            None => bar.child(shadowed(
                rect()
                    .width(Size::fill())
                    .height(Size::fill())
                    .on_sized(move |event: Event<SizedEventData>| {
                        width.set_if_modified(event.area.width());
                    })
                    .child(track_cell().width(Size::fill()))
                    .maybe(value > 0.0, |el| {
                        el.child(
                            rect()
                                .position(Position::new_absolute().top(0.0).left(0.0))
                                .layer(1)
                                .width(Size::px(filled))
                                .height(Size::px(height + HAIRLINE / 2.0))
                                .corner_radius((0.0, end_radius, end_radius, 0.0))
                                .overflow(Overflow::Clip)
                                .child(filled_cell(level).width(Size::px(*width.read()))),
                        )
                    }),
                &style.shadows,
            )),
            Some(segments) => bar
                .direction(Direction::Horizontal)
                .content(torin::prelude::Content::flex())
                .spacing(style.segment_gap)
                .children((0..segments).map(|segment| {
                    let filled = (value * segments as f32 - segment as f32).clamp(0.0, 1.0);
                    if filled.round() == 0.0 {
                        return track_cell().width(Size::flex(1.0)).into_element();
                    }
                    filled_cell(level).width(Size::flex(1.0)).into_element()
                })),
        };
        self.overrides.apply(dimmed(bar, style.opacity))
    }
}

#[derive(PartialEq)]
pub struct RelevancyIndicator {
    label: Cow<'static, str>,
    value: f32,
    style: Theme,
    overrides: Overrides,
}

impl RelevancyIndicator {
    pub fn new(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(RelevancyIndicatorStyle) -> RelevancyIndicatorStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(RelevancyIndicator);

impl Component for RelevancyIndicator {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: RelevancyIndicatorStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let value = self.value;
        let mut width = use_state(|| 0.0f32);
        let pitch = style.line_width + style.gap;
        let lines = ((*width.read() * value) / pitch).floor() as usize;
        let relevancy = rect()
            .a11y_role(AccessibilityRole::Meter)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_numeric_value(f64::from(value)))
            .width(Size::fill())
            .height(Size::px(style.height))
            .painted(&paints, &style.track)
            .on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.area.width());
            })
            .child(
                rect()
                    .width(Size::px(lines as f32 * pitch))
                    .height(Size::fill())
                    .painted(&paints, &style.filled)
                    .direction(Direction::Horizontal)
                    .spacing(style.gap)
                    .children((0..lines).map(|_| {
                        rect()
                            .width(Size::px(style.line_width))
                            .height(Size::fill())
                            .background(paints.fill(&style.line))
                            .into_element()
                    })),
            );
        self.overrides.apply(dimmed(relevancy, style.opacity))
    }
}

#[derive(PartialEq)]
pub struct Gauge {
    label: Cow<'static, str>,
    value: f32,
    current: Cow<'static, str>,
    capacity: bool,
    style: Theme,
    overrides: Overrides,
}

impl Gauge {
    pub fn new(
        label: impl Into<Cow<'static, str>>,
        value: f32,
        current: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            current: current.into(),
            capacity: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(GaugeStyle) -> GaugeStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn capacity(mut self, capacity: bool) -> Self {
        self.capacity = capacity;
        self
    }
}

fn gauge_marker(style: &GaugeStyle, value: f32) -> (f32, f32) {
    let radius = (style.size - style.stroke) / 2.0;
    let start = 90.0 + (360.0 - style.arc) / 2.0;
    let angle = (start + style.arc * value).to_radians();
    let center = style.size / 2.0;
    (center + radius * angle.cos(), center + radius * angle.sin())
}

fn scaled_text(content: &str, face: Font, scale: f32) -> Label {
    let size = face.size as f32 * scale;
    sized_font(label().text(content.to_owned()), face.family, size)
        .font_weight(face.weight as i32)
        .line_height(face.line_height as f32 / face.size as f32)
        .max_lines(1)
}

forward_overrides!(Gauge);

impl Component for Gauge {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: GaugeStyle = resolve(&self.style);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let size = style.size;
        let center = size / 2.0;
        let radius = (size - style.stroke) / 2.0;
        let circumference = std::f32::consts::TAU * radius;
        let animated = use_animated(self.value, style.animation);
        let value = if self.capacity { self.value } else { animated };
        let (arc, start) = if self.capacity {
            (360.0, -90.0)
        } else {
            (style.arc, 90.0 + (360.0 - style.arc) / 2.0)
        };
        let whole = circumference * arc / 360.0;
        let (x, y) = gauge_marker(&style, value);
        let arc_svg = |length: f32, opacity: f32, cut: f32| {
            format!(
                r##"<svg viewBox="0 0 {size} {size}"><mask id="cut"><rect width="{size}" height="{size}" fill="#fff"/><circle cx="{x}" cy="{y}" r="{cut}" fill="#000"/></mask><g mask="url(#cut)"><circle cx="{center}" cy="{center}" r="{radius}" fill="none" stroke="currentColor" stroke-opacity="{opacity}" stroke-width="{stroke}" stroke-linecap="round" stroke-dasharray="{length} {circumference}" transform="rotate({start} {center} {center})"/></g></svg>"##,
                stroke = style.stroke,
            )
        };
        let (ring, track, marker, marker_ink) = if self.capacity {
            (
                arc_svg(whole, style.capacity_track_opacity, 0.0),
                &style.capacity_fill,
                arc_svg(circumference * value, 1.0, 0.0),
                &style.capacity_fill,
            )
        } else {
            (
                arc_svg(whole, 1.0, style.marker_size / 2.0 + style.marker_gap),
                &style.track,
                format!(
                    r#"<svg viewBox="0 0 {size} {size}"><circle cx="{x}" cy="{y}" r="{dot}" fill="currentColor"/></svg>"#,
                    dot = style.marker_size / 2.0,
                ),
                &style.marker,
            )
        };
        let layer = |svg: String, paint: &StateValue<ShapeStyle>| {
            svg_viewer(svg)
                .width(Size::px(size))
                .height(Size::px(size))
                .color(color(paints.color(paint.resolve(state))))
        };
        let centered = |drop: f32, text: Label| {
            rect()
                .position(Position::new_absolute())
                .width(Size::px(size))
                .height(Size::px(size))
                .center()
                .offset_y(drop)
                .child(text.color(paints.fill(&style.label)))
        };
        let (largest, drop) = if self.capacity {
            (GAUGE.capacity_font_scale, GAUGE.capacity_drop)
        } else {
            (1.0, 0.0)
        };
        let scale = largest.min(GAUGE.content_width / measure_face(&self.current, style.font));
        let value = self.value;
        let gauge = rect()
            .a11y_role(AccessibilityRole::Meter)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_numeric_value(f64::from(value)))
            .width(Size::px(size))
            .height(Size::px(size))
            .child(layer(ring, track).asset_age(AssetAge::zero()))
            .child(
                rect()
                    .position(Position::new_absolute())
                    .child(layer(marker, marker_ink).asset_age(AssetAge::zero())),
            )
            .child(centered(
                drop,
                scaled_text(&self.current, style.font, scale),
            ))
            .maybe(!self.capacity && !self.label.is_empty(), |gauge| {
                let fit = GAUGE.name_width / measure_face(&self.label, style.name_font);
                gauge.child(centered(
                    GAUGE.name_drop,
                    scaled_text(
                        &self.label,
                        style.name_font,
                        fit.clamp(GAUGE.name_min_scale, 1.0),
                    )
                    .max_width(Size::px(GAUGE.name_width))
                    .text_overflow(TextOverflow::Ellipsis),
                ))
            });
        self.overrides.apply(dimmed(gauge, style.opacity))
    }
}

#[derive(PartialEq)]
pub struct RatingIndicator {
    label: Cow<'static, str>,
    value: State<u32>,
    editable: bool,
    style: Theme,
    overrides: Overrides,
}

impl RatingIndicator {
    pub fn new(label: impl Into<Cow<'static, str>>, value: State<u32>) -> Self {
        Self {
            label: label.into(),
            value,
            editable: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(RatingIndicatorStyle) -> RatingIndicatorStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }
}

forward_overrides!(RatingIndicator);

impl Component for RatingIndicator {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: RatingIndicatorStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let bound = self.value;
        let value = bound.read().min(LEVEL_INDICATOR.stars);
        let editable = self.editable && use_is_enabled();
        let stars = (1..=LEVEL_INDICATOR.stars).map(|star| {
            let ink = if star <= value {
                &style.star
            } else {
                &style.empty_star
            };
            rect()
                .width(Size::px(style.star_size.1))
                .height(Size::px(style.star_size.1))
                .center()
                .offset_y(style.star_drop)
                .maybe(editable, |el| el.on_press(move |_| commit(bound, star)))
                .child(symbol(
                    Symbol::StarFill,
                    style.star_size.0,
                    paints.color(ink.resolve(state)),
                ))
                .into_element()
        });
        let rating = interaction
            .attach(rect(), editable)
            .a11y_role(AccessibilityRole::Slider)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| {
                node.set_numeric_value(f64::from(value));
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(f64::from(LEVEL_INDICATOR.stars));
                node.set_numeric_value_step(1.0);
            })
            .maybe(editable, |el| {
                el.on_key_down(move |event: Event<KeyboardEventData>| match event.key {
                    Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => {
                        commit(bound, value.saturating_sub(1))
                    }
                    Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => {
                        commit(bound, (value + 1).min(LEVEL_INDICATOR.stars))
                    }
                    _ => {}
                })
            })
            .direction(Direction::Horizontal)
            .children(stars);
        self.overrides
            .apply(interaction.focus_ring(dimmed(rating, style.opacity), 0.0))
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;

    use super::*;
    use crate::styles::ControlStyle;

    fn paint(bar: CapacityIndicator) -> &'static str {
        let style = CapacityIndicatorStyle::tengen();
        let level = bar.level(&style);
        if std::ptr::eq(level, &style.critical) {
            "red"
        } else if std::ptr::eq(level, &style.warning) {
            "yellow"
        } else {
            "green"
        }
    }

    #[test]
    fn a_full_bar_is_red_only_when_the_app_sets_its_limits() {
        TestingRunner::new(
            || {
                let bar = |value| CapacityIndicator::new("Disk", value);
                let rising = |value| bar(value).warning_value(0.5).critical_value(0.8);
                let falling = |value| bar(value).warning_value(0.4).critical_value(0.2);
                assert_eq!(paint(bar(1.0)), "green");
                assert_eq!(
                    [0.4, 0.5, 0.8].map(|value| paint(rising(value))),
                    ["green", "yellow", "red"]
                );
                assert_eq!(
                    [0.5, 0.4, 0.2].map(|value| paint(falling(value))),
                    ["green", "yellow", "red"]
                );
                rect()
            },
            (10.0, 10.0).into(),
            |_| {},
            1.0,
        );
    }

    fn texts(gauge: fn() -> Gauge) -> Vec<(String, f32)> {
        let (mut window, ()) = TestingRunner::new(
            move || gauge().into_element(),
            (100.0, 100.0).into(),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.find_many(|node, element| {
            Label::try_downcast(element)
                .map(|label| (label.text.to_string(), node.layout().area.width()))
        })
    }

    #[test]
    fn an_open_gauge_names_itself_and_a_closed_one_does_not() {
        let names =
            |gauge| -> Vec<String> { texts(gauge).into_iter().map(|(text, _)| text).collect() };
        assert_eq!(names(|| Gauge::new("CPU", 0.4, "40")), ["40", "CPU"]);
        assert_eq!(
            names(|| Gauge::new("CPU", 0.4, "40").capacity(true)),
            ["40"]
        );
        assert_eq!(names(|| Gauge::new("", 0.4, "40")), ["40"]);
    }

    #[test]
    fn a_long_value_shrinks_to_fit_the_gauge() {
        let width = texts(|| Gauge::new("", 0.4, "1,024,000"))[0].1;
        assert!(width <= GAUGE.content_width + 1.0, "{width}");
    }
}
