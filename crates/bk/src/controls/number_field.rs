use std::borrow::Cow;
use std::ops::RangeInclusive;
use std::rc::Rc;

use ctdesign::NUMBER_FIELD;
use freya_core::prelude::*;
use torin::prelude::{Direction, Gaps, Size};

use crate::accessibility::adjustable;
use crate::compact::stepper_arrows;
use crate::controlled::commit;
use crate::controls::{InFormRow, TextField, dimmed, outer_hairline};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::{use_disabled, use_environment};
use crate::focus::{Focused, use_focus_state};
use crate::interaction::{closing_ring, use_ring_progress, window_shows_focus};
use crate::layout::ambient;
use crate::styles::{
    ControlState, Painted, Paints, Role, ShapeStyle, StateValue, StepperStyle, TextFieldStyle,
    Theme, resolve,
};

/// SwiftUI's `Stepper(value:in:step:format:)`: a field for a number with the arrows of a stepper at its end. It draws
/// from the `TextFieldStyle` and the `StepperStyle` in context.
#[derive(PartialEq)]
pub struct NumberField {
    label: Cow<'static, str>,
    value: State<f64>,
    range: (f64, f64),
    step: f64,
    page_step: f64,
    fraction_digits: usize,
    width: Size,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl NumberField {
    pub fn new(label: impl Into<Cow<'static, str>>, value: State<f64>) -> Self {
        Self {
            label: label.into(),
            value,
            range: (f64::MIN, f64::MAX),
            step: 1.0,
            page_step: 10.0,
            fraction_digits: 0,
            width: Size::px(NUMBER_FIELD.width),
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range.into_inner();
        self
    }

    /// What an arrow, ↑ and ↓ add or take; 1 by default.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// What Page Up and Page Down add or take; 10 by default.
    pub fn page_step(mut self, step: f64) -> Self {
        self.page_step = step;
        self
    }

    /// The most digits the field shows and keeps after the point; none by default.
    pub fn fraction_digits(mut self, digits: usize) -> Self {
        self.fraction_digits = digits;
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn style(mut self, restyle: impl Fn(TextFieldStyle) -> TextFieldStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(NumberField);

fn parsed(text: &str, digits: usize, (low, high): (f64, f64)) -> Option<f64> {
    let number: f64 = text.trim().parse().ok()?;
    let scale = 10f64.powi(digits as i32);
    number
        .is_finite()
        .then(|| ((number * scale).round() / scale).max(low).min(high))
}

fn formatted(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match digits {
        0 => text,
        _ => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
    }
}

impl Component for NumberField {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let (value, digits) = (self.value, self.fraction_digits);
        let (low, high) = self.range;
        let current = *value.read();
        let mut text = use_state(|| formatted(current, digits));
        use_side_effect(move || text.set_if_modified(formatted(*value.read(), digits)));
        let mut apply = move || {
            // An untouched text would round the value.
            if *text.peek() != formatted(*value.peek(), digits)
                && let Some(number) = parsed(&text.peek(), digits, (low, high))
            {
                commit(value, number);
            }
            text.set_if_modified(formatted(*value.peek(), digits));
        };
        let focus = use_focus_state::<()>();
        use_side_effect(move || {
            if focus.get().is_none() {
                apply();
            }
        });
        let mut change = move |by: f64| {
            apply();
            let stepped = *value.peek() + by;
            commit(value, stepped.max(low).min(high));
        };

        let (step, page) = (self.step, self.page_step);
        let style: TextFieldStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let state = ControlState {
            disabled,
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let height = style.height;
        let radius = style.shape.corner_radius(height, height, ambient());
        let plain = TextFieldStyle {
            text_align: match use_environment::<InFormRow>().grouped {
                true => TextAlign::End,
                false => style.text_align,
            },
            padding_x: 0.0,
            ..style.clone().plain()
        };
        let margin_y = (height - plain.height) / 2.0;
        let field = TextField::new(text, self.label.clone())
            .style(move |_| plain.clone())
            .autocorrection_disabled(true)
            .disabled(disabled)
            .on_submit(move |_| apply())
            .on_navigate(move |key| match key {
                NamedKey::ArrowUp => change(step),
                NamedKey::ArrowDown => change(-step),
                NamedKey::PageUp => change(page),
                _ => change(-page),
            });
        let arrows = StepperStyle {
            chevron_size: NUMBER_FIELD.chevron,
            chevron_stroke: NUMBER_FIELD.chevron_stroke,
            background: StateValue::new(ShapeStyle::Clear),
            chevron: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            ..resolve(&self.style)
        };
        let arrow = |allowed: bool, by: f64| {
            (allowed && !disabled).then(|| {
                Rc::new(move || {
                    let mut change = change;
                    change(by);
                }) as Rc<dyn Fn()>
            })
        };
        let element = rect()
            .a11y_role(AccessibilityRole::SpinButton)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| {
                node.set_numeric_value(current);
                node.set_numeric_value_step(step);
                if low > f64::MIN {
                    node.set_min_numeric_value(low);
                }
                if high < f64::MAX {
                    node.set_max_numeric_value(high);
                }
                if disabled {
                    node.set_disabled();
                }
            })
            .map(
                (!disabled).then_some(move |by: f32| {
                    let mut change = change;
                    change(f64::from(by) * step);
                }),
                adjustable,
            )
            .direction(Direction::Horizontal)
            .width(self.width.clone())
            .height(Size::px(height))
            .corner_radius(radius)
            .painted(&paints, &style.background)
            .border(outer_hairline(paints.color(style.border.resolve(state))))
            .content(torin::prelude::Content::Flex)
            .child(
                rect()
                    .width(Size::flex(1.0))
                    .padding(Gaps::new(
                        margin_y,
                        NUMBER_FIELD.text_gap,
                        0.0,
                        style.padding_x,
                    ))
                    .child(Focused::new(focus, (), field)),
            )
            .child(stepper_arrows(
                &arrows,
                state,
                arrow(current < high, step),
                arrow(current > low, -step),
            ));
        let focused = focus.get().is_some();
        let ring = use_ring_progress(focused);
        let root = if focused && window_shows_focus() {
            closing_ring(
                element,
                radius.top_left(),
                crate::theme::resolved().focus_ring,
                ring,
            )
        } else {
            element
        };
        self.overrides.apply(dimmed(root, style.opacity))
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests;
