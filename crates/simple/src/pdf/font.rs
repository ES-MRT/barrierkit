use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use skia_safe::{
    Data, Font as Face, FontHinting, FontMgr, FontStyle, Matrix, Path, Typeface, font_style,
};

use crate::pdf::cmap::CMap;
use crate::pdf::encoding::{self, SYMBOL, unicode};
use crate::pdf::file::File;
use crate::pdf::filter::decode;
use crate::pdf::fontfile::{self, Cff, Cmaps, Type1};
use crate::pdf::limits::MAX_CID_WIDTHS;
use crate::pdf::metrics::{Family, Standard, standard};
use crate::pdf::object::{Dict, Object};

const FACE_SIZE: f32 = 1000.0;
const SERIF: [&str; 7] = [
    "Times New Roman",
    "Liberation Serif",
    "Nimbus Roman",
    "Noto Serif",
    "DejaVu Serif",
    "Times",
    "serif",
];
const SANS: [&str; 9] = [
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "Nimbus Sans",
    "Noto Sans",
    "DejaVu Sans",
    "Adwaita Sans",
    "Inter",
    "sans-serif",
];
const MONO: [&str; 8] = [
    "Courier New",
    "Liberation Mono",
    "Nimbus Mono PS",
    "Noto Sans Mono",
    "DejaVu Sans Mono",
    "Adwaita Mono",
    "Courier",
    "monospace",
];
const SYMBOLS: [&str; 5] = [
    "Standard Symbols PS",
    "Symbol",
    "Noto Sans Symbols",
    "DejaVu Sans",
    "sans-serif",
];

thread_local! {
    static MANAGER: FontMgr = FontMgr::new();
}

/// The system's monospace face, as the standard 14's Courier finds it; a text page's thumbnail draws in it.
pub(crate) fn monospace() -> Option<Typeface> {
    MANAGER.with(|manager| {
        MONO.iter()
            .find_map(|name| manager.match_family_style(name, FontStyle::normal()))
            .or_else(|| manager.legacy_make_typeface(None::<&str>, FontStyle::normal()))
    })
}

/// One glyph of a string shown in a font: its code, the glyph that draws it and its advance in text space.
pub(crate) struct Glyph {
    pub code: u32,
    pub glyph: u16,
    pub width: f32,
    pub single_space: bool,
}

pub(crate) struct Type3 {
    pub procs: Dict,
    pub matrix: Matrix,
    pub resources: Object,
    pub names: Vec<Option<Rc<[u8]>>>,
}

enum Codes {
    Simple {
        glyphs: Vec<u16>,
        widths: Vec<f32>,
    },
    Cid {
        cmap: CMap,
        to_glyph: ToGlyph,
        widths: HashMap<u32, f32>,
        default_width: f32,
    },
}

enum ToGlyph {
    Identity,
    Map(Vec<u16>),
    Charset(HashMap<u32, u16>),
    Unicode(HashMap<u32, u16>),
}

/// A PDF font ready to draw: how its strings split into glyphs and the outlines of those glyphs (§9).
pub(crate) struct Font {
    pub type3: Option<Type3>,
    pub vertical: bool,
    face: Option<Face>,
    codes: Codes,
    paths: RefCell<HashMap<u16, Option<Path>>>,
}

impl Font {
    pub fn glyphs(&self, bytes: &[u8]) -> impl Iterator<Item = Glyph> {
        let mut rest = bytes;
        std::iter::from_fn(move || {
            let length = match &self.codes {
                Codes::Simple { .. } => 1,
                Codes::Cid { cmap, .. } => cmap.code_length(rest),
            };
            let (bytes, left) = rest.split_at(length.min(rest.len()));
            let first = *bytes.first()?;
            rest = left;
            let code = bytes
                .iter()
                .fold(0u32, |code, byte| code << 8 | u32::from(*byte));
            let (glyph, width) = match &self.codes {
                Codes::Simple { glyphs, widths } => {
                    (glyphs[usize::from(first)], widths[usize::from(first)])
                }
                Codes::Cid {
                    cmap,
                    to_glyph,
                    widths,
                    default_width,
                } => {
                    let cid = cmap.cid(code);
                    let glyph = match to_glyph {
                        ToGlyph::Identity => u16::try_from(cid).unwrap_or(0),
                        ToGlyph::Map(map) => map.get(cid as usize).copied().unwrap_or(0),
                        ToGlyph::Charset(map) => map.get(&cid).copied().unwrap_or(0),
                        ToGlyph::Unicode(map) => map.get(&code).copied().unwrap_or(0),
                    };
                    (glyph, widths.get(&cid).copied().unwrap_or(*default_width))
                }
            };
            Some(Glyph {
                code,
                glyph,
                width,
                single_space: bytes == b" ",
            })
        })
    }

