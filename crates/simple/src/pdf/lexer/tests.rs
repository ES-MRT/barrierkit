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
