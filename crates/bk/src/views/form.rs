use ctdesign::{CAPTION_2, LIST_GROUP, Rgba, SPACE_2};
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Content, Direction, Gaps, Size};

use crate::adornments::Divider;
use crate::buttons::HelpLink;
use crate::scroll::{InScrollView, ScrollView};
use std::any::TypeId;
use std::cell::RefCell;
use std::rc::Rc;

use crate::compact::Stepper;
use crate::context_menu::context_menu;
use crate::controls::{
    Button, Checkbox, ControlSize, InFormRow, SecureField, SegmentedControl, Switch, TextField,
};
use crate::date_picker::DatePicker;
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::environment::EnvironmentScope;
use crate::indicator::CapacityIndicator;
use crate::interaction::{control_state, use_interaction};
use crate::layout::{ambient, resolve_mirrored};
use crate::menu::{MenuItem, measure_text_weight};
use crate::progress::ProgressView;
use crate::sidebar::SymbolTile;
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    CheckboxStyle, ControlState, DatePickerStyle, DividerStyle, FormStyle, LayoutDirection, Paints,
    PopUpButtonStyle, RadioGroupStyle, SegmentedControlStyle, ShapeStyle, SliderStyle, StateValue,
    StepperStyle, StyleScope, SwitchStyle, SystemColor, TextFieldStyle, Theme, resolve,
};
use crate::symbol::{Symbol, symbol};
use crate::views::navigation::PageLink;

#[derive(Clone, PartialEq)]
enum Accessory {
    None,
    Control(Element),
    Leading(Element),
    Field(Element),
    Navigation(Callback<(), ()>),
    Page(&'static str),
    Destructive(Callback<(), ()>),
    Content(Element),
}

#[derive(Clone, PartialEq)]
pub struct Row {
    pub title: Cow<'static, str>,
    pub keywords: &'static [&'static str],
    detail: Option<Cow<'static, str>>,
    status: Option<(SystemColor, bool)>,
    symbol: Option<(Symbol, Rgba)>,
    icon: Option<Element>,
    check: Option<Option<State<bool>>>,
    hover_control: Option<Element>,
    context_menu: Option<(Vec<MenuItem>, Callback<String, ()>)>,
    value: Option<Cow<'static, str>>,
    badge: Option<Cow<'static, str>>,
    accessory: Accessory,
    stacked: bool,
    tight: bool,
    centered: bool,
}

