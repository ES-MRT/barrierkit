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
mod tests;
