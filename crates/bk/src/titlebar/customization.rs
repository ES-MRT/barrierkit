use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ctdesign::{
    DRAG, HAIRLINE, HEADLINE, TOOLBAR_LABEL_GAP, TOOLBAR_PALETTE_CELL_GAP,
    TOOLBAR_PALETTE_CELL_HEIGHT, TOOLBAR_PALETTE_CELL_WIDTH, TOOLBAR_PALETTE_DONE_WIDTH,
    TOOLBAR_PALETTE_FLEXIBLE_SPACE_WIDTH, TOOLBAR_PALETTE_IN_BAR_LABEL_OPACITY,
    TOOLBAR_PALETTE_IN_BAR_OPACITY, TOOLBAR_PALETTE_ITEMS_INSET, TOOLBAR_PALETTE_PADDING_TOP,
    TOOLBAR_PALETTE_PADDING_X, TOOLBAR_PALETTE_ROW_GAP, TOOLBAR_PALETTE_SHEET_HEIGHT,
    TOOLBAR_PALETTE_SHEET_WIDTH, TOOLBAR_PALETTE_SPACE, TOOLGROUP,
};
use freya_core::integration::{AppComponent, UserEvent};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, CursorPoint, Direction, Gaps, Position, Size};

use crate::accessibility::{AccessibilityChildBehavior, AccessibilityModifiers};
use crate::app::use_app_storage;
use crate::controls::ToolGroup;
use crate::environment::{use_environment, use_provide_environment};
use crate::i18n::text;
use crate::menu::{CheckState, MenuItem};
use crate::modifiers::ViewModifiers;
use crate::platform::{
    PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupHandle, PopupSpec, Popups,
    WindowControls,
};
use crate::styles::{
    ControlState, LayoutDirection, Painted, Paints, Role, ShapeStyle, StateValue, Theme, resolve,
};
use crate::theme;
use crate::titlebar::{WindowToolbarStyle, form_title};
use crate::toolbar::{
    ToolbarContent, ToolbarDisplayMode, ToolbarItem, ToolbarItemPlacement, ToolbarSpacer,
};

// What the user chose for one toolbar, kept under its `toolbar_id` in the app's storage.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct ToolbarConfig {
    display_mode: ToolbarDisplayMode,
    // The ids the user arranged, spaces included; `None` is the default set.
    items: Option<Vec<String>>,
}

const SPACE: &str = ToolbarSpacer::SPACE;
const FLEXIBLE_SPACE: &str = ToolbarSpacer::FLEXIBLE_SPACE;

// The bar the user arranged: items without an id first, as declared, then each id in the user's order (unknown ids
// dropped); without an arrangement, every declared item that shows by default.
pub(super) fn configured(
    toolbar: &[ToolbarContent],
    items: Option<&[String]>,
) -> Vec<ToolbarContent> {
    let Some(items) = items else {
        return toolbar
            .iter()
            .filter(
                |content| !matches!(content, ToolbarContent::Item(item) if !item.shows_by_default),
            )
            .cloned()
            .collect();
    };
    let fixed = toolbar
        .iter()
        .filter(|content| matches!(content, ToolbarContent::Item(item) if item.id.is_none()))
        .cloned();
    let arranged = items.iter().filter_map(|id| match id.as_str() {
        SPACE => Some(ToolbarContent::Spacer(ToolbarSpacer::fixed())),
        FLEXIBLE_SPACE => Some(ToolbarContent::Spacer(ToolbarSpacer::flexible())),
        id => toolbar
            .iter()
            .find(|content| matches!(content, ToolbarContent::Item(item) if item.id == Some(id)))
            .cloned(),
    });
    fixed.chain(arranged).collect()
}

// The ids of the default set, as the palette's default box and a reset write them.
fn default_ids(toolbar: &[ToolbarContent]) -> Vec<String> {
    toolbar
        .iter()
        .filter_map(|content| match content {
            ToolbarContent::Item(item) if item.shows_by_default => item.id.map(str::to_string),
            ToolbarContent::Spacer(spacer) if spacer.flexible => Some(FLEXIBLE_SPACE.to_string()),
            ToolbarContent::Spacer(_) => Some(SPACE.to_string()),
            ToolbarContent::Item(_) => None,
        })
        .collect()
}

// The palette's cells in order: the app's, or each item with an id as declared, then the two spaces.
pub(super) fn allowed_ids(
    toolbar: &[ToolbarContent],
    allowed: &[&'static str],
) -> Vec<&'static str> {
    if !allowed.is_empty() {
        return allowed.to_vec();
    }
    toolbar
        .iter()
        .filter_map(|content| match content {
            ToolbarContent::Item(item) => item.id,
            ToolbarContent::Spacer(_) => None,
        })
        .chain([SPACE, FLEXIBLE_SPACE])
        .collect()
}

// What the user drags, or marks with the keyboard, while the palette is open: a palette item, the bar's entry at an
// index, or the default set.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dragged {
    Palette(&'static str),
    Bar(usize),
    DefaultSet,
}

// Finder's palette rows: as many cells as fit with `gap` between them; every row but the last spreads to the width.
fn palette_rows(widths: &[f32], available: f32, gap: f32) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (index, width) in widths.iter().enumerate() {
        if index > start && used + gap + width > available {
            rows.push(start..index);
            (start, used) = (index, 0.0);
        }
        used += if index > start { gap + width } else { *width };
    }
    if start < widths.len() {
        rows.push(start..widths.len());
    }
    rows
}

// A drop on the bar lands after each other entry whose middle is left of the pointer.
fn drop_index(slots: &[(f32, f32)], x: f32) -> usize {
    slots
        .iter()
        .filter(|(left, right)| (left + right) / 2.0 < x)
        .count()
}

// The arrangement a drag leaves, dropped on the bar at `at` or let go elsewhere, as Finder's palette: a bar entry
// let go off the bar leaves it.
fn dropped(
    items: &[String],
    defaults: &[String],
    dragged: Dragged,
    at: Option<usize>,
) -> Vec<String> {
    let mut items = items.to_vec();
    match (dragged, at) {
        (Dragged::DefaultSet, Some(_)) => return defaults.to_vec(),
        (Dragged::Palette(id), Some(at)) => items.insert(at.min(items.len()), id.to_string()),
        (Dragged::Bar(from), at) if from < items.len() => {
            let entry = items.remove(from);
            if let Some(at) = at {
                items.insert(at.min(items.len()), entry);
            }
        }
        _ => {}
    }
    items
}

fn is_space(id: &str) -> bool {
    [SPACE, FLEXIBLE_SPACE].contains(&id)
}

fn item<'a>(toolbar: &'a [ToolbarContent], id: &str) -> Option<&'a ToolbarItem> {
    toolbar.iter().find_map(|content| match content {
        ToolbarContent::Item(item) if item.id == Some(id) => Some(&**item),
        _ => None,
    })
}

// An item's name under its cell; without one the palette offers no cell.
fn cell_label(toolbar: &[ToolbarContent], id: &str) -> Option<Cow<'static, str>> {
    match id {
        SPACE => Some(text!("toolbar-space").into()),
        FLEXIBLE_SPACE => Some(text!("toolbar-flexible-space").into()),
        id => {
            let item = item(toolbar, id)?;
            item.label.clone().or(form_title(item).0)
        }
    }
}