impl Row {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: title.into(),
            keywords: &[],
            detail: None,
            status: None,
            symbol: None,
            icon: None,
            check: None,
            hover_control: None,
            context_menu: None,
            value: None,
            badge: None,
            accessory: Accessory::None,
            stacked: false,
            tight: false,
            centered: false,
        }
    }

    pub fn value(title: impl Into<Cow<'static, str>>, value: impl Into<Cow<'static, str>>) -> Self {
        Self::new(title).with_value(value)
    }

    pub fn navigation(
        title: impl Into<Cow<'static, str>>,
        on_press: impl Into<Callback<(), ()>>,
    ) -> Self {
        Self::new(title).with(Accessory::Navigation(on_press.into()))
    }

    pub fn page(title: impl Into<Cow<'static, str>>, pane_id: &'static str) -> Self {
        Self::new(title).with(Accessory::Page(pane_id))
    }

    pub fn destructive(
        title: impl Into<Cow<'static, str>>,
        on_press: impl Into<Callback<(), ()>>,
    ) -> Self {
        Self::new(title).with(Accessory::Destructive(on_press.into()))
    }

    // A bordered button at the start of the row, like a SwiftUI `Button` in a `Form`.
    pub fn button(
        title: impl Into<Cow<'static, str>>,
        on_press: impl Into<Callback<(), ()>>,
    ) -> Self {
        let title = title.into();
        let on_press = on_press.into();
        Self::new(title.clone()).with(Accessory::Leading(
            Button::new(title)
                .on_press(move |_| on_press.call(()))
                .into_element(),
        ))
    }

    pub fn toggle(title: impl Into<Cow<'static, str>>, on: State<bool>) -> Self {
        let title = title.into();
        Self::new(title.clone()).control(Switch::new(title, on).size(ControlSize::Mini))
    }

    // A `TextField` or a `SecureField` fills the row after its title and ends its text, as in a SwiftUI `Form`.
    // A segmented control, a stepper and a date field draw `control_overhang` above the frame the row measures.
    pub fn control<C: IntoElement + 'static>(self, control: C) -> Self {
        let element = control.into_element();
        let kind = TypeId::of::<C>();
        let overhangs = [
            TypeId::of::<SegmentedControl>(),
            TypeId::of::<Stepper>(),
            TypeId::of::<DatePicker>(),
        ];
        if [TypeId::of::<TextField>(), TypeId::of::<SecureField>()].contains(&kind) {
            return self.with(Accessory::Field(element));
        }
        if kind == TypeId::of::<Checkbox>() {
            return self.with(Accessory::Leading(element));
        }
        let bar = kind == TypeId::of::<ProgressView>();
        let capacity = kind == TypeId::of::<CapacityIndicator>();
        let mut row = self.with(Accessory::Control(if overhangs.contains(&kind) {
            rect()
                .margin(Gaps::new(-LIST_GROUP.control_overhang, 0.0, 0.0, 0.0))
                .child(element)
                .into_element()
        } else if capacity {
            rect()
                .height(Size::px(LIST_GROUP.capacity_frame))
                .main_align(Alignment::End)
                .child(element)
                .into_element()
        } else {
            element
        }));
        row.tight = bar || capacity;
        row.centered = !overhangs.contains(&kind) && !row.tight;
        row
    }

    // The view takes the row from one padding to the other, without a title.
    fn content(view: Element) -> Self {
        Self::new("").with(Accessory::Content(view))
    }

    pub fn detail(mut self, detail: impl Into<Cow<'static, str>>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// System Settings' status line: a dot of `tint` before the detail, as Network's "Connected", or before the title of a row without one, as Wi-Fi's "Wi-Fi Off".
    pub fn status(mut self, tint: SystemColor) -> Self {
        self.status = Some((tint, false));
        self
    }

    /// Wi-Fi's current network: a larger dot before a detail as large as the title.
    pub fn prominent_status(mut self, tint: SystemColor) -> Self {
        self.status = Some((tint, true));
        self
    }

    pub fn symbol(mut self, glyph: Symbol, tint: Rgba) -> Self {
        self.symbol = Some((glyph, tint));
        self
    }

    pub fn hover_control(mut self, control: impl IntoElement) -> Self {
        self.hover_control = Some(control.into_element());
        self
    }

    /// The whole row opens the menu, its title, detail and empty space included; a control with a menu of its own keeps it.
    pub fn context_menu(
        mut self,
        items: Vec<MenuItem>,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.context_menu = Some((items, on_activate.into()));
        self
    }

    /// The value beside the title, before the chevron or the control, as System Settings' «Focus Status  Off ›».
    pub fn with_value(mut self, value: impl Into<Cow<'static, str>>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// The count of a `navigation` or `page` row, before its chevron, smaller than a value.
    pub fn badge(mut self, badge: impl Into<Cow<'static, str>>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_element());
        self
    }

    /// A checkbox before the icon, as the rows of macOS's Menu Bar settings; `None` keeps its room empty, as their Clock row.
    pub fn check(mut self, checked: Option<State<bool>>) -> Self {
        self.check = Some(checked);
        self
    }

    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    pub fn keywords(mut self, keywords: &'static [&'static str]) -> Self {
        self.keywords = keywords;
        self
    }

    fn with(mut self, accessory: Accessory) -> Self {
        self.accessory = accessory;
        self
    }
}

#[derive(Clone, PartialEq)]
pub struct Section {
    pub title: Option<Cow<'static, str>>,
    pub rows: Vec<Row>,
    header: Option<Element>,
    illustration: Option<Element>,
    footer: Option<Cow<'static, str>>,
}

impl Section {
    pub fn new() -> Self {
        Self {
            title: None,
            rows: Vec::new(),
            header: None,
            illustration: None,
            footer: None,
        }
    }

    pub fn titled(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::new()
        }
    }

    pub fn header(mut self, view: impl IntoElement) -> Self {
        self.header = Some(view.into_element());
        self
    }

    pub fn illustration(mut self, view: impl IntoElement) -> Self {
        self.illustration = Some(view.into_element());
        self
    }

    pub fn row(mut self, row: Row) -> Self {
        self.rows.push(row);
        self
    }

    /// A row that is any view, between the same paddings and lines as a [`Row`].
    pub fn child(self, view: impl IntoElement) -> Self {
        self.row(Row::content(view.into_element()))
    }

    pub fn children(self, views: impl IntoIterator<Item = impl IntoElement>) -> Self {
        views.into_iter().fold(self, Self::child)
    }

    pub fn footer(mut self, footer: impl Into<Cow<'static, str>>) -> Self {
        self.footer = Some(footer.into());
        self
    }
}

impl Default for Section {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, PartialEq)]
pub struct Form {
    pub sections: Vec<Section>,
    pinned: Option<Section>,
    in_bar: bool,
    help: Option<Element>,
    highlighted: Option<Cow<'static, str>>,
    style: Theme,
    overrides: Overrides,
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

impl Form {
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
            pinned: None,
            in_bar: false,
            help: None,
            highlighted: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(FormStyle) -> FormStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn section(mut self, section: Section) -> Self {
        self.sections.push(section);
        self
    }

