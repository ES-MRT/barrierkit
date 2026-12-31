use freya_core::prelude::*;
use std::any::TypeId;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction};

use crate::buttons::MenuButton;
use crate::compact::{IconButton, WithoutSharedBackground};
use crate::controls::ToolGroup;
use crate::menu::MenuItem;
use crate::modifiers::ViewModifiers;
use crate::styles::{Theme, ToolGroupStyle, Visibility};

#[derive(PartialEq)]
struct Help(Element, Cow<'static, str>);

impl Component for Help {
    fn render(&self) -> impl IntoElement {
        rect().child(self.0.clone()).help(self.1.clone())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarItemPlacement {
    Automatic,
    Principal,
    Navigation,
    PrimaryAction,
    Status,
}

/// `NSToolbar.DisplayMode`: what each toolbar item shows; the user picks it from the bar's context menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ToolbarDisplayMode {
    IconAndLabel,
    #[default]
    IconOnly,
    LabelOnly,
}

/// SwiftUI's `ToolbarDefaultItemKind`: an item the bar adds by itself, which `Titlebar::toolbar_removing` takes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarDefaultItemKind {
    SidebarToggle,
}

#[derive(Clone, PartialEq)]
pub struct ToolbarItem {
    pub(crate) placement: ToolbarItemPlacement,
    pub(crate) view: Element,
    pub(crate) bare_button: bool,
    pub(crate) menu_form: Option<(Vec<MenuItem>, Callback<String, ()>)>,
    pub(crate) collapsed: Option<Element>,
    pub(crate) label: Option<Cow<'static, str>>,
    pub(crate) id: Option<&'static str>,
    pub(crate) shows_by_default: bool,
    pub(crate) group_style: Theme,
    pub(crate) squeeze: f32,
}

impl ToolbarItem {
    pub fn new<V: IntoElement + 'static>(placement: ToolbarItemPlacement, view: V) -> Self {
        Self {
            placement,
            view: view.into_element(),
            bare_button: [TypeId::of::<IconButton>(), TypeId::of::<MenuButton>()]
                .contains(&TypeId::of::<V>()),
            menu_form: None,
            collapsed: None,
            label: None,
            id: None,
            shows_by_default: true,
            group_style: Theme::tengen(),
            squeeze: 1.0,
        }
    }

    // Drawn at `squeeze` of its room as it merges into the toolbar search field; a lone item through the environment.
    pub(crate) fn squeezed(self, squeeze: f32) -> Self {
        if self.bare_button {
            return Self { squeeze, ..self };
        }
        let view = crate::environment::EnvironmentScope::new(
            crate::controls::ToolbarSqueeze(Some(squeeze)),
            self.view.clone(),
        )
        .into_element();
        self.with_view(view)
    }

    /// Restyles the `ToolGroup` glass this bare button shares with its neighbours, as `ToolGroup::style`; the group takes
    /// the first member's, so Finder's Share/Edit Tags/Action capsule keeps 113 pt.
    pub fn group_style(
        mut self,
        restyle: impl Fn(ToolGroupStyle) -> ToolGroupStyle + 'static,
    ) -> Self {
        self.group_style = self.group_style.style(restyle);
        self
    }

    /// SwiftUI's `ToolbarItem(id:)`: in a `Titlebar::toolbar_id` bar the user can move, remove and add the item back
    /// from the Customize Toolbar palette.
    pub fn id(mut self, id: &'static str) -> Self {
        self.id = Some(id);
        self
    }

    /// SwiftUI's `showsByDefault`: `false` leaves the item out of the default set, so it shows only once the user adds it.
    pub fn shows_by_default(mut self, shows: bool) -> Self {
        self.shows_by_default = shows;
        self
    }

    /// `NSToolbarItem.label`: the text under the item in `IconAndLabel` mode; without one the item shows its menu form's title.
    pub fn label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// `NSToolbarItemGroup`'s collapsed representation: the unified bar shows `view` instead while its title lacks room for the item's own view, as Finder's View control turns from segments into a pop-up.
    pub fn collapsed(mut self, view: impl IntoElement) -> Self {
        self.collapsed = Some(view.into_element());
        self
    }

    /// `NSToolbarItem.menuFormRepresentation`: when the unified bar runs out of room, items with one leave it right to left for its «»» menu, as these rows (one per control of a group); the chosen id goes to `on_activate`.
    pub fn menu_form(
        mut self,
        rows: Vec<MenuItem>,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.menu_form = Some((rows, on_activate.into()));
        self
    }

    /// `NSToolbarItem.toolTip`, SwiftUI's `.help`: the tooltip over the item's view and its collapsed form; call it after
    /// `collapsed`. The tooltip lives in a component of its own, so a bar that builds its items conditionally keeps its hooks.
    pub fn help(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        let text = text.into();
        self.view = Help(self.view, text.clone()).into_element();
        self.collapsed = self
            .collapsed
            .map(|view| Help(view, text.clone()).into_element());
        self
    }

    /// SwiftUI's `sharedBackgroundVisibility`: `Hidden` draws the item without glass and apart from its neighbors' group,
    /// as Quick Look's bar.
    pub fn shared_background_visibility(self, visibility: Visibility) -> Self {
        if visibility != Visibility::Hidden {
            return self;
        }
        let plain = |view| WithoutSharedBackground(view).into_element();
        Self {
            bare_button: false,
            collapsed: self.collapsed.clone().map(plain),
            ..self.clone().with_view(plain(self.view))
        }
    }

    pub(crate) fn with_view(self, view: Element) -> Self {
        Self { view, ..self }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct ToolbarSpacer {
    pub(crate) flexible: bool,
}

impl ToolbarSpacer {
    /// `NSToolbarItem.Identifier.space`, for `Titlebar::toolbar_allowed_items`.
    pub const SPACE: &'static str = "space";
    /// `NSToolbarItem.Identifier.flexibleSpace`, for `Titlebar::toolbar_allowed_items`.
    pub const FLEXIBLE_SPACE: &'static str = "flexible-space";

    pub fn flexible() -> Self {
        Self { flexible: true }
    }

    pub fn fixed() -> Self {
        Self { flexible: false }
    }
}

#[derive(Clone, PartialEq)]
pub enum ToolbarContent {
    Item(Box<ToolbarItem>),
    Spacer(ToolbarSpacer),
}

impl From<ToolbarItem> for ToolbarContent {
    fn from(item: ToolbarItem) -> Self {
        Self::Item(Box::new(item))
    }
}

impl From<ToolbarSpacer> for ToolbarContent {
    fn from(spacer: ToolbarSpacer) -> Self {
        Self::Spacer(spacer)
    }
}

#[derive(Default)]
pub(crate) struct Sections {
    pub navigation: Vec<Element>,
    pub center: Vec<Element>,
    pub trailing: Vec<Element>,
}

// Adjacent bare buttons and menus share one glass, as SwiftUI groups adjacent toolbar items; a spacer or another view ends the group.
#[derive(Default)]
struct Pieces {
    views: Vec<Element>,
    group: Vec<(Element, f32)>,
    style: Option<Theme>,
}

impl Pieces {
    fn push(&mut self, item: &ToolbarItem) {
        let view = item.view.clone();
        if item.bare_button {
            if self.style.is_none() && item.group_style != Theme::tengen() {
                self.style = Some(item.group_style.clone());
            }
            self.group.push((view, item.squeeze));
        } else {
            self.close();
            self.views.push(view);
        }
    }

    fn close(&mut self) {
        if !self.group.is_empty() {
            let (buttons, squeezes): (Vec<Element>, _) =
                std::mem::take(&mut self.group).into_iter().unzip();
            let group = ToolGroup::new().children(buttons).squeezes(squeezes);
            let group = match self.style.take() {
                Some(style) => group.themed(style),
                None => group,
            };
            self.views.push(group.into_element());
        }
    }

    fn finish(mut self) -> Vec<Element> {
        self.close();
        self.views.into_iter().map(held_from_bar).collect()
    }
}

// The bar moves its window from a press anywhere on it but its items, as AppKit's.
pub(crate) fn held_from_bar(item: Element) -> Element {
    // It takes its item's key: with none, an item that comes or goes mounts the ones after it again.
    let (Element::Component { key, .. } | Element::Element { key, .. }) = &item;
    let key = key.clone();
    let mut held = rect().on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation());
    *held.key_mut() = key;
    held.child(item).into_element()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    Navigation,
    Center,
    Trailing,
}

fn section(placement: ToolbarItemPlacement, automatic: Section) -> Section {
    match placement {
        ToolbarItemPlacement::Navigation => Section::Navigation,
        ToolbarItemPlacement::Principal | ToolbarItemPlacement::Status => Section::Center,
        ToolbarItemPlacement::PrimaryAction => Section::Trailing,
        ToolbarItemPlacement::Automatic => automatic,
    }
}

pub(crate) fn lay_out(content: &[ToolbarContent]) -> Sections {
    let flexible = |content: &ToolbarContent| matches!(content, ToolbarContent::Spacer(spacer) if spacer.flexible);
    let mut automatic = if content.iter().any(flexible) {
        Section::Navigation
    } else {
        Section::Trailing
    };
    let mut pieces: [Pieces; 3] = Default::default();
    let at = |section: Section| match section {
        Section::Navigation => 0,
        Section::Center => 1,
        Section::Trailing => 2,
    };
    for content in content {
        match content {
            ToolbarContent::Item(item) => pieces[at(section(item.placement, automatic))].push(item),
            ToolbarContent::Spacer(spacer) if spacer.flexible => {
                pieces[at(automatic)].close();
                automatic = Section::Trailing;
            }
            // A space only parts the glass, as Finder's default set in macOS 27 (docs/barrierkit/09-titlebars.md).
            ToolbarContent::Spacer(_) => pieces[at(automatic)].close(),
        }
    }
    let [navigation, center, trailing] = pieces.map(Pieces::finish);
    Sections {
        navigation,
        center,
        trailing,
    }
}

pub(crate) fn row(mut views: Vec<Element>, gap: f32) -> Option<Element> {
    match views.len() {
        0 => None,
        1 => views.pop(),
        _ => Some(
            rect()
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .spacing(gap)
                .children(views)
                .into_element(),
        ),
    }
}

#[cfg(all(test, feature = "testing"))]
mod help_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::{WindowControls, WindowOptions};
    use crate::titlebar::Titlebar;

    // As Fushi's Hide Toolbar: the bar's items come and go between renders, each with its tooltip.
    fn bar() -> impl IntoElement {
        let mut shown = use_state(|| false);
        use_side_effect(move || {
            let now = *shown.peek();
            shown.set(!now);
        });
        let bar = Titlebar::new().title("Fotos");
        if *shown.read() {
            bar.toolbar(
                ToolbarItem::new(
                    ToolbarItemPlacement::PrimaryAction,
                    IconButton::new(crate::symbol::Symbol::Folder, "New Folder"),
                )
                .help("Create a new folder in the current location"),
            )
        } else {
            bar
        }
    }

    #[test]
    fn items_with_tooltips_can_come_and_go_between_renders() {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..6 {
            window.sync_and_update();
        }
    }

    #[test]
    fn a_press_on_an_item_is_not_a_press_on_the_bar() {
        thread_local!(static HEARD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        fn bar() -> impl IntoElement {
            rect().on_mouse_down(|_| HEARD.set(HEARD.get() + 1)).child(
                Titlebar::new()
                    .toolbar_style(crate::titlebar::WindowToolbarStyle::UnifiedCompact)
                    .toolbar(ToolbarItem::new(
                        ToolbarItemPlacement::PrimaryAction,
                        IconButton::new(crate::symbol::Symbol::Folder, "New Folder"),
                    )),
            )
        }
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        let item = window
            .find(|node, element| {
                (element.accessibility().builder.label() == Some("New Folder"))
                    .then(|| node.layout().area.center())
            })
            .expect("the item");
        window.click_cursor((f64::from(item.x), f64::from(item.y)));
        window.sync_and_update();
        assert_eq!(HEARD.get(), 0);
        window.click_cursor((300.0, f64::from(item.y)));
        window.sync_and_update();
        assert_eq!(HEARD.get(), 1);
    }
}
