use std::collections::HashMap;

use crate::pdf::encoding::CFF_STRINGS;
use crate::pdf::lexer::{Lexer, Token, find, is_white};
use crate::pdf::object::Object;

const MAX_GLYPHS: usize = 65_536;
// A font names a handful; a hostile one names the same broken subtable 65,535 times.
const MAX_SUBTABLES: usize = 64;
// PostScript's limit. A charset may give one name to each of 65,536 glyphs, and each copies it.
const MAX_NAME: usize = 127;

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// The table `tag` of an sfnt (TrueType or OpenType) font.
pub(crate) fn table<'a>(font: &'a [u8], tag: &[u8]) -> Option<&'a [u8]> {
    let count = usize::from(u16_at(font, 4)?);
    (0..count).find_map(|index| {
        let record = 12 + index * 16;
        (font.get(record..record + 4)? == tag).then_some(())?;
        let offset = u32_at(font, record + 8)? as usize;
        let length = u32_at(font, record + 12)? as usize;
        font.get(offset..offset.checked_add(length)?)
    })
}

/// A TrueType `cmap` subtable (formats 0, 4, 6 and 12) as a code-to-glyph map.
#[derive(Default)]
pub(crate) struct Cmaps {
    pub unicode: Option<HashMap<u32, u16>>,
    pub symbol: Option<HashMap<u32, u16>>,
    pub mac: Option<HashMap<u32, u16>>,
}

pub(crate) fn cmaps(font: &[u8]) -> Cmaps {
    let mut found = Cmaps::default();
    let Some(cmap) = table(font, b"cmap") else {
        return found;
    };
    let count = u16_at(cmap, 2).unwrap_or(0);
    for index in 0..usize::from(count).min(MAX_SUBTABLES) {
        let record = 4 + index * 8;
        let (Some(platform), Some(encoding), Some(offset)) = (
            u16_at(cmap, record),
            u16_at(cmap, record + 2),
            u32_at(cmap, record + 4),
        ) else {
            break;
        };
        let slot = match (platform, encoding) {
            (3, 1 | 10) | (0, _) => &mut found.unicode,
            (3, 0) => &mut found.symbol,
            (1, 0) => &mut found.mac,
            _ => continue,
        };
        if slot.is_none() {
            *slot = subtable(cmap.get(offset as usize..).unwrap_or_default());
        }
    }
    found
}

fn subtable(data: &[u8]) -> Option<HashMap<u32, u16>> {
    let mut map = HashMap::new();
    match u16_at(data, 0)? {
        0 => {
            for code in 0..256u32 {
                let glyph = u16::from(*data.get(6 + code as usize)?);
                map.insert(code, glyph);
            }
        }
        4 => {
            let segments = usize::from(u16_at(data, 6)? / 2);
            let ends = 14;
            let starts = ends + segments * 2 + 2;
            let deltas = starts + segments * 2;
            let ranges = deltas + segments * 2;
            let mut budget = MAX_GLYPHS;
            for segment in 0..segments {
                let end = u16_at(data, ends + segment * 2)?;
                let start = u16_at(data, starts + segment * 2)?;
                let delta = u16_at(data, deltas + segment * 2)?;
                let range_at = ranges + segment * 2;
                let range = u16_at(data, range_at)?;
                for code in start..=end.max(start) {
                    if code == 0xFFFF || budget == 0 {
                        break;
                    }
                    budget -= 1;
                    let glyph = if range == 0 {
                        code.wrapping_add(delta)
                    } else {
                        let at = range_at + usize::from(range) + usize::from(code - start) * 2;
                        match u16_at(data, at) {
                            Some(0) | None => 0,
                            Some(glyph) => glyph.wrapping_add(delta),
                        }
                    };
                    map.insert(u32::from(code), glyph);
                }
            }
        }
        6 => {
            let first = u32::from(u16_at(data, 6)?);
            let count = usize::from(u16_at(data, 8)?);
            for index in 0..count {
                map.insert(first + index as u32, u16_at(data, 10 + index * 2)?);
            }
        }
        12 => {
            let groups = u32_at(data, 12)? as usize;
            let mut budget = MAX_GLYPHS;
            for group in 0..groups.min(MAX_GLYPHS) {
                let at = 16 + group * 12;
                let (start, end, glyph) = (
                    u32_at(data, at)?,
                    u32_at(data, at + 4)?,
                    u32_at(data, at + 8)?,
                );
                for code in start..=end.min(start.saturating_add(MAX_GLYPHS as u32)) {
                    if budget == 0 {
                        break;
                    }
                    budget -= 1;
                    map.insert(
                        code,
                        glyph
                            .checked_add(code - start)
                            .and_then(|glyph| u16::try_from(glyph).ok())
                            .unwrap_or(0),
                    );
                }
            }
        }
        _ => return None,
    }
    Some(map)
}

