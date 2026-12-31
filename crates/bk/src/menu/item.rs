use accesskit::{HasPopup, Toggled};

use super::*;

use crate::accessibility::AccessibilityChildBehavior;
use crate::accessibility::AccessibilityModifiers;
use crate::controls::SearchField;
use crate::styles::SearchFieldStyle;
use ctdesign::{MENU_ICON_TEXT_GAP, MENU_MARK_TEXT_GAP};

// AppKit keeps a mark column only while a row shows a mark: an unchecked toggle alone leaves the titles at the edge.
pub(super) fn has_marks(items: &[MenuItem]) -> bool {
    items.iter().any(|item| match item {
        MenuItem::Action { check, .. } => shows_mark(*check),
        _ => false,
    })
}

fn shows_mark(check: CheckState) -> bool {
    !matches!(
        check,
        CheckState::None | CheckState::Checkbox(false) | CheckState::Radio(false)
    )
}

pub(super) fn has_icon(item: &MenuItem) -> bool {
    match item {
        MenuItem::Action { icon, .. } | MenuItem::Submenu { icon, .. } => icon.is_some(),
        _ => false,
    }
}

// Only a row with an image takes the image column; the others keep their titles at the edge.
pub(super) fn icon_width(item: &MenuItem, icon_column: f32) -> f32 {
    if icon_column > 0.0 && has_icon(item) {
        icon_column + MENU_ICON_TEXT_GAP
    } else {
        0.0
    }
}

// AppKit fits a menu's image column to its widest image.
pub(super) fn icon_column(items: &[MenuItem], m: MenuPalette) -> f32 {
    if !items.iter().any(has_icon) {
        return 0.0;
    }
    items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { icon, .. } | MenuItem::Submenu { icon, .. } => icon.as_ref(),
            _ => None,
        })
        .map(|icon| m.icon_size * icon_aspect(icon))
        .fold(m.icon_size, f32::max)
}

type AspectCache = HashMap<Arc<str>, f32>;

thread_local! {
    static SVG_ASPECT: RefCell<AspectCache> = RefCell::new(HashMap::new());
}

/// Width over height: an SVG keeps the size its root declares, the rest are square.
pub(crate) fn icon_aspect(icon: &MenuIcon) -> f32 {
    let MenuIcon::Svg(svg) = icon else {
        return 1.0;
    };
    SVG_ASPECT.with(|cache| {
        if let Some(aspect) = cache.borrow().get(svg) {
            return *aspect;
        }
        let aspect = svg_aspect(svg);
        let mut cache = cache.borrow_mut();
        if cache.len() >= ICON_CACHE_CAPACITY {
            cache.clear();
        }
        cache.insert(svg.clone(), aspect);
        aspect
    })
}

fn svg_aspect(svg: &str) -> f32 {
    match svg::Dom::from_bytes(svg.as_bytes(), FontMgr::empty()) {
        Ok(dom) => {
            let size = dom.root().intrinsic_size();
            if size.width > 0.0 && size.height > 0.0 {
                size.width / size.height
            } else {
                1.0
            }
        }
        Err(_) => 1.0,
    }
}

pub(super) fn row_text_inset(items: &[MenuItem], m: MenuPalette) -> f32 {
    if has_marks(items) {
        m.mark_inset + m.leading_width + MENU_MARK_TEXT_GAP
    } else {
        m.item_padding_x
    }
}

pub(crate) fn last_leading_column_inset(items: &[MenuItem], m: MenuPalette) -> f32 {
    let inset = row_text_inset(items, m);
    if items.iter().any(has_icon) {
        inset
    } else {
        inset - m.leading_width - MENU_MARK_TEXT_GAP
    }
}

pub(super) fn row_fg(enabled: bool, focused: bool, idle: Rgba, m: MenuPalette) -> Rgba {
    if !enabled {
        m.disabled_fg
    } else if focused {
        m.hover_fg
    } else {
        idle
    }
}

