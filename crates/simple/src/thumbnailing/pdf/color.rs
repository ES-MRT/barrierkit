use std::rc::Rc;

use crate::thumbnailing::pdf::file::File;
use crate::thumbnailing::pdf::filter::decode;
use crate::thumbnailing::pdf::function::Function;
use crate::thumbnailing::pdf::limits::MAX_NESTING;
use crate::thumbnailing::pdf::object::{Dict, Object};

/// A colour space reduced to what a preview needs: every colour becomes sRGB (§8.6).
#[derive(Debug)]
pub(crate) enum ColorSpace {
    Gray,
    Rgb,
    Cmyk,
    Lab {
        range: [f32; 4],
    },
    Indexed {
        base: Rc<ColorSpace>,
        high: usize,
        lookup: Vec<u8>,
    },
    Separation {
        inputs: usize,
        alternate: Rc<ColorSpace>,
        tint: Option<Function>,
    },
    Pattern(Option<Rc<ColorSpace>>),
}

impl ColorSpace {
    pub fn components(&self) -> usize {
        match self {
            Self::Gray | Self::Indexed { .. } | Self::Pattern(_) => 1,
            Self::Rgb | Self::Lab { .. } => 3,
            Self::Cmyk => 4,
            Self::Separation { inputs, .. } => *inputs,
        }
    }

    pub fn initial(&self) -> Vec<f32> {
        match self {
            Self::Cmyk => vec![0.0, 0.0, 0.0, 1.0],
            Self::Separation { inputs, .. } => vec![1.0; *inputs],
            Self::Lab { .. } => vec![0.0, 0.0, 0.0],
            _ => vec![0.0; self.components()],
        }
    }

    /// The decode range of an image sample with `bits` bits per component (§8.9.5.2, table 90).
    pub fn default_decode(&self, bits: u32) -> Vec<[f32; 2]> {
        match self {
            Self::Indexed { .. } => vec![[0.0, ((1u32 << bits.min(16)) - 1) as f32]],
            Self::Lab { range, .. } => {
                vec![[0.0, 100.0], [range[0], range[1]], [range[2], range[3]]]
            }
            _ => vec![[0.0, 1.0]; self.components()],
        }
    }

    pub fn rgb(&self, values: &[f32]) -> [f32; 3] {
        let get = |index: usize| values.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        match self {
            Self::Gray | Self::Pattern(None) => [get(0); 3],
            Self::Rgb => [get(0), get(1), get(2)],
            Self::Cmyk => {
                let k = get(3);
                [
                    (1.0 - get(0)) * (1.0 - k),
                    (1.0 - get(1)) * (1.0 - k),
                    (1.0 - get(2)) * (1.0 - k),
                ]
            }
            Self::Lab { .. } => lab(values),
            Self::Indexed { base, high, lookup } => {
                let index = values
                    .first()
                    .copied()
                    .unwrap_or(0.0)
                    .round()
                    .clamp(0.0, *high as f32) as usize;
                let count = base.components();
                let entry: Vec<f32> = (0..count)
                    .map(|component| {
                        f32::from(lookup.get(index * count + component).copied().unwrap_or(0))
                            / 255.0
                    })
                    .collect();
                match base.as_ref() {
                    Self::Lab { range, .. } => {
                        let scaled = [
                            entry[0] * 100.0,
                            range[0] + entry[1] * (range[1] - range[0]),
                            range[2] + entry[2] * (range[3] - range[2]),
                        ];
                        base.rgb(&scaled)
                    }
                    _ => base.rgb(&entry),
                }
            }
            Self::Separation {
                alternate, tint, ..
            } => match tint {
                Some(tint) => alternate.rgb(&tint.eval(values)),
                None => [1.0 - get(0); 3],
            },
            Self::Pattern(Some(under)) => under.rgb(values),
        }
    }