    /// The outline of `glyph` in text space: an em of 1, y up.
    pub fn path(&self, glyph: u16) -> Option<Path> {
        if let Some(path) = self.paths.borrow().get(&glyph) {
            return path.clone();
        }
        let path = self
            .face
            .as_ref()
            .and_then(|face| face.get_path(glyph))
            .map(|path| path.with_transform(&Matrix::scale((1.0 / FACE_SIZE, -1.0 / FACE_SIZE))));
        self.paths.borrow_mut().insert(glyph, path.clone());
        path
    }

    pub fn load(file: &File, object: &Object) -> Option<Self> {
        let dict = object.dict()?;
        match file.get(dict, b"Subtype")?.name()? {
            b"Type0" => composite(file, dict),
            b"Type3" => type3(file, dict),
            _ => simple(file, dict),
        }
    }
}

enum Program {
    TrueType { cmaps: Cmaps, cff: Option<Cff> },
    Cff(Cff),
    Type1(Type1),
    None,
}

struct Embedded {
    face: Option<Face>,
    program: Program,
    bare_cff: bool,
}

fn face_from(typeface: Typeface) -> Face {
    let mut face = Face::from_typeface(typeface, FACE_SIZE);
    face.set_hinting(FontHinting::None);
    face.set_linear_metrics(true);
    face.set_subpixel(true);
    face
}

fn embedded(file: &File, descriptor: Option<&Dict>) -> Embedded {
    let none = Embedded {
        face: None,
        program: Program::None,
        bare_cff: false,
    };
    let Some(descriptor) = descriptor else {
        return none;
    };
    let found = [&b"FontFile2"[..], b"FontFile3", b"FontFile"]
        .into_iter()
        .find_map(|key| Some((key, file.get(descriptor, key)?)));
    let Some((key, stream)) = found else {
        return none;
    };
    let Some(stream) = stream.stream() else {
        return none;
    };
    let Ok(data) = decode(&stream.dict, &stream.data, Some(file)) else {
        return none;
    };
    let subtype = file.get(&stream.dict, b"Subtype");
    let sfnt =
        data.starts_with(&[0, 1, 0, 0]) || data.starts_with(b"OTTO") || data.starts_with(b"true");
    let program = if sfnt {
        Program::TrueType {
            cmaps: fontfile::cmaps(&data),
            cff: fontfile::table(&data, b"CFF ").and_then(fontfile::cff),
        }
    } else if key == b"FontFile3" {
        fontfile::cff(&data).map_or(Program::None, Program::Cff)
    } else if key == b"FontFile" {
        let clear = file
            .get(&stream.dict, b"Length1")
            .and_then(|length| length.int())
            .unwrap_or(0);
        Program::Type1(fontfile::type1(&data, usize::try_from(clear).unwrap_or(0)))
    } else {
        Program::None
    };
    let bare_cff =
        key == b"FontFile3" && !sfnt && subtype.is_none_or(|subtype| !subtype.is_name(b"OpenType"));
    let typeface = MANAGER.with(|manager| manager.new_from_data(Data::new_copy(&data), None));
    Embedded {
        face: typeface.map(face_from),
        program,
        bare_cff,
    }
}

