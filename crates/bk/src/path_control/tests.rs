use super::*;

// Finder's path bar on macOS 27.2 at five window widths (docs/barrierkit/05-controls.md#path-control).
const NATURAL: [f32; 12] = [
    107.0, 70.0, 54.0, 93.0, 132.0, 262.0, 92.0, 47.0, 192.0, 196.0, 212.0, 105.0,
];

fn fitted(available: f32) -> Vec<f32> {
    let mut minimum = [29.0; 12];
    minimum[11] = 24.0;
    fitted_widths(&NATURAL, &minimum, available)
        .into_iter()
        .map(f32::round)
        .collect()
}

#[test]
fn middle_items_level_first_then_the_first_the_parent_and_the_last() {
    assert_eq!(fitted(2000.0), NATURAL.to_vec());
    assert_eq!(
        fitted(1461.0),
        [
            107.0, 70.0, 54.0, 93.0, 132.0, 183.0, 92.0, 47.0, 183.0, 183.0, 212.0, 105.0
        ]
    );
    assert_eq!(
        fitted(1260.0),
        [
            107.0, 70.0, 54.0, 93.0, 120.0, 120.0, 92.0, 47.0, 120.0, 120.0, 212.0, 105.0
        ]
    );
    assert_eq!(fitted(766.0)[1..10], [38.0; 9]);
    assert_eq!(fitted(662.0)[0], 84.0);
    assert_eq!(fitted(562.0)[10], 167.0);
    assert_eq!(fitted(362.0)[11], 43.0);
}

mod drop {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;

    thread_local! {
        static DROPPED: RefCell<Vec<(usize, Vec<PathBuf>)>> = const { RefCell::new(Vec::new()) };
    }

    fn bar() -> impl IntoElement {
        PathControl::new("Path")
            .item(Symbol::Folder, "Disk")
            .item(Symbol::Folder, "Fotos")
            .drop_destination(|dropped: (usize, Vec<PathBuf>)| {
                DROPPED.with(|kept| kept.borrow_mut().push(dropped))
            })
    }

    #[test]
    fn files_dropped_on_a_path_item_reach_its_index_when_the_drag_ends() {
        let (mut window, _) = TestingRunner::new(bar, Size2D::new(600.0, 40.0), |_| {}, 1.0);
        window.sync_and_update();
        // The second item starts where the first one's natural width ends.
        let at = window.run_in(|| {
            let style: PathControlStyle = resolve(&Theme::tengen());
            let first = style.lead
                + style.icon_size
                + style.icon_gap
                + style.separator
                + measure_face("Disk", style.font)
                + style.gap
                + style.name_padding;
            CursorPoint::new(
                f64::from(first + style.lead + style.icon_size / 2.0),
                f64::from(style.height / 2.0),
            )
        });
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
        assert_eq!(dropped, vec![(1, vec![PathBuf::from("/tmp/a.txt")])]);
    }
}
