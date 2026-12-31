use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_disabled;
use crate::i18n::text;
use std::borrow::Cow;

use ctdesign::{ACCENT_SWATCHES, ACCENTS, ControlSize, MULTICOLOR, Rgba};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size};

use crate::accessibility::AccessibilityModifiers;
use crate::backdrop::Tint;
use crate::binding::Binding;
use crate::controls::{dimmed, edge_label, inner_border, labeled, opacity_when, shadowed};
use crate::interaction::{Interaction, control_state, ring, use_interaction};
use crate::layout::ambient;
use crate::style::with_font;
use crate::styles::Painted;
use crate::styles::{
    Axis, ChoiceCardsStyle, ControlState, IconPickerStyle, LayoutDirection, Paints,
    PalettePickerStyle, RadioGroupStyle, ShapeStyle, StateValue, Theme, resolve,
};
use crate::symbol::Image;
use crate::theme::color;

#[derive(Clone, PartialEq)]
pub(crate) struct Choice<T: 'static = usize>(pub(crate) Binding<T>);

impl<T: Copy + PartialEq + From<usize> + 'static> Choice<T> {
    pub(crate) fn is(&self, index: usize) -> bool {
        self.0.get() == T::from(index)
    }

    fn chosen(&self, count: usize) -> Option<usize> {
        (0..count).find(|index| self.is(*index))
    }

    pub(crate) fn select(&self, index: usize) -> Callback<(), ()> {
        let selected = self.0.clone();
        Callback::new(move |_| {
            let index = T::from(index);
            if selected.get() != index {
                selected.set(index);
            }
        })
    }
}

// WAI-ARIA APG radio group and tabs: Tab stops once, at the chosen option or else at the first, and the arrows
// move the choice, wrap at the ends and give the option they choose the focus.
pub(crate) struct OptionGroup<T: 'static = usize> {
    choice: Choice<T>,
    count: usize,
    pub(crate) chosen: Option<usize>,
    pub(crate) disabled: bool,
    keyed: State<Option<usize>>,
}

pub(crate) fn use_option_group<T: Copy + PartialEq + From<usize> + 'static>(
    selection: impl Into<Binding<T>>,
    count: usize,
    disabled: bool,
) -> OptionGroup<T> {
    let choice = Choice(selection.into());
    OptionGroup {
        chosen: choice.chosen(count),
        choice,
        count,
        disabled: use_disabled(disabled),
        keyed: use_state(|| None),
    }
}

impl<T: Copy + PartialEq + From<usize> + 'static> OptionGroup<T> {
    pub(crate) fn option(&self, index: usize) -> GroupOption<T> {
        GroupOption {
            choice: self.choice.clone(),
            index,
            selected: self.chosen == Some(index),
            tab_stop: self.chosen.unwrap_or(0) == index,
            disabled: self.disabled,
            keyed: self.keyed,
        }
    }

    // Whether a line stands before the option: only between two that are not chosen.
    pub(crate) fn divides(&self, index: usize) -> bool {
        index > 0 && self.chosen != Some(index) && self.chosen != Some(index - 1)
    }

    pub(crate) fn arrow_keys(&self, root: Rect) -> Rect {
        if self.disabled || self.count == 0 {
            return root;
        }
        let (choice, count, mut keyed) = (self.choice.clone(), self.count, self.keyed);
        let right_to_left = ambient() == LayoutDirection::RightToLeft;
        root.on_key_down(move |event: Event<KeyboardEventData>| {
            let forward = match event.key {
                Key::Named(NamedKey::ArrowUp) => false,
                Key::Named(NamedKey::ArrowDown) => true,
                Key::Named(NamedKey::ArrowLeft) => right_to_left,
                Key::Named(NamedKey::ArrowRight) => !right_to_left,
                _ => return,
            };
            event.stop_propagation();
            let chosen = choice.chosen(count);
            let next = match chosen {
                Some(index) if forward => (index + 1) % count,
                Some(index) => (index + count - 1) % count,
                None if forward => 0,
                None => count - 1,
            };
            if chosen != Some(next) {
                keyed.set(Some(next));
                choice.select(next).call(());
            }
        })
    }
}