// Where a key takes the mark: along the bar's entries, or the palette's cells and then its default set; up to the bar
// and down to the palette.
fn marked_by(
    key: NamedKey,
    mark: Option<Dragged>,
    bar: &[Dragged],
    palette: &[Dragged],
) -> Option<Dragged> {
    let row = match mark {
        Some(Dragged::Bar(_)) => bar,
        _ => palette,
    };
    let at = mark.and_then(|mark| row.iter().position(|it| *it == mark));
    let next = match key {
        NamedKey::ArrowUp => bar.first(),
        NamedKey::ArrowDown => palette.first(),
        NamedKey::ArrowLeft => row.get(at.map_or(0, |at| at.saturating_sub(1))),
        NamedKey::ArrowRight => row.get(at.map_or(0, |at| (at + 1).min(row.len() - 1))),
        NamedKey::Home => row.first(),
        NamedKey::End => row.last(),
        _ => None,
    };
    next.copied().or(mark)
}

// AppKit's customization palette (Finder, macOS 27.2): the items to drag onto the bar, the default set, the display
// mode and Done, as tall as its items need.
#[derive(PartialEq)]
struct CustomizationPalette {
    toolbar: Vec<ToolbarContent>,
    allowed: Vec<&'static str>,
    title: Cow<'static, str>,
    host: ToolbarHost,
    width: f32,
    // Its surface's top left in the bar's window.
    origin: (f32, f32),
}

impl Component for CustomizationPalette {
    fn render(&self) -> impl IntoElement {
        let (host, origin) = (self.host, self.origin);
        let index = |mode: ToolbarDisplayMode| {
            DISPLAY_MODES
                .iter()
                .position(|(_, shown)| *shown == mode)
                .unwrap_or(1)
        };
        let shown_mode = use_reactive(&index(host.mode()));
        let selection = use_state(|| *shown_mode.peek());
        use_side_effect(move || {
            let chosen = *selection.read();
            if chosen != *shown_mode.peek() {
                host.set_mode(DISPLAY_MODES[chosen].1);
            }
        });
        let paints = Paints::current(ControlState::default());
        let arranged = host.arranged();
        let mark = *host.mark.read();
        // A palette item is a picture of the item: dragging it adds it, a click never runs its action.
        let cell = |view: Element, label: Cow<'static, str>, in_bar: bool, id: &'static str| {
            let name = label.clone();
            // An item already in the bar fades its picture and labels it in the disabled ink, as Finder's.
            let body = move |in_bar: bool| {
                // Pictures share one band, so the labels line up and a long one wraps below, as Finder's.
                rect()
                    .min_width(Size::px(TOOLBAR_PALETTE_CELL_WIDTH))
                    .height(Size::px(TOOLBAR_PALETTE_CELL_HEIGHT))
                    .direction(Direction::Vertical)
                    .cross_align(Alignment::Center)
                    .spacing(TOOLBAR_LABEL_GAP)
                    .child(
                        rect()
                            .height(Size::px(TOOLGROUP.height as f32))
                            .center()
                            .interactive(false)
                            .opacity(if in_bar {
                                TOOLBAR_PALETTE_IN_BAR_OPACITY
                            } else {
                                1.0
                            })
                            .child(view.clone()),
                    )
                    .child(
                        rect()
                            .opacity(if in_bar {
                                TOOLBAR_PALETTE_IN_BAR_LABEL_OPACITY
                            } else {
                                1.0
                            })
                            .child(
                                crate::compact::toolbar_label(label.clone(), true)
                                    .max_lines(2)
                                    .width(Size::px(TOOLBAR_PALETTE_CELL_WIDTH))
                                    .text_align(TextAlign::Center),
                            ),
                    )
            };
            let ghost = ToolbarLook(body(false).into_element()).into_element();
            body(in_bar)
                .maybe(!in_bar, |el| {
                    el.on_pointer_down(move |event: Event<PointerEventData>| {
                        host.press(Dragged::Palette(id), ghost.clone(), &event, origin)
                    })
                })
                .maybe(!is_space(id), |el| {
                    el.a11y_builder(move |node| node.set_toggled(in_bar.into()))
                })
                .with(|el| offered(el, host, Dragged::Palette(id), name, mark))
                .into_element()
        };
        let separator = theme::color(paints.color(&ShapeStyle::Role(Role::Separator)));
        let items = self.allowed.iter().filter_map(|&id| {
            let label = cell_label(&self.toolbar, id)?;
            let view = match is_space(id) {
                true => space_box(id == FLEXIBLE_SPACE, separator),
                false => capsule(item(&self.toolbar, id)?),
            };
            let in_bar = !is_space(id) && arranged.iter().any(|shown| shown == id);
            Some(cell(view, label, in_bar, id))
        });
        // Each cell reports its width, so the rows break as Finder's do whatever an item's view measures.
        let mut widths = use_state(Vec::<f32>::new);
        let cells: Vec<Element> = items
            .enumerate()
            .map(|(index, cell)| {
                rect()
                    .on_sized(move |event: Event<SizedEventData>| {
                        let width = event.area.width();
                        if widths.peek().get(index) != Some(&width) {
                            let mut widths = widths.write();
                            if widths.len() <= index {
                                widths.resize(index + 1, TOOLBAR_PALETTE_CELL_WIDTH);
                            }
                            widths[index] = width;
                        }
                    })
                    .child(cell)
                    .into_element()
            })
            .collect();
        let measured: Vec<f32> = (0..cells.len())
            .map(|index| {
                widths
                    .read()
                    .get(index)
                    .copied()
                    .unwrap_or(TOOLBAR_PALETTE_CELL_WIDTH)
            })
            .collect();
        let defaults: Vec<_> = self
            .toolbar
            .iter()
            .filter_map(|content| match content {
                ToolbarContent::Item(item) if item.shows_by_default => {
                    let label = item.label.clone().or(form_title(item).0)?;
                    let view = rect()
                        .interactive(false)
                        .child(capsule(item))
                        .into_element();
                    Some(crate::compact::toolbar_labeled(view, label, true))
                }
                ToolbarContent::Spacer(spacer) => Some(crate::compact::toolbar_labeled(
                    rect()
                        .height(Size::px(TOOLGROUP.height as f32))
                        .center()
                        .child(space_box(spacer.flexible, separator))
                        .into_element(),
                    if spacer.flexible {
                        text!("toolbar-flexible-space")
                    } else {
                        text!("toolbar-space")
                    }
                    .into(),
                    true,
                )),
                _ => None,
            })
            .collect();
        let default_row = rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(TOOLBAR_PALETTE_ROW_GAP)
            .children(defaults);
        let default_ghost = ToolbarLook(default_row.clone().into_element()).into_element();
        let mut customizing = host.customizing;
        // The sheet adds its own padding around Finder's insets.
        let sheet: crate::styles::SheetStyle = resolve(&Theme::tengen());
        let inset = |finder: f32| (finder - sheet.padding).max(0.0);
        let extra_inset = TOOLBAR_PALETTE_ITEMS_INSET - TOOLBAR_PALETTE_PADDING_X;
        let rows = palette_rows(
            &measured,
            self.width - 2.0 * inset(TOOLBAR_PALETTE_PADDING_X) - 2.0 * extra_inset,
            TOOLBAR_PALETTE_CELL_GAP,
        );
        let last_row = rows.len().saturating_sub(1);
        rect()
            .width(Size::px(self.width))
            .padding(Gaps::new(
                inset(TOOLBAR_PALETTE_PADDING_TOP),
                inset(TOOLBAR_PALETTE_PADDING_X),
                0.0,
                inset(TOOLBAR_PALETTE_PADDING_X),
            ))
            .spacing(TOOLBAR_PALETTE_PADDING_TOP)
            .child(crate::prelude::Text::new(text!("toolbar-palette-drag")))
            .child(ToolbarLook(
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(0.0, extra_inset, 0.0, extra_inset))
                    .spacing(TOOLBAR_PALETTE_ROW_GAP)
                    .children(rows.into_iter().enumerate().map(|(row, range)| {
                        let justified = row != last_row;
                        rect()
                            .width(Size::fill())
                            .direction(Direction::Horizontal)
                            .main_align(if justified {
                                Alignment::SpaceBetween
                            } else {
                                Alignment::Start
                            })
                            .spacing(if justified {
                                0.0
                            } else {
                                TOOLBAR_PALETTE_CELL_GAP
                            })
                            .children(cells[range].iter().cloned())
                            .into_element()
                    }))
                    .into_element(),
            ))
            .child(crate::prelude::Text::new(text!("toolbar-palette-default")))
            .child(ToolbarLook(
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new_all(TOOLBAR_PALETTE_ROW_GAP))
                    .corner_radius(TOOLBAR_PALETTE_ROW_GAP)
                    .background(theme::color(
                        paints.color(&ShapeStyle::Role(Role::ControlBackground)),
                    ))
                    .direction(Direction::Horizontal)
                    .content(Content::flex())
                    .cross_align(Alignment::Center)
                    .spacing(TOOLBAR_PALETTE_ROW_GAP)
                    .on_pointer_down(move |event: Event<PointerEventData>| {
                        host.press(Dragged::DefaultSet, default_ghost.clone(), &event, origin)
                    })
                    .with(|el| {
                        let name = text!("toolbar-palette-default").into();
                        offered(el, host, Dragged::DefaultSet, name, mark)
                    })
                    .child(crate::prelude::Text::new(self.title.clone()).font(HEADLINE))
                    .child(
                        rect()
                            .width(Size::flex(1.0))
                            .direction(Direction::Horizontal)
                            .main_align(Alignment::End)
                            .overflow(freya_core::prelude::Overflow::Clip)
                            .child(default_row),
                    )
                    .into_element(),
            ))
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(HAIRLINE))
                    .background(separator),
            )
            .child(
                rect()
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .content(Content::flex())
                    .spacing(TOOLBAR_PALETTE_ROW_GAP)
                    .child(crate::prelude::Text::new(text!("toolbar-palette-show")))
                    .child(
                        crate::popup_button::PopUpButton::new(
                            text!("toolbar-palette-show"),
                            selection,
                        )
                        .item(text!("toolbar-icon-and-text"))
                        .item(text!("toolbar-icon-only"))
                        .item(text!("toolbar-text-only")),
                    )
                    .child(rect().width(Size::flex(1.0)))
                    .child(
                        crate::controls::Button::new(text!("toolbar-palette-done"))
                            .width(Size::px(TOOLBAR_PALETTE_DONE_WIDTH))
                            .style(crate::styles::ButtonStyle::bordered_prominent)
                            .keyboard_shortcut(crate::app::Shortcut::DEFAULT_ACTION)
                            .on_press(move |_| customizing.set(false)),
                    ),
            )
    }
}

