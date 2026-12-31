use ctdesign::{ControlSize, LABEL_GAP, LABEL_ICON_WIDTH, SPACE_1, SYMBOL};
use freya_core::prelude::*;
use std::borrow::Cow;
use std::rc::Rc;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::{use_disabled, use_is_enabled, use_provide_environment};
use crate::i18n::text;
use crate::interaction::{control_state, use_interaction};
use crate::layout::ambient;
use crate::menu::MenuItem;
use crate::platform::PopupAnchor;
use crate::popup_button::{open_popover_menu, open_popover_menu_closing};
use crate::style::with_font;
use crate::styles::Painted;
use crate::styles::{
    ComboButtonStyle, ControlGroupStyle, ControlState, HelpLinkStyle, MenuButtonStyle, Paints,
    TextStyleScope, Theme, Visibility, resolve,
};
use crate::symbol::{
    ImageScale, SF_POINT, Symbol, SymbolWeight, SystemLook, control_symbol, item_symbol,
    stroked_symbol, symbol,
};

// The indicator of Finder's View (pop-up) and Group (pull-down) buttons on macOS 27, measured pixel for pixel; the
// pull-down's is CoreUI art that this symbol matches within a pixel.
const POP_UP_LOOK: SystemLook = SystemLook {
    points: 13.0,
    weight: SymbolWeight::Semibold,
    scale: ImageScale::Small,
};
const PULL_DOWN_LOOK: SystemLook = SystemLook {
    points: 10.5,
    weight: SymbolWeight::Bold,
    scale: ImageScale::Small,
};

pub(crate) fn open_menu_below(
    items: Vec<MenuItem>,
    control: Area,
    on_activate: Option<Callback<String, ()>>,
) {
    open_menu_under(items, control, on_activate, false);
}

/// `items` below `control`, from its leading edge or `centered` under it.
pub(crate) fn open_menu_under(
    items: Vec<MenuItem>,
    control: Area,
    on_activate: Option<Callback<String, ()>>,
    centered: bool,
) {
    open_popover_menu(
        items,
        if centered {
            PopupAnchor::Bottom
        } else {
            PopupAnchor::BottomLeft
        },
        crate::platform::anchor_rect(control),
        None,
        move |id| {
            if let Some(on_activate) = &on_activate {
                on_activate.call(id);
            }
        },
    );
}

// NSPopUpButton opens its menu with the checked item over the button; a pull-down, or a menu with nothing checked,
// opens below it.
fn popped_over(items: &[MenuItem], pulls_down: bool) -> Option<usize> {
    (!pulls_down)
        .then(|| items.iter().position(MenuItem::checked))
        .flatten()
}

