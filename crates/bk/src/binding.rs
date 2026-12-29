use freya_core::prelude::*;

/// SwiftUI's `Binding`: a value a control reads and writes where it lives. A `State` converts into one.
#[derive(Clone, PartialEq)]
pub struct Binding<T: 'static>(Source<T>);

#[derive(Clone, PartialEq)]
enum Source<T: 'static> {
    State(State<T>),
    Closures(Callback<(), T>, Callback<T, ()>),
}

impl<T: 'static> Binding<T> {
    /// `Binding(get:set:)`: the control draws what `get` returns and hands `set` the user's new value.
    pub fn new(get: impl Fn() -> T + 'static, set: impl FnMut(T) + 'static) -> Self {
        Self(Source::Closures(
            Callback::new(move |()| get()),
            Callback::new(set),
        ))
    }
}

impl<T: Clone + 'static> Binding<T> {
    pub(crate) fn get(&self) -> T {
        match &self.0 {
            Source::State(state) => state.read().clone(),
            Source::Closures(get, _) => get.call(()),
        }
    }

    pub(crate) fn set(&self, value: T) {
        match &self.0 {
            Source::State(state) => {
                let mut state = *state;
                state.set(value);
            }
            Source::Closures(_, set) => set.call(value),
        }
    }
}

impl<T: 'static> From<State<T>> for Binding<T> {
    fn from(state: State<T>) -> Self {
        Self(Source::State(state))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use accesskit::Role;
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::controls::SegmentedControl;

    thread_local! {
        static MODE: Cell<Option<State<usize>>> = const { Cell::new(None) };
        static PICKED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    #[derive(PartialEq)]
    struct Switcher {
        mode: usize,
    }

    impl Component for Switcher {
        fn render(&self) -> impl IntoElement {
            let mode = self.mode;
            let selection = Binding::new(
                move || mode,
                |picked| {
                    PICKED.with_borrow_mut(|all| all.push(picked));
                    MODE.get().expect("the mode").set(picked);
                },
            );
            SegmentedControl::new("View", selection)
                .segment("Icons")
                .segment("List")
                .segment("Columns")
        }
    }

    fn window() -> impl IntoElement {
        let mode = use_state(|| 0);
        MODE.set(Some(mode));
        Switcher { mode: *mode.read() }
    }

    fn tabs(window: &TestingRunner) -> Vec<(bool, (f64, f64))> {
        window.find_many(|node, element| {
            let builder = &element.accessibility().builder;
            (builder.role() == Role::Tab).then(|| {
                let center = node.layout().area.center();
                (
                    builder.is_selected() == Some(true),
                    (f64::from(center.x), f64::from(center.y)),
                )
            })
        })
    }

    fn selected(window: &TestingRunner) -> Option<usize> {
        tabs(window).iter().position(|(selected, _)| *selected)
    }

    #[test]
    fn a_control_follows_a_value_kept_elsewhere_and_reports_only_what_the_user_picks() {
        let (mut runner, ()) = TestingRunner::new(window, Size2D::new(400.0, 100.0), |_| {}, 1.0);
        runner.sync_and_update();
        // A menu changes the mode twice, the second time before the window draws the first.
        for mode in [2, 1] {
            runner.run_in(|| MODE.get().expect("the mode").set(mode));
        }
        runner.poll_n(std::time::Duration::ZERO, 5);
        assert_eq!(selected(&runner), Some(1));
        assert!(PICKED.take().is_empty());
        let columns = tabs(&runner)[2].1;
        runner.click_cursor(columns);
        // The menu answers before the window draws the pick: the menu wins.
        runner.run_in(|| MODE.get().expect("the mode").set(0));
        runner.poll_n(std::time::Duration::ZERO, 5);
        assert_eq!(PICKED.take(), [2]);
        assert_eq!(selected(&runner), Some(0));
    }
}
