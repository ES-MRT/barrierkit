use crate::text::Sink;

const SKIPPED_ELEMENTS: [&str; 4] = ["script", "style", "head", "template"];
const BREAKING_ELEMENTS: [&str; 15] = [
    "p", "br", "div", "li", "tr", "td", "th", "h1", "h2", "h3", "h4", "h5", "h6", "title", "hr",
];
const MAX_GROUPS: usize = 256;
const SKIPPED_DESTINATIONS: [&str; 12] = [
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "pict",
    "object",
    "themedata",
    "datastore",
    "latentstyles",
    "listtable",
    "listoverridetable",
    "generator",
];

// HTML's names for U+00A0 to U+00FF, in order.
const LATIN_1: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn \
    sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde \
    Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde \
    Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil \
    egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave \
    uacute ucirc uuml yacute thorn yuml";
// `&` to the `;` of the longest name or number.
const MAX_ENTITY: usize = 11;
// Windows-1252 where it differs from Latin-1, 0x80 to 0x9F; its five holes stay control characters.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

// shortcut: whatever `\ansicpg` says; read its code page when a Cyrillic or Greek RTF from before `\u` matters.
fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

pub fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let Some(number) = name.strip_prefix('#') else {
                let index = LATIN_1.split(' ').position(|latin| latin == name)?;
                return char::from_u32(0xA0 + index as u32);
            };
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

