use ctdesign::{HAIRLINE, RULE_EDITOR};
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Content, Direction, Gaps, Size};

use crate::binding::Binding;
use crate::controlled::use_mirror;
use crate::controls::{Button, ControlSize, TextField};
use crate::elements::{Overrides, forward_overrides};
use crate::i18n::text;
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::popup_button::PopUpButton;
use crate::style::text;
use crate::styles::{
    ButtonStyle, ControlState, Paints, RuleEditorStyle, TextFieldStyle, Theme, resolve,
};
use crate::symbol::{Image, Symbol};

#[derive(Clone, Debug, PartialEq)]
pub enum RuleKind {
    Text,
    Number,
    Choice(Vec<Cow<'static, str>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RuleField {
    pub label: Cow<'static, str>,
    pub kind: RuleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Contains,
    BeginsWith,
    EndsWith,
    Is,
    IsNot,
    Greater,
    Less,
}

pub fn operators(kind: &RuleKind) -> &'static [Operator] {
    match kind {
        RuleKind::Text => &[
            Operator::Contains,
            Operator::BeginsWith,
            Operator::EndsWith,
            Operator::Is,
            Operator::IsNot,
        ],
        RuleKind::Number => &[
            Operator::Is,
            Operator::IsNot,
            Operator::Greater,
            Operator::Less,
        ],
        RuleKind::Choice(_) => &[Operator::Is, Operator::IsNot],
    }
}