fn family_name(base_font: &[u8]) -> String {
    let name = String::from_utf8_lossy(base_font);
    let name = name.split_once('+').map_or(&*name, |(_, rest)| rest);
    let name = name.split([',', '-']).next().unwrap_or_default();
    name.trim_end_matches("PSMT")
        .trim_end_matches("MT")
        .trim_end_matches("PS")
        .to_string()
}

fn system_face(base_font: &[u8], descriptor: Option<&Dict>, file: &File) -> Option<Face> {
    let flags = descriptor
        .and_then(|descriptor| file.get(descriptor, b"Flags"))
        .and_then(|flags| flags.int())
        .unwrap_or(0);
    let weight = descriptor
        .and_then(|descriptor| file.get(descriptor, b"FontWeight"))
        .and_then(|weight| weight.int());
    let lower = String::from_utf8_lossy(base_font).to_ascii_lowercase();
    let known = standard(base_font);
    let bold = known.is_some_and(|known| known.bold)
        || weight.is_some_and(|weight| weight >= 600)
        || flags & (1 << 18) != 0
        || lower.contains("bold")
        || lower.contains("black")
        || lower.contains("heavy");
    let italic = known.is_some_and(|known| known.italic)
        || flags & 64 != 0
        || lower.contains("italic")
        || lower.contains("oblique");
    let family = known.map(|known| known.family).unwrap_or(
        if flags & 1 != 0 || lower.contains("mono") || lower.contains("courier") {
            Family::Mono
        } else if flags & 2 != 0
            || lower.contains("serif") && !lower.contains("sans")
            || lower.contains("roman")
            || lower.contains("georgia")
            || lower.contains("garamond")
            || lower.contains("cambria")
        {
            Family::Serif
        } else {
            Family::Sans
        },
    );
    let style = FontStyle::new(
        if bold {
            font_style::Weight::BOLD
        } else {
            font_style::Weight::NORMAL
        },
        font_style::Width::NORMAL,
        if italic {
            font_style::Slant::Italic
        } else {
            font_style::Slant::Upright
        },
    );
    let generic: &[&str] = match family {
        Family::Serif => &SERIF,
        Family::Mono => &MONO,
        Family::Symbol | Family::Dingbats => &SYMBOLS,
        Family::Sans => &SANS,
    };
    let own = family_name(base_font);
    MANAGER.with(|manager| {
        if family == Family::Symbol
            && let Some(greek) =
                manager.match_family_style_character("", style, &[], '\u{3b1}' as i32)
        {
            return Some(face_from(greek));
        }
        std::iter::once(own.as_str())
            .chain(generic.iter().copied())
            .filter(|name| !name.is_empty())
            .find_map(|name| manager.match_family_style(name, style))
            .or_else(|| manager.legacy_make_typeface(None::<&str>, style))
            .map(face_from)
    })
}

fn simple(file: &File, dict: &Dict) -> Option<Font> {
    let base_font = file
        .get(dict, b"BaseFont")
        .and_then(|name| name.name().map(<[u8]>::to_vec))
        .unwrap_or_default();
    let descriptor = file.get(dict, b"FontDescriptor");
    let descriptor = descriptor.as_ref().and_then(Object::dict);
    let known = standard(&base_font);
    let flags = descriptor
        .and_then(|descriptor| file.get(descriptor, b"Flags"))
        .and_then(|flags| flags.int())
        .unwrap_or(0);
    let symbolic = flags & 4 != 0;
    let program = embedded(file, descriptor);
    let (names, explicit) = simple_names(file, dict, &program.program, known, symbolic);
    let system = program.face.is_none();
    let face = program
        .face
        .or_else(|| system_face(&base_font, descriptor, file));
    let glyphs: Vec<u16> = (0..=255u8)
        .map(|code| {
            let name = names[usize::from(code)].as_deref();
            let from_program = choose_glyph(&program.program, code, name, explicit);
            from_program.filter(|glyph| *glyph != 0).unwrap_or_else(|| {
                let unicode = name
                    .and_then(|name| unicode(name.as_bytes()))
                    .map_or(u32::from(code), u32::from);
                face.as_ref()
                    .map_or(0, |face| char_glyph(face, unicode, symbolic && system))
            })
        })
        .collect();
    let first = file
        .get(dict, b"FirstChar")
        .and_then(|first| first.int())
        .unwrap_or(0);
    let declared = file.floats(dict, b"Widths").unwrap_or_default();
    let missing = descriptor
        .and_then(|descriptor| file.get(descriptor, b"MissingWidth"))
        .and_then(|width| width.float());
    let widths: Vec<f32> = (0..256usize)
        .map(|code| {
            let declared = i64::try_from(code)
                .ok()
                .and_then(|code| code.checked_sub(first))
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| declared.get(index).copied());
            let standard_width =
                known.and_then(|known| known.width(names[code].as_deref(), code as u8));
            let own = face.as_ref().map(|face| {
                let mut width = [0.0];
                face.get_widths(&[glyphs[code]], &mut width);
                width[0]
            });
            declared.or(standard_width).or(missing).or(own)
        })
        .map(|width| width.unwrap_or(0.0) / 1000.0)
        .collect();
    Some(Font {
        type3: None,
        vertical: false,
        face,
        codes: Codes::Simple { glyphs, widths },
        paths: RefCell::default(),
    })
}

