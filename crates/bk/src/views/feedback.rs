use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use freya_core::integration::{AppComponent, NavigationMode};

use ctdesign::{
    DIALOG_ALERT_BADGE, DIALOG_ALERT_CAUTION_AT, DIALOG_ALERT_CAUTION_SIZE,
    DIALOG_ALERT_TEXT_INSET, DIALOG_BUTTON_WIDTH, DIALOG_SHEET_HEIGHT, DIALOG_SHEET_WIDTH, SPACE_2,
};

use crate::app::defaults::app_id;
use crate::elements::{HStack, Overrides, forward_container, forward_overrides};
use crate::focus::{Focused, use_focus_state};
use crate::platform::{
    PanelMaterial, PopupAnchor, PopupGravity, PopupId, PopupSpec, Popups, WindowControls,
    WindowOptions,
};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size};

use crate::ProbeExt;
use crate::controls::{Button, Checkbox, ControlSize};
use crate::i18n::text;
use crate::menu::measure_face;
use crate::scroll::InScrollView;
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    AlertStyle, ButtonStyle, ContentUnavailableViewStyle, ControlState, ControlStyle,
    LayoutDirection, Paints, Role, ShapeStyle, SheetStyle, Theme, resolve,
};
use crate::symbol::{Image, Symbol, caution};
use crate::theme::color;

pub struct ContentUnavailableView(
    Rect,
    Cow<'static, str>,
    Symbol,
    Option<Cow<'static, str>>,
    Option<Element>,
    Theme,
);

impl ContentUnavailableView {
    pub fn new(title: impl Into<Cow<'static, str>>, symbol: Symbol) -> Self {
        Self::styled(title.into(), symbol, None, None, Theme::tengen())
    }

    pub fn search(query: &str) -> Self {
        Self::new(
            text!("no-results-for", query = query),
            Symbol::MagnifyingGlass,
        )
        .description(text!("check-the-spelling"))
    }

    pub fn description(self, description: impl Into<Cow<'static, str>>) -> Self {
        Self::styled(self.1, self.2, Some(description.into()), self.4, self.5)
    }

    pub fn actions(self, actions: impl IntoElement) -> Self {
        Self::styled(self.1, self.2, self.3, Some(actions.into_element()), self.5)
    }

    pub fn style(
        self,
        restyle: impl Fn(ContentUnavailableViewStyle) -> ContentUnavailableViewStyle + 'static,
    ) -> Self {
        Self::styled(self.1, self.2, self.3, self.4, self.5.style(restyle))
    }

    fn styled(
        title: Cow<'static, str>,
        icon: Symbol,
        description: Option<Cow<'static, str>>,
        actions: Option<Element>,
        theme: Theme,
    ) -> Self {
        let style: ContentUnavailableViewStyle = resolve(&theme);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let view = rect()
            .expanded()
            .center()
            .direction(Direction::Vertical)
            .child(
                rect()
                    .probe("content-unavailable-symbol")
                    .horizontal()
                    .cross_align(Alignment::Center)
                    .child(rect().height(Size::px(style.symbol_line)))
                    .child(
                        Image::system(icon)
                            .size(style.symbol_size)
                            .color(paints.color(style.symbol.resolve(state))),
                    ),
            )
            .child(
                rect()
                    .probe("content-unavailable-title")
                    .margin(Gaps::new(style.symbol_gap, 0.0, 0.0, 0.0))
                    .child(text(
                        title.clone(),
                        style.title_font,
                        paints.color(style.title.resolve(state)),
                    )),
            )
            .maybe_child(description.clone().map(|description| {
                rect()
                    .probe("content-unavailable-description")
                    .margin(Gaps::new(style.description_gap, 0.0, 0.0, 0.0))
                    .child(text(
                        description,
                        style.description_font,
                        paints.color(style.description.resolve(state)),
                    ))
            }))
            .maybe_child(actions.clone().map(|actions| {
                rect()
                    .probe("content-unavailable-actions")
                    .margin(Gaps::new(style.actions_gap, 0.0, 0.0, 0.0))
                    .child(actions)
            }));
        Self(view, title, icon, description, actions, theme)
    }
}

forward_container!(ContentUnavailableView);

#[derive(PartialEq)]
pub struct Sheet {
    content: Element,
    theme: Theme,
    alert: bool,
}

// A window-modal sheet leaves minimize and zoom working but disables close, as in AppKit.
#[derive(Clone, Copy)]
pub(crate) struct OpenSheets(pub(crate) State<u32>);

impl OpenSheets {
    pub(crate) fn any() -> bool {
        try_consume_root_context::<OpenSheets>().is_some_and(|OpenSheets(open)| *open.read() > 0)
    }
}

// A sheet drawn in its window's own tree holds the keyboard its window gave up.
#[derive(Clone, PartialEq)]
pub(crate) struct InSheet;

// AppKit: under a sheet the window still drags by its title bar and minimizes and zooms.
pub(crate) const SHEET_TITLEBAR: Layer = Layer::OverlayLevel(2);
pub(crate) const SHEET_TRAFFIC_LIGHTS: Layer = Layer::OverlayLevel(3);

#[derive(PartialEq)]
struct SheetPresence;

impl Component for SheetPresence {
    fn render(&self) -> impl IntoElement {
        let open = use_hook(try_consume_root_context::<OpenSheets>);
        use_hook(move || {
            if let Some(OpenSheets(mut open)) = open {
                *open.write() += 1;
            }
        });
        use_drop(move || {
            if let Some(OpenSheets(mut open)) = open {
                let count = *open.peek();
                open.set(count.saturating_sub(1));
            }
        });
        rect()
    }
}

