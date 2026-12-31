use ctdesign::{ControlSize, HAIRLINE, SYMBOL, TAB_BAR, TAB_VIEW, TOOLBAR_TABS};
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction, Gaps, Position, Size};

use crate::animation::use_animated;
use crate::choices::{Choice, take_focus_when};
use crate::controls::SegmentedControl;
use crate::controls::shadowed;
use crate::elements::{Overrides, forward_overrides};
use crate::fonts::measure_face;
use crate::interaction::{control_state, use_interaction};
use crate::menu::measure_text;
use crate::platform::backdrop::{Declared, GlassLook};
use crate::platform::{DecorationResponse, WindowControls};
use crate::style::text_style;
use crate::styles::Painted;
use crate::styles::{
    ControlState, LayoutDirection, Paints, SegmentedControlStyle, ShapeStyle, TabType,
    TabViewStyle, Theme, resolve,
};
use crate::symbol::{ImageScale, Symbol, SymbolWeight, SystemLook, control_symbol, symbol};
use crate::tab_bar::{divider, glass_track, pill, title_look};
use crate::theme::color;
use crate::titlebar::{Titlebar, WindowToolbarStyle, preference_height};
use crate::toolbar::{ToolbarItem, ToolbarItemPlacement};

#[derive(PartialEq)]
pub struct TabView {
    label: Cow<'static, str>,
    tabs: Vec<(Symbol, Cow<'static, str>, Element)>,
    selection: Option<State<usize>>,
    style: Theme,
    overrides: Overrides,
}

fn tab_height(style: &TabViewStyle) -> f32 {
    style.tab_padding.0
        + style.icon_size
        + style.icon_spacing
        + style.font.line_height as f32
        + style.tab_padding.1
}

impl TabView {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            tabs: Vec::new(),
            selection: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(TabViewStyle) -> TabViewStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style| style.sized(size))
    }

    pub fn tab(
        mut self,
        icon: Symbol,
        title: impl Into<Cow<'static, str>>,
        content: impl IntoElement,
    ) -> Self {
        self.tabs.push((icon, title.into(), content.into_element()));
        self
    }

    pub fn selection(mut self, selection: State<usize>) -> Self {
        self.selection = Some(selection);
        self
    }
}

forward_overrides!(TabView);

impl Component for TabView {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TabViewStyle = resolve(&self.style);
        let own = use_state(|| 0);
        let selection = self.selection.unwrap_or(own);
        let choice = Choice(selection.into());
        let current = (0..self.tabs.len()).find(|&i| choice.is(i)).unwrap_or(0);
        let page = self.tabs.get(current).map(|tab| tab.2.clone());
        let root = match style.tab_type {
            TabType::Automatic => self.automatic(&choice, page),
            TabType::Toolbar => self.toolbar(&style, &choice, current, page),
            TabType::TabBar => self.tab_bar(&style, selection, page),
            tab_type => self.boxed(&style, &choice, current, page, tab_type),
        };
        self.overrides.apply(root)
    }
}

impl TabView {
    fn automatic(&self, choice: &Choice, page: Option<Element>) -> Rect {
        let tabs = self.tabs.iter().fold(
            SegmentedControl::new(self.label.clone(), choice.0.clone()).style(|style| {
                SegmentedControlStyle {
                    equal_segments: true,
                    segment_padding_x: TAB_VIEW.bar_segment_padding_x,
                    ..style
                }
            }),
            |tabs, (_, title, _)| tabs.segment(title.clone()),
        );
        rect()
            .expanded()
            .direction(Direction::Vertical)
            .child(
                Titlebar::new()
                    .shows_title(false)
                    .toolbar(ToolbarItem::new(ToolbarItemPlacement::Principal, tabs)),
            )
            .maybe_child(page)
    }

    fn tab_bar(
        &self,
        style: &TabViewStyle,
        selection: State<usize>,
        page: Option<Element>,
    ) -> Rect {
        let tabs = self.tabs.iter();
        rect()
            .expanded()
            .direction(Direction::Vertical)
            .spacing(style.page_gap)
            .child(PageTabs {
                label: self.label.clone(),
                tabs: tabs
                    .map(|(icon, title, _)| (*icon, title.clone()))
                    .collect(),
                selection,
            })
            .maybe_child(page)
    }