// What the palette offers to a drag, an assistive app presses.
fn offered(
    cell: Rect,
    host: ToolbarHost,
    offer: Dragged,
    name: Cow<'static, str>,
    mark: Option<Dragged>,
) -> Rect {
    cell.a11y_role(match offer {
        Dragged::Palette(id) if !is_space(id) => AccessibilityRole::CheckBox,
        _ => AccessibilityRole::Button,
    })
    .accessibility_label(name)
    .accessibility_element(AccessibilityChildBehavior::Ignore)
    .a11y_builder(|node| node.add_action(AccessibilityAction::Click))
    .on_accessibility_action(move |event: Event<AccessibilityActionEventData>| {
        if event.action == AccessibilityAction::Click {
            host.take(offer)
        }
    })
    .maybe(mark == Some(offer), |el| {
        let color = theme::resolved().focus_ring;
        crate::interaction::ring(el, TOOLBAR_PALETTE_ROW_GAP, color)
    })
}

// The palette's cells and default set draw as the bar does (toolbar metrics), each item enabled on Finder's dark cell
// instead of its glass; Show and OK do not.
#[derive(PartialEq)]
struct ToolbarLook(Element);

impl Component for ToolbarLook {
    fn render(&self) -> impl IntoElement {
        crate::compact::use_toolbar_items(Some(WindowToolbarStyle::Unified));
        use_provide_environment(PalettePicture(true));
        self.0.clone()
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct PalettePicture(pub(crate) bool);

// Finder's palette cell under an item's picture (macOS 27.2 Dark capture, toolbar-customize.md); `None` outside it.
pub(crate) fn palette_cell() -> Option<ctdesign::Rgba> {
    use_environment::<PalettePicture>().0.then(|| {
        crate::styles::per_scheme([
            ctdesign::GLASS_TOOLGROUP_REDUCED_LIGHT,
            ctdesign::TOOLBAR_PALETTE_CELL_DARK,
            ctdesign::TOOLBAR_PALETTE_CELL_DARK,
        ])
    })
}

fn capsule(item: &ToolbarItem) -> Element {
    match item.bare_button {
        true => ToolGroup::new().child(item.view.clone()).into_element(),
        false => item.view.clone(),
    }
}

fn space_box(flexible: bool, ink: Color) -> Element {
    let width = if flexible {
        TOOLBAR_PALETTE_FLEXIBLE_SPACE_WIDTH
    } else {
        TOOLBAR_PALETTE_SPACE
    };
    rect()
        .width(Size::px(width))
        .height(Size::px(TOOLBAR_PALETTE_SPACE))
        .border(Border::new().width(HAIRLINE).fill(ink))
        .maybe_child(flexible.then(|| stretch_glyph(width, ink)))
        .into_element()
}

// Finder's flexible space: a dotted line between two bars, across the box's middle.
fn stretch_glyph(width: f32, ink: Color) -> Rect {
    let inset = TOOLBAR_PALETTE_SPACE / 8.0;
    let bar = || {
        rect()
            .width(Size::px(1.0))
            .height(Size::px(inset * 2.0))
            .background(ink)
    };
    let dots = (0..((width - 4.0 * inset) / 2.0) as usize).map(|_| {
        rect()
            .width(Size::px(1.0))
            .height(Size::px(1.0))
            .background(ink)
            .into_element()
    });
    rect()
        .position(
            Position::new_absolute()
                .left(inset)
                .top(TOOLBAR_PALETTE_SPACE / 2.0 - inset),
        )
        .width(Size::px(width - 2.0 * inset))
        .height(Size::px(inset * 2.0))
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .main_align(Alignment::SpaceBetween)
        .child(bar())
        .children(dots)
        .child(bar())
}

// The palette is its own surface under the bar, Finder's width and as tall as its items need, past a narrower
// window's edges, as Finder's sheet; a popup without a grab, since a sheet would block the bar, which stays live under
// Finder's palette. The window keeps a veil over its content and draws the dragged item where the palette does not lie.
#[derive(PartialEq)]
pub(super) struct CustomizationOverlay {
    pub(super) toolbar: Vec<ToolbarContent>,
    pub(super) allowed: Vec<&'static str>,
    pub(super) title: Cow<'static, str>,
    pub(super) host: ToolbarHost,
    pub(super) bar_height: f32,
}

impl Component for CustomizationOverlay {
    fn render(&self) -> impl IntoElement {
        let (host, bar_height) = (self.host, self.bar_height);
        // A drag on the bar moves an entry while the palette is open, not the window.
        let controls = use_hook(|| {
            let controls = WindowControls::get();
            controls.set_movable(false);
            controls
        });
        use_drop(move || controls.set_movable(true));
        // A sheet holds the keyboard, as AppKit's: Return and Escape answer it, not the view it covers.
        let keys = use_hook(AccessibilityId::new_unique);
        let (platform, covered) = use_hook(|| {
            let platform = Platform::get().current_window();
            let covered = *platform.focused_accessibility_id.peek();
            keys.request_focus();
            (platform, covered)
        });
        // The window may be the one that closes: `request_focus` would look for it and panic.
        use_drop(move || {
            let covered = AccessibilityFocusStrategy::Node(covered);
            platform.send(UserEvent::FocusAccessibilityNode(covered));
        });
        let window = *Platform::get().current_window().root_size.read();
        let content = (
            self.toolbar.clone(),
            self.allowed.clone(),
            self.title.clone(),
        );
        let mut shared = use_hook(|| State::create_global(content.clone()));
        shared.set_if_modified(content);
        let placed = use_hook(|| State::create_global(palette_origin(window.width, bar_height)));
        // The palette's surface reports its height once laid out.
        let height = use_hook(|| State::create_global(TOOLBAR_PALETTE_SHEET_HEIGHT));
        let spec = palette_spec(window.width, bar_height, *height.read());
        let popups = use_hook(Popups::get);
        let popup = use_hook({
            let (popups, spec) = (popups.clone(), spec.clone());
            move || {
                popups.open(
                    spec,
                    AppComponent::from(move || PalettePopup {
                        shared,
                        host,
                        origin: placed,
                        height,
                    }),
                )
            }
        });
        let shown = use_hook(|| Rc::new(Cell::new((spec.anchor_rect, spec.size))));
        if shown.get() != (spec.anchor_rect, spec.size) {
            shown.set((spec.anchor_rect, spec.size));
            popups.reposition(popup, spec);
        }
        let (mut drag, mut mark) = (host.drag, host.mark);
        use_drop(move || {
            popups.close(popup);
            // The bar may be going too, with its state.
            if let (Some(mut drag), Some(mut mark)) = (drag.try_write(), mark.try_write()) {
                (*drag, *mark) = (None, None);
            }
        });
        let mut customizing = host.customizing;
        let toolbar = self.toolbar.clone();
        let palette: Vec<_> = self
            .allowed
            .iter()
            .filter(|id| cell_label(&toolbar, id).is_some())
            .map(|id| Dragged::Palette(id))
            .chain([Dragged::DefaultSet])
            .collect();
        let marked = match *mark.read() {
            Some(Dragged::Palette(id)) => cell_label(&toolbar, id),
            Some(Dragged::Bar(at)) => host
                .arranged()
                .get(at)
                .and_then(|id| cell_label(&toolbar, id)),
            Some(Dragged::DefaultSet) => Some(text!("toolbar-palette-default").into()),
            None => None,
        };
        rect()
            .position(Position::new_global().top(bar_height).left(0.0))
            .width(Size::px(window.width))
            .height(Size::px((window.height - bar_height).max(0.0)))
            .layer(Layer::Overlay)
            .on_pointer_down(|event: Event<PointerEventData>| event.stop_propagation())
            .on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation())
            .on_secondary_down(|event: Event<PressEventData>| event.stop_propagation())
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                if !pointer_left(event.global_location()) {
                    host.drag_to(event.global_location(), bar_height)
                }
            })
            .on_global_pointer_up(move |_| host.drop())
            // The palette takes no keys without a grab: its window answers its OK.
            .a11y_id(keys)
            .a11y_focusable(true)
            .a11y_role(AccessibilityRole::Group)
            // The focus stays here while the mark moves, so its name is what a screen reader says.
            .a11y_builder(|node| node.set_live(accesskit::Live::Polite))
            .map(marked, |el, name| el.accessibility_label(name))
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let shortcut = Modifiers::CONTROL | Modifiers::META;
                if event.modifiers.intersects(shortcut) {
                    return;
                }
                event.stop_propagation();
                // Without prevent_default Freya also moves the focus, on Tab and the arrows.
                event.prevent_default();
                let held = drag.peek().is_some();
                match &event.key {
                    Key::Named(NamedKey::Escape) if held => drag.set(None),
                    Key::Named(NamedKey::Enter | NamedKey::Escape) => customizing.set(false),
                    _ if held => {}
                    key => host.keyed(key, event.modifiers, &toolbar, &palette),
                }
            })
            .child(crate::platform::backdrop::Declared::filled_layer())
            .child(DragGhost {
                host,
                origin: (0.0, bar_height),
            })
    }
}

