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
mod tests {
    use std::time::Duration;

    use freya_core::prelude::Label;
    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::Size2D;

    use ctdesign::Rgba;

    use super::{DisabledScope, EnvironmentScope, Inherited, use_environment, use_is_enabled};
    use crate::backdrop::Tint;
    use crate::buttons::{ComboButton, HelpLink};
    use crate::choices::RadioGroup;
    #[cfg(feature = "color-picker")]
    use crate::color_picker::ColorPicker;
    use crate::compact::{Face, Stepper, ToggleGroup, ToolbarOverflow};
    use crate::date::{CivilDate, CivilDateTime};
    use crate::date_picker::DatePicker;
    use crate::indicator::RatingIndicator;
    use crate::level::LevelSlider;
    use crate::media::{MediaButton, RoundButton};
    use crate::prelude::*;
    use crate::styles::{ControlState, Paints, resolve};
    use crate::views::group::DisclosureGroup;

    fn window(disabled: bool, view: impl Fn() -> Element + 'static) -> TestingRunner {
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

    fn pair(first: bool) -> Element {
        ToggleGroup::new("Format")
            .item("B", Face::Bold, "Bold", use_state(move || first))
            .item("I", Face::Italic, "Italic", use_state(|| false))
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
    fn a_disabled_toggle_button_still_shows_whether_it_is_on() {
        let on = || Button::new("Wi-Fi").toggled(true).into_element();
        let off = || Button::new("Wi-Fi").toggled(false).into_element();
        assert!(picture(true, on) != picture(false, on));
        assert!(picture(true, on) != picture(true, off));
    }

    fn pixels(view: fn() -> Element, activated: bool) -> Vec<u8> {
        let (mut controls, timers) =
            crate::platform::WindowControls::detached(&WindowOptions::new("Test", "test"));
        let (mut window, ()) = TestingRunner::new(
            view,
            Size2D::new(200.0, 60.0),
            move |runner| {
                controls.status.write().activated = activated;
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        window.render().to_vec()
    }

    #[test]
    fn an_inactive_window_dims_the_arrows_of_a_stepper_and_of_a_date_picker() {
        let stepper = || Stepper::new("Count", use_state(|| 3), 0, 9).into_element();
        let date = || {
            let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
            DatePicker::new("Date", day).into_element()
        };
        for view in [stepper, date] {
            assert!(pixels(view, true) != pixels(view, false));
        }
    }

    #[test]
    fn segments_with_symbols_are_as_wide_as_appkits() {
        fn picker() -> SegmentedControl {
            let choice = use_state(|| 0usize);
            SegmentedControl::new("View", choice).segment_image(Symbol::Folder, "Folder")
        }
        let width = |view: fn() -> Element| {
            let window = window(false, view);
            window.find(|node, element| {
                let role = element.accessibility().builder.role();
                (role == AccessibilityRole::Tab).then(|| node.layout().area.width().round())
            })
        };
        let mini = || picker().size(ControlSize::Mini).into_element();
        let extra_large = || picker().size(ControlSize::ExtraLarge).into_element();
        assert_eq!(width(|| picker().into_element()), Some(26.0));
        assert_eq!(width(mini), Some(19.0));
        assert_eq!(width(extra_large), Some(40.0));
    }

    #[test]
    fn segments_in_a_toolbar_are_as_wide_as_appkits_with_glass_and_without() {
        let width = |bar, glass: bool, hidden: bool, titles: &'static [&'static str]| {
            let view = move || {
                crate::compact::use_toolbar_items_or(bar);
                let picker = SegmentedControl::new("View", use_state(|| 0usize));
                let picker = titles
                    .iter()
                    .fold(picker, |picker, title| picker.segment(*title));
                let symbols = if titles.is_empty() { 4 } else { 0 };
                let picker = (0..symbols).fold(picker, |picker, _| {
                    picker.segment_image(Symbol::Folder, "Folder")
                });
                if hidden {
                    crate::compact::WithoutSharedBackground(picker.into_element()).into_element()
                } else {
                    picker.into_element()
                }
            };
            let (mut window, ()) = TestingRunner::new(
                move || rect().child(view()),
                Size2D::new(600.0, 60.0),
                move |runner| {
                    runner.provide_root_context(move || {
                        crate::platform::backdrop::NativeGlass(glass)
                    });
                },
                1.0,
            );
            window.sync_and_update();
            let role = AccessibilityRole::TabList;
            window.find(|node, element| {
                (element.accessibility().builder.role() == role).then(|| node.layout().area.width())
            })
        };
        let title = |text| crate::menu::measure_text_weight(text, 13.0, FontWeight::NORMAL).ceil();
        for (bar, symbol, end, middle) in [
            (WindowToolbarStyle::Unified, 40.0, 23.0, 21.0),
            (WindowToolbarStyle::UnifiedCompact, 37.0, 17.0, 17.0),
            (WindowToolbarStyle::Expanded, 37.0, 19.0, 19.0),
        ] {
            for (glass, hidden) in [(true, false), (false, false), (true, true)] {
                let rim = if glass { 0.0 } else { 2.0 * ctdesign::HAIRLINE };
                let width =
                    |titles| width(bar, glass, hidden, titles).map(|width: f32| width - rim);
                assert_eq!(width(&[]), Some(4.0 * symbol));
                assert_eq!(width(&["One", "Three"]), Some(2.0 * (title("Three") + end)));
                if !hidden {
                    let four = 4.0 * (title("Three") + middle);
                    assert_eq!(width(&["One", "Three", "Two", "Four"]), Some(four));
                }
            }
        }
    }

    #[test]
    fn segments_in_a_toolbar_without_glass_sit_on_the_capsule_of_a_tool_group() {
        let resolved = crate::theme::resolved();
        for (bar, height, inset) in [
            (WindowToolbarStyle::Unified, 38.0, 5.0),
            (WindowToolbarStyle::UnifiedCompact, 26.0, 3.0),
            (WindowToolbarStyle::Expanded, 30.0, 3.0),
        ] {
            let view = move || {
                crate::compact::use_toolbar_items_or(bar);
                SegmentedControl::new("View", use_state(|| 0usize))
                    .segment_image(Symbol::Folder, "Folder")
                    .into_element()
            };
            let boxes = |fill| {
                let fill = Fill::Color(crate::theme::color(fill));
                window(false, view).find_many(|node, element| {
                    let area = node.layout().area;
                    (element.style().background == fill).then(|| (area.min_y(), area.height()))
                })
            };
            assert_eq!(boxes(resolved.toolgroup.bg), [(0.0, height)]);
            assert_eq!(
                boxes(ctdesign::GLASS_CONTROL.selected_light),
                [(inset, height - 2.0 * inset)]
            );
        }
    }

    #[test]
    fn a_format_group_is_24_wide_per_item_with_a_line_between_two_that_are_off() {
        let lines = |on: fn() -> Element| {
            window(false, on).find_many(|node, _| {
                let area = node.layout().area;
                (area.width() == 1.0 && area.height() == 14.0).then(|| area.min_x())
            })
        };
        assert_eq!(lines(|| toggles(true)), [] as [f32; 0]);
        assert_eq!(lines(|| pair(false)), [24.0]);
        assert_eq!(lines(|| pair(true)), [] as [f32; 0]);
    }

    #[test]
    fn a_disabled_checkbox_or_radio_is_gray_whatever_its_tint_and_a_switch_keeps_it() {
        const RED: Tint = Tint::Color(Rgba::rgb8(255, 0, 0));
        fn check() -> Checkbox {
            Checkbox::new("On", use_state(|| true))
        }
        fn radio() -> RadioGroup {
            RadioGroup::new("R", use_state(|| 0usize)).option("On")
        }
        fn switch() -> Switch {
            Switch::new("On", use_state(|| true))
        }
        let red_check = || check().tint(RED).into_element();
        let red_radio = || radio().tint(RED).into_element();
        let red_switch = || switch().tint(RED).into_element();
        assert!(picture(false, red_check) != picture(false, || check().into_element()));
        assert!(picture(true, red_check) == picture(true, || check().into_element()));
        assert!(picture(true, red_radio) == picture(true, || radio().into_element()));
        assert!(picture(true, red_switch) != picture(true, || switch().into_element()));
        assert!(picture(true, red_switch) != picture(false, red_switch));
    }

    #[test]
    fn a_tinted_toggle_mixes_its_color_as_the_accent() {
        let fill = window(false, || rect().into_element()).run_in(|| {
            let tint = Tint::Color(Rgba::rgb8(0x34, 0xc7, 0x59));
            let style: SwitchStyle = resolve(&Theme::tengen());
            Paints::current(ControlState::default())
                .color(style.tinted(tint).fill.resolve(ControlState::default()))
                .to_rgba8()
        });
        assert!([[0x33, 0xc2, 0x57, 255], [0x39, 0xc8, 0x5d, 255]].contains(&fill));
    }

    #[test]
    fn a_lone_toolbar_overflow_has_the_size_of_a_toolbar_item() {
        let window = window(false, || ToolbarOverflow::new(Vec::new()).into_element());
        let button = window.find(|node, element| {
            let role = element.accessibility().builder.role();
            (role == AccessibilityRole::Button).then(|| node.layout().area.size.to_tuple())
        });
        let height = ctdesign::TOOLGROUP.height as f32;
        assert_eq!(button, Some((height, height)));
    }

    #[test]
    fn a_stepper_shows_its_arrows_alone_until_a_style_places_the_value() {
        let labels = |view: fn() -> Element| {
            window(false, view)
                .find_many(|_, element| Label::try_downcast(element).map(|label| label.text))
        };
        let plain = || Stepper::new("Count", use_state(|| 3), 0, 9).into_element();
        let leading = || {
            Stepper::new("Count", use_state(|| 3), 0, 9)
                .style(|style| StepperStyle {
                    value_position: Some(Edge::Leading),
                    ..style
                })
                .into_element()
        };
        assert!(labels(plain).is_empty());
        assert_eq!(labels(leading), ["3"]);
    }

    #[test]
    fn the_separators_of_a_path_take_the_gray_of_its_names() {
        let style = PathControlStyle::tengen();
        for part in [style.label, style.chevron] {
            let paint = part.resolve(ControlState::default());
            assert!(*paint == ShapeStyle::Role(Role::SecondaryLabel));
        }
    }

    #[cfg(feature = "color-picker")]
    #[test]
    fn the_wheel_of_an_expanded_color_picker_runs_red_to_yellow_green_blue_and_pink_from_the_right()
    {
        let image = window(false, || {
            ColorPicker::new("Color", use_state(|| Rgba::rgb8(0, 0, 0)))
                .style(|style| style.expanded())
                .into_element()
        })
        .render()
        .to_vec();
        let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&image))
            .and_then(|image| {
                image.make_raster_image(None, skia_safe::image::CachingHint::Disallow)
            })
            .unwrap();
        let pixels = image.peek_pixels().unwrap();
        let (x, y) = (47 + 1 + 12, 12);
        let strongest = |x, y| {
            let color = pixels.get_color((x, y));
            [color.r(), color.g(), color.b()]
        };
        let [r, g, b] = strongest(x + 6, y);
        assert!(r > g && r > b);
        let [r, g, b] = strongest(x, y + 6);
        assert!(r > b && g > b);
        let [r, g, b] = strongest(x - 7, y);
        assert!(g > r && b > r);
        let [r, g, b] = strongest(x, y - 7);
        assert!(r > g && b > g);
    }

    #[test]
    fn a_disabled_slider_is_gray_whatever_its_tint() {
        let plain = || Slider::new("Size", use_state(|| 0.6)).into_element();
        let tinted = || {
            Slider::new("Size", use_state(|| 0.6))
                .tint(Tint::Color(Rgba::rgb8(255, 0, 0)))
                .into_element()
        };
        assert!(picture(false, tinted) != picture(false, plain));
        assert!(picture(true, tinted) == picture(true, plain));
    }

    #[test]
    fn the_ticks_of_a_slider_are_two_points_under_fourteen_of_its_top() {
        let ticks = window(false, || {
            Slider::stepped("Size", 5, use_state(|| 0.0)).into_element()
        })
        .find_many(|node, _| {
            let area = node.layout().area;
            (area.width() == 2.0 && area.height() == 2.0).then_some(area.min_y())
        });
        assert_eq!(ticks, [14.0; 5]);
    }

    #[test]
    fn a_slider_that_reduces_motion_keeps_the_size_of_its_held_knob() {
        window(false, || {
            let mut reduced = crate::theme::resolved();
            reduced.reduced_motion = true;
            let slider = SliderStyle::tengen();
            assert!(slider.knob_pressed_scale > 1.0);
            assert_eq!(slider.accessible(&reduced).knob_pressed_scale, 1.0);
            let level = LevelSliderStyle::tengen().accessible(&reduced);
            assert_eq!(level.knob_pressed_scale, 1.0);
            rect().into_element()
        });
    }

    #[test]
    fn a_slider_knob_stretches_along_its_track_only_while_it_travels_to_a_click() {
        use std::time::Duration;
        let scale = |window: &TestingRunner| {
            window.find(|_, element| {
                element
                    .effect()
                    .and_then(|effect| effect.scale)
                    .map(|scale| (scale.x, scale.y))
            })
        };
        let mut window = window(false, || {
            Slider::new("Size", use_state(|| 0.0))
                .style(|style| SliderStyle {
                    width: 200.0,
                    knob_pressed_scale: 1.0,
                    ..style
                })
                .into_element()
        });
        assert_eq!(scale(&window), None);
        window.click_cursor((190.0, 8.0));
        let mut widest = 0.0f32;
        for _ in 0..40 {
            window.poll_n(Duration::from_millis(5), 2);
            if let Some((along, across)) = scale(&window) {
                assert!((along + across - 2.0).abs() < 1e-4);
                widest = widest.max(along - 1.0);
            }
        }
        assert!((0.02..=ctdesign::SLIDER.knob_stretch_max).contains(&widest));
        window.poll_n(Duration::from_millis(5), 120);
        assert_eq!(scale(&window), None);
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

    #[test]
    fn the_track_of_a_level_slider_spans_its_width_as_its_fill_does() {
        let bar = |view: fn() -> Element| {
            window(false, view).find_many(|node, _| {
                let area = node.layout().area;
                (area.height() == ctdesign::SLIDER.track).then_some((area.min_x(), area.max_x()))
            })
        };
        assert_eq!(
            bar(|| LevelSlider::new("Volume", use_state(|| 0.0)).into_element())[0],
            (0.0, 200.0)
        );
        assert_eq!(
            bar(|| LevelSlider::new("Volume", use_state(|| 1.0)).into_element())[1].0,
            0.0
        );
    }

    #[test]
    fn a_disabled_disclosure_group_dims_its_title_and_stays_closed_on_a_click() {
        let group = || {
            DisclosureGroup::new("Advanced")
                .child(Text::new("Row"))
                .into_element()
        };
        assert!(picture(true, group) != picture(false, group));
        let opens = |disabled| {
            let mut window = window(disabled, group);
            window.click_cursor((30.0, 10.0));
            window.sync_and_update();
            window
                .find(|_, element| Label::try_downcast(element).filter(|label| label.text == "Row"))
                .is_some()
        };
        assert!(opens(false));
        assert!(!opens(true));
    }

    #[test]
    fn a_disabled_control_is_announced_and_takes_no_focus() {
        let views: [(fn() -> Element, usize); 8] = [
            (|| HelpLink::new().into_element(), 1),
            (|| MediaButton::new("Play").into_element(), 1),
            (|| RoundButton::new(Symbol::Plus, "Add").into_element(), 1),
            (
                || {
                    let stars = RatingIndicator::new("Stars", use_state(|| 2));
                    stars.editable(true).into_element()
                },
                1,
            ),
            (|| ComboButton::new("Save", Vec::new()).into_element(), 2),
            (|| toggles(true), 1),
            (|| volume().into_element(), 1),
            (|| DisclosureGroup::new("Advanced").into_element(), 1),
        ];
        for (view, controls) in views {
            let states = |disabled| {
                window(disabled, view).find_many(|_, element| {
                    let node = element.accessibility();
                    let control = [AccessibilityRole::Button, AccessibilityRole::Slider]
                        .contains(&node.builder.role());
                    control.then(|| {
                        (
                            node.builder.is_disabled(),
                            node.a11y_focusable == Focusable::Enabled,
                        )
                    })
                })
            };
            assert_eq!(states(false), vec![(false, true); controls]);
            assert_eq!(states(true), vec![(true, false); controls]);
        }
    }

    thread_local! {
        static SCOPES: std::cell::RefCell<Option<Inherited>> = const { std::cell::RefCell::new(None) };
        static WORD: std::cell::Cell<Option<State<&'static str>>> = const { std::cell::Cell::new(None) };
    }

    #[derive(Clone, Copy, Default, PartialEq)]
    struct Word(&'static str);

    #[derive(PartialEq)]
    struct Shown;

    impl Component for Shown {
        fn render(&self) -> impl IntoElement {
            SCOPES.set(Inherited::current());
            let (Word(word), enabled) = (use_environment(), use_is_enabled());
            label().text(format!("{word} {enabled}"))
        }
    }

    #[test]
    fn a_popup_takes_the_environment_of_its_opener_and_follows_it_until_that_closes() {
        let text = |window: &TestingRunner| {
            window
                .find(|_, element| Label::try_downcast(element).map(|label| label.text.to_string()))
        };
        let opener = || {
            let word = use_state(|| "one");
            WORD.set(Some(word));
            let shown = EnvironmentScope::inherited(Word(*word.read()), Shown);
            DisabledScope::new(true, EnvironmentScope::inherited(Word("outer"), shown))
        };
        let size = Size2D::new(100.0, 100.0);
        let (mut window, ()) = TestingRunner::new(opener, size, |_| {}, 1.0);
        window.sync_and_update();
        let scopes = SCOPES.take().expect("the scopes of the opener");
        let popup = move || scopes.around(Shown.into_element());
        let (mut popup, ()) = TestingRunner::new(popup, size, |_| {}, 1.0);
        popup.sync_and_update();
        assert_eq!(text(&popup).as_deref(), Some("one false"));
        window.run_in(|| WORD.get().expect("the word").set("two"));
        window.sync_and_update();
        popup.poll_n(Duration::ZERO, 2);
        assert_eq!(text(&popup).as_deref(), Some("two false"));
        drop(window);
        popup.poll_n(Duration::ZERO, 2);
        assert_eq!(text(&popup).as_deref(), Some("two false"));
    }
}