fn operator_label(operator: Operator) -> &'static str {
    match operator {
        Operator::Contains => text!("rule-contains"),
        Operator::BeginsWith => text!("rule-begins-with"),
        Operator::EndsWith => text!("rule-ends-with"),
        Operator::Is => text!("rule-is"),
        Operator::IsNot => text!("rule-is-not"),
        Operator::Greater => text!("rule-greater"),
        Operator::Less => text!("rule-less"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: u64,
    pub field: usize,
    pub operator: Operator,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Criterion {
    Rule(Rule),
    Group { id: u64, predicate: Predicate },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Predicate {
    pub all: bool,
    pub rules: Vec<Criterion>,
}

impl Rule {
    pub fn new(id: u64, fields: &[RuleField], field: usize) -> Self {
        let kind = fields
            .get(field)
            .map_or(&RuleKind::Text, |field| &field.kind);
        Self {
            id,
            field,
            operator: operators(kind)[0],
            value: match kind {
                RuleKind::Choice(choices) => choices
                    .first()
                    .map_or_else(String::new, ToString::to_string),
                _ => String::new(),
            },
        }
    }

    pub fn matches(&self, kind: &RuleKind, actual: &str) -> bool {
        if *kind == RuleKind::Number {
            let (Ok(actual), Ok(wanted)) =
                (actual.trim().parse::<f64>(), self.value.trim().parse())
            else {
                return false;
            };
            return match self.operator {
                Operator::Is => actual == wanted,
                Operator::IsNot => actual != wanted,
                Operator::Greater => actual > wanted,
                Operator::Less => actual < wanted,
                _ => false,
            };
        }
        let (actual, wanted) = (actual.to_lowercase(), self.value.to_lowercase());
        match self.operator {
            Operator::Contains => actual.contains(&wanted),
            Operator::BeginsWith => actual.starts_with(&wanted),
            Operator::EndsWith => actual.ends_with(&wanted),
            Operator::Is => actual == wanted,
            Operator::IsNot => actual != wanted,
            Operator::Greater | Operator::Less => false,
        }
    }
}

impl Criterion {
    fn id(&self) -> u64 {
        match self {
            Criterion::Rule(rule) => rule.id,
            Criterion::Group { id, .. } => *id,
        }
    }
}

impl Predicate {
    pub fn evaluate(&self, fields: &[RuleField], value_of: &impl Fn(usize) -> String) -> bool {
        let mut results = self.rules.iter().map(|criterion| match criterion {
            Criterion::Rule(rule) => fields
                .get(rule.field)
                .is_some_and(|field| rule.matches(&field.kind, &value_of(rule.field))),
            Criterion::Group { predicate, .. } => predicate.evaluate(fields, value_of),
        });
        if self.all {
            results.all(|matched| matched)
        } else {
            self.rules.is_empty() || results.any(|matched| matched)
        }
    }

    fn max_id(&self) -> u64 {
        self.rules
            .iter()
            .map(|criterion| match criterion {
                Criterion::Rule(rule) => rule.id,
                Criterion::Group { id, predicate } => (*id).max(predicate.max_id()),
            })
            .max()
            .unwrap_or(0)
    }

    pub fn rule(&self, id: u64) -> Option<&Rule> {
        self.rules.iter().find_map(|criterion| match criterion {
            Criterion::Rule(rule) => (rule.id == id).then_some(rule),
            Criterion::Group { predicate, .. } => predicate.rule(id),
        })
    }

    fn group_mut(&mut self, id: u64) -> Option<&mut Predicate> {
        self.rules.iter_mut().find_map(|criterion| match criterion {
            Criterion::Group {
                id: group,
                predicate,
            } => {
                if *group == id {
                    Some(predicate)
                } else {
                    predicate.group_mut(id)
                }
            }
            Criterion::Rule(_) => None,
        })
    }

    fn rule_mut(&mut self, id: u64) -> Option<&mut Rule> {
        self.rules.iter_mut().find_map(|criterion| match criterion {
            Criterion::Rule(rule) => (rule.id == id).then_some(rule),
            Criterion::Group { predicate, .. } => predicate.rule_mut(id),
        })
    }

    fn update(&mut self, id: u64, change: impl FnOnce(&mut Rule)) {
        if let Some(rule) = self.rule_mut(id) {
            change(rule);
        }
    }

    fn set_all(&mut self, id: u64, all: bool) {
        if let Some(group) = self.group_mut(id) {
            group.all = all;
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.rules.retain(|criterion| criterion.id() != id);
        for criterion in &mut self.rules {
            if let Criterion::Group { predicate, .. } = criterion {
                predicate.remove(id);
            }
        }
        self.rules.retain(|criterion| {
            !matches!(criterion, Criterion::Group { predicate, .. } if predicate.rules.is_empty())
        });
    }

    fn fresh(&self, fields: &[RuleField], compound: bool) -> Criterion {
        let next = self.max_id() + 1;
        if compound {
            Criterion::Group {
                id: next,
                predicate: Predicate {
                    all: true,
                    rules: vec![Criterion::Rule(Rule::new(next + 1, fields, 0))],
                },
            }
        } else {
            Criterion::Rule(Rule::new(next, fields, 0))
        }
    }

    fn insert_first(&mut self, fields: &[RuleField], compound: bool) {
        let fresh = self.fresh(fields, compound);
        self.rules.insert(0, fresh);
    }

    /// Adds a rule, or a group with one, in the row below the one of `id`: after a rule, and first in a group.
    pub fn insert_after(&mut self, id: u64, fields: &[RuleField], compound: bool) {
        let mut slot = Some(self.fresh(fields, compound));
        if !self.place_after(id, &mut slot) {
            self.rules.extend(slot);
        }
    }

    fn place_after(&mut self, id: u64, fresh: &mut Option<Criterion>) -> bool {
        if let Some(index) = self.rules.iter().position(|criterion| criterion.id() == id) {
            if let Some(fresh) = fresh.take() {
                match &mut self.rules[index] {
                    Criterion::Group { predicate, .. } => predicate.rules.insert(0, fresh),
                    Criterion::Rule(_) => self.rules.insert(index + 1, fresh),
                }
            }
            return true;
        }
        self.rules.iter_mut().any(|criterion| match criterion {
            Criterion::Group { predicate, .. } => predicate.place_after(id, fresh),
            Criterion::Rule(_) => false,
        })
    }

    fn rows(&self, depth: usize, out: &mut Vec<(usize, Criterion)>) {
        for criterion in &self.rules {
            out.push((depth, criterion.clone()));
            if let Criterion::Group { predicate, .. } = criterion {
                predicate.rows(depth + 1, out);
            }
        }
    }
}

#[derive(PartialEq)]
pub struct RuleEditor {
    label: Cow<'static, str>,
    fields: Vec<RuleField>,
    predicate: State<Predicate>,
    style: Theme,
    overrides: Overrides,
}

impl RuleEditor {
    pub fn new(
        label: impl Into<Cow<'static, str>>,
        fields: Vec<RuleField>,
        predicate: State<Predicate>,
    ) -> Self {
        Self {
            label: label.into(),
            fields,
            predicate,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(RuleEditorStyle) -> RuleEditorStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

fn row_button(symbol: Symbol, label: &'static str) -> Button {
    Button::new(label)
        .label(move || Image::system(symbol).font_size(RULE_EDITOR.button_symbol))
        .size(ControlSize::Small)
        .style(|style: ButtonStyle| ButtonStyle {
            padding_x: 0.0,
            ..style
        })
        .width(Size::px(RULE_EDITOR.button_width))
}

fn remove_button(id: u64, mut predicate: State<Predicate>, removable: bool) -> Button {
    row_button(Symbol::Minus, text!("rule-remove"))
        .disabled(!removable)
        .on_press(move |_| predicate.write().remove(id))
}

fn add_button(
    after: Option<u64>,
    fields: Vec<RuleField>,
    mut predicate: State<Predicate>,
    compound: bool,
) -> Button {
    let (symbol, label) = if compound {
        (Symbol::Ellipsis, text!("rule-add-compound"))
    } else {
        (Symbol::Plus, text!("rule-add"))
    };
    row_button(symbol, label).on_press(move |_| match after {
        Some(id) => predicate.write().insert_after(id, &fields, compound),
        None => predicate.write().insert_first(&fields, compound),
    })
}

#[derive(PartialEq)]
struct MatchPicker {
    all: bool,
    set_all: Callback<bool, ()>,
    style: Theme,
}

impl Component for MatchPicker {
    fn render(&self) -> impl IntoElement {
        let style: RuleEditorStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let (all, set_all) = (self.all, self.set_all.clone());
        let selection = Binding::new(
            move || usize::from(!all),
            move |index| set_all.call(index == 0),
        );
        rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.row_spacing)
            .child(
                PopUpButton::new(text!("rule-match"), selection)
                    .size(ControlSize::Small)
                    .item(text!("rule-all"))
                    .item(text!("rule-any")),
            )
            .child(text(
                text!("rule-of-the-following"),
                style.font,
                paints.color(style.label.resolve(ControlState::default())),
            ))
    }
}

fn row(
    style: &RuleEditorStyle,
    depth: usize,
    editors: Rect,
    buttons: impl IntoIterator<Item = Button>,
) -> Rect {
    let (leading, trailing) = style.row_padding;
    let line = Paints::current(ControlState::default()).fill(&style.separator);
    let controls = rect()
        .width(Size::fill())
        .height(Size::fill())
        .direction(Direction::Horizontal)
        .content(Content::flex())
        .cross_align(Alignment::Center)
        .spacing(RULE_EDITOR.button_gap)
        .padding(Gaps::new(
            0.0,
            trailing,
            0.0,
            leading + depth as f32 * style.indent,
        ))
        .child(
            editors
                .width(Size::flex(1.0))
                .direction(Direction::Horizontal)
                .content(Content::flex())
                .cross_align(Alignment::Center)
                .spacing(style.row_spacing),
        )
        .children(buttons.into_iter().map(IntoElement::into_element));
    rect()
        .width(Size::fill())
        .height(Size::px(style.row_height))
        .child(controls)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(HAIRLINE))
                .margin(Gaps::new(-HAIRLINE, 0.0, 0.0, 0.0))
                .background(line),
        )
}

forward_overrides!(RuleEditor);

impl Component for RuleEditor {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: RuleEditorStyle = resolve(&self.style);
        let mut predicate = self.predicate;
        let held = use_held_modifiers();
        let compound = held.read().contains(Modifiers::ALT);
        let current = predicate.read().clone();
        let header = row(
            &style,
            0,
            rect().child(MatchPicker {
                all: current.all,
                set_all: Callback::new(move |all| predicate.write().all = all),
                style: self.style.clone(),
            }),
            [add_button(None, self.fields.clone(), predicate, compound)],
        );
        let single = current.rules.len() == 1;
        let mut rows = Vec::new();
        current.rows(0, &mut rows);
        // A rule whose field the app removed gets no row: RuleRow would run fewer hooks than before.
        let field_count = self.fields.len();
        let rows = rows
            .into_iter()
            .filter(|(_, criterion)| {
                !matches!(criterion, Criterion::Rule(rule) if rule.field >= field_count)
            })
            .map(|(depth, criterion)| match criterion {
            Criterion::Rule(rule) => RuleRow {
                id: rule.id,
                fields: self.fields.clone(),
                predicate,
                removable: !(single && depth == 0),
                depth: depth + 1,
                style: self.style.clone(),
                compound,
            }
            .into_element(),
            Criterion::Group {
                id,
                predicate: group,
            } => {
                let mut editor = predicate;
                row(
                    &style,
                    depth + 1,
                    rect().child(MatchPicker {
                        all: group.all,
                        set_all: Callback::new(move |all| editor.write().set_all(id, all)),
                        style: self.style.clone(),
                    }),
                    [
                        remove_button(id, predicate, !(single && depth == 0)),
                        add_button(Some(id), self.fields.clone(), predicate, compound),
                    ],
                )
                .into_element()
            }
        });
        let root = track_modifiers(
            rect()
                .a11y_role(AccessibilityRole::Group)
                .a11y_alt(&*self.label)
                .width(Size::fill())
                .direction(Direction::Vertical)
                .spacing(style.spacing)
                .child(header)
                .children(rows),
            held,
        );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
struct RuleRow {
    id: u64,
    fields: Vec<RuleField>,
    predicate: State<Predicate>,
    removable: bool,
    depth: usize,
    style: Theme,
    compound: bool,
}

impl Component for RuleRow {
    fn render(&self) -> impl IntoElement {
        let id = self.id;
        let style: RuleEditorStyle = resolve(&self.style);
        let mut predicate = self.predicate;
        let Some(rule) = predicate.read().rule(id).cloned() else {
            return rect().into_element();
        };
        let Some(field) = self.fields.get(rule.field) else {
            return rect().into_element();
        };
        let kind = &field.kind;
        let value = use_mirror(rule.value.clone(), move |typed| {
            predicate.write().update(id, |rule| rule.value = typed)
        });
        let fields = self.fields.clone();
        let field = Binding::new(
            move || rule.field,
            move |index| {
                let fresh = Rule::new(id, &fields, index);
                predicate.write().update(id, |rule| *rule = fresh);
            },
        );
        let field_picker = self.fields.iter().fold(
            PopUpButton::new(text!("rule-field"), field).size(ControlSize::Small),
            |picker, field| picker.item(field.label.clone()),
        );
        let kind_operators = operators(kind);
        let operator_index = kind_operators
            .iter()
            .position(|operator| *operator == rule.operator)
            .unwrap_or(0);
        let operator = Binding::new(
            move || operator_index,
            move |index: usize| {
                predicate
                    .write()
                    .update(id, |rule| rule.operator = kind_operators[index])
            },
        );
        let operator_picker = kind_operators.iter().fold(
            PopUpButton::new(text!("rule-operator"), operator).size(ControlSize::Small),
            |picker, operator| picker.item(operator_label(*operator)),
        );
        let picked = match kind {
            RuleKind::Choice(choices) => choices.clone(),
            RuleKind::Text | RuleKind::Number => Vec::new(),
        };
        let picked_index = picked.iter().position(|c| *c == rule.value).unwrap_or(0);
        let choice = Binding::new(
            move || picked_index,
            move |index: usize| {
                if let Some(chosen) = picked.get(index) {
                    let chosen = chosen.to_string();
                    predicate.write().update(id, |rule| rule.value = chosen);
                }
            },
        );
        let editor = match kind {
            RuleKind::Choice(choices) => choices
                .iter()
                .fold(
                    PopUpButton::new(text!("rule-value"), choice).size(ControlSize::Small),
                    |picker, choice| picker.item(choice.clone()),
                )
                .into_element(),
            RuleKind::Text | RuleKind::Number => TextField::new(value, text!("rule-value"))
                .size(ControlSize::Small)
                .style(|style| TextFieldStyle {
                    height: RULE_EDITOR.field_height,
                    ..style
                })
                .into_element(),
        };
        row(
            &style,
            self.depth,
            rect()
                .child(field_picker)
                .child(operator_picker)
                .child(rect().width(Size::flex(1.0)).child(editor)),
            [
                remove_button(id, predicate, self.removable),
                add_button(Some(id), self.fields.clone(), predicate, self.compound),
            ],
        )
        .into_element()
    }

    fn render_key(&self) -> DiffKey {
        DiffKey::U64(self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Vec<RuleField> {
        [RuleKind::Text, RuleKind::Number]
            .map(|kind| RuleField {
                label: "field".into(),
                kind,
            })
            .to_vec()
    }

    fn rule(id: u64, field: usize, operator: Operator, value: &str) -> Criterion {
        Criterion::Rule(Rule {
            id,
            field,
            operator,
            value: value.into(),
        })
    }

    #[test]
    fn a_predicate_matches_all_or_any_of_its_rules_and_groups() {
        let fields = fields();
        let value_of = |field: usize| ["Report.PDF", "12"][field].to_string();
        let group = |all, rules| Criterion::Group {
            id: 9,
            predicate: Predicate { all, rules },
        };
        let name = rule(1, 0, Operator::EndsWith, ".pdf");
        let small = rule(2, 1, Operator::Less, "10");
        let any = |rules| Predicate { all: false, rules };
        assert!(any(vec![]).evaluate(&fields, &value_of));
        assert!(any(vec![small.clone(), name.clone()]).evaluate(&fields, &value_of));
        assert!(
            !Predicate {
                all: true,
                rules: vec![name.clone(), group(false, vec![small.clone()])],
            }
            .evaluate(&fields, &value_of)
        );
        assert!(!any(vec![rule(3, 7, Operator::Is, "")]).evaluate(&fields, &value_of));
    }

    #[test]
    fn removing_a_groups_last_rule_drops_the_group_and_new_ids_pass_the_highest() {
        let fields = fields();
        let mut predicate = Predicate {
            all: true,
            rules: vec![rule(1, 0, Operator::Is, "a")],
        };
        predicate.insert_after(1, &fields, true);
        assert_eq!(predicate.rows_of(), [(0, 1), (0, 2), (1, 3)]);
        predicate.insert_after(3, &fields, false);
        assert_eq!(predicate.rows_of(), [(0, 1), (0, 2), (1, 3), (1, 4)]);
        predicate.remove(3);
        predicate.remove(4);
        assert_eq!(predicate.rows_of(), [(0, 1)]);
        predicate.insert_after(9, &fields, false);
        assert_eq!(predicate.rows_of(), [(0, 1), (0, 2)]);
    }

    #[test]
    fn the_add_button_of_a_group_and_of_the_header_puts_the_rule_in_the_next_row() {
        let fields = fields();
        let mut predicate = Predicate {
            all: true,
            rules: vec![rule(1, 0, Operator::Is, "a")],
        };
        predicate.insert_after(1, &fields, true);
        predicate.insert_after(2, &fields, false);
        assert_eq!(predicate.rows_of(), [(0, 1), (0, 2), (1, 4), (1, 3)]);
        predicate.insert_first(&fields, false);
        assert_eq!(predicate.rows_of()[0], (0, 5));
    }

    #[test]
    fn the_rules_sit_one_level_inside_the_header_in_rows_with_a_line_under_each() {
        let editor = || {
            let predicate = use_state(|| Predicate {
                all: true,
                rules: vec![rule(1, 0, Operator::Is, "a"), rule(2, 1, Operator::Is, "2")],
            });
            RuleEditor::new("Filter", fields(), predicate)
        };
        let (mut window, ()) = freya_testing::TestingRunner::new(
            editor,
            torin::prelude::Size2D::new(480.0, 120.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let areas = |wanted: (f32, f32)| {
            window.find_many(|node, _| {
                let area = node.layout().visible_area();
                ((area.width(), area.height()) == wanted)
                    .then_some((area.min_x().round(), area.min_y().round()))
            })
        };
        assert_eq!(
            areas((480.0, HAIRLINE)),
            [(0.0, 31.0), (0.0, 63.0), (0.0, 95.0)]
        );
        assert_eq!(
            areas((RULE_EDITOR.button_width, 20.0)),
            [
                (439.0, 6.0),
                (406.0, 38.0),
                (439.0, 38.0),
                (406.0, 70.0),
                (439.0, 70.0)
            ]
        );
        let menus: Vec<_> = window.find_many(|node, element| {
            let area = node.layout().area;
            (element.accessibility().builder.role() == AccessibilityRole::ComboBox)
                .then_some((area.min_x(), area.height()))
        });
        assert_eq!(menus[0], (7.0, 20.0));
        assert_eq!(menus[1], (37.0, 20.0));
    }

    impl Predicate {
        fn rows_of(&self) -> Vec<(usize, u64)> {
            let mut rows = Vec::new();
            self.rows(0, &mut rows);
            rows.into_iter()
                .map(|(depth, criterion)| (depth, criterion.id()))
                .collect()
        }
    }
}
