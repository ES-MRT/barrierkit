use freya_core::prelude::WritableUtils;

use super::{highlight_color, line_ends};
use crate::platform::{WindowControls, WindowOptions, WindowStatus};

#[test]
fn selected_text_turns_gray_in_an_inactive_window() {
    let highlight = |activated| {
        let (controls, _) = WindowControls::detached(&WindowOptions::new("Notes", "notes"));
        let mut status = controls.status;
        status.set(WindowStatus {
            activated,
            ..WindowStatus::default()
        });
        let (window, ()) = freya_testing::TestingRunner::new(
            freya_core::prelude::rect,
            torin::prelude::Size2D::new(100.0, 100.0),
            move |runner| {
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.run_in(|| (highlight_color(), crate::theme::resolved().text_highlight))
    };
    let (active, system) = highlight(true);
    assert_eq!(active, crate::theme::color(system));
    let (inactive, _) = highlight(false);
    assert_eq!((inactive.r(), inactive.g()), (inactive.b(), inactive.b()));
}

#[test]
fn a_selection_reaches_the_trailing_edge_of_every_line_it_goes_past() {
    let edges = (0.0, 200.0);
    assert_eq!(
        line_ends((30.0, 0.0, 16.0), (50.0, 48.0, 64.0), edges),
        Some([(30.0, 0.0, 200.0, 16.0), (0.0, 16.0, 200.0, 48.0)])
    );
    assert_eq!(
        line_ends((30.0, 16.0, 32.0), (50.0, 16.0, 32.0), edges),
        None
    );
}