    fn toolbar(
        &self,
        style: &TabViewStyle,
        choice: &Choice,
        current: usize,
        page: Option<Element>,
    ) -> Rect {
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, (icon, title, _))| {
                ToolbarTab {
                    icon: *icon,
                    title: title.clone(),
                    active: index == current,
                    on_select: choice.select(index),
                    style: self.style.clone(),
                }
                .into_element()
            });

        let strip = rect()
            .a11y_role(AccessibilityRole::TabList)
            .a11y_alt(&*self.label)
            .direction(Direction::Horizontal)
            .padding(Gaps::new_all(style.padding))
            .spacing(style.spacing)
            .children(tabs);
        let system_bar = crate::platform::NATIVE_LIGHTS
            && try_consume_root_context::<WindowControls>().is_some_and(|controls| {
                controls.status.peek().decoration == DecorationResponse::Server
            });
        // NSTabViewController's `.toolbar` tabs are the window's `.preference` toolbar. It lies over the page, out of the
        // size a fitted window takes, so the window follows each page's width (torin sizes a filling child to the window).
        let bar_height = if system_bar { 0.0 } else { preference_height() };
        rect()
            .maybe_child(page.map(|page| {
                rect()
                    .padding(Gaps::new(bar_height, 0.0, 0.0, 0.0))
                    .child(page)
            }))
            .child(
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::percent(100.0))
                    .child(
                        Titlebar::new()
                            .toolbar_style(WindowToolbarStyle::Preference)
                            .toolbar(ToolbarItem::new(ToolbarItemPlacement::Principal, strip)),
                    ),
            )
    }

    fn boxed(
        &self,
        style: &TabViewStyle,
        choice: &Choice,
        current: usize,
        page: Option<Element>,
        tab_type: TabType,
    ) -> Rect {
        let paints = Paints::current(ControlState::default());
        let [far, near, side] = [
            TAB_VIEW.box_inset_far,
            TAB_VIEW.box_inset_near,
            TAB_VIEW.box_inset_x,
        ];
        let page_in = TAB_VIEW.page_inset;
        let half = style.strip_height / 2.0;
        let past = style.strip_inset + style.strip_height + style.page_gap;
        let (frame, content) = match tab_type {
            TabType::Top => (
                Gaps::new(
                    style.strip_inset + half + style.box_offset[0],
                    side,
                    far,
                    side,
                ),
                Gaps::new(past, side + page_in, far + page_in, side + page_in),
            ),
            TabType::Bottom => (
                Gaps::new(
                    near,
                    side,
                    style.strip_inset + half + style.box_offset[1],
                    side,
                ),
                Gaps::new(
                    near + page_in,
                    side + page_in,
                    past - style.bottom_page_offset,
                    side + page_in,
                ),
            ),
            TabType::NoTabsBezelBorder => {
                let [left, top, right, bottom] = TAB_VIEW.bezel_inset;
                let [page_left, page_top, page_right, page_bottom] = TAB_VIEW.bezel_page_inset;
                (
                    Gaps::new(top, right, bottom, left),
                    Gaps::new(page_top, page_right, page_bottom, page_left),
                )
            }
            TabType::NoTabsLineBorder => (Gaps::new_all(0.0), Gaps::new_all(HAIRLINE)),
            TabType::Automatic | TabType::Toolbar | TabType::TabBar | TabType::NoTabsNoBorder => {
                (Gaps::new_all(0.0), Gaps::new_all(0.0))
            }
        };
        let (background, border, radius) = match tab_type {
            TabType::NoTabsLineBorder => {
                (None, style.line_border.as_ref(), CornerRadius::new_all(0.0))
            }
            TabType::NoTabsNoBorder => (None, None, CornerRadius::new_all(0.0)),
            _ => (
                Some(&style.box_background),
                style.box_border.as_ref(),
                style
                    .box_shape
                    .corner_radius(0.0, 0.0, LayoutDirection::LeftToRight),
            ),
        };
        let draws_box = tab_type != TabType::NoTabsNoBorder;
        let widths: Vec<f32> = self
            .tabs
            .iter()
            .map(|(_, title, _)| strip_tab_width(title, style))
            .collect();
        let pill = widths.get(current).map(|width| {
            StripPill {
                x: style.tab_inset.0 + widths[..current].iter().sum::<f32>(),
                width: width - 2.0 * style.tab_inset.0,
                style: self.style.clone(),
            }
            .into_element()
        });
        let tabs = self.tabs.iter().enumerate().map(|(index, (_, title, _))| {
            StripTab {
                title: title.clone(),
                active: index == current,
                on_select: choice.select(index),
                style: self.style.clone(),
            }
            .into_element()
        });
        let has_strip = matches!(tab_type, TabType::Top | TabType::Bottom);
        let strip_radius = style.shape.corner_radius(
            style.strip_height,
            style.strip_height,
            LayoutDirection::LeftToRight,
        );
        let strip = rect()
            .a11y_role(AccessibilityRole::TabList)
            .a11y_alt(&*self.label)
            .direction(Direction::Horizontal)
            .corner_radius(strip_radius)
            .painted(&paints, &style.background)
            .maybe_child(pill)
            .children(tabs);
        let edge = if tab_type == TabType::Top {
            Position::new_absolute().top(style.strip_inset).left(0.0)
        } else {
            Position::new_absolute().bottom(style.strip_inset).left(0.0)
        };
        let strip = rect()
            .position(edge)
            .layer(2)
            .width(Size::percent(100.0))
            .direction(Direction::Horizontal)
            .main_align(Alignment::Center)
            .child(strip);
        let fill = |padding: Gaps, child: Rect| {
            rect()
                .position(Position::new_absolute().left(0.0).top(0.0))
                .width(Size::percent(100.0))
                .height(Size::percent(100.0))
                .padding(padding)
                .child(child)
        };
        rect()
            .expanded()
            .maybe_child(draws_box.then(|| {
                fill(
                    frame,
                    rect()
                        .expanded()
                        .corner_radius(radius)
                        .map(background, |el, background| el.painted(&paints, background))
                        .bordered(&paints, border),
                )
            }))
            .child(fill(content, rect().expanded().maybe_child(page)))
            .maybe_child(has_strip.then_some(strip))
    }
}

