use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use skia_safe::{
    Data, Font as Face, FontHinting, FontMgr, FontStyle, Matrix, Path, Typeface, font_style,
};

use crate::thumbnailing::pdf::encoding::{self, SYMBOL, unicode};
use crate::thumbnailing::pdf::file::File;
use crate::thumbnailing::pdf::filter::decode;
use crate::thumbnailing::pdf::fontfile::{self, Cff, Cmaps, Type1};
use crate::thumbnailing::pdf::lexer::{Lexer, Token};
use crate::thumbnailing::pdf::metrics::{Family, Standard, standard};
use crate::thumbnailing::pdf::object::{Dict, Object};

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
    pub fn glyphs(&self, bytes: &[u8]) -> Vec<Glyph> {
        match &self.codes {
            Codes::Simple { glyphs, widths } => bytes
                .iter()
                .map(|byte| Glyph {
                    code: u32::from(*byte),
                    glyph: glyphs[usize::from(*byte)],
                    width: widths[usize::from(*byte)],
                    single_space: *byte == b' ',
                })
                .collect(),
            Codes::Cid {
                cmap,
                to_glyph,
                widths,
                default_width,
            } => {
                let mut glyphs = Vec::new();
                let mut rest = bytes;
                while !rest.is_empty() {
                    let length = cmap.code_length(rest).min(rest.len());
                    let code = rest[..length]
                        .iter()
                        .fold(0u32, |code, byte| code << 8 | u32::from(*byte));
                    rest = &rest[length..];
                    let cid = cmap.cid(code);
                    let glyph = match to_glyph {
                        ToGlyph::Identity => u16::try_from(cid).unwrap_or(0),
                        ToGlyph::Map(map) => map.get(cid as usize).copied().unwrap_or(0),
                        ToGlyph::Charset(map) => map.get(&cid).copied().unwrap_or(0),
                        ToGlyph::Unicode(map) => map.get(&code).copied().unwrap_or(0),
                    };
                    glyphs.push(Glyph {
                        code,
                        glyph,
                        width: widths.get(&cid).copied().unwrap_or(*default_width),
                        single_space: length == 1 && code == 32,
                    });
                }
                glyphs
            }
        }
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

fn numbers(file: &File, object: Option<Object>) -> Vec<f32> {
    object
        .as_ref()
        .and_then(Object::array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| file.resolve(item).float())
                .collect()
        })
        .unwrap_or_default()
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
    let declared = numbers(file, file.get(dict, b"Widths"));
    let missing = descriptor
        .and_then(|descriptor| file.get(descriptor, b"MissingWidth"))
        .and_then(|width| width.float());
    let widths: Vec<f32> = (0..256usize)
        .map(|code| {
            let index = i64::try_from(code).ok()? - first;
            let declared = usize::try_from(index)
                .ok()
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
    let base = encoding.as_ref().and_then(|encoding| match encoding {
        Object::Dict(inner) => file
            .get(inner, b"BaseEncoding")
            .and_then(|base| encoding::named(&base)),
        other => encoding::named(other),
    });
    let builtin: Option<Vec<Option<String>>> = match program {
        Program::Type1(font) if !font.encoding.is_empty() => Some(
            (0..=255u8)
                .map(|code| font.encoding.get(&code).cloned())
                .collect(),
        ),
        _ => None,
    };
    let to_names = |table: &[&str; 256]| -> Vec<Option<String>> {
        table
            .iter()
            .map(|name| (!name.is_empty()).then(|| (*name).to_string()))
            .collect()
    };
    let explicit = base.is_some()
        || encoding
            .as_ref()
            .is_some_and(|encoding| encoding.dict().is_some());
    let mut names = match (base, builtin, known.map(|known| known.family)) {
        (Some(table), _, _) => to_names(table),
        (None, Some(builtin), _) => builtin,
        (None, None, Some(Family::Symbol)) => to_names(&SYMBOL),
        (None, None, Some(Family::Dingbats)) => vec![None; 256],
        (None, None, _) if symbolic && !matches!(program, Program::None) => vec![None; 256],
        _ => to_names(&encoding::STANDARD),
    };
    let differences = encoding
        .as_ref()
        .and_then(Object::dict)
        .and_then(|inner| file.get(inner, b"Differences"));
    if let Some(items) = differences.as_ref().and_then(Object::array) {
        let mut code = 0usize;
        for item in items {
            match file.resolve(item) {
                Object::Int(next) => code = usize::try_from(next).unwrap_or(256),
                Object::Name(name) => {
                    if let Some(slot) = names.get_mut(code) {
                        *slot = Some(String::from_utf8_lossy(&name).into_owned());
                    }
                    code += 1;
                }
                _ => {}
            }
        }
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
                .map(|(code, unicode)| (*code, char_glyph(face, *unicode, false)))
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
    while index + 1 < items.len() {
        let Some(first) = items[index]
            .int()
            .and_then(|first| u32::try_from(first).ok())
        else {
            break;
        };
        match &items[index + 1] {
            Object::Array(list) => {
                for (offset, width) in list.iter().enumerate().take(65_536) {
                    if let Some(width) = file.resolve(width).float() {
                        widths.insert(first.saturating_add(offset as u32), width / 1000.0);
                    }
                }
                index += 2;
            }
            last => {
                let (Some(last), Some(width)) =
                    (last.int(), items.get(index + 2).and_then(Object::float))
                else {
                    break;
                };
                let last = u32::try_from(last)
                    .unwrap_or(0)
                    .min(first.saturating_add(65_535));
                for cid in first..=last {
                    widths.insert(cid, width / 1000.0);
                }
                index += 3;
            }
        }
    }
    widths
}

fn type3(file: &File, dict: &Dict) -> Option<Font> {
    let matrix = numbers(file, file.get(dict, b"FontMatrix"));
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
    let declared = numbers(file, file.get(dict, b"Widths"));
    let widths = (0..256i64)
        .map(|code| {
            usize::try_from(code - first)
                .ok()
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

/// A CMap (§9.7.5): code space ranges, code-to-CID mappings, and code-to-Unicode mappings of a `ToUnicode` CMap.
#[derive(Default)]
struct CMap {
    spaces: Vec<(Vec<u8>, Vec<u8>)>,
    ranges: Vec<(u32, u32, u32)>,
    unicode: HashMap<u32, u32>,
    identity: bool,
}

const MAX_CMAP_ENTRIES: usize = 1 << 17;

impl CMap {
    fn identity() -> Self {
        Self {
            spaces: vec![(vec![0, 0], vec![0xFF, 0xFF])],
            identity: true,
            ..Self::default()
        }
    }

    fn parse(data: &[u8]) -> Self {
        let mut cmap = Self::default();
        let mut lexer = Lexer::new(data);
        let mut operands: Vec<Object> = Vec::new();
        let code = |object: &Object| {
            object.string().map(|bytes| {
                bytes
                    .iter()
                    .fold(0u32, |code, byte| code << 8 | u32::from(*byte))
            })
        };
        while let Some(token) = lexer.token() {
            match token {
                Token::Keyword(b"usecmap") => {
                    if operands
                        .last()
                        .and_then(Object::name)
                        .is_some_and(|name| name.starts_with(b"Identity"))
                    {
                        cmap.identity = true;
                    }
                }
                Token::Keyword(b"endcodespacerange") => {
                    for pair in operands.as_chunks::<2>().0 {
                        if let (Some(low), Some(high)) = (pair[0].string(), pair[1].string()) {
                            cmap.spaces.push((low.to_vec(), high.to_vec()));
                        }
                    }
                }
                Token::Keyword(b"endcidrange") => {
                    for triple in operands.as_chunks::<3>().0 {
                        if let (Some(low), Some(high), Some(cid)) =
                            (code(&triple[0]), code(&triple[1]), triple[2].int())
                        {
                            cmap.ranges
                                .push((low, high, u32::try_from(cid).unwrap_or(0)));
                        }
                    }
                }
                Token::Keyword(b"endcidchar") => {
                    for pair in operands.as_chunks::<2>().0 {
                        if let (Some(low), Some(cid)) = (code(&pair[0]), pair[1].int()) {
                            cmap.ranges
                                .push((low, low, u32::try_from(cid).unwrap_or(0)));
                        }
                    }
                }
                Token::Keyword(b"endbfchar") => {
                    for pair in operands.as_chunks::<2>().0 {
                        if let (Some(low), Some(target)) =
                            (code(&pair[0]), pair[1].string().and_then(first_char))
                        {
                            cmap.unicode.insert(low, target);
                        }
                    }
                }
                Token::Keyword(b"endbfrange") => {
                    for triple in operands.as_chunks::<3>().0 {
                        let (Some(low), Some(high)) = (code(&triple[0]), code(&triple[1])) else {
                            continue;
                        };
                        for (offset, code) in
                            (low..=high.min(low.saturating_add(65_535))).enumerate()
                        {
                            let target = match &triple[2] {
                                Object::Array(items) => items
                                    .get(offset)
                                    .and_then(Object::string)
                                    .and_then(first_char),
                                other => other
                                    .string()
                                    .and_then(first_char)
                                    .map(|first| first + offset as u32),
                            };
                            if let Some(target) = target {
                                cmap.unicode.insert(code, target);
                            }
                        }
                    }
                }
                Token::Keyword(_) => {}
                Token::Object(object) => {
                    if operands.len() < MAX_CMAP_ENTRIES {
                        operands.push(object);
                    }
                    continue;
                }
                Token::ArrayStart => {
                    lexer.pos -= 1;
                    if let Some(array) = lexer.object() {
                        operands.push(array);
                    }
                    continue;
                }
                _ => continue,
            }
            operands.clear();
        }
        if cmap.spaces.is_empty() {
            cmap.spaces = Self::identity().spaces;
        }
        cmap
    }

    fn code_length(&self, bytes: &[u8]) -> usize {
        (1..=4)
            .find(|length| {
                bytes.len() >= *length
                    && self.spaces.iter().any(|(low, high)| {
                        low.len() == *length
                            && (0..*length).all(|index| {
                                low[index] <= bytes[index] && bytes[index] <= high[index]
                            })
                    })
            })
            .unwrap_or_else(|| self.spaces.first().map_or(1, |(low, _)| low.len().max(1)))
    }

    fn cid(&self, code: u32) -> u32 {
        self.ranges
            .iter()
            .rev()
            .find(|(low, high, _)| (*low..=*high).contains(&code))
            .map(|(low, _, cid)| cid + (code - low))
            .unwrap_or(if self.identity || self.ranges.is_empty() {
                code
            } else {
                0
            })
    }
}

fn first_char(utf16: &[u8]) -> Option<u32> {
    let units: Vec<u16> = utf16
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    char::decode_utf16(units).next()?.ok().map(u32::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cmap_splits_mixed_length_codes_and_maps_cids() {
        let cmap = CMap::parse(
            b"1 begincodespacerange <00> <80> <8140> <9FFC> endcodespacerange \
              1 begincidrange <8140> <8142> 633 endcidrange 1 begincidchar <41> 34 endcidchar",
        );
        assert_eq!(cmap.code_length(b"A"), 1);
        assert_eq!(cmap.code_length(&[0x81, 0x41]), 2);
        assert_eq!(cmap.cid(0x8141), 634);
        assert_eq!(cmap.cid(0x41), 34);
    }

    #[test]
    fn a_to_unicode_cmap_maps_chars_and_ranges() {
        let cmap = CMap::parse(b"beginbfchar <01> <0041> endbfchar beginbfrange <02> <03> <0061> <04> <05> [<0078> <0079>] endbfrange");
        assert_eq!(cmap.unicode.get(&1), Some(&0x41));
        assert_eq!(cmap.unicode.get(&3), Some(&0x62));
        assert_eq!(cmap.unicode.get(&5), Some(&0x79));
    }

    #[test]
    fn identity_reads_two_bytes_per_code() {
        let cmap = CMap::identity();
        assert_eq!(cmap.code_length(&[0, 5, 0, 6]), 2);
        assert_eq!(cmap.cid(0x0506), 0x0506);
    }

    #[test]
    fn base_font_names_lose_subset_tags_and_styles() {
        assert_eq!(family_name(b"ABCDEF+ArialMT"), "Arial");
        assert_eq!(family_name(b"TimesNewRomanPS-BoldMT"), "TimesNewRoman");
        assert_eq!(family_name(b"Calibri,Bold"), "Calibri");
    }
}