impl Sheet {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_element(),
            theme: Theme::tengen(),
            alert: false,
        }
    }

    fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    pub fn style(mut self, restyle: impl Fn(SheetStyle) -> SheetStyle + 'static) -> Self {
        self.theme = self.theme.style(restyle);
        self
    }
}

impl Component for Sheet {
    fn render(&self) -> impl IntoElement {
        // A sheet window has no shadow where the kit frames windows (no compositor does), so there the sheet
        // draws in its parent with its own.
        let window = use_hook(|| {
            try_consume_root_context::<WindowControls>()
                .filter(|controls| !controls.panel && !controls.kit_framed)
        });
        match window {
            Some(parent) => SheetWindow {
                content: self.content.clone(),
                theme: self.theme.clone(),
                parent: Parent(parent),
                alert: self.alert,
            }
            .into_element(),
            None if self.alert && opens_alert_popup() => AlertPopup {
                content: self.content.clone(),
                theme: self.theme.clone(),
            }
            .into_element(),
            None => scrim(&resolve(&self.theme))
                .child(sheet_panel(
                    crate::environment::EnvironmentScope::new(InSheet, self.content.clone()),
                    &resolve(&self.theme),
                ))
                .into_element(),
        }
    }
}

fn opens_alert_popup() -> bool {
    try_consume_root_context::<Popups>().is_some()
        && crate::platform::PopupMaterials::get()
        && !try_consume_root_context::<crate::platform::backdrop::NativeSheets>()
            .is_some_and(|sheets| sheets.0)
}

// A surface that is no window (a layer surface, a popup) opens no child window: its alert is a popup on the same
// glass, over the scrim. The content is laid out unseen first, so the popup opens at its size.
#[derive(PartialEq)]
struct AlertPopup {
    content: Element,
    theme: Theme,
}

impl Component for AlertPopup {
    fn render(&self) -> impl IntoElement {
        let first = self.content.clone();
        // Global: the popup may render once more after this component unmounts.
        let mut shared = use_hook(move || State::create_global(first));
        if *shared.peek() != self.content {
            shared.set(self.content.clone());
        }
        let size = use_hook(|| State::create_global((0u32, 0u32)));
        let popups = use_hook(Popups::get);
        let opened: Rc<Cell<Option<PopupId>>> = use_hook(Rc::default);
        let style: SheetStyle = resolve(&self.theme);
        let padding = style.padding;
        let root = Platform::get().current_window().root_size;
        let (opener, id) = (popups.clone(), opened.clone());
        use_side_effect(move || {
            let window = *root.read();
            let fitted = *size.read();
            if fitted.1 == 0 {
                return;
            }
            let spec = alert_spec((window.width, window.height), fitted);
            match id.get() {
                Some(id) => opener.reposition(id, spec),
                None => id.set(Some(opener.open_alert(
                    spec,
                    AppComponent::from(move || alert_popup_root(shared, size, padding)),
                ))),
            }
        });
        use_drop(move || {
            if let Some(id) = opened.take() {
                popups.close(id);
            }
            shared.set(rect().into_element());
        });
        scrim(&style).maybe_child((size.read().1 == 0).then(|| {
            rect().opacity(0.0).interactive(false).child(measured(
                self.content.clone(),
                size,
                padding,
            ))
        }))
    }
}

fn alert_popup_root(content: State<Element>, size: State<(u32, u32)>, padding: f32) -> Rect {
    rect()
        .expanded()
        .child(crate::environment::EnvironmentScope::new(
            crate::glass::DrawnGlass(true),
            measured(content.read().clone(), size, padding),
        ))
}

fn measured(content: Element, mut size: State<(u32, u32)>, padding: f32) -> Rect {
    rect()
        .padding(Gaps::new_all(padding))
        .on_sized(move |event: Event<SizedEventData>| {
            let area = event.area.size;
            size.set_if_modified((area.width.ceil() as u32, area.height.ceil() as u32));
        })
        .child(content)
}

// xdg_positioner's terms for the middle of a surface: the alert hangs centred from a line half its height above it.
fn alert_spec((width, height): (f32, f32), size: (u32, u32)) -> PopupSpec {
    PopupSpec {
        anchor_rect: (
            0,
            ((height - size.1 as f32) / 2.0).round() as i32,
            width.round().max(1.0) as u32,
            1,
        ),
        anchor: PopupAnchor::Top,
        gravity: PopupGravity::Bottom,
        size,
        ..PopupSpec::default()
    }
}

struct Parent(WindowControls);