fn char_glyph(face: &Face, unicode: u32, symbolic: bool) -> u16 {
    let lookup = |value: u32| face.unichar_to_glyph(value as i32);
    let glyph = lookup(unicode);
    if glyph == 0 && symbolic && unicode < 256 {
        lookup(0xF000 + unicode)
    } else {
        glyph
    }
}

/// The glyph name of each code and whether the PDF named them itself (an `/Encoding` or its `/Differences`).
fn simple_names(
    file: &File,
    dict: &Dict,
    program: &Program,
    known: Option<Standard>,
    symbolic: bool,
) -> (Vec<Option<String>>, bool) {
    let encoding = file.get(dict, b"Encoding");
    let base = encoding
        .as_ref()
        .and_then(|encoding| encoding::base(file, encoding));
    let builtin: Option<Vec<Option<String>>> = match program {
        Program::Type1(font) if !font.encoding.is_empty() => Some(
            (0..=255u8)
                .map(|code| font.encoding.get(&code).cloned())
                .collect(),
        ),
        _ => None,
    };
    let explicit = base.is_some()
        || encoding
            .as_ref()
            .is_some_and(|encoding| encoding.dict().is_some());
    let mut names = match (base, builtin, known.map(|known| known.family)) {
        (Some(table), _, _) => encoding::names(table),
        (None, Some(builtin), _) => builtin,
        (None, None, Some(Family::Symbol)) => encoding::names(&SYMBOL),
        (None, None, Some(Family::Dingbats)) => vec![None; 256],
        (None, None, _) if symbolic && !matches!(program, Program::None) => vec![None; 256],
        _ => encoding::names(&encoding::STANDARD),
    };
    if let Some(encoding) = &encoding {
        encoding::apply_differences(file, encoding, &mut names);
    }
    (names, explicit)
}

fn choose_glyph(program: &Program, code: u8, name: Option<&str>, explicit: bool) -> Option<u16> {
    match program {
        Program::Type1(font) => font.names.get(name?).copied(),
        Program::Cff(font) => {
            let by_name = name.and_then(|name| font.names.get(name).copied());
            let by_code = font.encoding.get(&code).copied();
            if explicit {
                by_name.or(by_code)
            } else {
                by_code.or(by_name)
            }
        }
        Program::TrueType { cmaps, cff } => {
            let unicode = name
                .and_then(|name| unicode(name.as_bytes()))
                .map(u32::from);
            let lookup = |map: &Option<HashMap<u32, u16>>, key: u32| {
                map.as_ref()
                    .and_then(|map| map.get(&key).copied())
                    .filter(|glyph| *glyph != 0)
            };
            let mac_code = name
                .and_then(|name| encoding::MAC_ROMAN.iter().position(|mac| *mac == name))
                .map(|code| code as u32);
            unicode
                .and_then(|unicode| lookup(&cmaps.unicode, unicode))
                .or_else(|| {
                    [0, 0xF000, 0xF100, 0xF200]
                        .into_iter()
                        .find_map(|base| lookup(&cmaps.symbol, base + u32::from(code)))
                })
                .or_else(|| lookup(&cmaps.mac, mac_code.unwrap_or(u32::from(code))))
                .or_else(|| lookup(&cmaps.unicode, u32::from(code)))
                .or_else(|| cff.as_ref().and_then(|cff| cff.names.get(name?).copied()))
                .or_else(|| {
                    (cmaps.unicode.is_none() && cmaps.symbol.is_none() && cmaps.mac.is_none())
                        .then_some(u16::from(code))
                })
        }
        Program::None => None,
    }
}

