use bk::prelude::*;
use bk::views::banner::Banner;
use bk::views::toast::{Toast, Toasts, use_toasts};

#[derive(PartialEq)]
struct Files;

impl Component for Files {
    fn render(&self) -> impl IntoElement {
        let toasts = use_toasts();
        let mut offline = use_state(|| true);
        VStack::new()
            .expanded()
            .center()
            .child(Button::new("Delete").on_press(move |_| {
                toasts.show(
                    Toast::new("“Notes” deleted")
                        .button("Undo", move |()| toasts.interrupt("“Notes” is back")),
                )
            }))
            .safe_area_bar(
                VerticalEdge::Top,
                Banner::new("You are offline")
                    .is_presented(*offline.read())
                    .icon(Image::system(Symbol::InfoCircle))
                    .button("Try Again", move |()| offline.set(false)),
            )
    }
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.toasts")
        .window("Files", || Toasts::new(Files))
        .run()
}
