use ctdesign::{
    ControlSize, GLASS_CONTROL, GLASS_SEARCH_GLYPH_IN_BOUNCE, GLASS_SEARCH_GLYPH_IN_MS, SEGMENTED,
    STEPPER, TOOLBAR_LABEL_GAP, TOOLBAR_LABEL_SIZE, TOOLBAR_PALETTE_SEARCH_WIDTH,
    TOOLBAR_PILL_HEIGHT, TOOLBAR_PILL_PADDING_X, TOOLBAR_SEARCH_COLLAPSE_BOUNCE,
    TOOLBAR_SEARCH_COLLAPSE_MS, TOOLBAR_SEARCH_EXPAND_BOUNCE, TOOLBAR_SEARCH_EXPAND_MS,
    TOOLBAR_SEARCH_GLYPH_BOUNCE, TOOLBAR_SEARCH_GLYPH_MS, TOOLBAR_SEARCH_INK_WIDTH,
    TOOLBAR_SEARCH_OPEN_WIDTH, TOOLBAR_SEARCH_RING_MS, TOOLGROUP,
};
use freya_core::prelude::*;
use std::borrow::Cow;
use std::rc::Rc;
use std::time::Duration;

use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Position, Size};

use crate::accessibility::adjustable;
use crate::buttons::open_menu_below;
use crate::controls::{dimmed, edge_label, labeled, opacity_when, segment_divider, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::{use_disabled, use_environment, use_is_enabled, use_provide_environment};
use crate::gesture::LongPressGesture;
use crate::i18n::text;
use crate::interaction::{control_state, use_interaction};
use crate::layout::ambient;
use crate::menu::MenuItem;
use crate::modifiers::ViewModifiers;
use crate::platform::{Timer, use_owned_timers};
use crate::search_popover::{Entry, SearchResults, moved_cursor, use_search_popover};
use crate::style::text_style;
use crate::styles::Painted;
use crate::styles::{
    Animation, Axis, ControlState, IconButtonStyle, Paints, Role, SearchFieldStyle, ShapeStyle,
    StateValue, StepperStyle, Theme, ToggleGroupStyle, ToolbarSearchStyle, resolve,
};
use crate::symbol::{Symbol, item_symbol, stroked_symbol};
use crate::titlebar::WindowToolbarStyle;
use crate::toolbar::ToolbarDisplayMode;

#[derive(Clone, Copy, Default, PartialEq)]
struct ToolbarItems(Option<WindowToolbarStyle>);

// Toolbar items are glass capsules, 36 high in the unified bar, 24 in the compact one and 28 in the expanded one.
pub(crate) fn use_toolbar_items(style: Option<WindowToolbarStyle>) {
    use_provide_environment(ToolbarItems(style));
}

pub(crate) fn use_toolbar_items_or(style: WindowToolbarStyle) {
    use_hook(|| {
        if try_consume_context::<State<ToolbarItems>>().is_none() {
            provide_context(State::create(ToolbarItems(Some(style))));
        }
    });
}

pub(crate) fn toolbar_style() -> Option<WindowToolbarStyle> {
    use_environment::<ToolbarItems>().0
}

#[derive(Clone, Copy, Default, PartialEq)]
struct ToolbarItemAlone(bool);

// A group of one gives its item the whole capsule, which SwiftUI lights whole under the pointer.
pub(crate) fn use_toolbar_item_alone(alone: bool) {
    use_provide_environment(ToolbarItemAlone(alone));
}

pub(crate) fn toolbar_item_alone() -> bool {
    use_environment::<ToolbarItemAlone>().0
}

#[derive(Clone, Copy, Default, PartialEq)]
struct SharedBackgroundHidden(bool);

#[derive(PartialEq)]
pub(crate) struct WithoutSharedBackground(pub(crate) Element);

impl Component for WithoutSharedBackground {
    fn render(&self) -> impl IntoElement {
        use_provide_environment(SharedBackgroundHidden(true));
        self.0.clone()
    }
}

// A toolbar item that sits on its own native glass capsule, as SwiftUI's segmented control, search field and buttons do.
pub(crate) fn toolbar_glass() -> bool {
    crate::glass::native_glass() && toolbar_style().is_some() && !shared_background_hidden()
}

pub(crate) fn shared_background_hidden() -> bool {
    use_environment::<SharedBackgroundHidden>().0
}

// The compact and expanded toolbars draw their items on a platter narrower than their slots: slot width, height, inset.
pub(crate) fn slim_toolbar_items() -> Option<(f32, f32, f32)> {
    match toolbar_style()? {
        WindowToolbarStyle::Unified | WindowToolbarStyle::Preference => None,
        WindowToolbarStyle::UnifiedCompact => Some((
            TOOLGROUP.compact_width as f32,
            TOOLGROUP.compact_height as f32,
            TOOLGROUP.compact_inset as f32,
        )),
        WindowToolbarStyle::Expanded => Some((
            TOOLGROUP.expanded_width,
            TOOLGROUP.expanded_height as f32,
            TOOLGROUP.expanded_inset as f32,
        )),
    }
}

pub(crate) fn toolbar_item_height() -> f32 {
    slim_toolbar_items().map_or(TOOLGROUP.height as f32, |(_, height, _)| height)
}

// The glass of a control on its own capsule: the item without its HAIRLINE rim.
pub(crate) fn toolbar_glass_height() -> f32 {
    slim_toolbar_items().map_or(GLASS_CONTROL.height, |(_, height, _)| {
        height - 2.0 * ctdesign::HAIRLINE
    })
}

#[derive(PartialEq)]
pub struct IconButton {
    symbol: Symbol,
    label: Cow<'static, str>,
    disabled: bool,
    refuses_first_responder: bool,
    on_press: Option<Callback<(), ()>>,
    menu: Option<(Vec<MenuItem>, Callback<String, ()>)>,
    style: Theme,
    overrides: Overrides,
}

impl IconButton {
    pub fn new(symbol: Symbol, label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            symbol,
            label: label.into(),
            disabled: false,
            refuses_first_responder: false,
            on_press: None,
            menu: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(IconButtonStyle) -> IconButtonStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `NSButton.refusesFirstResponder`: a click presses it without taking the keyboard focus, so the view under
    /// it keeps its accented selection.
    pub fn refuses_first_responder(mut self, refuses: bool) -> Self {
        self.refuses_first_responder = refuses;
        self
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }

    /// `NSSegmentedControl.setMenu(_:forSegment:)`: a long press or a secondary click opens `items` below
    /// the button instead of pressing it, as Finder's Back and Forward list the folders visited.
    pub fn menu(
        mut self,
        items: Vec<MenuItem>,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.menu = Some((items, on_activate.into()));
        self
    }
}

forward_overrides!(IconButton);

impl Component for IconButton {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction().refusing_first_responder(self.refuses_first_responder);
        let style: IconButtonStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let enabled = !disabled;
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let pressed = enabled && interaction.pressed();
        let scale = crate::animation::use_animated(
            if pressed { style.pressed_scale } else { 1.0 },
            style.animation,
        );
        let on_press = self.on_press.clone();
        let mut area = use_state(Area::default);
        // A long press that opened the menu has no press of its own when the pointer comes up.
        let mut held = use_state(|| false);
        let (width, height) = style.size;
        let radius = style.shape.corner_radius(width, height, ambient());
        let opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);

        let button = interaction
            .attach(rect(), enabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .width(Size::px(width))
            .height(Size::px(height))
            .corner_radius(radius)
            .center()
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .maybe(scale != 1.0, |el| el.scale(scale))
            .map(on_press.filter(|_| enabled), |el, on_press| {
                el.on_press(move |_| {
                    let opened = *held.peek();
                    match opened {
                        true => held.set(false),
                        false => on_press.call(()),
                    }
                })
            })
            .child(item_symbol(
                self.symbol,
                style.icon_size,
                style.stroke,
                crate::styles::on_selection(style.icon.resolve(state))
                    .unwrap_or_else(|| paints.color(style.icon.resolve(state))),
            ));
        let root = interaction.focus_ring(
            dimmed(shadowed(button, &style.shadows), opacity),
            radius.top_left(),
        );
        let menu = self.menu.clone();
        let open = move || {
            if let Some((items, on_activate)) = menu.clone() {
                open_menu_below(items, *area.peek(), Some(on_activate));
            }
        };
        let secondary = open.clone();
        // The gesture is a hook: it is built while the button is off or has no menu too, which keeps the hook count.
        let pressed = rect().gesture(LongPressGesture::new().on_ended(move |_| {
            if enabled {
                held.set(true);
                open();
            }
        }));
        if self.menu.is_none() {
            return self.overrides.apply(root);
        }
        let pressed = pressed.child(root);
        // Each wrapper holds its own pointer-down handler: Freya keeps one per element.
        let wrapped = rect()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .on_pointer_down(move |event: Event<PointerEventData>| match event.data() {
                PointerEventData::Mouse(mouse)
                    if enabled && mouse.button == Some(MouseButton::Right) =>
                {
                    event.stop_propagation();
                    secondary();
                }
                _ => held.set_if_modified(false),
            })
            .child(pressed);
        self.overrides.apply(wrapped)
    }
}

#[derive(PartialEq)]
pub struct Stepper {
    label: Cow<'static, str>,
    value: State<i64>,
    min: i64,
    max: i64,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl Stepper {
    pub fn new(label: impl Into<Cow<'static, str>>, value: State<i64>, min: i64, max: i64) -> Self {
        Self {
            label: label.into(),
            value,
            min,
            max: max.max(min),
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(StepperStyle) -> StepperStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: StepperStyle| style.sized(size))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(Stepper);

impl Component for Stepper {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let style: StepperStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let value = self.value;
        let (min, max) = (self.min, self.max);
        let current = value.read().clamp(min, max);
        let step = move |delta: i64| {
            let next = value.peek().saturating_add(delta).clamp(min, max);
            crate::controlled::commit(value, next);
            if next == min || next == max {
                interaction.request_focus();
            }
        };
        let up = (!disabled && current < max).then(|| Rc::new(move || step(1)) as Rc<dyn Fn()>);
        let down = (!disabled && current > min).then(|| Rc::new(move || step(-1)) as Rc<dyn Fn()>);
        let (width, height) = style.arrows_size;
        let radius = style.shape.corner_radius(width, height, ambient());
        let arrows =
            interaction.focus_ring(stepper_arrows(&style, state, up, down), radius.top_left());

        let row = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::SpinButton)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_numeric_value(current as f64))
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let by = match event.key {
                    Key::Named(NamedKey::ArrowUp) => 1,
                    Key::Named(NamedKey::ArrowDown) => -1,
                    _ => return,
                };
                event.stop_propagation();
                step(by);
            })
            .map(Some(move |by: f32| step(by as i64)), adjustable);
        let root = match style.value_position {
            None => row
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .child(arrows),
            Some(edge) => labeled(
                row,
                arrows,
                edge_label(
                    current.to_string(),
                    style.value_font,
                    paints.fill(&style.value),
                    style.opacity,
                ),
                edge,
                style.value_gap,
            ),
        };
        self.overrides.apply(root)
    }
}