fn composite(file: &File, dict: &Dict) -> Option<Font> {
    let descendant = file.get(dict, b"DescendantFonts")?;
    let descendant = file.resolve(descendant.array()?.first()?);
    let cid_font = descendant.dict()?;
    let descriptor = file.get(cid_font, b"FontDescriptor");
    let descriptor = descriptor.as_ref().and_then(Object::dict);
    let encoding = file.get(dict, b"Encoding");
    let (cmap, vertical) = match &encoding {
        Some(Object::Stream(stream)) => {
            let data = decode(&stream.dict, &stream.data, Some(file)).unwrap_or_default();
            let vertical = file.get(&stream.dict, b"WMode").and_then(|mode| mode.int()) == Some(1);
            (CMap::parse(&data), vertical)
        }
        Some(Object::Name(name)) => (CMap::identity(), name.ends_with(b"-V")),
        _ => (CMap::identity(), false),
    };
    let program = embedded(file, descriptor);
    let to_glyph = if program.face.is_none() {
        let base_font = file
            .get(dict, b"BaseFont")
            .and_then(|name| name.name().map(<[u8]>::to_vec))
            .unwrap_or_default();
        let face = system_face(&base_font, descriptor, file);
        let to_unicode = file.get(dict, b"ToUnicode").and_then(|stream| {
            let stream = stream.stream()?.clone();
            Some(CMap::parse(
                &decode(&stream.dict, &stream.data, Some(file)).ok()?,
            ))
        });
        let glyphs = match (&face, to_unicode) {
            (Some(face), Some(to_unicode)) => to_unicode
                .unicode
                .iter()
                .filter_map(|(code, text)| {
                    Some((*code, char_glyph(face, text.chars().next()?.into(), false)))
                })
                .collect(),
            _ => HashMap::new(),
        };
        return Some(Font {
            type3: None,
            vertical,
            face,
            codes: Codes::Cid {
                cmap,
                to_glyph: ToGlyph::Unicode(glyphs),
                widths: cid_widths(file, cid_font),
                default_width: default_width(file, cid_font),
            },
            paths: RefCell::default(),
        });
    } else if file
        .get(cid_font, b"Subtype")
        .is_some_and(|subtype| subtype.is_name(b"CIDFontType2"))
    {
        match file.get(cid_font, b"CIDToGIDMap") {
            Some(Object::Stream(stream)) => {
                let data = decode(&stream.dict, &stream.data, Some(file)).unwrap_or_default();
                ToGlyph::Map(
                    data.as_chunks::<2>()
                        .0
                        .iter()
                        .take(1 << 16)
                        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                        .collect(),
                )
            }
            _ => ToGlyph::Identity,
        }
    } else {
        match &program.program {
            // FreeType reads a glyph index of a bare CID-keyed CFF as a CID and maps it through the charset itself.
            _ if program.bare_cff => ToGlyph::Identity,
            Program::TrueType {
                cff: Some(Cff {
                    cids: Some(cids), ..
                }),
                ..
            }
            | Program::Cff(Cff {
                cids: Some(cids), ..
            }) => ToGlyph::Charset(cids.clone()),
            _ => ToGlyph::Identity,
        }
    };
    Some(Font {
        type3: None,
        vertical,
        face: program.face,
        codes: Codes::Cid {
            cmap,
            to_glyph,
            widths: cid_widths(file, cid_font),
            default_width: default_width(file, cid_font),
        },
        paths: RefCell::default(),
    })
}

