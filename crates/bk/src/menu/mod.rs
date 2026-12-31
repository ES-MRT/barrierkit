mod item;
mod model;
mod nav;
pub mod search;
mod shortcut;
mod submenu;
mod text;

pub(crate) use item::*;
pub use model::*;
use nav::*;
pub(crate) use shortcut::{KeyLabels, shortcut_keys};
pub use shortcut::{format_shortcut, shortcut_matches};
use submenu::*;
pub use text::*;

pub use crate::fonts::{measure_text, measure_text_weight, measure_wrapped};

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use freya_engine::prelude::{FontMgr, svg};
use ragnarok::CursorPoint;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

const SUBMENU_INTENT_DELAY: Duration = Duration::from_millis(ctdesign::MENU_SUBMENU_INTENT_MS);
const TYPE_SELECT_PAUSE: Duration =
    Duration::from_millis(ctdesign::COLLECTION.type_select_ms as u64);
const SCROLL_TICK: Duration = Duration::from_millis(ctdesign::MENU_SCROLL_TICK_MS);
const CHOICE_BLINK_OFF: Duration =
    Duration::from_millis(ctdesign::GLASS_MENU_CHOICE_BLINK_DELAY_MS as u64);
const CHOICE_BLINK_ON: Duration = Duration::from_millis(
    (ctdesign::GLASS_MENU_CHOICE_BLINK_DELAY_MS + ctdesign::GLASS_MENU_CHOICE_BLINK_MS) as u64,
);
const CHOICE_CLOSE: Duration = Duration::from_millis(
    (ctdesign::GLASS_MENU_CHOICE_BLINK_DELAY_MS
        + ctdesign::GLASS_MENU_CHOICE_BLINK_MS
        + ctdesign::GLASS_MENU_CHOICE_CLOSE_DELAY_MS) as u64,
);

use crate::ProbeExt;
use crate::platform::{
    PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupHandle, PopupId, PopupSpec, Popups,
    Timers, inserts_text, modifier_flags,
};
use crate::styles::{MenuStyle, Theme, resolve_from};
use crate::symbol::{Symbol, stroked_symbol, symbol};
use crate::theme;
use crate::theme::menu_palette;
use ctdesign::{MenuPalette, Rgba, SANS_FAMILIES};

#[derive(Clone)]
struct PaletteSource {
    popover: bool,
    style: Theme,
}

impl PaletteSource {
    fn live() -> Self {
        Self {
            popover: false,
            style: Theme::tengen(),
        }
    }

    fn current(&self) -> MenuPalette {
        resolve_from(self.with_resolved(&crate::theme::resolved()), &self.style)
    }

    fn with_resolved(&self, resolved: &ctappearance::Resolved) -> MenuPalette {
        let palette = menu_palette(resolved);
        if self.popover {
            crate::theme::apply_popover_metrics(palette)
        } else {
            palette
        }
    }

    fn inherit(&self, mut view: MenuView) -> MenuView {
        view.palette_source = self.clone();
        view
    }
}

/// `NSMenuDelegate` of a menu-bar menu, whose items change while it is open.
#[derive(Clone)]
pub struct MenuDelegate {
    /// `menuNeedsUpdate(_:)`: read on every draw, so the open menu and its submenus follow it.
    pub items: Rc<dyn Fn() -> Vec<MenuItem>>,
    /// `menuWillOpen(_:)`, with the id of the submenu about to open.
    pub will_open: Rc<dyn Fn(&str)>,
    /// Left (-1) or Right (1) past the menu's edge, to open the next title of the bar.
    pub step: Rc<dyn Fn(i8)>,
    /// The text of the menu's `MenuItem::search` field.
    pub query: State<String>,
}

fn submenu_items(items: Vec<MenuItem>, id: &str) -> Option<Vec<MenuItem>> {
    items.into_iter().find_map(|item| match item {
        MenuItem::Submenu {
            id: Some(item_id),
            items,
            ..
        } if item_id == id => Some(items),
        MenuItem::Submenu { items, .. } => submenu_items(items, id),
        _ => None,
    })
}

#[derive(Clone)]
pub struct MenuView {
    items: Rc<Vec<MenuItem>>,
    delegate: Option<MenuDelegate>,
    submenu: Option<String>,
    on_activate: Rc<dyn Fn(String)>,
    on_dismiss_all: Rc<dyn Fn()>,
    palette_source: PaletteSource,
    popup_spec: Option<PopupSpec>,
    probe: Option<&'static str>,
    reveal: Option<usize>,
    lights_first: bool,
}

impl MenuView {
    pub fn new(
        items: Vec<MenuItem>,
        on_activate: impl Fn(String) + 'static,
        on_dismiss_all: impl Fn() + 'static,
    ) -> Self {
        Self {
            items: Rc::new(items),
            delegate: None,
            submenu: None,
            on_activate: Rc::new(on_activate),
            on_dismiss_all: Rc::new(on_dismiss_all),
            palette_source: PaletteSource::live(),
            popup_spec: None,
            probe: None,
            reveal: None,
            lights_first: false,
        }
    }

