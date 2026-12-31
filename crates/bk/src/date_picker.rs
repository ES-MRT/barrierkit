use std::borrow::Cow;
use std::rc::Rc;

use ctdesign::{DATE_PICKER, HAIRLINE, SYMBOL};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Direction, Gaps, Position, Size};

use crate::accessibility::AccessibilityModifiers;
use crate::compact::stepper_arrows;
use crate::controlled::commit;
use crate::controls::{ControlSize, dimmed, inner_border, shadowed};
use crate::date::{CivilDate, CivilDateTime, DatePart, typed_period, typing_is_done};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_disabled;
use crate::i18n::text;
use crate::interaction::{control_state, use_interaction};
use crate::platform::{
    PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupHandle, PopupSpec, Popups,
};
use crate::style::with_font;
use crate::styles::{
    ControlState, DatePickerStyle, LayoutDirection, Painted, Paints, ShapeStyle, StateValue, Theme,
    resolve,
};
use crate::symbol::{Symbol, symbol};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateElements {
    #[default]
    Date,
    Time,
    DateAndTime,
}

#[derive(PartialEq)]
pub struct DatePicker {
    label: Cow<'static, str>,
    value: State<CivilDateTime>,
    elements: DateElements,
    graphical: bool,
    twelve_hour: bool,
    stepper: bool,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl DatePicker {
    pub fn new(label: impl Into<Cow<'static, str>>, value: State<CivilDateTime>) -> Self {
        Self {
            label: label.into(),
            value,
            elements: DateElements::default(),
            graphical: false,
            twelve_hour: false,
            stepper: true,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(DatePickerStyle) -> DatePickerStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn elements(mut self, elements: DateElements) -> Self {
        self.elements = elements;
        self
    }

    pub fn graphical(mut self) -> Self {
        self.graphical = true;
        self
    }

    pub fn field(mut self) -> Self {
        self.stepper = false;
        self
    }

    pub fn stepper_field(self) -> Self {
        self.style(DatePickerStyle::stepper_inside)
    }

    pub fn twelve_hour(mut self, twelve_hour: bool) -> Self {
        self.twelve_hour = twelve_hour;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: DatePickerStyle| style.sized(size))
    }
}

fn parts(elements: DateElements, twelve_hour: bool) -> Vec<DatePart> {
    let time: &[DatePart] = if twelve_hour {
        &[DatePart::TwelveHour, DatePart::Minute, DatePart::Period]
    } else {
        &[DatePart::Hour, DatePart::Minute]
    };
    match elements {
        DateElements::Date => date_order().to_vec(),
        DateElements::Time => time.to_vec(),
        DateElements::DateAndTime => [&date_order()[..], time].concat(),
    }
}

fn is_date(part: DatePart) -> bool {
    matches!(part, DatePart::Day | DatePart::Month | DatePart::Year)
}

fn date_order() -> [DatePart; 3] {
    match text!("date-order") {
        "mdy" => [DatePart::Month, DatePart::Day, DatePart::Year],
        "ymd" => [DatePart::Year, DatePart::Month, DatePart::Day],
        _ => [DatePart::Day, DatePart::Month, DatePart::Year],
    }
}

fn week_starts_on_monday() -> bool {
    text!("week-start") == "monday"
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => text!("month-1"),
        2 => text!("month-2"),
        3 => text!("month-3"),
        4 => text!("month-4"),
        5 => text!("month-5"),
        6 => text!("month-6"),
        7 => text!("month-7"),
        8 => text!("month-8"),
        9 => text!("month-9"),
        10 => text!("month-10"),
        11 => text!("month-11"),
        _ => text!("month-12"),
    }
}

fn month_short_name(month: u32) -> &'static str {
    match month {
        1 => text!("month-short-1"),
        2 => text!("month-short-2"),
        3 => text!("month-short-3"),
        4 => text!("month-short-4"),
        5 => text!("month-short-5"),
        6 => text!("month-short-6"),
        7 => text!("month-short-7"),
        8 => text!("month-short-8"),
        9 => text!("month-short-9"),
        10 => text!("month-short-10"),
        11 => text!("month-short-11"),
        _ => text!("month-short-12"),
    }
}