pub(crate) fn stepper_arrows(
    style: &StepperStyle,
    state: ControlState,
    up: Option<Rc<dyn Fn()>>,
    down: Option<Rc<dyn Fn()>>,
) -> Rect {
    let paints = Paints::current(state);
    let arrow = |kind: Symbol, label: &'static str, offset: f32, press: Option<Rc<dyn Fn()>>| {
        let state = ControlState {
            disabled: press.is_none(),
            ..state
        };
        let ink = Paints::current(state).color(style.chevron.resolve(state));
        rect()
            .width(Size::fill())
            .height(Size::flex(1.0))
            .child(StepperArrow {
                label,
                step: press.map(|press| Callback::new(move |()| press())),
                glyph: rect()
                    .offset_y(offset)
                    .child(stroked_symbol(
                        kind,
                        style.chevron_size,
                        style.chevron_stroke,
                        ink,
                    ))
                    .into_element(),
            })
    };
    let (width, height) = style.arrows_size;
    let arrows = rect()
        .width(Size::px(width))
        .height(Size::px(height))
        .content(Content::flex())
        .corner_radius(style.shape.corner_radius(width, height, ambient()))
        .painted(&paints, &style.background)
        .bordered(&paints, style.border.as_ref())
        .child(arrow(
            Symbol::ChevronUp,
            text!("increase"),
            style.chevron_offsets.0,
            up,
        ))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(style.separator_height))
                .margin(Gaps::new(
                    0.0,
                    style.separator_inset,
                    0.0,
                    style.separator_inset,
                ))
                .offset_y(style.separator_drop)
                .child(
                    rect()
                        .width(Size::fill())
                        .height(Size::fill())
                        .background(paints.fill(&style.separator)),
                ),
        )
        .child(arrow(
            Symbol::ChevronDown,
            text!("decrease"),
            style.chevron_offsets.1,
            down,
        ));
    dimmed(shadowed(arrows, &style.shadows), style.opacity)
}

