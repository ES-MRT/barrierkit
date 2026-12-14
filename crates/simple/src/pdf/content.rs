use std::rc::Rc;

use crate::pdf::lexer::{Lexer, Token, find, is_white};
use crate::pdf::object::{Dict, Object};

const MAX_OPERANDS: usize = 4096;

/// One operator of a content stream with its operands; an inline image comes as `BI` with its dictionary (keys and
/// filter names unabbreviated) and its data.
#[derive(Debug, PartialEq)]
pub(crate) enum Operation<'a> {
    Operator(&'a [u8], Vec<Object>),
    InlineImage(Dict, &'a [u8]),
}

pub(crate) struct Operations<'a> {
    lexer: Lexer<'a>,
}

impl<'a> Operations<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            lexer: Lexer::new(data),
        }
    }

    fn inline_image(&mut self) -> Option<Operation<'a>> {
        let mut dict = Dict::new();
        loop {
            match self.lexer.token()? {
                Token::Keyword(b"ID") => break,
                Token::Object(Object::Name(key)) => {
                    let value = self.lexer.object()?;
                    dict.insert(Box::from(expand_key(&key)), expand_value(value));
                }
                _ => {}
            }
        }
        let data = self.lexer.data;
        let start = (self.lexer.pos + 1).min(data.len());
        let end = inline_length(&dict)
            .and_then(|length| start.checked_add(length))
            .filter(|end| follows_ei(data, *end))
            .unwrap_or_else(|| find_ei(data, start));
        let mut lexer = Lexer::at(data, end);
        if lexer.token() == Some(Token::Keyword(b"EI")) {
            self.lexer.pos = lexer.pos;
        } else {
            self.lexer.pos = data.len();
        }
        Some(Operation::InlineImage(
            dict,
            &data[start..end.min(data.len())],
        ))
    }
}

impl<'a> Iterator for Operations<'a> {
    type Item = Operation<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut operands = Vec::new();
        loop {
            let save = self.lexer.pos;
            match self.lexer.token()? {
                Token::Keyword(b"BI") => return self.inline_image(),
                Token::Keyword(operator) => return Some(Operation::Operator(operator, operands)),
                Token::ArrayEnd | Token::DictEnd => {}
                _ => {
                    self.lexer.pos = save;
                    let operand = self.lexer.object();
                    match operand {
                        Some(operand) if operands.len() < MAX_OPERANDS => operands.push(operand),
                        Some(_) => {}
                        None => {
                            self.lexer.pos = save + 1;
                        }
                    }
                }
            }
        }
    }
}

fn expand_key(key: &[u8]) -> &[u8] {
    match key {
        b"BPC" => b"BitsPerComponent",
        b"CS" => b"ColorSpace",
        b"D" => b"Decode",
        b"DP" => b"DecodeParms",
        b"F" => b"Filter",
        b"H" => b"Height",
        b"IM" => b"ImageMask",
        b"I" => b"Interpolate",
        b"W" => b"Width",
        other => other,
    }
}

fn expand_name(name: &[u8]) -> &[u8] {
    match name {
        b"AHx" => b"ASCIIHexDecode",
        b"A85" => b"ASCII85Decode",
        b"LZW" => b"LZWDecode",
        b"Fl" => b"FlateDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        b"G" => b"DeviceGray",
        b"RGB" => b"DeviceRGB",
        b"CMYK" => b"DeviceCMYK",
        b"I" => b"Indexed",
        other => other,
    }
}

fn expand_value(value: Object) -> Object {
    match value {
        Object::Name(name) => Object::Name(Rc::from(expand_name(&name))),
        Object::Array(items) => {
            Object::Array(Rc::new(items.iter().cloned().map(expand_value).collect()))
        }
        other => other,
    }
}

fn inline_length(dict: &Dict) -> Option<usize> {
    if dict.contains_key(&b"Filter"[..]) {
        return None;
    }
    let get = |key: &[u8]| {
        dict.get(key)
            .and_then(Object::int)
            .and_then(|value| usize::try_from(value).ok())
    };
    let mask = dict.get(&b"ImageMask"[..]) == Some(&Object::Bool(true));
    let components = if mask {
        1
    } else {
        match dict.get(&b"ColorSpace"[..]).and_then(Object::name)? {
            b"DeviceGray" | b"Indexed" => 1,
            b"DeviceRGB" => 3,
            b"DeviceCMYK" => 4,
            _ => return None,
        }
    };
    let bits = if mask { 1 } else { get(b"BitsPerComponent")? };
    let row = get(b"Width")?
        .checked_mul(components)?
        .checked_mul(bits)?
        .div_ceil(8);
    row.checked_mul(get(b"Height")?)
}

fn follows_ei(data: &[u8], at: usize) -> bool {
    let mut lexer = Lexer::at(data, at);
    at <= data.len() && lexer.token() == Some(Token::Keyword(b"EI"))
}

fn find_ei(data: &[u8], start: usize) -> usize {
    let mut position = start;
    while let Some(at) = find(&data[position..], b"EI") {
        let end = position + at;
        let before = end == start || data.get(end - 1).is_some_and(|byte| is_white(*byte));
        let after = data.get(end + 2).is_none_or(|byte| is_white(*byte));
        if before && after {
            return if end > start { end - 1 } else { end };
        }
        position = end + 2;
    }
    data.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operators_carry_their_operands() {
        let operations: Vec<Operation> =
            Operations::new(b"1 0 0 RG /F1 12 Tf [(a) -20 (b)] TJ").collect();
        assert_eq!(operations.len(), 3);
        let Operation::Operator(operator, operands) = &operations[1] else {
            panic!()
        };
        assert_eq!(*operator, b"Tf");
        assert_eq!(operands.len(), 2);
    }

    #[test]
    fn an_inline_image_is_read_by_its_length_and_expanded() {
        let operations: Vec<Operation> =
            Operations::new(b"BI /W 2 /H 1 /CS /RGB /BPC 8 ID \x00EI\x01\x02\x03 EI Q").collect();
        let Operation::InlineImage(dict, data) = &operations[0] else {
            panic!()
        };
        assert_eq!(data.len(), 6);
        assert!(dict.get(&b"ColorSpace"[..]).unwrap().is_name(b"DeviceRGB"));
        assert_eq!(operations[1], Operation::Operator(b"Q", vec![]));
    }

    #[test]
    fn a_filtered_inline_image_ends_at_a_free_standing_ei() {
        let operations: Vec<Operation> = Operations::new(b"BI /F /AHx ID 00ff> EI Q").collect();
        let Operation::InlineImage(_, data) = &operations[0] else {
            panic!()
        };
        assert_eq!(*data, b"00ff>");
    }

    #[test]
    fn an_inline_image_whose_size_wraps_ends_at_ei() {
        let operations: Vec<Operation> =
            Operations::new(b"BI /W 4294967295 /H 4294967297 /CS /G /BPC 8 ID EI Q").collect();
        assert_eq!(operations.len(), 2);
        assert_eq!(operations[1], Operation::Operator(b"Q", vec![]));
    }

    #[test]
    fn garbage_ends_without_looping() {
        let garbage: Vec<u8> = (0..2000u32).map(|index| (index * 31 % 256) as u8).collect();
        assert!(Operations::new(&garbage).count() < 4000);
    }
}
