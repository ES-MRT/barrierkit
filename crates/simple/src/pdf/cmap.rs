use std::collections::HashMap;

use crate::pdf::lexer::{Lexer, Token};
use crate::pdf::object::Object;

/// A CMap (§9.7.5): code space ranges, code-to-CID mappings, and code-to-Unicode mappings of a `ToUnicode` CMap.
#[derive(Default)]
pub(crate) struct CMap {
    spaces: Vec<(Vec<u8>, Vec<u8>)>,
    #[cfg(feature = "thumbnailing")]
    ranges: Vec<(u32, u32, u32)>,
    pub unicode: HashMap<u32, String>,
    #[cfg(feature = "thumbnailing")]
    identity: bool,
}

const MAX_CMAP_ENTRIES: usize = 1 << 17;
// The longest target a ToUnicode CMap may name (ISO 32000-1, 9.10.3); a range copies it to each of its codes.
const MAX_TARGET: usize = 512;

impl CMap {
    pub fn identity() -> Self {
        Self {
            spaces: vec![(vec![0, 0], vec![0xFF, 0xFF])],
            #[cfg(feature = "thumbnailing")]
            identity: true,
            ..Self::default()
        }
    }

    pub fn parse(data: &[u8]) -> Self {
        let mut cmap = Self::default();
        let mut lexer = Lexer::new(data);
        let mut operands: Vec<Object> = Vec::new();
        let mut mappings = 0;
        let code = |object: &Object| {
            object.string().map(|bytes| {
                bytes
                    .iter()
                    .fold(0u32, |code, byte| code << 8 | u32::from(*byte))
            })
        };
        while let Some(token) = lexer.token()
            && cmap.entries() < MAX_CMAP_ENTRIES
        {
            match token {
                #[cfg(feature = "thumbnailing")]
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
                        if let (Some(low), Some(high)) = (pair[0].string(), pair[1].string())
                            && low.len() == high.len()
                        {
                            cmap.spaces.push((low.to_vec(), high.to_vec()));
                        }
                    }
                }
                #[cfg(feature = "thumbnailing")]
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
                #[cfg(feature = "thumbnailing")]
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
                        if let (Some(low), Some(target)) = (code(&pair[0]), pair[1].string()) {
                            cmap.unicode.insert(low, utf16(target));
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
                            if mappings >= MAX_CMAP_ENTRIES {
                                break;
                            }
                            mappings += 1;
                            let target = match &triple[2] {
                                Object::Array(items) => {
                                    items.get(offset).and_then(Object::string).map(utf16)
                                }
                                other => other
                                    .string()
                                    .filter(|first| first.len() <= MAX_TARGET)
                                    .map(|first| successor(first, offset)),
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
                    if let Some(array) = lexer.object()
                        && operands.len() < MAX_CMAP_ENTRIES
                    {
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

    fn entries(&self) -> usize {
        #[cfg(feature = "thumbnailing")]
        let ranges = self.ranges.len();
        #[cfg(not(feature = "thumbnailing"))]
        let ranges = 0;
        self.spaces.len() + self.unicode.len() + ranges
    }

    pub fn code_length(&self, bytes: &[u8]) -> usize {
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

    #[cfg(feature = "thumbnailing")]
    pub fn cid(&self, code: u32) -> u32 {
        self.ranges
            .iter()
            .rev()
            .find(|(low, high, _)| (*low..=*high).contains(&code))
            .map(|(low, _, cid)| cid.saturating_add(code - low))
            .unwrap_or(if self.identity || self.ranges.is_empty() {
                code
            } else {
                0
            })
    }
}

/// UTF-16BE text, surrogate pairs and several chars (a ligature) included.
pub(crate) fn utf16(bytes: &[u8]) -> String {
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
    char::decode_utf16(units)
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The target of the code `offset` places into a `bfrange` whose first code maps to `first`: its last char moved on.
fn successor(first: &[u8], offset: usize) -> String {
    let mut text = utf16(first);
    if let Some(last) = text.pop() {
        let moved = u32::try_from(offset)
            .ok()
            .and_then(|offset| u32::from(last).checked_add(offset))
            .and_then(char::from_u32);
        text.push(moved.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "thumbnailing")]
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
        let huge = CMap::parse(b"1 begincidrange <0000> <FFFF> 4294967295 endcidrange");
        assert_eq!(huge.cid(5), u32::MAX);
    }

    #[test]
    fn a_code_space_with_unequal_bounds_is_dropped() {
        let cmap = CMap::parse(b"begincodespacerange <0000> <FF> endcodespacerange");
        assert_eq!(cmap.code_length(&[0, 0]), 2);
    }

    #[test]
    fn a_to_unicode_cmap_maps_chars_and_ranges() {
        let cmap = CMap::parse(b"beginbfchar <01> <0041> endbfchar beginbfrange <02> <03> <0061> <04> <05> [<0078> <0079>] endbfrange");
        assert_eq!(cmap.unicode[&1], "A");
        assert_eq!(cmap.unicode[&3], "b");
        assert_eq!(cmap.unicode[&5], "y");
    }

    #[test]
    fn to_unicode_targets_keep_ligatures_and_surrogate_pairs() {
        let cmap = CMap::parse(
            b"beginbfchar <01> <00660069> <02> <D835DC00> endbfchar beginbfrange <03> <04> <D835DC00> endbfrange",
        );
        assert_eq!(cmap.unicode[&1], "fi");
        assert_eq!(cmap.unicode[&2], "\u{1D400}");
        assert_eq!(cmap.unicode[&4], "\u{1D401}");
    }

    #[test]
    fn a_cmap_stops_at_its_entry_limit() {
        let space = "begincodespacerange <00> <FF> endcodespacerange ";
        let cmap = CMap::parse(space.repeat(MAX_CMAP_ENTRIES + 10).as_bytes());
        assert_eq!(cmap.spaces.len(), MAX_CMAP_ENTRIES);
    }

    #[test]
    fn a_target_past_the_limit_is_not_copied_to_each_code_of_its_range() {
        let range = |target: &str| format!("beginbfrange <0000> <FFFF> <{target}> endbfrange");
        let longest = CMap::parse(range(&"0041".repeat(MAX_TARGET / 2)).as_bytes());
        assert_eq!(longest.unicode.len(), 65_536);
        let hostile = CMap::parse(range(&"0041".repeat(MAX_TARGET / 2 + 1)).as_bytes());
        assert!(hostile.unicode.is_empty());
    }
}
