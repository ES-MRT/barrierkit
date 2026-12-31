use std::ops::Range;

use bk::prelude::*;
use bk::views::collection::CollectionView;
use bk::views::table::Table;

const ROWS: usize = 100_000;

fn main() -> Result<(), RunError> {
    Application::new("com.example.visible-rows")
        .window("Visible rows", || {
            let mut shown = use_state(|| 0..0);
            let mut mounted = use_state(|| 0..0);
            let names = || (0..ROWS).map(|row| format!("File {row}"));
            VStack::new()
                .padding(SPACE_4)
                .spacing(SPACE_2)
                .child(Text::new(format!(
                    "Rows {:?} and items {:?} of {ROWS} on screen",
                    *shown.read(),
                    *mounted.read()
                )))
                .child(
                    HStack::new()
                        .spacing(SPACE_2)
                        .child(
                            rect().width(Size::flex(1.0)).child(
                                Table::new("Files", ["Name", "Size"])
                                    .rows(names().map(|name| vec![name]).collect())
                                    .value(1, |row| format!("{} KB", row % 1000))
                                    .icons(|_| Image::system(Symbol::Document))
                                    .on_scroll_target_visibility_change(
                                        move |rows: Range<usize>| shown.set_if_modified(rows),
                                    ),
                            ),
                        )
                        .child(
                            rect().width(Size::flex(1.0)).child(
                                CollectionView::new("Files")
                                    .items(names())
                                    .icons(|_| Image::system(Symbol::Document))
                                    .item_info(|index| Some(format!("{} KB", index % 1000)))
                                    .on_scroll_target_visibility_change(
                                        move |items: Range<usize>| mounted.set_if_modified(items),
                                    ),
                            ),
                        ),
                )
        })
        .run()
}