fn default_width(file: &File, cid_font: &Dict) -> f32 {
    file.get(cid_font, b"DW")
        .and_then(|width| width.float())
        .unwrap_or(1000.0)
        / 1000.0
}

fn cid_widths(file: &File, cid_font: &Dict) -> HashMap<u32, f32> {
    let mut widths = HashMap::new();
    let Some(items) = file.get(cid_font, b"W") else {
        return widths;
    };
    let items: Vec<Object> = items
        .array()
        .unwrap_or_default()
        .iter()
        .map(|item| file.resolve(item))
        .collect();
    let mut index = 0;
    let mut left = MAX_CID_WIDTHS;
    while index + 1 < items.len() && left > 0 {
        let Some(first) = items[index]
            .int()
            .and_then(|first| u32::try_from(first).ok())
        else {
            break;
        };
        match &items[index + 1] {
            Object::Array(list) => {
                for (offset, width) in list.iter().enumerate().take(left) {
                    if let Some(width) = file.resolve(width).float() {
                        widths.insert(first.saturating_add(offset as u32), width / 1000.0);
                    }
                }
                left -= list.len().min(left);
                index += 2;
            }
            last => {
                let (Some(last), Some(width)) =
                    (last.int(), items.get(index + 2).and_then(Object::float))
                else {
                    break;
                };
                let last = u32::try_from(last).unwrap_or(0);
                for cid in (first..=last).take(left) {
                    widths.insert(cid, width / 1000.0);
                    left -= 1;
                }
                index += 3;
            }
        }
    }
    widths
}

fn type3(file: &File, dict: &Dict) -> Option<Font> {
    let matrix = file.floats(dict, b"FontMatrix").unwrap_or_default();
    let matrix = match matrix[..] {
        [a, b, c, d, e, f] => Matrix::new_all(a, c, e, b, d, f, 0.0, 0.0, 1.0),
        _ => Matrix::scale((0.001, 0.001)),
    };
    let procs = file.get(dict, b"CharProcs")?.dict()?.clone();
    let (names, _) = simple_names(file, dict, &Program::None, None, false);
    let first = file
        .get(dict, b"FirstChar")
        .and_then(|first| first.int())
        .unwrap_or(0);
    let declared = file.floats(dict, b"Widths").unwrap_or_default();
    let widths = (0..256i64)
        .map(|code| {
            code.checked_sub(first)
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| declared.get(index).copied())
                .unwrap_or(0.0)
                * matrix.scale_x()
        })
        .collect();
    Some(Font {
        type3: Some(Type3 {
            procs,
            matrix,
            resources: file.get(dict, b"Resources").unwrap_or(Object::Null),
            names: names
                .into_iter()
                .map(|name| name.map(|name| Rc::from(name.as_bytes())))
                .collect(),
        }),
        vertical: false,
        face: None,
        codes: Codes::Simple {
            glyphs: vec![0; 256],
            widths,
        },
        paths: RefCell::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cid_widths_stop_at_their_limit_however_many_ranges_repeat() {
        let pdf = format!(
            "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             3 0 obj << /W [ 1 [ 500 ] 2 3 250 {} 9 [ 700 ] ] >> endobj\ntrailer << /Root 1 0 R >>",
            "100000 4000000000 1 ".repeat(100)
        );
        let file = File::open(pdf.as_bytes(), "").unwrap();
        let widths = cid_widths(&file, file.load(3).dict().unwrap());
        assert_eq!(widths.len(), MAX_CID_WIDTHS);
        assert_eq!((widths[&1], widths[&3]), (0.5, 0.25));
    }

    #[test]
    fn base_font_names_lose_subset_tags_and_styles() {
        assert_eq!(family_name(b"ABCDEF+ArialMT"), "Arial");
        assert_eq!(family_name(b"TimesNewRomanPS-BoldMT"), "TimesNewRoman");
        assert_eq!(family_name(b"Calibri,Bold"), "Calibri");
    }
}