impl PartialEq for Parent {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

// Like an AppKit sheet, the dialog is a modal child window (xdg-dialog-v1); the compositor
// keeps it centered on the window that opened it.
#[derive(PartialEq)]
struct SheetWindow {
    content: Element,
    theme: Theme,
    parent: Parent,
    alert: bool,
}

impl Component for SheetWindow {
    fn render(&self) -> impl IntoElement {
        let first = self.content.clone();
        // Global: the sheet window may render once more after this component unmounts.
        let mut shared = use_hook(move || State::create_global(first));
        if *shared.peek() != self.content {
            shared.set(self.content.clone());
        }
        let opened: Rc<RefCell<Option<WindowControls>>> = use_hook(Rc::default);
        let closed: Rc<Cell<bool>> = use_hook(Rc::default);
        let theme = self.theme.clone();
        let parent = self.parent.0.clone();
        let panel = if self.alert {
            PanelMaterial::Alert
        } else {
            PanelMaterial::Sheet
        };
        let registered = opened.clone();
        let unmounted = closed.clone();
        let mut limit = use_hook(|| State::create_global((0.0f32, 0.0f32)));
        let window = *Platform::get().current_window().root_size.read();
        limit.set_if_modified((window.width, window.height));
        use_hook(move || {
            parent.open_sheet(
                AppComponent::from(move || {
                    sheet_window_root(shared, &theme, &registered, &unmounted, Some(limit), panel)
                }),
                WindowOptions::new("", app_id()).size((DIALOG_SHEET_WIDTH, DIALOG_SHEET_HEIGHT)),
            )
        });
        use_drop(move || {
            closed.set(true);
            if let Some(window) = opened.borrow_mut().take() {
                window.close();
            }
            shared.set(rect().into_element());
        });
        SheetPresence
    }
}

// How much of the veil shows, 0 where the platform draws its own.
pub(crate) fn use_sheet_veil() -> f32 {
    let open = OpenSheets::any();
    let veiled = crate::animation::use_animated_opacity(
        f32::from(u8::from(open)),
        crate::styles::Animation::Custom {
            duration_ms: u64::from(ctdesign::GLASS_SHEET_DIM_MS),
            curve: if open { veil_shown } else { veil_hidden },
        },
    );
    let veiled_by_platform = try_consume_root_context::<crate::platform::backdrop::NativeSheets>()
        .is_some_and(|sheets| sheets.0)
        || try_consume_root_context::<WindowControls>().is_none_or(|window| window.desktop);
    if veiled_by_platform { 0.0 } else { veiled }
}

#[derive(PartialEq)]
pub(crate) struct SheetVeil;

impl Component for SheetVeil {
    fn render(&self) -> impl IntoElement {
        let open = OpenSheets::any();
        let veiled = use_sheet_veil();
        if veiled <= 0.0 {
            return rect();
        }
        let style: SheetStyle = resolve(&Theme::tengen());
        let paints = Paints::current(ControlState::default());
        rect()
            .position(Position::new_absolute().left(0.0).top(0.0))
            .width(Size::fill())
            .height(Size::percent(100.0))
            .layer(Layer::Overlay)
            .painted(&paints, &style.scrim)
            .opacity(veiled)
            // The bars and the glass stand on surfaces above the window's: the veil covers them from one of its own.
            .child(crate::platform::backdrop::Declared::layer())
            .maybe(open, |veil| {
                veil.on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation())
            })
    }
}

