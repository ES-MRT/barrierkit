use bk::prelude::*;
use bk::search::{Query, use_metadata_query};

fn main() -> Result<(), RunError> {
    Application::new("com.example.search-files")
        .window("Search Files", || {
            let text = use_state(String::new);
            let typed = text.read().clone();
            let found = use_metadata_query((!typed.is_empty()).then(|| Query {
                text: typed,
                ..Query::default()
            }));
            let rows: Vec<Element> = found
                .read()
                .iter()
                .take(20)
                .map(|item| Text::new(item.path.display().to_string()).into_element())
                .collect();
            VStack::new()
                .child(SearchField::new(text, "Search"))
                .children(rows)
                .padding(SPACE_4)
        })
        .run()
}