/// What a CFF font tells about its glyphs: names (or CIDs) by glyph index and its built-in encoding.
#[derive(Default, Debug)]
pub(crate) struct Cff {
    pub names: HashMap<String, u16>,
    pub cids: Option<HashMap<u32, u16>>,
    pub encoding: HashMap<u8, u16>,
}

struct Index<'a> {
    items: Vec<&'a [u8]>,
    end: usize,
}

fn index(data: &[u8], at: usize) -> Option<Index<'_>> {
    let count = usize::from(u16_at(data, at)?);
    if count == 0 {
        return Some(Index {
            items: Vec::new(),
            end: at + 2,
        });
    }
    let size = usize::from(*data.get(at + 2)?);
    if !(1..=4).contains(&size) {
        return None;
    }
    let offset = |index: usize| -> Option<usize> {
        let start = at + 3 + index * size;
        Some(
            data.get(start..start + size)?
                .iter()
                .fold(0usize, |value, byte| value << 8 | usize::from(*byte)),
        )
    };
    let base = at + 2 + (count + 1) * size;
    let items = (0..count)
        .map(|item| data.get(base + offset(item)?..base + offset(item + 1)?))
        .collect::<Option<Vec<_>>>()?;
    Some(Index {
        items,
        end: base + offset(count)?,
    })
}

fn top_dict(data: &[u8]) -> HashMap<u16, Vec<f64>> {
    let mut dict = HashMap::new();
    let mut operands = Vec::new();
    let mut at = 0;
    while let Some(&byte) = data.get(at) {
        at += 1;
        match byte {
            0..=21 => {
                let operator = if byte == 12 {
                    at += 1;
                    1200 + u16::from(data.get(at - 1).copied().unwrap_or(0))
                } else {
                    u16::from(byte)
                };
                dict.insert(operator, std::mem::take(&mut operands));
            }
            28 => {
                operands.push(f64::from(i16::from_be_bytes([
                    data.get(at).copied().unwrap_or(0),
                    data.get(at + 1).copied().unwrap_or(0),
                ])));
                at += 2;
            }
            29 => {
                operands.push(f64::from(u32_at(data, at).unwrap_or(0) as i32));
                at += 4;
            }
            30 => {
                while data
                    .get(at)
                    .is_some_and(|nibbles| nibbles & 0x0F != 0x0F && nibbles >> 4 != 0x0F)
                {
                    at += 1;
                }
                at += 1;
                operands.push(0.0);
            }
            32..=246 => operands.push(f64::from(byte) - 139.0),
            247..=250 => {
                operands.push(
                    (f64::from(byte) - 247.0) * 256.0
                        + f64::from(data.get(at).copied().unwrap_or(0))
                        + 108.0,
                );
                at += 1;
            }
            251..=254 => {
                operands.push(
                    -(f64::from(byte) - 251.0) * 256.0
                        - f64::from(data.get(at).copied().unwrap_or(0))
                        - 108.0,
                );
                at += 1;
            }
            _ => {}
        }
    }
    dict
}

