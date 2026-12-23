use bk::prelude::*;
use bk::views::bottom_sheet::{BottomSheet, PresentationDetent};

fn main() -> Result<(), RunError> {
    Application::new("com.example.bottom-sheet")
        .window("Map", || {
            let mut is_open = use_state(|| false);
            let places = VStack::new()
                .expanded()
                .center()
                .child(Text::new("Places").font(TITLE))
                .child(
                    Button::new("Close")
                        .keyboard_shortcut(bk::app::Shortcut::CANCEL_ACTION)
                        .on_press(move |_| is_open.set(false)),
                );
            BottomSheet::new("Places", is_open, places)
                .bar("Places")
                .presentation_detents([PresentationDetent::Medium, PresentationDetent::Large])
                .child(rect().expanded().center().child(Text::new("The map")))
        })
        .run()
}
