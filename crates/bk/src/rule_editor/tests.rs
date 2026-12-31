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