/// Reads a bare CFF font (`FontFile3` of subtype `Type1C` or `CIDFontType0C`, or an OpenType `CFF ` table).
pub(crate) fn cff(data: &[u8]) -> Option<Cff> {
    let header = usize::from(*data.get(2)?);
    let names = index(data, header)?;
    let tops = index(data, names.end)?;
    let strings = index(data, tops.end)?;
    let top = top_dict(tops.items.first()?);
    let offset = |operator: u16| {
        top.get(&operator)
            .and_then(|values| values.first())
            .map(|value| *value as usize)
    };
    let glyphs = index(data, offset(17)?)?.items.len().min(MAX_GLYPHS);
    let string = |sid: usize| -> String {
        match CFF_STRINGS.get(sid) {
            Some(name) => (*name).to_string(),
            None => strings
                .items
                .get(sid - CFF_STRINGS.len())
                .map(|bytes| &bytes[..bytes.len().min(MAX_NAME)])
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default(),
        }
    };
    let sids = charset(data, offset(15).unwrap_or(0), glyphs)?;
    let mut font = Cff::default();
    if top.contains_key(&1230) {
        font.cids = Some(
            sids.iter()
                .enumerate()
                .map(|(glyph, cid)| (u32::from(*cid), glyph as u16))
                .collect(),
        );
    } else {
        font.names = sids
            .iter()
            .enumerate()
            .map(|(glyph, sid)| (string(usize::from(*sid)), glyph as u16))
            .collect();
        font.encoding = encoding(data, offset(16).unwrap_or(0), &sids).unwrap_or_default();
    }
    Some(font)
}

fn charset(data: &[u8], at: usize, glyphs: usize) -> Option<Vec<u16>> {
    let mut sids = vec![0u16];
    if at <= 2 {
        // The predefined ISOAdobe charset maps glyph n to SID n; Expert sets are rare enough to read the same way.
        sids.extend(1..glyphs.min(229) as u16);
        return Some(sids);
    }
    let format = *data.get(at)?;
    let mut cursor = at + 1;
    while sids.len() < glyphs {
        match format {
            0 => {
                sids.push(u16_at(data, cursor)?);
                cursor += 2;
            }
            1 | 2 => {
                let first = u16_at(data, cursor)?;
                let left = if format == 1 {
                    cursor += 3;
                    u16::from(*data.get(cursor - 1)?)
                } else {
                    cursor += 4;
                    u16_at(data, cursor - 2)?
                };
                for step in 0..=left {
                    if sids.len() >= glyphs {
                        break;
                    }
                    sids.push(first.wrapping_add(step));
                }
            }
            _ => return None,
        }
    }
    Some(sids)
}

fn encoding(data: &[u8], at: usize, sids: &[u16]) -> Option<HashMap<u8, u16>> {
    let mut codes = HashMap::new();
    if at <= 1 {
        return None;
    }
    let format = *data.get(at)?;
    let mut cursor = at + 1;
    match format & 0x7F {
        0 => {
            let count = usize::from(*data.get(cursor)?);
            for glyph in 1..=count {
                codes.insert(*data.get(cursor + glyph)?, glyph as u16);
            }
            cursor += count + 1;
        }
        1 => {
            let ranges = usize::from(*data.get(cursor)?);
            let mut glyph = 1u16;
            for range in 0..ranges {
                let first = *data.get(cursor + 1 + range * 2)?;
                let left = *data.get(cursor + 2 + range * 2)?;
                for code in first..=first.saturating_add(left) {
                    codes.insert(code, glyph);
                    glyph = glyph.wrapping_add(1);
                }
            }
            cursor += 1 + ranges * 2;
        }
        _ => return None,
    }
    if format & 0x80 != 0 {
        let supplements = usize::from(*data.get(cursor)?);
        for supplement in 0..supplements {
            let at = cursor + 1 + supplement * 3;
            let code = *data.get(at)?;
            let sid = u16_at(data, at + 1)?;
            if let Some(glyph) = sids.iter().position(|candidate| *candidate == sid) {
                codes.insert(code, glyph as u16);
            }
        }
    }
    Some(codes)
}