fn veil_shown(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = ctdesign::GLASS_SHEET_SLIDE_IN_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

fn veil_hidden(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = ctdesign::GLASS_SHEET_SLIDE_OUT_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

pub(crate) fn sheet_window_root(
    content: State<Element>,
    theme: &Theme,
    opened: &Rc<RefCell<Option<WindowControls>>>,
    closed: &Rc<Cell<bool>>,
    limit: Option<State<(f32, f32)>>,
    panel: PanelMaterial,
) -> Rect {
    let window = WindowControls::get();
    let registered = opened.clone();
    let own = window.clone();
    let unmounted = closed.get();
    use_hook(move || {
        if unmounted {
            own.close();
        } else {
            *registered.borrow_mut() = Some(own);
        }
    });
    // The sheet takes its content's height, so a form in it keeps its own, as in a sheet drawn in its parent.
    use_provide_context(|| InScrollView);
    let style: SheetStyle = resolve(theme);
    let paints = Paints::current(ControlState::default());
    // Where the compositor draws effects, it draws the sheet's material, as AppKit does under a native sheet.
    let native = try_consume_root_context::<crate::platform::backdrop::NativeSheets>()
        .is_some_and(|sheets| sheets.0);
    // An alert is Liquid Glass, with its own corners, as AppKit's; a sheet is opaque.
    let glass = panel == PanelMaterial::Alert && crate::glass::native_glass();
    let material = glass || crate::glass::composed_by_compositor() && !native;
    // The material stands in for the window's background only: a sheet with a fill of its own paints it.
    let painted = !material
        || !glass
            && *style.background.resolve(ControlState::default())
                != ShapeStyle::Role(Role::WindowBackground);
    let mut area = use_state(torin::prelude::Area::default);
    let shown = *area.read();
    let radius = match style.shape {
        crate::styles::Shape::RoundedRectangle { radius, .. } => radius,
        _ => 0.0,
    };
    crate::glass_panel::use_publish(material, radius, shown, false, panel);
    rect()
        .expanded()
        .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
        .maybe(painted, |root| root.painted(&paints, &style.background))
        // The window's own background would hide the glass the compositor draws under it.
        .maybe_child(
            glass.then(|| {
                crate::glass_panel::hole((0.0, 0.0), (shown.width(), shown.height()), 0.0)
            }),
        )
        .child(
            rect()
                .padding(Gaps::new_all(style.padding))
                .on_sized(move |event: Event<SizedEventData>| {
                    let size = event.area.size;
                    let most = limit.map_or((0.0, 0.0), |limit| *limit.peek());
                    window.fit(sheet_fit((size.width, size.height), most));
                })
                .child(content.read().clone()),
        )
}

fn scrim(style: &SheetStyle) -> Rect {
    let paints = Paints::current(ControlState::default());
    // An overlay escapes the window root's clip, so a window the kit frames rounds its scrim itself.
    let framed =
        try_consume_root_context::<WindowControls>().is_some_and(|controls| controls.draws_frame());
    rect()
        .position(Position::new_absolute().left(0.0).top(0.0))
        .width(Size::fill())
        .height(Size::percent(100.0))
        .layer(Layer::Overlay)
        .maybe(framed, |scrim| {
            scrim.corner_radius(crate::style::continuous_corner(
                ctdesign::CORNER_WINDOW.fitted,
            ))
        })
        .painted(&paints, &style.scrim)
        .main_align(Alignment::Center)
        .cross_align(Alignment::Center)
        .child(SheetPresence)
}

// A sheet's own surface: its padding, shape, background, border and shadow.
pub(crate) fn sheet_panel(content: impl IntoElement, style: &SheetStyle) -> Element {
    let paints = Paints::current(ControlState::default());
    crate::controls::shadowed(
        rect()
            .a11y_role(AccessibilityRole::Dialog)
            .padding(Gaps::new_all(style.padding))
            .corner_radius(
                style
                    .shape
                    .corner_radius(0.0, 0.0, LayoutDirection::LeftToRight),
            )
            .painted(&paints, &style.background)
            .map(style.border.as_ref(), |el, (paint, width)| {
                el.border(
                    Border::new()
                        .width(*width)
                        .alignment(BorderAlignment::Outer)
                        .fill(color(paints.color(paint))),
                )
            })
            .child(content),
        &style.shadows,
    )
    .into_element()
}

#[derive(PartialEq)]
pub struct Alert {
    style: Theme,
    title: Cow<'static, str>,
    message: Cow<'static, str>,
    confirm: Cow<'static, str>,
    cancel: Cow<'static, str>,
    on_confirm: Option<Callback<(), ()>>,
    on_cancel: Option<Callback<(), ()>>,
    destructive: bool,
    icon: Option<Element>,
    extra_buttons: Vec<(Cow<'static, str>, Callback<(), ()>)>,
    accessory: Option<Element>,
    suppressed: Option<State<bool>>,
    critical: bool,
    single: bool,
    default_button: bool,
    presented: Option<State<bool>>,
}

impl Alert {
    pub fn new(title: impl Into<Cow<'static, str>>, message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            style: Theme::tengen(),
            title: title.into(),
            message: message.into(),
            confirm: text!("ok").into(),
            cancel: text!("cancel").into(),
            on_confirm: None,
            on_cancel: None,
            destructive: false,
            icon: None,
            extra_buttons: Vec::new(),
            accessory: None,
            suppressed: None,
            critical: false,
            single: false,
            default_button: true,
            presented: None,
        }
    }

    pub(crate) fn dismissing(mut self, presented: State<bool>) -> Self {
        self.presented = Some(presented);
        self
    }

    pub fn style(mut self, restyle: impl Fn(AlertStyle) -> AlertStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_element());
        self
    }

    pub fn critical(mut self) -> Self {
        self.critical = true;
        self
    }

    /// No button is the default: Return confirms nothing, the confirm button stays plain and Cancel takes the focus.
    pub fn no_default_button(mut self) -> Self {
        self.default_button = false;
        self
    }

    /// Draws only the confirm button, as an `NSAlert` given one button; Escape still dismisses it.
    pub fn single_button(mut self) -> Self {
        self.single = true;
        self
    }

    pub fn accessory_view(mut self, view: impl IntoElement) -> Self {
        self.accessory = Some(view.into_element());
        self
    }

    /// SwiftUI's `dialogSuppressionToggle(isSuppressed:)`: a "Don’t ask again" checkbox above the buttons.
    pub fn suppression_toggle(mut self, suppressed: State<bool>) -> Self {
        self.suppressed = Some(suppressed);
        self
    }

    pub fn add_button(
        mut self,
        label: impl Into<Cow<'static, str>>,
        callback: impl Into<Callback<(), ()>>,
    ) -> Self {
        self.extra_buttons.push((label.into(), callback.into()));
        self
    }

    pub fn confirm(
        mut self,
        label: impl Into<Cow<'static, str>>,
        callback: impl Into<Callback<(), ()>>,
    ) -> Self {
        self.confirm = label.into();
        self.on_confirm = Some(callback.into());
        self
    }

    /// The confirm button destroys something: it is red and, as `NSAlert`'s, never the default button.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn cancel(
        mut self,
        label: impl Into<Cow<'static, str>>,
        callback: impl Into<Callback<(), ()>>,
    ) -> Self {
        self.cancel = label.into();
        self.on_cancel = Some(callback.into());
        self
    }
}

/// The alert's width: it grows with its texts from `width` to `max_width` and wraps them beyond.
fn alert_width(style: &AlertStyle, text_inset: f32, title: &str, message: &str) -> f32 {
    let widest = |text: &str, font| {
        text.lines()
            .map(|line| measure_face(line, font))
            .fold(0.0, f32::max)
    };
    let texts = widest(title, style.title_font).max(widest(message, style.message_font));
    (texts + 2.0 * text_inset).clamp(style.width, style.max_width)
}

// NSAlert centers its icon and its texts only while each text takes one line and nothing stands between them and the buttons.
fn fits_one_line(text: &str, font: ctdesign::Font, room: f32) -> bool {
    text.lines().count() <= 1 && measure_face(text, font) <= room
}

#[derive(PartialEq)]
pub struct SheetButtons {
    cancel: Cow<'static, str>,
    on_cancel: Callback<(), ()>,
    confirm: Cow<'static, str>,
    on_confirm: Callback<(), ()>,
    confirm_disabled: bool,
    leading: Option<Element>,
    large: bool,
    equal_width: bool,
    overrides: Overrides,
}