fn weekday_initials() -> [&'static str; 7] {
    let monday_first = [
        text!("weekday-1"),
        text!("weekday-2"),
        text!("weekday-3"),
        text!("weekday-4"),
        text!("weekday-5"),
        text!("weekday-6"),
        text!("weekday-7"),
    ];
    if week_starts_on_monday() {
        monday_first
    } else {
        std::array::from_fn(|i| monday_first[(i + 6) % 7])
    }
}

fn part_text(value: CivilDateTime, part: DatePart) -> String {
    match part {
        DatePart::Day => format!("{:02}", value.date.day),
        DatePart::Month => format!("{:02}", value.date.month),
        DatePart::Year => format!("{:04}", value.date.year),
        DatePart::Hour => format!("{:02}", value.hour),
        DatePart::TwelveHour => format!("{:\u{2007}>2}", (value.hour + 11) % 12 + 1),
        DatePart::Minute => format!("{:02}", value.minute),
        DatePart::Period if value.hour < 12 => text!("am").to_owned(),
        DatePart::Period => text!("pm").to_owned(),
    }
}

fn shown_text(value: CivilDateTime, parts: &[DatePart]) -> String {
    let texts = parts.iter().enumerate().map(|(index, part)| {
        let gap = index
            .checked_sub(1)
            .map_or("", |before| separator(parts[before], *part));
        format!("{gap}{}", part_text(value, *part))
    });
    texts.collect()
}

fn separator(before: DatePart, after: DatePart) -> &'static str {
    match (before, after) {
        (_, DatePart::Minute) => ":",
        (_, DatePart::Period) => "\u{a0}",
        (_, DatePart::Hour | DatePart::TwelveHour) => ",\u{a0}",
        _ => "/",
    }
}

forward_overrides!(DatePicker);

impl Component for DatePicker {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: DatePickerStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let value = self.value;
        let current = *value.read();
        let mut selected = use_state(|| 0usize);
        let mut typed = use_state(String::new);
        let mut typing_from = use_state(|| current);
        let mut area = use_state(Area::default);
        if self.graphical {
            let calendar = CalendarView {
                selected: current.date,
                on_pick: Callback::new(move |date: CivilDate| {
                    let current = *value.peek();
                    commit(value, CivilDateTime { date, ..current })
                }),
                popup: false,
                disabled,
                style: self.style.clone(),
            };
            let root = rect()
                .a11y_role(AccessibilityRole::Group)
                .a11y_alt(&*self.label)
                .child(calendar);
            return self.overrides.apply(root);
        }
        let parts = parts(self.elements, self.twelve_hour);
        let last = parts.len() - 1;
        if *selected.peek() > last {
            selected.set(last);
        }
        let change: Rc<dyn Fn(CivilDateTime)> = Rc::new(move |next| commit(value, next));
        let picked = change.clone();
        // A year half typed (2, 20, 202) is not the date yet: it goes out whole, or as it is when the typing ends.
        let finish: Rc<dyn Fn()> = {
            let (parts, change) = (parts.clone(), change.clone());
            Rc::new(move || {
                let mut typed = typed;
                let year = typed.peek().parse();
                typed.set_if_modified(String::new());
                if let (DatePart::Year, Ok(year)) = (parts[*selected.peek()], year) {
                    change(typing_from.peek().typed(DatePart::Year, year));
                }
            })
        };
        let shown = match (parts[*selected.read()], typed.read().parse()) {
            (DatePart::Year, Ok(year)) => typing_from.peek().typed(DatePart::Year, year),
            _ => current,
        };
        let calendar_style = style.clone();
        let pick = Callback::new(move |date: CivilDate| {
            let next = CivilDateTime {
                date,
                ..*value.peek()
            };
            picked(next)
        });
        let open: Rc<dyn Fn()> = Rc::new(move || {
            let shown = value.peek().date;
            open_calendar(*area.peek(), shown, pick.clone(), calendar_style.clone());
        });
        let step = {
            let parts = parts.clone();
            let (change, finish) = (change.clone(), finish.clone());
            Rc::new(move |delta: i32| {
                finish();
                let next = value.peek().shifted(parts[*selected.peek()], delta);
                change(next);
            })
        };
        let (up, down, keys) = (step.clone(), step.clone(), step);
        let highlight = interaction.focused() && !disabled;
        let line_height = style.font.line_height as f32;
        let segment_radius = style.segment_shape.corner_radius(
            line_height,
            line_height,
            LayoutDirection::LeftToRight,
        );
        let field_radius =
            style
                .shape
                .corner_radius(style.height, style.height, LayoutDirection::LeftToRight);