/// What an embedded Type 1 font (`FontFile`) tells: its built-in encoding and its glyph indices by name, numbered
/// as FreeType numbers them (charstring order, `.notdef` swapped to 0).
#[derive(Default, Debug)]
pub(crate) struct Type1 {
    pub encoding: HashMap<u8, String>,
    pub names: HashMap<String, u16>,
}

pub(crate) fn type1(data: &[u8], clear_length: usize) -> Type1 {
    let split = clear_length.min(data.len());
    let (clear, private) = data.split_at(split);
    let mut font = Type1 {
        encoding: builtin_encoding(clear),
        ..Type1::default()
    };
    let decrypted = eexec(private);
    let mut names: Vec<String> = charstring_names(&decrypted);
    if let Some(notdef) = names.iter().position(|name| name == ".notdef") {
        names.swap(0, notdef);
    }
    font.names = names
        .into_iter()
        .enumerate()
        .take(MAX_GLYPHS)
        .map(|(glyph, name)| (name, glyph as u16))
        .collect();
    font
}

fn builtin_encoding(clear: &[u8]) -> HashMap<u8, String> {
    let text = String::from_utf8_lossy(clear);
    let Some(start) = text.find("/Encoding") else {
        return HashMap::new();
    };
    let words: Vec<&str> = text[start..].split_ascii_whitespace().take(4096).collect();
    words
        .windows(4)
        .filter(|window| window[0] == "dup" && window[3] == "put")
        .filter_map(|window| {
            Some((
                window[1].parse::<u8>().ok()?,
                window[2].strip_prefix('/')?.to_string(),
            ))
        })
        .collect()
}

fn eexec(private: &[u8]) -> Vec<u8> {
    let start = private
        .iter()
        .position(|byte| !is_white(*byte))
        .unwrap_or(0);
    let body = &private[start..];
    let hex = body.iter().take(4).all(u8::is_ascii_hexdigit);
    let bytes: Vec<u8> = if hex {
        let digits: Vec<u8> = body
            .iter()
            .filter_map(|byte| (*byte as char).to_digit(16).map(|digit| digit as u8))
            .collect();
        digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| pair[0] << 4 | pair[1])
            .collect()
    } else {
        body.to_vec()
    };
    let mut key: u16 = 55665;
    let plain: Vec<u8> = bytes
        .iter()
        .map(|cipher| {
            let plain = cipher ^ (key >> 8) as u8;
            key = (u16::from(*cipher).wrapping_add(key))
                .wrapping_mul(52845)
                .wrapping_add(22719);
            plain
        })
        .collect();
    plain.get(4..).map(<[u8]>::to_vec).unwrap_or_default()
}

