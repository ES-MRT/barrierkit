use ctdesign::{Font, LABEL_GAP, LABEL_ICON_WIDTH, LIST_SECTION, SUBHEADLINE, TABLE};
use freya_core::prelude::*;
use std::any::TypeId;
use std::borrow::Cow;
use std::path::PathBuf;
use torin::prelude::{Alignment, Direction, Gaps, Size};

use crate::elements::Label;
use crate::elements::{Overrides, forward_overrides};
use crate::scroll::ScrollView;
use crate::style::text;
use crate::styles::{
    ControlState, Painted, Paints, Role, ShapeStyle, StateValue, TableStyle, Theme, resolve,
};
use crate::views::collection::DropDestination;
use crate::views::table::{ListRowModifiers, ListRows, Table, row_divider};

// Rows below a `List` draw a `Label` as SwiftUI does: the symbol tinted with the accent, or in the ink of a focused selection.
#[derive(Clone, Copy)]
pub(crate) struct ListRow;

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
    fn render(&self) -> impl IntoElement {
        use_hook(|| provide_context(ListRow));
        let content_height = use_state(|| 0.0);
        let row = self
            .row
            .clone()
            .map(|row| measured_row(row, content_height));
        let theme = self.row_theme(*content_height.read());
        if !self.sections.is_empty() {
            return self.overrides.apply(self.sectioned(row, theme));
        }
        let mut table = Table::new(self.label.clone(), vec![""])
            .rows(self.rows.iter().map(|row| vec![row.clone()]).collect())
            .scroll_bar(self.scroll_bar)
            .map(self.selection, Table::selection)
            .map(row, |table, row| {
                table.cell(0, move |index| row.call(index))
            });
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

    fn sectioned(&self, row: Option<Callback<usize, Element>>, row_theme: Theme) -> Rect {
        let style: TableStyle = resolve(&row_theme);
        let paints = Paints::current(ControlState::default());
        let header_ink = paints.color(&ShapeStyle::Role(Role::SecondaryLabel));
        let theme = row_theme.style(|style: TableStyle| TableStyle {
            body_inset: 0.0,
            background: StateValue::new(ShapeStyle::Clear),
            border: None,
            ..style
        });
        // As SwiftUI's `.plain`: where the rows run edge to edge the sections touch and their header lines run as far.
        let edge_to_edge = style.row_inset == 0.0;
        let mut first = 0;
        let sections = self
            .sections
            .iter()
            .enumerate()
            .map(|(index, (title, rows))| {
                let offset = first;
                first += rows.len();
                let mut table = Table::new(self.label.clone(), vec![""])
                    .rows(rows.iter().map(|row| vec![row.clone()]).collect())
                    .scroll_bar(false)
                    .map(self.selection, Table::selection)
                    .map(row.clone(), |table, row| {
                        table.cell(0, move |local| row.call(local + offset))
                    });
                table.list_rows = self.list_rows.shifted(offset);
                table.drop_destination = self.drop_destination.clone();
                table.offset = offset;
                table.scrolled_outside = true;
                table.continued = index + 1 < self.sections.len();
                let top = if index == 0 {
                    style.body_inset
                } else if edge_to_edge {
                    0.0
                } else {
                    LIST_SECTION.gap
                };
                rect()
                    .width(Size::fill())
                    .direction(Direction::Vertical)
                    .margin(Gaps::new(top, 0.0, 0.0, 0.0))
                    .child(
                        rect()
                            .width(Size::fill())
                            .height(Size::px(LIST_SECTION.header_height))
                            .padding(Gaps::new(0.0, style.row_inset, 0.0, style.row_inset))
                            .main_align(Alignment::Center)
                            .child(
                                text(
                                    title.clone(),
                                    Font {
                                        weight: LIST_SECTION.header_weight,
                                        ..SUBHEADLINE
                                    },
                                    header_ink,
                                )
                                .margin(Gaps::new(
                                    0.0,
                                    style.padding_x,
                                    0.0,
                                    style.padding_x,
                                )),
                            )
                            .child(row_divider(
                                paints.fill(&StateValue::new(ShapeStyle::Role(Role::Separator))),
                                if edge_to_edge { 0.0 } else { style.padding_x },
                                style.separator_margin.1,
                            )),
                    )
                    .child(
                        rect()
                            .width(Size::fill())
                            .height(Size::px(rows.len() as f32 * style.row_height))
                            .child(table.themed(theme.clone())),
                    )
                    .into_element()
            });
        rect()
            .expanded()
            .background(paints.fill(&style.background))
            .bordered(&paints, style.border.as_ref())
            .child(
                ScrollView::new()
                    .scroll_bar(self.scroll_bar)
                    .expanded()
                    .children(sections),
            )
    }
}