    pub fn pinned(mut self, section: Section) -> Self {
        self.pinned = Some(section);
        self
    }

    pub(crate) fn help(mut self, link: Option<HelpLink>) -> Self {
        self.help = link.map(IntoElement::into_element);
        self
    }

    fn rows(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|section| &section.rows)
    }

    pub(crate) fn split_pinned(&self) -> (Option<Form>, Form) {
        let scrolling = Form {
            pinned: None,
            ..self.clone()
        };
        let pinned = self.pinned.clone().map(|section| Form {
            sections: vec![section],
            in_bar: true,
            ..scrolling.clone()
        });
        (pinned, scrolling)
    }

    pub fn highlighted(mut self, row_title: Option<Cow<'static, str>>) -> Self {
        self.highlighted = row_title;
        self
    }
}

// The key of each row or section from one render to the next, so a view keeps its state and the focus when another
// comes or goes before it: the one with the same title, or else, among as many, the one in the same place.
// shortcut: views that share a title are told apart by their order only, until rows take a key of the app's.
#[derive(Default)]
struct Keys {
    last: Vec<(Cow<'static, str>, u64)>,
    next: u64,
}

impl Keys {
    fn of(&mut self, titles: impl Iterator<Item = Cow<'static, str>>) -> Vec<u64> {
        let titles: Vec<_> = titles.collect();
        let mut last: Vec<_> = self.last.drain(..).map(Some).collect();
        let as_many = last.len() == titles.len();
        let mut keys: Vec<Option<u64>> = titles
            .iter()
            .enumerate()
            .map(|(index, title)| {
                let same = last.get_mut(index)?;
                same.take_if(|(old, _)| old == title).map(|(_, key)| key)
            })
            .collect();
        for (key, title) in keys
            .iter_mut()
            .zip(&titles)
            .filter(|(key, _)| key.is_none())
        {
            *key = last
                .iter_mut()
                .find_map(|row| row.take_if(|(old, _)| old == title))
                .map(|(_, key)| key);
        }
        self.last = titles
            .into_iter()
            .zip(keys)
            .enumerate()
            .map(|(index, (title, key))| {
                let mut renamed = || last.get_mut(index).filter(|_| as_many)?.take();
                let key = key.or_else(|| renamed().map(|(_, key)| key));
                let key = key.unwrap_or_else(|| {
                    self.next += 1;
                    self.next
                });
                (title, key)
            })
            .collect();
        self.last.iter().map(|(_, key)| *key).collect()
    }
}

forward_overrides!(Form);

impl Component for Form {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: FormStyle = resolve(&self.style);
        let keys = use_hook(|| Rc::new(RefCell::new((Keys::default(), Keys::default()))));
        let (section_keys, row_keys) = {
            let (sections, rows) = &mut *keys.borrow_mut();
            let title = |section: &Section| {
                let first = section.rows.first().map(|row| row.title.clone());
                section.title.clone().or(first).unwrap_or_default()
            };
            (
                sections.of(self.sections.iter().map(title)),
                rows.of(self.rows().map(|row| row.title.clone())),
            )
        };
        let mut row_keys = row_keys.into_iter();
        let paints = Paints::current(ControlState::default());
        let ink =
            |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(ControlState::default()));
        let right_to_left = ambient() == LayoutDirection::RightToLeft;
        let [top, right, bottom, left] = style.header_padding;
        let (right, left) = if right_to_left {
            (left, right)
        } else {
            (right, left)
        };
        if style.columns {
            return self
                .overrides
                .apply(columns(self.rows().zip(row_keys), &style, &paints))
                .into_element();
        }
        let corner_radius = style
            .shape
            .corner_radius(0.0, 0.0, LayoutDirection::LeftToRight);
        let sections = self
            .sections
            .iter()
            .zip(section_keys)
            .map(|(section, key)| {
                let rows = section.rows.iter().zip(row_keys.by_ref()).enumerate();
                let rows = rows.map(|(index, (row, key))| {
                    FormRow {
                        key: DiffKey::from(&key),
                        row: row.clone(),
                        first: index == 0,
                        highlighted: self.highlighted == Some(row.title.clone()),
                        style: self.style.clone(),
                    }
                    .into_element()
                });
                let carded = !section.rows.is_empty() || section.illustration.is_some();
                let (top, bottom) = if carded { (top, bottom) } else { (0.0, 0.0) };
                resolve_mirrored(
                    rect()
                        .key(key)
                        .width(Size::fill())
                        .direction(Direction::Vertical)
                        .maybe_child(match (&section.header, section.title.clone()) {
                            (Some(header), _) => Some(
                                rect()
                                    .width(Size::fill())
                                    .padding(Gaps::new(top, right, bottom, left))
                                    .child(header.clone()),
                            ),
                            (None, Some(title)) => Some(
                                rect()
                                    .padding(Gaps::new(top, right, bottom, left))
                                    .child(text(title, style.header_font, ink(&style.header))),
                            ),
                            (None, None) => None,
                        })
                        .maybe_child(carded.then(|| {
                            rect()
                                .key("card")
                                .width(Size::fill())
                                .direction(Direction::Vertical)
                                .corner_radius(corner_radius)
                                .overflow(Overflow::Clip)
                                .painted(&paints, &style.background)
                                .bordered(&paints, style.border.as_ref())
                                .maybe_child(section.illustration.clone())
                                .children(rows)
                        }))
                        .maybe_child(section.footer.clone().map(|footer| {
                            rect()
                                .width(Size::fill())
                                .padding(Gaps::new(bottom, right, 0.0, left))
                                .child(
                                    text(footer, style.footer_font, ink(&style.footer))
                                        .width(Size::fill())
                                        .max_lines(None),
                                )
                        }))
                        .into_element(),
                )
            });
        let [form_top, form_right, form_bottom, form_left] = style.padding;
        let root = rect()
            .width(Size::fill())
            .cross_align(Alignment::Center)
            .padding(Gaps::new(form_top, form_right, form_bottom, form_left))
            .child(
                rect()
                    .width(Size::fill())
                    .max_width(Size::px(LIST_GROUP.max_width))
                    .direction(Direction::Vertical)
                    .spacing(style.section_spacing)
                    .children(sections)
                    .maybe_child(self.help.clone().map(|help| {
                        resolve_mirrored(
                            rect()
                                .width(Size::fill())
                                .direction(Direction::Vertical)
                                .cross_align(Alignment::End)
                                .child(help)
                                .into_element(),
                        )
                    })),
            );
        let root = self.overrides.apply(root);
        // SwiftUI's grouped Form scrolls, so the bar over it takes it as content that scrolls under.
        if self.in_bar || try_consume_context::<InScrollView>().is_some() {
            root.into_element()
        } else {
            ScrollView::new().expanded().child(root).into_element()
        }
    }
}