// It steps on the press and goes on while it is held, as `NSStepper.autorepeat`.
#[derive(PartialEq)]
struct StepperArrow {
    label: &'static str,
    step: Option<Callback<(), ()>>,
    glyph: Element,
}

impl Component for StepperArrow {
    fn render(&self) -> impl IntoElement {
        let timers = use_owned_timers();
        let mut held = use_state(|| None::<Timer>);
        let mut release = move || {
            if held.peek().is_some()
                && let Some(timer) = held.take()
            {
                timer.invalidate();
            }
        };
        rect()
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(self.label)
            .expanded()
            .center()
            .map(self.step.clone(), |el, step| {
                let pressed = step.clone();
                el.on_pointer_down(move |event: Event<PointerEventData>| {
                    if !event.is_primary() {
                        return;
                    }
                    step.call(());
                    let step = step.clone();
                    held.set(Some(timers.every_after(
                        Duration::from_millis(STEPPER.repeat_delay_ms),
                        Duration::from_millis(STEPPER.repeat_interval_ms),
                        move || step.call(()),
                    )));
                })
                .on_press(move |event: Event<PressEventData>| {
                    if let PressEventData::Accessibility(_) = event.data() {
                        pressed.call(());
                    }
                })
            })
            .on_pointer_leave(move |_| release())
            .on_global_pointer_up(move |_| release())
            .child(self.glyph.clone())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Face {
    Bold,
    Italic,
    Underline,
}

type ToggleItem = (Cow<'static, str>, Face, Cow<'static, str>, State<bool>);

#[derive(PartialEq)]
pub struct ToggleGroup {
    label: Cow<'static, str>,
    items: Vec<ToggleItem>,
    style: Theme,
    overrides: Overrides,
}

impl ToggleGroup {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ToggleGroupStyle) -> ToggleGroupStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn item(
        mut self,
        text: impl Into<Cow<'static, str>>,
        face: Face,
        label: impl Into<Cow<'static, str>>,
        on: State<bool>,
    ) -> Self {
        self.items.push((text.into(), face, label.into(), on));
        self
    }
}

forward_overrides!(ToggleGroup);

impl Component for ToggleGroup {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: ToggleGroupStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let items = self.items.iter().enumerate();
        let toggles = items.map(|(index, (text, face, label, state))| {
            let mut state = *state;
            let on = *state.read();
            let follows_off = index > 0 && !*self.items[index - 1].3.read();
            Toggle {
                text: text.clone(),
                face: *face,
                label: label.clone(),
                on,
                divider: style.axis == Axis::Horizontal && follows_off && !on,
                on_press: Callback::new(move |_| state.set(!on)),
                style: self.style.clone(),
            }
            .into_element()
        });
        let (item_width, item_height) = style.item_size;
        let (direction, thickness) = match style.axis {
            Axis::Horizontal => (Direction::Horizontal, item_height),
            Axis::Vertical => (Direction::Vertical, item_width),
        };
        let thickness = thickness + 2.0 * style.padding;

        let group = rect()
            .a11y_role(AccessibilityRole::Toolbar)
            .a11y_alt(&*self.label)
            .direction(direction)
            .padding(Gaps::new_all(style.padding))
            .spacing(style.gap)
            .corner_radius(style.shape.corner_radius(thickness, thickness, ambient()))
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .children(toggles);
        self.overrides.apply(dimmed(group, style.opacity))
    }
}

#[derive(PartialEq)]
struct Toggle {
    text: Cow<'static, str>,
    face: Face,
    label: Cow<'static, str>,
    on: bool,
    divider: bool,
    on_press: Callback<(), ()>,
    style: Theme,
}