#[derive(PartialEq)]
pub(crate) struct GroupOption<T: 'static = usize> {
    choice: Choice<T>,
    index: usize,
    pub(crate) selected: bool,
    pub(crate) disabled: bool,
    tab_stop: bool,
    keyed: State<Option<usize>>,
}

impl<T: Copy + PartialEq + From<usize> + 'static> GroupOption<T> {
    pub(crate) fn use_interaction(&self) -> Interaction {
        let interaction = use_interaction();
        let chosen = use_reactive(&self.selected.then_some(self.index));
        let mut keyed = self.keyed;
        use_side_effect(move || {
            let chosen = *chosen.read();
            if chosen.is_some() && *keyed.peek() == chosen {
                keyed.set(None);
                interaction.request_focus();
            }
        });
        interaction
    }

    pub(crate) fn attach(
        &self,
        interaction: Interaction,
        element: Rect,
        role: AccessibilityRole,
        name: &str,
    ) -> Rect {
        let selected = self.selected;
        // An option that keeps the focus without being chosen stays a stop, or Tab would start over from it.
        let focusable = if self.tab_stop || interaction.focused() {
            Focusable::Enabled
        } else {
            Focusable::Unknown
        };
        interaction
            .attach(element, !self.disabled)
            .a11y_role(role)
            .accessibility_label(name)
            .a11y_builder(|node| match role {
                AccessibilityRole::Tab => node.set_selected(selected),
                _ => node.set_toggled(selected.into()),
            })
            .maybe(!self.disabled, |el| {
                let select = self.choice.select(self.index);
                el.a11y_focusable(focusable)
                    .on_press(move |_| select.call(()))
            })
    }
}

fn choice_group(
    label: &str,
    axis: Axis,
    spacing: f32,
    wraps: bool,
    options: impl Iterator<Item = Element>,
) -> Rect {
    rect()
        .a11y_role(AccessibilityRole::RadioGroup)
        .a11y_alt(label)
        .direction(match axis {
            Axis::Horizontal => Direction::Horizontal,
            Axis::Vertical => Direction::Vertical,
        })
        .spacing(spacing)
        .maybe(wraps, |el| el.content(Content::wrap_spacing(spacing)))
        .children(options)
}

fn dimmed_when(element: Rect, disabled: bool, opacity: f32, disabled_opacity: f32) -> Rect {
    dimmed(element, opacity_when(disabled, opacity, disabled_opacity))
}