#[derive(PartialEq)]
struct PalettePopup {
    shared: State<(Vec<ToolbarContent>, Vec<&'static str>, Cow<'static, str>)>,
    host: ToolbarHost,
    // The popup's top left in the bar's window, where a drag over the bar is measured.
    origin: State<(f32, f32)>,
    height: State<f32>,
}

impl Component for PalettePopup {
    fn render(&self) -> impl IntoElement {
        let host = self.host;
        let (toolbar, allowed, title) = self.shared.read().clone();
        let (origin, mut placed) = (*self.origin.read(), self.origin);
        let handle = use_hook(PopupHandle::get);
        let mut height = self.height;
        let mut sheet: crate::styles::SheetStyle = resolve(&Theme::tengen());
        // Finder's sheet is lighter than the popover material the system draws under it, measured over the same window.
        if crate::platform::PopupMaterials::get()
            && *sheet.background.resolve(ControlState::default())
                == ShapeStyle::Role(Role::WindowBackground)
        {
            sheet.background = StateValue::new(crate::styles::per_scheme([
                ShapeStyle::Clear,
                ShapeStyle::Color(ctdesign::TOOLBAR_PALETTE_VEIL_DARK),
                ShapeStyle::Color(ctdesign::TOOLBAR_PALETTE_VEIL_DARK),
            ]));
        }
        let palette = CustomizationPalette {
            toolbar,
            allowed,
            title,
            host,
            width: TOOLBAR_PALETTE_SHEET_WIDTH - 2.0 * sheet.padding,
            origin,
        };
        // Where the platform draws the sheet's material (`PopupSpec::sheet`) or frames the popup, the palette lies on it.
        let native = try_consume_root_context::<crate::platform::backdrop::NativeSheets>()
            .is_some_and(|sheets| sheets.0)
            || crate::platform::SystemPopupFrames::get();
        let surface = if native {
            rect()
                .padding(Gaps::new_all(sheet.padding))
                .corner_radius(
                    sheet
                        .shape
                        .corner_radius(0.0, 0.0, LayoutDirection::LeftToRight),
                )
                .painted(&Paints::current(ControlState::default()), &sheet.background)
                .child(palette)
                .into_element()
        } else {
            crate::sheet::sheet_panel(palette, &sheet)
        };
        rect()
            .expanded()
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let at = event.global_location();
                if pointer_left(at) {
                    return;
                }
                // The system may slide the palette to keep it on screen, as Finder moves its window for its sheet.
                let (x, y) = handle.placed();
                let origin = (x as f32, y as f32);
                placed.set_if_modified(origin);
                let in_window =
                    CursorPoint::new(at.x + f64::from(origin.0), at.y + f64::from(origin.1));
                host.drag_to(in_window, origin.1)
            })
            .on_global_pointer_up(move |_| host.drop())
            .child(crate::environment::EnvironmentScope::new(
                crate::glass::DrawnGlass(true),
                rect()
                    .on_sized(move |event: Event<SizedEventData>| {
                        height.set_if_modified(event.area.height().ceil())
                    })
                    .child(surface),
            ))
            .child(DragGhost { host, origin })
    }
}

