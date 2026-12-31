use super::*;

const FACE: &str = r#"{
        "fill": {"linear-gradient": ["srgb:1,0,0,1", "srgb:0,0,1,1"]},
        "fill-specializations": [{"appearance": "dark", "value": "system-dark"}],
        "groups": [{"layers": [{
            "image-name": "face.svg",
            "fill-specializations": [
                {"appearance": "dark", "value": {"solid": "gray:0.25,1"}},
                {"appearance": "tinted", "value": {"solid": "srgb:1,1,1,1"}},
                {"appearance": "tinted", "idiom": "watchOS", "value": {"solid": "srgb:0,1,0,1"}}
            ]
        }]}]
    }"#;

fn solid(fill: Option<&Fill>) -> Option<Rgba> {
    match fill? {
        Fill::Paint(paint) => paint.colors().map(|(top, _)| top),
        Fill::Keyword(_) => None,
    }
}

#[test]
fn a_specialization_wins_for_its_appearance_on_the_mac_and_the_base_stays_for_the_others() {
    let document: Document = serde_json::from_str(FACE).unwrap();
    let layer = &document.groups[0].layers[0];
    let fill = |appearance| {
        solid(resolve(
            &layer.fill,
            &layer.fill_specializations,
            appearance,
        ))
    };
    assert_eq!(fill(Appearance::Light), None);
    assert_eq!(fill(Appearance::Dark).map(|c| c.r), Some(0.25));
    assert_eq!(fill(Appearance::Tinted).map(|c| c.g), Some(1.0));
    assert_eq!(fill(Appearance::Tinted).map(|c| c.r), Some(1.0));
}

fn icon(json: &str) -> IconDocument {
    IconDocument {
        key: Bytes::new(),
        document: serde_json::from_str(json).unwrap(),
        assets: BTreeMap::new(),
    }
}

#[test]
fn dark_takes_its_own_background_else_system_dark_and_the_tinted_look_none() {
    let own = icon(FACE);
    assert!(own.background(Appearance::Light).is_some());
    assert!(own.darkened_white(Appearance::Dark).is_none());
    let plain = icon(r#"{"fill": {"solid": "srgb:0.1,0.35,0.9,1"}}"#);
    assert!(plain.background(Appearance::Dark).is_some());
    assert!(plain.darkened_white(Appearance::Dark).is_some());
    assert!(plain.darkened_white(Appearance::Light).is_none());
    assert!(plain.background(Appearance::Tinted).is_none());
    assert!(
        icon(r#"{"fill": "automatic"}"#)
            .background(Appearance::Light)
            .is_none()
    );
}

#[test]
fn an_automatic_gradient_lightens_its_color_at_the_top_and_keeps_it_at_the_bottom() {
    let fill: FillPaint =
        serde_json::from_str(r#"{"automatic-gradient": "srgb:0.1,0.35,0.9,1"}"#).unwrap();
    let (top, bottom) = fill.colors().unwrap();
    assert!(top.g > 0.35 && top.r > 0.1);
    assert!((bottom.g - 0.35).abs() < 0.01);
}

#[test]
fn colors_read_srgb_gray_and_display_p3_and_refuse_other_spaces() {
    assert_eq!(
        color("srgb:0.5,0.25,1,1"),
        Some(Rgba {
            r: 0.5,
            g: 0.25,
            b: 1.0,
            a: 1.0
        })
    );
    assert_eq!(
        color("extended-gray:0.5,0.5").map(|c| (c.g, c.a)),
        Some((0.5, 0.5))
    );
    let white = color("display-p3:1,1,1,1").unwrap();
    assert!(
        [white.r, white.g, white.b]
            .iter()
            .all(|c| (c - 1.0).abs() < 0.002)
    );
    let red = color("display-p3:0.9553,0.383,0.2394,1").unwrap();
    assert!(red.r > 0.99 && red.g < 0.383 && red.b < 0.2394);
    assert_eq!(color("lab:50,0,0,1"), None);
}