impl Component for Toggle {
    fn render(&self) -> impl IntoElement {
        let style: ToggleGroupStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = !use_is_enabled();
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let on = self.on;
        let on_press = self.on_press.clone();
        let (paint, ink) = if on {
            (&style.selected, &style.selected_label)
        } else {
            (&style.item, &style.label)
        };
        let face = self.face;
        let font = match face {
            Face::Bold => style.bold_font,
            Face::Italic | Face::Underline => style.font,
        };
        let (width, height) = style.item_size;
        let radius = style.item_shape.corner_radius(width, height, ambient());

        let toggle = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_toggled(on.into()))
            .width(Size::px(width))
            .height(Size::px(height))
            .corner_radius(radius)
            .center()
            .painted(&paints, paint)
            .maybe(!disabled, |el| el.on_press(move |_| on_press.call(())))
            .child(
                paragraph()
                    .with(|el| text_style(el, font))
                    .font_slant(match face {
                        Face::Italic => FontSlant::Italic,
                        Face::Bold | Face::Underline => FontSlant::Upright,
                    })
                    .color(paints.fill(ink))
                    .span(Span::new(self.text.clone()).text_decoration(match face {
                        Face::Underline => TextDecoration::Underline,
                        Face::Bold | Face::Italic => TextDecoration::None,
                    })),
            )
            .maybe(self.divider, |el| {
                let top = (height - SEGMENTED.divider_height) / 2.0;
                el.child(
                    segment_divider(&paints, &style.divider, SEGMENTED.divider_height)
                        .position(Position::new_absolute().left(-style.gap / 2.0).top(top)),
                )
            });
        let toggle = if on {
            shadowed(toggle, &style.selected_shadows)
        } else {
            toggle
        };
        interaction.focus_ring(dimmed(toggle, style.opacity), radius.top_left())
    }
}

// freya-components 0.5.4 leaves this after `Input::trailing` (input.rs).
const FIELD_END_INSET: f32 = 8.0;

#[derive(PartialEq)]
pub struct ToolbarSearch {
    value: State<String>,
    placeholder: Cow<'static, str>,
    collapsed: bool,
    presented: Option<State<bool>>,
    tokens: Option<State<Vec<String>>>,
    suggestions: Vec<SuggestionSection>,
    on_choose: Option<Callback<String, ()>>,
    style: Theme,
    overrides: Overrides,
}

/// A section of `search_suggestions`: its header, then each row's id and title.
pub type SuggestionSection = (Cow<'static, str>, Vec<(String, Cow<'static, str>)>);

