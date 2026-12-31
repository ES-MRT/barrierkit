use bk::color_picker::ColorPicker;
use bk::prelude::*;

fn main() -> Result<(), RunError> {
    Application::new("com.example.color-picker")
        .window("Color picker", || {
            let ink = use_state(|| Rgba::rgb8(40, 110, 220));
            HStack::new()
                .expanded()
                .center()
                .child(ColorPicker::new("Ink", ink))
                .child(
                    Text::new("Written in ink")
                        .font(TITLE)
                        .foreground_style(ShapeStyle::Color(*ink.read())),
                )
        })
        .options(|window| window.size((360, 160)))
        .run()
}