    /// The row a menu taller than its popup shows when it opens: a pop-up button's chosen one.
    pub(crate) fn reveal(mut self, row: Option<usize>) -> Self {
        self.reveal = row;
        self
    }

    pub fn style(mut self, restyle: impl Fn(MenuStyle) -> MenuStyle + 'static) -> Self {
        self.palette_source.style = self.palette_source.style.style(restyle);
        self
    }

    pub fn with_popover_metrics(mut self) -> Self {
        self.palette_source.popover = true;
        self
    }

    pub fn with_popup_spec(mut self, spec: PopupSpec) -> Self {
        self.popup_spec = Some(spec);
        self
    }

    pub fn with_delegate(mut self, delegate: MenuDelegate) -> Self {
        self.delegate = Some(delegate);
        self
    }

    fn current_items(&self) -> Rc<Vec<MenuItem>> {
        let Some(delegate) = &self.delegate else {
            return self.items.clone();
        };
        let root = (delegate.items)();
        match &self.submenu {
            None => Rc::new(root),
            Some(id) => submenu_items(root, id).map_or_else(|| self.items.clone(), Rc::new),
        }
    }

    pub fn preferred_size(items: &[MenuItem], m: MenuPalette) -> (f32, f32) {
        let items = &with_empty_hint(items);
        let inset = m.padding;
        // An alternate takes its primary's row, so the menu is as tall as the rows it shows and as wide as all of them.
        let content_height: f32 = with_alternates(items, false)
            .iter()
            .map(|item| item.height(m))
            .sum();
        let min_width = m.min_width.max(1.0);
        let max_width = m.max_width.max(min_width);
        let max_content_width = (max_width - inset * 2.0).max(0.0);
        let min_content_width = (min_width - inset * 2.0).clamp(0.0, max_content_width);
        let palette_width = match items
            .iter()
            .any(|item| matches!(item, MenuItem::Palette { .. }))
        {
            true => ctdesign::MENU_POPOVER.palette_width - inset * 2.0,
            false => 0.0,
        };
        let mut content_width = min_content_width.max(palette_width.min(max_content_width));
        let text_inset = row_text_inset(items, m);
        let icon_column = icon_column(items, m);
        let (mut widest_title, mut widest_trailing) = (0.0_f32, 0.0_f32);

        for item in items.iter() {
            if let MenuItem::Header {
                label,
                icon,
                detail,
            } = item
                && (icon.is_some() || detail.is_some())
            {
                let title = measure_text_weight(label, m.font_size, m.header_weight.into());
                let detail = detail
                    .as_deref()
                    .map_or(0.0, |detail| measure_text(detail, m.header_font_size));
                let picture = icon
                    .as_ref()
                    .map_or(0.0, |_| m.summary_icon + m.chevron_gap);
                content_width =
                    content_width.max(2.0 * m.item_padding_x + picture + title.max(detail));
                continue;
            }
            let Some(label) = item.label() else {
                continue;
            };
            let fixed = text_inset
                + icon_width(item, icon_column)
                + m.item_padding_x
                + trailing_width(item, m);
            let max_label_w = (max_content_width - fixed).max(0.0);
            let label = truncate_middle(label, max_label_w, |text| measure_text(text, m.font_size));
            let label_w = measure_text(&label, m.font_size);
            widest_title = widest_title.max(icon_width(item, icon_column) + label_w);
            widest_trailing = widest_trailing.max(trailing_width(item, m));
        }
        // AppKit gives the titles and the shortcuts or submenu arrows a column each, as wide as their widest cell.
        content_width =
            content_width.max(text_inset + widest_title + m.item_padding_x + widest_trailing);

        let width =
            (content_width.min(max_content_width) + inset * 2.0).clamp(min_width, max_width);
        let height = content_height + inset * 2.0;
        (width.ceil(), height.ceil())
    }
}