// The dragged item under the pointer, in a surface whose top left lies at `origin` in the bar's window; only it
// follows each move of the pointer.
#[derive(PartialEq)]
struct DragGhost {
    host: ToolbarHost,
    origin: (f32, f32),
}

impl Component for DragGhost {
    fn render(&self) -> impl IntoElement {
        let origin = self.origin;
        let at = *self.host.pointer.read();
        let drag = self.host.drag.read().clone().filter(|drag| drag.started);
        rect()
            .position(Position::new_absolute().top(0.0).left(0.0))
            .maybe_child(drag.map(|drag| {
                crate::environment::EnvironmentScope::new(
                    crate::glass::DrawnGlass(true),
                    rect()
                        .position(
                            Position::new_absolute()
                                .left((at.x - drag.grab.x) as f32 - origin.0)
                                .top((at.y - drag.grab.y) as f32 - origin.1),
                        )
                        .interactive(false)
                        .child(drag.ghost),
                )
            }))
    }
}

// Both backends report the pointer leaving a view as a move to (-1, -1): macOS on `mouseExited:`, which a drag out of
// the palette sends, Wayland on `wl_pointer.leave`. It is no place for a drop.
fn pointer_left(at: CursorPoint) -> bool {
    at == CursorPoint::new(-1.0, -1.0)
}

// The palette's top left in the bar's window: centred under the bar at Finder's width, past the window's edges when
// the window is narrower, as Finder's sheet.
fn palette_origin(window_width: f32, bar_height: f32) -> (f32, f32) {
    (
        (window_width - TOOLBAR_PALETTE_SHEET_WIDTH) / 2.0,
        bar_height,
    )
}

// xdg_positioner's terms for `palette_origin`: the top middle of the bar's bottom edge, the palette hanging below it.
fn palette_spec(window_width: f32, bar_height: f32, height: f32) -> PopupSpec {
    PopupSpec {
        anchor_rect: (
            0,
            bar_height.round() as i32,
            window_width.round().max(1.0) as u32,
            1,
        ),
        anchor: PopupAnchor::Top,
        gravity: PopupGravity::Bottom,
        size: (
            TOOLBAR_PALETTE_SHEET_WIDTH as u32,
            height.ceil().max(1.0) as u32,
        ),
        sheet: true,
        control_center: false,
        search_suggestions: false,
        constraint_adjustment: PopupConstraintAdjustment {
            slide_x: true,
            ..PopupConstraintAdjustment::default()
        },
        ..PopupSpec::default()
    }
}

// The bar while the palette is open: every arranged entry, spaces drawn as boxes, can be dragged along or off the bar
// and reports where it sits, so a drag over the bar knows where it would land.
pub(super) fn editable(
    toolbar: &[ToolbarContent],
    host: ToolbarHost,
    separator: Color,
) -> Vec<ToolbarContent> {
    let (shown, placeholder) = host.shown();
    let mark = *host.mark.read();
    let fixed = toolbar
        .iter()
        .filter(|content| matches!(content, ToolbarContent::Item(item) if item.id.is_none()))
        .cloned();
    let entries = shown.iter().enumerate().filter_map(|(at, id)| {
        let item = match id.as_str() {
            SPACE | FLEXIBLE_SPACE => ToolbarItem::new(
                ToolbarItemPlacement::Automatic,
                space_box(id == FLEXIBLE_SPACE, separator),
            ),
            id => item(toolbar, id)?.clone(),
        };
        let ghost = ToolbarLook(capsule(&item)).into_element();
        let held = placeholder == Some(at);
        let marked = mark == Some(Dragged::Bar(at));
        // The item's view or, where the bar lacks room, its collapsed form.
        let entry = |view: &Element| {
            let mut slots = host.slots;
            let ghost = ghost.clone();
            rect()
                // A new index remounts the entry, so it reports where it sits for that index.
                .key((at, id.clone()))
                .on_sized(move |event: Event<SizedEventData>| {
                    let mut slots = slots.write();
                    if slots.len() <= at {
                        slots.resize(at + 1, None);
                    }
                    slots[at] = Some((event.area.min_x(), event.area.max_x()));
                })
                .on_pointer_down(move |event: Event<PointerEventData>| {
                    event.stop_propagation();
                    host.press(Dragged::Bar(at), ghost.clone(), &event, (0.0, 0.0));
                })
                // The bar moves its window from a press on it; a press on an entry drags the entry.
                .on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation())
                .maybe(held, |el| el.opacity(0.0))
                .maybe(marked, |el| {
                    let color = theme::resolved().focus_ring;
                    crate::interaction::ring(el, TOOLGROUP.height as f32 / 2.0, color)
                })
                .child(rect().interactive(false).child(view.clone()))
                .into_element()
        };
        Some(ToolbarContent::from(ToolbarItem {
            bare_button: item.bare_button && !held,
            collapsed: item.collapsed.as_ref().map(entry),
            ..item.clone().with_view(entry(&item.view))
        }))
    });
    fixed.chain(entries).collect()
}

/// AppKit's `NSToolbar.runCustomizationPalette(_:)`: opens the Customize Toolbar palette of the window's
/// `Titlebar::toolbar_id` bar, as View ▸ Customize Toolbar… does.
pub fn run_customization_palette() {
    if let Some(mut customizing) = ACTIVE_TOOLBAR.get()
        && let Some(mut presented) = customizing.try_write()
    {
        *presented = true;
    }
}

thread_local! {
    // The active window's customizable bar: a menu command runs outside any window's context.
    static ACTIVE_TOOLBAR: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

// The window's customizable toolbar, for the parts of the bar other views draw: the sidebar's strip opens its menu
// and moves down with it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ToolbarHost {
    id: &'static str,
    toolbars: State<BTreeMap<String, ToolbarConfig>>,
    pub(super) customizing: State<bool>,
    defaults: State<Vec<String>>,
    drag: State<Option<ToolbarDrag>>,
    // The keyboard's place while the palette is open: the bar's window has the keys, so it marks for both surfaces.
    mark: State<Option<Dragged>>,
    // The pointer during a drag, in the bar's window: only the dragged item's picture follows each move.
    pointer: State<CursorPoint>,
    // Each shown bar entry's left and right edge in the window while the palette is open.
    slots: State<Vec<Option<(f32, f32)>>>,
}