impl ToolbarSearch {
    pub fn new(value: State<String>, placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self {
            value,
            placeholder: placeholder.into(),
            collapsed: false,
            presented: None,
            tokens: None,
            suggestions: Vec::new(),
            on_choose: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// SwiftUI's `searchable(text:isPresented:)`: a collapsed field opens and focuses while this `State` holds `true`, as Finder's ⌘F does, and sets it back to `false` when it closes.
    pub fn is_presented(mut self, presented: State<bool>) -> Self {
        self.presented = Some(presented);
        self
    }

    /// SwiftUI's `searchable(text:tokens:)`: capsules before the text; Backspace at its start removes the last, the clear button clears both.
    pub fn tokens(mut self, tokens: State<Vec<String>>) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// SwiftUI's `searchSuggestions`: a menu under the focused field while it holds text; ↑/↓ move, Return or a click calls `on_choose` with the row's id, Escape closes it.
    pub fn search_suggestions(
        mut self,
        sections: Vec<SuggestionSection>,
        on_choose: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.suggestions = sections;
        self.on_choose = Some(on_choose.into());
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ToolbarSearchStyle) -> ToolbarSearchStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

forward_overrides!(ToolbarSearch);

// What the unified bar leaves the toolbar search, decided each layout by `titlebar.rs` (chapter 9).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SearchRoom {
    // The bar has room for the field: it stays open at this width without a press, as NSSearchToolbarItem.
    pub(crate) full: Option<f32>,
    // While a collapsed form shows because the field grew, the field fills the room that form freed.
    pub(crate) fill: f32,
}

#[derive(Clone)]
pub(crate) struct SearchSlot {
    pub(crate) room: State<SearchRoom>,
    // The field's own width, the width it shows and what its own lacks of the open one, written by its render for the bar's next fit.
    pub(crate) widths: State<(f32, f32, f32)>,
    // Fits the bar again: while the field holds its shown width, its own width changes with no new layout to measure.
    pub(crate) refit: Rc<dyn Fn()>,
}

impl Component for ToolbarSearch {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: ToolbarSearchStyle = resolve(&self.style);
        let own = use_state(|| false);
        let mut focused = use_state(|| false);
        let mut opened = self.presented.unwrap_or(own);
        let slot = try_consume_context::<SearchSlot>();
        let room = slot
            .as_ref()
            .map(|slot| *slot.room.read())
            .unwrap_or_default();
        let full = room.full.filter(|_| self.collapsed);
        let tokens_held = self.tokens.is_some_and(|tokens| !tokens.read().is_empty());
        // Finder's palette pictures the search as its open field.
        let cell = crate::titlebar::palette_cell();
        let open = !self.collapsed
            || cell.is_some()
            || full.is_some()
            || *opened.read()
            || !self.value.read().is_empty()
            || tokens_held;
        let on_glass = toolbar_glass();
        let (duration_ms, bounce) = if open {
            (TOOLBAR_SEARCH_EXPAND_MS, TOOLBAR_SEARCH_EXPAND_BOUNCE)
        } else {
            (TOOLBAR_SEARCH_COLLAPSE_MS, TOOLBAR_SEARCH_COLLAPSE_BOUNCE)
        };
        let progress = crate::animation::use_animated_own(
            f32::from(u8::from(open)),
            Animation::Spring {
                duration_ms: u64::from(duration_ms),
                bounce,
            },
        );
        let circle = toolbar_item_height();
        let trim = match toolbar_style() {
            Some(WindowToolbarStyle::UnifiedCompact) => GLASS_CONTROL.search_compact_trim,
            Some(WindowToolbarStyle::Expanded) => GLASS_CONTROL.search_expanded_trim,
            _ => 0.0,
        };
        let rest = match (self.collapsed, full) {
            _ if cell.is_some() => TOOLBAR_PALETTE_SEARCH_WIDTH,
            (_, Some(full)) => full,
            (true, None) => TOOLBAR_SEARCH_OPEN_WIDTH,
            (false, None) => style.width,
        };
        // Finder's field never overshoots its width; glass rects are whole points, so the frames are too.
        let width = if self.collapsed {
            (circle + (rest - circle) * progress.clamp(0.0, 1.0)).round()
        } else {
            rest
        };
        let shown = width.max(room.fill.min(rest));
        let ink = !self.collapsed || shown >= TOOLBAR_SEARCH_INK_WIDTH;
        let (glyph_ms, glyph_bounce) = if ink {
            (TOOLBAR_SEARCH_GLYPH_MS, TOOLBAR_SEARCH_GLYPH_BOUNCE)
        } else {
            (GLASS_SEARCH_GLYPH_IN_MS, GLASS_SEARCH_GLYPH_IN_BOUNCE)
        };
        let glyph = crate::animation::use_animated_own(
            if ink { 0.0 } else { 1.0 },
            Animation::Spring {
                duration_ms: u64::from(glyph_ms),
                bounce: glyph_bounce,
            },
        );
        let ring_shown =
            open && *focused.read() && progress >= 0.99 && crate::interaction::window_shows_focus();
        let ring = crate::animation::use_animated_own(
            f32::from(u8::from(ring_shown)),
            if ring_shown {
                Animation::Custom {
                    duration_ms: u64::from(TOOLBAR_SEARCH_RING_MS),
                    curve: ctdesign::ease_out_appkit,
                }
            } else {
                Animation::None
            },
        );
        let closed = !open && progress <= 0.0 && glyph >= 1.0;
        if let Some(mut slot) = slot {
            let widths = if closed {
                (circle, circle, rest - circle)
            } else {
                (width, shown, rest - width)
            };
            let held = slot.widths.peek().1 == widths.1;
            if *slot.widths.peek() != widths {
                slot.widths.set(widths);
                if held {
                    (slot.refit)();
                }
            }
        }
        let (on_navigate, mut field_area, dismissed_at) =
            self.use_suggestions(!closed && *focused.read());
        let mode = use_environment::<ToolbarDisplayMode>();
        if closed && mode == ToolbarDisplayMode::LabelOnly {
            let pill = ToolbarPill {
                title: self.placeholder.clone(),
                enabled: true,
                rows: vec![crate::menu::MenuItem::action(
                    "search",
                    self.placeholder.clone(),
                )],
                on_activate: Callback::new(move |_| opened.set(true)),
            };
            return self.overrides.apply(rect().child(pill)).into_element();
        }
        if closed {
            let button = IconButton::new(Symbol::MagnifyingGlass, self.placeholder.clone())
                .on_press(move |_| opened.set(true));
            let root = if on_glass {
                rect().child(crate::controls::ToolGroup::new().child(button))
            } else {
                rect().child(button)
            };
            return self.overrides.apply(root).into_element();
        }
        // As the toolbar's ToolGroup, the glass sits inside its HAIRLINE rim, so the morph starts from the same circle.
        let rim = ctdesign::HAIRLINE;
        let height = circle - 2.0 * rim;
        // SwiftUI's toolbar search field is its own glass capsule: the field draws only its ink over it.
        let field = crate::controls::SearchField::new(self.value, self.placeholder.clone())
            .style(move |style| SearchFieldStyle {
                height: if ring_shown { circle } else { height },
                padding_x: GLASS_CONTROL.search_padding_x - trim,
                icon_gap: GLASS_CONTROL.search_gap - trim,
                // AppKit's clear button is a square of the field's height at its end, its disc in the middle.
                clear_offset: (
                    FIELD_END_INSET + (style.clear_size.0 - circle) / 2.0,
                    style.clear_offset.1,
                ),
                // The capsule draws the ring, which takes the place of the field's own rim.
                border: if ring_shown {
                    StateValue::new(ShapeStyle::Clear)
                } else {
                    style.border.focused(ShapeStyle::Clear)
                },
                ..style
            })
            .map(self.tokens, |field, tokens| field.tokens(tokens))
            .maybe(self.on_choose.is_some(), |field| {
                field.on_navigate(on_navigate)
            })
            .auto_focus(self.collapsed && full.is_none() && cell.is_none())
            .on_focus_change(move |now: bool| {
                focused.set(now);
                if !now {
                    opened.set(false);
                }
            })
            .maybe(on_glass || cell.is_some(), |field| {
                field.style(|style| SearchFieldStyle {
                    background: StateValue::new(ShapeStyle::Clear),
                    border: StateValue::new(ShapeStyle::Clear),
                    ..style
                })
            })
            .maybe(cell.is_some(), |field| {
                field.style(|style| SearchFieldStyle {
                    placeholder: StateValue::new(ShapeStyle::Role(Role::Label)),
                    icon: StateValue::new(ShapeStyle::Role(Role::Label)),
                    ..style
                })
            });
        let icon: IconButtonStyle = resolve(&Theme::tengen());
        let ink_color = Paints::current(ControlState::default())
            .color(icon.icon.resolve(ControlState::default()));
        // The circle's magnifier stays at the trailing end until the field's ink shows, then a half-size one fades out.
        let trailing = rect()
            .position(Position::new_absolute().top(0.0).right(0.0))
            .width(Size::px(circle))
            .height(Size::px(circle))
            .center()
            .opacity(glyph.clamp(0.0, 1.0))
            .maybe(ink, |el| el.scale(0.5))
            .child(item_symbol(
                Symbol::MagnifyingGlass,
                icon.icon_size,
                icon.stroke,
                ink_color,
            ));
        let value = self.value;
        let capsule = rect()
            .width(Size::px(shown))
            .height(Size::px(circle))
            .corner_radius(circle / 2.0)
            .overflow(Overflow::Clip)
            .map(cell, |el, cell| el.background(crate::theme::color(cell)))
            .on_sized(move |event: Event<SizedEventData>| field_area.set_if_modified(event.area))
            .on_global_key_down(move |event: Event<KeyboardEventData>| {
                if event.key == Key::Named(NamedKey::Escape) && *focused.peek() {
                    let mut dismissed_at = dismissed_at;
                    dismissed_at.set(Some(value.peek().clone()));
                }
            })
            .maybe_child(on_glass.then(|| {
                crate::platform::backdrop::Declared::glass(
                    circle / 2.0 - rim,
                    (shown - 2.0 * rim, circle - 2.0 * rim),
                    (rim, rim),
                    crate::platform::backdrop::GlassLook {
                        toolbar: true,
                        ..Default::default()
                    },
                )
            }))
            .child(
                rect()
                    .width(Size::px(rest.max(shown)))
                    .height(Size::fill())
                    .main_align(Alignment::Center)
                    .opacity(f32::from(u8::from(ink)))
                    .child(field),
            )
            .maybe_child(self.collapsed.then_some(trailing));
        let focus = crate::theme::resolved().focus_ring;
        // The capsule clips to its box, its own outer border too; the ring goes on a holder of the same size.
        let capsule = rect().child(capsule).maybe(ring > 0.0, |el| {
            crate::interaction::ring(
                el,
                circle / 2.0,
                ctdesign::Rgba {
                    a: focus.a * ring.clamp(0.0, 1.0),
                    ..focus
                },
            )
        });
        self.overrides.apply(capsule)
    }
}

impl ToolbarSearch {
    // Hooks of `search_suggestions`, run on every render so the field's states keep the same hooks.
    fn use_suggestions(
        &self,
        focused: bool,
    ) -> (
        impl Fn(NamedKey) + 'static,
        State<Area>,
        State<Option<String>>,
    ) {
        let field_area = use_state(Area::default);
        let cursor = use_state(|| None::<(String, usize)>);
        let mut dismissed_at = use_state(|| None::<String>);
        let value = self.value;
        let text = value.read().clone();
        let choose = |id: &String| {
            let (id, typed) = (id.clone(), text.clone());
            let on_choose = self.on_choose.clone();
            Callback::new(move |()| {
                if let Some(on_choose) = &on_choose {
                    on_choose.call(id.clone());
                }
                dismissed_at.set(Some(typed.clone()));
            })
        };
        let entries: Vec<Entry> = self
            .suggestions
            .iter()
            .filter(|(_, rows)| !rows.is_empty())
            .enumerate()
            .flat_map(|(index, (header, rows))| {
                (index > 0)
                    .then_some(Entry::Separator)
                    .into_iter()
                    .chain([Entry::Header(header.clone())])
                    .chain(rows.iter().map(|(id, title)| Entry::Result {
                        tile: None,
                        title: title.clone(),
                        subtitle: None,
                        on_select: choose(id),
                    }))
            })
            .collect();
        let choices: Vec<Callback<(), ()>> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Result { on_select, .. } => Some(on_select.clone()),
                _ => None,
            })
            .collect();
        // As Finder's, a sheet closes the suggestions until the text changes.
        let sheet_open = crate::platform::backdrop::OpenSheets::any();
        if sheet_open {
            dismissed_at.set_if_modified(Some(text.clone()));
        }
        let shown = focused
            && !sheet_open
            && !text.is_empty()
            && !choices.is_empty()
            && dismissed_at.read().as_deref() != Some(text.as_str());
        let active = cursor
            .read()
            .as_ref()
            .filter(|(at, _)| *at == text)
            .map(|(_, index)| *index);
        let typed = text.clone();
        let on_navigate = move |key: NamedKey| {
            if !shown {
                return;
            }
            if key == NamedKey::Enter {
                if let Some(choice) = active.and_then(|index| choices.get(index)) {
                    choice.call(());
                }
                return;
            }
            let moved = moved_cursor(active, choices.len(), key);
            let mut cursor = cursor;
            cursor.set(moved.map(|index| (typed.clone(), index)));
        };
        use_search_popover(
            shown.then_some(SearchResults {
                entries,
                accent_highlight: false,
                active,
            }),
            *field_area.read(),
            &self.style,
            move || {
                let mut dismissed_at = dismissed_at;
                dismissed_at.set(Some(value.peek().clone()));
            },
        );
        (on_navigate, field_area, dismissed_at)
    }
}