fn columns<'a>(
    rows: impl Iterator<Item = (&'a Row, u64)>,
    style: &FormStyle,
    paints: &Paints,
) -> Rect {
    let state = ControlState::default();
    let ink = paints.color(style.title.resolve(state));
    let value_ink = paints.color(style.value.resolve(state));
    let rows: Vec<(&Row, u64)> = rows.collect();
    let weight = FontWeight::from(style.title_font.weight as i32);
    let label_width = rows
        .iter()
        .map(|(row, _)| measure_text_weight(&row.title, style.title_font.size as f32, weight))
        .fold(0.0, f32::max)
        .ceil();
    let [top, right, bottom, left] = style.padding;
    // SwiftUI's `.columns` form centers its rows vertically (measured on macOS 27.3).
    rect()
        .width(Size::fill())
        .height(Size::fill())
        .main_align(Alignment::Center)
        .direction(Direction::Vertical)
        .spacing(style.columns_spacing)
        .padding(Gaps::new(top, right, bottom, left))
        .children(rows.into_iter().map(|(row, key)| {
            let control = match &row.accessory {
                Accessory::Control(control)
                | Accessory::Leading(control)
                | Accessory::Field(control)
                | Accessory::Content(control) => Some(in_row(row, false, control.clone())),
                _ => (row.value.clone())
                    .map(|value| text(value, style.value_font, value_ink).into_element()),
            };
            resolve_mirrored(
                rect()
                    .key(key)
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .content(Content::flex())
                    .cross_align(Alignment::Center)
                    .spacing(style.columns_gap)
                    .child(resolve_mirrored(
                        rect()
                            .width(Size::px(label_width))
                            .main_align(Alignment::End)
                            .direction(Direction::Horizontal)
                            .child(text(row.title.clone(), style.title_font, ink))
                            .into_element(),
                    ))
                    .maybe_child(
                        control.map(|control| rect().width(Size::flex(1.0)).child(control)),
                    )
                    .into_element(),
            )
        }))
}

fn in_row(row: &Row, grouped: bool, control: impl IntoElement) -> Element {
    let titled = !row.title.is_empty();
    EnvironmentScope::new(InFormRow { grouped, titled }, control).into_element()
}