fn charstring_names(private: &[u8]) -> Vec<String> {
    let Some(start) = find(private, b"/CharStrings") else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut lexer = Lexer::at(private, start + 12);
    while let Some(token) = lexer.token() {
        match token {
            Token::Object(Object::Name(name)) => {
                let Some(Token::Object(Object::Int(length))) = lexer.token() else {
                    continue;
                };
                let Some(Token::Keyword(_)) = lexer.token() else {
                    break;
                };
                names.push(String::from_utf8_lossy(&name).into_owned());
                lexer.pos = lexer
                    .pos
                    .saturating_add(1)
                    .saturating_add(usize::try_from(length).unwrap_or(0));
                if names.len() >= MAX_GLYPHS || lexer.pos >= private.len() {
                    break;
                }
            }
            Token::Keyword(b"end") => break,
            _ => {}
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_format_4_segments_stop_at_the_glyph_limit() {
        let segments = 0x7FFF;
        let mut data = vec![0, 4, 0, 0, 0, 0, 0xFF, 0xFE, 0, 0, 0, 0, 0, 0];
        data.extend([0xFF, 0xFE].repeat(segments));
        data.resize(data.len() + 2 + segments * 6, 0);
        assert_eq!(subtable(&data).unwrap().len(), 0xFFFF);
    }

    #[test]
    fn a_format_4_cmap_maps_by_delta_and_by_range() {
        let mut data = vec![0, 4, 0, 32, 0, 0, 0, 4, 0, 4, 0, 1, 0, 0];
        data.extend_from_slice(&[0, 0x42, 0xFF, 0xFF]);
        data.extend_from_slice(&[0, 0]);
        data.extend_from_slice(&[0, 0x41, 0xFF, 0xFF]);
        data.extend_from_slice(&[0xFF, 0xC0, 0, 1]);
        data.extend_from_slice(&[0, 0, 0, 0]);
        let map = subtable(&data).unwrap();
        assert_eq!(map.get(&0x41), Some(&1));
        assert_eq!(map.get(&0x42), Some(&2));
    }

    #[test]
    fn a_type1_builtin_encoding_is_read_from_its_clear_part() {
        let clear = b"/Encoding 256 array 0 1 255 {1 index exch /.notdef put} for dup 65 /Alpha put dup 66 /Beta put readonly def";
        let encoding = builtin_encoding(clear);
        assert_eq!(encoding.get(&65).map(String::as_str), Some("Alpha"));
        assert_eq!(encoding.len(), 2);
    }

    #[test]
    fn eexec_round_trips_charstring_names() {
        let plain = b"abcd/CharStrings 2 dict dup begin /A 2 RD xy ND /.notdef 1 RD z ND end";
        let mut key: u16 = 55665;
        let cipher: Vec<u8> = plain
            .iter()
            .map(|plain| {
                let cipher = plain ^ (key >> 8) as u8;
                key = (u16::from(cipher).wrapping_add(key))
                    .wrapping_mul(52845)
                    .wrapping_add(22719);
                cipher
            })
            .collect();
        let font = type1(&[b"clear".as_slice(), &cipher].concat(), 5);
        assert_eq!(font.names.get(".notdef"), Some(&0));
        assert_eq!(font.names.get("A"), Some(&1));
    }

    #[test]
    fn hostile_font_bytes_do_not_panic() {
        let garbage: Vec<u8> = (0..3000u32)
            .map(|index| (index * 131 % 256) as u8)
            .collect();
        let _ = cmaps(&garbage);
        let _ = cff(&garbage);
        let _ = type1(&garbage, 100);
        let _ = cff(&[1, 0, 4, 1, 0, 1, 1, 1]);
    }

    #[test]
    fn overlapping_format_12_groups_stop_at_the_glyph_limit() {
        let mut data = vec![0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3];
        for (start, end) in [(0u32, 59_999u32), (0, 59_999), (70_000, 70_000)] {
            data.extend([start, end, 1].iter().flat_map(|value| value.to_be_bytes()));
        }
        let map = subtable(&data).unwrap();
        assert_eq!(map.len(), 60_000);
    }

    #[test]
    fn a_font_is_read_up_to_its_limit_of_subtables() {
        let font = |records: usize| {
            let offset = 4 + 8 * records as u32;
            let mut cmap = [0, records as u16].map(u16::to_be_bytes).concat();
            for record in 1..=records {
                cmap.extend([0, 3, 0, 1]);
                // Only the last one is there: the others start past the end of the file.
                cmap.extend(if record == records { offset } else { u32::MAX }.to_be_bytes());
            }
            cmap.extend([0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
            cmap.extend([65u32, 65, 1].iter().flat_map(|value| value.to_be_bytes()));
            let mut font = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
            font.extend(b"cmap\0\0\0\0");
            font.extend(
                [28, cmap.len() as u32]
                    .iter()
                    .flat_map(|value| value.to_be_bytes()),
            );
            font.extend(cmap);
            font
        };
        assert!(cmaps(&font(MAX_SUBTABLES)).unicode.is_some());
        assert!(cmaps(&font(MAX_SUBTABLES + 1)).unicode.is_none());
    }
}