// The window tab bar's glass track with a page's tabs: the arrow keys turn them, as a segmented control's.
#[derive(PartialEq)]
struct PageTabs {
    label: Cow<'static, str>,
    tabs: Vec<(Symbol, Cow<'static, str>)>,
    selection: State<usize>,
}

impl Component for PageTabs {
    fn render(&self) -> impl IntoElement {
        let mut width = use_state(|| 0.0f32);
        let keyed = use_state(|| false);
        let choice = Choice(self.selection.into());
        let tabs = self.tabs.iter().enumerate().map(|(index, (icon, title))| {
            PageTab {
                icon: *icon,
                title: title.clone(),
                active: choice.is(index),
                divider: index > 0 && !choice.is(index) && !choice.is(index - 1),
                take_focus: choice.is(index) && *keyed.read(),
                on_select: choice.select(index),
            }
            .into_element()
        });
        let track = glass_track(*width.read(), tabs.collect())
            .width(Size::fill())
            .a11y_role(AccessibilityRole::TabList)
            .a11y_alt(&*self.label)
            .on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.area.width())
            });
        choice.arrow_keys(track, self.tabs.len(), keyed)
    }
}

#[derive(PartialEq)]
struct PageTab {
    icon: Symbol,
    title: Cow<'static, str>,
    active: bool,
    divider: bool,
    take_focus: bool,
    on_select: Callback<(), ()>,
}

