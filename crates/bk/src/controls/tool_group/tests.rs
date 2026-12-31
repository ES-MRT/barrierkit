use freya_testing::TestingRunner;

use super::*;

#[test]
fn a_lone_item_is_never_narrower_than_it_is_tall() {
    let size = |bar, glass: bool, factor| {
        let lone = move || {
            crate::compact::use_toolbar_items_or(bar);
            crate::environment::use_provide_environment(ToolbarSqueeze(factor));
            ToolGroup::new()
                .style(|style: ToolGroupStyle| ToolGroupStyle {
                    item_size: (20.0, style.item_size.1),
                    ..style
                })
                .child(rect())
                .probe("lone")
        };
        let (mut window, ()) = TestingRunner::new(
            lone,
            (200.0, 60.0).into(),
            move |runner| {
                runner.provide_root_context(move || crate::platform::backdrop::NativeGlass(glass));
            },
            1.0,
        );
        window.sync_and_update();
        window.find(|node, element| {
            (element.accessibility().builder.author_id() == Some("lone"))
                .then(|| node.layout().area.size.to_tuple())
        })
    };
    for (bar, side) in [
        (WindowToolbarStyle::Unified, 38.0),
        (WindowToolbarStyle::UnifiedCompact, 26.0),
        (WindowToolbarStyle::Expanded, 30.0),
    ] {
        for glass in [false, true] {
            assert_eq!(size(bar, glass, None), Some((side, side)));
            assert_eq!(size(bar, glass, Some(0.5)), Some((side / 2.0, side / 2.0)));
        }
    }
}

#[test]
fn the_ends_of_a_group_are_round_however_narrow_its_slots() {
    let pair = || {
        ToolGroup::new()
            .style(|style: ToolGroupStyle| ToolGroupStyle {
                item_size: (20.0, 38.0),
                ..style
            })
            .child(rect())
            .child(rect())
    };
    let (mut window, ()) = TestingRunner::new(pair, (200.0, 60.0).into(), |_| {}, 1.0);
    window.sync_and_update();
    let radius = window.find(|_, element| {
        let style = element.style();
        (!style.borders.is_empty()).then(|| style.corner_radius.top_left())
    });
    assert_eq!(radius, Some(19.0));
}
