use bk::prelude::*;
use bk::sidebar::is_emphasized;
use bk::torin::prelude::Position;

#[derive(PartialEq)]
struct Dot {
    page: State<usize>,
    index: usize,
}

impl Component for Dot {
    fn render(&self) -> impl IntoElement {
        let palette = Palette::current();
        let is_on_accent = *self.page.read() == self.index && is_emphasized();
        rect()
            .position(Position::new_absolute().right(16.0).top(12.0))
            .interactive(false)
            .width(Size::px(8.0))
            .height(Size::px(8.0))
            .corner_radius(4.0)
            .background(bk::theme::color(if is_on_accent {
                palette.on_accent
            } else {
                palette.accent
            }))
    }
}

fn main() -> Result<(), RunError> {
    Application::new("com.example.SidebarBadge")
        .window("Mail", || {
            let page = use_state(|| 0);
            let boxes = ["Inbox", "Drafts", "Sent"];
            let mut sidebar = Sidebar::new();
            for (index, title) in boxes.into_iter().enumerate() {
                sidebar = sidebar.child(
                    rect()
                        .key(index)
                        .width(Size::fill())
                        .child(SidebarItem::new(title).tag(page, index))
                        .child(Dot { page, index }),
                );
            }
            SplitView::new(
                sidebar,
                rect()
                    .expanded()
                    .center()
                    .child(Text::new(boxes[*page.read()]).font(TITLE)),
            )
        })
        .run()
}
