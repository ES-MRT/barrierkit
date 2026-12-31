use std::time::Instant;

use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};

use crate::pdf::Error;
use crate::pdf::color::ColorSpace;
use crate::pdf::file::File;
use crate::pdf::filter::{self, Codec, decode_image};
use crate::pdf::limits::{MAX_DECODED, MAX_IMAGE_PIXELS};
use crate::pdf::object::{Dict, Object};

// Samples past this side are skipped while unpacking: a thumbnail never shows them.
const MAX_UNPACKED_SIDE: u64 = 2048;

/// Straight-alpha RGBA pixels of a decoded image.
pub(crate) struct Pixels {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Pixels {
    pub fn image(&self) -> Option<Image> {
        let info = ImageInfo::new(
            (self.width as i32, self.height as i32),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            None,
        );
        images::raster_from_data(&info, Data::new_copy(&self.rgba), self.width * 4)
    }

    fn placeholder() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: vec![204, 204, 204, 255],
        }
    }
}

/// An image XObject or inline image as RGBA (§8.9); `fill` paints a stencil mask. JPEG goes to Skia, JPEG 2000 and
/// JBIG2 to hayro; an image a codec cannot read, or one past the limits, comes back as a neutral grey box.
pub(crate) fn decode(
    file: &File,
    dict: &Dict,
    data: &[u8],
    resources: Option<&Dict>,
    fill: [f32; 4],
) -> Result<Pixels, Error> {
    Ok(read(file, dict, data, resources, fill)?.unwrap_or_else(Pixels::placeholder))
}

/// `None` for an image a codec cannot read or one past the limits.
fn read(
    file: &File,
    dict: &Dict,
    data: &[u8],
    resources: Option<&Dict>,
    fill: [f32; 4],
) -> Result<Option<Pixels>, Error> {
    let number = |key: &[u8]| {
        file.get(dict, key)
            .and_then(|value| value.int())
            .and_then(|value| u64::try_from(value).ok())
    };
    let (width, height) = (
        number(b"Width").unwrap_or(0),
        number(b"Height").unwrap_or(0),
    );
    if width == 0 || height == 0 {
        return Err(Error::Damaged);
    }
    if width.saturating_mul(height) > MAX_IMAGE_PIXELS {
        return Ok(None);
    }
    let stencil = file.get(dict, b"ImageMask") == Some(Object::Bool(true));
    let (samples, codec) = match decode_image(dict, data, Some(file)) {
        Err(Error::Limit(_)) if file.in_time().is_ok() => return Ok(None),
        decoded => decoded?,
    };
    let decoded = match codec {
        Some(Codec::Jpeg) => jpeg(&samples),
        Some(Codec::Jpx) => jpx(file, dict, resources, &samples),
        Some(Codec::Jbig2) => match jbig2(file, dict, &samples) {
            Some((bits, width, height)) if stencil => {
                Some(stencil_pixels(file, dict, &bits, width, height, fill))
            }
            Some((bits, width, height)) => Some(unpack(
                file,
                &bits,
                [width, height],
                1,
                &ColorSpace::Gray,
                &decode_ranges(file, dict).unwrap_or_else(|| ColorSpace::Gray.default_decode(1)),
                None,
            )?),
            None => None,
        },
        None if stencil => Some(stencil_pixels(
            file,
            dict,
            &samples,
            width as usize,
            height as usize,
            fill,
        )),
        None => {
            let space = file
                .get(dict, b"ColorSpace")
                .and_then(|space| ColorSpace::named(file, resources, &space))
                .unwrap_or(ColorSpace::Gray);
            let bits = number(b"BitsPerComponent").unwrap_or(8) as u32;
            if ![1, 2, 4, 8, 16].contains(&bits) {
                return Err(Error::Damaged);
            }
            let decode = decode_ranges(file, dict).unwrap_or_else(|| space.default_decode(bits));
            let mask = file.get(dict, b"Mask");
            let key = mask
                .as_ref()
                .and_then(Object::array)
                .map(|items| items.iter().filter_map(Object::int).collect::<Vec<_>>());
            Some(unpack(
                file,
                &samples,
                [width as usize, height as usize],
                bits,
                &space,
                &decode,
                key.as_deref(),
            )?)
        }
    };
    let Some(mut pixels) = decoded else {
        return Ok(None);
    };
    if let Some(soft) = file
        .get(dict, b"SMask")
        .filter(|soft| soft.stream().is_some())
    {
        apply_alpha(file, &soft, &mut pixels, false);
    } else if let Some(mask) = file
        .get(dict, b"Mask")
        .filter(|mask| mask.stream().is_some())
    {
        apply_alpha(file, &mask, &mut pixels, true);
    }
    Ok(Some(pixels))
}