impl SheetButtons {
    pub fn new(
        cancel: impl Into<Cow<'static, str>>,
        on_cancel: impl Into<Callback<(), ()>>,
        confirm: impl Into<Cow<'static, str>>,
        on_confirm: impl Into<Callback<(), ()>>,
    ) -> Self {
        Self {
            cancel: cancel.into(),
            on_cancel: on_cancel.into(),
            confirm: confirm.into(),
            on_confirm: on_confirm.into(),
            confirm_disabled: false,
            leading: None,
            large: false,
            equal_width: false,
            overrides: Overrides::default(),
        }
    }

    pub fn confirm_disabled(mut self, disabled: bool) -> Self {
        self.confirm_disabled = disabled;
        self
    }

    pub fn leading(mut self, view: impl IntoElement) -> Self {
        self.leading = Some(view.into_element());
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    pub fn equal_width(mut self) -> Self {
        self.equal_width = true;
        self
    }
}

forward_overrides!(SheetButtons);

impl Component for SheetButtons {
    fn render(&self) -> impl IntoElement {
        let (large, equal_width) = (self.large, self.equal_width);
        let fit = move |button: Button| {
            let button = if large {
                button
                    .size(ControlSize::Large)
                    .width(Size::px(DIALOG_BUTTON_WIDTH))
            } else {
                button
            };
            if equal_width {
                button.width(Size::flex(1.0))
            } else {
                button
            }
        };
        let cancel = fit(Button::new(self.cancel.clone())
            .keyboard_shortcut(crate::app::Shortcut::CANCEL_ACTION)
            .on_press(self.on_cancel.clone()));
        let confirm = fit(Button::new(self.confirm.clone())
            .style(ButtonStyle::bordered_prominent)
            .disabled(self.confirm_disabled)
            .on_press(self.on_confirm.clone()));
        let row = HStack::new()
            .width(Size::fill())
            .content(Content::flex())
            .spacing(SPACE_2);
        let root = if equal_width {
            row.child(cancel).child(confirm)
        } else {
            row.maybe_child(self.leading.clone())
                .child(rect().width(Size::flex(1.0)))
                .child(cancel)
                .child(confirm)
        };
        self.overrides.apply(root)
    }
}

// NSAlert's initialFirstResponder: the button takes the focus its dialog opens with, unless a field asked for it.
#[derive(PartialEq)]
struct FirstResponder(Element);

impl Component for FirstResponder {
    fn render(&self) -> impl IntoElement {
        let focus = use_focus_state::<()>();
        let mut given = use_state(|| false);
        use_side_effect(move || {
            let mut window = Platform::get().current_window();
            let dialog_holds_it =
                window.focused_accessibility_node.read().role() == AccessibilityRole::AlertDialog;
            if dialog_holds_it && !*given.peek() {
                given.set(true);
                window.navigation_mode.set(NavigationMode::Keyboard);
                focus.set(Some(()));
            }
        });
        Focused::new(focus, (), self.0.clone())
    }
}

impl Component for Alert {
    fn render(&self) -> impl IntoElement {
        let style: AlertStyle = resolve(&self.style);
        let sheet_style: SheetStyle = resolve(&Theme::tengen());
        let destructive = self.destructive;
        let default_button = self.default_button && !destructive;
        let state = ControlState::default();
        let paints = Paints::current(state);
        let presented = self.presented;
        let dismiss = move || {
            if let Some(mut presented) = presented {
                presented.set(false);
            }
        };
        let call = |callback: &Option<Callback<(), ()>>| {
            let callback = callback.clone();
            move || {
                if let Some(cb) = &callback {
                    cb.call(());
                }
                dismiss();
            }
        };
        let (confirm, cancel) = (call(&self.on_confirm), call(&self.on_cancel));
        let (on_confirm, on_cancel) = (confirm.clone(), cancel.clone());

        let inset = sheet_style.padding - style.padding;
        let padding = style.padding;
        let gap = style.buttons_margin_top;
        let width = alert_width(
            &style,
            sheet_style.padding + DIALOG_ALERT_TEXT_INSET,
            &self.title,
            &self.message,
        );
        let room = width - 2.0 * (sheet_style.padding + DIALOG_ALERT_TEXT_INSET);
        let centered = self.accessory.is_none()
            && self.suppressed.is_none()
            && fits_one_line(&self.title, style.title_font, room)
            && fits_one_line(&self.message, style.message_font, room);
        // NSTextField lays its text 2 points in from its frame (its line fragment padding), the icon none.
        let text_inset = Gaps::new(0.0, DIALOG_ALERT_TEXT_INSET, 0.0, DIALOG_ALERT_TEXT_INSET);
        // NSAlert stacks two buttons too when a title does not fit half the row.
        let large = ButtonStyle::tengen().sized(ControlSize::Large);
        let half = (width - 2.0 * padding - style.buttons_spacing) / 2.0;
        let fits = |title: &str| measure_face(title, large.font) + 2.0 * large.padding_x <= half;
        let stacked =
            !self.extra_buttons.is_empty() || !(fits(&self.cancel) && fits(&self.confirm));
        let button_width = if stacked {
            Size::fill()
        } else {
            Size::flex(1.0)
        };
        // AppKit's AXDefaultButton and AXCancelButton: AccessKit marks them by role and key (aria-keyshortcuts).
        let cancel_button = Button::new(self.cancel.clone())
            .size(ControlSize::Large)
            .width(button_width.clone())
            .ignores_return(!default_button)
            .a11y_builder(|node| node.set_keyboard_shortcut("Escape"))
            .on_press(move |_| on_cancel());
        let cancel_button = if default_button {
            cancel_button.into_element()
        } else {
            FirstResponder(cancel_button.into_element()).into_element()
        };
        let confirm_button = Button::new(self.confirm.clone())
            .style(move |button| {
                if destructive {
                    button.destructive()
                } else if default_button {
                    button.bordered_prominent()
                } else {
                    button
                }
            })
            .size(ControlSize::Large)
            .width(button_width.clone())
            .ignores_return(!default_button)
            .maybe(default_button, |button| {
                button
                    .a11y_role(AccessibilityRole::DefaultButton)
                    .a11y_builder(|node| node.set_keyboard_shortcut("Enter"))
            })
            .on_press(move |_| on_confirm());
        let buttons = rect()
            .width(Size::fill())
            .margin(Gaps::new(gap, 0.0, 0.0, 0.0));
        let buttons = if stacked {
            buttons
                .direction(Direction::Vertical)
                .spacing(style.buttons_stack_spacing)
                .child(confirm_button)
                .children(self.extra_buttons.iter().map(|(label, callback)| {
                    let callback = callback.clone();
                    Button::new(label.clone())
                        .size(ControlSize::Large)
                        .width(button_width.clone())
                        .ignores_return(!default_button)
                        .on_press(move |_| {
                            callback.call(());
                            dismiss();
                        })
                        .into_element()
                }))
                .maybe_child((!self.single).then_some(cancel_button))
        } else {
            buttons
                .direction(Direction::Horizontal)
                .content(Content::flex())
                .spacing(style.buttons_spacing)
                .maybe_child((!self.single).then_some(cancel_button))
                .child(confirm_button)
        };
        let icon = self.icon.clone().map(|app_icon| {
            let icon_box = rect()
                .width(Size::px(style.icon_size))
                .height(Size::px(style.icon_size))
                .margin(Gaps::new(0.0, 0.0, style.icon_gap - style.spacing, 0.0))
                .overflow(Overflow::Clip);
            if self.critical {
                let [x, y] = DIALOG_ALERT_CAUTION_AT;
                icon_box
                    .child(
                        rect()
                            .position(Position::new_absolute().left(x).top(y))
                            .child(caution(DIALOG_ALERT_CAUTION_SIZE)),
                    )
                    .child(
                        rect()
                            .position(
                                Position::new_absolute()
                                    .left(style.icon_size - DIALOG_ALERT_BADGE)
                                    .top(style.icon_size - DIALOG_ALERT_BADGE),
                            )
                            .width(Size::px(DIALOG_ALERT_BADGE))
                            .height(Size::px(DIALOG_ALERT_BADGE))
                            .overflow(Overflow::Clip)
                            .child(app_icon),
                    )
            } else {
                icon_box.child(app_icon)
            }
        });
        let message = self.message.clone();
        Sheet::new(
            rect()
                .a11y_role(AccessibilityRole::AlertDialog)
                .a11y_alt(&*self.title)
                .a11y_builder(move |node| {
                    node.set_modal();
                    if !message.is_empty() {
                        node.set_description(&*message);
                    }
                })
                .a11y_focusable(true)
                .a11y_auto_focus(true)
                .width(Size::px(width - 2.0 * style.padding))
                .direction(Direction::Vertical)
                .on_global_key_down(move |event: Event<KeyboardEventData>| match event.key {
                    Key::Named(NamedKey::Enter) if default_button => confirm(),
                    Key::Named(NamedKey::Escape) => cancel(),
                    _ => {}
                })
                .child(
                    rect()
                        .width(Size::fill())
                        .direction(Direction::Vertical)
                        .maybe(centered, |texts| texts.cross_align(Alignment::Center))
                        .spacing(style.spacing)
                        .padding(Gaps::new(inset, inset, 0.0, inset))
                        .maybe_child(icon)
                        .child(
                            rect().padding(text_inset).child(
                                text(
                                    self.title.clone(),
                                    style.title_font,
                                    paints.color(style.title.resolve(state)),
                                )
                                .max_lines(None),
                            ),
                        )
                        .maybe_child((!self.message.is_empty()).then(|| {
                            rect().padding(text_inset).child(
                                text(
                                    self.message.clone(),
                                    style.message_font,
                                    paints.color(style.message.resolve(state)),
                                )
                                .max_lines(None),
                            )
                        })),
                )
                .maybe_child(self.accessory.clone().map(|view| {
                    rect()
                        .width(Size::fill())
                        .margin(Gaps::new(gap, 0.0, 0.0, 0.0))
                        .child(view)
                }))
                .maybe_child(self.suppressed.map(|suppressed| {
                    let inset = inset + DIALOG_ALERT_TEXT_INSET;
                    rect()
                        .margin(Gaps::new(gap, 0.0, 0.0, inset))
                        .child(Checkbox::new(text!("dont-ask-again"), suppressed))
                }))
                .child(buttons),
        )
        .style(move |sheet| SheetStyle {
            padding,
            ..sheet.alert()
        })
        .alert()
    }
}

// A sheet takes its content's size, never more than the window it opens on: content that follows its sheet's size
// would otherwise widen it frame after frame.
fn sheet_fit((width, height): (f32, f32), (most_width, most_height): (f32, f32)) -> (u32, u32) {
    let within = |value: f32, most: f32| if most > 0.0 { value.min(most) } else { value };
    (
        within(width, most_width).ceil() as u32,
        within(height, most_height).ceil() as u32,
    )
}

#[cfg(test)]
mod sheet_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    const WINDOW: (f32, f32) = (920.0, 600.0);
    const PADDING: f32 = 20.0;