#[derive(Clone, PartialEq)]
struct ToolbarDrag {
    dragged: Dragged,
    ghost: Element,
    // Where the press began, in window points, and the pointer inside the ghost.
    from: CursorPoint,
    grab: CursorPoint,
    started: bool,
    // The drop index while the pointer is over the bar.
    over: Option<usize>,
    // The other bar entries' middles as the press found them: the bar parting under the drag does not move a drop.
    slots: Vec<(f32, f32)>,
}

impl ToolbarDrag {
    // The bar entry that holds the dragged item's place while it hangs over the bar.
    fn placeholder(&self) -> Option<usize> {
        self.over.filter(|_| self.dragged != Dragged::DefaultSet)
    }
}

impl ToolbarHost {
    pub(crate) fn mode(self) -> ToolbarDisplayMode {
        self.toolbars
            .read()
            .get(self.id)
            .map(|config| config.display_mode)
            .unwrap_or_default()
    }

    pub(super) fn items(self) -> Option<Vec<String>> {
        self.toolbars.read().get(self.id)?.items.clone()
    }

    fn set_items(mut self, items: Vec<String>) {
        self.toolbars
            .write()
            .entry(self.id.to_string())
            .or_default()
            .items = Some(items);
    }

    fn set_mode(mut self, mode: ToolbarDisplayMode) {
        self.toolbars
            .write()
            .entry(self.id.to_string())
            .or_default()
            .display_mode = mode;
    }

    // The user's arrangement, or the default set the bar shows until the first change.
    fn arranged(self) -> Vec<String> {
        self.items().unwrap_or_else(|| self.defaults.peek().clone())
    }

    // The bar as the palette shows it: the arrangement a drop at the pointer would leave, and the dragged entry's place.
    fn shown(self) -> (Vec<String>, Option<usize>) {
        match self.drag.read().as_ref() {
            Some(drag) => self.shown_for(drag),
            None => (self.arranged(), None),
        }
    }

    // `origin` is the pressed surface's top left in the bar's window.
    fn press(
        self,
        dragged: Dragged,
        ghost: Element,
        event: &Event<PointerEventData>,
        origin: (f32, f32),
    ) {
        if event.is_primary() {
            let at = event.global_location();
            let at = CursorPoint::new(at.x + f64::from(origin.0), at.y + f64::from(origin.1));
            let shown = self.arranged().len();
            let measured = self.slots.peek();
            let slots = (0..shown)
                .filter(|index| dragged != Dragged::Bar(*index))
                // An entry the bar does not show, in its overflow menu, lies past any pointer.
                .map(|index| {
                    measured
                        .get(index)
                        .copied()
                        .flatten()
                        .unwrap_or((f32::INFINITY, f32::INFINITY))
                })
                .collect();
            let mut drag = self.drag;
            drag.set(Some(ToolbarDrag {
                dragged,
                ghost,
                from: at,
                grab: event.element_location(),
                started: false,
                over: None,
                slots,
            }));
        }
    }

    // The bar takes the drag only when the drop index changes; the picture follows every move.
    fn drag_to(self, at: CursorPoint, bar_height: f32) {
        let Some(current) = self.drag.peek().clone() else {
            return;
        };
        if !current.started && (at - current.from).length() as f32 <= DRAG.threshold {
            return;
        }
        let mut pointer = self.pointer;
        pointer.set(at);
        let over = (at.y >= 0.0 && (at.y as f32) < bar_height)
            .then(|| drop_index(&current.slots, at.x as f32));
        if !current.started || over != current.over {
            let mut drag = self.drag;
            drag.set(Some(ToolbarDrag {
                started: true,
                over,
                ..current
            }));
        }
    }

    fn shown_for(self, drag: &ToolbarDrag) -> (Vec<String>, Option<usize>) {
        if !drag.started {
            return (self.arranged(), None);
        }
        (
            dropped(
                &self.arranged(),
                &self.defaults.peek(),
                drag.dragged,
                drag.over,
            ),
            drag.placeholder(),
        )
    }

    fn drop(self) {
        let mut drag = self.drag;
        let Some(current) = drag.peek().clone() else {
            return;
        };
        drag.set(None);
        if current.started {
            self.set_items(dropped(
                &self.arranged(),
                &self.defaults.peek(),
                current.dragged,
                current.over,
            ));
        }
    }

    // A press on what the palette offers: an item goes to the bar's end or leaves the bar, a space is added, and the
    // default set is restored.
    fn take(self, offer: Dragged) {
        let arranged = self.arranged();
        let end = arranged.len();
        let in_bar = |id| (!is_space(id)).then(|| arranged.iter().position(|kept| kept == id));
        let (dragged, at) = match offer {
            Dragged::Bar(_) => return,
            Dragged::Palette(id) => match in_bar(id).flatten() {
                Some(from) => (Dragged::Bar(from), None),
                None => (offer, Some(end)),
            },
            Dragged::DefaultSet => (offer, Some(end)),
        };
        self.set_items(dropped(&arranged, &self.defaults.peek(), dragged, at));
    }

    // The keys of ARIA's rearrangeable listbox (www.w3.org/WAI/ARIA/apg/patterns/listbox/examples/listbox-rearrangeable):
    // arrows move the mark, with Option or Alt they move the bar's entry, Delete removes it and Space takes a cell.
    fn keyed(
        self,
        key: &Key,
        modifiers: Modifiers,
        toolbar: &[ToolbarContent],
        palette: &[Dragged],
    ) {
        let mut mark = self.mark;
        let bar = |arranged: &[String]| -> Vec<Dragged> {
            (0..arranged.len())
                .filter(|&at| is_space(&arranged[at]) || item(toolbar, &arranged[at]).is_some())
                .map(Dragged::Bar)
                .collect()
        };
        let arranged = self.arranged();
        let entries = bar(&arranged);
        // The pointer may have taken the marked entry off the bar.
        let marked = (*mark.peek())
            .filter(|mark| !matches!(mark, Dragged::Bar(_)) || entries.contains(mark));
        let next = |key| marked_by(key, marked, &entries, palette);
        match (key, marked) {
            (Key::Character(typed), Some(offer)) if typed == " " => self.take(offer),
            (Key::Named(NamedKey::Delete | NamedKey::Backspace), Some(from @ Dragged::Bar(_))) => {
                let kept = dropped(&arranged, &[], from, None);
                let left = bar(&kept);
                mark.set(match left.contains(&from) {
                    true => Some(from),
                    false => left.last().copied(),
                });
                self.set_items(kept);
            }
            (
                Key::Named(key @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)),
                Some(from @ Dragged::Bar(_)),
            ) if modifiers.contains(Modifiers::ALT) => {
                if let Some(to @ Dragged::Bar(at)) = next(*key).filter(|to| *to != from) {
                    self.set_items(dropped(&arranged, &[], from, Some(at)));
                    mark.set(Some(to));
                }
            }
            (Key::Named(key), _) => mark.set_if_modified(next(*key)),
            _ => {}
        }
    }

    pub(crate) fn attach(self, element: Rect) -> Rect {
        element.context_menu(display_menu(self.mode()), move |chosen: String| {
            self.choose(&chosen)
        })
    }

    pub(super) fn attach_item(self, element: Rect, id: &'static str) -> Rect {
        let items = item_menu(self.mode());
        element.context_menu(items, move |chosen: String| match chosen == REMOVE_ITEM {
            true => self.set_items(
                self.arranged()
                    .into_iter()
                    .filter(|kept| kept != id)
                    .collect(),
            ),
            false => self.choose(&chosen),
        })
    }

    fn choose(self, chosen: &str) {
        let mut customizing = self.customizing;
        if chosen == "toolbar-customize" {
            customizing.set(true);
        } else if let Some(&(_, mode)) = DISPLAY_MODES.iter().find(|(item, _)| *item == chosen) {
            self.set_mode(mode);
        }
    }
}

