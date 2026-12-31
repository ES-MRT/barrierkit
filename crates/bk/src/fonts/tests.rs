use freya_engine::prelude::{Color, ParagraphBuilder, ParagraphStyle, TextStyle};

use super::*;

#[test]
fn an_empty_line_is_as_tall_as_the_lines_around_it() {
    let mut style = TextStyle::new();
    style.set_font_size(11.0);
    style.set_font_families(&[system_family(ctdesign::MONO.family)]);
    style.set_color(Color::BLACK);
    let mut paragraph_style = ParagraphStyle::default();
    paragraph_style.set_text_style(&style);
    let mut builder = ParagraphBuilder::new(&paragraph_style, collection());
    builder.add_text("first\n\nthird");
    let mut paragraph = builder.build();
    paragraph.layout(f32::MAX);
    let heights: Vec<f64> = paragraph
        .get_line_metrics()
        .iter()
        .map(|line| line.height)
        .collect();
    assert_eq!(heights, [heights[0]; 3]);
}