    #[test]
    fn a_field_in_a_sheet_drawn_in_its_window_keeps_its_caret() {
        let app = || {
            Sheet::new(
                crate::controls::TextField::new(use_state(String::new), "Name").auto_focus(true),
            )
        };
        let (mut window, _) = TestingRunner::new(
            app,
            Size2D::new(300.0, 200.0),
            |runner| runner.provide_root_context(|| OpenSheets(State::create(0))),
            1.0,
        );
        window.poll_n(std::time::Duration::ZERO, 5);
        assert!(window.run_in(OpenSheets::any));
        let carets = window.find_many(|_, element| {
            (element as &dyn std::any::Any)
                .downcast_ref::<crate::caret::Caret>()
                .map(|_| ())
        });
        assert_eq!(carets.len(), 1);
    }

    #[test]
    fn an_alert_over_a_surface_that_is_no_window_opens_in_its_middle() {
        let spec = alert_spec((1280.0, 800.0), (260, 200));
        assert_eq!(spec.anchor_rect, (0, 300, 1280, 1));
        assert_eq!(spec.size, (260, 200));
        assert!(!spec.grab);
    }

    #[test]
    fn an_alert_grows_with_its_texts_between_the_short_and_the_long_widths() {
        let appkit = AlertStyle::tengen();
        let style = AlertStyle {
            max_width: ctdesign::DIALOG_ALERT_MAX_WIDTH,
            ..appkit.clone()
        };
        assert_eq!(alert_width(&style, PADDING, "Delete?", ""), style.width);
        let long = "¿Quieres cambiar la extensión “.txt” por “.md”? Si guardas este cambio, el documento se abrirá con otra aplicación.";
        assert_eq!(alert_width(&style, PADDING, long, ""), style.max_width);
        assert_eq!(alert_width(&appkit, PADDING, long, ""), 260.0);
        let middle = alert_width(&style, PADDING, "Delete the twelve selected items now?", "");
        assert!(style.width <= middle && middle <= style.max_width);
    }

