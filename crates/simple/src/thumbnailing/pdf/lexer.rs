use std::rc::Rc;

use crate::thumbnailing::pdf::limits::MAX_NESTING;
use crate::thumbnailing::pdf::object::{Dict, Object, Stream};

#[derive(Debug, PartialEq)]
pub(crate) enum Token<'a> {
    Object(Object),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    Keyword(&'a [u8]),
}

pub(crate) struct Lexer<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

pub(crate) fn is_white(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | b'\0')
}

pub(crate) fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn is_regular(byte: u8) -> bool {
    !is_white(byte) && !is_delimiter(byte)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl<'a> Lexer<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn at(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    pub fn skip_white(&mut self) {
        while let Some(byte) = self.peek() {
            if is_white(byte) {
                self.pos += 1;
            } else if byte == b'%' {
                while let Some(byte) = self.peek() {
                    if byte == b'\r' || byte == b'\n' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn regular_run(&mut self) -> &'a [u8] {
        let start = self.pos;
        while self.peek().is_some_and(is_regular) {
            self.pos += 1;
        }
        &self.data[start..self.pos]
    }

    pub fn token(&mut self) -> Option<Token<'a>> {
        self.skip_white();
        while self.peek() == Some(b')')
            || (self.peek() == Some(b'>') && self.data.get(self.pos + 1) != Some(&b'>'))
        {
            self.pos += 1;
            self.skip_white();
        }
        let byte = self.peek()?;
        match byte {
            b'[' => {
                self.pos += 1;
                Some(Token::ArrayStart)
            }
            b']' => {
                self.pos += 1;
                Some(Token::ArrayEnd)
            }
            b'{' | b'}' => {
                self.pos += 1;
                Some(Token::Keyword(&self.data[self.pos - 1..self.pos]))
            }
            b'<' if self.data.get(self.pos + 1) == Some(&b'<') => {
                self.pos += 2;
                Some(Token::DictStart)
            }
            b'>' if self.data.get(self.pos + 1) == Some(&b'>') => {
                self.pos += 2;
                Some(Token::DictEnd)
            }
            b'<' => Some(Token::Object(Object::String(self.hex_string().into()))),
            b'(' => Some(Token::Object(Object::String(self.literal_string().into()))),
            b'/' => {
                self.pos += 1;
                Some(Token::Object(Object::Name(self.name().into())))
            }
            _ => {
                let word = self.regular_run();
                Some(number(word).unwrap_or(match word {
                    b"true" => Token::Object(Object::Bool(true)),
                    b"false" => Token::Object(Object::Bool(false)),
                    b"null" => Token::Object(Object::Null),
                    _ => Token::Keyword(word),
                }))
            }
        }
    }

    fn name(&mut self) -> Vec<u8> {
        let raw = self.regular_run();
        let mut name = Vec::with_capacity(raw.len());
        let mut index = 0;
        while let Some(&byte) = raw.get(index) {
            let escaped = (byte == b'#')
                .then(|| {
                    Some(hex_value(*raw.get(index + 1)?)? << 4 | hex_value(*raw.get(index + 2)?)?)
                })
                .flatten();
            match escaped {
                Some(value) => {
                    name.push(value);
                    index += 3;
                }
                None => {
                    name.push(byte);
                    index += 1;
                }
            }
        }
        name
    }

    fn hex_string(&mut self) -> Vec<u8> {
        self.pos += 1;
        let mut bytes = Vec::new();
        let mut high: Option<u8> = None;
        while let Some(byte) = self.peek() {
            self.pos += 1;
            if byte == b'>' {
                break;
            }
            if let Some(value) = hex_value(byte) {
                match high.take() {
                    Some(first) => bytes.push(first << 4 | value),
                    None => high = Some(value),
                }
            }
        }
        if let Some(first) = high {
            bytes.push(first << 4);
        }
        bytes
    }

    fn literal_string(&mut self) -> Vec<u8> {
        self.pos += 1;
        let mut bytes = Vec::new();
        let mut depth = 1usize;
        while let Some(byte) = self.peek() {
            self.pos += 1;
            match byte {
                b'(' => {
                    depth += 1;
                    bytes.push(byte);
                }
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    bytes.push(byte);
                }
                b'\\' => self.escape(&mut bytes),
                b'\r' => {
                    if self.peek() == Some(b'\n') {
                        self.pos += 1;
                    }
                    bytes.push(b'\n');
                }
                _ => bytes.push(byte),
            }
        }
        bytes
    }

    fn escape(&mut self, bytes: &mut Vec<u8>) {
        let Some(byte) = self.peek() else {
            return;
        };
        self.pos += 1;
        match byte {
            b'n' => bytes.push(b'\n'),
            b'r' => bytes.push(b'\r'),
            b't' => bytes.push(b'\t'),
            b'b' => bytes.push(8),
            b'f' => bytes.push(12),
            b'\r' => {
                if self.peek() == Some(b'\n') {
                    self.pos += 1;
                }
            }
            b'\n' => {}
            b'0'..=b'7' => {
                let mut value = u32::from(byte - b'0');
                for _ in 0..2 {
                    match self.peek() {
                        Some(digit @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(digit - b'0');
                            self.pos += 1;
                        }
                        _ => break,
                    }
                }
                bytes.push(value as u8);
            }
            _ => bytes.push(byte),
        }
    }

    /// The next object, with `N G R` read as a reference; None at the end or on a token that starts no object.
    pub fn object(&mut self) -> Option<Object> {
        self.object_at_depth(0)
    }

    fn object_at_depth(&mut self, depth: usize) -> Option<Object> {
        if depth > MAX_NESTING {
            return None;
        }
        match self.token()? {
            Token::Object(Object::Int(number)) => {
                Some(self.reference(number).unwrap_or(Object::Int(number)))
            }
            Token::Object(object) => Some(object),
            Token::ArrayStart => {
                let mut items = Vec::new();
                loop {
                    let save = self.pos;
                    match self.token() {
                        None | Some(Token::ArrayEnd) => break,
                        Some(Token::DictEnd) => continue,
                        Some(_) => {
                            self.pos = save;
                            match self.object_at_depth(depth + 1) {
                                Some(item) => items.push(item),
                                None => break,
                            }
                        }
                    }
                }
                Some(Object::Array(Rc::new(items)))
            }
            Token::DictStart => Some(Object::Dict(Rc::new(self.dict_body(depth)))),
            Token::Keyword(_) | Token::ArrayEnd | Token::DictEnd => None,
        }
    }

    pub fn dict_body(&mut self, depth: usize) -> Dict {
        let mut dict = Dict::new();
        loop {
            match self.token() {
                Some(Token::Object(Object::Name(key))) => {
                    let save = self.pos;
                    if matches!(self.token(), Some(Token::DictEnd) | None) {
                        break;
                    }
                    self.pos = save;
                    if let Some(value) = self.object_at_depth(depth + 1)
                        && value != Object::Null
                    {
                        dict.insert(Box::from(&key[..]), value);
                    }
                }
                None | Some(Token::DictEnd) => break,
                Some(Token::Keyword(b"stream" | b"endobj")) => {
                    self.pos -= 6;
                    break;
                }
                Some(_) => {}
            }
        }
        dict
    }

    fn reference(&mut self, number: i64) -> Option<Object> {
        let save = self.pos;
        let found = (|| {
            let Some(Token::Object(Object::Int(generation))) = self.token() else {
                return None;
            };
            let Some(Token::Keyword(b"R")) = self.token() else {
                return None;
            };
            Some(Object::Ref(
                u32::try_from(number).ok()?,
                u16::try_from(generation).ok()?,
            ))
        })();
        if found.is_none() {
            self.pos = save;
        }
        found
    }

    /// An indirect object `N G obj … endobj` at the current position; a stream's length comes from its `/Length`,
    /// checked against `endstream`, or from `length` for an indirect one.
    pub fn indirect(
        &mut self,
        length: &dyn Fn(u32) -> Option<usize>,
    ) -> Option<(u32, u16, Object)> {
        let Some(Token::Object(Object::Int(number))) = self.token() else {
            return None;
        };
        let Some(Token::Object(Object::Int(generation))) = self.token() else {
            return None;
        };
        if self.token() != Some(Token::Keyword(b"obj")) {
            return None;
        }
        let object = self.object().unwrap_or(Object::Null);
        let save = self.pos;
        let object = match (self.token(), object) {
            (Some(Token::Keyword(b"stream")), Object::Dict(dict)) => {
                let dict = Rc::try_unwrap(dict).unwrap_or_else(|shared| (*shared).clone());
                Object::Stream(Rc::new(self.stream_data(dict, length)))
            }
            (_, object) => {
                self.pos = save;
                object
            }
        };
        Some((
            u32::try_from(number).ok()?,
            u16::try_from(generation).ok()?,
            object,
        ))
    }

    fn stream_data(&mut self, dict: Dict, length: &dyn Fn(u32) -> Option<usize>) -> Stream {
        if self.peek() == Some(b'\r') {
            self.pos += 1;
        }
        if self.peek() == Some(b'\n') {
            self.pos += 1;
        }
        let start = self.pos.min(self.data.len());
        let declared = match dict.get(&b"Length"[..]) {
            Some(Object::Ref(number, _)) => length(*number),
            Some(object) => object.int().and_then(|value| usize::try_from(value).ok()),
            None => None,
        };
        let end = declared
            .and_then(|length| start.checked_add(length))
            .filter(|end| ends_stream(self.data, *end))
            .unwrap_or_else(|| scan_endstream(self.data, start));
        self.pos = end;
        if self.token() != Some(Token::Keyword(b"endstream")) {
            self.pos = end;
        }
        Stream {
            dict,
            data: self.data[start..end].to_vec(),
        }
    }
}

