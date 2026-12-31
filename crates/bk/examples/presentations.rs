use bk::app::Shortcut;
use bk::prelude::*;
use bk::views::feedback::{Alert, SheetButtons};

fn main() -> Result<(), RunError> {
    Application::new("com.example.presentations")
        .window("Presentations", || {
            let mut deleting = use_state(|| false);
            let mut renaming = use_state(|| false);
            let mut showing_info = use_state(|| false);
            let mut name = use_state(|| "Notes.txt".to_owned());
            let mut draft = use_state(String::new);
            VStack::new()
                .spacing(12.0)
                .padding(20.0)
                .child(Text::new(name.read().clone()))
                .child(Button::new("Rename…").on_press(move |_| {
                    draft.set(name.read().clone());
                    renaming.set(true);
                }))
                .child(
                    rect()
                        .child(Button::new("Info").on_press(move |_| showing_info.set(true)))
                        .popover(showing_info, (200.0, 80.0), || {
                            rect()
                                .padding(20.0)
                                .child(Text::new("Updated just now"))
                                .into()
                        }),
                )
                .child(Button::new("Delete…").on_press(move |_| deleting.set(true)))
                .sheet(renaming, move || {
                    VStack::new()
                        .spacing(SPACE_4)
                        .child(TextField::new(draft, "Name").auto_focus(true))
                        .child(
                            SheetButtons::new(
                                "Cancel",
                                move |_| renaming.set(false),
                                "Rename",
                                move |_| {
                                    name.set(draft.read().clone());
                                    renaming.set(false);
                                },
                            )
                            .confirm_disabled(draft.read().is_empty())
                            .keyboard_shortcut(Shortcut::DEFAULT_ACTION),
                        )
                        .into()
                })
                .alert(deleting, move || {
                    Alert::new("Delete this file?", "You can't undo this.")
                        .destructive()
                        .confirm("Delete", move |_| name.set("Deleted".to_owned()))
                })
        })
        .run()
}