pub(super) fn use_toolbar_host(
    id: Option<&'static str>,
    toolbar: &[ToolbarContent],
    active: bool,
) -> Option<ToolbarHost> {
    let toolbars = use_app_storage("toolbars", BTreeMap::<String, ToolbarConfig>::new());
    let mut host_slot = use_hook(|| {
        try_consume_root_context::<State<Option<ToolbarHost>>>()
            .unwrap_or_else(|| provide_root_context(State::create_global(None)))
    });
    let customizing = use_state(|| false);
    let mut defaults = use_state(Vec::new);
    defaults.set_if_modified(default_ids(toolbar));
    let drag = use_state(|| None);
    let mark = use_state(|| None);
    let pointer = use_state(CursorPoint::default);
    let slots = use_state(Vec::new);
    let host = id.map(|id| ToolbarHost {
        id,
        toolbars,
        customizing,
        defaults,
        drag,
        mark,
        pointer,
        slots,
    });
    // A second bar of the window leaves the customizable one in its place.
    let is_own = host_slot
        .peek()
        .is_none_or(|kept| kept.customizing == customizing);
    if host.is_some() || is_own {
        host_slot.set_if_modified(host);
    }
    if active {
        ACTIVE_TOOLBAR.set((*host_slot.peek()).map(|host| host.customizing));
    }
    use_drop(move || {
        if host_slot
            .peek()
            .is_some_and(|kept| kept.customizing == customizing)
        {
            host_slot.set(None);
        }
    });
    host
}

pub(crate) fn toolbar_host() -> Option<ToolbarHost> {
    try_consume_root_context::<State<Option<ToolbarHost>>>().and_then(|host| *host.read())
}

const REMOVE_ITEM: &str = "toolbar-remove-item";

// AppKit's menu on a customizable item: Remove Item, then the bar's own menu.
fn item_menu(mode: ToolbarDisplayMode) -> Vec<MenuItem> {
    [
        MenuItem::action(REMOVE_ITEM, text!("toolbar-remove-item")),
        MenuItem::Separator,
    ]
    .into_iter()
    .chain(display_menu(mode))
    .collect()
}

const DISPLAY_MODES: [(&str, ToolbarDisplayMode); 3] = [
    ("toolbar-icon-and-text", ToolbarDisplayMode::IconAndLabel),
    ("toolbar-icon-only", ToolbarDisplayMode::IconOnly),
    ("toolbar-text-only", ToolbarDisplayMode::LabelOnly),
];

