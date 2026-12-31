use ctdesign::{LABEL_GAP, LABEL_ICON_WIDTH, TABLE};
use freya_core::prelude::*;
use std::any::TypeId;
use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;
use torin::prelude::Size;

use crate::elements::{Label, ListRow, Overrides, forward_overrides};
use crate::styles::{TableStyle, Theme};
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
        let row = self
            .row
            .clone()
            .map(|row| measured_row(row, content_height));
        let theme = self.row_theme(*content_height.read());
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

    thread_local! {
        static CHOSEN: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
        static BUILT: RefCell<std::collections::HashSet<usize>> = RefCell::default();
    }

    #[test]
    fn the_arrows_and_the_band_cross_the_sections_and_only_the_rows_in_view_are_built() {
        use std::collections::HashSet;
        let fruit = || {
            let chosen = use_state(|| vec![1]);
            CHOSEN.set(Some(chosen));
            List::new("Fruit", Vec::new())
                .section("One", vec!["a".into(), "b".into()])
                .section("None", Vec::new())
                .section("Many", vec!["c".into(); 10_000])
                .row(|index| {
                    BUILT.with_borrow_mut(|built| built.insert(index));
                    crate::prelude::Text::new(format!("{index}"))
                })
                .selection(chosen)
        };
        let (timers, _) = crate::platform::Timers::for_tests();
        let (mut window, _) = TestingRunner::new(
            fruit,
            Size2D::new(300.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let chosen = CHOSEN.get().expect("the selection");
        let (header, row) = (ctdesign::LIST_SECTION.header_height, TABLE.row_height);
        let below = TABLE.row_inset + 3.0 * header + 2.0 * ctdesign::LIST_SECTION.gap + 2.0 * row;
        // The band starts beside the first row and ends inside the first one of the last section.
        let at = |y: f32| (250.0, f64::from(y));
        window.press_cursor(at(TABLE.row_inset + header + row / 2.0));
        window.move_cursor(at(below + row / 2.0));
        window.sync_and_update();
        window.release_cursor(at(below + row / 2.0));
        window.sync_and_update();
        assert_eq!(*chosen.peek(), [0, 1, 2]);
        window.click_cursor(at(TABLE.row_inset + header + 1.5 * row));
        window.sync_and_update();
        assert_eq!(*chosen.peek(), [1]);
        let press = |window: &mut TestingRunner, key| {
            window.press_key(Key::Named(key));
            window.sync_and_update();
            window.sync_and_update();
        };
        press(&mut window, NamedKey::ArrowDown);
        assert_eq!(*chosen.peek(), [2]);
        press(&mut window, NamedKey::ArrowUp);
        assert_eq!(*chosen.peek(), [1]);
        let built = BUILT.with_borrow(HashSet::len);
        assert!(built < 20, "{built} rows built");
        // End scrolls to the last row, past every header.
        press(&mut window, NamedKey::End);
        assert!(BUILT.with_borrow(|built| built.contains(&10_001)));
    }
}
