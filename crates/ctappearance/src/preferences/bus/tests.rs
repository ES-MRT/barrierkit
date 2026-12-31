use super::*;
use crate::ColorScheme;

#[test]
fn the_daemons_appearance_reads_back_whole() {
    let source =
        "color_scheme = \"dark\"\nreduce_transparency = true\naccent_color = [0.2, 0.4, 0.6]\n";
    let appearance = SystemAppearance {
        config: parse_or_default(source),
        dominant: Some(opaque([0.5, 0.25, 0.125])),
        bar_luma: Some(0.75),
        source: source.into(),
    };
    let dict = appearance_dict(&appearance);
    assert_eq!(bool::try_from(&dict["reduce_transparency"]), Ok(true));
    assert_eq!(from_dict(&dict), Some(appearance.clone()));

    let mut light = dict;
    light.insert("dark".into(), OwnedValue::from(false));
    let light = from_dict(&light).unwrap();
    assert_eq!(light.config.color_scheme, ColorScheme::Light);
    assert_eq!(light.config.accent_color, appearance.config.accent_color);
}
