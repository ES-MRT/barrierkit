use std::collections::HashMap;
use std::rc::Rc;

use crate::pdf::cmap::CMap;
use crate::pdf::content::{Operation, Operations};
use crate::pdf::encoding::{self, unicode};
use crate::pdf::file::File;
use crate::pdf::filter::decode;
use crate::pdf::limits::{MAX_DECODED_PER_FILE, MAX_FORM_DEPTH, MAX_OPERATORS};
use crate::pdf::object::{Dict, Object, Stream};
use crate::pdf::{Error, PageNode};

const WORD_GAP: f64 = -200.0;
const SAME_LINE: f64 = 0.5;
const CODES_PER_CHECK: usize = 1024;

/// How a font's string bytes become Unicode text (§9.10).
pub(crate) struct TextFont {
    to_unicode: Option<CMap>,
    composite: Option<CMap>,
    // The text of each code of a simple font by its glyph name; empty for a name that has none.
    named: Vec<String>,
}

impl TextFont {
    pub fn load(file: &File, dict: &Dict, decoded: &mut Budget) -> Self {
        let cmap = |key: &[u8], decoded: &mut Budget| {
            let stream = file.get(dict, key)?.stream()?.clone();
            Some(CMap::parse(&decoded.decode(file, &stream)?))
        };
        let to_unicode = cmap(b"ToUnicode", decoded);
        if file
            .get(dict, b"Subtype")
            .is_some_and(|kind| kind.is_name(b"Type0"))
        {
            let composite = cmap(b"Encoding", decoded).unwrap_or_else(CMap::identity);
            return Self {
                to_unicode,
                composite: Some(composite),
                named: Vec::new(),
            };
        }
        let encoding = file.get(dict, b"Encoding");
        let mut names = encoding::names(
            encoding
                .as_ref()
                .and_then(|encoding| encoding::base(file, encoding))
                .unwrap_or(&encoding::STANDARD),
        );
        if let Some(encoding) = &encoding {
            encoding::apply_differences(file, encoding, &mut names);
        }
        Self {
            to_unicode,
            composite: None,
            named: names
                .iter()
                .map(|name| unicode(name.as_deref()?.as_bytes()))
                .map(|char| char.map(String::from).unwrap_or_default())
                .collect(),
        }
    }

    fn decode(&self, file: &File, bytes: &[u8], text: &mut Text) {
        let mut rest = bytes;
        let mut codes = 0usize;
        while !rest.is_empty() && !text.full() {
            // Codes that map to no text never fill it.
            if codes.is_multiple_of(CODES_PER_CHECK) && file.in_time().is_err() {
                return;
            }
            codes += 1;
            let length = self
                .composite
                .as_ref()
                .map_or(1, |cmap| cmap.code_length(rest).min(rest.len()));
            let code = rest[..length]
                .iter()
                .fold(0u32, |code, byte| code << 8 | u32::from(*byte));
            rest = &rest[length..];
            text.push_str(self.unicode(code));
        }
    }

    /// The text of one character code: its `ToUnicode` entry, else the Unicode value of its glyph name.
    pub fn unicode(&self, code: u32) -> &str {
        self.to_unicode
            .as_ref()
            .and_then(|cmap| cmap.unicode.get(&code))
            .or_else(|| self.named.get(code as usize))
            .map_or("", String::as_str)
    }
}

/// The decoded bytes a text run may still read, so a stream decoded again and again cannot run forever.
pub(crate) struct Budget(pub usize);

impl Budget {
    pub fn decode(&mut self, file: &File, stream: &Stream) -> Option<Vec<u8>> {
        if self.0 == 0 {
            return None;
        }
        let data = match decode(&stream.dict, &stream.data, Some(file)) {
            Ok(data) => data,
            Err(Error::Limit(_)) => {
                self.0 = 0;
                return None;
            }
            Err(_) => return None,
        };
        self.0 = self.0.saturating_sub(data.len().max(1));
        Some(data)
    }
}

/// The text gathered so far: words split by one space, lines by one newline, at most `max_bytes` of UTF-8.
struct Text {
    out: String,
    max_bytes: usize,
}

impl Text {
    fn full(&self) -> bool {
        self.out.len() >= self.max_bytes
    }

    fn push(&mut self, char: char) {
        if self.out.len() + char.len_utf8() <= self.max_bytes {
            self.out.push(char);
        } else {
            self.max_bytes = self.out.len();
        }
    }

    fn push_str(&mut self, text: &str) {
        text.chars().for_each(|char| self.push(char));
    }

