use std::ops::Range;

use bk::prelude::*;
use bk::views::table::Table;

const ROWS: usize = 100_000;

fn main() -> Result<(), RunError> {
    Application::new("com.example.visible-rows")
        .window("Visible rows", || {
            let mut shown = use_state(|| 0..0);
            VStack::new()
                .padding(SPACE_4)
                .spacing(SPACE_2)
                .child(Text::new(format!(
                    "Rows {:?} of {ROWS} on screen",
                    *shown.read()
                )))
                .child(
                    Table::new("Files", ["Name", "Size"])
                        .rows((0..ROWS).map(|row| vec![format!("File {row}")]).collect())
                        .value(1, |row| format!("{} KB", row % 1000))
                        .icons(|_| Image::system(Symbol::Document))
                        .on_scroll_target_visibility_change(move |rows: Range<usize>| {
                            shown.set_if_modified(rows)
                        }),
                )
        })
        .run()
}
