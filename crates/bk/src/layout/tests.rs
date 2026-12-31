use super::*;

#[test]
fn adaptive_columns_fill_the_row_like_swiftui() {
    let column = GridItem::adaptive(120.0).spacing(12.0);
    assert_eq!(adaptive_columns(688.0, column), (5, 128.0));
    assert_eq!(adaptive_columns(100.0, column), (1, 100.0));
}

#[test]
fn views_that_share_a_centered_stack_split_all_of_it() {
    use crate::elements::{HStack, VStack};
    use freya_testing::TestingRunner;

    let areas = |stack: fn() -> Element| {
        let view = move || rect().expanded().center().child(stack());
        let (mut window, ()) = TestingRunner::new(view, (300.0, 200.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.find_many(|node, element| {
            element.accessibility().builder.label().map(|_| {
                let area = node.layout().area;
                (area.min_x(), area.min_y(), area.width(), area.height())
            })
        })
    };
    fn half(name: &'static str) -> Rect {
        rect().a11y_alt(name).child(rect().expanded())
    }
    fn column() -> Element {
        let half = |name| half(name).width(Size::fill()).height(Size::flex(1.0));
        let stack = VStack::new().spacing(0.0).child(half("a")).child(half("b"));
        stack.into_element()
    }
    fn row() -> Element {
        let half = |name| half(name).height(Size::fill()).width(Size::flex(1.0));
        let stack = HStack::new().spacing(0.0).child(half("a")).child(half("b"));
        stack.into_element()
    }
    assert_eq!(
        areas(column),
        [(0.0, 0.0, 300.0, 100.0), (0.0, 100.0, 300.0, 100.0)]
    );
    assert_eq!(
        areas(row),
        [(0.0, 0.0, 150.0, 200.0), (150.0, 0.0, 150.0, 200.0)]
    );
}