// The menu a press opens: the alternate one while Option is held.
fn shown_items(
    items: &[MenuItem],
    alternate: Option<&Vec<MenuItem>>,
    held: Modifiers,
) -> Vec<MenuItem> {
    match alternate {
        Some(alternate) if held.contains(Modifiers::ALT) => alternate.clone(),
        _ => items.to_vec(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelStyle {
    IconOnly,
    TitleAndIcon,
}

#[derive(PartialEq)]
pub struct MenuButton {
    label: Cow<'static, str>,
    image: Option<Symbol>,
    label_style: LabelStyle,
    menu_indicator: Visibility,
    pulls_down: bool,
    centered: bool,
    disabled: bool,
    items: Vec<MenuItem>,
    alternate: Option<Vec<MenuItem>>,
    on_activate: Option<Callback<String, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl MenuButton {
    pub fn new(label: impl Into<Cow<'static, str>>, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            image: None,
            label_style: LabelStyle::IconOnly,
            menu_indicator: Visibility::Automatic,
            pulls_down: true,
            centered: false,
            disabled: false,
            items,
            alternate: None,
            on_activate: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn system_image(
        label: impl Into<Cow<'static, str>>,
        image: Symbol,
        items: Vec<MenuItem>,
    ) -> Self {
        Self {
            image: Some(image),
            ..Self::new(label, items)
        }
    }

    pub fn style(mut self, restyle: impl Fn(MenuButtonStyle) -> MenuButtonStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style| style.sized(size))
    }

    pub fn label_style(mut self, label_style: LabelStyle) -> Self {
        self.label_style = label_style;
        self
    }

    /// `Visible` adds the chevron after an icon-only label, as a toolbar `Menu` shows it; `Hidden` leaves it out of a titled one.
    pub fn menu_indicator(mut self, visibility: Visibility) -> Self {
        self.menu_indicator = visibility;
        self
    }

    /// `false` makes it a pop-up, as Finder's view item: its indicator is the up-and-down chevron.
    pub fn pulls_down(mut self, pulls_down: bool) -> Self {
        self.pulls_down = pulls_down;
        self
    }

    /// Opens the menu centred under the button, as Finder's Share, instead of from its leading edge.
    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The menu a press opens while Option is held, as Finder's Group button opens Sort By.
    pub fn alternate_items(mut self, items: Vec<MenuItem>) -> Self {
        self.alternate = Some(items);
        self
    }

    pub fn on_activate(mut self, callback: impl Into<Callback<String, ()>>) -> Self {
        self.on_activate = Some(callback.into());
        self
    }
}

forward_overrides!(MenuButton);

impl Component for MenuButton {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: MenuButtonStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = use_disabled(self.disabled);
        let mut menu_open = use_state(|| false);
        // AppKit lights a menu button as pressed while its menu is open, as Finder's Group and Action (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md §4).
        let state = ControlState {
            pressed: interaction.pressed() || *menu_open.read(),
            ..control_state(interaction, disabled)
        };
        let paints = Paints::current(state);
        let mut area = use_state(Area::default);
        let items = self.items.clone();
        let alternate = self.alternate.clone();
        let on_activate = self.on_activate.clone();
        let centered = self.centered;
        let pulls_down = self.pulls_down;
        let icon_only = self.image.is_some() && self.label_style == LabelStyle::IconOnly;
        let indicator = icon_only && self.menu_indicator == Visibility::Visible;
        let titled_indicator = !icon_only && self.menu_indicator != Visibility::Hidden;
        let (width, height) = if icon_only {
            style.icon_only_size
        } else {
            (style.height, style.height)
        };
        let radius = style.shape.corner_radius(width, height, ambient());
        let button = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .a11y_builder(|node| node.set_has_popup(accesskit::HasPopup::Menu))
            .height(Size::px(height))
            .maybe(!icon_only, |button| {
                let trailing = if titled_indicator {
                    style.trailing_padding
                } else {
                    style.padding_x
                };
                button.padding(Gaps::new(0.0, trailing, 0.0, style.padding_x))
            })
            .corner_radius(radius)
            .maybe(!icon_only, |button| {
                button
                    .painted(&paints, &style.background)
                    .bordered(&paints, style.border.as_ref())
            })
            .maybe(icon_only, |button| {
                button
                    .maybe(!indicator, |button| button.width(Size::px(width)))
                    // Alone in its glass, as Finder's view and group items, it lights the whole capsule.
                    .maybe(crate::compact::toolbar_item_alone(), |button| {
                        button.width(Size::fill())
                    })
                    .maybe(indicator, |button| {
                        button.padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
                    })
                    .main_align(Alignment::Center)
                    .painted(&paints, &style.icon_only_background)
            })
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(if icon_only {
                style.chevron_gap
            } else {
                style.title_gap
            })
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .on_press(move |_| {
                if disabled {
                    return;
                }
                let shown = shown_items(
                    &items,
                    alternate.as_ref(),
                    crate::platform::modifier_flags(),
                );
                let on_activate = on_activate.clone();
                let (anchor, over) = match popped_over(&shown, pulls_down) {
                    Some(checked) => (PopupAnchor::TopLeft, Some(checked)),
                    None if centered => (PopupAnchor::Bottom, None),
                    None => (PopupAnchor::BottomLeft, None),
                };
                menu_open.set(true);
                open_popover_menu_closing(
                    shown,
                    anchor,
                    crate::platform::anchor_rect(*area.peek()),
                    over,
                    move |id| {
                        if let Some(on_activate) = &on_activate {
                            on_activate.call(id);
                        }
                    },
                    Some(Rc::new(move || {
                        let mut menu_open = menu_open;
                        if let Some(mut open) = menu_open.try_write() {
                            *open = false;
                        }
                    })),
                    None,
                );
            })
            .map(self.image.filter(|_| icon_only), |button, image| {
                button.child(item_symbol(
                    image,
                    style.icon_size,
                    SYMBOL.stroke * style.icon_size / SYMBOL.grid,
                    paints.color(style.chevron.resolve(state)),
                ))
            })
            .maybe(indicator, |button| {
                let (indicator, size, look) = if self.pulls_down {
                    (Symbol::ChevronDown, style.chevron_size, PULL_DOWN_LOOK)
                } else {
                    (Symbol::ChevronUpDown, style.popup_chevron_size, POP_UP_LOOK)
                };
                button.child(control_symbol(
                    indicator,
                    size,
                    style.indicator_stroke,
                    paints.color(style.chevron.resolve(state)),
                    look,
                ))
            })
            .maybe(!icon_only, |button| {
                let title = rect()
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(if titled_indicator { SPACE_1 } else { LABEL_GAP })
                    .maybe_child(self.image.map(|image| {
                        rect().width(Size::px(LABEL_ICON_WIDTH)).center().child(
                            crate::symbol::Image::system(image)
                                .size(style.font.size as f32 * SF_POINT)
                                .color(paints.color(style.label.resolve(state))),
                        )
                    }))
                    .child(
                        with_font(label().text(self.label.clone()), style.font)
                            .max_lines(1)
                            .color(paints.fill(&style.label)),
                    );
                button.child(title).maybe_child(titled_indicator.then(|| {
                    rect()
                        .padding(Gaps::new(2.0 * style.chevron_drop, 0.0, 0.0, 0.0))
                        .child(stroked_symbol(
                            Symbol::ChevronDown,
                            style.chevron_size,
                            style.indicator_stroke,
                            paints.color(style.chevron.resolve(state)),
                        ))
                }))
            });
        let root = interaction.focus_ring(
            dimmed(shadowed(button, &style.shadows), style.opacity),
            radius.top_left(),
        );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct ComboButton {
    label: Cow<'static, str>,
    content: Option<Callback<(), Element>>,
    indicator: Option<Callback<(), Element>>,
    items: Vec<MenuItem>,
    on_press: Option<Callback<(), ()>>,
    on_activate: Option<Callback<String, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl ComboButton {
    pub fn new(label: impl Into<Cow<'static, str>>, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            content: None,
            indicator: None,
            items,
            on_press: None,
            on_activate: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ComboButtonStyle) -> ComboButtonStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    /// A view drawn in place of the text; the label stays the accessible name.
    pub fn label<V: IntoElement>(mut self, label: impl Fn() -> V + 'static) -> Self {
        self.content = Some(Callback::new(move |()| label().into_element()));
        self
    }

    /// A view drawn in place of the chevron that opens the menu.
    pub fn indicator<V: IntoElement>(mut self, indicator: impl Fn() -> V + 'static) -> Self {
        self.indicator = Some(Callback::new(move |()| indicator().into_element()));
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style| style.sized(size))
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }

    pub fn on_activate(mut self, callback: impl Into<Callback<String, ()>>) -> Self {
        self.on_activate = Some(callback.into());
        self
    }
}

forward_overrides!(ComboButton);

impl Component for ComboButton {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: ComboButtonStyle = resolve(&self.style);
        let action = use_interaction();
        let arrow = use_interaction();
        let disabled = !use_is_enabled();
        let group = Paints::current(ControlState::default());
        let action_state = control_state(action, disabled);
        let action_paints = Paints::current(action_state);
        let arrow_state = control_state(arrow, disabled);
        let arrow_paints = Paints::current(arrow_state);
        let mut area = use_state(Area::default);
        let items = self.items.clone();
        let on_press = self.on_press.clone();
        let on_activate = self.on_activate.clone();
        let radius = style
            .shape
            .corner_radius(style.height, style.height, ambient());
        let primary = action
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .height(Size::fill())
            .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
            .center()
            .painted(&action_paints, &style.segment)
            // The menu half paints after this one and would cover the ring.
            .maybe(action.shows_focus(), |el| el.layer(1))
            .maybe(!action.shows_focus(), |el| {
                el.corner_radius(
                    CornerRadius::new(radius.top_left(), 0.0, 0.0, radius.bottom_left())
                        .with_smoothing(radius.smoothing()),
                )
            })
            .map(on_press.filter(|_| !disabled), |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .child(match &self.content {
                Some(content) => TextStyleScope::new(
                    style.font,
                    style.label.resolve(action_state).clone(),
                    content.clone(),
                )
                .into_element(),
                None => with_font(label().text(self.label.clone()), style.font)
                    .max_lines(1)
                    .color(action_paints.fill(&style.label))
                    .into_element(),
            });
        let menu = arrow
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(text!("more-options"))
            .a11y_builder(|node| node.set_has_popup(accesskit::HasPopup::Menu))
            .height(Size::fill())
            .padding(Gaps::new(
                0.0,
                style.menu_padding_x,
                0.0,
                style.menu_padding_x,
            ))
            .center()
            .painted(&arrow_paints, &style.segment)
            .maybe(!arrow.shows_focus(), |el| {
                el.corner_radius(
                    CornerRadius::new(0.0, radius.top_right(), radius.bottom_right(), 0.0)
                        .with_smoothing(radius.smoothing()),
                )
            })
            .on_press(move |_| {
                if disabled {
                    return;
                }
                open_menu_below(items.clone(), *area.peek(), on_activate.clone());
            })
            .child(match &self.indicator {
                Some(indicator) => TextStyleScope::new(
                    style.font,
                    style.chevron.resolve(arrow_state).clone(),
                    indicator.clone(),
                )
                .into_element(),
                None => symbol(
                    Symbol::ChevronDown,
                    style.chevron_size,
                    arrow_paints.color(style.chevron.resolve(arrow_state)),
                )
                .into_element(),
            });
        let (separator_width, separator_height) = style.separator_size;
        let combo = rect()
            .a11y_role(AccessibilityRole::Group)
            .a11y_alt(&*self.label)
            .height(Size::px(style.height))
            .corner_radius(radius)
            .painted(&group, &style.background)
            .bordered(&group, style.border.as_ref())
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .child(action.focus_ring(primary, radius.top_left()))
            .child(
                rect()
                    .width(Size::px(separator_width))
                    .height(Size::px(separator_height))
                    .background(group.fill(&style.separator)),
            )
            .child(arrow.focus_ring(menu, radius.top_left()));
        self.overrides
            .apply(dimmed(shadowed(combo, &style.shadows), style.opacity))
    }
}

#[derive(PartialEq)]
pub struct HelpLink {
    on_press: Option<Callback<(), ()>>,
    style: Theme,
    overrides: Overrides,
}

impl HelpLink {
    pub fn new() -> Self {
        Self {
            on_press: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(HelpLinkStyle) -> HelpLinkStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }
}

impl Default for HelpLink {
    fn default() -> Self {
        Self::new()
    }
}

forward_overrides!(HelpLink);

impl Component for HelpLink {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: HelpLinkStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = !use_is_enabled();
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let scale = crate::animation::use_animated(
            if interaction.pressed() {
                style.pressed_scale
            } else {
                1.0
            },
            style.animation,
        );
        let on_press = self.on_press.clone();
        let size = style.size;
        let radius = style.shape.corner_radius(size, size, ambient());
        let button = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(text!("help"))
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(radius)
            .center()
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .maybe(scale != 1.0, |el| el.scale(scale))
            .map(on_press.filter(|_| !disabled), |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .child(stroked_symbol(
                Symbol::QuestionMark,
                style.glyph.0,
                style.glyph.1,
                paints.color(style.label.resolve(state)),
            ));
        let root = interaction.focus_ring(
            dimmed(shadowed(button, &style.shadows), style.opacity),
            radius.top_left(),
        );
        self.overrides.apply(root)
    }
}

// SwiftUI's `ControlGroup` draws its buttons itself: a borderless one keeps the label color and a pressed fill there.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct InControlGroup(pub(crate) bool);

#[derive(PartialEq)]
pub struct ControlGroup {
    label: Cow<'static, str>,
    children: Vec<Element>,
    style: Theme,
    overrides: Overrides,
}

impl ControlGroup {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            children: Vec::new(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ControlGroupStyle) -> ControlGroupStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

forward_overrides!(ControlGroup);

impl Component for ControlGroup {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        use_provide_environment(InControlGroup(true));
        let style: ControlGroupStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let (separator_width, separator_height) = style.separator_size;
        let mut items = Vec::with_capacity(self.children.len() * 2);
        for (index, child) in self.children.iter().enumerate() {
            if index > 0 {
                items.push(
                    rect()
                        .width(Size::px(separator_width))
                        .height(Size::px(separator_height))
                        .background(paints.fill(&style.separator))
                        .into_element(),
                );
            }
            items.push(child.clone());
        }
        let height = style.height;
        let group = rect()
            .a11y_role(AccessibilityRole::Group)
            .a11y_alt(&*self.label)
            .height(Size::px(height))
            .corner_radius(style.shape.corner_radius(height, height, ambient()))
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .children(items);
        self.overrides
            .apply(dimmed(shadowed(group, &style.shadows), style.opacity))
    }
}

#[derive(PartialEq)]
pub struct ShareLink {
    label: Cow<'static, str>,
    content: Cow<'static, str>,
    style: Theme,
    overrides: Overrides,
}

impl ShareLink {
    pub fn new(label: impl Into<Cow<'static, str>>, content: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            content: content.into(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(MenuButtonStyle) -> MenuButtonStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

fn mail_uri(content: &str) -> String {
    let body: String = content
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("mailto:?body={body}")
}

forward_overrides!(ShareLink);

impl Component for ShareLink {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let content = self.content.to_string();
        let is_link = content.starts_with("http://") || content.starts_with("https://");
        let mut items = vec![
            MenuItem::action("copy", text!("share-copy")),
            MenuItem::action("mail", text!("share-mail")),
        ];
        if is_link {
            items.push(MenuItem::action("open", text!("share-open-with")));
        }
        let root = MenuButton {
            style: self.style.clone(),
            ..MenuButton::system_image(self.label.clone(), Symbol::SquareAndArrowUp, items)
        }
        .label_style(LabelStyle::TitleAndIcon)
        .menu_indicator(Visibility::Hidden)
        .on_activate(move |id: String| {
            let content = content.clone();
            match id.as_str() {
                "copy" => {
                    if let Err(error) = freya_clipboard::prelude::Clipboard::set(content) {
                        tracing::warn!(?error, "BarrierKit: could not copy to the clipboard");
                    }
                }
                "mail" => {
                    spawn(async move { crate::portal::open_uri(&mail_uri(&content), false).await });
                }
                _ => {
                    spawn(async move { crate::portal::open_uri(&content, true).await });
                }
            }
        });
        self.overrides.delegate(root)
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::adornments::Link;
    use crate::compact::IconButton;
    use crate::controls::Button;
    use crate::media::{MediaButton, RoundButton};
    use crate::menu::CheckState;
    use crate::modifiers::{EnvironmentModifiers, StyleModifiers};
    use crate::popup_button::PopUpButton;
    use crate::styles::{ButtonStyle, Role, ShapeStyle, StateValue};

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

    fn pressed(view: fn() -> Element) -> Vec<u8> {
        let mut window = window(false, view);
        window.move_cursor((8.0, 8.0));
        window.press_cursor((8.0, 8.0));
        window.sync_and_update();
        window.render().to_vec()
    }

    fn width(view: impl Fn() -> Element + 'static) -> f32 {
        window(false, view)
            .find(|node, element| {
                (element.accessibility().builder.role() != AccessibilityRole::GenericContainer)
                    .then(|| node.layout().area.width())
            })
            .unwrap()
    }

    fn hidden_label(style: ButtonStyle) -> ButtonStyle {
        ButtonStyle {
            label: StateValue::new(ShapeStyle::Clear),
            ..style
        }
    }

    #[test]
    fn the_right_button_does_not_press_a_button() {
        let press = |button| {
            let mut window = window(false, || Button::new("Open").into_element());
            window.move_cursor((8.0, 8.0));
            window.send_event(freya_core::integration::PlatformEvent::Mouse {
                name: freya_core::integration::MouseEventName::MouseDown,
                cursor: (8.0, 8.0).into(),
                button: Some(button),
            });
            window.sync_and_update();
            window.render().to_vec()
        };
        assert!(press(MouseButton::Left) != press(MouseButton::Right));
    }

    #[test]
    fn a_borderless_button_darkens_its_label_while_pressed_and_draws_no_bezel() {
        let button = || {
            Button::new("Edit")
                .style(ButtonStyle::borderless)
                .into_element()
        };
        let bezel = || {
            Button::new("Edit")
                .style(|style| hidden_label(style.borderless()))
                .into_element()
        };
        let icon = || IconButton::new(Symbol::Trash, "Trash").into_element();
        assert!(pressed(button) != picture(false, button));
        assert!(pressed(bezel) == picture(false, bezel));
        assert!(pressed(icon) != picture(false, icon));
    }

    #[test]
    fn a_menu_button_of_a_lone_symbol_keeps_the_label_color_and_no_bezel_while_pressed() {
        let menu = || MenuButton::system_image("More", Symbol::Ellipsis, Vec::new()).into_element();
        let labeled = || {
            MenuButton::system_image("More", Symbol::Ellipsis, Vec::new())
                .style(|style| MenuButtonStyle {
                    chevron: StateValue::new(ShapeStyle::Role(Role::Label)),
                    ..style
                })
                .into_element()
        };
        assert!(picture(false, menu) == picture(false, labeled));
        assert!(pressed(menu) == picture(false, menu));
    }

    #[test]
    fn a_borderless_button_in_a_control_group_keeps_the_label_color_and_a_pressed_fill() {
        let group = || {
            ControlGroup::new("Edit")
                .child(Button::new("Cut").style(ButtonStyle::borderless))
                .into_element()
        };
        let labeled = || {
            ControlGroup::new("Edit")
                .child(Button::new("Cut").style(|style| ButtonStyle {
                    label: StateValue::new(ShapeStyle::Role(Role::Label)),
                    ..style.borderless()
                }))
                .into_element()
        };
        let bezel = || {
            ControlGroup::new("Edit")
                .child(Button::new("Cut").style(|style| hidden_label(style.borderless())))
                .into_element()
        };
        assert!(picture(false, group) == picture(false, labeled));
        assert!(pressed(bezel) != picture(false, bezel));
    }

    #[test]
    fn a_destructive_button_darkens_while_pressed_and_stays_red_while_disabled() {
        let red = || {
            Button::new("Delete")
                .style(ButtonStyle::destructive)
                .into_element()
        };
        let plain = || Button::new("Delete").into_element();
        assert!(pressed(red) != picture(false, red));
        assert!(picture(true, red) != picture(true, plain));
    }

    #[test]
    fn a_link_dims_while_disabled_and_not_while_pressed() {
        let link = || Link::new("Learn more").into_element();
        let button = || {
            Button::new("Learn more")
                .style(ButtonStyle::link)
                .into_element()
        };
        for view in [link, button] {
            assert!(picture(true, view) != picture(false, view));
            assert!(pressed(view) == picture(false, view));
        }
    }

    #[test]
    fn a_disabled_square_button_dims_once() {
        let square = || {
            Button::new("Button")
                .style(ButtonStyle::small_square)
                .into_element()
        };
        let half = || {
            rect()
                .opacity(0.5)
                .child(Button::new("Button").style(|style| ButtonStyle {
                    label: StateValue::new(ShapeStyle::Role(Role::Label)),
                    ..style.small_square()
                }))
                .into_element()
        };
        assert!(picture(true, square) == picture(false, half));
    }

    #[test]
    fn a_combo_button_is_its_button_and_a_square_at_every_size() {
        for (size, height) in [
            (ControlSize::Mini, 16.0),
            (ControlSize::Regular, 24.0),
            (ControlSize::ExtraLarge, 36.0),
        ] {
            let combo = move || {
                ComboButton::new("Save", Vec::new())
                    .size(size)
                    .into_element()
            };
            let button = move || Button::new("Save").size(size).into_element();
            assert!((width(combo) - width(button) - height).abs() <= 1.0);
        }
    }

    #[test]
    fn a_menu_button_is_as_wide_as_a_pull_down_button_at_every_size() {
        for size in [
            ControlSize::Mini,
            ControlSize::Small,
            ControlSize::Regular,
            ControlSize::Large,
            ControlSize::ExtraLarge,
        ] {
            let menu = move || {
                MenuButton::new("Pull", Vec::new())
                    .size(size)
                    .into_element()
            };
            let scoped = move || {
                MenuButton::new("Pull", Vec::new())
                    .control_size(size)
                    .into_element()
            };
            let pull_down = move || {
                PopUpButton::new("Pull", use_state(|| 0usize))
                    .item("Pull")
                    .pulls_down(true)
                    .size(size)
                    .into_element()
            };
            assert!((width(menu) - width(pull_down)).abs() <= 1.0, "{size:?}");
            assert_eq!(width(scoped), width(menu), "{size:?}");
        }
    }

    #[test]
    fn a_disabled_menu_button_dims_its_bezel() {
        let bezel = || {
            MenuButton::new("Pull", Vec::new())
                .style(|style| MenuButtonStyle {
                    label: StateValue::new(ShapeStyle::Clear),
                    chevron: StateValue::new(ShapeStyle::Clear),
                    ..style
                })
                .into_element()
        };
        assert!(picture(true, bezel) != picture(false, bezel));
    }

    #[test]
    fn a_share_link_looks_like_a_button_with_the_share_symbol() {
        let share = || ShareLink::new("Share", "https://example.com").into_element();
        let button = || Button::system_image("Share", Symbol::SquareAndArrowUp).into_element();
        assert!(picture(false, share) == picture(false, button));
    }

    #[test]
    fn the_media_buttons_change_while_pressed() {
        let views: [fn() -> Element; 3] = [
            || MediaButton::new("Play").into_element(),
            || {
                rect()
                    .background(Color::BLACK)
                    .child(RoundButton::new(Symbol::Heart, "Like"))
                    .into_element()
            },
            || {
                RoundButton::new(Symbol::Heart, "Like")
                    .selected(true)
                    .into_element()
            },
        ];
        for view in views {
            assert!(pressed(view) != picture(false, view));
        }
    }

    #[test]
    fn a_pop_up_opens_over_its_checked_item_and_a_pull_down_below() {
        let items = vec![
            MenuItem::action("icons", "Icons"),
            MenuItem::action("list", "List").with_check(CheckState::Checkbox(true)),
        ];
        assert_eq!(popped_over(&items, false), Some(1));
        assert_eq!(popped_over(&items, true), None);
        assert_eq!(popped_over(&items[..1], false), None);
    }

    #[test]
    fn option_opens_the_alternate_menu_and_nothing_else_does() {
        let items = vec![MenuItem::action("group", "Group")];
        let alternate = vec![MenuItem::action("sort", "Sort")];
        assert_eq!(
            shown_items(&items, Some(&alternate), Modifiers::ALT),
            alternate
        );
        assert_eq!(
            shown_items(&items, Some(&alternate), Modifiers::empty()),
            items
        );
        assert_eq!(
            shown_items(&items, Some(&alternate), Modifiers::CONTROL),
            items
        );
        assert_eq!(shown_items(&items, None, Modifiers::ALT), items);
    }
}
