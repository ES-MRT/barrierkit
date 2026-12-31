use std::cell::Cell;

use freya_testing::TestingRunner;
use torin::prelude::{Area, Size2D};

use super::*;
use crate::prelude::*;

thread_local! {
    static CASE: Cell<(TabType, ControlSize)> = const { Cell::new((TabType::Top, ControlSize::Regular)) };
    static PAGE: Cell<Area> = Cell::new(Area::default());
}

fn window() -> impl IntoElement {
    let (tab_type, size) = CASE.get();
    let page = rect()
        .expanded()
        .on_sized(|event: Event<SizedEventData>| PAGE.set(event.area));
    TabView::new("Tabs")
        .tab(Symbol::Gear, "General", page)
        .style(move |style| TabViewStyle { tab_type, ..style })
        .size(size)
}

#[test]
fn the_box_and_the_page_sit_where_ns_tab_view_puts_them_at_each_size() {
    use ControlSize::{Mini, Regular, Small};
    use TabType::{Bottom, Top};
    // In 320 x 150: the box's top and bottom, then the page's (macOS 27.3).
    for (tab_type, size, boxed, page) in [
        (Top, Regular, (16.0, 140.0), (33.0, 137.0)),
        (Top, Small, (12.0, 140.0), (25.0, 137.0)),
        (Top, Mini, (10.0, 140.0), (19.0, 137.0)),
        (Bottom, Regular, (4.0, 133.0), (7.0, 119.0)),
        (Bottom, Small, (4.0, 136.0), (7.0, 125.0)),
        (Bottom, Mini, (4.0, 141.0), (7.0, 131.0)),
    ] {
        CASE.set((tab_type, size));
        let (mut runner, _) = TestingRunner::new(window, Size2D::new(320.0, 150.0), |_| {}, 1.0);
        runner.sync_and_update();
        let case = format!("{tab_type:?} {size:?}");
        assert_eq!((PAGE.get().min_y(), PAGE.get().max_y()), page, "{case}");
        let found = runner.find(|node, _| {
            let area = node.layout().area;
            ((area.min_y(), area.max_y()) == boxed && area.min_x() == TAB_VIEW.box_inset_x)
                .then_some(())
        });
        assert!(found.is_some(), "{case}");
    }
}