impl ProbeExt for MenuView {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

impl App for MenuView {
    fn render(&self) -> impl IntoElement {
        let mut alt_held = use_state(|| modifier_flags().contains(Modifiers::ALT));
        let latest = self.current_items();
        let items = Rc::new(with_alternates(&latest, *alt_held.read()));
        let on_activate = self.on_activate.clone();
        let delegate = self.delegate.clone();
        let on_dismiss_all = self.on_dismiss_all.clone();
        let palette_source = self.palette_source.clone();
        let m = palette_source.current();
        let root_size = *Platform::get().current_window().root_size.read();
        let size = (root_size.width.max(1.0), root_size.height.max(1.0));
        let margin = try_consume_root_context::<crate::platform::PopupFrame>()
            .map_or(0.0, |frame| frame.margin() as f32);
        let popup: Option<PopupHandle> = try_consume_root_context();
        let popups: Option<Popups> = try_consume_root_context();
        let opens_left = popup.as_ref().is_some_and(PopupHandle::opens_left);
        let popup_spec = self.popup_spec.clone();
        let delegated_root = self.delegate.is_some() && self.submenu.is_none();
        let is_child = popup_spec.is_some() && !delegated_root;
        // A menu the pointer opens lights no row until the pointer moves, as AppKit's; the arrow keys start at the first.
        let mut focused = use_state(|| match self.lights_first {
            true => first_selectable(&items),
            false => None,
        });
        let menu_id = use_a11y();
        let search_id = use_a11y();
        let row_ids = use_hook(|| Rc::new(RefCell::new(Vec::new())));
        let type_select = use_hook(|| Rc::new(RefCell::new(TypeSelect::default())));
        let mut palette_cursor = use_state(|| 0usize);
        let open_child_id = use_hook(|| Rc::new(Cell::new(None)));
        let open_child_index = use_state(|| None::<usize>);
        let hover_state = use_hook(|| Rc::new(RefCell::new(HoverState::default())));
        let timers: Option<Timers> = try_consume_root_context();
        let visible = match with_empty_hint(&items) {
            Cow::Borrowed(_) => items.clone(),
            Cow::Owned(hint) => Rc::new(hint),
        };

        let last_size = use_hook(|| {
            Rc::new(Cell::new(
                popup_spec.as_ref().map(|spec| spec.size).unwrap_or((0, 0)),
            ))
        });
        let wanted = MenuView::preferred_size(&latest, m);
        let wanted = (wanted.0 as u32, wanted.1 as u32);
        if wanted != last_size.get() {
            last_size.set(wanted);
            if let (Some(popup), Some(spec)) = (&popup, &popup_spec) {
                popup.reposition(PopupSpec {
                    size: wanted,
                    ..spec.clone()
                });
            }
        }

        let focused_index = *focused.read();
        if let Some(index) = focused_index
            && !items.get(index).is_some_and(MenuItem::selectable)
        {
            let next = first_selectable(&items);
            if next != focused_index {
                focused.set(next);
            }
        }
        let choose: Rc<dyn Fn(usize, String)> = {
            let (on_activate, on_dismiss_all, timers) =
                (on_activate.clone(), on_dismiss_all.clone(), timers.clone());
            Rc::new(move |index: usize, id: String| {
                on_activate(id);
                let Some(timers) = timers.clone() else {
                    Popups::chosen(|| on_dismiss_all());
                    return;
                };
                Popups::blink_until(Instant::now() + CHOICE_CLOSE);
                timers.after(CHOICE_BLINK_OFF, move || {
                    let mut focused = focused;
                    if let Some(mut lit) = focused.try_write() {
                        *lit = None;
                    }
                });
                let on_dismiss_all = on_dismiss_all.clone();
                timers.after(CHOICE_BLINK_ON, move || {
                    let mut focused = focused;
                    if let Some(mut lit) = focused.try_write() {
                        *lit = Some(index);
                    }
                });
                timers.after(CHOICE_CLOSE, move || Popups::chosen(|| on_dismiss_all()));
            })
        };
        let submenus = SubmenuCtx {
            popup: popup.clone(),
            popups,
            m,
            size,
            margin,
            palette_source,
            on_activate: on_activate.clone(),
            on_dismiss_all: on_dismiss_all.clone(),
            choose: choose.clone(),
            open_child_id: open_child_id.clone(),
            open_child_index,
            opens_left,
            delegate: delegate.clone(),
        };
        let show_mnemonic = *alt_held.read();

        let inset = m.padding;
        let content_height: f32 = visible.iter().map(|item| item.height(m)).sum();
        let available = (size.1 - inset * 2.0).max(0.0);
        let overflow = content_height > available + m.item_height / 2.0;
        let arrow_height = m.header_height;
        let viewport = if overflow {
            (available - 2.0 * arrow_height).max(m.item_height)
        } else {
            available
        };
        let max_scroll = (content_height - viewport).max(0.0);
        let mut scroll = use_state(|| 0.0f32);
        let mut scroll_now = if overflow {
            scroll.read().clamp(0.0, max_scroll)
        } else {
            0.0
        };
        let last_focus = use_hook(|| Rc::new(Cell::new(None::<usize>)));
        let reveal = use_hook(|| Rc::new(Cell::new(self.reveal)));
        let lit = last_focus.get() != focused_index;
        if overflow && (lit || reveal.get().is_some()) {
            last_focus.set(focused_index);
            if let Some(index) = focused_index.filter(|_| lit).or(reveal.take())
                && let Some(item) = visible.get(index)
            {
                let top = item_top(index, &visible, m);
                let bottom = top + item.height(m);
                let wanted = if top < scroll_now {
                    top
                } else if bottom > scroll_now + viewport {
                    bottom - viewport
                } else {
                    scroll_now
                };
                if wanted != scroll_now {
                    scroll_now = wanted;
                    scroll.set(wanted);
                }
            }
        }
        let shift = if overflow {
            scroll_now - arrow_height
        } else {
            0.0
        };
        if let Some(popup) = &popup {
            popup.set_scroll_shift(shift);
        }
        let auto_scroll = use_hook(|| Rc::new(Cell::new(0u32)));

        let highlight: Rc<dyn Fn(usize) -> bool> = {
            let focused = Cell::new(focused);
            let hover_state = hover_state.clone();
            let submenus = submenus.clone();
            Rc::new(move |index: usize| {
                hover_state.borrow_mut().pending = None;
                // The intent timer can fire after the popup and its state are gone.
                match focused.get().try_write() {
                    Some(mut focused) => *focused = Some(index),
                    None => return false,
                }
                if submenus.open_child() == Some(index) {
                    return false;
                }
                submenus.close_child();
                true
            })
        };

        let execute_target: Rc<dyn Fn(usize)> = {
            let items = visible.clone();
            let submenus = submenus.clone();
            let highlight = highlight.clone();
            Rc::new(move |index: usize| {
                if highlight(index)
                    && let Some(MenuItem::Submenu { items: sub, .. }) = items.get(index)
                {
                    open_child_popup(&submenus, index, sub, &items, false);
                }
            })
        };

        let hover_target: Rc<dyn Fn(usize)> = {
            let hover_state = hover_state.clone();
            let timers = timers.clone();
            let items = visible.clone();
            let execute_target = execute_target.clone();
            Rc::new(move |index: usize| {
                let Some(timers) = timers
                    .clone()
                    .filter(|_| matches!(items.get(index), Some(MenuItem::Submenu { .. })))
                else {
                    execute_target(index);
                    return;
                };
                if !highlight(index) {
                    return;
                }
                let generation = {
                    let mut hs = hover_state.borrow_mut();
                    hs.generation += 1;
                    hs.generation
                };
                let hover_state = hover_state.clone();
                let execute_target = execute_target.clone();
                timers.after(SUBMENU_INTENT_DELAY, move || {
                    if hover_state.borrow().generation == generation {
                        execute_target(index);
                    }
                });
            })
        };

        let start_delay = {
            let hover_state = hover_state.clone();
            let timers = timers.clone();
            let execute_target = execute_target.clone();
            move |target_index: usize,
                  from: CursorPoint,
                  to_top: CursorPoint,
                  to_bottom: CursorPoint| {
                let mut hs = hover_state.borrow_mut();
                hs.generation += 1;
                let generation = hs.generation;
                hs.pending = Some(HoverPending {
                    generation,
                    target_index,
                    from,
                    to_top,
                    to_bottom,
                });
                drop(hs);
                if let Some(timers) = timers.clone() {
                    let hover_state = hover_state.clone();
                    let execute_target = execute_target.clone();
                    timers.after(SUBMENU_INTENT_DELAY, move || {
                        if hover_state
                            .borrow()
                            .pending
                            .as_ref()
                            .is_some_and(|p| p.generation == generation)
                        {
                            execute_target(target_index);
                        }
                    });
                } else {
                    execute_target(target_index);
                }
            }
        };

        let enter_row: Rc<dyn Fn(usize, CursorPoint)> = {
            let hover_state = hover_state.clone();
            let submenus = submenus.clone();
            let items = visible.clone();
            let hover_target = hover_target.clone();
            let start_delay = Rc::new(start_delay);
            Rc::new(move |index: usize, pos: CursorPoint| {
                let opening = hover_state.borrow().last.is_none();
                let from = hover_state.borrow().last.map(|(_, p)| p).unwrap_or(pos);
                hover_state.borrow_mut().last = Some((Instant::now(), pos));
                if opening {
                    hover_state.borrow_mut().opened_under = Some(index);
                    return;
                }
                {
                    let mut hs = hover_state.borrow_mut();
                    hs.pending = None;
                    hs.generation += 1;
                }
                if let Some(child_index) = submenus.open_child()
                    && child_index != index
                    && let Some(MenuItem::Submenu { items: sub, .. }) = items.get(child_index)
                {
                    let child_top = margin + item_top(child_index, &items, m) - shift;
                    let child_height = MenuView::preferred_size(sub, m).1;
                    let near_x = if opens_left { margin } else { size.0 - margin };
                    let to_top = CursorPoint::new(near_x as f64, child_top as f64);
                    let to_bottom =
                        CursorPoint::new(near_x as f64, (child_top + child_height) as f64);
                    if point_in_triangle(pos, from, to_top, to_bottom) {
                        start_delay(index, from, to_top, to_bottom);
                        return;
                    }
                }
                hover_target(index);
            })
        };

        let move_row: Rc<dyn Fn(usize, CursorPoint)> = {
            let hover_state = hover_state.clone();
            Rc::new(move |index: usize, pos: CursorPoint| {
                let moved = hover_state
                    .borrow()
                    .last
                    .is_some_and(|(_, last)| last != pos);
                hover_state.borrow_mut().last = Some((Instant::now(), pos));
                if moved && hover_state.borrow_mut().opened_under.take().is_some() {
                    hover_target(index);
                    return;
                }
                let pending = hover_state.borrow().pending;
                if let Some(pending) = pending
                    && pending.target_index == index
                    && !point_in_triangle(pos, pending.from, pending.to_top, pending.to_bottom)
                {
                    hover_target(index);
                }
            })
        };

        let mut commands = 0;
        let places: Vec<usize> = visible
            .iter()
            .map(|item| {
                let place = commands;
                commands += item.commands();
                place
            })
            .collect();
        row_ids
            .borrow_mut()
            .resize_with(commands, AccessibilityId::new_unique);
        let ids = row_ids.borrow().clone();
        let lit_id = focused_index.and_then(|index| {
            let cell = match visible.get(index)? {
                MenuItem::Palette { items } => {
                    (*palette_cursor.read()).min(items.len().saturating_sub(1))
                }
                _ => 0,
            };
            ids.get(places[index] + cell).copied()
        });
        let row_ctx = RowCtx {
            m,
            marks: has_marks(&visible),
            text_inset: row_text_inset(&visible, m),
            icon_column: icon_column(&visible, m),
            choose,
            on_row_enter: enter_row,
            on_row_move: move_row,
            on_row_click: execute_target,
            show_mnemonic,
            palette_cursor,
            query: delegate.as_ref().map(|delegate| delegate.query),
            search_id,
            lit: lit_id,
            open_child: *open_child_index.read(),
            ids,
            places,
            search_key: {
                let (items, submenus, delegate) =
                    (items.clone(), submenus.clone(), delegate.clone());
                Rc::new(move |key| {
                    let mut focused = focused;
                    let current = *focused.peek();
                    let typed = delegate
                        .as_ref()
                        .is_some_and(|delegate| !delegate.query.peek().is_empty());
                    match key {
                        NamedKey::ArrowDown => focused.set(next_selectable(&items, current, 1)),
                        NamedKey::ArrowUp => focused.set(next_selectable(&items, current, -1)),
                        NamedKey::Enter => {
                            let first_result = typed.then(|| first_selectable(&items)).flatten();
                            if let Some(index) = current.or(first_result) {
                                activate_or_open(&submenus, &items, index);
                            }
                        }
                        _ => {}
                    }
                })
            },
        };
        let rows: Vec<Element> = visible
            .iter()
            .enumerate()
            .map(|(index, item)| render_item(&row_ctx, item, index, focused_index == Some(index)))
            .collect();
        let arrow = |direction: i8, active: bool| match overflow {
            true => scroll_arrow(
                direction,
                active,
                m,
                timers.clone(),
                auto_scroll.clone(),
                scroll,
                max_scroll,
            ),
            false => rect().into_element(),
        };
        // The rows keep one parent whether they scroll or not, so a search field among them keeps its caret.
        let rows = vec![
            arrow(-1, scroll_now > 0.0),
            rect()
                .width(Size::fill())
                .direction(Direction::Vertical)
                .maybe(overflow, |viewport_rect| {
                    viewport_rect
                        .height(Size::px(viewport))
                        .overflow(Overflow::Clip)
                        .offset_y(-scroll_now)
                })
                .children(rows)
                .into_element(),
            arrow(1, scroll_now < max_scroll),
        ];

        let searching = items
            .iter()
            .any(|item| matches!(item, MenuItem::Search { .. }));
        let content = rect()
            .a11y_id(menu_id)
            .a11y_role(AccessibilityRole::Menu)
            // As in ARIA's menu pattern, the menu keeps the focus and names the lit row; with a search field, the field does.
            .maybe(!searching, |menu| {
                menu.a11y_focusable(true)
                    .a11y_auto_focus(true)
                    .a11y_builder(|node| {
                        if let Some(lit) = lit_id {
                            node.set_active_descendant(lit);
                        }
                    })
            })
            .expanded()
            .padding(Gaps::new(m.padding, m.padding, m.padding, m.padding))
            .background(theme::color(m.bg))
            .direction(Direction::Vertical)
            .on_wheel(move |event: Event<WheelEventData>| {
                if overflow {
                    let next = (*scroll.peek() - event.delta_y as f32).clamp(0.0, max_scroll);
                    scroll.set(next);
                }
            })
            .children(rows);

        let mut root = rect()
            .expanded()
            .background(theme::color(m.bg))
            .overflow(Overflow::Clip)
            .child(content);
        for family in std::iter::once(crate::platform::SYSTEM_FONTS.0).chain(SANS_FAMILIES) {
            root = root.font_family(family);
        }
        let hover_state_leave = hover_state.clone();
        root = root.on_pointer_leave(move |event: Event<PointerEventData>| {
            let pos = event.global_location();
            let mut hs = hover_state_leave.borrow_mut();
            hs.last = Some((Instant::now(), pos));
            hs.pending = None;
        });
        if let Some(id) = self.probe {
            root = root.a11y_builder(move |node| node.set_author_id(id));
        }
        root = root.on_global_key_up(move |event: Event<KeyboardEventData>| {
            if event.key == Key::Named(NamedKey::Alt) {
                alt_held.set(false);
            }
        });
        root.on_global_key_down(move |event: Event<KeyboardEventData>| {
            if event.key == Key::Named(NamedKey::Alt) {
                alt_held.set(true);
                return;
            }
            {
                let mut hs = hover_state.borrow_mut();
                hs.pending = None;
                hs.generation += 1;
            }
            let current = *focused.read();
            let typed = searching
                && delegate
                    .as_ref()
                    .is_some_and(|delegate| !delegate.query.peek().is_empty());
            if typed
                && matches!(
                    event.key,
                    Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight)
                )
            {
                return;
            }
            let activates = event.key == Key::Named(NamedKey::Enter)
                || (!searching
                    && event.key == Key::Character(" ".into())
                    && !type_select.borrow().typing()
                    && inserts_text(event.modifiers));
            if let Some(MenuItem::Palette { items: cells }) = current.and_then(|i| items.get(i)) {
                let cursor = (*palette_cursor.peek()).min(cells.len().saturating_sub(1));
                match event.key {
                    Key::Named(NamedKey::ArrowLeft) => {
                        palette_cursor.set(cursor.saturating_sub(1));
                        return;
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        palette_cursor.set((cursor + 1).min(cells.len().saturating_sub(1)));
                        return;
                    }
                    _ if activates => {
                        if let (Some(id), Some(index)) = (activate_at(cells, cursor), current) {
                            (submenus.choose)(index, id);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            match event.key {
                _ if activates => {
                    let first_result = typed.then(|| first_selectable(&items)).flatten();
                    if let Some(index) = current.or(first_result) {
                        activate_or_open(&submenus, &items, index);
                    }
                }
                Key::Named(NamedKey::ArrowDown) => focused.set(next_selectable(&items, current, 1)),
                Key::Named(NamedKey::ArrowUp) => focused.set(next_selectable(&items, current, -1)),
                Key::Named(NamedKey::Home) => focused.set(first_selectable(&items)),
                Key::Named(NamedKey::End) => focused.set(last_selectable(&items)),
                Key::Named(NamedKey::Escape) => match delegate.as_ref().filter(|_| typed) {
                    Some(delegate) => {
                        let mut query = delegate.query;
                        query.set(String::new());
                        focused.set(None);
                        let window = Platform::get().current_window();
                        let refocus = move || {
                            window.send(UserEvent::FocusAccessibilityNode(
                                AccessibilityFocusStrategy::Node(search_id),
                            ))
                        };
                        match &timers {
                            Some(timers) => timers.after(Duration::ZERO, refocus),
                            None => refocus(),
                        }
                    }
                    None => {
                        if let Some(popup) = &popup {
                            popup.close();
                        }
                    }
                },
                Key::Named(NamedKey::ArrowRight) => {
                    if let Some(index) = current
                        && let Some(MenuItem::Submenu { items: sub, .. }) = items.get(index)
                    {
                        open_child_popup(&submenus, index, sub, &items, true);
                    } else if is_child && current.is_none() {
                        focused.set(first_selectable(&items));
                    } else if let Some(delegate) = &delegate {
                        (delegate.step)(1);
                    }
                }
                Key::Named(NamedKey::ArrowLeft) if is_child => {
                    if let Some(popup) = &popup {
                        popup.close();
                    }
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    if let Some(delegate) = &delegate {
                        (delegate.step)(-1);
                    }
                }
                Key::Character(ref letters) if !searching && inserts_text(event.modifiers) => {
                    let found = type_select.borrow_mut().find(letters, &items);
                    if found.is_some() {
                        focused.set(found);
                    }
                }
                _ => {}
            }
        })
    }
}

fn scroll_arrow(
    direction: i8,
    active: bool,
    m: MenuPalette,
    timers: Option<Timers>,
    auto: Rc<Cell<u32>>,
    scroll: State<f32>,
    max_scroll: f32,
) -> Element {
    let step = m.item_height / 3.0;
    let strip = rect()
        .width(Size::fill())
        .height(Size::px(m.header_height))
        .center();
    if !active {
        return strip.into_element();
    }
    let leave = auto.clone();
    strip
        .on_pointer_enter(move |_| {
            let run = auto.get().wrapping_add(1);
            auto.set(run);
            if let Some(timers) = timers.clone() {
                let auto = auto.clone();
                scroll_tick(timers, auto, run, direction, scroll, step, max_scroll);
            }
        })
        .on_pointer_leave(move |_| leave.set(leave.get().wrapping_add(1)))
        .child(symbol(
            if direction < 0 {
                Symbol::TriangleUp
            } else {
                Symbol::TriangleDown
            },
            m.chevron_scroll,
            m.chevron_color,
        ))
        .into_element()
}

// Each time the pointer enters or leaves an arrow starts a new run, so the tick an earlier stay left pending stops.
fn scroll_tick(
    timers: Timers,
    auto: Rc<Cell<u32>>,
    run: u32,
    direction: i8,
    mut scroll: State<f32>,
    step: f32,
    max_scroll: f32,
) {
    if auto.get() != run {
        return;
    }
    let Some(current) = scroll.try_peek().map(|current| *current) else {
        return;
    };
    let next = (current + f32::from(direction) * step).clamp(0.0, max_scroll);
    if next == current {
        return;
    }
    scroll.set(next);
    let again = timers.clone();
    timers.after(SCROLL_TICK, move || {
        scroll_tick(
            again.clone(),
            auto.clone(),
            run,
            direction,
            scroll,
            step,
            max_scroll,
        );
    });
}

/// `NSMenu.popUp(positioning:at:in:)`: opens `items` below `control`, a frame in the window, and sends the chosen id.
pub fn pop_up(items: Vec<MenuItem>, control: Area, on_activate: impl Into<Callback<String, ()>>) {
    crate::buttons::open_menu_below(items, control, Some(on_activate.into()));
}

/// As `pop_up`, and calls `did_close` once the menu closes, chosen from or dismissed (`NSMenuDelegate.menuDidClose`).
/// Returns the menu's popup, which `Popups::close` cancels (`NSMenu.cancelTracking`).
pub fn pop_up_tracking(
    items: Vec<MenuItem>,
    control: Area,
    on_activate: impl Into<Callback<String, ()>>,
    did_close: impl Fn() + 'static,
) -> PopupId {
    let on_activate = on_activate.into();
    crate::popup_button::open_popover_menu_closing(
        items,
        crate::platform::PopupAnchor::BottomLeft,
        crate::platform::anchor_rect(control),
        None,
        move |id| on_activate.call(id),
        Some(Rc::new(did_close)),
        None,
    )
}

/// As `pop_up_tracking`, with items that `delegate` gives while the menu is open, as a menu-bar menu.
pub fn pop_up_delegated(
    control: Area,
    on_activate: impl Into<Callback<String, ()>>,
    did_close: impl Fn() + 'static,
    delegate: MenuDelegate,
) -> PopupId {
    let on_activate = on_activate.into();
    crate::popup_button::open_popover_menu_closing(
        (delegate.items)(),
        crate::platform::PopupAnchor::BottomLeft,
        crate::platform::anchor_rect(control),
        None,
        move |id| on_activate.call(id),
        Some(Rc::new(did_close)),
        Some(delegate),
    )
}

/// As `pop_up`, centred under `control`, as Finder's Share menu under its button.
pub fn pop_up_centered(
    items: Vec<MenuItem>,
    control: Area,
    on_activate: impl Into<Callback<String, ()>>,
) {
    crate::buttons::open_menu_under(items, control, Some(on_activate.into()), true);
}

#[cfg(test)]
mod tests {
    use freya_core::integration::{KeyboardEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    fn top_of_row_50(reveal: Option<usize>) -> Option<f32> {
        let rows = (0..60)
            .map(|row| MenuItem::action(format!("row{row}"), format!("Row {row}")))
            .collect();
        let menu = AppComponent::new(MenuView::new(rows, |_| {}, || {}).reveal(reveal));
        let (mut popup, ()) = TestingRunner::new(menu, Size2D::new(240.0, 300.0), |_| {}, 1.0);
        popup.sync_and_update();
        popup.sync_and_update();
        popup.find(|node, element| {
            Label::try_downcast(element)
                .filter(|label| label.text == "Row 50")
                .map(|_| node.layout().area.min_y())
        })
    }

    #[test]
    fn leaving_a_scroll_arrow_and_coming_back_keeps_one_scroll_running() {
        let rows = (0..60)
            .map(|row| MenuItem::action(format!("row{row}"), format!("Row {row}")))
            .collect();
        let menu = AppComponent::new(MenuView::new(rows, |_| {}, || {}));
        let (timers, queue) = Timers::for_tests();
        let size = Size2D::new(240.0, 300.0);
        let (mut popup, _) = TestingRunner::new(
            menu,
            size,
            move |runner| runner.provide_root_context(move || timers),
            1.0,
        );
        popup.sync_and_update();
        for y in [290.0, 150.0, 290.0] {
            popup.move_cursor((120.0, y));
            popup.sync_and_update();
        }
        let pending: Vec<_> = queue.borrow_mut().drain(..).collect();
        pending.iter().for_each(|(_, tick)| tick());
        assert_eq!((pending.len(), queue.borrow().len()), (2, 1));
    }

    fn press(window: &mut TestingRunner, key: Key) -> accesskit::TreeUpdate {
        window.send_event(PlatformEvent::Keyboard {
            name: KeyboardEventName::KeyDown,
            key,
            code: Code::Unidentified,
            modifiers: Modifiers::empty(),
        });
        window.sync_and_update()
    }

    #[test]
    fn an_assistive_app_reads_each_row_and_the_lit_one_and_presses_it() {
        thread_local!(static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) });
        let long =
            "A title far longer than the widest menu, so that the row draws it cut in its middle";
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let menu = {
            let chosen = chosen.clone();
            let rows = vec![
                MenuItem::header("Sort"),
                MenuItem::action("name", long).with_shortcut("ctrl+n"),
                MenuItem::Separator,
                MenuItem::action("size", "Size").with_check(CheckState::Radio(true)),
                MenuItem::action("date", "Date").with_enabled(false),
                MenuItem::submenu("Group", vec![MenuItem::action("kind", "Kind")]),
            ];
            AppComponent::new(MenuView::new(
                rows,
                move |id| chosen.borrow_mut().push(id),
                || {},
            ))
        };
        // An update names only what changed: shown in a second pass, the whole menu is in it.
        let app = move || {
            let shown = use_state(|| false);
            SHOWN.set(Some(shown));
            rect().maybe_child(shown.read().then(|| menu.clone()))
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 300.0), |_| {}, 1.0);
        let mut shown = SHOWN.get().expect("the window rendered");
        window.run_in(|| shown.set(true));
        let mut update = window.sync_and_update();
        let menu = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == AccessibilityRole::Menu);
        update.tree = menu.map(|(id, _)| accesskit::TreeInfo::new(*id));
        crate::accessibility::resolve_marks(&mut update);
        let command = |label: &str| {
            let mut nodes = update.nodes.iter();
            let (id, node) = nodes
                .find(|(_, node)| node.label() == Some(label) && node.size_of_set().is_some())
                .expect("a node for the row");
            (*id, node.clone())
        };
        let (name, row) = command(long);
        assert_eq!(row.role(), AccessibilityRole::MenuItem);
        assert_eq!(
            (row.position_in_set(), row.size_of_set()),
            (Some(0), Some(4))
        );
        assert!(row.children().is_empty() && row.keyboard_shortcut().is_some());
        let (_, row) = command("Size");
        assert_eq!(row.role(), AccessibilityRole::MenuItemRadio);
        assert_eq!(row.toggled(), Some(accesskit::Toggled::True));
        let (_, row) = command("Date");
        assert!(row.is_disabled() && !row.supports_action(AccessibilityAction::Click));
        let (_, row) = command("Group");
        assert_eq!(row.has_popup(), Some(accesskit::HasPopup::Menu));
        assert_eq!(
            (row.position_in_set(), row.is_expanded()),
            (Some(3), Some(false))
        );

        let update = press(&mut window, Key::Named(NamedKey::ArrowDown));
        let (_, focused) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .expect("the menu has the focus");
        assert_eq!(focused.role(), AccessibilityRole::Menu);
        assert_eq!(focused.active_descendant(), Some(name));

        window.send_accessibility_action(accesskit::ActionRequest {
            action: AccessibilityAction::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: name,
            data: None,
        });
        window.sync_and_update();
        assert_eq!(*chosen.borrow(), ["name"]);
    }

    #[test]
    fn a_letter_lights_a_row_and_space_chooses_it_only_after_a_pause() {
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let mirror = chosen.clone();
        let rows = vec![
            MenuItem::action("copy", "Copy"),
            MenuItem::action("paste", "Paste"),
            MenuItem::action("plain", "Paste Plain"),
        ];
        let menu = MenuView::new(rows, move |id| mirror.borrow_mut().push(id), || {});
        let (mut window, ()) = TestingRunner::new(
            AppComponent::new(menu),
            Size2D::new(300.0, 300.0),
            |_| {},
            1.0,
        );
        for letter in "paste p".chars() {
            press(&mut window, Key::Character(letter.to_string()));
        }
        assert!(chosen.borrow().is_empty());
        press(&mut window, Key::Named(NamedKey::Enter));
        assert_eq!(*chosen.borrow(), ["plain"]);
    }

    #[test]
    fn a_menu_taller_than_its_popup_opens_at_the_row_to_reveal() {
        assert!(top_of_row_50(None).is_some_and(|top| top > 300.0));
        assert!(top_of_row_50(Some(50)).is_some_and(|top| (0.0..300.0).contains(&top)));
    }
}