    fn separate(&mut self, separator: char) {
        match self.out.chars().last() {
            None | Some('\n') => {}
            Some(' ') if separator == '\n' => {
                self.out.pop();
                self.push('\n');
            }
            Some(' ') => {}
            Some(_) => self.push(separator),
        }
    }
}

struct Extractor<'f> {
    file: &'f File<'f>,
    fonts: HashMap<u32, Option<Rc<TextFont>>>,
    operators: u64,
    decoded: Budget,
    text: Text,
}

/// Where the text of a content stream stands: the y of its line, the separator a move asked for.
struct Run {
    resources: Object,
    font: Option<Rc<TextFont>>,
    line_y: f64,
    scale_y: f64,
    shown_y: Option<f64>,
    pending: Option<char>,
}

impl Run {
    fn new(resources: Object) -> Self {
        Self {
            resources,
            font: None,
            line_y: 0.0,
            scale_y: 1.0,
            shown_y: None,
            pending: None,
        }
    }

    fn ask(&mut self, separator: char) {
        if self.pending != Some('\n') {
            self.pending = Some(separator);
        }
    }
}

pub(crate) fn extract(file: &File, pages: &[PageNode], max_bytes: usize) -> String {
    file.restart_clock();
    let mut extractor = Extractor {
        file,
        fonts: HashMap::new(),
        operators: 0,
        decoded: Budget(MAX_DECODED_PER_FILE),
        text: Text {
            out: String::new(),
            max_bytes,
        },
    };
    for page in pages {
        if extractor.stopped() {
            break;
        }
        extractor.text.separate('\n');
        let mut content = Vec::new();
        let streams = match file.get(&page.dict, b"Contents") {
            Some(Object::Array(items)) => items.iter().map(|item| file.resolve(item)).collect(),
            Some(single) => vec![single],
            None => Vec::new(),
        };
        for stream in streams.iter().filter_map(Object::stream) {
            if let Some(data) = extractor.decoded.decode(file, stream) {
                content.extend_from_slice(&data);
                content.push(b'\n');
            }
        }
        extractor.run(&content, &mut Run::new(page.resources.clone()), 0);
    }
    extractor.text.out
}