fn decode_ranges(file: &File, dict: &Dict) -> Option<Vec<[f32; 2]>> {
    let values = file.floats(dict, b"Decode")?;
    (values.len() >= 2).then(|| {
        values
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| [pair[0], pair[1]])
            .collect()
    })
}

fn jpeg(data: &[u8]) -> Option<Pixels> {
    let image = Image::from_encoded(Data::new_copy(data))?;
    let (width, height) = (image.width() as usize, image.height() as usize);
    if (width as u64).saturating_mul(height as u64) > MAX_IMAGE_PIXELS {
        return None;
    }
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut rgba = vec![0u8; width * height * 4];
    image
        .read_pixels(
            &info,
            &mut rgba,
            width * 4,
            (0, 0),
            skia_safe::image::CachingHint::Disallow,
        )
        .then_some(Pixels {
            width,
            height,
            rgba,
        })
}

fn late(file: &File) -> impl Fn() -> bool + Send + Sync + 'static {
    let deadline = file.deadline.get();
    move || Instant::now() > deadline
}

fn jpx(file: &File, dict: &Dict, resources: Option<&Dict>, data: &[u8]) -> Option<Pixels> {
    use hayro_jpeg2000::{CancelHandle, DecodeSettings, DecoderContext, Image};
    let side = MAX_UNPACKED_SIDE as u32;
    let settings = DecodeSettings {
        target_resolution: Some((side, side)),
        cancel: Some(CancelHandle::new(late(file))),
        ..DecodeSettings::default()
    };
    let image = Image::new(data, &settings).ok()?;
    let (width, height) = (image.width() as usize, image.height() as usize);
    if (width as u64).saturating_mul(height as u64) > MAX_IMAGE_PIXELS {
        return None;
    }
    let colors = usize::from(image.color_space().num_channels());
    let channels = colors + usize::from(image.has_alpha());
    let samples = image
        .decode(&mut DecoderContext::default())
        .ok()?
        .data_u8()
        .ok()?;
    if samples.len() != width * height * channels {
        return None;
    }
    let space = file
        .get(dict, b"ColorSpace")
        .and_then(|space| ColorSpace::named(file, resources, &space))
        .filter(|space| space.components() == colors)
        .or(match colors {
            1 => Some(ColorSpace::Gray),
            3 => Some(ColorSpace::Rgb),
            4 => Some(ColorSpace::Cmyk),
            _ => None,
        })?;
    let color: Vec<u8> = samples
        .chunks_exact(channels)
        .flat_map(|pixel| &pixel[..colors])
        .copied()
        .collect();
    let mut pixels = unpack(
        file,
        &color,
        [width, height],
        8,
        &space,
        &space.default_decode(8),
        None,
    )
    .ok()?;
    let alpha_in_data = file
        .get(dict, b"SMaskInData")
        .and_then(|value| value.int())
        .unwrap_or(0)
        != 0;
    if image.has_alpha() && alpha_in_data {
        let alpha: Vec<u8> = samples
            .chunks_exact(channels)
            .map(|pixel| pixel[colors])
            .collect();
        multiply_alpha(&mut pixels, width, height, &alpha);
    }
    Some(pixels)
}

