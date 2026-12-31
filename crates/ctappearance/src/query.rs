//! Spotlight's query language: `kMDItemFSName == "*x*"cdw && kMDItemFSContentChangeDate >= $time.today(-7)`.

use std::fmt;

/// Longer queries are refused, as are more comparisons or deeper nesting than these.
pub const MAX_LENGTH: usize = 4096;
const MAX_COMPARISONS: usize = 128;
const MAX_DEPTH: usize = 32;
const MAX_ISO: usize = 32;
const MAX_OFFSET: i64 = 1_000_000_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Predicate {
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
    Not(Box<Predicate>),
    Compare(Comparison),
}

/// `attribute` is a `kMDItem…` name, or `*` for any text attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub attribute: String,
    pub operator: Operator,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `*` and `?` are wildcards in `pattern`, and `\` takes the next character as it is.
    Text {
        pattern: String,
        flags: Flags,
    },
    Number(f64),
    Time(Time),
}

/// `c` ignores case, `d` diacritics, and `w` matches at the start of words, CamelCase breaks included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub case: bool,
    pub diacritics: bool,
    pub word: bool,
}

/// Relative times count from the moment the query starts, in local time; `Iso` keeps the text inside `$time.iso(…)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Time {
    Now(i64),
    Today(i64),
    ThisWeek(i64),
    ThisMonth(i64),
    ThisYear(i64),
    Iso(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// Characters before the error.
    pub at: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} at character {}", self.message, self.at + 1)
    }
}

impl std::error::Error for ParseError {}

impl Predicate {
    pub fn compare(attribute: &str, operator: Operator, value: Value) -> Self {
        Predicate::Compare(Comparison {
            attribute: attribute.to_owned(),
            operator,
            value,
        })
    }
}

impl Value {
    /// A text value from `flags` letters such as `"cd"`; other letters are ignored.
    pub fn text(pattern: &str, flags: &str) -> Self {
        Value::Text {
            pattern: pattern.to_owned(),
            flags: Flags {
                case: flags.contains('c'),
                diacritics: flags.contains('d'),
                word: flags.contains('w'),
            },
        }
    }
}

/// `text` with its wildcards and backslashes escaped, to match as typed inside a pattern.
pub fn escape(text: &str) -> String {
    text.chars().fold(String::new(), |mut escaped, c| {
        if matches!(c, '\\' | '*' | '?') {
            escaped.push('\\');
        }
        escaped.push(c);
        escaped
    })
}

