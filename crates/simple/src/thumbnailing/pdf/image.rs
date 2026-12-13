use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};

use crate::thumbnailing::Error;
use crate::thumbnailing::pdf::color::ColorSpace;
use crate::thumbnailing::pdf::file::File;
use crate::thumbnailing::pdf::filter::{Codec, decode_image};
use crate::thumbnailing::pdf::limits::MAX_IMAGE_PIXELS;
use crate::thumbnailing::pdf::object::{Dict, Object};

// Samples past this side are skipped while unpacking: a thumbnail never shows them.
const MAX_UNPACKED_SIDE: u64 = 2048;
const PLACEHOLDER: &[u8] = &[204, 204, 204, 255];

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
            rgba: PLACEHOLDER.to_vec(),
        }
    }
}

/// An image XObject or inline image as RGBA (§8.9); `fill` paints a stencil mask. JPEG goes to Skia; JPEG 2000 and
/// JBIG2 images come back as a neutral grey box.
pub(crate) fn decode(
    file: &File,
    dict: &Dict,
    data: &[u8],
    resources: Option<&Dict>,
    fill: [f32; 4],
) -> Result<Pixels, Error> {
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
        return Err(Error::Limit("image size"));
    }
    let stencil = file.get(dict, b"ImageMask") == Some(Object::Bool(true));
    let (samples, codec) = decode_image(dict, data, Some(file))?;
    let mut pixels = match codec {
        Some(Codec::Jpeg) => jpeg(&samples).unwrap_or_else(Pixels::placeholder),
        Some(Codec::Unsupported) => Pixels::placeholder(),
        None if stencil => {
            stencil_pixels(file, dict, &samples, width as usize, height as usize, fill)
        }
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
            unpack(
                &samples,
                width as usize,
                height as usize,
                bits,
                &space,
                &decode,
                key.as_deref(),
            )
        }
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
    Ok(pixels)
}

fn decode_ranges(file: &File, dict: &Dict) -> Option<Vec<[f32; 2]>> {
    let values: Vec<f32> = file
        .get(dict, b"Decode")?
        .array()?
        .iter()
        .filter_map(|value| file.resolve(value).float())
        .collect();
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
    samples: &[u8],
    width: usize,
    height: usize,
    bits: u32,
    space: &ColorSpace,
    decode: &[[f32; 2]],
    key: Option<&[i64]>,
) -> Pixels {
    let components = space.components();
    let row_bytes = (width * components * bits as usize).div_ceil(8);
    let stride = step(width, height);
    let (out_width, out_height) = (width.div_ceil(stride), height.div_ceil(stride));
    let max = ((1u64 << bits) - 1) as f32;
    let mut cache: std::collections::HashMap<Vec<u32>, [u8; 3]> = std::collections::HashMap::new();
    let mut rgba = Vec::with_capacity(out_width * out_height * 4);
    let mut raw = vec![0u32; components];
    let mut values = vec![0f32; components];
    for y in (0..height).step_by(stride) {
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
            let rgb = if let Some(rgb) = cache.get(&raw) {
                *rgb
            } else {
                for component in 0..components {
                    let [low, high] = decode.get(component).copied().unwrap_or([0.0, 1.0]);
                    values[component] = low + raw[component] as f32 * (high - low) / max.max(1.0);
                }
                let rgb = space
                    .rgb(&values)
                    .map(|channel| (channel * 255.0).round() as u8);
                if cache.len() < 4096 {
                    cache.insert(raw.clone(), rgb);
                }
                rgb
            };
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], if keyed { 0 } else { 255 }]);
        }
    }
    Pixels {
        width: out_width,
        height: out_height,
        rgba,
    }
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
    let dict = &stream.dict;
    let alpha = if stencil {
        let white = [1.0; 4];
        let mut dict = dict.clone();
        dict.insert(Box::from(&b"ImageMask"[..]), Object::Bool(true));
        decode(file, &dict, &stream.data, None, white)
            .ok()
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
        let mut dict = dict.clone();
        dict.insert(
            Box::from(&b"ColorSpace"[..]),
            Object::Name(std::rc::Rc::from(&b"DeviceGray"[..])),
        );
        dict.remove(&b"SMask"[..]);
        decode(file, &dict, &stream.data, None, [0.0; 4])
            .ok()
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
    if pixels.width * pixels.height == 1 && pixels.rgba == PLACEHOLDER {
        return;
    }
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
        let gray = unpack(&[0, 255], 2, 1, 8, &ColorSpace::Gray, &[[0.0, 1.0]], None);
        assert_eq!(gray.rgba, [0, 0, 0, 255, 255, 255, 255, 255]);
        let space = ColorSpace::Indexed {
            base: std::rc::Rc::new(ColorSpace::Rgb),
            high: 1,
            lookup: vec![255, 0, 0, 0, 0, 255],
        };
        let decode = space.default_decode(8);
        let indexed = unpack(&[1, 0], 2, 1, 8, &space, &decode, None);
        assert_eq!(indexed.rgba, [0, 0, 255, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn huge_images_unpack_subsampled() {
        let samples = vec![128u8; 4096 * 2];
        let pixels = unpack(&samples, 4096, 2, 8, &ColorSpace::Gray, &[[0.0, 1.0]], None);
        assert_eq!(pixels.width, 2048);
        assert_eq!(pixels.rgba.len(), pixels.width * pixels.height * 4);
    }

    #[test]
    fn a_color_key_mask_clears_matching_samples() {
        let pixels = unpack(
            &[10, 200],
            2,
            1,
            8,
            &ColorSpace::Gray,
            &[[0.0, 1.0]],
            Some(&[0, 20]),
        );
        assert_eq!(pixels.rgba[3], 0);
        assert_eq!(pixels.rgba[7], 255);
    }
}