impl Extractor<'_> {
    fn stopped(&self) -> bool {
        self.text.full()
            || self.operators > MAX_OPERATORS
            || self.decoded.0 == 0
            || self.file.in_time().is_err()
    }

    fn run(&mut self, content: &[u8], run: &mut Run, depth: usize) {
        for operation in Operations::new(content) {
            self.operators += 1;
            if self.stopped() {
                return;
            }
            if let Operation::Operator(operator, operands) = operation {
                self.operate(operator, &operands, run, depth);
            }
        }
    }

    fn operate(&mut self, operator: &[u8], operands: &[Object], run: &mut Run, depth: usize) {
        let number = |index: usize| operands.get(index).and_then(Object::number);
        match operator {
            b"BT" => {
                run.line_y = 0.0;
                run.scale_y = 1.0;
                run.ask(' ');
            }
            b"Tf" => {
                run.font = operands
                    .first()
                    .and_then(Object::name)
                    .and_then(|name| self.font(&run.resources, name));
            }
            b"Td" | b"TD" => {
                run.line_y += number(1).unwrap_or(0.0) * run.scale_y;
                run.ask(' ');
            }
            b"Tm" => {
                run.scale_y = number(3).unwrap_or(1.0);
                run.line_y = number(5).unwrap_or(0.0);
                run.ask(' ');
            }
            b"T*" => run.ask('\n'),
            b"Tj" => self.show(operands.last(), run),
            b"'" | b"\"" => {
                run.ask('\n');
                self.show(operands.last(), run);
            }
            b"TJ" => {
                for item in operands.last().and_then(Object::array).unwrap_or_default() {
                    match item.number() {
                        Some(gap) if gap < WORD_GAP => run.ask(' '),
                        Some(_) => {}
                        None => self.show(Some(item), run),
                    }
                }
            }
            b"Do" => {
                if let Some(name) = operands.first().and_then(Object::name) {
                    self.form(name, run, depth);
                }
            }
            _ => {}
        }
    }

    fn show(&mut self, string: Option<&Object>, run: &mut Run) {
        let (Some(bytes), Some(font)) = (string.and_then(Object::string), run.font.clone()) else {
            return;
        };
        if run
            .shown_y
            .is_some_and(|y| (y - run.line_y).abs() > SAME_LINE)
        {
            run.ask('\n');
        }
        if let Some(separator) = run.pending.take() {
            self.text.separate(separator);
        }
        run.shown_y = Some(run.line_y);
        font.decode(self.file, bytes, &mut self.text);
    }

    fn resource(&self, resources: &Object, category: &[u8], name: &[u8]) -> Option<Object> {
        let resources = self.file.resolve(resources);
        let category = self.file.get(resources.dict()?, category)?;
        category.dict()?.get(name).cloned()
    }

    fn font(&mut self, resources: &Object, name: &[u8]) -> Option<Rc<TextFont>> {
        let object = self.resource(resources, b"Font", name)?;
        let load = |extractor: &mut Self, object: &Object| {
            let dict = extractor.file.resolve(object);
            Some(Rc::new(TextFont::load(
                extractor.file,
                dict.dict()?,
                &mut extractor.decoded,
            )))
        };
        let Object::Ref(number, _) = object else {
            return load(self, &object);
        };
        if let Some(found) = self.fonts.get(&number) {
            return found.clone();
        }
        let font = load(self, &object);
        self.fonts.insert(number, font.clone());
        font
    }

    fn form(&mut self, name: &[u8], run: &mut Run, depth: usize) {
        if depth >= MAX_FORM_DEPTH {
            return;
        }
        let Some(object) = self.resource(&run.resources, b"XObject", name) else {
            return;
        };
        let object = self.file.resolve(&object);
        let Some(stream) = object.stream() else {
            return;
        };
        if !self
            .file
            .get(&stream.dict, b"Subtype")
            .is_some_and(|kind| kind.is_name(b"Form"))
        {
            return;
        }
        let Some(content) = self.decoded.decode(self.file, stream) else {
            return;
        };
        let resources = self
            .file
            .get(&stream.dict, b"Resources")
            .unwrap_or_else(|| run.resources.clone());
        let mut inner = Run::new(resources);
        inner.font = run.font.clone();
        self.run(&content, &mut inner, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use crate::pdf::Document;

    const TEXT: &[u8] = include_bytes!("../../fixtures/text.pdf");

    fn page(content: &str, fonts: &str, extra: &str) -> Vec<u8> {
        format!(
            "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources 10 0 R >> endobj\n\
             9 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources 10 0 R >> endobj\n\
             10 0 obj << /Font << {fonts} >> /XObject << /X 7 0 R >> >> endobj\n\
             4 0 obj << /Length {} >> stream\n{content}\nendstream endobj\n{extra}trailer << /Root 1 0 R >>\n",
            content.len()
        )
        .into_bytes()
    }

    #[test]
    fn text_follows_to_unicode_differences_kerning_and_lines_on_every_page() {
        let to_unicode = "1 begincodespacerange <0000> <FFFF> endcodespacerange \
            2 beginbfchar <0001> <0048> <0002> <00660069> endbfchar \
            1 beginbfrange <0003> <0004> [<0065> <D835DC00>] endbfrange";
        let pdf = page(
            "BT /F1 12 Tf 10 700 Td <00010003> Tj [<0002>] TJ 0 -14 Td <0004> Tj ET \
             BT /F2 12 Tf 10 600 Td [(a) -50 (b) -500 (c)] TJ (d) ' ET /X Do",
            "/F1 5 0 R /F2 6 0 R",
            &format!(
                "5 0 obj << /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /ToUnicode 8 0 R >> endobj\n\
                 6 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [97 /eacute /Euro] >> >> endobj\n\
                 7 0 obj << /Subtype /Form /Resources << /XObject << /X 7 0 R >> >> /Length 6 >> stream\n/X Do\nendstream endobj\n\
                 8 0 obj << /Length {} >> stream\n{to_unicode}\nendstream endobj\n",
                to_unicode.len()
            ),
        );
        let document = Document::new(&pdf).unwrap();
        let page_text = "Hefi\n\u{1D400}\n\u{e9}\u{20ac} c\nd";
        assert_eq!(
            document.text(usize::MAX),
            format!("{page_text}\n{page_text}")
        );
        assert_eq!(document.text(7), "Hefi\n");
        assert_eq!(Document::new(TEXT).unwrap().text(usize::MAX), "Hi\nMM");
    }

    #[test]
    fn truncated_and_garbled_files_give_an_error_or_some_text() {
        for length in (0..TEXT.len()).step_by(7) {
            if let Ok(document) = Document::new(&TEXT[..length]) {
                assert!(document.text(64).len() <= 64);
            }
        }
        let garbled = String::from_utf8_lossy(TEXT).replace(
            "(Hi) Tj",
            "(Hi) Tj [(x) 1e999 (y) <> -1e999] TJ /F9 Tf (z) Tj",
        );
        assert!(
            Document::new(garbled.as_bytes())
                .unwrap()
                .text(64)
                .starts_with("Hi")
        );
    }
}