pub(super) fn trailing_width(item: &MenuItem, m: MenuPalette) -> f32 {
    if matches!(item, MenuItem::Submenu { .. }) {
        return m.chevron_gap + m.chevron_size + m.chevron_inset;
    }
    [item.shortcut(), badge(item)]
        .into_iter()
        .flatten()
        .map(|text| m.shortcut_gap + measure_text(&text, m.font_size))
        .sum()
}

fn badge(item: &MenuItem) -> Option<Cow<'static, str>> {
    match item {
        MenuItem::Action { badge, .. } => badge.clone(),
        _ => None,
    }
}

pub(super) struct RowCtx {
    pub(super) m: MenuPalette,
    pub(super) marks: bool,
    pub(super) text_inset: f32,
    pub(super) icon_column: f32,
    pub(super) choose: Rc<dyn Fn(usize, String)>,
    pub(super) on_row_enter: Rc<dyn Fn(usize, CursorPoint)>,
    pub(super) on_row_move: Rc<dyn Fn(usize, CursorPoint)>,
    pub(super) on_row_click: Rc<dyn Fn(usize)>,
    pub(super) show_mnemonic: bool,
    pub(super) palette_cursor: State<usize>,
    pub(super) query: Option<State<String>>,
    pub(super) search_key: Rc<dyn Fn(NamedKey)>,
    pub(super) search_id: AccessibilityId,
    // One node per command and palette cell, in order; `places` holds where each row's first one is.
    pub(super) ids: Vec<AccessibilityId>,
    pub(super) places: Vec<usize>,
    pub(super) lit: Option<AccessibilityId>,
    pub(super) open_child: Option<usize>,
}

impl RowCtx {
    fn fitted_label(&self, item: &MenuItem) -> String {
        let m = self.m;
        let max_width = m.max_width
            - 2.0 * m.padding
            - self.text_inset
            - icon_width(item, self.icon_column)
            - m.item_padding_x
            - trailing_width(item, m);
        truncate_middle(
            item.label().unwrap_or_default(),
            max_width.max(0.0),
            |text| measure_text(text, m.font_size),
        )
    }

    fn activate(&self, index: usize, id: &str) -> Rc<dyn Fn()> {
        let (id, choose) = (id.to_string(), self.choose.clone());
        Rc::new(move || choose(index, id.clone()))
    }

    // A row's node carries the whole title, which the drawn one cuts to the menu's width.
    fn command(
        &self,
        row: Rect,
        item: &MenuItem,
        place: usize,
        press: Option<Rc<dyn Fn()>>,
    ) -> Rect {
        let (role, toggled) = match item {
            MenuItem::Action { check, .. } => match *check {
                CheckState::Checkbox(on) => (AccessibilityRole::MenuItemCheckBox, Some(on.into())),
                CheckState::Radio(on) => (AccessibilityRole::MenuItemRadio, Some(on.into())),
                CheckState::Mixed => (AccessibilityRole::MenuItemCheckBox, Some(Toggled::Mixed)),
                CheckState::None | CheckState::Minimized => (AccessibilityRole::MenuItem, None),
            },
            _ => (AccessibilityRole::MenuItem, None),
        };
        let row = row
            .a11y_id(self.ids[place])
            .a11y_role(role)
            .a11y_enabled(item.enabled())
            .accessibility_label(item.label().unwrap_or_default())
            .accessibility_element(AccessibilityChildBehavior::Ignore)
            .a11y_builder(|node| {
                node.set_position_in_set(place);
                node.set_size_of_set(self.ids.len());
                if let Some(toggled) = toggled {
                    node.set_toggled(toggled);
                }
                if let Some(shortcut) = item.shortcut() {
                    node.set_keyboard_shortcut(shortcut);
                }
                if let Some(count) = badge(item) {
                    node.set_description(count);
                }
                if matches!(item, MenuItem::Submenu { .. }) {
                    node.set_has_popup(HasPopup::Menu);
                    node.set_expanded(self.open_child == Some(place));
                }
                if press.is_some() {
                    node.add_action(AccessibilityAction::Click);
                }
            });
        let Some(press) = press else { return row };
        let assisted = press.clone();
        row.on_mouse_down(move |_: Event<MouseEventData>| press())
            .on_accessibility_action(move |event: Event<AccessibilityActionEventData>| {
                if event.action == AccessibilityAction::Click {
                    assisted();
                }
            })
    }

