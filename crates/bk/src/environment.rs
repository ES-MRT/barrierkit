use std::rc::Rc;

use freya_core::current_context::CurrentContext;
use freya_core::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct IsEnabled(bool);

impl Default for IsEnabled {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(PartialEq)]
pub(crate) struct EnvironmentScope<T> {
    value: T,
    inherited: bool,
    child: Element,
}

impl<T> EnvironmentScope<T> {
    pub(crate) fn new(value: T, child: impl IntoElement) -> Self {
        Self {
            value,
            inherited: false,
            child: child.into_element(),
        }
    }

    // A value of the app's or one SwiftUI has in its environment: the popovers opened below take it too.
    pub(crate) fn inherited(value: T, child: impl IntoElement) -> Self {
        Self {
            inherited: true,
            ..Self::new(value, child)
        }
    }
}

impl<T: Clone + PartialEq + 'static> Component for EnvironmentScope<T> {
    fn render(&self) -> impl IntoElement {
        let shared = use_provide_environment(self.value.clone());
        use_hook(|| {
            if self.inherited {
                Inherited::provide(shared);
            }
        });
        self.child.clone()
    }
}

// One `State` per scope takes the new value, so the readers that subscribed to it render again.
pub(crate) fn use_provide_environment<T: Clone + PartialEq + 'static>(value: T) -> State<T> {
    let mut shared = use_state(|| value.clone());
    shared.set_if_modified(value);
    use_hook(move || provide_context(shared));
    shared
}

// Gives a popup's content, which has scopes of its own, the values its opener inherits.
#[derive(Clone)]
pub(crate) struct Inherited(Rc<dyn Fn(Element) -> Element>);

impl Inherited {
    fn provide<T: Clone + PartialEq + 'static>(source: State<T>) {
        let outer = try_consume_context::<Self>();
        provide_context(Self(Rc::new(move |child| {
            let child = Mirror { source, child }.into_element();
            match &outer {
                Some(outer) => outer.around(child),
                None => child,
            }
        })));
    }

    pub(crate) fn current() -> Option<Self> {
        CurrentContext::try_with(|_| try_consume_context()).flatten()
    }

    pub(crate) fn around(&self, child: Element) -> Element {
        (self.0)(child)
    }
}

// Follows `source` and keeps its last value: a popup that fades out outlives the scope that opened it.
#[derive(PartialEq)]
struct Mirror<T: 'static> {
    source: State<T>,
    child: Element,
}

impl<T: Clone + PartialEq + 'static> Component for Mirror<T> {
    fn render(&self) -> impl IntoElement {
        let now = self.source.try_read().map(|value| value.clone());
        let shared = use_hook(|| {
            let shared = now.clone().map(State::create);
            if let Some(shared) = shared {
                provide_context(shared);
            }
            shared
        });
        if let (Some(mut shared), Some(now)) = (shared, now) {
            shared.set_if_modified(now);
        }
        self.child.clone()
    }
}

#[derive(PartialEq)]
pub(crate) struct DisabledScope {
    disabled: bool,
    child: Element,
}

impl DisabledScope {
    pub(crate) fn new(disabled: bool, child: impl IntoElement) -> Self {
        Self {
            disabled,
            child: child.into_element(),
        }
    }
}

// A disabled view stays disabled below an enabled one: the scope reads its parent before it provides its own value.
impl Component for DisabledScope {
    fn render(&self) -> impl IntoElement {
        let enabled = use_is_enabled() && !self.disabled;
        EnvironmentScope::inherited(IsEnabled(enabled), self.child.clone())
    }
}

pub fn use_environment<T: Clone + PartialEq + Default + 'static>() -> T {
    try_consume_context::<State<T>>().map_or_else(T::default, |shared| shared.read().clone())
}

pub fn use_is_enabled() -> bool {
    use_environment::<IsEnabled>().0
}

/// What a pressed link of a `Text` does, given by `.environment(..)`; without it the system opens the link.
#[derive(Clone, Default, PartialEq)]
pub struct OpenUrlAction(Option<Callback<String, ()>>);

impl OpenUrlAction {
    pub fn new(handler: impl Into<Callback<String, ()>>) -> Self {
        Self(Some(handler.into()))
    }

    pub fn call(&self, url: String) {
        match &self.0 {
            Some(handler) => handler.call(url),
            None => {
                spawn(async move { crate::portal::open_uri(&url, false).await });
            }
        }
    }
}

// A palette picture shows the item enabled, as Finder's palette, whatever the item's state in the bar.
pub(crate) fn use_disabled(disabled: bool) -> bool {
    (disabled || !use_is_enabled()) && !use_environment::<crate::titlebar::PalettePicture>().0
}

#[cfg(test)]
mod tests;