/// The page of a JBIG2 stream as 1-bit rows with 0 as black (§7.4.7), with its width and height.
fn jbig2(file: &File, dict: &Dict, data: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    use hayro_jbig2::{CancelHandle, DecodeSettings, Globals, Page};
    let settings = DecodeSettings {
        memory_limit: Some(MAX_DECODED),
        cancel: Some(CancelHandle::new(late(file))),
        ..DecodeSettings::default()
    };
    let parameters = file.get(dict, b"DecodeParms");
    let globals = parameters
        .iter()
        .flat_map(|parameters| match parameters {
            Object::Array(items) => items.to_vec(),
            other => vec![other.clone()],
        })
        .find_map(|parameter| file.get(parameter.dict()?, b"JBIG2Globals"))
        .and_then(|globals| {
            let stream = globals.stream()?;
            let data = filter::decode(&stream.dict, &stream.data, Some(file)).ok()?;
            Globals::new(&data, &settings).ok()
        });
    let page = Page::new_embedded(data, globals.as_ref(), &settings).ok()?;
    if u64::from(page.width()).saturating_mul(u64::from(page.height())) > MAX_IMAGE_PIXELS {
        return None;
    }
    let bitmap = page.decode().ok()?;
    let (width, height) = (bitmap.width() as usize, bitmap.height() as usize);
    let row_bytes = width.div_ceil(8);
    let bits = bitmap
        .rows()
        .flat_map(|row| {
            row.iter()
                .flat_map(|word| (!word).to_be_bytes())
                .take(row_bytes)
        })
        .collect();
    Some((bits, width, height))
}

fn step(width: usize, height: usize) -> usize {
    (width.max(height) as u64)
        .div_ceil(MAX_UNPACKED_SIDE)
        .max(1) as usize
}

fn sample(row: &[u8], index: usize, bits: u32) -> u32 {
    match bits {
        8 => u32::from(row.get(index).copied().unwrap_or(0)),
        16 => {
            u32::from(row.get(index * 2).copied().unwrap_or(0)) << 8
                | u32::from(row.get(index * 2 + 1).copied().unwrap_or(0))
        }
        _ => {
            let bit = index * bits as usize;
            let byte = u32::from(row.get(bit / 8).copied().unwrap_or(0));
            (byte >> (8 - bits as usize - bit % 8)) & ((1 << bits) - 1)
        }
    }
}

fn unpack(
    file: &File,
    samples: &[u8],
    [width, height]: [usize; 2],
    bits: u32,
    space: &ColorSpace,
    decode: &[[f32; 2]],
    key: Option<&[i64]>,
) -> Result<Pixels, Error> {
    let components = space.components();
    let row_bytes = (width * components * bits as usize).div_ceil(8);
    let stride = step(width, height);
    let (out_width, out_height) = (width.div_ceil(stride), height.div_ceil(stride));
    let max = ((1u64 << bits) - 1) as f32;
    // Gray and RGB convert faster than a map finds them.
    let direct = matches!(space, ColorSpace::Gray | ColorSpace::Rgb);
    let mut cache: std::collections::HashMap<Vec<u32>, [u8; 3]> = std::collections::HashMap::new();
    let mut rgba = Vec::with_capacity(out_width * out_height * 4);
    let mut raw = vec![0u32; components];
    let mut values = vec![0f32; components];
    let mut convert = |raw: &[u32]| {
        for component in 0..components {
            let [low, high] = decode.get(component).copied().unwrap_or([0.0, 1.0]);
            values[component] = low + raw[component] as f32 * (high - low) / max.max(1.0);
        }
        space
            .rgb(&values)
            .map(|channel| (channel * 255.0).round() as u8)
    };
    for y in (0..height).step_by(stride) {
        file.in_time()?;
        let row = samples.get(y * row_bytes..).unwrap_or_default();
        for x in (0..width).step_by(stride) {
            for (component, slot) in raw.iter_mut().enumerate() {
                *slot = sample(row, x * components + component, bits);
            }
            let keyed = key.is_some_and(|key| {
                raw.iter().enumerate().all(|(component, value)| {
                    let (low, high) = (
                        key.get(component * 2).copied().unwrap_or(-1),
                        key.get(component * 2 + 1).copied().unwrap_or(-1),
                    );
                    (low..=high).contains(&i64::from(*value))
                })
            });
            let rgb = if direct {
                convert(&raw)
            } else if let Some(rgb) = cache.get(&raw) {
                *rgb
            } else {
                // One colour of a tint function can take 40 million steps.
                file.in_time()?;
                let rgb = convert(&raw);
                if cache.len() < 4096 {
                    cache.insert(raw.clone(), rgb);
                }
                rgb
            };
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], if keyed { 0 } else { 255 }]);
        }
    }
    Ok(Pixels {
        width: out_width,
        height: out_height,
        rgba,
    })
}