impl Component for PageTab {
    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        take_focus_when(interaction, self.take_focus);
        let (active, on_select) = (self.active, self.on_select.clone());
        let (font, ink) = title_look(active);
        let ink = Paints::current(state).color(&ShapeStyle::Role(ink));
        let icon = SystemLook {
            points: TAB_BAR.plus_glyph,
            weight: SymbolWeight::Regular,
            scale: ImageScale::Medium,
        };
        let stroke = SYMBOL.stroke * icon.points / SYMBOL.grid;
        let tab = interaction
            .attach(pill(Size::flex(1.0), active, state.hovered), true)
            .a11y_role(AccessibilityRole::Tab)
            .a11y_alt(&*self.title)
            .a11y_builder(move |node| node.set_selected(active))
            .direction(Direction::Horizontal)
            .spacing(TAB_BAR.gap)
            .on_press(move |_| on_select.call(()))
            .maybe_child(self.divider.then(divider))
            .child(control_symbol(self.icon, icon.points, stroke, ink, icon))
            .child(
                label()
                    .text(self.title.clone())
                    .with(|el| text_style(el, font))
                    .max_lines(1)
                    .color(color(ink)),
            );
        interaction.focus_ring(tab, TAB_BAR.tab_height / 2.0)
    }
}

#[derive(PartialEq)]
struct ToolbarTab {
    icon: Symbol,
    title: Cow<'static, str>,
    active: bool,
    on_select: Callback<(), ()>,
    style: Theme,
}

impl Component for ToolbarTab {
    fn render(&self) -> impl IntoElement {
        let style: TabViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let active = self.active;
        let on_select = self.on_select.clone();
        // The chosen tab stands on AppKit's toolbar glass, or the compositor's (limitless on Linux), as Finder's.
        let glass = active && crate::glass::native_glass();
        let (background, ink) = if active {
            (&style.selected_tab_background, &style.selected_label)
        } else {
            (&style.tab_background, &style.label)
        };
        let ink = paints.color(ink.resolve(state));
        let height = tab_height(&style);
        let width = (measure_face(&self.title, style.font) + 2.0 * style.tab_padding_x)
            .ceil()
            .max(style.tab_min_width);
        let radius = style
            .tab_shape
            .corner_radius(height, height, LayoutDirection::LeftToRight);

        let tab = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Tab)
            .a11y_alt(&*self.title)
            .a11y_builder(move |node| node.set_selected(active))
            .width(Size::px(width))
            .padding(Gaps::new(
                style.tab_padding.0,
                style.tab_padding_x,
                style.tab_padding.1,
                style.tab_padding_x,
            ))
            .direction(Direction::Vertical)
            .cross_align(Alignment::Center)
            .spacing(style.icon_spacing)
            .corner_radius(radius)
            .map((!glass).then_some(background), |tab, background| {
                tab.painted(&paints, background)
            })
            .on_press(move |_| on_select.call(()))
            .child(symbol(self.icon, style.icon_size, ink))
            .child(
                label()
                    .text(self.title.clone())
                    .with(|el| text_style(el, style.font))
                    .max_lines(1)
                    .color(color(ink)),
            );
        rect()
            .maybe_child(glass.then(|| {
                Declared::glass(
                    TOOLBAR_TABS.tab_radius,
                    (width, TOOLBAR_TABS.tab_glass_height),
                    (0.0, 0.0),
                    GlassLook::default(),
                )
            }))
            .child(interaction.focus_ring(tab, radius.top_left()))
    }
}

fn strip_tab_width(title: &str, style: &TabViewStyle) -> f32 {
    measure_text(title, style.font.size as f32) + 2.0 * style.tab_padding_x
}

#[derive(PartialEq)]
struct StripPill {
    x: f32,
    width: f32,
    style: Theme,
}

impl Component for StripPill {
    fn render(&self) -> impl IntoElement {
        let style: TabViewStyle = resolve(&self.style);
        let x = use_animated(self.x, style.animation);
        let width = use_animated(self.width, style.animation);
        let paints = Paints::current(ControlState::default());
        let height = style.strip_height - 2.0 * style.tab_inset.1;
        let radius = style
            .tab_shape
            .corner_radius(height, height, LayoutDirection::LeftToRight);
        shadowed(
            rect()
                .position(Position::new_absolute().left(x).top(style.tab_inset.1))
                .width(Size::px(width))
                .height(Size::px(height))
                .corner_radius(radius)
                .painted(&paints, &style.selected_tab_background),
            &style.tab_shadows,
        )
    }
}