pub fn parse(text: &str) -> Result<Predicate, ParseError> {
    if text.len() > MAX_LENGTH {
        return Err(ParseError {
            at: 0,
            message: "the query is longer than 4096 bytes",
        });
    }
    let mut parser = Parser {
        text,
        at: 0,
        comparisons: 0,
        depth: 0,
    };
    let predicate = parser.any()?;
    parser.skip_space();
    match parser.at < text.len() {
        true => Err(parser.error("expected && or ||")),
        false => Ok(predicate),
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    comparisons: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn error(&self, message: &'static str) -> ParseError {
        ParseError {
            at: self.text[..self.at].chars().count(),
            message,
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    fn eat(&mut self, token: &str) -> bool {
        self.skip_space();
        let found = self.rest().starts_with(token);
        if found {
            self.at += token.len();
        }
        found
    }

    fn expect(&mut self, token: &str, message: &'static str) -> Result<(), ParseError> {
        match self.eat(token) {
            true => Ok(()),
            false => Err(self.error(message)),
        }
    }

    fn any(&mut self) -> Result<Predicate, ParseError> {
        let mut parts = vec![self.all()?];
        while self.eat("||") {
            parts.push(self.all()?);
        }
        Ok(match parts.len() {
            1 => parts.remove(0),
            _ => Predicate::Any(parts),
        })
    }

    fn all(&mut self) -> Result<Predicate, ParseError> {
        let mut parts = vec![self.unary()?];
        while self.eat("&&") {
            parts.push(self.unary()?);
        }
        Ok(match parts.len() {
            1 => parts.remove(0),
            _ => Predicate::All(parts),
        })
    }

    fn unary(&mut self) -> Result<Predicate, ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error("the query nests deeper than 32 levels"));
        }
        let predicate = if self.eat("!") {
            Predicate::Not(Box::new(self.unary()?))
        } else if self.eat("(") {
            let inner = self.any()?;
            self.expect(")", "expected )")?;
            inner
        } else if self.eat("InRange(") {
            self.in_range()?
        } else {
            Predicate::Compare(self.comparison()?)
        };
        self.depth -= 1;
        Ok(predicate)
    }

    fn in_range(&mut self) -> Result<Predicate, ParseError> {
        let attribute = self.attribute()?;
        self.expect(",", "expected , after the attribute")?;
        let low = self.value()?;
        self.expect(",", "expected , between the bounds")?;
        let high = self.value()?;
        self.expect(")", "expected )")?;
        self.count()?;
        self.count()?;
        Ok(Predicate::All(vec![
            Predicate::compare(&attribute, Operator::GreaterOrEqual, low),
            Predicate::compare(&attribute, Operator::LessOrEqual, high),
        ]))
    }

    fn count(&mut self) -> Result<(), ParseError> {
        self.comparisons += 1;
        match self.comparisons > MAX_COMPARISONS {
            true => Err(self.error("the query has more than 128 comparisons")),
            false => Ok(()),
        }
    }

    fn comparison(&mut self) -> Result<Comparison, ParseError> {
        let attribute = self.attribute()?;
        let operator = self.operator()?;
        let value = self.value()?;
        self.count()?;
        Ok(Comparison {
            attribute,
            operator,
            value,
        })
    }

    fn attribute(&mut self) -> Result<String, ParseError> {
        self.skip_space();
        if self.eat("*") {
            return Ok("*".to_owned());
        }
        let rest = self.rest();
        let length = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(rest.len());
        if length == 0 || !rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err(self.error("expected an attribute"));
        }
        self.at += length;
        Ok(rest[..length].to_owned())
    }

    fn operator(&mut self) -> Result<Operator, ParseError> {
        const OPERATORS: [(&str, Operator); 7] = [
            ("==", Operator::Equal),
            ("!=", Operator::NotEqual),
            ("<=", Operator::LessOrEqual),
            (">=", Operator::GreaterOrEqual),
            ("<", Operator::Less),
            (">", Operator::Greater),
            ("=", Operator::Equal),
        ];
        OPERATORS
            .into_iter()
            .find(|(token, _)| self.eat(token))
            .map(|(_, operator)| operator)
            .ok_or_else(|| self.error("expected ==, !=, <, <=, > or >="))
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        self.skip_space();
        if self.eat("\"") {
            return self.quoted();
        }
        if self.eat("$time.") {
            return self.time().map(Value::Time);
        }
        let rest = self.rest();
        let length = rest
            .find(|c: char| c.is_whitespace() || "()&|!=<>\",".contains(c))
            .unwrap_or(rest.len());
        if length == 0 {
            return Err(self.error("expected a value"));
        }
        let word = &rest[..length];
        self.at += length;
        Ok(match word.parse::<f64>() {
            Ok(number) if number.is_finite() => Value::Number(number),
            _ if word.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1 => {
                Value::text(&format!("{word}\\"), "")
            }
            _ => Value::text(word, ""),
        })
    }

    fn quoted(&mut self) -> Result<Value, ParseError> {
        let mut pattern = String::new();
        let mut chars = self.rest().char_indices();
        let end = loop {
            match chars.next() {
                None => return Err(self.error("the text has no closing \"")),
                Some((at, '"')) => break at,
                Some((_, '\\')) => match chars.next() {
                    Some((_, '"')) => pattern.push('"'),
                    Some((_, c)) => {
                        pattern.push('\\');
                        pattern.push(c);
                    }
                    None => return Err(self.error("the text has no closing \"")),
                },
                Some((_, c)) => pattern.push(c),
            }
        };
        self.at += end + 1;
        let rest = self.rest();
        let flags = rest
            .find(|c: char| !"cdw".contains(c))
            .unwrap_or(rest.len());
        let value = Value::text(&pattern, &rest[..flags]);
        self.at += flags;
        Ok(value)
    }

    fn time(&mut self) -> Result<Time, ParseError> {
        if self.eat("iso(") {
            let rest = self.rest();
            let end = rest.find(')').ok_or_else(|| self.error("expected )"))?;
            let iso = &rest[..end];
            if iso.is_empty()
                || iso.len() > MAX_ISO
                || !iso
                    .chars()
                    .all(|c| c.is_ascii_digit() || "-:T.Z+".contains(c))
            {
                return Err(self.error("expected a date such as 2026-12-13"));
            }
            self.at += end + 1;
            return Ok(Time::Iso(iso.to_owned()));
        }
        let rest = self.rest();
        let length = rest
            .find(|c: char| !(c.is_ascii_lowercase() || c == '_'))
            .unwrap_or(rest.len());
        let unit: fn(i64) -> Time = match &rest[..length] {
            "now" => Time::Now,
            "today" => Time::Today,
            "yesterday" => |offset| Time::Today(offset - 1),
            "this_week" => Time::ThisWeek,
            "this_month" => Time::ThisMonth,
            "this_year" => Time::ThisYear,
            _ => {
                return Err(self.error(
                    "expected now, today, yesterday, this_week, this_month, this_year or iso",
                ));
            }
        };
        self.at += length;
        if !self.eat("(") {
            return Ok(unit(0));
        }
        self.skip_space();
        let rest = self.rest();
        let length = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '+'))
            .unwrap_or(rest.len());
        let offset = rest[..length]
            .parse::<i64>()
            .ok()
            .filter(|offset| (-MAX_OFFSET..=MAX_OFFSET).contains(offset))
            .ok_or_else(|| self.error("expected a whole number"))?;
        self.at += length;
        self.expect(")", "expected )")?;
        Ok(unit(offset))
    }
}