    fn shortcut_label(&self, item: &MenuItem, color: Rgba) -> Element {
        let text = |text: Cow<'static, str>| {
            label()
                .width(Size::px(measure_text(&text, self.m.font_size)))
                .text(text)
                .font_size(self.m.font_size)
                .color(theme::color(color))
                .max_lines(1)
        };
        let shortcut = text(item.shortcut().unwrap_or_default());
        match badge(item) {
            Some(count) => rect()
                .direction(Direction::Horizontal)
                .spacing(self.m.shortcut_gap)
                .child(text(count))
                .child(shortcut)
                .into_element(),
            None => shortcut.into_element(),
        }
    }
}

fn row_frame(m: MenuPalette, highlighted: bool, start: f32) -> Rect {
    let row = rect()
        .width(Size::fill())
        .height(Size::px(m.item_height))
        .padding(Gaps::new(0.0, m.item_padding_x, 0.0, start))
        .corner_radius(m.item_radius)
        .direction(Direction::Horizontal)
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center);
    if highlighted {
        row.background(theme::color(m.hover_bg))
    } else {
        row
    }
}

pub(super) fn render_item(
    ctx: &RowCtx,
    item: &MenuItem,
    index: usize,
    is_focused: bool,
) -> Element {
    let m = ctx.m;
    match item {
        MenuItem::Separator => rect()
            .a11y_role(AccessibilityRole::Splitter)
            .width(Size::fill())
            .height(Size::px(m.separator_height))
            .margin(Gaps::new(
                m.separator_margin_y,
                m.separator_inset,
                m.separator_margin_y,
                ctx.text_inset - m.item_padding_x + m.separator_inset,
            ))
            .background(theme::color(m.separator_color))
            .into_element(),
        MenuItem::Action { enabled, icon, .. } | MenuItem::Submenu { enabled, icon, .. } => {
            let enabled = *enabled;
            let fg = row_fg(enabled, is_focused, m.fg, m);
            let shortcut_color = row_fg(enabled, is_focused, m.shortcut_color, m);
            let (on_row_enter, on_row_move) = (ctx.on_row_enter.clone(), ctx.on_row_move.clone());
            let start = if ctx.marks {
                m.mark_inset
            } else {
                m.item_padding_x
            };
            let row = row_frame(m, is_focused && enabled, start)
                .on_pointer_enter(move |event: Event<PointerEventData>| {
                    if enabled {
                        on_row_enter(index, event.global_location());
                    }
                })
                .on_pointer_move(move |event: Event<PointerEventData>| {
                    if enabled {
                        on_row_move(index, event.global_location());
                    }
                });
            let (check, trailing, press) = match item {
                MenuItem::Action { id, check, .. } => (
                    *check,
                    ctx.shortcut_label(item, shortcut_color),
                    ctx.activate(index, id),
                ),
                _ => {
                    let on_row_click = ctx.on_row_click.clone();
                    (
                        CheckState::None,
                        chevron_element(row_fg(enabled, is_focused, m.chevron_color, m), m),
                        Rc::new(move || on_row_click(index)) as Rc<dyn Fn()>,
                    )
                }
            };
            let row = ctx.command(row, item, ctx.places[index], enabled.then_some(press));
            let left = rect()
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .spacing(MENU_MARK_TEXT_GAP)
                .maybe_child(ctx.marks.then(|| mark_element(check, fg, m)))
                .maybe_child((icon_width(item, ctx.icon_column) > 0.0).then(|| {
                    rect()
                        .width(Size::px(ctx.icon_column))
                        .margin(Gaps::new(
                            0.0,
                            MENU_ICON_TEXT_GAP - MENU_MARK_TEXT_GAP,
                            0.0,
                            0.0,
                        ))
                        .maybe_child(
                            icon.clone()
                                .map(|icon| icon_slot(icon, fg, m, ctx.icon_column)),
                        )
                }));
            let left = left.child(item_label(
                &ctx.fitted_label(item),
                ctx.show_mnemonic,
                m.font_size,
                fg,
            ));
            row.child(left).child(trailing).into_element()
        }
        MenuItem::Header {
            label: title,
            icon,
            detail,
        } if icon.is_some() || detail.is_some() => rect()
            .width(Size::fill())
            .height(Size::px(m.summary_height))
            .padding(Gaps::new(0.0, m.item_padding_x, 0.0, m.item_padding_x))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(m.chevron_gap)
            .maybe_child(icon.clone().map(|icon| {
                match icon {
                    MenuIcon::Image(bytes) => crate::symbol::Image::data(bytes)
                        .size(m.summary_icon)
                        .into_element(),
                    other => icon_slot(other, m.fg, m, m.summary_icon),
                }
            }))
            .child(
                rect()
                    .direction(Direction::Vertical)
                    .child(
                        label()
                            .text(title.clone())
                            .font_size(m.font_size)
                            .font_weight(m.header_weight)
                            .color(theme::color(m.fg))
                            .max_lines(1),
                    )
                    .maybe_child(detail.clone().map(|detail| {
                        label()
                            .text(detail)
                            .font_size(m.header_font_size)
                            .color(theme::color(m.disabled_fg))
                            .max_lines(1)
                    })),
            )
            .into_element(),
        MenuItem::Header { label: header, .. } => rect()
            .width(Size::fill())
            .height(Size::px(m.header_height))
            .padding(Gaps::new(0.0, m.item_padding_x, 0.0, m.item_padding_x))
            .direction(Direction::Horizontal)
            .main_align(Alignment::SpaceBetween)
            .cross_align(Alignment::Center)
            .child(
                label()
                    .text(header.clone())
                    .font_size(m.header_font_size)
                    .font_weight(m.header_weight)
                    .color(theme::color(m.disabled_fg))
                    .max_lines(1),
            )
            .into_element(),
        MenuItem::Palette { items } => palette_row(ctx, items, index, is_focused),
        MenuItem::Search { placeholder } => rect()
            .width(Size::fill())
            .padding(Gaps::new_symmetric(m.search_margin_y, m.search_margin_x))
            .maybe_child(ctx.query.map(|query| {
                let search_key = ctx.search_key.clone();
                SearchField::new(query, placeholder.clone())
                    .a11y_id(ctx.search_id)
                    .a11y_builder(|node| {
                        if let Some(lit) = ctx.lit {
                            node.set_active_descendant(lit);
                        }
                    })
                    .auto_focus(true)
                    .on_navigate(move |key| search_key(key))
                    .tab_navigates(true)
                    .style(move |style| SearchFieldStyle {
                        height: m.search_height,
                        ..style
                    })
            }))
            .into_element(),
    }
}

