use std::collections::HashSet;

use crate::pdf::Document;
use crate::pdf::cmap::utf16;
use crate::pdf::file::File;
use crate::pdf::limits::{MAX_NESTING, MAX_OUTLINE_ITEMS};
use crate::pdf::object::{Dict, Object};

// PDFDocEncoding's codes that differ from Latin-1 (ISO 32000-2 Annex D.2): 0x18–0x1F and 0x80–0xA0.
const ACCENTS: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
const PUNCTUATION: [char; 33] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{FFFD}', '€',
];

/// An entry of a document's table of contents, as PDFKit's `PDFOutline`: its label, the page it opens and its
/// entries.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub label: String,
    pub page: Option<usize>,
    pub children: Vec<Outline>,
}

impl Document {
    /// The table of contents, as PDFKit's `PDFDocument.outlineRoot`; empty when the file has none. Entries that loop
    /// back, nest past 64 levels or pass 10,000 are left out.
    pub fn outline(&self) -> Vec<Outline> {
        let file = &self.file;
        let first = file
            .catalog()
            .and_then(|catalog| file.get(catalog.dict()?, b"Outlines"))
            .and_then(|root| root.dict()?.get(&b"First"[..]).cloned());
        let mut walk = Walk {
            document: self,
            seen: HashSet::new(),
            left: MAX_OUTLINE_ITEMS,
        };
        first
            .map(|first| walk.siblings(first, 0))
            .unwrap_or_default()
    }
}

struct Walk<'d> {
    document: &'d Document,
    seen: HashSet<u32>,
    left: usize,
}

impl Walk<'_> {
    fn siblings(&mut self, mut next: Object, depth: usize) -> Vec<Outline> {
        let file = &self.document.file;
        let mut items = Vec::new();
        while self.left > 0 && depth < MAX_NESTING {
            if let Object::Ref(number, _) = next
                && !self.seen.insert(number)
            {
                break;
            }
            let resolved = file.resolve(&next);
            let Some(dict) = resolved.dict() else {
                break;
            };
            self.left -= 1;
            let children = dict
                .get(&b"First"[..])
                .cloned()
                .map(|first| self.siblings(first, depth + 1))
                .unwrap_or_default();
            items.push(Outline {
                label: file
                    .get(dict, b"Title")
                    .as_ref()
                    .and_then(Object::string)
                    .map(text_string)
                    .unwrap_or_default(),
                page: self.page(dict),
                children,
            });
            let Some(sibling) = dict.get(&b"Next"[..]).cloned() else {
                break;
            };
            next = sibling;
        }
        items
    }

    fn page(&self, item: &Dict) -> Option<usize> {
        let file = &self.document.file;
        let destination = file.get(item, b"Dest").or_else(|| {
            let action = file.get(item, b"A")?;
            let action = action.dict()?;
            file.get(action, b"S")?
                .is_name(b"GoTo")
                .then(|| file.get(action, b"D"))?
        })?;
        let destination = match destination {
            Object::Name(name) => file.get(named_destinations(file)?.dict()?, &name)?,
            Object::String(name) => find_in_tree(file, &destinations_tree(file)?, &name, 0)?,
            other => other,
        };
        let destination = match &destination {
            Object::Dict(dict) => file.get(dict, b"D")?,
            _ => destination,
        };
        match destination.array()?.first()? {
            Object::Ref(number, _) => self
                .document
                .pages
                .iter()
                .position(|page| page.number == *number),
            Object::Int(index) => usize::try_from(*index)
                .ok()
                .filter(|index| *index < self.document.pages.len()),
            _ => None,
        }
    }
}

fn named_destinations(file: &File) -> Option<Object> {
    file.get(file.catalog()?.dict()?, b"Dests")
}

fn destinations_tree(file: &File) -> Option<Object> {
    let names = file.get(file.catalog()?.dict()?, b"Names")?;
    file.get(names.dict()?, b"Dests")
}

