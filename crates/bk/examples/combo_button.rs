use bk::buttons::ComboButton;
use bk::menu::MenuItem;
use bk::prelude::*;

fn items() -> Vec<MenuItem> {
    ["Save as PDF", "Save as Image"]
        .map(|title| MenuItem::action(title, title))
        .into()
}

fn view() -> impl IntoElement {
    let mut saved = use_state(|| "Nothing saved".to_owned());
    let connect = move |button: ComboButton| {
        button
            .on_press(move |()| saved.set("Saved".to_owned()))
            .on_activate(move |id: String| saved.set(id))
    };
    VStack::new()
        .padding(SPACE_4)
        .spacing(SPACE_4)
        .child(connect(ComboButton::new("Save", items())))
        .child(connect(
            ComboButton::new("Save", items())
                .label(|| Label::new("Save", Symbol::SquareAndArrowDown))
                .indicator(|| Image::system(Symbol::Ellipsis)),
        ))
        .child(connect(
            ComboButton::new("Save", items()).style(|style| style.borderless()),
        ))
        .child(Text::new(saved.read().clone()))
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.ComboButton")
        .window("Save", view)
        .run()
}