    fn alert_window(alert: impl Fn() -> Alert + 'static) -> TestingRunner {
        let (mut window, _) = TestingRunner::new(
            move || rect().child(alert()),
            Size2D::new(600.0, 500.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        window
    }

    // How far the title's middle is from the alert's.
    fn title_off_center(alert: impl Fn() -> Alert + 'static) -> f32 {
        let title = alert_window(alert)
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text.starts_with("Delete"))
                    .map(|_| node.layout().area)
            })
            .expect("the title");
        title.center().x - 300.0
    }

    #[test]
    fn an_alert_centers_its_texts_only_while_each_takes_one_line_over_the_buttons() {
        const TITLE: &str = "Delete this file?";
        const DETAIL: &str = "You can’t undo this.";
        let long = "This file will be deleted from all your devices and you will not get it back.";
        assert!(title_off_center(|| Alert::new(TITLE, DETAIL)).abs() <= 0.5);
        assert!(title_off_center(|| Alert::new(TITLE, "")).abs() <= 0.5);
        assert!(title_off_center(move || Alert::new(TITLE, long)) < -20.0);
        assert!(title_off_center(|| Alert::new(TITLE, "One.\nTwo.")) < -20.0);
        assert!(
            title_off_center(
                || Alert::new(TITLE, DETAIL).accessory_view(rect().height(Size::px(20.0)))
            ) < -20.0
        );
        assert!(
            title_off_center(|| Alert::new(TITLE, DETAIL).suppression_toggle(use_state(|| false)))
                < -20.0
        );
    }

    #[test]
    fn an_alert_wraps_its_texts_inside_their_column() {
        for words in 5..20 {
            let text = "la mi ".repeat(words);
            let widths = alert_window(move || Alert::new(text.clone(), text.clone())).find_many(
                |node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text.starts_with("la"))
                        .map(|_| node.layout().area.width())
                },
            );
            assert_eq!(widths.len(), 2);
            // Freya lays a paragraph out one point wider than its column.
            assert!(widths.iter().all(|width| *width <= 217.0), "{widths:?}");
        }
    }

    #[test]
    fn an_assistive_app_reads_the_alert_its_message_and_which_button_confirms_or_cancels() {
        thread_local! {
            static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
        }
        fn alert() -> impl IntoElement {
            let shown = use_state(|| false);
            SHOWN.set(Some(shown));
            rect().maybe_child(shown.read().then(|| {
                Alert::new("Delete “a.txt”?", "You cannot undo this action.")
                    .confirm("Delete", |_| {})
                    .cancel("Keep", |_| {})
            }))
        }
        let (mut window, _) = TestingRunner::new(alert, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        // An update names only what changed, so the alert shows after the first one.
        let mut shown = SHOWN.get().expect("the alert's flag");
        window.run_in(|| shown.set(true));
        let update = window.sync_and_update();
        let node = |found: &dyn Fn(&accesskit::Node) -> bool| {
            update
                .nodes
                .iter()
                .map(|(_, node)| node)
                .find(|node| found(node))
                .expect("the alert's node")
        };
        let dialog = node(&|node| node.role() == AccessibilityRole::AlertDialog);
        assert_eq!(dialog.label(), Some("Delete “a.txt”?"));
        assert_eq!(dialog.description(), Some("You cannot undo this action."));
        assert!(dialog.is_modal());
        let confirm = node(&|node| node.label() == Some("Delete"));
        assert_eq!(confirm.role(), AccessibilityRole::DefaultButton);
        assert_eq!(confirm.keyboard_shortcut(), Some("Enter"));
        let cancel = node(&|node| node.label() == Some("Keep"));
        assert_eq!(cancel.role(), AccessibilityRole::Button);
        assert_eq!(cancel.keyboard_shortcut(), Some("Escape"));
    }

    #[test]
    fn return_presses_no_button_of_an_alert_that_destroys_and_space_presses_its_cancel() {
        thread_local! {
            static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        }
        fn pressed(name: &'static str) {
            PRESSED.with_borrow_mut(|pressed| pressed.push(name));
        }
        fn opened(alert: fn(Alert) -> Alert) -> TestingRunner {
            let mut window = alert_window(move || {
                alert(
                    Alert::new("Delete this file?", "You can’t undo this.")
                        .confirm("Delete", |_| pressed("Delete"))
                        .cancel("Cancel", |_| pressed("Cancel")),
                )
            });
            window.poll_n(std::time::Duration::ZERO, 5);
            window
        }
        fn keyed(alert: fn(Alert) -> Alert, key: Key) -> Vec<&'static str> {
            opened(alert).press_key(key);
            PRESSED.take()
        }
        let enter = || Key::Named(NamedKey::Enter);
        let space = || Key::Character(" ".into());
        assert_eq!(keyed(|alert| alert, enter()), ["Delete"]);
        let shows_ring = |alert| {
            opened(alert).run_in(|| {
                let window = Platform::get().current_window();
                *window.navigation_mode.peek() == NavigationMode::Keyboard
            })
        };
        assert!(shows_ring(Alert::destructive) && !shows_ring(|alert| alert));
        let archive = |alert: Alert| {
            alert
                .destructive()
                .add_button("Archive", |_| pressed("Archive"))
        };
        for alert in [Alert::destructive, Alert::no_default_button, archive] {
            assert!(keyed(alert, enter()).is_empty());
            assert_eq!(keyed(alert, space()), ["Cancel"]);
            assert_eq!(keyed(alert, Key::Named(NamedKey::Escape)), ["Cancel"]);
        }
        let mut window = opened(|alert| alert.destructive().single_button());
        window.press_key(enter());
        window.press_key(space());
        assert!(PRESSED.take().is_empty());
        let mut window = opened(|alert| {
            let password = crate::controls::TextField::new(use_state(String::new), "Password");
            alert
                .destructive()
                .accessory_view(password.auto_focus(true))
        });
        window.press_key(space());
        assert!(PRESSED.take().is_empty());
    }

    #[test]
    fn escape_presses_a_sheets_cancel_unless_the_focused_field_takes_the_key() {
        thread_local! {
            static CANCELLED: Cell<u32> = const { Cell::new(0) };
            static RECORDING: Cell<bool> = const { Cell::new(true) };
        }
        fn sheet() -> impl IntoElement {
            rect()
                .child(
                    rect()
                        .a11y_focusable(true)
                        .a11y_auto_focus(true)
                        .on_key_down(|event: Event<KeyboardEventData>| {
                            if RECORDING.get() {
                                event.prevent_default();
                                event.stop_propagation();
                            }
                        }),
                )
                .child(SheetButtons::new(
                    "Cancel",
                    |_| CANCELLED.set(CANCELLED.get() + 1),
                    "OK",
                    |_| {},
                ))
        }
        let (mut window, _) = TestingRunner::new(sheet, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        window.press_key(Key::Named(NamedKey::Escape));
        assert_eq!(CANCELLED.get(), 0);
        RECORDING.set(false);
        window.press_key(Key::Named(NamedKey::Escape));
        assert_eq!(CANCELLED.get(), 1);
    }

    #[test]
    fn content_that_follows_its_sheet_stops_at_the_window() {
        // The palette's first version took its sheet's width less 32 while the sheet fitted it plus its padding.
        let mut sheet = 510.0;
        for _ in 0..200 {
            sheet = sheet_fit((sheet - 32.0 + 2.0 * PADDING, 400.0), WINDOW).0 as f32;
        }
        assert_eq!(sheet, WINDOW.0);
    }
}

