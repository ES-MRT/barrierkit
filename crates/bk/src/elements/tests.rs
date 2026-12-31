use freya_testing::TestingRunner;

use super::*;

thread_local!(static MOUNTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// A view that counts its mounts, for the tests of what must not mount its content again.
#[derive(PartialEq)]
pub(crate) struct Counted;

impl Counted {
    /// The mounts since the last call.
    pub(crate) fn take() -> u32 {
        MOUNTS.take()
    }
}

impl Component for Counted {
    fn render(&self) -> impl IntoElement {
        use_hook(|| MOUNTS.set(MOUNTS.get() + 1));
        rect().width(Size::px(30.0)).height(Size::px(30.0))
    }
}

#[test]
fn a_key_given_to_a_control_is_the_one_its_list_compares() {
    let (mut window, ()) = TestingRunner::new(
        || {
            let count = use_state(|| 1i64);
            let stepper = || crate::compact::Stepper::new("Copies", count, 1, 9);
            let third = stepper().key(3).render_key();
            assert_eq!(third, stepper().key(3).render_key());
            assert_ne!(third, stepper().key(4).render_key());
            assert_ne!(third, stepper().render_key());
            rect()
        },
        (10.0, 10.0).into(),
        |_| {},
        1.0,
    );
    window.sync_and_update();
}

#[test]
fn a_custom_size_line_is_as_tall_as_swiftuis() {
    let measured = [
        (10.0, 13.0),
        (13.0, 16.0),
        (17.0, 20.0),
        (20.0, 24.0),
        (48.0, 56.0),
        (96.0, 113.0),
    ];
    for (size, line) in measured {
        assert_eq!(system_line_height(size), line, "{size} pt");
    }
}

fn heights(mut column: VStack) -> Vec<f32> {
    let gap = |child: &Element| {
        let Element::Element { element, .. } = child else {
            return None;
        };
        match element.layout().layout.height {
            Size::Pixels(height) => Some(height.get()),
            _ => None,
        }
    };
    column.0.children_mut().iter().filter_map(gap).collect()
}

#[test]
fn a_column_spaces_a_row_by_the_views_in_it() {
    let (mut window, ()) = TestingRunner::new(rect, (10.0, 10.0).into(), |_| {}, 1.0);
    window.sync_and_update();
    window.run_in(|| {
        let gap = |column: VStack| heights(column).first().map_or(0.0, |gap| gap.round());
        let button = || rect();
        let row = || HStack::new().child(button()).child(Text::new("Text"));
        assert_eq!(gap(VStack::new().child(button()).child(button())), 8.0);
        assert_eq!(gap(VStack::new().child(button()).child(row())), 5.0);
        assert_eq!(gap(VStack::new().child(row()).child(button())), 8.0);
        assert_eq!(
            gap(VStack::new().child(button()).child(row().padding(4.0))),
            8.0
        );
        let texts = || VStack::new().child(Text::new("a")).child(Text::new("b"));
        assert_eq!(gap(VStack::new().child(texts()).child(texts())), 0.0);
        let spaced = || HStack::new().child(Text::new("a")).child(Spacer::new());
        assert_eq!(gap(VStack::new().child(spaced()).child(spaced())), 0.0);
    });
}

#[test]
fn a_handler_leaves_a_control_where_its_position_or_its_flexible_width_puts_it() {
    use crate::prelude::Button;
    use torin::prelude::{Content, Position};
    let area = |button: fn() -> Button| {
        let view = move || {
            rect()
                .expanded()
                .direction(Direction::Horizontal)
                .content(Content::flex())
                .main_align(Alignment::End)
                .child(rect().width(Size::px(50.0)))
                .child(button())
        };
        let (mut window, ()) = TestingRunner::new(view, (400.0, 100.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.find(|node, element| {
            (element.accessibility().builder.role() == AccessibilityRole::Button)
                .then(|| node.layout().area)
        })
    };
    fn placed() -> Button {
        Button::new("Add").position(Position::new_absolute().left(20.0).top(30.0))
    }
    fn wide() -> Button {
        ContainerSizeExt::width(Button::new("Add"), Size::flex(1.0))
    }
    assert_eq!(area(placed), area(|| placed().on_pointer_enter(|_| {})));
    assert_eq!(area(wide), area(|| wide().on_pointer_enter(|_| {})));
}

#[test]
fn a_label_starts_its_title_after_the_symbols_own_width() {
    let start = |symbol: Symbol| {
        let view = move || rect().child(Label::new("Title", symbol));
        let (mut window, ()) = TestingRunner::new(view, (200.0, 40.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.find(|node, element| {
            freya_core::prelude::Label::try_downcast(element).map(|_| node.layout().area.min_x())
        })
    };
    let folder = start(Symbol::Folder).unwrap();
    assert!(folder > start(Symbol::Trash).unwrap() + 2.0);
    assert!((folder - 27.0).abs() < 1.5, "{folder}");
}