        let overhang = if style.stepper_inside {
            DATE_PICKER.segment_overhang
        } else {
            0.0
        };
        let mut segments = Vec::new();
        for (index, part) in parts.iter().copied().enumerate() {
            if index > 0 {
                segments.push(
                    with_font(label().text(separator(parts[index - 1], part)), style.font)
                        .max_lines(1)
                        .layer(1)
                        .color(paints.fill(&style.separator))
                        .into_element(),
                );
            }
            let active = highlight && *selected.read() == index;
            let ink = if active {
                &style.selected_text
            } else {
                &style.text
            };
            let (open, finish) = (open.clone(), finish.clone());
            segments.push(
                rect()
                    .corner_radius(segment_radius)
                    .maybe(active, |el| {
                        el.margin(Gaps::new(0.0, -overhang, 0.0, -overhang))
                            .padding(Gaps::new(0.0, overhang, 0.0, overhang))
                            .painted(&paints, &style.selected_segment)
                    })
                    .on_press(move |_| {
                        if disabled {
                            return;
                        }
                        finish();
                        selected.set(index);
                        if is_date(part) {
                            open();
                        }
                    })
                    .child(
                        with_font(label().text(part_text(shown, part)), style.font)
                            .max_lines(1)
                            .color(paints.fill(ink)),
                    )
                    .into_element(),
            );
        }