impl Predicate {
    // The text nests no deeper than the query it was read from: `bare` leaves out the brackets where `parse` reads the same tree without them.
    fn write(&self, f: &mut fmt::Formatter, bare: bool) -> fmt::Result {
        let (parts, with) = match self {
            Predicate::Not(inner) => {
                write!(f, "!")?;
                return inner.write(f, false);
            }
            Predicate::Compare(comparison) => return write!(f, "{comparison}"),
            Predicate::All(parts) => {
                if let [Predicate::Compare(low), Predicate::Compare(high)] = &parts[..]
                    && low.attribute == high.attribute
                    && low.operator == Operator::GreaterOrEqual
                    && high.operator == Operator::LessOrEqual
                {
                    return write!(
                        f,
                        "InRange({}, {}, {})",
                        low.attribute, low.value, high.value
                    );
                }
                (parts, "&&")
            }
            Predicate::Any(parts) => (parts, "||"),
        };
        if !bare {
            write!(f, "(")?;
        }
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                write!(f, " {with} ")?;
            }
            part.write(f, with == "||" && matches!(part, Predicate::All(_)))?;
        }
        if !bare {
            write!(f, ")")?;
        }
        Ok(())
    }
}

impl fmt::Display for Predicate {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.write(f, true)
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let operator = match self.operator {
            Operator::Equal => "==",
            Operator::NotEqual => "!=",
            Operator::Less => "<",
            Operator::LessOrEqual => "<=",
            Operator::Greater => ">",
            Operator::GreaterOrEqual => ">=",
        };
        write!(f, "{} {operator} {}", self.attribute, self.value)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Text { pattern, flags } => {
                write!(f, "\"")?;
                let mut chars = pattern.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => write!(f, "\\\"")?,
                        '\\' => match chars.next() {
                            Some('"') => write!(f, "\\\"")?,
                            Some(taken) => write!(f, "\\{taken}")?,
                            None => write!(f, "\\\\")?,
                        },
                        _ => write!(f, "{c}")?,
                    }
                }
                write!(f, "\"")?;
                for (set, letter) in [
                    (flags.case, 'c'),
                    (flags.diacritics, 'd'),
                    (flags.word, 'w'),
                ] {
                    if set {
                        write!(f, "{letter}")?;
                    }
                }
                Ok(())
            }
            Value::Number(number) => write!(f, "{number:e}"),
            Value::Time(time) => {
                let (name, offset) = match time {
                    Time::Iso(iso) => return write!(f, "$time.iso({iso})"),
                    Time::Now(offset) => ("now", *offset),
                    Time::Today(offset) if *offset < -MAX_OFFSET => ("yesterday", offset + 1),
                    Time::Today(offset) => ("today", *offset),
                    Time::ThisWeek(offset) => ("this_week", *offset),
                    Time::ThisMonth(offset) => ("this_month", *offset),
                    Time::ThisYear(offset) => ("this_year", *offset),
                };
                write!(f, "$time.{name}({offset})")
            }
        }
    }
}

#[cfg(test)]
mod tests;
