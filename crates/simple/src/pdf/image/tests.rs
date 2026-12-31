use super::*;

const EMPTY: &[u8] = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
    trailer << /Root 1 0 R >>";

fn unpacked(
    samples: &[u8],
    size: [usize; 2],
    space: &ColorSpace,
    key: Option<&[i64]>,
) -> Result<Pixels, Error> {
    let file = File::open(EMPTY, "").unwrap();
    unpack(
        &file,
        samples,
        size,
        8,
        space,
        &space.default_decode(8),
        key,
    )
}

#[test]
fn one_bit_samples_unpack_from_the_high_bit() {
    assert_eq!(sample(&[0b1010_0000], 0, 1), 1);
    assert_eq!(sample(&[0b1010_0000], 1, 1), 0);
    assert_eq!(sample(&[0b0001_0010], 1, 4), 2);
    assert_eq!(sample(&[1, 2], 0, 16), 258);
    assert_eq!(sample(&[], 5, 8), 0);
}

#[test]
fn gray_and_indexed_images_become_rgba() {
    let gray = unpacked(&[0, 255], [2, 1], &ColorSpace::Gray, None).unwrap();
    assert_eq!(gray.rgba, [0, 0, 0, 255, 255, 255, 255, 255]);
    let space = ColorSpace::Indexed {
        base: std::rc::Rc::new(ColorSpace::Rgb),
        high: 1,
        lookup: vec![255, 0, 0, 0, 0, 255],
    };
    let indexed = unpacked(&[1, 0], [2, 1], &space, None).unwrap();
    assert_eq!(indexed.rgba, [0, 0, 255, 255, 255, 0, 0, 255]);
}

#[test]
fn huge_images_unpack_subsampled() {
    let samples = vec![128u8; 4096 * 2];
    let pixels = unpacked(&samples, [4096, 2], &ColorSpace::Gray, None).unwrap();
    assert_eq!(pixels.width, 2048);
    assert_eq!(pixels.rgba.len(), pixels.width * pixels.height * 4);
}

#[test]
fn a_color_key_mask_clears_matching_samples() {
    let pixels = unpacked(&[10, 200], [2, 1], &ColorSpace::Gray, Some(&[0, 20])).unwrap();
    assert_eq!(pixels.rgba[3], 0);
    assert_eq!(pixels.rgba[7], 255);
}

#[test]
fn a_mask_past_the_limits_or_unreadable_leaves_its_image_whole() {
    let file = File::open(EMPTY, "").unwrap();
    let dict = |entries: &[(&[u8], Object)]| {
        let entry = |(key, value): &(&[u8], Object)| (Box::from(*key), value.clone());
        entries.iter().map(entry).collect::<Dict>()
    };
    let size = |side| {
        [
            (&b"Width"[..], Object::Int(side)),
            (b"Height", Object::Int(side)),
        ]
    };
    let name = |name: &[u8]| Object::Name(std::rc::Rc::from(name));
    let huge = dict(&size(10_000));
    let mut broken = dict(&size(1));
    broken.insert(Box::from(&b"Filter"[..]), name(b"JPXDecode"));
    for (key, mask) in [
        (&b"SMask"[..], &huge),
        (b"Mask", &huge),
        (b"SMask", &broken),
    ] {
        let stream = crate::pdf::object::Stream {
            dict: mask.clone(),
            data: vec![0],
        };
        let mut image = dict(&size(1));
        image.insert(Box::from(key), Object::Stream(std::rc::Rc::new(stream)));
        let pixels = decode(&file, &image, &[10], None, [0.0; 4]).unwrap();
        assert_eq!(pixels.rgba, [10, 10, 10, 255]);
    }
}