        let stepper = (self.stepper && style.shows_stepper).then(|| {
            stepper_arrows(
                &style.stepper,
                ControlState {
                    disabled,
                    ..ControlState::default()
                },
                (!disabled).then(|| Rc::new(move || up(1)) as Rc<dyn Fn()>),
                (!disabled).then(|| Rc::new(move || down(-1)) as Rc<dyn Fn()>),
            )
        });
        let (inside, beside) = if style.stepper_inside {
            (stepper, None)
        } else {
            (None, stepper)
        };
        let typing_parts = parts.clone();
        let pressed = finish.clone();
        let field = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::DateInput)
            .a11y_alt(&*self.label)
            .accessibility_value(shown_text(current, &parts))
            .height(Size::px(style.height))
            .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
            .corner_radius(field_radius)
            .painted(&paints, &style.background)
            .map(style.border.as_ref(), |el, border| {
                el.border(inner_border(&paints, border).alignment(style.border_alignment))
            })
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            // Every key and press but a digit ends the typing, before a button or a menu item reads the date.
            .on_global_pointer_down(move |_| pressed())
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let digit = matches!(&event.key, Key::Character(key) if key.chars().all(|c| c.is_ascii_digit()));
                // A French layout types its digits with Shift.
                if !digit && event.key != Key::Named(NamedKey::Shift) {
                    finish();
                }
                let command = Modifiers::CONTROL | Modifiers::META;
                if event.modifiers.intersects(command) {
                    return;
                }
                match &event.key {
                    Key::Character(space)
                        if space == " " && is_date(typing_parts[*selected.peek()]) =>
                    {
                        open()
                    }
                    Key::Named(NamedKey::ArrowUp) => keys(1),
                    Key::Named(NamedKey::ArrowDown) => keys(-1),
                    Key::Named(NamedKey::ArrowLeft) => {
                        let index = selected.peek().saturating_sub(1);
                        selected.set(index);
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        let index = (*selected.peek() + 1).min(last);
                        selected.set(index);
                    }
                    Key::Character(letter)
                        if typing_parts[*selected.peek()] == DatePart::Period =>
                    {
                        if let Some(period) = typed_period(letter, [text!("am"), text!("pm")]) {
                            let next = value.peek().typed(DatePart::Period, period);
                            change(next);
                        }
                    }
                    Key::Character(digit) if digit.chars().all(|c| c.is_ascii_digit()) => {
                        let index = *selected.peek();
                        let part = typing_parts[index];
                        if typed.peek().is_empty() {
                            typing_from.set(*value.peek());
                        }
                        let buffer = format!("{}{digit}", typed.peek());
                        let done = typing_is_done(part, &buffer);
                        if (done || part != DatePart::Year)
                            && let Ok(number) = buffer.parse()
                        {
                            change(typing_from.peek().typed(part, number));
                        }
                        if done {
                            typed.set(String::new());
                            selected.set((index + 1).min(last));
                        } else {
                            typed.set(buffer);
                        }
                    }
                    _ => return,
                }
                event.stop_propagation();
            })
            .children(segments)
            .map(inside, |field, stepper| {
                field
                    .padding(Gaps::new(0.0, HAIRLINE, 0.0, style.padding_x))
                    .child(stepper.margin(Gaps::new(0.0, 0.0, 0.0, style.stepper_gap)))
            });
        let root = rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.stepper_gap)
            .child(interaction.focus_ring(
                dimmed(shadowed(field, &style.shadows), style.opacity),
                field_radius.top_left(),
            ))
            .maybe_child(beside);
        self.overrides.apply(root)
    }
}

fn open_calendar(
    field: Area,
    shown: CivilDate,
    on_pick: Callback<CivilDate, ()>,
    style: DatePickerStyle,
) {
    let padding = style.calendar_padding;
    let (width, height) = style.calendar_size;
    let spec = PopupSpec {
        anchor_rect: crate::platform::anchor_rect(field),
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        size: (
            (width + 2.0 * padding).ceil() as u32,
            (height + 2.0 * padding).ceil() as u32,
        ),
        constraint_adjustment: PopupConstraintAdjustment {
            flip_y: true,
            slide_x: true,
            ..PopupConstraintAdjustment::default()
        },
        grab: true,
        ..PopupSpec::default()
    };
    Popups::get().open(
        spec,
        AppComponent::new(Calendar {
            shown,
            on_pick,
            style,
        }),
    );
}

struct Calendar {
    shown: CivilDate,
    on_pick: Callback<CivilDate, ()>,
    style: DatePickerStyle,
}

impl App for Calendar {
    fn render(&self) -> impl IntoElement {
        let menu = crate::styles::popover_style();
        let resolved = self.style.clone();
        rect()
            .expanded()
            .padding(Gaps::new_all(self.style.calendar_padding))
            .background(crate::theme::color(menu.bg))
            .on_global_key_down(|event: Event<KeyboardEventData>| {
                if event.key == Key::Named(NamedKey::Escape) {
                    PopupHandle::get().close();
                }
            })
            .child(CalendarView {
                selected: self.shown,
                on_pick: self.on_pick.clone(),
                popup: true,
                disabled: false,
                style: Theme::tengen().style(move |_: DatePickerStyle| resolved.clone()),
            })
    }
}

