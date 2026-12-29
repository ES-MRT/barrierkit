use super::*;
use crate::binding::Binding;
use crate::elements::forward_key;
use crate::menu::measure_text_weight;
use std::borrow::Cow;

#[derive(PartialEq)]
pub struct SegmentedControl {
    label: Cow<'static, str>,
    segments: Vec<(Cow<'static, str>, Option<Symbol>)>,
    selected: Binding<usize>,
    disabled: bool,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl SegmentedControl {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: impl Into<Binding<usize>>) -> Self {
        Self {
            label: label.into(),
            segments: Vec::new(),
            selected: selection.into(),
            disabled: false,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn segment(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.segments.push((label.into(), None));
        self
    }

    /// A segment drawn as `symbol`, with `label` for accessibility, as `NSSegmentedControl.setImage(_:forSegment:)`.
    pub fn segment_image(mut self, symbol: Symbol, label: impl Into<Cow<'static, str>>) -> Self {
        self.segments.push((label.into(), Some(symbol)));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SegmentedControlStyle) -> SegmentedControlStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: SegmentedControlStyle| style.sized(size))
    }
}

forward_key!(SegmentedControl);

forward_overrides!(SegmentedControl);

impl Component for SegmentedControl {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: SegmentedControlStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let choice = Choice(self.selected.clone());
        let keyed = use_state(|| false);
        let weight = FontWeight::from(style.font.weight as i32);
        let (icon_size, _) = icon_metrics(&style);
        let measured: Vec<f32> = self
            .segments
            .iter()
            .map(|(text, symbol)| match symbol {
                Some(_) => icon_size + 2.0 * (style.image_padding_x - style.segment_padding_x),
                None => measure_text_weight(text, style.font.size as f32, weight).ceil(),
            })
            .collect();
        let rim = style.border.as_ref().map_or(0.0, |(_, width)| *width);
        let edge = |at_the_end: bool| {
            if at_the_end {
                style.padding - rim
            } else {
                style.gap / 2.0
            }
        };
        let edges = |index: usize| edge(index == 0) + edge(index + 1 == measured.len());
        let fitted = |index: usize| measured[index] + 2.0 * style.segment_padding_x;
        let widest = (0..measured.len())
            .map(|index| fitted(index) + edges(index))
            .fold(style.segment_height + 1.0 + edges(0), f32::max);
        let width_of = |index: usize| {
            if style.equal_segments {
                widest - edges(index)
            } else {
                fitted(index)
            }
        };
        let segments = self
            .segments
            .iter()
            .enumerate()
            .map(|(index, (text, symbol))| {
                Segment {
                    width: width_of(index),
                    text: text.clone(),
                    symbol: *symbol,
                    active: choice.is(index),
                    disabled: self.disabled,
                    divider: index > 0 && !choice.is(index) && !choice.is(index - 1),
                    take_focus: choice.is(index) && *keyed.read(),
                    on_select: choice.select(index),
                    style: self.style.clone(),
                }
                .into_element()
            });
        let count = self.segments.len() as f32;
        let (direction, height) = match style.axis {
            Axis::Horizontal => (Direction::Horizontal, style.segment_height),
            Axis::Vertical => (
                Direction::Vertical,
                count * style.segment_height + (count - 1.0).max(0.0) * style.gap,
            ),
        };
        let height = height + 2.0 * style.padding;
        let natural_width = (0..measured.len()).map(width_of).sum::<f32>()
            + (count - 1.0).max(0.0) * style.gap
            + 2.0 * style.padding;

        let group = rect()
            .a11y_role(AccessibilityRole::TabList)
            .a11y_alt(&*self.label)
            .width(match style.axis {
                Axis::Horizontal => Size::px(natural_width),
                Axis::Vertical => Size::fill(),
            })
            .direction(direction)
            .content(Content::flex())
            .padding(Gaps::new_all(style.padding))
            .spacing(style.gap)
            .corner_radius(style.shape.corner_radius(height, height, ambient()))
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .children(segments);
        let root = choice.arrow_keys(dimmed(group, style.opacity), self.segments.len(), keyed);
        let root = if crate::compact::toolbar_glass() {
            rect()
                .child(crate::platform::backdrop::Declared::glass(
                    height / 2.0,
                    (natural_width, height),
                    (0.0, 0.0),
                    crate::platform::backdrop::GlassLook {
                        toolbar: true,
                        ..Default::default()
                    },
                ))
                .child(root)
        } else {
            root
        };
        self.overrides.apply(root)
    }
}

// A symbol shrinks with the title of a small control.
fn icon_metrics(style: &SegmentedControlStyle) -> (f32, f32) {
    let icon: IconButtonStyle = resolve(&Theme::tengen());
    let scale = style.font.size as f32 / ctdesign::SEGMENTED.font_size;
    (icon.icon_size * scale, icon.stroke * scale)
}

#[derive(PartialEq)]
struct Segment {
    width: f32,
    text: Cow<'static, str>,
    symbol: Option<Symbol>,
    active: bool,
    disabled: bool,
    divider: bool,
    take_focus: bool,
    on_select: Callback<(), ()>,
    style: Theme,
}

impl Component for Segment {
    fn render(&self) -> impl IntoElement {
        let style: SegmentedControlStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = use_disabled(self.disabled);
        let paints = Paints::current(control_state(interaction, disabled));
        crate::choices::take_focus_when(interaction, self.take_focus);
        let active = self.active;
        let on_select = self.on_select.clone();
        let (paint, ink) = if active {
            (&style.selected, &style.selected_label)
        } else {
            (&style.segment, &style.label)
        };
        let font = style.font;
        let height = style.segment_height;
        let radius = style.segment_shape.corner_radius(height, height, ambient());

        let segment = rect()
            .width(Size::fill())
            .height(Size::px(height))
            .corner_radius(radius)
            .center()
            .maybe_child(self.symbol.map(|symbol| {
                let (icon_size, stroke) = icon_metrics(&style);
                item_symbol(
                    symbol,
                    icon_size,
                    stroke,
                    paints.color(ink.resolve(control_state(interaction, disabled))),
                )
            }))
            .maybe_child(self.symbol.is_none().then(|| {
                rect()
                    .padding(Gaps::new(
                        0.0,
                        style.segment_padding_x,
                        0.0,
                        style.segment_padding_x,
                    ))
                    .child(
                        label()
                            .text(self.text.clone())
                            .max_lines(1)
                            .with(|el| text_style(el, font))
                            .color(paints.fill(ink)),
                    )
            }))
            .painted(&paints, paint)
            .maybe(self.divider, |el| {
                let top = (height - style.divider_height) / 2.0;
                el.child(
                    segment_divider(&paints, &style.divider, style.divider_height)
                        .position(Position::new_absolute().left(-style.gap / 2.0).top(top)),
                )
            });
        let segment = if active {
            shadowed(segment, &style.selected_shadows)
        } else {
            segment
        };
        interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Tab)
            .a11y_alt(&*self.text)
            .a11y_builder(move |node| node.set_selected(active))
            .width(match style.axis {
                Axis::Horizontal => Size::flex(self.width),
                Axis::Vertical => Size::fill(),
            })
            .height(Size::px(style.segment_height))
            .maybe(!disabled, |el| el.on_press(move |_| on_select.call(())))
            .child(interaction.focus_ring(segment, radius.top_left()))
    }
}