// The text of a toolbar item in `IconAndLabel` and `LabelOnly` modes: AppKit's 11 pt toolbar label (Finder, macOS 27.2).
pub(crate) fn toolbar_label(text: Cow<'static, str>, enabled: bool) -> Label {
    let ink = if enabled {
        Role::SecondaryLabel
    } else {
        Role::TertiaryLabel
    };
    label()
        .text(text)
        .max_lines(1)
        .with(|el| {
            text_style(
                el,
                ctdesign::Font {
                    size: TOOLBAR_LABEL_SIZE as u32,
                    ..ctdesign::BODY
                },
            )
        })
        .color(
            Paints::current(ControlState::default()).fill(&StateValue::new(ShapeStyle::Role(ink))),
        )
}

// A toolbar item in `IconAndLabel` mode: its capsule with the label under it.
pub(crate) fn toolbar_labeled(view: Element, text: Cow<'static, str>, enabled: bool) -> Element {
    rect()
        .direction(Direction::Vertical)
        .cross_align(Alignment::Center)
        .spacing(TOOLBAR_LABEL_GAP)
        .child(view)
        .child(toolbar_label(text, enabled))
        .into_element()
}

// A toolbar item in `LabelOnly` mode: its menu form's title on a small glass capsule, as AppKit's text-only toolbar.
// A single action row runs it; a submenu opens below the pill.
#[derive(PartialEq)]
pub(crate) struct ToolbarPill {
    pub(crate) title: Cow<'static, str>,
    pub(crate) enabled: bool,
    pub(crate) rows: Vec<crate::menu::MenuItem>,
    pub(crate) on_activate: Callback<String, ()>,
}