// WAI-ARIA APG date picker dialog: the day each key moves to; with Shift the page keys turn whole years.
fn day_after(day: CivilDate, key: &Key, shift: bool, starts_on_monday: bool) -> Option<CivilDate> {
    let Key::Named(key) = key else {
        return None;
    };
    let monday = i64::from(day.weekday_from_monday());
    let weekday = (monday + i64::from(!starts_on_monday)) % 7;
    let months = if shift { 12 } else { 1 };
    Some(match key {
        NamedKey::ArrowLeft => day.add_days(-1),
        NamedKey::ArrowRight => day.add_days(1),
        NamedKey::ArrowUp => day.add_days(-7),
        NamedKey::ArrowDown => day.add_days(7),
        NamedKey::Home => day.add_days(-weekday),
        NamedKey::End => day.add_days(6 - weekday),
        NamedKey::PageUp => day.add_months(-months),
        NamedKey::PageDown => day.add_months(months),
        _ => return None,
    })
}

#[derive(PartialEq)]
struct CalendarView {
    selected: CivilDate,
    on_pick: Callback<CivilDate, ()>,
    popup: bool,
    disabled: bool,
    style: Theme,
}

impl Component for CalendarView {
    fn render(&self) -> impl IntoElement {
        let style: DatePickerStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = ControlState {
            focused: self.popup || interaction.focused(),
            disabled: self.disabled,
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let ink = |content: String, paint: &StateValue<ShapeStyle>, font| {
            with_font(label().text(content), font)
                .max_lines(1)
                .color(paints.fill(paint))
        };
        let selected = self.selected;
        // The day the keys are on, whose month shows; a ring marks it once they leave the chosen one.
        let mut cursor = use_state(|| selected);
        let mut keyed = use_state(|| false);
        use_side_effect_with_deps(&selected, move |day| cursor.set_if_modified(*day));
        let page = *cursor.read();
        let cells = use_hook(|| [(); 42].map(|()| AccessibilityId::new_unique()));
        let enabled = !self.disabled;
        let on_pick = self.on_pick.clone();
        let popup = self.popup;
        let pick = Callback::new(move |day: CivilDate| {
            on_pick.call(day);
            if popup {
                PopupHandle::get().close();
            }
        });
        let (width, height) = style.calendar_size;
        let (grid_left, grid_gap) = style.grid_inset;
        let (selected_width, selected_height) = style.selected_size;
        let day_radius = style.day_shape.corner_radius(
            selected_width,
            selected_height,
            LayoutDirection::LeftToRight,
        );
        let nav_ink = paints.color(style.chevron.resolve(state));
        let (nav_pitch, nav_inset) = style.nav_spacing;
        let nav =
            |kind: Symbol, label: &'static str, change: Rc<dyn Fn(CivilDate) -> CivilDate>| {
                rect()
                    .width(Size::px(nav_pitch))
                    .height(Size::fill())
                    .center()
                    .a11y_role(AccessibilityRole::Button)
                    .a11y_alt(label)
                    .maybe(enabled, |el| {
                        el.on_press(move |_| {
                            let next = change(*cursor.peek());
                            cursor.set(next);
                            keyed.set(false);
                            interaction.request_focus();
                        })
                    })
                    .child(symbol(kind, SYMBOL.grid, nav_ink))
            };
        let header = rect()
            .width(Size::fill())
            .height(Size::px(style.header_height))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .content(torin::prelude::Content::flex())
            .child(
                rect()
                    .width(Size::flex(1.0))
                    .padding(Gaps::new(
                        0.0,
                        0.0,
                        2.0 * style.title_offset.1,
                        style.title_offset.0,
                    ))
                    .child(ink(
                        format!("{} {}", month_short_name(page.month), page.year),
                        &style.title,
                        style.title_font,
                    )),
            )
            .child(nav(
                Symbol::TriangleLeft,
                text!("previous-month"),
                Rc::new(|shown| shown.add_months(-1)),
            ))
            .child(nav(
                Symbol::Dot,
                text!("today"),
                Rc::new(|_| CivilDate::today()),
            ))
            .child(nav(
                Symbol::TriangleRight,
                text!("next-month"),
                Rc::new(|shown| shown.add_months(1)),
            ))
            .child(rect().width(Size::px(nav_inset)));
        let column = |content: Element| {
            rect()
                .width(Size::px(style.column_width))
                .direction(Direction::Horizontal)
                .main_align(Alignment::End)
                .child(content)
        };
        let weekdays = rect()
            .height(Size::px(style.weekday_height))
            .padding(Gaps::new(0.0, 0.0, 0.0, grid_left))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .children(weekday_initials().into_iter().map(|initial| {
                column(ink(initial.to_string(), &style.weekday, style.weekday_font).into_element())
                    .into_element()
            }));
        let separator = rect()
            .margin(Gaps::new(0.0, 0.0, 0.0, style.calendar_inset.0))
            .width(Size::px(
                width - style.calendar_inset.0 - style.calendar_inset.2,
            ))
            .height(Size::px(HAIRLINE))
            .background(paints.fill(&style.calendar_separator));
        let starts_on_monday = week_starts_on_monday();
        let grid = page.month_grid(starts_on_monday);
        let rows = grid.chunks(7).zip(cells.chunks(7)).map(|(week, ids)| {
            rect()
                .a11y_role(AccessibilityRole::Row)
                .height(Size::px(style.day_height))
                .padding(Gaps::new(0.0, 0.0, 0.0, grid_left))
                .direction(Direction::Horizontal)
                .children(week.iter().copied().zip(ids).map(|(day, id)| {
                    let chosen = day == selected;
                    let ringed = day == page && !chosen && *keyed.read();
                    let day_ink = if chosen {
                        &style.selected_day_label
                    } else if day.month == page.month {
                        &style.day
                    } else {
                        &style.other_month_day
                    };
                    let pick = pick.clone();
                    let mark = || {
                        rect()
                            .position(
                                Position::new_absolute()
                                    .right(-style.selected_overhang)
                                    .top(
                                        (style.day_height - selected_height) / 2.0
                                            - DATE_PICKER.selected_lift,
                                    ),
                            )
                            .layer(-1)
                            .width(Size::px(selected_width))
                            .height(Size::px(selected_height))
                            .corner_radius(day_radius)
                    };
                    column(ink(day.day.to_string(), day_ink, style.day_font).into_element())
                        .height(Size::fill())
                        .cross_align(Alignment::Center)
                        .a11y_id(*id)
                        .a11y_role(AccessibilityRole::GridCell)
                        .a11y_alt(text!(
                            "calendar-day",
                            day = day.day.to_string(),
                            month = month_name(day.month),
                            year = day.year.to_string()
                        ))
                        .a11y_builder(move |node| node.set_selected(chosen))
                        .maybe(enabled, |el| el.on_press(move |_| pick.call(day)))
                        .maybe_child(chosen.then(|| mark().painted(&paints, &style.selected_day)))
                        .maybe_child(ringed.then(|| {
                            let ink = crate::theme::resolved().focus_ring;
                            crate::interaction::ring(mark(), day_radius.top_left(), ink)
                        }))
                        .into_element()
                }))
                .into_element()
        });
        let at = grid.iter().position(|day| *day == page).map(|at| cells[at]);
        let days = interaction
            .attach(rect(), enabled)
            .a11y_auto_focus(self.popup)
            .a11y_role(AccessibilityRole::Grid)
            .a11y_alt(format!("{} {}", month_name(page.month), page.year))
            .a11y_builder(|node| {
                if let Some(at) = at {
                    node.set_active_descendant(at);
                }
            })
            .maybe(enabled, |days| {
                let pick = pick.clone();
                days.on_key_down(move |event: Event<KeyboardEventData>| {
                    let command = Modifiers::CONTROL | Modifiers::META | Modifiers::ALT;
                    if event.modifiers.intersects(command) {
                        return;
                    }
                    let shift = event.modifiers.contains(Modifiers::SHIFT);
                    let day = *cursor.peek();
                    if let Some(next) = day_after(day, &event.key, shift, starts_on_monday) {
                        cursor.set(next);
                        keyed.set(true);
                    } else if event.key == Key::Named(NamedKey::Enter)
                        || event.key == Key::Character(" ".into())
                    {
                        pick.call(day);
                    } else {
                        return;
                    }
                    event.stop_propagation();
                })
            })
            .padding(Gaps::new(grid_gap, 0.0, 0.0, 0.0))
            .children(rows);
        let (inset_left, inset_top, inset_right, inset_bottom) = style.calendar_inset;
        let plate_width = width - inset_left - inset_right;
        let card = rect()
            .width(Size::px(width))
            .height(Size::px(height))
            .direction(Direction::Vertical)
            .maybe(!self.popup, |card| {
                card.child(
                    rect()
                        .position(Position::new_absolute().left(inset_left).top(inset_top))
                        .layer(-2)
                        .width(Size::px(plate_width))
                        .height(Size::px(height - inset_top - inset_bottom))
                        .painted(&paints, &style.calendar_background)
                        .bordered(&paints, style.calendar_border.as_ref()),
                )
            })
            .child(header)
            .child(weekdays)
            .child(separator)
            .child(days);
        if self.popup {
            card
        } else {
            card.child(
                rect()
                    .position(
                        Position::new_absolute()
                            .left(inset_left)
                            .bottom(inset_bottom),
                    )
                    .width(Size::px(plate_width))
                    .height(Size::px(HAIRLINE))
                    .background(paints.fill(&style.calendar_edge)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    thread_local!(static DATE: std::cell::Cell<Option<State<CivilDateTime>>> = const { std::cell::Cell::new(None) });

    #[test]
    fn the_keys_of_the_month_calendar_move_over_its_days_and_choose_one() {
        for disabled in [false, true] {
            let (mut window, ()) = TestingRunner::new(
                move || {
                    let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 1, 31), 9, 30));
                    DATE.set(Some(day));
                    DatePicker::new("Date", day).graphical().disabled(disabled)
                },
                Size2D::new(300.0, 300.0),
                |_| {},
                1.0,
            );
            window.sync_and_update();
            let mut picked = |keys: &[NamedKey]| {
                for key in keys {
                    window.press_key(Key::Named(*key));
                    window.sync_and_update();
                    window.sync_and_update();
                }
                window.press_key(Key::Named(NamedKey::Enter));
                window.sync_and_update();
                let day = DATE.get().expect("the date").peek().date;
                (day.year, day.month, day.day)
            };
            use NamedKey::*;
            let start = (2026, 1, 31);
            let at = |day| if disabled { start } else { day };
            assert_eq!(picked(&[Tab, ArrowRight]), at((2026, 2, 1)));
            assert_eq!(picked(&[ArrowUp, ArrowLeft]), at((2026, 1, 24)));
            assert_eq!(picked(&[PageDown, PageDown, PageUp]), at((2026, 2, 24)));
        }
    }

    #[test]
    fn home_and_end_go_to_the_ends_of_the_week_and_shift_turns_years() {
        let day = CivilDate::new(2024, 2, 29);
        let to = |key, shift, monday| day_after(day, &Key::Named(key), shift, monday);
        let date = |year, month, day| Some(CivilDate::new(year, month, day));
        assert_eq!(to(NamedKey::Home, false, true), date(2024, 2, 26));
        assert_eq!(to(NamedKey::End, false, true), date(2024, 3, 3));
        assert_eq!(to(NamedKey::Home, false, false), date(2024, 2, 25));
        assert_eq!(to(NamedKey::End, false, false), date(2024, 3, 2));
        assert_eq!(to(NamedKey::PageDown, true, true), date(2025, 2, 28));
        assert_eq!(to(NamedKey::Tab, false, true), None);
    }

    #[test]
    fn no_separator_ends_in_a_space_that_takes_no_room() {
        use DatePart::*;
        for after in [Day, Month, Year, Hour, TwelveHour, Minute, Period] {
            assert!(!separator(Day, after).ends_with(' '));
        }
    }

    #[test]
    fn a_year_reaches_the_app_whole_or_when_the_typing_ends() {
        thread_local! {
            static YEARS: std::cell::RefCell<Vec<i32>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let app = || {
            let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
            use_side_effect(move || {
                YEARS.with_borrow_mut(|years| years.push(day.read().date.year));
            });
            DatePicker::new("Date", day)
        };
        let size = torin::prelude::Size2D::new(300.0, 60.0);
        let (mut window, ()) = freya_testing::TestingRunner::new(app, size, |_| {}, 1.0);
        window.sync_and_update();
        window.press_key(Key::Named(NamedKey::Tab));
        window.sync_and_update();
        let year = date_order().iter().position(|part| *part == DatePart::Year);
        for _ in 0..year.expect("a date has a year") {
            window.press_key(Key::Named(NamedKey::ArrowRight));
            window.sync_and_update();
        }
        for digit in ["1", "9", "9", "8"] {
            window.press_key(Key::Character(digit.into()));
            window.sync_and_update();
        }
        assert_eq!(YEARS.take(), [2026, 1998]);
        for key in [
            Key::Character("7".into()),
            Key::Character("5".into()),
            Key::Named(NamedKey::Enter),
        ] {
            window.press_key(key);
            window.sync_and_update();
        }
        assert_eq!(YEARS.take(), [75]);
    }

    #[test]
    fn a_year_is_typed_whole_with_shift_as_a_french_layout_types_digits() {
        let app = || {
            let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
            DATE.set(Some(day));
            DatePicker::new("Date", day)
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 60.0), |_| {}, 1.0);
        window.sync_and_update();
        window.press_key(Key::Named(NamedKey::Tab));
        window.sync_and_update();
        let year = date_order().iter().position(|part| *part == DatePart::Year);
        for _ in 0..year.expect("a date has a year") {
            window.press_key(Key::Named(NamedKey::ArrowRight));
            window.sync_and_update();
        }
        for digit in ["1", "9", "9", "8"] {
            window.press_key(Key::Named(NamedKey::Shift));
            window.press_key(Key::Character(digit.into()));
            window.sync_and_update();
        }
        assert_eq!(DATE.get().expect("the date").peek().date.year, 1998);
    }

    #[test]
    fn the_field_is_as_high_as_the_stepper_of_its_size_and_four_points_from_it() {
        let sizes = [
            (ControlSize::Mini, (13.0, 16.0)),
            (ControlSize::Small, (17.0, 20.0)),
            (ControlSize::Regular, (20.0, 24.0)),
            (ControlSize::Large, (23.0, 28.0)),
            (ControlSize::ExtraLarge, (30.0, 36.0)),
        ];
        for (size, arrows) in sizes {
            let (mut window, ()) = freya_testing::TestingRunner::new(
                move || {
                    let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
                    DatePicker::new("Date", day).size(size)
                },
                torin::prelude::Size2D::new(300.0, 60.0),
                |_| {},
                1.0,
            );
            window.sync_and_update();
            let area = |role: AccessibilityRole, part: fn(Area) -> bool| {
                window
                    .find(|node, element| {
                        let area = node.layout().area;
                        (element.accessibility().builder.role() == role && part(area))
                            .then_some(area)
                    })
                    .expect("a part of the date picker")
            };
            let field = area(AccessibilityRole::DateInput, |_| true);
            let up = area(AccessibilityRole::Button, |area| area.width() > 0.0);
            assert_eq!(field.height(), arrows.1);
            assert_eq!(up.width(), arrows.0);
            assert_eq!(up.min_x() - field.max_x(), 4.0);
            assert_eq!(up.min_y(), field.min_y());
        }
    }
}
