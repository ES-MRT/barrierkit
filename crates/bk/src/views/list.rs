use ctdesign::{LABEL_GAP, LABEL_ICON_WIDTH, TABLE};
use freya_core::prelude::*;
use std::any::TypeId;
use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;
use torin::prelude::Size;

use crate::elements::{Label, ListRow, Overrides, forward_overrides};
use crate::styles::{TableStyle, Theme, resolve};
use crate::views::list_base::{DropDestination, SectionStart};
use crate::views::table::{ListRowModifiers, ListRows, Table};

#[derive(PartialEq)]
pub struct List {
    label: Cow<'static, str>,
    rows: Vec<String>,
    sections: Vec<(Cow<'static, str>, Vec<String>)>,
    selection: Option<State<Vec<usize>>>,
    row: Option<Callback<usize, Element>>,
    list_rows: ListRows,
    drop_destination: Option<DropDestination>,
    label_rows: bool,
    scroll_bar: bool,
    style: Theme,
    overrides: Overrides,
}

impl List {
    pub fn new(label: impl Into<Cow<'static, str>>, rows: Vec<String>) -> Self {
        Self {
            label: label.into(),
            rows,
            sections: Vec::new(),
            selection: None,
            row: None,
            list_rows: ListRows::default(),
            drop_destination: None,
            label_rows: false,
            scroll_bar: true,
            style: Theme::tengen().style(|_: TableStyle| TableStyle::inset_list()),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(TableStyle) -> TableStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn section(mut self, title: impl Into<Cow<'static, str>>, rows: Vec<String>) -> Self {
        self.sections.push((title.into(), rows));
        self
    }

    // Rows that are labels are 24.5 high and their separators start at the title, as in SwiftUI.
    pub fn row<V: IntoElement + 'static>(mut self, row: impl Fn(usize) -> V + 'static) -> Self {
        self.label_rows = TypeId::of::<V>() == TypeId::of::<Label>();
        self.row = Some(Callback::new(move |index| row(index).into_element()));
        self
    }

    pub fn selection(mut self, selection: State<Vec<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }

    pub fn scroll_bar(mut self, shown: bool) -> Self {
        self.scroll_bar = shown;
        self
    }

    /// SwiftUI's `.dropDestination(for: URL.self)`: as `Table::drop_destination`, with the row under the pointer.
    pub fn drop_destination(
        mut self,
        accepts: impl Fn(usize) -> bool + 'static,
        action: impl Into<Callback<(Vec<PathBuf>, Option<usize>), ()>>,
    ) -> Self {
        self.drop_destination = Some((Callback::new(accepts), action.into()));
        self
    }
}

forward_overrides!(List);

impl ListRowModifiers for List {
    fn list_rows(&mut self) -> &mut ListRows {
        &mut self.list_rows
    }
}

impl Component for List {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        use_hook(|| provide_context(ListRow));
        let content_height = use_state(|| 0.0);
        let theme = self.row_theme(*content_height.read());
        let row_height = resolve::<TableStyle>(&theme).row_height;
        let row = self
            .row
            .clone()
            .map(|row| measured_row(row, content_height, row_height));
        let (rows, sections) = self.listed();
        let mut table = Table::new(self.label.clone(), vec![""])
            .rows(rows)
            .scroll_bar(self.scroll_bar)
            .map(self.selection, Table::selection)
            .map(row, |table, row| {
                table.cell(0, move |index| row.call(index))
            });
        table.sections = Rc::new(sections);
        table.list_rows = self.list_rows.clone();
        table.drop_destination = self.drop_destination.clone();
        self.overrides.delegate(table.themed(theme)).into_element()
    }
}

impl List {
    fn row_theme(&self, content_height: f32) -> Theme {
        let label_rows = self.label_rows;
        self.style
            .clone()
            .style(move |style: TableStyle| match label_rows {
                true => TableStyle {
                    row_height: TABLE.label_row_height,
                    separator_margin: (
                        style.padding_x + LABEL_ICON_WIDTH + LABEL_GAP,
                        style.separator_margin.1,
                    ),
                    ..style
                },
                false => TableStyle {
                    row_height: style
                        .row_height
                        .max(content_height + style.row_height - style.font.line_height as f32),
                    ..style
                },
            })
    }

    // The rows, those of the sections one after another, and where each section starts with its title.
    fn listed(&self) -> (Vec<Vec<String>>, Vec<SectionStart>) {
        if self.sections.is_empty() {
            return (
                self.rows.iter().map(|row| vec![row.clone()]).collect(),
                Vec::new(),
            );
        }
        let starts = self.sections.iter().scan(0, |next, (title, rows)| {
            let start = *next;
            *next += rows.len();
            Some((start, title.clone()))
        });
        let rows = self.sections.iter().flat_map(|(_, rows)| rows);
        (
            rows.map(|row| vec![row.clone()]).collect(),
            starts.collect(),
        )
    }
}

// The first row's view sets every row's height: a SwiftUI row is its content plus a single line's padding.
fn measured_row(
    row: Callback<usize, Element>,
    mut content_height: State<f32>,
    row_height: f32,
) -> Callback<usize, Element> {
    Callback::new(move |index| {
        rect()
            .width(Size::fill())
            .map((index == 0).then_some(()), |cell, ()| {
                cell.on_sized(move |event: Event<SizedEventData>| {
                    let height = event.area.height();
                    // A view that fills the row has no height of its own to grow it by.
                    if (height - row_height).abs() > 0.5 {
                        content_height.set_if_modified(height);
                    }
                })
            })
            .child(row.call(index))
            .into_element()
    })
}

#[cfg(test)]
mod tests;
