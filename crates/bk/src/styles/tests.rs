use super::*;

#[test]
fn a_material_over_white_and_black_is_as_bright_as_the_swiftui_one() {
    use Thickness::{Regular, Thick, Thin, UltraThick, UltraThin};
    let (window, label) = freya_testing::launch_test(rect)
        .run_in(|| (crate::glass::glass_tint(), Palette::current().label));
    // macOS 27.3: the level over white and over black, in light.
    for (thickness, over_white, over_black) in [
        (UltraThin, 238.7, 86.3),
        (Thin, 234.7, 114.3),
        (Regular, 231.3, 142.7),
        (Thick, 227.3, 170.3),
        (UltraThick, 224.3, 198.3),
    ] {
        let tint = thickness.material(window, label, false);
        let over = |backdrop: f32| 255.0 * (backdrop + (tint.r - backdrop) * tint.a);
        assert!((over(1.0) - over_white).abs() < 10.0, "{thickness:?}");
        assert!((over(0.0) - over_black).abs() < 10.0, "{thickness:?}");
    }
}