fn ends_stream(data: &[u8], end: usize) -> bool {
    let mut lexer = Lexer::at(data, end);
    end <= data.len() && {
        lexer.skip_white();
        data.get(lexer.pos..)
            .is_some_and(|rest| rest.starts_with(b"endstream"))
    }
}

fn scan_endstream(data: &[u8], start: usize) -> usize {
    let found = find(&data[start..], b"endstream").map_or(data.len(), |at| start + at);
    let mut end = found;
    if end > start && data[end - 1] == b'\n' {
        end -= 1;
    }
    if end > start && data[end - 1] == b'\r' {
        end -= 1;
    }
    end
}

pub(crate) fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

pub(crate) fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

fn number(word: &[u8]) -> Option<Token<'static>> {
    let text = std::str::from_utf8(word).ok()?;
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.'))
        || text.is_empty()
    {
        return None;
    }
    if let Ok(value) = text.parse::<i64>() {
        return Some(Token::Object(Object::Int(value)));
    }
    let real = text.trim_start_matches('+');
    // Some writers emit "--5" or "5-"; read them as their digits, as viewers do.
    let real = if real.starts_with("--") {
        &real[1..]
    } else {
        real
    };
    let cleaned: String = real
        .char_indices()
        .filter(|(index, char)| *char != '-' || *index == 0)
        .map(|(_, char)| char)
        .collect();
    let value = if cleaned == "-" || cleaned == "." || cleaned == "-." {
        0.0
    } else {
        cleaned.parse::<f64>().ok()?
    };
    Some(Token::Object(Object::Real(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &[u8]) -> Object {
        Lexer::new(text).object().unwrap()
    }

    #[test]
    fn literal_strings_keep_balanced_parentheses_and_escapes() {
        assert_eq!(parse(b"(a(b)c\\)\\101\\n)").string().unwrap(), b"a(b)c)A\n");
    }

    #[test]
    fn hex_strings_pad_an_odd_digit() {
        assert_eq!(parse(b"<48 65 6>").string().unwrap(), b"He`");
    }

    #[test]
    fn names_decode_hash_escapes() {
        assert_eq!(parse(b"/A#20B").name().unwrap(), b"A B");
    }

    #[test]
    fn two_integers_and_r_are_a_reference() {
        let array = parse(b"[1 0 R 2 3]");
        assert_eq!(
            array.array().unwrap(),
            &[Object::Ref(1, 0), Object::Int(2), Object::Int(3)]
        );
    }

    #[test]
    fn dictionaries_nest_and_drop_null_values() {
        let dict = parse(b"<< /A << /B 1.5 >> /C null /D -.5 >>");
        let dict = dict.dict().unwrap();
        assert_eq!(dict.len(), 2);
        assert_eq!(dict.get(&b"D"[..]), Some(&Object::Real(-0.5)));
    }

    #[test]
    fn a_stream_with_a_wrong_length_ends_at_endstream() {
        let mut lexer = Lexer::new(b"4 0 obj << /Length 99 >> stream\nabc\nendstream endobj");
        let (number, _, object) = lexer.indirect(&|_| None).unwrap();
        assert_eq!(number, 4);
        assert_eq!(object.stream().unwrap().data, b"abc");
    }

    #[test]
    fn an_indirect_length_is_looked_up() {
        let mut lexer = Lexer::new(b"1 0 obj << /Length 2 0 R >> stream\nab endstream\nendobj");
        let (_, _, object) = lexer.indirect(&|_| Some(2)).unwrap();
        assert_eq!(object.stream().unwrap().data, b"ab");
    }

    #[test]
    fn deep_nesting_stops_without_overflow() {
        let deep = vec![b'['; 100_000];
        let _ = Lexer::new(&deep).object();
    }

    #[test]
    fn malformed_numbers_do_not_panic() {
        for text in [&b"--5"[..], b"5-", b"-", b".", b"1e5", b"+.3"] {
            let _ = Lexer::new(text).object();
        }
    }
}
