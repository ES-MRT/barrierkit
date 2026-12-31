use super::*;

fn name(pattern: &str, flags: &str) -> Predicate {
    Predicate::compare(
        "kMDItemFSName",
        Operator::Equal,
        Value::text(pattern, flags),
    )
}

#[test]
fn a_query_reads_comparisons_joined_by_and_or_and_not_with_and_binding_tighter() {
    let parsed = parse(
        r#"kMDItemFSName == "*x*"cdw && !(kMDItemFSSize > 1e3 || kMDItemUserTags = Red) || * == "a\"b\*"c"#,
    )
    .unwrap();
    let size = Predicate::compare("kMDItemFSSize", Operator::Greater, Value::Number(1000.0));
    let tag = Predicate::compare("kMDItemUserTags", Operator::Equal, Value::text("Red", ""));
    let any = Predicate::compare("*", Operator::Equal, Value::text("a\"b\\*", "c"));
    let expected = Predicate::Any(vec![
        Predicate::All(vec![
            name("*x*", "cdw"),
            Predicate::Not(Box::new(Predicate::Any(vec![size, tag]))),
        ]),
        any,
    ]);
    assert_eq!(parsed, expected);
    assert_eq!(parse(&parsed.to_string()).unwrap(), expected);
}

#[test]
fn times_and_ranges_read_as_comparisons() {
    let date = "kMDItemFSContentChangeDate";
    let parsed = parse(&format!(
        "InRange({date}, $time.today(-7), $time.now) && {date} < $time.iso(2026-12-13) && {date} >= $time.yesterday"
    ))
    .unwrap();
    let at = |operator, time| Predicate::compare(date, operator, Value::Time(time));
    let expected = Predicate::All(vec![
        Predicate::All(vec![
            at(Operator::GreaterOrEqual, Time::Today(-7)),
            at(Operator::LessOrEqual, Time::Now(0)),
        ]),
        at(Operator::Less, Time::Iso("2026-12-13".into())),
        at(Operator::GreaterOrEqual, Time::Today(-1)),
    ]);
    assert_eq!(parsed, expected);
    assert_eq!(parse(&parsed.to_string()).unwrap(), expected);
}

#[test]
fn the_text_of_a_query_reads_back_as_the_same_query() {
    let nots = "!".repeat(MAX_DEPTH - 1);
    let big = vec!["a == 1e300"; 14].join(" || ");
    for query in [
        r"a == x\",
        r#"a == "x\\\"y\*""#,
        &format!("{nots}a == 1"),
        &format!("a == 1 && {nots}b == 2 || c == 3"),
        &format!("{nots}InRange(a, 1, 2)"),
        "a == 1 && (b == 2 && c == 3) || (d == 4 || !(e == 5 || f == 6))",
        "a >= $time.yesterday(-1000000000) && a < $time.today(1000000000)",
        &big,
        "a == 0.1 || a == -2.5e-7 || a == 1234567",
    ] {
        let parsed = parse(query).unwrap();
        let text = parsed.to_string();
        assert_eq!(parse(&text).as_ref(), Ok(&parsed), "{query} as {text}");
    }
}

#[test]
fn a_broken_query_says_what_and_where() {
    let error = |text: &str| parse(text).unwrap_err();
    assert_eq!(
        error("kMDItemFSName == \"x"),
        ParseError {
            at: 18,
            message: "the text has no closing \""
        }
    );
    assert_eq!(
        error("(a == 1"),
        ParseError {
            at: 7,
            message: "expected )"
        }
    );
    assert_eq!(error("a == 1 b == 2").at, 7);
    assert_eq!(error("== 1").message, "expected an attribute");
    assert_eq!(error("a ~ 1").message, "expected ==, !=, <, <=, > or >=");
    assert_eq!(
        error("a == $time.tomorrow").message.split(' ').next(),
        Some("expected")
    );
    assert_eq!(
        error("ñ == 1").to_string(),
        "expected an attribute at character 1"
    );
}

#[test]
fn hostile_queries_are_refused_before_they_cost() {
    assert!(parse(&"a".repeat(MAX_LENGTH + 1)).is_err());
    assert!(parse(&format!("{}a == 1{}", "(".repeat(40), ")".repeat(40))).is_err());
    assert!(parse(&format!("{}a == 1", "!".repeat(40))).is_err());
    assert!(parse(&vec!["a == 1"; 129].join(" || ")).is_err());
    assert!(parse(&vec!["a == 1"; 128].join(" || ")).is_ok());
}

#[test]
fn escape_keeps_wildcards_literal() {
    assert_eq!(escape(r"a*b?c\"), r"a\*b\?c\\");
}
