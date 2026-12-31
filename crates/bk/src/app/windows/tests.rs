use super::*;

#[test]
fn a_growth_step_waits_while_the_system_sizes_the_window() {
    let floating = WindowStatus::default();
    let tiled = WindowStatus {
        sized_by_system: true,
        ..floating
    };
    assert_eq!(growth_step(22.4, 10, &tiled), 0);
    assert_eq!(growth_step(22.4, 10, &floating), 12);
}
