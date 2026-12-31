use super::*;

#[test]
fn the_window_gray_behind_a_wallpaper_takes_its_chroma_and_the_lift() {
    let (gray, wallpaper) = (Rgba::rgb8(30, 30, 32), Rgba::rgb8(40, 90, 200));
    let tinting = WallpaperTinting {
        chroma: 0.3,
        lift: 0.2,
    };
    let shifted = tinting.shift(gray, gray).over(wallpaper);
    let expected = lift(take_chroma(gray, wallpaper, tinting.chroma), tinting.lift);
    for (shown, wanted) in [
        (shifted.r, expected.r),
        (shifted.g, expected.g),
        (shifted.b, expected.b),
    ] {
        assert!((shown - wanted).abs() < 1e-3, "{shifted:?} {expected:?}");
    }
}
