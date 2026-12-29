use bk::app::{Action, Commands, use_menu_action};
use bk::main_menu::Menu;
use bk::prelude::*;

const VIEWS: [Action; 3] = [
    Action::new("icons", || "Icons"),
    Action::new("list", || "List"),
    Action::new("columns", || "Columns"),
];

#[derive(PartialEq)]
struct ViewSwitcher {
    shown: usize,
    on_action: Callback<String, ()>,
}

impl Component for ViewSwitcher {
    fn render(&self) -> impl IntoElement {
        let (shown, on_action) = (self.shown, self.on_action.clone());
        let selection = Binding::new(
            move || shown,
            move |chosen: usize| on_action.call(VIEWS[chosen].id.to_owned()),
        );
        VIEWS
            .iter()
            .fold(SegmentedControl::new("View", selection), |control, view| {
                control.segment(view.title())
            })
    }
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.value-binding")
        .window("Value Binding", || {
            let shown = use_state(|| 0);
            let perform = move |id: &str| {
                let mut shown = shown;
                if let Some(view) = VIEWS.iter().position(|view| view.id == id) {
                    shown.set(view);
                }
            };
            use_menu_action(move |id| perform(id));
            VStack::new()
                .child(ViewSwitcher {
                    shown: *shown.read(),
                    on_action: Callback::new(move |id: String| perform(&id)),
                })
                .child(Text::new(VIEWS[*shown.read()].title()))
        })
        .commands(Commands::new().menu(Menu::new(
            "Layout",
            VIEWS.iter().map(|view| view.item(true)).collect(),
        )))
        .run()
}
