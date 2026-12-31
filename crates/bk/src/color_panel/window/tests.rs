use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

fn pane(of: fn(Rgba) -> Element, color: Rgba) -> TestingRunner {
    *shared().write() = Shared {
        color,
        hsb: color.to_hsb(),
        open: true,
    };
    let app = move || of(shared().read().color);
    let size = Size2D::new(COLOR_PANEL.width, 600.0);
    let (mut window, _) = TestingRunner::new(app, size, |_| {}, 1.0);
    window.sync_and_update();
    window
}

const PANES: [fn(Rgba) -> Element; 5] = [
    |current| WheelPicker { current }.into_element(),
    |current| SliderPicker { current }.into_element(),
    |current| PalettePicker { current }.into_element(),
    |current| SpectrumPicker { current }.into_element(),
    |current| PencilPicker { current }.into_element(),
];

#[test]
fn the_arrow_keys_change_the_color_of_every_pane() {
    // How many times Tab is pressed until the pane's own control: the menus and the search field come first.
    for (of, tabs) in PANES.into_iter().zip([1, 3, 3, 3, 1]) {
        let blue = APPLE_COLORS[1];
        let mut window = pane(of, blue);
        for key in std::iter::repeat_n(NamedKey::Tab, tabs).chain([NamedKey::ArrowDown]) {
            window.press_key(Key::Named(key));
            window.sync_and_update();
        }
        assert_ne!(shared().peek().color, blue, "{tabs} tabs");
    }
}

#[test]
fn everything_the_tab_key_reaches_in_the_panel_has_a_name() {
    let toolbar = |_| {
        let mode = use_state(|| Mode::Wheel);
        Toolbar { mode }.into_element()
    };
    let bottom = |current| BottomRow { current }.into_element();
    for of in PANES.into_iter().chain([toolbar as fn(_) -> _, bottom]) {
        let named = pane(of, WHITE).find_many(|_, element| {
            let node = element.accessibility();
            (node.a11y_focusable == Focusable::Enabled)
                .then(|| node.builder.label().is_some_and(|name| !name.is_empty()))
        });
        assert!(!named.is_empty() && named.iter().all(|named| *named));
    }
}

#[test]
fn an_arrow_past_the_last_pencil_stays_on_it() {
    assert_eq!(pencil_beside(0, (1, 0)), 1);
    assert_eq!(pencil_beside(0, (0, 1)), 12);
    assert_eq!(pencil_beside(0, (-1, 0)), 0);
    assert_eq!(pencil_beside(3, (0, -1)), 3);
    assert_eq!(pencil_beside(47, (0, 1)), 47);
}

#[test]
fn value_fields_read_what_appkit_shows() {
    assert_eq!(percent("50%"), Some(0.5));
    assert_eq!(percent(" 120 "), Some(1.0));
    assert_eq!(channel("255", false), Some(1.0));
    assert_eq!(channel("0.5", true), Some(0.5));
    assert_eq!(shown_channel(0.2, true), "0.200");
    assert_eq!(shown_channel(0.2, false), "51");
    assert_eq!(
        parse_hex("#337FE5").map(Rgba::to_hex),
        Some("#337FE5".to_owned())
    );
    assert_eq!(parse_hex("337FE"), None);
    assert_eq!(parse_hex("+12345"), None);
    assert_eq!(percent("nan"), None);
    assert_eq!(channel("inf", true), None);
}

#[test]
fn an_image_palette_named_like_another_gets_the_next_number() {
    let taken = ["photo", "photo 2"];
    assert_eq!(
        unused_name("photo", |name| taken.contains(&name)),
        "photo 3"
    );
    assert_eq!(unused_name("sea", |name| taken.contains(&name)), "sea");
}

#[test]
fn a_knob_takes_the_color_of_the_track_under_it() {
    let gray = mix(&[BLACK, WHITE], 0.5);
    assert!((gray.r - 0.5).abs() < 1e-6 && gray.a == 1.0);
    assert_eq!(mix(&[BLACK, WHITE], 2.0), WHITE);
}

#[test]
fn black_and_gray_keep_the_last_hue_and_saturation() {
    let last = (0.6, 0.8, 0.9);
    assert_eq!(hsb_keeping_hue(last, BLACK), (0.6, 0.8, 0.0));
    assert_eq!(hsb_keeping_hue(last, WHITE), (0.6, 0.0, 1.0));
    let red = hsb_keeping_hue(last, Rgba::from_hsb(0.0, 1.0, 1.0));
    assert_eq!((red.1, red.2), (1.0, 1.0));
}

#[test]
fn cmyk_round_trips_and_black_has_no_inks() {
    let blue = Rgba {
        r: 0.2,
        g: 0.5,
        b: 0.9,
        a: 0.4,
    };
    let back = cmyk_to_rgb(rgb_to_cmyk(blue), 0.4);
    assert!((back.r - 0.2).abs() < 1e-5 && (back.g - 0.5).abs() < 1e-5 && back.a == 0.4);
    assert_eq!(rgb_to_cmyk(BLACK), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn the_spectrum_marker_sits_where_its_color_was_picked() {
    for (across, down) in [(0.25, 0.3), (0.75, 0.6), (0.5, 0.1)] {
        let (x, y) = spectrum_point(spectrum_color(across, down).to_hsb());
        assert!(
            (x - across).abs() < 1e-3 && (y - down).abs() < 1e-3,
            "{x} {y}"
        );
    }
}

#[test]
fn a_point_on_the_pencils_picks_its_pencil() {
    assert_eq!(pencil_at(0.0, 0.0), 0);
    assert_eq!(pencil_at(1.0, 0.0), 11);
    assert_eq!(pencil_at(0.0, 1.0), 36);
    assert_eq!(CRAYON_NAMES.len(), CRAYON_COLORS.len());
    assert_eq!(apple_names().len(), APPLE_COLORS.len());
}
