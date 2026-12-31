use super::*;

fn palette() -> FolderPalette {
    FolderPalette {
        light: FolderColors {
            back: ["#7ebee8".into(), "#6cb5e1".into()],
            front: ["#87ccf2".into(), "#66b1de".into()],
            glyph: "#5596bc".into(),
            hi: 0.65,
        },
        tinted: FolderColors {
            back: [[0.46, 0.75], [0.34, 0.75]],
            front: [[0.66, 0.85], [0.52, 0.85]],
            glyph: [0.22, 0.8],
            hi: 0.35,
        },
    }
}

#[test]
fn a_tint_gives_the_colors_the_theme_build_gives() {
    let tinted: Vec<String> = palette()
        .replacements(Rgba::rgb8(0xe8, 0xa3, 0x3d))
        .into_iter()
        .map(|(_, to)| to)
        .collect();
    assert_eq!(
        tinted,
        [
            "#bb8330",
            "#8a6123",
            "#e2b46e",
            "#d79433",
            "#5b3f15",
            "stroke-opacity=\"0.35\""
        ]
    );
}

#[test]
fn tint_replaces_every_light_color_and_the_highlight() {
    let svg = r##"<stop stop-color="#87ccf2"/><path fill="#5596bc" stroke-opacity="0.65"/>"##;
    assert_eq!(
        palette().tint(svg, Rgba::rgb8(0xe8, 0xa3, 0x3d)),
        r##"<stop stop-color="#e2b46e"/><path fill="#5b3f15" stroke-opacity="0.35"/>"##
    );
}