fn stencil_pixels(
    file: &File,
    dict: &Dict,
    samples: &[u8],
    width: usize,
    height: usize,
    fill: [f32; 4],
) -> Pixels {
    let inverted = decode_ranges(file, dict)
        .is_some_and(|decode| decode.first().is_some_and(|[low, _]| *low > 0.5));
    let row_bytes = width.div_ceil(8);
    let stride = step(width, height);
    let color = fill.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut rgba = Vec::new();
    for y in (0..height).step_by(stride) {
        let row = samples.get(y * row_bytes..).unwrap_or_default();
        for x in (0..width).step_by(stride) {
            let painted = (sample(row, x, 1) == 0) != inverted;
            rgba.extend_from_slice(&[
                color[0],
                color[1],
                color[2],
                if painted { color[3] } else { 0 },
            ]);
        }
    }
    Pixels {
        width: width.div_ceil(stride),
        height: height.div_ceil(stride),
        rgba,
    }
}

/// Multiplies `pixels`' alpha by a soft mask's gray, or by a stencil `/Mask` (whose 1 samples hide), scaled to fit.
fn apply_alpha(file: &File, mask: &Object, pixels: &mut Pixels, stencil: bool) {
    let Some(stream) = mask.stream() else {
        return;
    };
    // A mask that names itself as its own mask would decode forever.
    let mut dict = stream.dict.clone();
    dict.remove(&b"Mask"[..]);
    dict.remove(&b"SMask"[..]);
    let alpha = if stencil {
        let white = [1.0; 4];
        dict.insert(Box::from(&b"ImageMask"[..]), Object::Bool(true));
        read(file, &dict, &stream.data, None, white)
            .ok()
            .flatten()
            .map(|pixels| {
                let inverted = pixels
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| 255 - pixel[3])
                    .collect::<Vec<_>>();
                (pixels.width, pixels.height, inverted)
            })
    } else {
        dict.insert(
            Box::from(&b"ColorSpace"[..]),
            Object::Name(std::rc::Rc::from(&b"DeviceGray"[..])),
        );
        read(file, &dict, &stream.data, None, [0.0; 4])
            .ok()
            .flatten()
            .map(|gray| {
                (
                    gray.width,
                    gray.height,
                    gray.rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|pixel| pixel[0])
                        .collect::<Vec<_>>(),
                )
            })
    };
    let Some((mask_width, mask_height, alpha)) = alpha else {
        return;
    };
    multiply_alpha(pixels, mask_width, mask_height, &alpha);
}

fn multiply_alpha(pixels: &mut Pixels, mask_width: usize, mask_height: usize, alpha: &[u8]) {
    for y in 0..pixels.height {
        let mask_y = y * mask_height / pixels.height.max(1);
        for x in 0..pixels.width {
            let mask_x = x * mask_width / pixels.width.max(1);
            let value = alpha
                .get(mask_y * mask_width + mask_x)
                .copied()
                .unwrap_or(255);
            let at = (y * pixels.width + x) * 4 + 3;
            pixels.rgba[at] = (u16::from(pixels.rgba[at]) * u16::from(value) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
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
}