// The first row's view sets every row's height: a SwiftUI row is its content plus a single line's padding.
fn measured_row(
    row: Callback<usize, Element>,
    mut content_height: State<f32>,
) -> Callback<usize, Element> {
    Callback::new(move |index| {
        rect()
            .width(Size::fill())
            .map((index == 0).then_some(()), |cell, ()| {
                cell.on_sized(move |event: Event<SizedEventData>| {
                    content_height.set_if_modified(event.area.height())
                })
            })
            .child(row.call(index))
            .into_element()
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;
    use crate::platform::{WindowControls, WindowOptions};

    thread_local! {
        static DROPPED: RefCell<Vec<(Vec<PathBuf>, Option<usize>)>> = const { RefCell::new(Vec::new()) };
    }

    fn list() -> impl IntoElement {
        List::new("Files", vec!["a".into(), "b".into(), "c".into()]).drop_destination(
            |_| true,
            |dropped: (Vec<PathBuf>, Option<usize>)| {
                DROPPED.with(|kept| kept.borrow_mut().push(dropped))
            },
        )
    }

    fn sections() -> impl IntoElement {
        List::new("Fruit", Vec::new())
            .section("One", vec!["a".into(), "b".into()])
            .section("Two", vec!["c".into(), "d".into()])
    }

    #[test]
    fn plain_sections_touch_and_their_header_lines_run_edge_to_edge() {
        let plain = || {
            List::new("Fruit", Vec::new())
                .style(|_| TableStyle::plain_list())
                .section("One", vec!["a".into(), "b".into()])
                .section("Two", vec!["c".into()])
        };
        let (mut window, ()) = TestingRunner::new(plain, Size2D::new(300.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let lines = window.find_many(|node, element| {
            let area = node.layout().visible_area();
            (freya_core::elements::rect::Rect::try_downcast(element).is_some()
                && area.height() == ctdesign::HAIRLINE)
                .then_some((area.min_x(), area.max_y()))
        });
        // Each divider is a line inside a padded box as high as it.
        let lines: Vec<_> = lines.into_iter().skip(1).step_by(2).collect();
        assert_eq!(lines, [(0.0, 28.0), (8.0, 52.0), (8.0, 76.0), (0.0, 104.0)]);
    }

    #[test]
    fn section_titles_start_with_the_rows_and_a_line_ends_every_section_but_the_last() {
        let (mut window, ()) = TestingRunner::new(sections, Size2D::new(300.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let starts: Vec<f32> = window.find_many(|node, element| {
            freya_core::elements::label::Label::try_downcast(element)
                .map(|_| node.layout().visible_area().min_x())
        });
        assert_eq!(starts, [TABLE.row_inset + TABLE.padding_x; 6]);
        let lines = window.find_many(|node, element| {
            let area = node.layout().visible_area();
            (freya_core::elements::rect::Rect::try_downcast(element).is_some()
                && (area.min_x(), area.height()) == (starts[0], ctdesign::HAIRLINE))
                .then_some((area.max_x(), area.max_y()))
        });
        assert_eq!(
            lines,
            [38.0, 62.0, 86.0, 134.0, 158.0].map(|bottom| (284.0, bottom))
        );
    }

    #[test]
    fn files_dropped_on_a_list_row_reach_its_index() {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Files", "files"));
        let (mut window, ()) = TestingRunner::new(
            list,
            Size2D::new(300.0, 200.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        let at = CursorPoint::new(50.0, f64::from(TABLE.row_inset + TABLE.row_height * 1.5));
        for (name, paths) in [
            (FileEventName::FileHover, vec![]),
            (FileEventName::FileDrop, vec![PathBuf::from("/tmp/a.txt")]),
            (FileEventName::FileHoverCancelled, vec![]),
        ] {
            window.send_event(PlatformEvent::File {
                name,
                cursor: at,
                file_paths: paths,
            });
            window.sync_and_update();
        }
        let dropped = DROPPED.with(|kept| kept.borrow().clone());
        assert_eq!(dropped, vec![(vec![PathBuf::from("/tmp/a.txt")], Some(1))]);
    }
}
