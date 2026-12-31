use super::*;

#[test]
fn stripes_over_the_content_background_are_the_systems_alternating_colors() {
    let over = |ink: Rgba, ground: u8| {
        [ink.r, ink.g, ink.b].map(|channel| {
            (channel * 255.0 * ink.a + f32::from(ground) * (1.0 - ink.a)).round() as u8
        })
    };
    assert_eq!(over(TABLE_STRIPE_LIGHT, 0xff), [0xf4, 0xf5, 0xf5]);
    assert_eq!(over(TABLE_STRIPE_DARK, 0x1e), [0x29; 3]);
}