#[cfg(all(test, feature = "testing"))]
mod sheet_window_tests {
    use torin::prelude::Size2D;

    use super::*;
    use crate::app::Application;
    use crate::testing::TestWindow;
    use crate::views::form::{Form, Row, Section};

    const WINDOW: (f32, f32) = (920.0, 600.0);

    #[test]
    fn a_form_in_a_sheet_window_leaves_the_buttons_under_it_on_screen() {
        thread_local! {
            static BUTTONS_END: Cell<f32> = const { Cell::new(0.0) };
        }
        fn sheet() -> impl IntoElement {
            let content = use_hook(|| {
                State::create_global(
                    rect()
                        .child(Form::new().section(Section::new().row(Row::new("Name"))))
                        .child(rect().height(Size::px(20.0)).on_sized(
                            |event: Event<SizedEventData>| BUTTONS_END.set(event.area.max_y()),
                        ))
                        .into_element(),
                )
            });
            sheet_window_root(
                content,
                &Theme::tengen(),
                &Rc::default(),
                &Rc::default(),
                None,
                PanelMaterial::Sheet,
            )
        }
        let app = Application::new("com.example.sheet").window("Sheet", sheet);
        TestWindow::new(app, Size2D::new(WINDOW.0, WINDOW.1));
        let end = BUTTONS_END.get();
        assert!(0.0 < end && end < WINDOW.1, "{end}");
    }
}