#[derive(PartialEq)]
struct StripTab {
    title: Cow<'static, str>,
    active: bool,
    on_select: Callback<(), ()>,
    style: Theme,
}

impl Component for StripTab {
    fn render(&self) -> impl IntoElement {
        let style: TabViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let active = self.active;
        let on_select = self.on_select.clone();
        let (background, ink) = if active {
            (&style.tab_background, &style.selected_label)
        } else {
            (&style.tab_background, &style.label)
        };
        let ink = paints.color(ink.resolve(state));
        let along = strip_tab_width(&self.title, &style);
        let across = style.strip_height;
        let (inset_x, inset_y) = style.tab_inset;
        let pill_height = across - 2.0 * inset_y;
        let radius =
            style
                .tab_shape
                .corner_radius(pill_height, pill_height, LayoutDirection::LeftToRight);
        let pill = rect()
            .expanded()
            .corner_radius(radius)
            .center()
            .painted(&paints, background)
            .child(
                label()
                    .text(self.title.clone())
                    .with(|el| text_style(el, style.font))
                    .max_lines(1)
                    .color(color(ink)),
            );
        let face = rect()
            .width(Size::px(along))
            .height(Size::px(across))
            .padding(Gaps::new(inset_y, inset_x, inset_y, inset_x))
            .child(pill);
        let cell = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Tab)
            .a11y_alt(&*self.title)
            .a11y_builder(move |node| node.set_selected(active))
            .on_press(move |_| on_select.call(()));
        let cell = cell
            .width(Size::px(along))
            .height(Size::px(across))
            .child(face);
        interaction.focus_ring(cell, radius.top_left())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_testing::TestingRunner;
    use torin::prelude::{Area, Size2D};

    use super::*;
    use crate::prelude::*;

    thread_local! {
        static CASE: Cell<(TabType, ControlSize)> = const { Cell::new((TabType::Top, ControlSize::Regular)) };
        static PAGE: Cell<Area> = Cell::new(Area::default());
    }

    fn window() -> impl IntoElement {
        let (tab_type, size) = CASE.get();
        let page = rect()
            .expanded()
            .on_sized(|event: Event<SizedEventData>| PAGE.set(event.area));
        TabView::new("Tabs")
            .tab(Symbol::Gear, "General", page)
            .style(move |style| TabViewStyle { tab_type, ..style })
            .size(size)
    }

    #[test]
    fn the_box_and_the_page_sit_where_ns_tab_view_puts_them_at_each_size() {
        use ControlSize::{Mini, Regular, Small};
        use TabType::{Bottom, Top};
        // In 320 x 150: the box's top and bottom, then the page's (macOS 27.3).
        for (tab_type, size, boxed, page) in [
            (Top, Regular, (16.0, 140.0), (33.0, 137.0)),
            (Top, Small, (12.0, 140.0), (25.0, 137.0)),
            (Top, Mini, (10.0, 140.0), (19.0, 137.0)),
            (Bottom, Regular, (4.0, 133.0), (7.0, 119.0)),
            (Bottom, Small, (4.0, 136.0), (7.0, 125.0)),
            (Bottom, Mini, (4.0, 141.0), (7.0, 131.0)),
        ] {
            CASE.set((tab_type, size));
            let (mut runner, _) =
                TestingRunner::new(window, Size2D::new(320.0, 150.0), |_| {}, 1.0);
            runner.sync_and_update();
            let case = format!("{tab_type:?} {size:?}");
            assert_eq!((PAGE.get().min_y(), PAGE.get().max_y()), page, "{case}");
            let found = runner.find(|node, _| {
                let area = node.layout().area;
                ((area.min_y(), area.max_y()) == boxed && area.min_x() == TAB_VIEW.box_inset_x)
                    .then_some(())
            });
            assert!(found.is_some(), "{case}");
        }
    }
}
