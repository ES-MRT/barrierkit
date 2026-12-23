use bk::prelude::*;

fn view() -> impl IntoElement {
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            HStack::new()
                .spacing(SPACE_3)
                .child(Image::system(Symbol::Named("hand.wave")).font(LARGE_TITLE))
                .child(
                    Image::system(Symbol::Named("paintpalette"))
                        .font_size(28.0)
                        .font_weight(SymbolWeight::Light)
                        .color(Palette::current().accent),
                ),
        )
        .child(Label::new("Particles", Symbol::Named("sparkles")))
        .child(Button::system_image("Drop Ink", Symbol::Named("drop.fill")))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.NamedSymbols")
        .window("Named Symbols", view)
        .run()
}