pub fn html(text: &str, sink: &mut Sink) {
    let mut rest = text;
    let mut skipping: Option<&str> = None;
    while !rest.is_empty() && !sink.full() {
        let next = rest.find(['<', '&']).unwrap_or(rest.len());
        if skipping.is_none() {
            sink.push_str(&rest[..next]);
        }
        rest = &rest[next..];
        if let Some(after) = rest.strip_prefix('&') {
            let end = after.bytes().take(MAX_ENTITY).position(|byte| byte == b';');
            match end.and_then(|end| entity(&after[..end])) {
                Some(c) if skipping.is_none() => sink.push(c),
                _ if skipping.is_none() => sink.push('&'),
                _ => {}
            }
            rest = match (end, end.and_then(|end| entity(&after[..end]))) {
                (Some(end), Some(_)) => &after[end + 1..],
                _ => after,
            };
            continue;
        }
        let Some(tag) = rest.strip_prefix('<') else {
            break;
        };
        if let Some(comment) = tag.strip_prefix("!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let end = tag.find('>').unwrap_or(tag.len());
        let inside = &tag[..end];
        rest = tag.get(end + 1..).unwrap_or("");
        let closing = inside.starts_with('/');
        let name: String = inside
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        // A `<body>` in a string of a script is no tag.
        if !closing && !inside.ends_with('/') && ["script", "style"].contains(&name.as_str()) {
            let is_end = |at: &usize| {
                let tag = rest.as_bytes()[at + 2..].get(..name.len());
                tag.is_some_and(|tag| tag.eq_ignore_ascii_case(name.as_bytes()))
            };
            let end = rest.match_indices("</").map(|(at, _)| at).find(is_end);
            rest = end.map_or("", |end| &rest[end..]);
        }
        match (skipping, closing) {
            (Some(skipped), true) if skipped == name => skipping = None,
            // HTML lets `</head>` be left out.
            (Some("head"), false) if name == "body" => skipping = None,
            (Some(_), _) => {}
            (None, false) if !inside.ends_with('/') => {
                skipping = SKIPPED_ELEMENTS
                    .iter()
                    .find(|skipped| **skipped == name)
                    .copied();
            }
            _ => {}
        }
        if BREAKING_ELEMENTS.contains(&name.as_str()) {
            sink.separate('\n');
        }
    }
}

pub fn markdown(text: &str, sink: &mut Sink) {
    let mut linkless = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](")
        && let Some(end) = rest[at..].find(')')
    {
        linkless.push_str(&rest[..at + 1]);
        rest = &rest[at + end + 1..];
    }
    linkless.push_str(rest);
    html(&linkless, sink);
}

pub fn rtf(bytes: &[u8], sink: &mut Sink) {
    let mut skipped_depth: Option<usize> = None;
    let mut depth = 0usize;
    let mut skip_after_unicode = 1usize;
    let mut pending_skip = 0usize;
    let mut at = 0;
    let mut group_start = false;
    while at < bytes.len() && !sink.full() {
        let byte = bytes[at];
        at += 1;
        match byte {
            b'{' => {
                depth += 1;
                group_start = true;
                if depth > MAX_GROUPS {
                    return;
                }
                continue;
            }
            b'}' => {
                if skipped_depth == Some(depth) {
                    skipped_depth = None;
                }
                depth = depth.saturating_sub(1);
            }
            b'\\' => {
                let word_end = bytes[at..]
                    .iter()
                    .position(|b| !b.is_ascii_alphabetic())
                    .map_or(bytes.len(), |end| at + end);
                let word = std::str::from_utf8(&bytes[at..word_end]).unwrap_or("");
                if word.is_empty() {
                    let Some(&symbol) = bytes.get(at) else { return };
                    at += 1;
                    match symbol {
                        b'\'' => {
                            let hex = bytes
                                .get(at..at + 2)
                                .and_then(|hex| std::str::from_utf8(hex).ok());
                            at += 2;
                            if let Some(value) =
                                hex.and_then(|hex| u8::from_str_radix(hex, 16).ok())
                                && skipped_depth.is_none()
                            {
                                match pending_skip {
                                    0 => sink.push(windows_1252(value)),
                                    _ => pending_skip -= 1,
                                }
                            }
                        }
                        b'*' => {
                            if group_start && skipped_depth.is_none() {
                                skipped_depth = Some(depth);
                            }
                        }
                        b'\\' | b'{' | b'}' if skipped_depth.is_none() => {
                            sink.push(char::from(symbol))
                        }
                        b'~' if skipped_depth.is_none() => sink.push(' '),
                        // A backslash before a line break is a paragraph break, as Cocoa's RTF writes it.
                        b'\n' | b'\r' if skipped_depth.is_none() => sink.push('\n'),
                        _ => {}
                    }
                    group_start = false;
                    continue;
                }
                at = word_end;
                let digits_end = bytes[at..]
                    .iter()
                    .enumerate()
                    .position(|(offset, b)| !(b.is_ascii_digit() || (offset == 0 && *b == b'-')))
                    .map_or(bytes.len(), |end| at + end);
                let parameter: Option<i64> = std::str::from_utf8(&bytes[at..digits_end])
                    .ok()
                    .and_then(|digits| digits.parse().ok());
                at = digits_end;
                if bytes.get(at) == Some(&b' ') {
                    at += 1;
                }
                if group_start && SKIPPED_DESTINATIONS.contains(&word) && skipped_depth.is_none() {
                    skipped_depth = Some(depth);
                }
                group_start = false;
                if skipped_depth.is_some() {
                    continue;
                }
                match word {
                    "par" | "line" | "sect" | "page" | "row" => sink.separate('\n'),
                    "tab" => sink.push('\t'),
                    "cell" => sink.separate(' '),
                    "uc" => skip_after_unicode = parameter.unwrap_or(1).clamp(0, 4) as usize,
                    "u" => {
                        let code = parameter.unwrap_or(0);
                        let code = if code < 0 { code + 65_536 } else { code };
                        sink.push(
                            char::from_u32(code as u32).unwrap_or(char::REPLACEMENT_CHARACTER),
                        );
                        pending_skip = skip_after_unicode;
                    }
                    _ => {}
                }
                continue;
            }
            b'\r' | b'\n' => {}
            _ if skipped_depth.is_none() => match pending_skip {
                0 => sink.push(windows_1252(byte)),
                _ => pending_skip -= 1,
            },
            _ => {}
        }
        group_start = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(convert: fn(&str, &mut Sink), input: &str) -> String {
        let mut sink = Sink::new();
        convert(input, &mut sink);
        sink.text
    }

    #[test]
    fn html_and_markdown_keep_the_words_and_drop_markup_scripts_and_links() {
        assert_eq!(
            run(
                html,
                "<html><head><title>T</title><style>p{}</style></head><body><p>Caf&eacute; &amp; cr&#232;me<br/>x&#x41;<script>var q</script> end<!-- hid --></p>"
            ),
            "Café & crème\nxA end\n"
        );
        assert_eq!(
            run(
                markdown,
                "# Title\nSee [the docs](https://example.com/zz) *now*"
            ),
            "# Title\nSee [the docs] *now*"
        );
        assert_eq!(run(html, "a<p unclosed"), "a\n");
        assert_eq!(
            run(
                html,
                "<head><title>T</title><body>Espa&ntilde;a &yuml;&nope; &"
            ),
            "España ÿ&nope; &"
        );
        assert_eq!(
            run(
                html,
                "<head><script>write('<body>') // no</SCRIPT></head><body>Hola"
            ),
            "Hola"
        );
        assert_eq!(run(markdown, "[a](b) [c](d"), "[a] [c](d");
    }

    #[test]
    fn ampersands_and_links_without_an_end_are_read_in_one_pass() {
        let started = std::time::Instant::now();
        run(html, &format!("<style>{}", "&".repeat(1 << 21)));
        run(markdown, &"](".repeat(1 << 20));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn rtf_keeps_text_unicode_and_escapes_and_skips_destinations() {
        let mut sink = Sink::new();
        rtf(
            br"{\rtf1\ansi{\fonttbl{\f0 Helvetica;}}{\*\generator Word;}\f0 Caf\'e9 \u8364? and \{x\}\par Line two}",
            &mut sink,
        );
        assert_eq!(sink.text, "Café € and {x}\nLine two");
        let mut quoted = Sink::new();
        rtf(br"{\rtf1\ansi \'93uno\'94 \'96 5 \'80}", &mut quoted);
        assert_eq!(quoted.text, "“uno” – 5 €");
        let mut cocoa = Sink::new();
        rtf(
            b"{\\rtf1\\ansi{\\fonttbl\\f0\\fswiss Helvetica;}{\\colortbl;\\red255;}{\\*\\expandedcolortbl;;}\n\\f0\\fs24 \\cf0 hola\\\n\\'e1rbol \\{x\\}\\par caf\\u233?\\tab fin}",
            &mut cocoa,
        );
        assert_eq!(cocoa.text, "hola\n\u{e1}rbol {x}\ncaf\u{e9}\tfin");
        let mut deep = Sink::new();
        rtf(&b"{".repeat(100_000), &mut deep);
        assert_eq!(deep.text, "");
    }
}