fn palette_row(ctx: &RowCtx, items: &[MenuItem], index: usize, is_focused: bool) -> Element {
    let m = ctx.m;
    let mut cursor = ctx.palette_cursor;
    let on_row_enter = ctx.on_row_enter.clone();
    let cells = items.iter().enumerate().map(|(position, item)| {
        let MenuItem::Action {
            id, enabled, icon, ..
        } = item
        else {
            return rect().into_element();
        };
        let highlighted =
            is_focused && *enabled && (*cursor.read()).min(items.len() - 1) == position;
        let fg = row_fg(*enabled, highlighted, m.fg, m);
        let cell = rect()
            .width(Size::px(m.item_height))
            .height(Size::px(m.item_height))
            .center()
            .corner_radius(m.item_radius)
            .maybe(highlighted, |el| el.background(theme::color(m.hover_bg)))
            .on_pointer_enter({
                let on_row_enter = on_row_enter.clone();
                move |event: Event<PointerEventData>| {
                    cursor.set(position);
                    on_row_enter(index, event.global_location());
                }
            })
            .maybe_child(icon.clone().map(|icon| {
                rect()
                    .width(Size::px(m.icon_size))
                    .child(icon_slot(icon, fg, m, m.icon_size))
            }));
        let press = enabled.then(|| ctx.activate(index, id));
        ctx.command(cell, item, ctx.places[index] + position, press)
            .into_element()
    });
    rect()
        .width(Size::fill())
        .height(Size::px(m.item_height))
        .padding(Gaps::new(0.0, m.item_padding_x, 0.0, m.palette_inset))
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .children(cells)
        .into_element()
}

