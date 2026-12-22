use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction, Gaps, Size};

use crate::compact::IconButton;
use crate::controlled::use_mirror;
use crate::controls::TextField;
use crate::elements::{Overrides, forward_overrides};
use crate::i18n::text;
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::popup_button::PopUpButton;
use crate::style::text;
use crate::styles::{ControlState, Paints, RuleEditorStyle, Theme, resolve};
use crate::symbol::Symbol;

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

    pub fn insert_after(&mut self, id: u64, fields: &[RuleField], compound: bool) {
        let next = self.max_id() + 1;
        let fresh = if compound {
            Criterion::Group {
                id: next,
                predicate: Predicate {
                    all: true,
                    rules: vec![Criterion::Rule(Rule::new(next + 1, fields, 0))],
                },
            }
        } else {
            Criterion::Rule(Rule::new(next, fields, 0))
        };
        let mut slot = Some(fresh);
        if !self.place_after(id, &mut slot) {
            self.rules.extend(slot);
        }
    }

    fn place_after(&mut self, id: u64, fresh: &mut Option<Criterion>) -> bool {
        if let Some(index) = self.rules.iter().position(|criterion| criterion.id() == id) {
            if let Some(fresh) = fresh.take() {
                self.rules.insert(index + 1, fresh);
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

fn add_button(
    id: u64,
    fields: Vec<RuleField>,
    mut predicate: State<Predicate>,
    compound: bool,
) -> IconButton {
    let (symbol, label) = if compound {
        (Symbol::Ellipsis, text!("rule-add-compound"))
    } else {
        (Symbol::Plus, text!("rule-add"))
    };
    IconButton::new(symbol, label)
        .on_press(move |_| predicate.write().insert_after(id, &fields, compound))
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
        let set_all = self.set_all.clone();
        let selection = use_mirror(usize::from(!self.all), move |index| {
            set_all.call(index == 0)
        });
        rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.spacing)
            .child(
                PopUpButton::new(text!("rule-match"), selection)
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

fn indented(depth: usize, indent: f32, row: Rect) -> Rect {
    row.width(Size::fill())
        .padding(Gaps::new(0.0, 0.0, 0.0, depth as f32 * indent))
}

forward_overrides!(RuleEditor);

impl Component for RuleEditor {
    fn render(&self) -> impl IntoElement {
        let style: RuleEditorStyle = resolve(&self.style);
        let mut predicate = self.predicate;
        let held = use_held_modifiers();
        let compound = held.read().contains(Modifiers::ALT);
        let current = predicate.read().clone();
        let header = rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.spacing)
            .child(MatchPicker {
                all: current.all,
                set_all: Callback::new(move |all| predicate.write().all = all),
                style: self.style.clone(),
            })
            .maybe_child(
                current
                    .rules
                    .is_empty()
                    .then(|| add_button(0, self.fields.clone(), predicate, compound)),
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
                depth,
                indent: style.indent,
                spacing: style.row_spacing,
                compound,
            }
            .into_element(),
            Criterion::Group {
                id,
                predicate: group,
            } => {
                let mut editor = predicate;
                indented(
                    depth,
                    style.indent,
                    rect()
                        .direction(Direction::Horizontal)
                        .content(torin::prelude::Content::flex())
                        .cross_align(Alignment::Center)
                        .spacing(style.row_spacing),
                )
                .child(MatchPicker {
                    all: group.all,
                    set_all: Callback::new(move |all| editor.write().set_all(id, all)),
                    style: self.style.clone(),
                })
                .child(rect().width(Size::flex(1.0)))
                .child(
                    IconButton::new(Symbol::Minus, text!("rule-remove"))
                        .disabled(single && depth == 0)
                        .on_press(move |_| editor.write().remove(id)),
                )
                .child(add_button(id, self.fields.clone(), predicate, compound))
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
    indent: f32,
    spacing: f32,
    compound: bool,
}

impl Component for RuleRow {
    fn render(&self) -> impl IntoElement {
        let id = self.id;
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
        let field = use_mirror(rule.field, move |index| {
            let fresh = Rule::new(id, &fields, index);
            predicate.write().update(id, |rule| *rule = fresh);
        });
        let field_picker = self.fields.iter().fold(
            PopUpButton::new(text!("rule-field"), field),
            |picker, field| picker.item(field.label.clone()),
        );
        let kind_operators = operators(kind);
        let operator = use_mirror(
            kind_operators
                .iter()
                .position(|operator| *operator == rule.operator)
                .unwrap_or(0),
            move |index| {
                predicate
                    .write()
                    .update(id, |rule| rule.operator = kind_operators[index])
            },
        );
        let operator_picker = kind_operators.iter().fold(
            PopUpButton::new(text!("rule-operator"), operator),
            |picker, operator| picker.item(operator_label(*operator)),
        );
        let picked = match kind {
            RuleKind::Choice(choices) => choices.clone(),
            RuleKind::Text | RuleKind::Number => Vec::new(),
        };
        let choice = use_mirror(
            picked.iter().position(|c| *c == rule.value).unwrap_or(0),
            move |index| {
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
                    PopUpButton::new(text!("rule-value"), choice),
                    |picker, choice| picker.item(choice.clone()),
                )
                .into_element(),
            RuleKind::Text | RuleKind::Number => {
                TextField::new(value, text!("rule-value")).into_element()
            }
        };
        indented(
            self.depth,
            self.indent,
            rect()
                .direction(Direction::Horizontal)
                .content(torin::prelude::Content::flex())
                .cross_align(Alignment::Center)
                .spacing(self.spacing),
        )
        .child(field_picker)
        .child(operator_picker)
        .child(rect().width(Size::flex(1.0)).child(editor))
        .child(
            IconButton::new(Symbol::Minus, text!("rule-remove"))
                .disabled(!self.removable)
                .on_press(move |_| predicate.write().remove(id)),
        )
        .child(add_button(
            id,
            self.fields.clone(),
            predicate,
            self.compound,
        ))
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
