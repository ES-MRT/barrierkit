use bk::prelude::*;
use bk::views::pages::PageView;

fn main() -> Result<(), RunError> {
    Application::new("com.example.pages")
        .window("Welcome", || {
            let mut page = use_state(|| 0);
            PageView::new("Page", page)
                .page(Text::new("Swipe, drag or use the arrow keys.").font(TITLE))
                .page(Text::new("A page is any view.").font(TITLE))
                .page(Button::new("Start Again").on_press(move |_| page.set(0)))
        })
        .run()
}
