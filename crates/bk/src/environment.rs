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
    child: Element,
}

impl<T> EnvironmentScope<T> {
    pub(crate) fn new(value: T, child: impl IntoElement) -> Self {
        Self {
            value,
            child: child.into_element(),
        }
    }
}

impl<T: Clone + PartialEq + 'static> Component for EnvironmentScope<T> {
    fn render(&self) -> impl IntoElement {
        use_provide_environment(self.value.clone());
        self.child.clone()
    }
}

// One `State` per scope takes the new value, so the readers that subscribed to it render again.
pub(crate) fn use_provide_environment<T: Clone + PartialEq + 'static>(value: T) {
    let mut shared = use_state(|| value.clone());
    shared.set_if_modified(value);
    use_hook(move || provide_context(shared));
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
        EnvironmentScope::new(IsEnabled(enabled), self.child.clone())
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
mod tests {
    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::Size2D;

    use crate::backdrop::Tint;
    use crate::buttons::{ComboButton, HelpLink};
    use crate::compact::{Face, ToggleGroup};
    use crate::level::LevelSlider;
    use crate::prelude::*;

    fn window(disabled: bool, view: fn() -> Element) -> TestingRunner {
        let (mut window, ()) = TestingRunner::new(
            move || rect().child(view()).disabled(disabled),
            Size2D::new(200.0, 60.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window
    }

    fn picture(disabled: bool, view: fn() -> Element) -> Vec<u8> {
        window(disabled, view).render().to_vec()
    }

    fn toggles(on: bool) -> Element {
        ToggleGroup::new("Format")
            .item("B", Face::Bold, "Bold", use_state(move || on))
            .into_element()
    }

    fn volume() -> LevelSlider {
        LevelSlider::new("Volume", use_state(|| 0.6))
    }

    fn fat_symbol() -> Element {
        volume()
            .style(|style| LevelSliderStyle {
                fill: StateValue::new(ShapeStyle::Clear),
                ..style.fat(Symbol::SpeakerWave)
            })
            .into_element()
    }

    #[test]
    fn a_disabled_help_link_dims_its_bezel_and_its_sign() {
        let sign = || {
            HelpLink::new()
                .style(|style| HelpLinkStyle {
                    background: StateValue::new(ShapeStyle::Clear),
                    ..style
                })
                .into_element()
        };
        let bezel = || {
            HelpLink::new()
                .style(|style| HelpLinkStyle {
                    label: StateValue::new(ShapeStyle::Clear),
                    ..style
                })
                .into_element()
        };
        assert!(picture(true, sign) != picture(false, sign));
        assert!(picture(true, bezel) != picture(false, bezel));
    }

    #[test]
    fn a_disabled_combo_button_dims_its_label_and_its_chevron() {
        let label = || {
            ComboButton::new("Save", Vec::new())
                .indicator(rect)
                .into_element()
        };
        let chevron = || {
            ComboButton::new("Save", Vec::new())
                .label(rect)
                .into_element()
        };
        let borderless = || {
            ComboButton::new("Save", Vec::new())
                .indicator(rect)
                .style(ComboButtonStyle::borderless)
                .into_element()
        };
        for view in [label, chevron, borderless] {
            assert!(picture(true, view) != picture(false, view));
        }
    }

    #[test]
    fn a_disabled_toggle_group_dims_and_still_shows_which_toggle_is_on() {
        let (on, off) = (|| toggles(true), || toggles(false));
        assert!(picture(true, on) != picture(false, on));
        assert!(picture(true, off) != picture(false, off));
        assert!(picture(true, on) != picture(true, off));
    }

    #[test]
    fn a_disabled_level_slider_is_gray_whatever_its_tint() {
        let plain = || volume().into_element();
        let tinted = || {
            volume()
                .tint(Tint::Color(Rgba::rgb8(255, 0, 0)))
                .into_element()
        };
        assert!(picture(false, tinted) != picture(false, plain));
        assert!(picture(true, tinted) == picture(true, plain));
        assert!(picture(true, fat_symbol) != picture(false, fat_symbol));
    }
}