/// The value of `key` in a name tree (§7.9.6).
fn find_in_tree(file: &File, node: &Object, key: &[u8], depth: usize) -> Option<Object> {
    let node = node.dict()?;
    if depth > MAX_NESTING {
        return None;
    }
    if let Some(names) = file.get(node, b"Names") {
        return names
            .array()?
            .as_chunks::<2>()
            .0
            .iter()
            .find(|[name, _]| file.resolve(name).string() == Some(key))
            .map(|[_, value]| file.resolve(value));
    }
    file.get(node, b"Kids")?
        .array()?
        .iter()
        .map(|kid| file.resolve(kid))
        .filter(|kid| {
            let limits = kid.dict().and_then(|kid| file.get(kid, b"Limits"));
            let bounds = limits.as_ref().and_then(Object::array).map(|limits| {
                limits
                    .iter()
                    .filter_map(|limit| file.resolve(limit).string().map(<[u8]>::to_vec))
                    .collect::<Vec<_>>()
            });
            match bounds.as_deref() {
                Some([low, high]) => (low.as_slice()..=high.as_slice()).contains(&key),
                _ => true,
            }
        })
        .find_map(|kid| find_in_tree(file, &kid, key, depth + 1))
}

/// A PDF text string (§7.9.2.2): UTF-16BE or UTF-8 after their byte order mark, else PDFDocEncoding.
pub(crate) fn text_string(bytes: &[u8]) -> String {
    if let Some(utf16be) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(utf16be);
    }
    if let Some(utf8) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(utf8).into_owned();
    }
    bytes
        .iter()
        .map(|byte| match byte {
            0x18..=0x1F => ACCENTS[usize::from(byte - 0x18)],
            0x80..=0xA0 => PUNCTUATION[usize::from(byte - 0x80)],
            _ => char::from(*byte),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(outlines: &str, extra: &str) -> Document {
        let pdf = format!(
            "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R /Outlines 10 0 R \
             /Names << /Dests << /Names [(intro) [4 0 R /Fit]] >> >> /Dests << /end << /D [5 0 R /Fit] >> >> >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
             4 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
             5 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
             10 0 obj {outlines} endobj\n{extra}trailer << /Root 1 0 R >>\n"
        );
        Document::new(pdf.as_bytes()).unwrap()
    }

    fn item(label: &str, page: Option<usize>, children: Vec<Outline>) -> Outline {
        Outline {
            label: label.into(),
            page,
            children,
        }
    }

    #[test]
    fn entries_follow_direct_named_and_action_destinations() {
        let document = document(
            "<< /First 11 0 R >>",
            "11 0 obj << /Title (One \\200) /Dest [3 0 R /XYZ 0 0 0] /Next 12 0 R /First 13 0 R >> endobj\n\
             12 0 obj << /Title <FEFF00C9006C> /A << /S /GoTo /D /end >> >> endobj\n\
             13 0 obj << /Title (Intro) /Dest (intro) /Next 14 0 R >> endobj\n\
             14 0 obj << /Title (Web) /A << /S /URI /URI (x) >> >> endobj\n",
        );
        assert_eq!(
            document.outline(),
            [
                item(
                    "One •",
                    Some(0),
                    vec![item("Intro", Some(1), vec![]), item("Web", None, vec![])]
                ),
                item("Él", Some(2), vec![]),
            ]
        );
    }

    #[test]
    fn a_looping_outline_stops_where_it_loops() {
        let looping = document(
            "<< /First 11 0 R >>",
            "11 0 obj << /Title (A) /Next 12 0 R /First 11 0 R >> endobj\n\
             12 0 obj << /Title (B) /Next 11 0 R >> endobj\n",
        );
        assert_eq!(
            looping.outline(),
            [item("A", None, vec![]), item("B", None, vec![])]
        );
        assert!(document("<< >>", "").outline().is_empty());
    }

    #[test]
    fn text_strings_decode_each_encoding() {
        assert_eq!(text_string(b"Caf\xe9 \x84 \x18"), "Café — ˘");
        assert_eq!(text_string(b"\xEF\xBB\xBFna\xC3\xAFve"), "naïve");
        assert_eq!(
            text_string(&[0xFE, 0xFF, 0xD8, 0x35, 0xDC, 0x00]),
            "\u{1D400}"
        );
    }
}
