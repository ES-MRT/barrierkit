use super::*;

fn rect(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Rect {
    Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

fn two_lines() -> TextLayout {
    let mut layout = TextLayout::default();
    layout.push("H", rect(10.0, 10.0, 18.0, 22.0));
    layout.push("i", rect(18.0, 10.0, 22.0, 22.0));
    layout.push("fi", rect(30.0, 11.0, 40.0, 22.0));
    layout.push("Yo", rect(10.0, 30.0, 26.0, 42.0));
    layout
}

#[test]
fn words_and_lines_split_by_the_gaps_between_glyphs() {
    let layout = two_lines();
    assert_eq!(layout.string(), "Hi fi\nYo");
    assert_eq!(
        layout.character_bounds(4),
        Some(rect(35.0, 11.0, 40.0, 22.0))
    );
    assert_eq!(layout.character_index(20.0, 15.0), Some(1));
    assert_eq!(layout.character_index(27.0, 15.0), Some(3));
    assert_eq!(layout.character_index(100.0, 100.0), None);
}

#[test]
fn a_selection_has_one_rect_per_line() {
    let layout = two_lines();
    assert_eq!(
        layout.selection_bounds(1..8),
        [rect(18.0, 10.0, 40.0, 22.0), rect(10.0, 30.0, 26.0, 42.0)]
    );
    assert!(layout.selection_bounds(5..6).is_empty());
    assert!(layout.selection_bounds(70..99).is_empty());
}

#[test]
fn find_ignores_case_and_counts_chars() {
    let mut layout = two_lines();
    layout.push("ÉTÉ", rect(30.0, 30.0, 60.0, 42.0));
    assert_eq!(layout.find("I"), [1..2, 4..5]);
    assert_eq!(layout.find("été"), vec![9..12]);
    assert_eq!(layout.find("i f"), vec![1..4]);
    assert!(layout.find("").is_empty());
}
