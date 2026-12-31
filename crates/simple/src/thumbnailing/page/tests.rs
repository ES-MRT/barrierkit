use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo};

use super::*;

#[test]
fn a_text_page_is_three_by_four_with_ink_at_its_top_left_and_a_binary_file_has_none() {
    let png = text_page(b"fn main() {\n    println!(\"hola\");\n}\n", 512).unwrap();
    let page = Image::from_encoded(Data::new_copy(&png)).unwrap();
    assert_eq!((page.width(), page.height()), (384, 512));
    let info = ImageInfo::new((384, 512), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut rgba = vec![0u8; 384 * 512 * 4];
    assert!(page.read_pixels(&info, &mut rgba, 384 * 4, (0, 0), CachingHint::Disallow));
    let dark = |x: usize, y: usize| rgba[(y * 384 + x) * 4] < 128;
    assert!((0..192).any(|x| (0..64).any(|y| dark(x, y))));
    assert!(!(0..384).any(|x| (400..512).any(|y| dark(x, y))));
    assert!(text_page(b"\x7fELF\x02\x01\x00\x00", 128).is_none());
}
