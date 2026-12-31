use bk::prelude::*;

const PARAGRAPH: &str = "A document window keeps its title on a bar that shows the page under it.";

fn main() -> Result<(), RunError> {
    run_window(
        || {
            VStack::new()
                .expanded()
                .child(Titlebar::new().toolbar_background_visibility(Visibility::Hidden))
                .child(
                    ScrollView::new().edge_effect(true).child(
                        VStack::new()
                            .spacing(SPACE_3)
                            .padding(SPACE_4)
                            .children((0..30).map(|_| Text::new(PARAGRAPH).into_element())),
                    ),
                )
        },
        WindowOptions::new("Untitled.txt", "com.example.document")
            .size((520, 420))
            .window_style(WindowStyle::HiddenTitleBar),
    )
}
