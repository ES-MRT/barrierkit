use std::cell::RefCell;

use accesskit::Node;
use freya_testing::{TestingRunner, prelude::*};
use torin::prelude::Size2D;

use crate::accessibility::Marks;
use crate::prelude::*;

const INPUT: AccessibilityId = AccessibilityId(4242);

pub(crate) fn name_of(node: &Node) -> Option<String> {
    let marked = Marks::of(node).label;
    marked.or_else(|| node.label().map(str::to_owned))
}

thread_local! {
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
}

fn field() -> impl IntoElement {
    let value = use_state(|| "draft".to_owned());
    SHOWN.with(|shown| shown.replace(value.read().clone()));
    SearchField::new(value, "Name").a11y_id(INPUT)
}

#[test]
fn an_assistive_app_sets_the_text_of_a_field_by_its_input_node() {
    let (mut window, _) = TestingRunner::new(field, Size2D::new(300.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    assert!(super::set_value(INPUT, "renamed".to_owned()));
    assert!(!super::set_value(AccessibilityId(4243), "lost".to_owned()));
    window.sync_and_update();
    assert_eq!(SHOWN.with(|shown| shown.borrow().clone()), "renamed");
}

#[test]
fn a_press_confirms_only_the_field_that_has_the_focus() {
    let (mut window, _) = TestingRunner::new(field, Size2D::new(300.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    assert!(super::confirms(INPUT, INPUT));
    assert!(!super::confirms(INPUT, AccessibilityId(4243)));
    assert!(!super::confirms(
        AccessibilityId(4243),
        AccessibilityId(4243)
    ));
}

#[test]
fn a_control_says_its_name_and_its_value_apart() {
    thread_local!(static ALL: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) });
    let controls = || {
        let all = use_state(|| false);
        ALL.set(Some(all));
        let (one, share) = (use_state(|| 1usize), use_state(|| 1.0f32));
        let moment = use_state(|| {
            crate::date::CivilDateTime::new(crate::date::CivilDate::new(2026, 11, 6), 9, 30)
        });
        let speed = || PopUpButton::new("Speed", one).item("Slow").item("Fast");
        // Nothing until the state changes, so the update names every control.
        rect().maybe(*all.read(), |el| {
            el.child(speed())
                .child(speed().a11y_alt("Pace"))
                .child(speed().accessibility_label("Rate").accessibility_value("9"))
                .child(speed().pulls_down(true))
                .child(crate::date_picker::DatePicker::new("Day", moment))
                .child(Slider::stepped("Size", 3, share).labels(&["Small", "Medium", "Large"]))
                .child(Button::new("+").accessibility_value("3"))
        })
    };
    let (mut window, _) = TestingRunner::new(controls, Size2D::new(300.0, 400.0), |_| {}, 1.0);
    window.sync_and_update();
    window.run_in(|| ALL.get().expect("the state").set(true));
    let mut update = window.sync_and_update();
    super::resolve_marks(&mut update);
    let said = |label: &str| {
        let mut nodes = update.nodes.iter().map(|(_, node)| node);
        let node =
            nodes.find(|node| node.label() == Some(label) && node.role() != accesskit::Role::Label);
        node.unwrap_or_else(|| panic!("no {label}"))
            .value()
            .map(str::to_owned)
    };
    assert_eq!(said("Speed").as_deref(), Some("Fast"));
    assert_eq!(said("Pace").as_deref(), Some("Fast"));
    assert_eq!(said("Rate").as_deref(), Some("9"));
    assert!(said("Day").is_some_and(|day| day.contains("2026")));
    assert_eq!(said("Size").as_deref(), Some("Medium"));
    assert_eq!(said("+").as_deref(), Some("3"));
}

#[test]
fn a_text_input_marked_as_a_field_takes_its_text_as_a_settable_value() {
    let (root, input) = (accesskit::NodeId(1), accesskit::NodeId(2));
    let mut editor = accesskit::Node::new(accesskit::Role::MultilineTextInput);
    editor.set_label("nota.txt");
    super::mark_field(&mut editor, "", true);
    let mut window = accesskit::Node::new(accesskit::Role::Window);
    window.set_children(vec![input]);
    let mut update = accesskit::TreeUpdate {
        nodes: vec![(root, window), (input, editor)],
        tree: Some(accesskit::TreeInfo::new(root)),
        tree_id: accesskit::TreeId::ROOT,
        focus: input,
    };
    super::resolve_marks(&mut update);
    let (_, editor) = &update.nodes[1];
    assert_eq!(editor.value(), Some("nota.txt"));
    assert!(editor.supports_action(accesskit::Action::SetValue));
    assert!(editor.supports_action(accesskit::Action::Click));
}

#[test]
fn an_assistive_app_steps_every_control_that_holds_a_number() {
    type Values = (State<f32>, State<f64>, State<i64>);
    thread_local!(static VALUES: std::cell::Cell<Option<Values>> = const { std::cell::Cell::new(None) });
    fn controls() -> impl IntoElement {
        let (share, number, count) = (use_state(|| 0.5f32), use_state(|| 5.0), use_state(|| 5));
        VALUES.set(Some((share, number, count)));
        VStack::new()
            .child(Slider::new("Slider", share))
            .child(CircularSlider::new("Dial", share))
            .child(crate::level::LevelSlider::new("Level", share))
            .child(NumberField::new("Number", number))
            .child(crate::compact::Stepper::new("Stepper", count, 0, 10))
    }
    #[derive(PartialEq)]
    struct Controls;
    impl Component for Controls {
        fn render(&self) -> impl IntoElement {
            controls()
        }
    }
    thread_local!(static SHOWN: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) });
    // An update names only what changed: shown in a second pass, the controls are all in it.
    fn later() -> impl IntoElement {
        let shown = use_state(|| false);
        SHOWN.set(Some(shown));
        rect().maybe_child(shown.read().then_some(Controls))
    }
    let (mut window, _) = TestingRunner::new(later, Size2D::new(400.0, 400.0), |_| {}, 1.0);
    window.sync_and_update();
    let mut shown = SHOWN.get().expect("the window rendered");
    window.run_in(|| shown.set(true));
    let update = window.sync_and_update();
    let mut step = |action| {
        for (id, node) in &update.nodes {
            if node.supports_action(action) {
                window.send_accessibility_action(accesskit::ActionRequest {
                    action,
                    target_tree: accesskit::TreeId::ROOT,
                    target_node: *id,
                    data: None,
                });
                window.sync_and_update();
            }
        }
        let (share, number, count) = VALUES.get().expect("the controls rendered");
        (
            (*share.peek() * 100.0).round(),
            *number.peek(),
            *count.peek(),
        )
    };
    assert_eq!(step(accesskit::Action::Increment), (65.0, 6.0, 6));
    assert_eq!(step(accesskit::Action::Decrement), (50.0, 5.0, 5));
}