#[derive(PartialEq)]
pub struct RadioGroup {
    label: Cow<'static, str>,
    options: Vec<Cow<'static, str>>,
    selected: State<usize>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl RadioGroup {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: State<usize>) -> Self {
        Self {
            label: label.into(),
            options: Vec::new(),
            selected: selection,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn tint(self, tint: Tint) -> Self {
        self.style(move |style: RadioGroupStyle| style.tinted(tint))
    }

    pub fn style(mut self, restyle: impl Fn(RadioGroupStyle) -> RadioGroupStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: RadioGroupStyle| style.sized(size))
    }

    pub fn option(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.options.push(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(RadioGroup);

impl Component for RadioGroup {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: RadioGroupStyle = resolve(&self.style);
        let group = use_option_group(self.selected, self.options.len(), self.disabled);
        let options = self.options.iter().enumerate().map(|(index, text)| {
            RadioOption {
                text: text.clone(),
                option: group.option(index),
                style: self.style.clone(),
            }
            .into_element()
        });
        let root = choice_group(&self.label, style.axis, style.spacing, false, options);
        self.overrides.apply(group.arrow_keys(root))
    }
}

#[derive(PartialEq)]
struct RadioOption {
    text: Cow<'static, str>,
    option: GroupOption,
    style: Theme,
}

impl Component for RadioOption {
    fn render(&self) -> impl IntoElement {
        let style: RadioGroupStyle = resolve(&self.style);
        let interaction = self.option.use_interaction();
        let disabled = self.option.disabled;
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let direction = ambient();
        let size = style.button_size;
        let dot = style.dot_size;
        let selected = self.option.selected;
        let radius = style.button_shape.corner_radius(size, size, direction);
        let paint = if selected {
            &style.fill
        } else {
            &style.button_background
        };

        let circle = rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(radius)
            .center()
            .painted(&paints, paint)
            .map(
                style
                    .button_border
                    .as_ref()
                    .filter(|_| !selected && !disabled && !state.pressed),
                |el, border| el.border(inner_border(&paints, border)),
            )
            .maybe(selected, |el| {
                el.child(
                    rect()
                        .width(Size::px(dot))
                        .height(Size::px(dot))
                        .corner_radius(style.dot_shape.corner_radius(dot, dot, direction))
                        .painted(&paints, &style.dot),
                )
            });
        let opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);
        let circle = interaction.focus_ring(
            dimmed(shadowed(circle, &style.button_shadows), opacity),
            radius.top_left(),
        );

        let row = self.option.attach(
            interaction,
            rect(),
            AccessibilityRole::RadioButton,
            &self.text,
        );
        match style.label_position {
            None => row
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .child(circle),
            Some(edge) => labeled(
                row,
                circle,
                edge_label(
                    self.text.clone(),
                    style.label_font,
                    paints.fill(&style.label),
                    opacity,
                ),
                edge,
                style.label_gap,
            ),
        }
    }
}

pub fn swatch_name(id: &'static str) -> &'static str {
    match id {
        "blue" => text!("accent-blue"),
        "purple" => text!("accent-purple"),
        "pink" => text!("accent-pink"),
        "red" => text!("accent-red"),
        "orange" => text!("accent-orange"),
        "yellow" => text!("accent-yellow"),
        "green" => text!("accent-green"),
        "graphite" => text!("accent-graphite"),
        _ => id,
    }
}

#[derive(PartialEq)]
pub struct PalettePicker {
    label: Cow<'static, str>,
    multicolor: Option<Cow<'static, str>>,
    swatches: Vec<(Cow<'static, str>, Rgba)>,
    accents: bool,
    selected: State<Option<usize>>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl PalettePicker {
    pub fn new<S: Clone + Into<Cow<'static, str>>>(
        label: impl Into<Cow<'static, str>>,
        swatches: &[(S, Rgba)],
        selection: State<Option<usize>>,
    ) -> Self {
        Self {
            label: label.into(),
            multicolor: None,
            swatches: swatches
                .iter()
                .map(|(name, fill)| (name.clone().into(), *fill))
                .collect(),
            accents: false,
            selected: selection,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn accents(label: impl Into<Cow<'static, str>>, selection: State<Option<usize>>) -> Self {
        Self {
            accents: true,
            ..Self::new(label, &ACCENT_SWATCHES, selection)
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(PalettePickerStyle) -> PalettePickerStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn multicolor(mut self, name: impl Into<Cow<'static, str>>) -> Self {
        self.multicolor = Some(name.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn fill_of(&self, name: &str, fill: Rgba) -> Rgba {
        let resolved = crate::theme::resolved();
        ACCENTS
            .iter()
            .find(|accent| self.accents && accent.name == name)
            .map_or(fill, |accent| {
                accent
                    .colors(resolved.scheme.is_dark(), resolved.contrast)
                    .control
            })
    }
}

forward_overrides!(PalettePicker);

impl Component for PalettePicker {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: PalettePickerStyle = resolve(&self.style);
        let count = self.swatches.len() + usize::from(self.multicolor.is_some());
        let group = use_option_group(self.selected, count, self.disabled);
        let swatches = self
            .multicolor
            .clone()
            .map(|name| (name, None))
            .into_iter()
            .chain(self.swatches.iter().map(|(name, fill)| {
                let shown = match name {
                    Cow::Borrowed(id) => swatch_name(id).into(),
                    Cow::Owned(_) => name.clone(),
                };
                (shown, Some(self.fill_of(name, *fill)))
            }))
            .enumerate()
            .map(|(index, (name, fill))| {
                Swatch {
                    name,
                    fill,
                    option: group.option(index),
                    style: self.style.clone(),
                }
                .into_element()
            });
        let root = choice_group(
            &self.label,
            style.axis,
            style.spacing,
            style.wraps,
            swatches,
        );
        self.overrides.apply(group.arrow_keys(root))
    }
}

#[derive(PartialEq)]
struct Swatch {
    name: Cow<'static, str>,
    fill: Option<Rgba>,
    option: GroupOption<Option<usize>>,
    style: Theme,
}

impl Component for Swatch {
    fn render(&self) -> impl IntoElement {
        let style: PalettePickerStyle = resolve(&self.style);
        let interaction = self.option.use_interaction();
        let disabled = self.option.disabled;
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let size = style.swatch_size;
        let radius = style.swatch_shape.corner_radius(size, size, ambient());
        let selected = self.option.selected;

        let mut dot =
            shadowed(
                rect()
                    .width(Size::px(size))
                    .height(Size::px(size))
                    .corner_radius(radius)
                    .map(self.fill, |el, fill| el.background(color(fill)))
                    .maybe(self.fill.is_none(), |el| {
                        el.background(ConicGradient::new().stops(
                            MULTICOLOR.iter().enumerate().map(|(index, stop)| {
                                GradientStop::new(
                                    color(*stop),
                                    index as f32 * 100.0 / (MULTICOLOR.len() - 1) as f32,
                                )
                            }),
                        ))
                    })
                    .bordered(&paints, style.swatch_border.as_ref()),
                &style.swatch_shadows,
            );
        if selected {
            let gap = style.selection_gap;
            dot = dot.child(ring(
                rect()
                    .position(Position::new_absolute().left(-gap).top(-gap))
                    .width(Size::px(size + 2.0 * gap))
                    .height(Size::px(size + 2.0 * gap)),
                radius.top_left() + gap,
                paints.color(style.selection.resolve(state)),
            ));
            dot = focus_ring_around(interaction, dot, (size, size), radius.top_left(), gap);
        } else {
            dot = interaction.focus_ring(dot, radius.top_left());
        }

        let column = self
            .option
            .attach(
                interaction,
                rect(),
                AccessibilityRole::RadioButton,
                &self.name,
            )
            .width(Size::px(style.column_width))
            .direction(Direction::Vertical)
            .cross_align(Alignment::Center)
            .spacing(style.name_gap)
            .child(dot)
            .child(
                with_font(
                    label().text(if selected || interaction.hovered() {
                        self.name.clone()
                    } else {
                        "".into()
                    }),
                    style.name_font,
                )
                .max_lines(1)
                .color(paints.fill(&style.name)),
            );
        dimmed_when(column, disabled, style.opacity, style.disabled_opacity)
    }
}

#[derive(PartialEq)]
pub struct ChoiceCards {
    label: Cow<'static, str>,
    options: Vec<(Cow<'static, str>, Element)>,
    selected: State<usize>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl ChoiceCards {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: State<usize>) -> Self {
        Self {
            label: label.into(),
            options: Vec::new(),
            selected: selection,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ChoiceCardsStyle) -> ChoiceCardsStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn option(
        mut self,
        caption: impl Into<Cow<'static, str>>,
        preview: impl IntoElement,
    ) -> Self {
        self.options.push((caption.into(), preview.into_element()));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(ChoiceCards);

impl Component for ChoiceCards {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: ChoiceCardsStyle = resolve(&self.style);
        let group = use_option_group(self.selected, self.options.len(), self.disabled);
        let cards = self
            .options
            .iter()
            .enumerate()
            .map(|(index, (caption, preview))| {
                Card {
                    caption: caption.clone(),
                    preview: preview.clone(),
                    option: group.option(index),
                    style: self.style.clone(),
                }
                .into_element()
            });
        let root = choice_group(&self.label, style.axis, style.spacing, style.wraps, cards);
        self.overrides.apply(group.arrow_keys(root))
    }
}

#[derive(PartialEq)]
struct Card {
    caption: Cow<'static, str>,
    preview: Element,
    option: GroupOption,
    style: Theme,
}

impl Component for Card {
    fn render(&self) -> impl IntoElement {
        let style: ChoiceCardsStyle = resolve(&self.style);
        let interaction = self.option.use_interaction();
        let disabled = self.option.disabled;
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let (width, height) = style.card_size;
        let radius = style.card_shape.corner_radius(width, height, ambient());
        let selected = self.option.selected;

        let outline = style.card_border.as_ref().map(|border| {
            rect()
                .position(Position::new_absolute().left(0.0).top(0.0))
                .width(Size::fill())
                .height(Size::percent(100.0))
                .corner_radius(radius)
                .border(inner_border(&paints, border))
        });
        let mut card = shadowed(
            rect().corner_radius(radius).child(
                rect()
                    .width(Size::px(width))
                    .height(Size::px(height))
                    .corner_radius(radius)
                    .overflow(Overflow::Clip)
                    .child(self.preview.clone())
                    .map(outline, |el, outline| el.child(outline)),
            ),
            &style.card_shadows,
        );
        if selected {
            let gap = style.selection_gap;
            card = card.child(ring(
                rect()
                    .position(Position::new_absolute().left(-gap).top(-gap))
                    .width(Size::px(width + 2.0 * gap))
                    .height(Size::px(height + 2.0 * gap)),
                radius.top_left() + gap,
                paints.color(style.selection.resolve(state)),
            ));
            card = focus_ring_around(interaction, card, (width, height), radius.top_left(), gap);
        } else {
            card = interaction.focus_ring(card, radius.top_left());
        }

        let (font, ink) = if selected {
            (style.selected_caption_font, &style.selected_caption)
        } else {
            (style.caption_font, &style.caption)
        };
        let column = self
            .option
            .attach(
                interaction,
                rect(),
                AccessibilityRole::RadioButton,
                &self.caption,
            )
            .direction(Direction::Vertical)
            .cross_align(Alignment::Center)
            .spacing(style.caption_gap)
            .child(card)
            .child(
                with_font(label().text(self.caption.clone()), font)
                    .max_lines(1)
                    .color(paints.fill(ink)),
            );
        dimmed_when(column, disabled, style.opacity, style.disabled_opacity)
    }
}

type IconGroup = (Cow<'static, str>, Vec<(Cow<'static, str>, Image)>);

/// Images under group headings, one of which may be chosen; indices run on from one group to the next.
#[derive(PartialEq)]
pub struct IconPicker {
    label: Cow<'static, str>,
    groups: Vec<IconGroup>,
    selected: State<Option<usize>>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl IconPicker {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: State<Option<usize>>) -> Self {
        Self {
            label: label.into(),
            groups: Vec::new(),
            selected: selection,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(IconPickerStyle) -> IconPickerStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    /// A heading and its images, each with the name a screen reader says.
    pub fn group<S: Into<Cow<'static, str>>>(
        mut self,
        title: impl Into<Cow<'static, str>>,
        icons: impl IntoIterator<Item = (S, Image)>,
    ) -> Self {
        let icons = icons.into_iter().map(|(name, image)| (name.into(), image));
        self.groups.push((title.into(), icons.collect()));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(IconPicker);

impl Component for IconPicker {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: IconPickerStyle = resolve(&self.style);
        let heading = paints_color(&style.heading);
        let count = self.groups.iter().map(|(_, icons)| icons.len()).sum();
        let group = use_option_group(self.selected, count, self.disabled);
        let starts = self.groups.iter().scan(0, |next, (_, icons)| {
            let start = *next;
            *next += icons.len();
            Some(start)
        });
        let groups = self
            .groups
            .iter()
            .zip(starts)
            .map(|((title, icons), start)| {
                let rows = icons.chunks(style.columns).enumerate().map(|(row, chunk)| {
                    let cells = chunk.iter().enumerate().map(|(column, (name, image))| {
                        let index = start + row * style.columns + column;
                        IconCell {
                            name: name.clone(),
                            image: image.clone(),
                            option: group.option(index),
                            style: self.style.clone(),
                        }
                        .into_element()
                    });
                    let room = (0..style.columns - chunk.len()).map(|_| {
                        rect()
                            .width(Size::px(style.cell))
                            .height(Size::px(style.cell))
                            .into_element()
                    });
                    rect()
                        .width(Size::fill())
                        .direction(Direction::Horizontal)
                        .main_align(Alignment::SpaceBetween)
                        .children(cells.chain(room))
                        .into_element()
                });
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(0.0, 0.0, style.group_gap, 0.0))
                    .child(
                        rect()
                            .height(Size::px(style.heading_height))
                            .padding(Gaps::new(0.0, 0.0, 0.0, style.inset))
                            .child(
                                with_font(label().text(title.clone()), style.heading_font)
                                    .max_lines(1)
                                    .color(color(heading)),
                            ),
                    )
                    .child(
                        rect()
                            .width(Size::fill())
                            .padding(Gaps::new(0.0, style.inset, 0.0, style.inset))
                            .children(rows),
                    )
                    .into_element()
            });
        let root = rect()
            .width(Size::fill())
            .a11y_role(AccessibilityRole::RadioGroup)
            .a11y_alt(&*self.label)
            .children(groups);
        self.overrides.apply(group.arrow_keys(root))
    }
}

fn paints_color(style: &StateValue<ShapeStyle>) -> Rgba {
    Paints::current(ControlState::default()).color(style.resolve(ControlState::default()))
}

#[derive(PartialEq)]
struct IconCell {
    name: Cow<'static, str>,
    image: Image,
    option: GroupOption<Option<usize>>,
    style: Theme,
}

impl Component for IconCell {
    fn render(&self) -> impl IntoElement {
        let style: IconPickerStyle = resolve(&self.style);
        let interaction = self.option.use_interaction();
        let disabled = self.option.disabled;
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let accent = paints.color(style.selection.resolve(state));
        let size = style.selection_size;
        let gap = style.ring_gap;
        let selected = self.option.selected;
        let circle = rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(size / 2.0)
            .center()
            .maybe(selected, |el| {
                el.background(color(accent)).child(ring(
                    rect()
                        .position(Position::new_absolute().left(-gap).top(-gap))
                        .width(Size::px(size + 2.0 * gap))
                        .height(Size::px(size + 2.0 * gap)),
                    size / 2.0 + gap,
                    accent,
                ))
            })
            .child(
                self.image.clone().size(style.image_size).color(
                    paints.color(
                        match selected {
                            true => &style.selected_image,
                            false => &style.image,
                        }
                        .resolve(state),
                    ),
                ),
            );
        let cell = self
            .option
            .attach(
                interaction,
                rect(),
                AccessibilityRole::RadioButton,
                &self.name,
            )
            .width(Size::px(style.cell))
            .height(Size::px(style.cell))
            .center()
            .child(match selected {
                true => focus_ring_around(interaction, circle, (size, size), size / 2.0, gap),
                false => interaction.focus_ring(circle, size / 2.0),
            });
        dimmed(cell, opacity_when(disabled, 1.0, style.disabled_opacity))
    }
}

// Around the chosen option's own ring, which would cover it.
fn focus_ring_around(
    interaction: Interaction,
    option: Rect,
    (width, height): (f32, f32),
    corner_radius: f32,
    gap: f32,
) -> Rect {
    let out = gap + ctdesign::FOCUS_RING.width;
    let around = rect()
        .position(Position::new_absolute().left(-out).top(-out))
        .width(Size::px(width + 2.0 * out))
        .height(Size::px(height + 2.0 * out));
    option.child(interaction.focus_ring(around, corner_radius + out))
}

#[cfg(test)]
mod tests;
