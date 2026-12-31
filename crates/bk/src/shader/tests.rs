use skia_safe::surfaces;

use super::*;

#[test]
fn a_pass_reads_what_the_last_one_wrote() {
    let mut surface = surfaces::raster_n32_premul((4, 4)).unwrap();
    let mut texture = Texture::new(surface.canvas(), 4, 4, ColorType::RGBAF16).unwrap();
    let add = ShaderFunction::new(
        "uniform shader before; uniform float amount;
             half4 main(float2 p) { return before.eval(p) + half4(amount, 0, 0, 1); }",
    )
    .unwrap();
    for _ in 0..3 {
        let before = texture.sampler(FilterMode::Nearest).unwrap();
        texture.pass(add.shader(&[("amount", &[1.5])], &[before]));
    }
    let info = ImageInfo::new((1, 1), ColorType::RGBAF32, AlphaType::Premul, None);
    let mut pixel = [0u8; 16];
    let image = texture.image();
    assert!(image.read_pixels(
        &info,
        &mut pixel,
        16,
        (2, 2),
        skia_safe::image::CachingHint::Allow
    ));
    assert_eq!(f32::from_ne_bytes(pixel[..4].try_into().unwrap()), 4.5);
}

#[test]
fn a_missing_uniform_draws_nothing() {
    let function =
        ShaderFunction::new("uniform float a; half4 main(float2 p) { return half4(a); }").unwrap();
    assert!(function.shader(&[], &[]).is_none());
    assert!(function.shader(&[("a", &[1.0, 2.0])], &[]).is_none());
    assert!(function.shader(&[("a", &[1.0])], &[]).is_some());
}