    pub fn parse(file: &File, object: &Object, depth: usize) -> Option<Self> {
        if depth > MAX_NESTING {
            return None;
        }
        let object = file.resolve(object);
        if let Some(name) = object.name() {
            return device(name);
        }
        let items = object.array()?;
        let family = file.resolve(items.first()?);
        let argument = |index: usize| items.get(index).map(|item| file.resolve(item));
        match family.name()? {
            b"ICCBased" => {
                let stream = argument(1)?;
                let dict = stream.dict()?;
                let alternate = file
                    .get(dict, b"Alternate")
                    .and_then(|alternate| Self::parse(file, &alternate, depth + 1));
                alternate.or_else(
                    || match file.get(dict, b"N").and_then(|count| count.int()) {
                        Some(1) => Some(Self::Gray),
                        Some(4) => Some(Self::Cmyk),
                        _ => Some(Self::Rgb),
                    },
                )
            }
            b"CalRGB" => Some(Self::Rgb),
            b"CalGray" => Some(Self::Gray),
            b"CalCMYK" => Some(Self::Cmyk),
            b"Lab" => {
                let dict = argument(1)?;
                let numbers = |key: &[u8]| -> Option<Vec<f32>> {
                    Some(
                        file.get(dict.dict()?, key)?
                            .array()?
                            .iter()
                            .filter_map(|value| file.resolve(value).float())
                            .collect(),
                    )
                };
                let range = numbers(b"Range")
                    .and_then(|range| <[f32; 4]>::try_from(range).ok())
                    .unwrap_or([-100.0, 100.0, -100.0, 100.0]);
                Some(Self::Lab { range })
            }
            b"Indexed" | b"I" => {
                let base = Rc::new(Self::parse(file, &argument(1)?, depth + 1)?);
                let high = argument(2)?.int()?.clamp(0, 255) as usize;
                let lookup = match argument(3)? {
                    Object::String(bytes) => bytes.to_vec(),
                    Object::Stream(stream) => {
                        decode(&stream.dict, &stream.data, Some(file)).ok()?
                    }
                    _ => return None,
                };
                Some(Self::Indexed { base, high, lookup })
            }
            b"Separation" | b"DeviceN" => {
                let inputs = match family.name()? {
                    b"Separation" => 1,
                    _ => argument(1)?.array()?.len().max(1),
                };
                let alternate =
                    Rc::new(Self::parse(file, &argument(2)?, depth + 1).unwrap_or(Self::Gray));
                let tint = argument(3).and_then(|tint| Function::parse(file, &tint, depth + 1));
                Some(Self::Separation {
                    inputs,
                    alternate,
                    tint,
                })
            }
            b"Pattern" => Some(Self::Pattern(
                argument(1)
                    .and_then(|under| Self::parse(file, &under, depth + 1))
                    .map(Rc::new),
            )),
            name => device(name),
        }
    }

    /// The colour space a content stream names: a device family or an entry of the resources' `/ColorSpace`.
    pub fn named(file: &File, resources: Option<&Dict>, object: &Object) -> Option<Self> {
        if let Some(name) = object.name() {
            if let Some(space) = device(name) {
                return Some(space);
            }
            if name == b"Pattern" {
                return Some(Self::Pattern(None));
            }
            let spaces = file.get(resources?, b"ColorSpace")?;
            let entry = file.get(spaces.dict()?, name)?;
            return Self::parse(file, &entry, 0);
        }
        Self::parse(file, object, 0)
    }
}

fn device(name: &[u8]) -> Option<ColorSpace> {
    match name {
        b"DeviceGray" | b"G" | b"CalGray" => Some(ColorSpace::Gray),
        b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(ColorSpace::Rgb),
        b"DeviceCMYK" | b"CMYK" => Some(ColorSpace::Cmyk),
        _ => None,
    }
}

fn lab(values: &[f32]) -> [f32; 3] {
    let get = |index: usize| values.get(index).copied().unwrap_or(0.0);
    let (l, a, b) = (get(0), get(1), get(2));
    let m = (l + 16.0) / 116.0;
    let g = |x: f32| {
        if x >= 6.0 / 29.0 {
            x * x * x
        } else {
            108.0 / 841.0 * (x - 4.0 / 29.0)
        }
    };
    // Read as D65 XYZ whatever the space's white point: a preview needs no chromatic adaptation.
    let (x, y, z) = (g(m + a / 500.0) * 0.9505, g(m), g(m - b / 200.0) * 1.089);
    let linear = [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ];
    linear.map(|channel| {
        let channel = channel.clamp(0.0, 1.0);
        if channel <= 0.003_130_8 {
            12.92 * channel
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmyk_black_and_white_map_to_rgb() {
        assert_eq!(ColorSpace::Cmyk.rgb(&[0.0, 0.0, 0.0, 1.0]), [0.0; 3]);
        assert_eq!(ColorSpace::Cmyk.rgb(&[0.0; 4]), [1.0; 3]);
    }

    #[test]
    fn indexed_looks_up_its_palette() {
        let space = ColorSpace::Indexed {
            base: Rc::new(ColorSpace::Rgb),
            high: 1,
            lookup: vec![0, 0, 0, 255, 0, 0],
        };
        assert_eq!(space.rgb(&[1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(space.rgb(&[9.0]), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn lab_white_is_white() {
        let white = lab(&[100.0, 0.0, 0.0]);
        assert!(white.iter().all(|channel| *channel > 0.99));
    }
}