impl Component for ToolbarPill {
    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let mut area = use_state(Area::default);
        let paints = Paints::current(control_state(interaction, !self.enabled));
        let height = TOOLBAR_PILL_HEIGHT;
        let rows = self.rows.clone();
        let on_activate = self.on_activate.clone();
        let width = area.read().width();
        interaction
            .attach(rect(), self.enabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.title)
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .height(Size::px(height))
            .padding(Gaps::new(
                0.0,
                TOOLBAR_PILL_PADDING_X,
                0.0,
                TOOLBAR_PILL_PADDING_X,
            ))
            .center()
            .corner_radius(height / 2.0)
            .painted(
                &paints,
                &StateValue::new(ShapeStyle::Clear).hovered(ShapeStyle::Role(Role::ControlHover)),
            )
            .maybe_child((toolbar_glass() && width > 0.0).then(|| {
                crate::platform::backdrop::Declared::glass(
                    height / 2.0,
                    (width, height),
                    (0.0, 0.0),
                    crate::platform::backdrop::GlassLook {
                        toolbar: true,
                        ..Default::default()
                    },
                )
            }))
            .maybe(self.enabled, |el| {
                el.on_press(move |_| match rows.as_slice() {
                    [crate::menu::MenuItem::Action { id, .. }] => on_activate.call(id.clone()),
                    [crate::menu::MenuItem::Submenu { items, .. }] => {
                        open_menu_below(items.clone(), *area.peek(), Some(on_activate.clone()))
                    }
                    _ => open_menu_below(rows.clone(), *area.peek(), Some(on_activate.clone())),
                })
            })
            .child(toolbar_label(self.title.clone(), self.enabled))
    }
}