fn icon_slot(icon: MenuIcon, icon_fg: Rgba, m: MenuPalette, column: f32) -> Element {
    let side = Size::px(m.icon_size);
    let blank = || rect().width(side.clone()).height(side.clone());
    let width = Size::px(m.icon_size * icon_aspect(&icon));
    let icon_elem = match icon {
        MenuIcon::Svg(svg) => crate::symbol::svg_viewer(svg.as_bytes().to_vec())
            .width(width)
            .height(side.clone())
            .color(theme::color(icon_fg))
            .into_element(),
        MenuIcon::Swatch(fill) => blank()
            .corner_radius(m.icon_size / 2.0)
            .background(theme::color(fill))
            .into_element(),
        MenuIcon::System(glyph) => crate::symbol::Image::system(glyph)
            .size(m.icon_size)
            .color(icon_fg)
            .into_element(),
        MenuIcon::Image(bytes) => crate::symbol::Image::data(bytes)
            .size(m.icon_size)
            .into_element(),
    };
    rect()
        .width(Size::px(column))
        .direction(Direction::Horizontal)
        .main_align(Alignment::Center)
        .child(icon_elem)
        .into_element()
}

const ICON_CACHE_CAPACITY: usize = 128;

pub(super) fn mark_element(check: CheckState, color: Rgba, m: MenuPalette) -> Element {
    match check {
        CheckState::None | CheckState::Checkbox(false) | CheckState::Radio(false) => {
            rect().width(Size::px(m.leading_width)).into_element()
        }
        CheckState::Checkbox(true) => rect()
            .width(Size::px(m.leading_width))
            .center()
            .child(stroked_symbol(
                Symbol::Checkmark,
                m.mark_check,
                m.mark_stroke,
                color,
            ))
            .into_element(),
        CheckState::Mixed => rect()
            .width(Size::px(m.leading_width))
            .direction(Direction::Horizontal)
            .main_align(Alignment::End)
            .padding(Gaps::new(0.0, m.mark_dash_inset, 0.0, 0.0))
            .child(
                rect()
                    .width(Size::px(m.mark_dash))
                    .height(Size::px(m.mark_stroke))
                    .corner_radius(m.mark_stroke / 2.0)
                    .background(theme::color(color)),
            )
            .into_element(),
        CheckState::Minimized => rect()
            .width(Size::px(m.leading_width))
            .center()
            .child(symbol(Symbol::DiamondFill, m.mark_check, color))
            .into_element(),
        CheckState::Radio(true) => rect()
            .width(Size::px(m.leading_width))
            .direction(Direction::Horizontal)
            .main_align(Alignment::Center)
            .child(
                rect()
                    .width(Size::px(m.mark_dot))
                    .height(Size::px(m.mark_dot))
                    .corner_radius(m.mark_dot / 2.0)
                    .background(theme::color(color)),
            )
            .into_element(),
    }
}

pub(super) fn chevron_element(color: Rgba, m: MenuPalette) -> Element {
    rect()
        .offset_y(m.chevron_drop)
        .margin(Gaps::new(0.0, m.chevron_inset, 0.0, 0.0))
        .child(stroked_symbol(
            Symbol::ChevronRight,
            m.chevron_size,
            m.mark_stroke,
            color,
        ))
        .into_element()
}