#[derive(PartialEq)]
struct FormRow {
    key: DiffKey,
    row: Row,
    first: bool,
    highlighted: bool,
    style: Theme,
}

impl Component for FormRow {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: FormStyle = resolve(&self.style);
        let right_to_left = ambient() == LayoutDirection::RightToLeft;
        let interaction = use_interaction();
        let mut hovered = use_state(|| false);
        let row = &self.row;
        let pressable = match &row.accessory {
            Accessory::Navigation(cb) | Accessory::Destructive(cb) => Some(cb.clone()),
            Accessory::Page(id) => {
                let id = *id;
                PageLink::current().map(|link| Callback::new(move |()| link.open(id)))
            }
            _ => None,
        };
        let state = if pressable.is_some() {
            control_state(interaction, false)
        } else {
            ControlState::default()
        };
        let paints = Paints::current(state);
        let ink = |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(state));
        let title_ink = match row.accessory {
            Accessory::Destructive(_) => ink(&style.destructive_title),
            _ => ink(&style.title),
        };
        let mut row_width = use_state(|| 0.0f32);
        let slider_width = use_reactive(
            &((*row_width.read() - 2.0 * style.row_padding.0) * LIST_GROUP.slider_share),
        );
        let control_theme = use_memo(move || {
            let slider_width = *slider_width.read();
            Theme::tengen()
                .style(|style: PopUpButtonStyle| style.plain())
                .style(|style: SegmentedControlStyle| SegmentedControlStyle {
                    equal_segments: true,
                    selected: style.selected.vibrant(),
                    ..style
                })
                .style(|style: StepperStyle| StepperStyle {
                    value_position: None,
                    ..style
                })
                .style(|style: DatePickerStyle| style.plain())
                .style(|style: SwitchStyle| SwitchStyle {
                    fill: style.fill.vibrant(),
                    ..style
                })
                .style(|style: CheckboxStyle| CheckboxStyle {
                    fill: style.fill.vibrant(),
                    ..style
                })
                .style(|style: RadioGroupStyle| RadioGroupStyle {
                    fill: style.fill.vibrant(),
                    ..style
                })
                .style(move |style: SliderStyle| SliderStyle {
                    fill: style.fill.vibrant(),
                    width: if slider_width > 0.0 {
                        slider_width
                    } else {
                        style.width
                    },
                    ..style
                })
        });
        let right_to_left_state = use_reactive(&right_to_left);
        let field_theme = use_memo(move || {
            let right_to_left = *right_to_left_state.read();
            Theme::tengen().style(move |style: TextFieldStyle| TextFieldStyle {
                text_align: if right_to_left {
                    TextAlign::Start
                } else {
                    TextAlign::End
                },
                ..style.plain()
            })
        });
        let accessory: Option<Element> = match &row.accessory {
            Accessory::None | Accessory::Destructive(_) | Accessory::Content(_) => None,
            Accessory::Control(element) | Accessory::Leading(element) => {
                let control = StyleScope::new(control_theme.read().clone(), element.clone());
                Some(in_row(row, true, control))
            }
            Accessory::Field(element) => {
                let field = StyleScope::new(field_theme.read().clone(), element.clone());
                Some(in_row(row, true, field))
            }
            Accessory::Navigation(_) | Accessory::Page(_) => {
                let chevron = symbol(
                    if right_to_left {
                        Symbol::ChevronLeft
                    } else {
                        Symbol::ChevronRight
                    },
                    style.chevron_size,
                    ink(&style.chevron),
                );
                Some(match &row.badge {
                    Some(badge) => resolve_mirrored(
                        rect()
                            .direction(Direction::Horizontal)
                            .cross_align(Alignment::Center)
                            .spacing(SPACE_2)
                            .child(text(badge.clone(), CAPTION_2, ink(&style.value)))
                            .child(chevron)
                            .into_element(),
                    ),
                    None => chevron.into_element(),
                })
            }
        };

        let (padding_x, padding_y) = style.row_padding;
        let first_line = style.row_min_height - 2.0 * padding_y;
        let field = matches!(row.accessory, Accessory::Field(_));
        let leading = matches!(row.accessory, Accessory::Leading(_));
        let pushes = matches!(row.accessory, Accessory::Navigation(_) | Accessory::Page(_));
        // A control taller than one line, such as a button, has its title at its middle; with a detail the first lines meet.
        let centered = row.centered && row.detail.is_none() && !row.stacked;
        let aligned_to_first_line = row.check.is_none()
            && !centered
            && matches!(
                row.accessory,
                Accessory::Control(_) | Accessory::Leading(_) | Accessory::Field(_)
            );
        let check = row.check.map(|checked| {
            let box_size = resolve::<CheckboxStyle>(&control_theme.read()).box_size;
            match checked {
                Some(checked) => StyleScope::new(
                    control_theme.read().clone(),
                    Checkbox::new(row.title.clone(), checked).style(|style| CheckboxStyle {
                        label_position: None,
                        ..style
                    }),
                )
                .into_element(),
                None => rect().width(Size::px(box_size)).into_element(),
            }
        });
        let stacked = row.stacked && aligned_to_first_line;
        let wrapping = |content: Cow<'static, str>, face, ink| {
            resolve_mirrored(
                text(content, face, ink)
                    .width(if field { Size::auto() } else { Size::fill() })
                    .max_lines(None)
                    .into_element(),
            )
        };
        let prominent = matches!(row.status, Some((_, true)));
        let dotted = |label: Element| {
            let (dot, gap) = if prominent {
                (LIST_GROUP.status_dot_large, LIST_GROUP.status_gap_large)
            } else {
                (LIST_GROUP.status_dot, LIST_GROUP.status_gap)
            };
            match row.status {
                Some((tint, _)) => rect()
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(gap)
                    .child(
                        rect()
                            .width(Size::px(dot))
                            .height(Size::px(dot))
                            .corner_radius(dot / 2.0)
                            .background(crate::theme::color(
                                paints.color(&ShapeStyle::System(tint)),
                            )),
                    )
                    .child(label)
                    .into_element(),
                None => label,
            }
        };
        let labels = rect()
            .width(match (stacked, field) {
                (true, _) => Size::fill(),
                (false, true) => Size::auto(),
                (false, false) => Size::flex(1.0),
            })
            .maybe(!field, |el| {
                el.min_width(Size::percent(LIST_GROUP.label_min_share))
            })
            .direction(Direction::Vertical)
            .maybe(aligned_to_first_line, |el| {
                el.padding(Gaps::new(
                    (first_line - style.title_font.line_height as f32) / 2.0,
                    0.0,
                    0.0,
                    0.0,
                ))
            })
            .spacing(LIST_GROUP.detail_gap)
            .child(match row.detail {
                Some(_) => wrapping(row.title.clone(), style.title_font, title_ink),
                None => dotted(wrapping(row.title.clone(), style.title_font, title_ink)),
            })
            .maybe_child(row.detail.clone().map(|detail| {
                let font = if prominent {
                    style.title_font
                } else {
                    style.detail_font
                };
                dotted(wrapping(detail, font, ink(&style.detail)))
            }));

        let ends_in_value =
            row.value.is_some() && row.hover_control.is_none() && accessory.is_none();
        let labels = match row.value.clone() {
            Some(value) => rect()
                .width(Size::flex(1.0))
                .min_height(Size::px(first_line))
                .direction(Direction::Horizontal)
                .content(Content::flex())
                .spacing(style.row_spacing)
                .child(resolve_mirrored(labels.into_element()))
                .child(text(value, style.value_font, ink(&style.value))),
            None => labels,
        };

        let element = rect()
            .on_sized(move |event: Event<SizedEventData>| {
                row_width.set_if_modified(event.area.width())
            })
            .width(Size::fill())
            .direction(if stacked {
                Direction::Vertical
            } else {
                Direction::Horizontal
            })
            .content(Content::flex())
            .cross_align(if aligned_to_first_line {
                Alignment::Start
            } else {
                Alignment::Center
            })
            .padding(Gaps::new(padding_y, padding_x, padding_y, padding_x))
            .spacing(if stacked && row.tight {
                0.0
            } else {
                style.row_spacing
            })
            .painted(&paints, &style.row_background)
            .maybe_child(check)
            .maybe_child(row.icon.clone().or_else(|| {
                row.symbol
                    .map(|(glyph, tint)| SymbolTile::new(glyph, tint).into_element())
            }))
            .maybe_child((!leading).then(|| resolve_mirrored(labels.into_element())))
            .maybe_child((!ends_in_value).then(|| {
                resolve_mirrored(
                    rect()
                        .direction(Direction::Horizontal)
                        .cross_align(Alignment::Center)
                        .maybe(field || leading, |el| el.width(Size::flex(1.0)))
                        .maybe(row.value.is_some() && pushes, |el| {
                            let gap = LIST_GROUP.value_gap - style.row_spacing;
                            el.margin(match right_to_left {
                                true => Gaps::new(0.0, gap, 0.0, 0.0),
                                false => Gaps::new(0.0, 0.0, 0.0, gap),
                            })
                        })
                        .maybe(row.hover_control.is_some(), |accessories| {
                            accessories.spacing(style.row_spacing)
                        })
                        .child(rect().width(Size::px(0.0)).height(Size::px(first_line)))
                        .maybe_child(row.hover_control.clone().filter(|_| *hovered.read()))
                        .maybe_child(accessory)
                        .into_element(),
                )
            }))
            .maybe(row.hover_control.is_some(), |element| {
                element
                    .on_pointer_over(move |_| hovered.set(true))
                    .on_pointer_out(move |_| hovered.set(false))
            })
            .map(pressable, |element, on_press| {
                interaction.inner_focus_ring(
                    interaction
                        .attach(element, true)
                        .a11y_role(AccessibilityRole::Button)
                        .a11y_alt(
                            [Some(&row.title), row.value.as_ref(), row.badge.as_ref()]
                                .into_iter()
                                .flatten()
                                .map(|part| &**part)
                                .collect::<Vec<_>>()
                                .join(", "),
                        )
                        .on_press(move |_| on_press.call(())),
                )
            })
            .maybe(self.highlighted, |element| {
                element.painted(&paints, &style.highlight)
            });
        let element = match &row.accessory {
            Accessory::Content(view) => rect()
                .width(Size::fill())
                .padding(Gaps::new(padding_y, padding_x, padding_y, padding_x))
                .painted(&paints, &style.row_background)
                .child(view.clone()),
            _ => element,
        }
        .map(row.context_menu.clone(), |element, (items, on_activate)| {
            context_menu(element, items, on_activate)
        });
        let line = style.separator.clone();
        let inset = match row.check {
            Some(_) => padding_x,
            None => style.separator_inset,
        };
        let separator = (!self.first).then(|| {
            rect()
                .key("separator")
                .width(Size::fill())
                .padding(if right_to_left {
                    Gaps::new(0.0, inset, 0.0, padding_x)
                } else {
                    Gaps::new(0.0, padding_x, 0.0, inset)
                })
                .child(
                    Divider::new().style(move |divider: DividerStyle| DividerStyle {
                        line: StateValue::new(line.clone()),
                        ..divider
                    }),
                )
        });
        rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .maybe_child(separator)
            .child(resolve_mirrored(element.into_element()))
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::{Area, Size2D};

    use super::*;
    use crate::prelude::*;

    fn form() -> impl IntoElement {
        Form::new().section(
            Section::new()
                .row(Row::value("Status", "Normal").detail("Read a minute ago"))
                .row(Row::navigation("Focus", |_| {}).badge("Off"))
                .row(
                    Row::navigation("FileVault", |_| {})
                        .with_value("On")
                        .detail("The disk is encrypted"),
                ),
        )
    }

    fn texts() -> Vec<(String, Area, Option<f32>)> {
        let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        window.find_many(|node, element| {
            freya_core::prelude::Label::try_downcast(element).map(|label| {
                let size = label.text_style_data.font_size.map(f32::from);
                (label.text.to_string(), node.layout().area, size)
            })
        })
    }

    #[test]
    fn a_row_keeps_its_key_when_others_come_go_or_change_title() {
        let mut keys = Keys::default();
        let mut of = |titles: &'static [&'static str]| {
            keys.of(titles.iter().map(|title| Cow::Borrowed(*title)))
        };
        let first = of(&["Name", "Mail", ""]);
        assert_eq!(of(&["Name", "Mail", ""]), first);
        let more = of(&["New", "Name", "Mail", ""]);
        assert_eq!(more[1..], first);
        assert!(!first.contains(&more[0]));
        assert_eq!(of(&["New", "Name", "Mail (2)", ""]), more);
        assert_eq!(of(&["Mail (2)", "Name"]), [more[2], more[1]]);
        assert_eq!(of(&[]), Vec::<u64>::new());
        let same = of(&["", "", ""]);
        assert!(same[0] != same[1] && same[1] != same[2]);
    }

    type Shown = (State<bool>, State<String>);

    thread_local!(static SHOWN: std::cell::Cell<Option<Shown>> = const { std::cell::Cell::new(None) });

    #[test]
    fn the_focus_stays_in_its_field_when_a_row_and_a_section_appear_above() {
        for columns in [false, true] {
            let form = move || {
                let (name, mail) = (use_state(String::new), use_state(String::new));
                let error = use_state(|| false);
                SHOWN.set(Some((error, mail)));
                let error = *error.read();
                let name = Row::new("Name").control(TextField::new(name, "Name"));
                let mail = Row::new("Mail").control(TextField::new(mail, "Mail"));
                let form = Form::new().style(move |style| FormStyle { columns, ..style });
                if error {
                    let taken = Row::value("Error", "Taken");
                    form.section(Section::new().row(Row::value("Notice", "Read this")))
                        .section(Section::new().row(name).row(taken).row(mail))
                } else {
                    form.section(Section::new().row(name).row(mail))
                }
            };
            let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
            window.sync_and_update();
            window.press_key(Key::Named(NamedKey::Tab));
            window.press_key(Key::Named(NamedKey::Tab));
            window.sync_and_update();
            let (mut error, mail) = SHOWN.get().expect("the states");
            window.run_in(|| error.set(true));
            window.sync_and_update();
            window.write_text("a@b.c");
            window.sync_and_update();
            assert_eq!(&*mail.peek(), "a@b.c", "{columns}");
        }
    }

    #[test]
    fn a_row_stays_mounted_when_one_or_a_title_appears_above_it() {
        use crate::elements::Counted;
        thread_local!(static MORE: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) });
        for title in [false, true] {
            let form = move || {
                let more = use_state(|| false);
                MORE.set(Some(more));
                let row = Row::new("Name").control(rect().child(Counted));
                let above = Row::value("Notice", "Read this");
                Form::new().section(match (*more.read(), title) {
                    (true, true) => Section::titled("Person").row(row),
                    (true, false) => Section::new().row(above).row(row),
                    (false, _) => Section::new().row(row),
                })
            };
            let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
            window.sync_and_update();
            Counted::take();
            let mut more = MORE.get().expect("the state");
            window.run_in(|| more.set(true));
            window.sync_and_update();
            window.sync_and_update();
            assert_eq!(Counted::take(), 0, "title: {title}");
        }
    }

    #[test]
    fn a_secure_field_takes_the_row_of_a_form_as_a_text_field_does() {
        let form = || {
            let (text, secret) = (use_state(String::new), use_state(Default::default));
            Form::new().section(
                Section::new()
                    .row(Row::new("Name").control(TextField::new(text, "Name").prompt("Needed")))
                    .row(
                        Row::new("Name").control(SecureField::new(secret, "Name").prompt("Needed")),
                    ),
            )
        };
        let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        let fields = window.find_many(|node, element| {
            let role = element.accessibility().builder.role();
            let field = [
                AccessibilityRole::TextInput,
                AccessibilityRole::PasswordInput,
            ];
            let area = node.layout().area;
            let bordered = element
                .style()
                .borders
                .iter()
                .any(|border| border.is_visible());
            field
                .contains(&role)
                .then(|| (area.min_x(), area.size, bordered))
        });
        let [text, secret] = fields[..] else {
            panic!("two fields")
        };
        assert_eq!(text, secret);
        assert!(!secret.2);
        let help = window.find_many(|node, element| {
            let label = freya_core::prelude::Label::try_downcast(element)?;
            (label.text == "Needed").then(|| node.layout().area.max_x())
        });
        let end = secret.0 + secret.1.width - ctdesign::TEXT_FIELD.plain_padding_x;
        assert_eq!(help.last(), Some(&end));
    }

    #[test]
    fn a_detail_sits_two_points_under_its_title() {
        let texts = texts();
        let area = |wanted: &str| {
            let found = texts.iter().find(|(text, ..)| text == wanted);
            found.map(|(_, area, _)| *area).expect("the text")
        };
        assert_eq!(
            area("Read a minute ago").min_y() - area("Status").max_y(),
            2.0
        );
    }

    #[test]
    fn a_form_in_columns_reaches_the_edges() {
        let form = || {
            Form::new()
                .style(FormStyle::columns)
                .section(Section::new().row(Row::value("Status", "Normal")))
        };
        let (mut window, _) = TestingRunner::new(form, Size2D::new(320.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        let row = window.find(|node, element| {
            let area = node.layout().area;
            (element.layout().layout.direction == Direction::Horizontal && area.height() < 100.0)
                .then_some(area)
        });
        let row = row.expect("the row");
        assert_eq!((row.min_x(), row.max_x()), (0.0, 320.0));
    }

    #[test]
    fn a_badge_is_smaller_than_a_value() {
        let texts = texts();
        let size = |wanted: &str| {
            let found = texts.iter().find(|(text, ..)| text == wanted);
            found.and_then(|(_, _, size)| *size).expect("the size")
        };
        assert_eq!((size("Off"), size("Normal")), (10.0, 13.0));
        assert_eq!(size("On"), 13.0);
    }

    #[test]
    fn a_value_is_on_the_line_of_its_title() {
        let texts = texts();
        let area = |wanted: &str| {
            let found = texts.iter().find(|(text, ..)| text == wanted);
            found.map(|(_, area, _)| *area).expect("the text")
        };
        assert_eq!(area("Normal").min_y(), area("Status").min_y());
        assert_eq!(area("On").min_y(), area("FileVault").min_y());
        assert_eq!(area("Normal").max_x() - area("On").max_x(), 17.0);
    }
}
