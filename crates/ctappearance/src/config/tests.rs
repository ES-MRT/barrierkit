use super::*;

#[test]
fn every_appearance_key_has_one_setting_and_every_choice_reads_back_as_itself() {
    let mut keys: Vec<String> = toml::Table::try_from(AppearanceConfig::default())
        .unwrap()
        .keys()
        .cloned()
        .chain(["accent_color", "highlight_color", "icon_color"].map(String::from))
        .collect();
    let mut described: Vec<String> = AppearanceConfig::SETTINGS
        .iter()
        .map(|setting| setting.key.to_owned())
        .collect();
    keys.sort();
    described.sort();
    assert_eq!(keys, described);
    for setting in AppearanceConfig::SETTINGS {
        let ValueKind::Choice(choices) = setting.kind else {
            continue;
        };
        for choice in choices {
            let table = toml::Table::from_iter([(setting.key.to_owned(), (*choice).into())]);
            let read: AppearanceConfig = toml::Value::Table(table).try_into().unwrap();
            let written = toml::Table::try_from(read).unwrap();
            assert_eq!(
                written[setting.key].as_str(),
                Some(*choice),
                "{}",
                setting.key
            );
        }
    }
}

#[test]
fn a_broken_appearance_file_keeps_the_last_good_values() {
    assert_eq!(
        parse_or_default("color_scheme = \"dark\"").color_scheme,
        ColorScheme::Dark
    );
    assert_eq!(
        parse_or_default("color_scheme = \"dark").color_scheme,
        ColorScheme::Dark
    );
}

#[test]
fn the_wallpaper_state_keeps_both_the_bar_luma_and_the_dominant_colour() {
    let dominant = ctdesign::Rgba {
        r: 0.25,
        g: 0.5,
        b: 0.75,
        a: 1.0,
    };
    let text = super::wallpaper_state(0.4, Some(dominant));
    let read = |text: String| {
        let state = toml::from_str::<super::WallpaperState>(&text).unwrap();
        (state.bar_luma, state.dominant)
    };
    assert_eq!(read(text), (Some(0.4), Some([0.25, 0.5, 0.75])));
    assert_eq!(read(super::wallpaper_state(0.0, None)), (Some(0.0), None));
    let unknown = ctdesign::Rgba {
        r: f32::NAN,
        ..dominant
    };
    assert_eq!(
        read(super::wallpaper_state(f32::NAN, Some(unknown))),
        (None, Some([0.0, 0.5, 0.75]))
    );
}

#[test]
fn the_old_liquid_glass_key_is_read_only_while_ns_glass_tint_amount_is_missing() {
    let tint = |text| super::parse_appearance(text).unwrap().glass_tint;
    assert_eq!(tint(""), 0.5);
    assert_eq!(tint("liquid_glass_tint = 0.75"), 0.75);
    assert_eq!(tint("liquid_glass_tint = 3.0"), 1.0);
    assert_eq!(
        tint("NSGlassTintAmount = 0.25\nliquid_glass_tint = 0.75"),
        0.25
    );
    assert_eq!(tint("liquid_glass_tint = nan"), 0.5);
    assert_eq!(tint("NSGlassTintAmount = nan"), 0.0);
}

#[test]
fn dark_tint_survives_a_light_choice_and_comes_back_with_dark() {
    use super::ColorScheme::{Dark, DarkTint, Light};
    let scheme = |text, hour| super::parse_appearance(text).unwrap().scheme_at(hour);
    assert_eq!(
        scheme("color_scheme = \"dark\"\ndark_tint = true", 12),
        DarkTint
    );
    assert_eq!(
        scheme("color_scheme = \"light\"\ndark_tint = true", 12),
        Light
    );
    assert_eq!(
        scheme("color_scheme = \"dark_tint\"\nautomatic_scheme = true", 22),
        DarkTint
    );
    assert_eq!(scheme("color_scheme = \"dark\"", 12), Dark);
    let config = super::parse_appearance("color_scheme = \"dark_tint\"").unwrap();
    assert!(config.dark_tint);
}
