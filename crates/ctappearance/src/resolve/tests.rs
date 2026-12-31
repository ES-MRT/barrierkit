use super::*;

#[test]
fn reduce_transparency_keeps_the_wallpaper_tint_and_increase_contrast_drops_it() {
    let tinted = |reduce_transparency, contrast| {
        let config = AppearanceConfig {
            color_scheme: ColorScheme::Dark,
            wallpaper_tinting: true,
            reduce_transparency,
            contrast,
            ..AppearanceConfig::default()
        };
        resolve(&config, None, false).wallpaper_tinting.is_some()
    };
    assert!(tinted(false, false));
    assert!(tinted(true, false));
    assert!(!tinted(false, true));
}

#[test]
fn a_link_keeps_its_blue_with_any_accent() {
    for (color_scheme, contrast, link) in [
        (ColorScheme::Light, false, Rgba::rgb8(0x00, 0x68, 0xda)),
        (ColorScheme::Dark, false, Rgba::rgb8(0x41, 0x9c, 0xff)),
        (ColorScheme::Dark, true, Rgba::rgb8(0x6a, 0xc5, 0xff)),
    ] {
        let config = AppearanceConfig {
            color_scheme,
            contrast,
            accent_color: Some([1.0, 0.23, 0.19]),
            ..AppearanceConfig::default()
        };
        assert_eq!(resolve(&config, None, false).link, link);
    }
}

#[test]
fn the_destructive_red_is_system_red_and_increase_contrast_changes_it() {
    let red = |scheme, contrast| palette_in(scheme, contrast).danger;
    assert_eq!(red(ColorScheme::Light, false), Rgba::rgb8(255, 56, 60));
    assert_eq!(red(ColorScheme::Dark, false), Rgba::rgb8(255, 66, 69));
    assert_eq!(red(ColorScheme::Light, true), Rgba::rgb8(233, 21, 45));
    assert_eq!(red(ColorScheme::DarkTint, true), Rgba::rgb8(255, 97, 101));
}

#[test]
fn increase_contrast_drops_the_accent_window_tint() {
    let tint = |contrast| {
        let config = AppearanceConfig {
            color_scheme: ColorScheme::Dark,
            window_color: WindowColorMode::Accent,
            contrast,
            ..AppearanceConfig::default()
        };
        resolve(&config, None, false).window_tint.is_some()
    };
    assert!(tint(false));
    assert!(!tint(true));
}

#[test]
fn the_accent_tints_a_sidebar_material_under_reduce_transparency_too_when_sidebars_are_tinted() {
    let neutral = Rgba::rgb8(20, 20, 20);
    let sidebar = |reduce_transparency, sidebars, window_color| {
        let config = AppearanceConfig {
            color_scheme: ColorScheme::Dark,
            window_color,
            reduce_transparency,
            tint_parts: TintParts {
                sidebars,
                ..AppearanceConfig::default().tint_parts
            },
            ..AppearanceConfig::default()
        };
        resolve(&config, None, false).tint_part(TintPart::Sidebars, neutral)
    };
    for reduce_transparency in [false, true] {
        assert_ne!(
            sidebar(reduce_transparency, true, WindowColorMode::Accent),
            neutral
        );
        assert_eq!(
            sidebar(reduce_transparency, false, WindowColorMode::Accent),
            neutral
        );
        assert_eq!(
            sidebar(reduce_transparency, true, WindowColorMode::Neutral),
            neutral
        );
    }
}
