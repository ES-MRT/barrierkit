use super::*;

impl WindowControls {
    /// How many times a detached window was asked to move since the last call.
    pub(crate) fn asked_moves(&self) -> usize {
        std::mem::take(&mut *self.queue.borrow_mut())
            .iter()
            .filter(|command| matches!(command, WindowCommand::Move(_)))
            .count()
    }
}

#[test]
fn a_split_minimum_stays_between_the_scenes_limits() {
    assert_eq!(min_width_within(545, None, None), 545);
    assert_eq!(min_width_within(300, Some((480, 360)), None), 480);
    assert_eq!(min_width_within(795, Some((480, 360)), Some((600, 0))), 600);
    assert_eq!(min_width_within(795, None, Some((0, 900))), 795);
}
