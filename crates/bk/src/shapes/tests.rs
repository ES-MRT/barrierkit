use super::*;

fn continuous(radius: f32) -> Shape {
    Shape::RoundedRectangle {
        radius,
        style: CornerStyle::Continuous,
    }
}

// The edge of a CALayer with `cornerCurve = .continuous`, drawn by CARenderer at 8x on macOS 27.3.
#[test]
fn a_corner_that_nearly_fills_a_side_keeps_its_tail_along_the_other() {
    let path = rounded_path(continuous(26.0), 100.0, 60.0);
    for (y, start) in [(0.19, 30.0), (0.44, 24.9), (0.94, 20.8), (5.06, 10.6)] {
        for (x, inside) in [(start - 0.9, false), (start + 0.9, true)] {
            for at in [(x, y), (100.0 - x, y), (x, 60.0 - y), (100.0 - x, 60.0 - y)] {
                assert_eq!(path.contains(at), inside, "{at:?}");
            }
        }
    }
}

#[cfg(feature = "testing")]
#[test]
fn clip_shape_keeps_a_background_to_the_kits_corner() {
    use freya_engine::prelude::{Color as SkColor, Image, raster_n32_premul};
    let clipped = || {
        rect().expanded().background((255, 255, 255)).child(
            rect()
                .width(Size::px(100.0))
                .height(Size::px(60.0))
                .background((0, 0, 0))
                .clip_shape(continuous(26.0)),
        )
    };
    let (mut window, ()) =
        freya_testing::TestingRunner::new(clipped, (400.0, 240.0).into(), |_| {}, 4.0);
    window.sync_and_update();
    let image = Image::from_encoded(window.render()).expect("a picture");
    let mut surface = raster_n32_premul(image.dimensions()).expect("a surface");
    surface.canvas().draw_image(image, (0, 0), None);
    let pixels = surface.peek_pixels().expect("pixels");
    let color = |x: i32, y: i32| pixels.get_color((x, y));
    assert_eq!(color(108, 0), SkColor::WHITE);
    assert_eq!(color(180, 0), SkColor::BLACK);
    assert_eq!(color(200, 120), SkColor::BLACK);
}

#[test]
fn a_corner_with_room_on_both_sides_is_freyas() {
    let kit = rounded_path(continuous(12.0), 100.0, 60.0);
    let rrect = RRect::new_rect_xy(SkRect::from_xywh(0.0, 0.0, 100.0, 60.0), 12.0, 12.0);
    let freya = crate::style::continuous_corner(12.0).smoothed_path(rrect);
    for step in 0..400 {
        let at = ((step % 20) as f32 + 0.5, (step / 20) as f32 + 0.5);
        assert_eq!(kit.contains(at), freya.contains(at), "{at:?}");
    }
}
