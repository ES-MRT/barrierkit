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
