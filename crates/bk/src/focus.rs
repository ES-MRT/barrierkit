use std::rc::Rc;

use freya_core::prelude::*;

pub struct FocusState<T: 'static> {
    targets: State<Vec<(T, AccessibilityId)>>,
    forgotten: State<Vec<AccessibilityId>>,
    // A value set before its control mounts, and what had the focus then.
    wanted: State<Option<(T, AccessibilityId)>>,
}

impl<T> Clone for FocusState<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for FocusState<T> {}

impl<T> PartialEq for FocusState<T> {
    fn eq(&self, other: &Self) -> bool {
        self.targets == other.targets
    }
}

pub fn use_focus_state<T: 'static>() -> FocusState<T> {
    FocusState {
        targets: use_state(Vec::new),
        forgotten: use_state(Vec::new),
        wanted: use_state(|| None),
    }
}

impl<T: Clone + PartialEq + 'static> FocusState<T> {
    pub fn get(&self) -> Option<T> {
        self.targets
            .read()
            .iter()
            .find(|(_, id)| id.is_focused())
            .map(|(value, _)| value.clone())
    }

    pub fn set(&self, value: Option<T>) {
        self.sweep();
        let mut wanted = self.wanted;
        wanted.set(None);
        let targets = self.targets.peek();
        match value {
            Some(value) => match targets.iter().find(|(target, _)| *target == value) {
                Some((_, id)) => id.request_focus(),
                None => wanted.set(Some((value, focused_id()))),
            },
            None => targets.iter().for_each(|(_, id)| id.request_unfocus()),
        }
    }

    fn register(&self, value: T, id: AccessibilityId) {
        self.sweep();
        let (mut targets, mut wanted) = (self.targets, self.wanted);
        // The focus went elsewhere since: the control that comes late does not take it.
        let taken = wanted.write().take_if(|(target, _)| *target == value);
        if taken.is_some_and(|(_, focused)| focused == focused_id()) {
            id.request_focus();
        }
        targets.write().push((value, id));
    }

    fn forget(&self, id: AccessibilityId) {
        let (mut targets, mut forgotten) = (self.targets, self.forgotten);
        if let Some(mut targets) = targets.try_write() {
            targets.retain(|(_, target)| *target != id);
        } else if let Some(mut forgotten) = forgotten.try_write() {
            forgotten.push(id);
        }
    }

    // A target forgotten while the list was borrowed waits here until the next write at event time.
    fn sweep(&self) {
        if self.forgotten.peek().is_empty() {
            return;
        }
        let (mut targets, mut forgotten) = (self.targets, self.forgotten);
        let gone = std::mem::take(&mut *forgotten.write());
        targets.write().retain(|(_, id)| !gone.contains(id));
    }
}

fn focused_id() -> AccessibilityId {
    *Platform::get()
        .current_window()
        .focused_accessibility_id
        .peek()
}

type Unregister = Rc<dyn Fn()>;

#[derive(Clone)]
struct FocusTag(Rc<dyn Fn(AccessibilityId) -> Unregister>);

fn tag<T: Clone + PartialEq + 'static>(state: FocusState<T>, value: T) -> FocusTag {
    FocusTag(Rc::new(move |id| {
        state.register(value.clone(), id);
        Rc::new(move || state.forget(id))
    }))
}

struct Registration(Option<Unregister>);

impl Drop for Registration {
    fn drop(&mut self) {
        if let Some(unregister) = self.0.take() {
            unregister();
        }
    }
}

pub(crate) fn use_focus_target(id: AccessibilityId) {
    use_hook(move || {
        Rc::new(Registration(
            try_consume_context::<FocusTag>().map(|tag| (tag.0)(id)),
        ))
    });
}

#[derive(PartialEq)]
pub(crate) struct Focused<T: 'static> {
    state: FocusState<T>,
    value: T,
    child: Element,
}

impl<T: 'static> Focused<T> {
    pub(crate) fn new(state: FocusState<T>, value: T, child: impl IntoElement) -> Self {
        Self {
            state,
            value,
            child: child.into_element(),
        }
    }
}

// The tag reads `value` once, when the scope is created: a control below registers under it as it mounts.
impl<T: Clone + PartialEq + 'static> Component for Focused<T> {
    fn render(&self) -> impl IntoElement {
        let (state, value) = (self.state, self.value.clone());
        use_provide_context(move || tag(state, value));
        self.child.clone()
    }
}

#[derive(PartialEq)]
pub(crate) struct DefaultFocus<T: 'static> {
    state: FocusState<T>,
    value: T,
    child: Element,
}

impl<T: 'static> DefaultFocus<T> {
    pub(crate) fn new(state: FocusState<T>, value: T, child: impl IntoElement) -> Self {
        Self {
            state,
            value,
            child: child.into_element(),
        }
    }
}

// The effect runs after the children have mounted and registered their ids.
impl<T: Clone + PartialEq + 'static> Component for DefaultFocus<T> {
    fn render(&self) -> impl IntoElement {
        let (state, value) = (self.state, self.value.clone());
        use_after_side_effect(move || state.set(Some(value.clone())));
        self.child.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::prelude::{Button, EnvironmentModifiers, TextField, VStack};

    #[test]
    fn a_field_that_appears_takes_the_focus_it_was_given_before_unless_the_focus_moved_on() {
        type Parts = (FocusState<u8>, State<u8>, State<String>);
        thread_local!(static PARTS: Cell<Option<Parts>> = const { Cell::new(None) });
        let app = || {
            let parts: Parts = (use_focus_state(), use_state(|| 0), use_state(String::new));
            PARTS.set(Some(parts));
            let (focus, shown, text) = parts;
            VStack::new()
                .child(Button::new("Add"))
                .maybe_child((*shown.read() > 0).then(|| {
                    TextField::new(text, "Name")
                        .focused(focus, 1)
                        .into_element()
                }))
                .maybe_child((*shown.read() > 1).then(|| {
                    TextField::new(text, "Mail")
                        .focused(focus, 2)
                        .into_element()
                }))
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let turn = |window: &mut TestingRunner, act: &dyn Fn(Parts)| {
            window.run_in(|| act(PARTS.get().expect("the parts")));
            window.sync_and_update();
            window.sync_and_update();
            window.run_in(|| PARTS.get().expect("the parts").0.get())
        };
        let appeared = turn(&mut window, &|(focus, mut shown, _)| {
            shown.set(1);
            focus.set(Some(1));
        });
        assert_eq!(appeared, Some(1));
        turn(&mut window, &|(focus, ..)| focus.set(Some(2)));
        window.press_key(Key::Named(NamedKey::Tab));
        window.sync_and_update();
        let late = turn(&mut window, &|(_, mut shown, _)| shown.set(2));
        assert_eq!(late, None);
    }
}
