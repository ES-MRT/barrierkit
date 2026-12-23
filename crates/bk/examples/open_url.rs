use bk::prelude::*;

fn view() -> impl IntoElement {
    let mut pressed = use_state(String::new);
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(
            Text::markdown("Read the [terms](app://terms) or [ask for help](app://help).")
                .environment(OpenUrlAction::new(move |url| pressed.set(url))),
        )
        .child(Text::new(match pressed.read().as_str() {
            "" => "Press a link.".to_owned(),
            url => format!("The app got {url}"),
        }))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.OpenUrl")
        .window("Links", view)
        .run()
}
