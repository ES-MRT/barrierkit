use freya_engine::prelude::{ParagraphBuilder, ParagraphStyle, raster_n32_premul};

use super::*;

#[test]
fn an_edit_finds_what_a_full_check_finds() {
    let known = |word: &str| !word.starts_with('x');
    let edits = [
        ("", "ok xa\nfine xb"),
        ("ok xa\nfine xb", "ok xa\nfine xb xc"),
        ("ok xa\nfine xb xc", "ok\nnew xd line\nfine xb xc"),
        ("ok\nnew xd line\nfine xb xc", "ok\nfine xb xc"),
        ("a xe b", "a xxe b"),
        ("xf\n\nxg", "xf\n\nxg\n"),
        ("xh xh", "xh"),
    ];
    for (old, new) in edits {
        // The edit comes after the whole old text was checked, or only its first line.
        for tired in [false, true] {
            let mut checked = Checked::default();
            checked.follow(old, 0);
            checked.go_on(known, || tired);
            checked.follow(new, 0);
            checked.go_on(known, || false);
            assert_eq!(checked.found, misspelled(new, known), "{old:?} -> {new:?}");
        }
    }
}

#[test]
fn only_the_lines_that_show_have_their_marks_drawn() {
    let style = ParagraphStyle::default();
    let mut builder = ParagraphBuilder::new(&style, crate::fonts::collection());
    builder.add_text("word\n".repeat(100));
    let mut paragraph = builder.build();
    paragraph.layout(200.0);
    let line = paragraph.height() / paragraph.line_number() as f32;
    let mut surface = raster_n32_premul((200, (3.0 * line) as i32)).unwrap();
    let mut shown = |top: f32| visible(surface.canvas(), &paragraph, top * line);
    let (first, last) = (shown(-50.0).start / 5, shown(-50.0).end / 5);
    assert!((48..=50).contains(&first) && (53..=55).contains(&last));
    assert_eq!(shown(0.0).start, 0);
    assert_eq!(shown(-98.0).end, usize::MAX);
}

#[test]
fn a_long_text_is_checked_a_line_a_turn_and_again_when_a_word_is_accepted() {
    let starts = |checked: &Checked| -> Vec<usize> {
        checked.found.iter().map(|range| range.start).collect()
    };
    let mut checked = Checked::default();
    checked.follow("xa ñu\nxb\nok", 0);
    for found in [vec![0], vec![0, 6], vec![0, 6]] {
        checked.go_on(|word| !word.starts_with('x'), || true);
        assert_eq!(starts(&checked), found);
    }
    assert!(checked.pending.is_empty());
    checked.follow("xa ñu\nxb\nok", 1);
    checked.go_on(|word| word != "xb", || false);
    assert_eq!(starts(&checked), [6]);
}