#[derive(PartialEq)]
pub struct ToolbarOverflow {
    items: Vec<crate::menu::MenuItem>,
    on_activate: Option<Callback<String, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl ToolbarOverflow {
    pub fn new(items: Vec<crate::menu::MenuItem>) -> Self {
        Self {
            items,
            on_activate: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(IconButtonStyle) -> IconButtonStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn on_activate(mut self, callback: impl Into<Callback<String, ()>>) -> Self {
        self.on_activate = Some(callback.into());
        self
    }
}

forward_overrides!(ToolbarOverflow);

impl Component for ToolbarOverflow {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        use_toolbar_items_or(WindowToolbarStyle::Unified);
        let mut area = use_state(Area::default);
        let items = self.items.clone();
        let on_activate = self.on_activate.clone();
        let root = rect()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .child(
                IconButton {
                    style: self.style.clone(),
                    ..IconButton::new(Symbol::ChevronDoubleRight, text!("more-items"))
                }
                .on_press(move |_| {
                    open_menu_below(items.clone(), *area.peek(), on_activate.clone())
                }),
            );
        self.overrides.apply(root)
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::{Area, Size2D};

    use crate::buttons::MenuButton;
    use crate::menu::MenuItem;
    use crate::prelude::*;

    // Back and Forward start off and turn on after the first navigation, as the window's history grows.
    fn history_button() -> impl IntoElement {
        let mut enabled = use_state(|| false);
        use_side_effect(move || enabled.set(true));
        IconButton::new(Symbol::ChevronLeft, "Back")
            .disabled(!*enabled.read())
            .menu(vec![MenuItem::action("page", "Page")], |_: String| {})
    }

    // Finder's search: a press opens the circle, typing shows the suggestions, a token then fills the field.
    fn search_with_suggestions() -> impl IntoElement {
        let (mut presented, mut value) = (use_state(|| false), use_state(String::new));
        let mut tokens = use_state(Vec::<String>::new);
        use_side_effect(move || {
            if !*presented.read() {
                presented.set(true);
            } else if value.read().is_empty() {
                value.set("fxq".into());
            } else if tokens.read().is_empty() {
                tokens.set(vec!["Kind".into()]);
            }
        });
        super::ToolbarSearch::new(value, "Search")
            .collapsed(true)
            .is_presented(presented)
            .tokens(tokens)
            .search_suggestions(
                vec![("Filenames".into(), vec![("name".into(), "Name".into())])],
                |_: String| {},
            )
    }

    #[test]
    fn the_toolbar_search_opens_and_types_without_changing_its_hooks() {
        let (mut window, _) = TestingRunner::new(
            search_with_suggestions,
            Size2D::new(400.0, 100.0),
            |_| {},
            1.0,
        );
        for _ in 0..6 {
            window.sync_and_update();
        }
    }

    // The box of a bar's open or collapsed search; the glass lies a HAIRLINE inside it.
    fn search_box(style: WindowToolbarStyle, collapsed: bool) -> (f32, f32) {
        let (mut window, area) = TestingRunner::new(
            move || {
                super::use_toolbar_items(Some(style));
                let value = use_state(String::new);
                let mut area = use_consume::<State<Area>>();
                rect()
                    .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                    .child(super::ToolbarSearch::new(value, "Search").collapsed(collapsed))
            },
            Size2D::new(600.0, 100.0),
            |runner| runner.provide_root_context(|| State::create(Area::default())),
            1.0,
        );
        window.sync_and_update();
        let area = *area.peek();
        (area.width(), area.height())
    }

    #[test]
    fn the_toolbar_search_is_as_high_as_the_bars_items_and_opens_from_its_circle() {
        for (style, glass) in [
            (WindowToolbarStyle::Unified, 36.0),
            (WindowToolbarStyle::UnifiedCompact, 24.0),
            (WindowToolbarStyle::Expanded, 28.0),
        ] {
            let height = glass + 2.0 * ctdesign::HAIRLINE;
            assert_eq!(search_box(style, false).1, height, "{style:?}");
            assert_eq!(search_box(style, true).1, height, "{style:?}");
        }
        let circle = search_box(WindowToolbarStyle::UnifiedCompact, true);
        assert_eq!(circle.0, circle.1);
    }

    fn compact_group_width(count: usize) -> f32 {
        let (mut window, area) = TestingRunner::new(
            move || {
                super::use_toolbar_items(Some(WindowToolbarStyle::UnifiedCompact));
                let mut area = use_consume::<State<Area>>();
                rect()
                    .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                    .child(ToolGroup::new().children(
                        (0..count).map(|_| IconButton::new(Symbol::Plus, "Add").into_element()),
                    ))
            },
            Size2D::new(600.0, 100.0),
            |runner| runner.provide_root_context(|| State::create(Area::default())),
            1.0,
        );
        window.sync_and_update();
        area.peek().width()
    }

    #[test]
    fn a_compact_bars_group_reaches_past_its_slots_and_draws_no_divider() {
        assert_eq!(compact_group_width(1), 26.0);
        assert_eq!(compact_group_width(2), 2.0 * 36.0 - 3.0);
        assert_eq!(compact_group_width(3), 3.0 * 36.0 - 3.0);
    }

    // The size of an item alone in a bar, over the window's native glass or without it.
    fn item_size(
        style: WindowToolbarStyle,
        glass: bool,
        item: impl Fn() -> Element + 'static,
    ) -> (f32, f32) {
        let (mut window, area) = TestingRunner::new(
            move || {
                super::use_toolbar_items(Some(style));
                let mut area = use_consume::<State<Area>>();
                rect()
                    .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                    .child(item())
            },
            Size2D::new(600.0, 100.0),
            move |runner| {
                runner.provide_root_context(move || crate::platform::backdrop::NativeGlass(glass));
                runner.provide_root_context(|| State::create(Area::default()))
            },
            1.0,
        );
        window.sync_and_update();
        let area = *area.peek();
        (area.width(), area.height())
    }

    #[test]
    fn a_lone_menu_button_is_as_large_as_the_icon_button_of_its_bar() {
        for style in [
            WindowToolbarStyle::Unified,
            WindowToolbarStyle::UnifiedCompact,
            WindowToolbarStyle::Expanded,
        ] {
            let icon = item_size(style, false, || {
                IconButton::new(Symbol::Folder, "Open").into_element()
            });
            let menu = item_size(style, false, || {
                MenuButton::system_image("Open", Symbol::Folder, vec![]).into_element()
            });
            assert_eq!(menu, icon, "{style:?}");
        }
    }

    #[test]
    fn a_button_and_a_segmented_control_take_the_height_of_their_bars_glass() {
        for (style, height) in [
            (WindowToolbarStyle::Unified, 36.0),
            (WindowToolbarStyle::UnifiedCompact, 24.0),
            (WindowToolbarStyle::Expanded, 28.0),
        ] {
            let button = item_size(style, true, || Button::new("Open").into_element());
            let segments = item_size(style, true, || {
                SegmentedControl::new("View", use_state(|| 0))
                    .segment("One")
                    .segment("Two")
                    .into_element()
            });
            assert_eq!((button.1, segments.1), (height, height), "{style:?}");
        }
    }

    #[test]
    fn the_search_fills_its_capsule_and_its_clear_button_sits_half_a_height_from_the_end() {
        for style in [
            WindowToolbarStyle::Unified,
            WindowToolbarStyle::UnifiedCompact,
            WindowToolbarStyle::Expanded,
        ] {
            let (mut window, _) = TestingRunner::new(
                move || {
                    super::use_toolbar_items(Some(style));
                    let value = use_state(|| "text".to_string());
                    rect().child(super::ToolbarSearch::new(value, "Search"))
                },
                Size2D::new(600.0, 100.0),
                |_| {},
                1.0,
            );
            window.sync_and_update();
            window.sync_and_update();
            let clear = ctdesign::SETTINGS.search_clear;
            // The disc is the inner box: the outer one keeps its place and offsets it.
            let discs = window.find_many(|node, _| {
                Some(node.layout().area)
                    .filter(|area| (area.width(), area.height()) == (clear, clear))
            });
            let disc = discs.last().expect("the clear button");
            let (width, height) = search_box(style, false);
            assert_eq!(width - disc.center().x, height / 2.0, "{style:?}");
        }
    }

    #[test]
    fn a_button_with_a_menu_turns_on_without_changing_its_hooks() {
        let (mut window, _) =
            TestingRunner::new(history_button, Size2D::new(200.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        window.sync_and_update();
    }

    #[test]
    fn an_icon_button_can_get_its_menu_after_it_shows() {
        fn button() -> impl IntoElement {
            let mut listed = use_state(|| false);
            use_side_effect(move || listed.set(true));
            let button = IconButton::new(Symbol::ChevronLeft, "Back");
            match *listed.read() {
                true => button.menu(vec![MenuItem::action("page", "Page")], |_: String| {}),
                false => button,
            }
        }
        let mut window = launch_test(button);
        window.sync_and_update();
        window.sync_and_update();
    }
}
