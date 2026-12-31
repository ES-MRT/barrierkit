use super::*;

#[test]
fn adaptive_columns_fill_the_row_like_swiftui() {
    let column = GridItem::adaptive(120.0).spacing(12.0);
    assert_eq!(adaptive_columns(688.0, column), (5, 128.0));
    assert_eq!(adaptive_columns(100.0, column), (1, 100.0));
}
