use super::*;

#[test]
fn remembered_widths_measure_each_text_once_and_stay_bounded() {
    let key = |text: usize| (text.to_string(), 13f32.to_bits(), FontWeight::NORMAL, None);
    let mut widths = HashMap::new();
    for text in 0..REMEMBERED_WIDTHS {
        remembered(&mut widths, key(text), || 1.0);
    }
    assert_eq!(remembered(&mut widths, key(0), || 2.0), 1.0);
    assert_eq!(remembered(&mut widths, key(REMEMBERED_WIDTHS), || 3.0), 3.0);
    assert_eq!(widths.len(), 1);
}