// The bar's context menu, the same anywhere on it, as Finder's (macOS 27.2): the modes, then Customize Toolbar.
fn display_menu(mode: ToolbarDisplayMode) -> Vec<MenuItem> {
    let labels = [
        text!("toolbar-icon-and-text"),
        text!("toolbar-icon-only"),
        text!("toolbar-text-only"),
    ];
    DISPLAY_MODES
        .iter()
        .zip(labels)
        .map(|(&(id, shown), label)| {
            MenuItem::action(id, label).with_check(CheckState::Checkbox(shown == mode))
        })
        .chain([
            MenuItem::Separator,
            MenuItem::action("toolbar-customize", text!("toolbar-customize")),
        ])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(toolbar: &[ToolbarContent]) -> Vec<String> {
        toolbar
            .iter()
            .map(|content| match content {
                ToolbarContent::Item(item) => item.id.unwrap_or("fixed").to_string(),
                ToolbarContent::Spacer(spacer) if spacer.flexible => FLEXIBLE_SPACE.to_string(),
                ToolbarContent::Spacer(_) => SPACE.to_string(),
            })
            .collect()
    }

    fn declared() -> Vec<ToolbarContent> {
        let item = |id: Option<&'static str>, shown: bool| {
            let item = ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, rect())
                .shows_by_default(shown);
            ToolbarContent::from(match id {
                Some(id) => item.id(id),
                None => item,
            })
        };
        vec![
            item(Some("back"), true),
            item(None, true),
            item(Some("view"), true),
            item(Some("new-folder"), false),
            item(Some("search"), true),
        ]
    }

    // A window with a customizable bar, or a plain one, that is active once shown.
    fn shown(customizable: bool) -> freya_testing::TestingRunner {
        let options = crate::platform::WindowOptions::new("Fotos", "fotos");
        let (controls, timers) = WindowControls::detached(&options);
        let (ping, _) = crate::platform::calloop::ping::make_ping().expect("a ping");
        let popups = Popups {
            queue: Rc::default(),
            ping,
            next_id: Rc::default(),
            last_serial: Rc::default(),
            owner: crate::platform::ObjectId::null(),
            current: None,
            placed: Rc::default(),
            scroll_shift: Rc::default(),
            glass_luma: State::create_global(None),
        };
        let bar = move || {
            let bar = crate::titlebar::Titlebar::new().title("Fotos");
            match customizable {
                true => ["back", "view", "search"].into_iter().fold(
                    bar.toolbar_id("fotos"),
                    |bar, id| {
                        let view = rect().width(Size::px(40.0)).height(Size::px(30.0));
                        let view = view.a11y_focusable(true);
                        bar.toolbar(
                            ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view)
                                .id(id)
                                .label(id),
                        )
                    },
                ),
                false => bar,
            }
        };
        let (mut window, ()) = freya_testing::TestingRunner::new(
            bar,
            torin::prelude::Size2D::new(600.0, 400.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
                runner.provide_root_context(move || popups);
            },
            1.0,
        );
        settle(&mut window);
        window
    }

    fn settle(window: &mut freya_testing::TestingRunner) {
        for _ in 0..4 {
            window.sync_and_update();
        }
    }

    fn host(window: &freya_testing::TestingRunner) -> ToolbarHost {
        window
            .run_in(toolbar_host)
            .expect("the window's customizable bar")
    }

    #[test]
    fn customize_toolbar_does_nothing_once_a_window_without_a_customizable_bar_is_active() {
        let customizable = shown(true);
        assert!(ACTIVE_TOOLBAR.get() == Some(host(&customizable).customizing));
        let _plain = shown(false);
        run_customization_palette();
        assert!(!*host(&customizable).customizing.peek());
    }

    #[test]
    fn a_drag_cut_short_by_escape_or_by_closing_the_palette_changes_nothing_later() {
        let whole = ["back", "view", "search"];
        let mut window = shown(true);
        let host = host(&window);
        window.run_in(run_customization_palette);
        settle(&mut window);
        let entry = host.slots.peek()[0].expect("the first entry's place");
        let at = f64::from(entry.0 + entry.1) / 2.0;
        window.press_cursor((at, 26.0));
        window.move_cursor((at, 300.0));
        window.press_key(Key::Named(NamedKey::Escape));
        settle(&mut window);
        window.release_cursor((at, 300.0));
        settle(&mut window);
        assert_eq!(window.run_in(|| host.arranged()), whole);
        assert!(*host.customizing.peek());
        window.press_cursor((at, 26.0));
        window.move_cursor((at, 300.0));
        window.press_key(Key::Named(NamedKey::Enter));
        settle(&mut window);
        assert!(!*host.customizing.peek());
        window.run_in(run_customization_palette);
        settle(&mut window);
        window.release_cursor((at, 300.0));
        settle(&mut window);
        assert_eq!(window.run_in(|| host.arranged()), whole);
    }

    #[test]
    fn the_keyboard_adds_moves_and_removes_items_while_the_palette_is_open() {
        let mut window = shown(true);
        let host = host(&window);
        window.run_in(run_customization_palette);
        settle(&mut window);
        let mut after = |modifiers: Modifiers, key: Key| {
            window.send_event(freya_core::integration::PlatformEvent::Keyboard {
                name: freya_core::integration::KeyboardEventName::KeyDown,
                key,
                code: Code::Unidentified,
                modifiers,
            });
            settle(&mut window);
            window.run_in(|| host.arranged()).join(" ")
        };
        let plain = Modifiers::empty();
        let named = Key::Named;
        let space = || Key::Character(" ".into());
        assert_eq!(after(plain, named(NamedKey::ArrowUp)), "back view search");
        assert_eq!(after(plain, named(NamedKey::Tab)), "back view search");
        assert_eq!(
            after(Modifiers::ALT, named(NamedKey::ArrowRight)),
            "view back search"
        );
        assert_eq!(after(plain, named(NamedKey::Backspace)), "view search");
        assert_eq!(after(plain, named(NamedKey::ArrowDown)), "view search");
        assert_eq!(after(plain, space()), "view search back");
        assert_eq!(after(plain, space()), "view search");
        assert_eq!(after(plain, named(NamedKey::End)), "view search");
        assert_eq!(after(plain, space()), "back view search");
        assert!(*host.customizing.peek());
        after(plain, named(NamedKey::Escape));
        assert!(!*host.customizing.peek());
    }

    #[test]
    fn an_assistive_press_on_a_cell_adds_its_item_or_removes_it() {
        let window = shown(true);
        let host = host(&window);
        let take = |offer| {
            window.run_in(|| host.take(offer));
            window.run_in(|| host.arranged()).join(" ")
        };
        assert_eq!(take(Dragged::Palette("view")), "back search");
        assert_eq!(take(Dragged::Palette("view")), "back search view");
        assert_eq!(take(Dragged::Palette(SPACE)), "back search view space");
        assert_eq!(take(Dragged::DefaultSet), "back view search");
    }

    #[test]
    fn an_items_menu_starts_with_remove_item_above_the_bars_menu() {
        let menu = item_menu(ToolbarDisplayMode::IconOnly);
        assert!(matches!(&menu[0], MenuItem::Action { id, .. } if id == REMOVE_ITEM));
        assert_eq!(menu[1], MenuItem::Separator);
        assert_eq!(menu[2..], display_menu(ToolbarDisplayMode::IconOnly)[..]);
    }

    #[test]
    fn the_default_set_leaves_out_items_that_do_not_show_by_default() {
        assert_eq!(
            ids(&configured(&declared(), None)),
            ["back", "fixed", "view", "search"]
        );
        assert_eq!(default_ids(&declared()), ["back", "view", "search"]);
    }

    #[test]
    fn an_arrangement_keeps_fixed_items_first_then_the_users_order() {
        let arranged = ["search", "space", "new-folder", "gone", "back"].map(String::from);
        assert_eq!(
            ids(&configured(&declared(), Some(&arranged))),
            ["fixed", "search", "space", "new-folder", "back"]
        );
    }

    #[test]
    fn the_palette_keeps_finders_size_under_the_bar_past_a_narrow_window() {
        for (width, left) in [(1100.0, 15.5), (700.0, -184.5), (1400.0, 165.5)] {
            assert_eq!(palette_origin(width, 52.0), (left, 52.0));
            let spec = palette_spec(width, 52.0, 419.4);
            assert_eq!(spec.size, (1069, 420));
            assert!(!spec.grab && spec.sheet);
            // xdg_positioner: the anchor's top middle, the palette centred below it.
            let (x, y, w, _) = spec.anchor_rect;
            assert_eq!(
                (x as f32 + w as f32 / 2.0 - 1069.0 / 2.0, y as f32),
                (left, 52.0)
            );
        }
    }

    #[test]
    fn palette_rows_break_as_finders() {
        // Finder's palette at macOS 27.2: View 160 wide, Search 120, the rest 100, in 953 with 4 between.
        let mut widths = [100.0; 21];
        widths[3] = 160.0;
        widths[13] = 120.0;
        assert_eq!(palette_rows(&widths, 953.0, 4.0), [0..8, 8..17, 17..21]);
        assert_eq!(palette_rows(&[300.0, 300.0], 200.0, 4.0), [0..1, 1..2]);
        assert!(palette_rows(&[], 953.0, 4.0).is_empty());
    }

    #[test]
    fn a_drop_lands_after_each_entry_whose_middle_is_left_of_the_pointer() {
        let slots = [(0.0, 40.0), (50.0, 90.0), (100.0, 140.0)];
        assert_eq!(drop_index(&slots, -5.0), 0);
        assert_eq!(drop_index(&slots, 21.0), 1);
        assert_eq!(drop_index(&slots, 69.0), 1);
        assert_eq!(drop_index(&slots, 71.0), 2);
        assert_eq!(drop_index(&slots, 500.0), 3);
        assert_eq!(drop_index(&[], 10.0), 0);
        let overflowed = (f32::INFINITY, f32::INFINITY);
        assert_eq!(drop_index(&[(0.0, 40.0), overflowed], 500.0), 1);
    }

    #[test]
    fn drags_insert_move_remove_and_restore_as_finders_palette() {
        let items = ["a", "b", "c"].map(String::from);
        let defaults = ["d", SPACE, "e"].map(String::from);
        let drop = |dragged, at| dropped(&items, &defaults, dragged, at);
        assert_eq!(drop(Dragged::Palette("x"), Some(1)), ["a", "x", "b", "c"]);
        assert_eq!(drop(Dragged::Palette("x"), Some(9)), ["a", "b", "c", "x"]);
        assert_eq!(drop(Dragged::Palette("x"), None), items);
        assert_eq!(
            drop(Dragged::Palette(SPACE), Some(0)),
            [SPACE, "a", "b", "c"]
        );
        assert_eq!(drop(Dragged::Bar(0), Some(2)), ["b", "c", "a"]);
        assert_eq!(drop(Dragged::Bar(2), Some(0)), ["c", "a", "b"]);
        assert_eq!(drop(Dragged::Bar(1), Some(1)), items);
        assert_eq!(drop(Dragged::Bar(1), None), ["a", "c"]);
        assert_eq!(drop(Dragged::Bar(7), None), items);
        assert_eq!(drop(Dragged::DefaultSet, Some(3)), defaults);
        assert_eq!(drop(Dragged::DefaultSet, None), items);
    }
}
