use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ctdesign::{DISCLOSURE, DRAG, Rgba, TABLE, TAG_DOTS};
use freya_core::prelude::*;
use ragnarok::CursorPoint;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

use crate::adornments::TagDots;
use crate::animation::use_animated;
use crate::context_menu::open_context_menu;
use crate::controlled::use_kept;
use crate::disclosure::drawer;
use crate::drag::{DragPayload, DragPicture, DragTile, StartDrag};
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::fonts::measure_face;
use crate::interaction::{track_modifiers, use_held_modifiers, use_interaction};
use crate::menu::{MenuItem, truncate_middle};
use crate::scroll::{IdentityModifiers, ScrollPosition, ScrollView, use_scroll_controller};
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    ControlState, Edge, LayoutDirection, OutlineViewStyle, Paints, ShapeStyle, StateValue, Theme,
    resolve,
};
use crate::symbol::{Image, Symbol, stroked_symbol, symbol};
use crate::views::list_base::{
    FieldEditor, drag_picture, rename_after_pause, rename_press, select, tab_select, type_select,
    type_select_prefix, use_chosen, use_still_pointer, widest,
};
use crate::views::table::row_divider;

#[derive(Clone, PartialEq)]
pub struct TreeNode {
    pub title: Cow<'static, str>,
    pub icon: Option<Image>,
    pub expanded: bool,
    pub expandable: bool,
    pub children: Vec<TreeNode>,
    pub tag_dots: Vec<(Rgba, Rgba)>,
}

impl TreeNode {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            expanded: false,
            expandable: false,
            children: Vec::new(),
            tag_dots: Vec::new(),
        }
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn icon(mut self, icon: Image) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Marks a node that has children before they are known, as an empty or unread folder.
    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    fn has_children(&self) -> bool {
        self.expandable || !self.children.is_empty()
    }

    pub fn child(mut self, child: TreeNode) -> Self {
        self.children.push(child);
        self
    }

    /// Finder's tag dots at the end of a `Browser` row, before its chevron (`TagDots`).
    pub fn tag_dots(mut self, dots: Vec<(Rgba, Rgba)>) -> Self {
        self.tag_dots = dots;
        self
    }
}

pub fn visible_rows(
    nodes: &[TreeNode],
    expanded: &HashSet<Vec<usize>>,
) -> Vec<(Vec<usize>, usize)> {
    fn walk(
        nodes: &[TreeNode],
        prefix: &[usize],
        expanded: &HashSet<Vec<usize>>,
        rows: &mut Vec<(Vec<usize>, usize)>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            let mut path = prefix.to_vec();
            path.push(index);
            rows.push((path.clone(), prefix.len()));
            if expanded.contains(&path) {
                walk(&node.children, &path, expanded, rows);
            }
        }
    }
    let mut rows = Vec::new();
    walk(nodes, &[], expanded, &mut rows);
    rows
}

fn open_paths(nodes: &[TreeNode]) -> HashSet<Vec<usize>> {
    fn walk(nodes: &[TreeNode], prefix: &[usize], open: &mut HashSet<Vec<usize>>) {
        for (index, node) in nodes.iter().enumerate() {
            let mut path = prefix.to_vec();
            path.push(index);
            if node.expanded {
                open.insert(path.clone());
            }
            walk(&node.children, &path, open);
        }
    }
    let mut open = HashSet::new();
    walk(nodes, &[], &mut open);
    open
}

fn selection_mask(paths: &[Vec<usize>], selection: &[Vec<usize>]) -> Vec<bool> {
    let selected: HashSet<&Vec<usize>> = selection.iter().collect();
    paths.iter().map(|path| selected.contains(path)).collect()
}

fn node_at<'a>(nodes: &'a [TreeNode], path: &[usize]) -> Option<&'a TreeNode> {
    let (first, rest) = path.split_first()?;
    let node = nodes.get(*first)?;
    if rest.is_empty() {
        Some(node)
    } else {
        node_at(&node.children, rest)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn row(
    style: &OutlineViewStyle,
    paints: &Paints,
    state: ControlState,
    node: &TreeNode,
    selected: bool,
    lead: Option<Element>,
    trail: Option<Element>,
    title: Option<Element>,
    frame: Option<Callback<Area, ()>>,
) -> Rect {
    let (background, label, icon) = if selected {
        (
            &style.selected_row_background,
            &style.selected_label,
            &style.selected_icon,
        )
    } else {
        (&style.row_background, &style.label, &style.icon)
    };
    rect()
        .width(Size::fill())
        .height(Size::px(style.row_height))
        .corner_radius(style.row_shape.corner_radius(
            style.row_height,
            style.row_height,
            LayoutDirection::LeftToRight,
        ))
        .painted(paints, background)
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .content(torin::prelude::Content::flex())
        .a11y_role(AccessibilityRole::TreeItem)
        .a11y_alt(node.title.clone())
        // The press is on the view around the band, where a click sent to the band arrives.
        .a11y_builder(move |a11y| {
            a11y.set_selected(selected);
            a11y.add_action(AccessibilityAction::Click);
        })
        .maybe_child(lead)
        .maybe_child(node.icon.clone().map(|image| {
            rect()
                .width(Size::px(style.icon_size))
                .center()
                .margin(Gaps::new(0.0, style.spacing, 0.0, 0.0))
                .map(frame, |icon, frame| {
                    icon.on_sized(move |event: Event<SizedEventData>| frame.call(event.area))
                })
                .child(
                    image
                        .size(style.icon_size)
                        .color(paints.color(icon.resolve(state))),
                )
        }))
        .child(
            rect()
                .width(Size::flex(1.0))
                .child(title.unwrap_or_else(|| {
                    text(
                        node.title.clone(),
                        style.font,
                        paints.color(label.resolve(state)),
                    )
                    .text_overflow(TextOverflow::Ellipsis)
                    .into_element()
                })),
        )
        .maybe_child(trail)
}

#[derive(PartialEq)]
struct Branch {
    rows: Vec<Element>,
    folder: Vec<usize>,
    open: bool,
    just_opened: bool,
    closing: State<HashSet<Vec<usize>>>,
    style: Theme,
    key: DiffKey,
}

forward_key!(Branch);

impl Component for Branch {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let mut mounted = use_state(|| false);
        let measured = use_state(|| 0.0f32);
        let style: OutlineViewStyle = resolve(&self.style);
        // A folder the user just opened starts closed; the write after its first render moves the target.
        let shown = self.open && (*mounted.read() || !self.just_opened);
        let progress = use_animated(f32::from(u8::from(shown)), style.animation);
        use_hook(|| mounted.set(true));
        let (mut closing, folder) = (self.closing, self.folder.clone());
        use_side_effect_with_deps(&(!self.open && progress <= 0.0), move |&closed| {
            if closed {
                closing.write().remove(&folder);
            }
        });
        drawer(progress, measured, self.rows.clone()).interactive(self.open)
    }
}

// Puts the rows under each folder in one element, so they slide as a block; `rows` come in the order they show.
fn branches(
    rows: impl IntoIterator<Item = (Vec<usize>, Element)>,
    branch: impl Fn(Vec<usize>, Vec<Element>) -> Element,
) -> Vec<Element> {
    let mut folders: Vec<(Vec<usize>, Vec<Element>)> = Vec::new();
    let mut top = Vec::new();
    let close = |folders: &mut Vec<(Vec<usize>, Vec<Element>)>, top: &mut Vec<Element>| {
        if let Some((folder, rows)) = folders.pop() {
            let above = folders.last_mut().map_or(top, |(_, rows)| rows);
            above.push(branch(folder, rows));
        }
    };
    for (path, row) in rows {
        while folders.len() >= path.len() {
            close(&mut folders, &mut top);
        }
        if folders.len() + 1 < path.len() {
            folders.push((path[..path.len() - 1].to_vec(), Vec::new()));
        }
        folders
            .last_mut()
            .map_or(&mut top, |(_, rows)| rows)
            .push(row);
    }
    while !folders.is_empty() {
        close(&mut folders, &mut top);
    }
    top
}

#[derive(PartialEq)]
pub struct OutlineView {
    label: Cow<'static, str>,
    nodes: Vec<TreeNode>,
    selection: Option<State<Vec<Vec<usize>>>>,
    scroll_bar: bool,
    style: Theme,
    overrides: Overrides,
}

impl OutlineView {
    pub fn new(label: impl Into<Cow<'static, str>>, nodes: Vec<TreeNode>) -> Self {
        Self {
            label: label.into(),
            nodes,
            selection: None,
            scroll_bar: true,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(OutlineViewStyle) -> OutlineViewStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn selection(mut self, selection: State<Vec<Vec<usize>>>) -> Self {
        self.selection = Some(selection);
        self
    }

    pub fn scroll_bar(mut self, shown: bool) -> Self {
        self.scroll_bar = shown;
        self
    }
}

forward_overrides!(OutlineView);

impl Component for OutlineView {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: OutlineViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = ControlState {
            focused: interaction.focused(),
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let mut expanded = use_state(|| open_paths(&self.nodes));
        let mut closing = use_state(HashSet::<Vec<usize>>::new);
        let mut opened = use_state(|| None::<Vec<usize>>);
        let own = use_state(Vec::new);
        let mut selected = self.selection.unwrap_or(own);
        let held = use_held_modifiers();
        let shown: HashSet<Vec<usize>> = expanded.read().union(&closing.read()).cloned().collect();
        let rows = visible_rows(&self.nodes, &shown);
        let paths: Rc<Vec<Vec<usize>>> =
            Rc::new(rows.iter().map(|(path, _)| path.clone()).collect());
        let mask = selection_mask(&paths, &selected.read());
        let items: Vec<(Vec<usize>, Element)> = rows
            .into_iter()
            .enumerate()
            .filter_map(|(row_index, (path, depth))| {
                let node = node_at(&self.nodes, &path)?;
                let mut style = style.clone();
                if node
                    .icon
                    .as_ref()
                    .is_some_and(|icon| icon.fills_line(style.font))
                {
                    style.row_height += style.tall_icon_room;
                }
                let open = expanded.read().contains(&path);
                let chosen = mask[row_index];
                let ink = paints.color(
                    if chosen {
                        &style.selected_chevron
                    } else {
                        &style.disclosure
                    }
                    .resolve(state),
                );
                let toggle_path = path.clone();
                let level = style.indent * depth as f32;
                let (shift_x, shift_y) = if open {
                    style.open_chevron_offset
                } else {
                    style.chevron_offset
                };
                let chevron = rect()
                    .width(Size::px(style.lead_width + level))
                    .padding(Gaps::new(0.0, 0.0, 0.0, level))
                    .center()
                    .maybe(node.has_children(), |el| {
                        el.a11y_role(AccessibilityRole::Button)
                            .a11y_alt(node.title.clone())
                            .a11y_builder(move |a11y| a11y.set_expanded(open))
                            .on_press(move |event: Event<PressEventData>| {
                                event.stop_propagation();
                                let mut paths = expanded.write();
                                if paths.remove(&toggle_path) {
                                    closing.write().insert(toggle_path.clone());
                                } else {
                                    paths.insert(toggle_path.clone());
                                    closing.write().remove(&toggle_path);
                                    opened.set(Some(toggle_path.clone()));
                                }
                            })
                            .child(rect().offset_x(shift_x).offset_y(shift_y).child(
                                stroked_symbol(
                                    if open {
                                        Symbol::ChevronDown
                                    } else {
                                        Symbol::ChevronRight
                                    },
                                    style.triangle_size.0,
                                    style.triangle_size.1,
                                    ink,
                                ),
                            ))
                    })
                    .into_element();
                let paths = paths.clone();
                let divided = !chosen
                    && path[0] + 1 < self.nodes.len()
                    && mask.get(row_index + 1).is_some_and(|&next| !next);
                let title_start = level
                    + style.lead_width
                    + node
                        .icon
                        .as_ref()
                        .map_or(0.0, |_| style.icon_size + style.spacing);
                Some((
                    path,
                    rect()
                        .width(Size::fill())
                        .height(Size::px(style.row_height))
                        .padding(Gaps::new(0.0, style.inset, 0.0, style.inset))
                        .child(
                            row(
                                &style,
                                &paints,
                                state,
                                node,
                                chosen,
                                Some(chevron),
                                None,
                                None,
                                None,
                            )
                            .maybe(node.has_children(), |row| {
                                row.a11y_builder(move |a11y| a11y.set_expanded(open))
                            })
                            .on_press(move |_| {
                                let row_of: HashMap<&Vec<usize>, usize> =
                                    paths.iter().zip(0..).collect();
                                let current: Vec<usize> = selected
                                    .peek()
                                    .iter()
                                    .filter_map(|path| row_of.get(path).copied())
                                    .collect();
                                let next: Vec<Vec<usize>> =
                                    select(&current, row_index, *held.peek())
                                        .into_iter()
                                        .map(|index| paths[index].clone())
                                        .collect();
                                selected.set(next);
                            }),
                        )
                        .maybe_child(style.row_separator.as_ref().filter(|_| divided).map(
                            |paint| {
                                row_divider(
                                    paints.fill(&StateValue::new(paint.clone())),
                                    title_start,
                                    style.separator_margin,
                                )
                            },
                        ))
                        .into_element(),
                ))
            })
            .collect();
        let items = branches(items, |folder, rows| {
            Branch {
                rows,
                open: expanded.read().contains(&folder),
                just_opened: opened.read().as_ref() == Some(&folder),
                closing,
                style: self.style.clone(),
                key: DiffKey::None,
                folder: folder.clone(),
            }
            .key(folder)
            .into_element()
        });
        let root = track_modifiers(interaction.attach(rect(), true), held)
            .a11y_role(AccessibilityRole::Tree)
            .a11y_alt(&*self.label)
            .expanded()
            .background(paints.fill(&style.background))
            .child(
                ScrollView::new()
                    .scroll_bar(self.scroll_bar)
                    .expanded()
                    .child(
                        rect()
                            .width(Size::fill())
                            .padding(Gaps::new(style.inset, 0.0, 0.0, 0.0))
                            .children(items),
                    ),
            );
        self.overrides.apply(root)
    }
}

type ContextMenu = (
    Callback<(Vec<usize>, Option<usize>), Vec<MenuItem>>,
    Callback<String, ()>,
);

// A browser row's icon and name on a capsule, from the point `at` where its drag began.
fn drag_tile(
    style: &OutlineViewStyle,
    node: &TreeNode,
    image: Option<Bytes>,
    area: &Area,
    at: CursorPoint,
) -> DragTile {
    let line = style.font.line_height as f32;
    let left = area.min_x() + style.column_margin.0 + style.column_padding.0 - at.x as f32;
    let centre = area.min_y() + area.height() / 2.0 - at.y as f32;
    let width = measure_face(&node.title, style.font);
    DragTile {
        icon: (left, centre - style.icon_size / 2.0, style.icon_size),
        image,
        lines: vec![(node.title.to_string(), width)],
        backing: (
            left + style.icon_size + style.spacing - DRAG.row_label_inset,
            centre - line / 2.0,
            width + 2.0 * DRAG.row_label_inset,
            line,
        ),
    }
}

/// A browser row's width beside its name: padding, icon, chevron and tag dots.
fn row_chrome(style: &OutlineViewStyle, node: &TreeNode) -> f32 {
    let dotted = !node.tag_dots.is_empty();
    let ((lead, trail), (before, after)) = (style.column_padding, style.column_margin);
    lead + trail
        + before
        + after
        + node
            .icon
            .as_ref()
            .map_or(0.0, |_| style.icon_size + style.spacing)
        + if node.has_children() || dotted {
            style.chevron_size
        } else {
            0.0
        }
        + if dotted {
            TagDots::width(node.tag_dots.len()) + TAG_DOTS.chevron_gap
        } else {
            0.0
        }
}

#[derive(PartialEq)]
pub struct Browser {
    label: Cow<'static, str>,
    nodes: Rc<Vec<TreeNode>>,
    selection: Option<State<Vec<usize>>>,
    rows: Option<State<Vec<usize>>>,
    selection_frame: Option<Callback<Area, ()>>,
    preview: Option<Callback<Vec<Vec<usize>>, Element>>,
    editing: Option<(Vec<usize>, FieldEditor)>,
    rename_action: Option<Callback<Vec<usize>, ()>>,
    primary_action: Option<Callback<Vec<usize>, ()>>,
    draggable: Option<Callback<Vec<Vec<usize>>, DragPayload>>,
    drag_preview: Option<Callback<Vec<usize>, Option<Bytes>>>,
    drop_destination: Option<BrowserDrop>,
    context_menu: Option<ContextMenu>,
    default_focus: bool,
    tab_selects: bool,
    fits_names: bool,
    style: Theme,
    overrides: Overrides,
}

impl Browser {
    pub fn new(label: impl Into<Cow<'static, str>>, nodes: Vec<TreeNode>) -> Self {
        Self {
            label: label.into(),
            nodes: Rc::new(nodes),
            selection: None,
            rows: None,
            selection_frame: None,
            preview: None,
            editing: None,
            rename_action: None,
            primary_action: None,
            draggable: None,
            drag_preview: None,
            drop_destination: None,
            context_menu: None,
            default_focus: false,
            tab_selects: false,
            fits_names: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// Drags the chosen nodes' paths (every chosen row when several are) as `payload` gives them, as CollectionView.
    pub fn draggable(mut self, payload: impl Fn(Vec<Vec<usize>>) -> DragPayload + 'static) -> Self {
        self.draggable = Some(Callback::new(payload));
        self
    }

    /// As `CollectionView::drag_preview`: the image a node's drag shows beside its name, the one its row draws.
    pub fn drag_preview(mut self, preview: impl Fn(Vec<usize>) -> Option<Bytes> + 'static) -> Self {
        self.drag_preview = Some(Callback::new(preview));
        self
    }

    /// Takes dropped files: `action` gets them with the row they fell on when `accepts` takes its path, else with
    /// the path of the column they fell in, once the drag ends.
    pub fn drop_destination(
        mut self,
        accepts: impl Fn(Vec<usize>) -> bool + 'static,
        action: impl Into<Callback<(Vec<PathBuf>, Vec<usize>), ()>>,
    ) -> Self {
        self.drop_destination = Some((Callback::new(accepts), action.into()));
        self
    }

    /// Each column takes its longest name's width, within `DISCLOSURE.fitted_column_width`, as Finder's «Resize columns to fit filenames»; a dragged divider still wins.
    pub fn sizes_columns_to_fit(mut self, fits: bool) -> Self {
        self.fits_names = fits;
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(OutlineViewStyle) -> OutlineViewStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn selection(mut self, selection: State<Vec<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// NSBrowser's `allowsMultipleSelection`: the rows chosen in the column of the path's last node, that node the
    /// last of them. ⌘-click toggles a row, ⇧-click and ⇧-arrows extend, ⌘A takes the column; several rows open no
    /// further column.
    pub fn multiple_selection(mut self, rows: State<Vec<usize>>) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Gets the frame of the selected item's icon, in the last column with a selection,, in window points, each time it is laid out.
    pub fn on_selection_frame(mut self, action: impl Into<Callback<Area, ()>>) -> Self {
        self.selection_frame = Some(action.into());
        self
    }

    /// Draws `editor` in place of the title of the node at `path`, as Finder's inline rename.
    pub fn editing(mut self, path: Vec<usize>, editor: FieldEditor) -> Self {
        self.editing = Some((path, editor));
        self
    }

    /// SwiftUI's `renameAction`, with the node's path: Return with one node chosen, and a second press on the
    /// chosen node's name once the double-click pause passes with no other press, as Finder's click-to-rename.
    pub fn rename_action(mut self, action: impl Into<Callback<Vec<usize>, ()>>) -> Self {
        self.rename_action = Some(action.into());
        self
    }

    /// Takes the keyboard focus when the window opens with nothing focused, as SwiftUI's
    /// `prefersDefaultFocus(_:in:)`.
    pub fn prefers_default_focus(mut self, prefers: bool) -> Self {
        self.default_focus = prefers;
        self
    }

    /// As `Table::tab_selects`, by title in the chosen node's column.
    pub fn tab_selects(mut self, selects: bool) -> Self {
        self.tab_selects = selects;
        self
    }

    /// Runs with a node's path on its double click or ⌘↓, as `NSBrowser.doubleAction`.
    pub fn primary_action(mut self, action: impl Into<Callback<Vec<usize>, ()>>) -> Self {
        self.primary_action = Some(action.into());
        self
    }

    /// A secondary click chooses the node under it and builds its menu from the path of the column's
    /// node and the clicked row, as `NSBrowser.clickedColumn` and `clickedRow`: no row on the column's
    /// empty space, which chooses the column's node; the preview column is its node's row. An empty
    /// menu opens nothing.
    pub fn context_menu(
        mut self,
        menu: impl Fn(Vec<usize>, Option<usize>) -> Vec<MenuItem> + 'static,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        let menu = Callback::new(move |(column, row)| menu(column, row));
        self.context_menu = Some((menu, on_activate.into()));
        self
    }

    /// The last column when the selection ends on a node without children, or holds several rows, with the
    /// chosen paths, as Finder's preview.
    pub fn preview<V: IntoElement>(
        mut self,
        preview: impl Fn(Vec<Vec<usize>>) -> V + 'static,
    ) -> Self {
        self.preview = Some(Callback::new(move |paths| preview(paths).into_element()));
        self
    }
}

forward_overrides!(Browser);

impl Component for Browser {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: OutlineViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let claimed = use_hook(|| Rc::new(std::cell::Cell::new(false)));
        let default_focus = self.default_focus;
        use_after_side_effect(move || {
            if default_focus
                && !claimed.replace(true)
                && freya_core::accessibility::tree::ACCESSIBILITY_ROOT_ID.is_focused()
            {
                interaction.request_focus();
            }
        });
        let state = ControlState {
            focused: interaction.focused(),
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let own = use_state(Vec::<usize>::new);
        let mut path = self.selection.unwrap_or(own);
        let current = path.read().clone();
        let own_rows = use_state(Vec::<usize>::new);
        let mut rows = self.rows.unwrap_or(own_rows);
        // Several rows in the column of the path's last node: they show no further column.
        let (chosen_rows, chosen_set) = use_chosen(Some(rows), usize::MAX);
        let several =
            chosen_rows.len() > 1 && current.last().is_some_and(|lead| chosen_set.contains(lead));
        let last_column = current[..current.len().saturating_sub(1)].to_vec();
        let inside = focus_inside(&self.nodes, &current, &chosen_rows);
        let mut shown = use_state(|| ScrollPosition::edge(Edge::Trailing));
        let mut columns: Vec<(Vec<usize>, &[TreeNode])> = vec![(Vec::new(), &self.nodes)];
        for depth in 0..current.len() - usize::from(several) {
            let prefix = current[..=depth].to_vec();
            match node_at(&self.nodes, &prefix) {
                Some(node) if node.has_children() => columns.push((prefix, &node.children)),
                _ => break,
            }
        }
        let preview = self
            .preview
            .as_ref()
            .filter(|_| {
                several || node_at(&self.nodes, &current).is_some_and(|node| !node.has_children())
            })
            .map(|preview| {
                let previewed = match several {
                    true => in_column(&last_column, &chosen_rows),
                    false => vec![current.clone()],
                };
                let (menu, chosen) = (self.context_menu.clone(), current.clone());
                rect()
                    .width(Size::px(style.column_width))
                    .height(Size::fill())
                    .on_secondary_down(move |event: Event<PressEventData>| {
                        event.stop_propagation();
                        if let (Some((&row, column)), PressEventData::Mouse(mouse)) =
                            (chosen.split_last(), event.data())
                        {
                            open_menu(&menu, (column.to_vec(), Some(row)), mouse.global_location);
                        }
                    })
                    .child(preview.call(previewed))
            });
        let (strip, strip_width) = (&style.column_divider.0, style.column_divider.1);
        let divider_width = strip_width + DISCLOSURE.column_divider_inset;
        let insets = crate::modifiers::use_safe_area_insets();
        // A column keeps the width its divider was dragged to, as NSBrowser's `setWidth:ofColumn:`.
        let mut widths = use_state(HashMap::<usize, f32>::new);
        let mut resizing = use_state(|| None::<(usize, f32, f32, bool)>);
        let (editing, selection_frame) = (&self.editing, &self.selection_frame);
        let (primary, menu) = (self.primary_action.clone(), self.context_menu.clone());
        // Each row press counts here, so a pending click-to-rename knows when another press came after it.
        let rename_clock = use_state(|| 0u64);
        let timers = crate::platform::use_owned_timers();
        // The name flags its press before the row's handler reads it.
        let name_hit = Rc::new(std::cell::Cell::new(false));
        let renames = self.rename_action.clone();
        let mut drag_start = use_state(|| None::<(CursorPoint, Vec<Vec<usize>>)>);
        // Each dropped file comes as its own event: the target and the files gather here until the hover ends.
        let dropped =
            use_hook(|| Rc::new(RefCell::new((None::<Vec<usize>>, Vec::<PathBuf>::new()))));
        let (drags, drops) = (self.draggable.is_some(), self.drop_destination.clone());
        // The kit gets no file hover per element: each row's window area finds the row a drag rests on, among the
        // columns shown now.
        let row_areas = use_hook(|| Rc::new(RefCell::new(HashMap::<Vec<usize>, Area>::new())));
        // Each column builds only its rows near the page in view, which it reports here as it scrolls.
        let pages = use_state(HashMap::<Vec<usize>, (usize, usize)>::new);
        let shown_columns: Vec<(Vec<usize>, Range<usize>)> = columns
            .iter()
            .map(|(prefix, nodes)| {
                let built = built_rows(pages.read().get(prefix).copied(), nodes.len());
                (prefix.clone(), built)
            })
            .collect();
        row_areas
            .borrow_mut()
            .retain(|row, _| is_shown(&shown_columns, row));
        let prefixes: Vec<Vec<usize>> = columns.iter().map(|(prefix, _)| prefix.clone()).collect();
        let shown_prefixes = prefixes.clone();
        use_side_effect_with_deps(&prefixes, move |shown| {
            let mut pages = pages;
            if pages.peek().keys().any(|prefix| !shown.contains(prefix)) {
                pages.write().retain(|prefix, _| shown.contains(prefix));
            }
        });
        // The folder row under a drag springs after DRAG.spring_delay_ms or on Space; a drag that ends without a
        // drop takes the path and the chosen rows back to where it found them, as Finder's.
        let springs = use_hook(|| Rc::new(Cell::new(0u64)));
        let mut hover_row = use_state(|| None::<Vec<usize>>);
        let mut sprung_from = use_state(|| None::<(Vec<usize>, Vec<usize>)>);
        // A spring must not move the columns under a pointer that stays still: they keep the widest width they had
        // during the drag, a drop waits until the pointer moves again over them, and a choice reveals only the new
        // column (L68: a spring that shortened the path slid `/` under the pointer and a release dropped there).
        let (mut held_width, mut row_width) = (use_state(|| None::<f32>), use_state(|| 0.0f32));
        let still = use_still_pointer();
        // Each choice shows the last column, as NSBrowser scrolls a new column into view.
        let last_depth = columns.last().map_or(0, |(prefix, _)| prefix.len());
        use_side_effect_with_deps(&(current.clone(), last_depth), move |(_, last_depth)| {
            shown.set(match sprung_from.peek().is_some() {
                true => ScrollPosition::id(format!("column-{last_depth}"), None),
                false => ScrollPosition::edge(Edge::Trailing),
            })
        });
        let column_count = columns.len();
        let fit = Rc::new({
            let (nodes, style) = (self.nodes.clone(), style.clone());
            move |columns: Range<usize>| {
                fitted_widths(&nodes, &prefixes[columns], &style, divider_width)
            }
        });
        // Fitting looks at every name, so it runs again only when they or the style change, not on each scroll or hover.
        let fits = use_kept(
            (
                SameTree(self.nodes.clone()),
                shown_prefixes,
                style.clone(),
                self.fits_names,
            ),
            |_| match self.fits_names {
                true => fit(0..column_count),
                false => HashMap::new(),
            },
        );
        let views = columns.into_iter().map(|(prefix, nodes)| {
            let depth = prefix.len();
            let fitted = fits.get(&depth).copied();
            let width = widths
                .read()
                .get(&depth)
                .copied()
                .or(fitted)
                .unwrap_or(style.column_width);
            let built = built_rows(pages.read().get(&prefix).copied(), nodes.len());
            let built_nodes = nodes.iter().enumerate().skip(built.start);
            let shown_rows = built_nodes.take(built.len()).map(|(index, node)| {
                let mut target = prefix.clone();
                target.push(index);
                let (row_path, area_path) = (target.clone(), target.clone());
                let among = several && prefix == last_column && chosen_set.contains(&index);
                let chosen = among
                    || current.get(prefix.len()) == Some(&index) && current.starts_with(&prefix);
                // Only the last chosen rows take the focus's accent; the folders above them stay grey, as Finder's.
                let row_state = ControlState {
                    focused: state.focused && (target == current && !inside || among),
                    ..state
                };
                let dimmed = (row_state != state).then(|| Paints::current(row_state));
                let (paints, state) = (dimmed.as_ref().unwrap_or(&paints), row_state);
                let chevron = match chosen {
                    true => &style.selected_chevron,
                    false => &style.column_chevron,
                };
                let trail = trail(
                    node,
                    style.chevron_size,
                    paints.color(chevron.resolve(state)),
                );
                let label = if chosen {
                    &style.selected_label
                } else {
                    &style.label
                };
                let room = width - divider_width - row_chrome(&style, node);
                let title = match editing.as_ref().filter(|(path, _)| *path == target) {
                    Some((_, editor)) => editor.field(style.font, 0.0, 0.0, interaction),
                    None => {
                        let hit = name_hit.clone();
                        text(
                            truncate_middle(&node.title, room, |text| {
                                measure_face(text, style.font)
                            }),
                            style.font,
                            paints.color(label.resolve(state)),
                        )
                        .on_mouse_down(move |_| hit.set(true))
                        .into_element()
                    }
                };
                let band = row(
                    &style,
                    paints,
                    state,
                    node,
                    chosen,
                    None,
                    trail,
                    Some(title),
                    selection_frame.clone().filter(|_| target == current),
                )
                .padding(Gaps::new(
                    0.0,
                    style.column_padding.1,
                    0.0,
                    style.column_padding.0,
                ));
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(
                        0.0,
                        style.column_margin.1,
                        0.0,
                        style.column_margin.0,
                    ))
                    .child(band)
                    .on_press({
                        let target = target.clone();
                        move |_| {
                            let held = crate::platform::modifier_flags();
                            let command = held.intersects(Modifiers::META | Modifiers::CONTROL);
                            let (next, chosen) = pressed(
                                &path.peek(),
                                &rows.peek(),
                                &target,
                                (command, held.contains(Modifiers::SHIFT)),
                            );
                            rows.set_if_modified(chosen);
                            path.set(next);
                        }
                    })
                    .on_mouse_down({
                        let (primary, target) = (primary.clone(), target.clone());
                        let column = prefix.clone();
                        let (hit, renames) = (name_hit.clone(), renames.clone());
                        let sole = target == current && !several;
                        move |event: Event<MouseEventData>| {
                            let double =
                                EventsCombos::<()>::pressed(event.global_location).is_double();
                            if drags && event.button == Some(MouseButton::Left) && !double {
                                let dragged = match among {
                                    true => in_column(&column, &rows.peek()),
                                    false => vec![target.clone()],
                                };
                                drag_start.set(Some((event.global_location, dragged)));
                            }
                            if event.button == Some(MouseButton::Left)
                                && double
                                && let Some(primary) = &primary
                            {
                                primary.call(target.clone());
                            }
                            // Finder renames the sole chosen node whose name is pressed again, after the
                            // double-click pause; another press cancels it.
                            let serial = rename_press(rename_clock);
                            let plain = event.button == Some(MouseButton::Left)
                                && crate::platform::modifier_flags().is_empty();
                            let on_name = hit.replace(false);
                            if let Some(rename) = renames
                                .clone()
                                .filter(|_| on_name && sole && !double && plain)
                            {
                                let (chosen, target) = (target.clone(), target.clone());
                                rename_after_pause(
                                    (timers, rename_clock),
                                    serial,
                                    move || *path.peek() == chosen,
                                    move || rename.call(target.clone()),
                                );
                            }
                        }
                    })
                    .on_secondary_down({
                        let (menu, column) = (menu.clone(), prefix.clone());
                        move |event: Event<PressEventData>| {
                            event.stop_propagation();
                            if !among {
                                rows.set_if_modified(vec![index]);
                            }
                            path.set(target.clone());
                            if let PressEventData::Mouse(mouse) = event.data() {
                                open_menu(
                                    &menu,
                                    (column.clone(), Some(index)),
                                    mouse.global_location,
                                );
                            }
                        }
                    })
                    .maybe(drops.is_some() || drags, |row| {
                        let areas = row_areas.clone();
                        row.on_sized(move |event: Event<SizedEventData>| {
                            areas.borrow_mut().insert(area_path.clone(), event.area);
                        })
                    })
                    .map(drops.clone(), |row, (accepts, _)| {
                        let (column, dropped) = (prefix.clone(), dropped.clone());
                        row.on_file_drop(move |event: Event<FileEventData>| {
                            if still.holds() {
                                return;
                            }
                            let mut dropped = dropped.borrow_mut();
                            dropped.0 = Some(match accepts.call(row_path.clone()) {
                                true => row_path.clone(),
                                false => column.clone(),
                            });
                            dropped.1.extend_from_slice(&event.file_paths);
                        })
                    })
                    .into_element()
            });
            let column = BrowserColumn {
                prefix: prefix.clone(),
                chosen: current
                    .get(prefix.len())
                    .copied()
                    .filter(|_| current.starts_with(&prefix)),
                rows: shown_rows.collect(),
                first: built.start,
                count: nodes.len(),
                row_height: style.row_height,
                pages,
            };
            let (menu, column_path) = (menu.clone(), prefix.clone());
            let inset = DISCLOSURE.column_divider_inset;
            rect()
                .width(Size::px(width))
                .height(Size::fill())
                .direction(Direction::Horizontal)
                .on_secondary_down(move |event: Event<PressEventData>| {
                    event.stop_propagation();
                    rows.set_if_modified(column_path.last().copied().into_iter().collect());
                    path.set(column_path.clone());
                    if let PressEventData::Mouse(mouse) = event.data() {
                        open_menu(&menu, (column_path.clone(), None), mouse.global_location);
                    }
                })
                .map(drops.clone(), |column_view, _| {
                    let (column, dropped) = (prefix.clone(), dropped.clone());
                    column_view.on_file_drop(move |event: Event<FileEventData>| {
                        if still.holds() {
                            return;
                        }
                        let mut dropped = dropped.borrow_mut();
                        dropped.0.get_or_insert_with(|| column.clone());
                        dropped.1.extend_from_slice(&event.file_paths);
                    })
                })
                .child(column)
                .child(
                    rect()
                        .width(Size::px(divider_width))
                        .height(Size::fill())
                        .padding(Gaps::new(
                            insets.top + inset,
                            inset,
                            insets.bottom + inset,
                            0.0,
                        ))
                        .cursor(CursorIcon::ColResize)
                        .on_mouse_down({
                            let fit = fit.clone();
                            move |event: Event<MouseEventData>| {
                                let all =
                                    crate::platform::modifier_flags().contains(Modifiers::ALT);
                                // A double-click fits the column to its longest name, Option every column
                                // (https://tidbits.com/2026/01/29/make-finder-window-columns-resize-to-fit-filenames/).
                                if EventsCombos::<()>::pressed(event.global_location).is_double() {
                                    let mut widths = widths;
                                    widths.write().extend(fit(match all {
                                        true => 0..column_count,
                                        false => depth..depth + 1,
                                    }));
                                    return;
                                }
                                resizing.set(Some((
                                    depth,
                                    event.global_location.x as f32,
                                    width,
                                    all,
                                )));
                            }
                        })
                        .child(
                            rect()
                                .width(Size::px(strip_width))
                                .height(Size::fill())
                                .corner_radius(strip_width / 2.0)
                                .background(paints.fill(&StateValue::new(strip.clone())))
                                .main_align(Alignment::End)
                                .cross_align(Alignment::Center)
                                .padding(Gaps::new(0.0, 0.0, DISCLOSURE.column_grip_inset, 0.0))
                                .child(column_grip(&style, &paints)),
                        ),
                )
                .content(torin::prelude::Content::flex())
                .id(format!("column-{}", prefix.len()))
                .into_element()
        });
        let (nodes, tab_selects) = (self.nodes.clone(), self.tab_selects);
        let (key_renames, key_editing) = (self.rename_action.clone(), self.editing.is_some());
        let (key_primary, mut typed) = (
            self.primary_action.clone(),
            use_state(|| (String::new(), Instant::now())),
        );
        let (payload, kit) = (self.draggable.clone(), crate::platform::KitSender::get());
        let (drag_image, drag_style, dragged_nodes, drag_areas) = (
            self.drag_preview.clone(),
            style.clone(),
            self.nodes.clone(),
            row_areas.clone(),
        );
        let picture = drag_picture(
            style.font,
            style.font.line_height as f32 / 2.0,
            &style.selected_row_background,
            &style.selected_label,
        );
        let (drop_end, ended) = (self.drop_destination.clone(), dropped.clone());
        let spring_to = move |target: Vec<usize>| {
            let (mut from, mut chosen_rows, mut chosen) = (sprung_from, rows, path);
            if from.peek().is_none() {
                from.set(Some((chosen.peek().clone(), chosen_rows.peek().clone())));
            }
            let mut held = held_width;
            let width = held
                .peek()
                .map_or(*row_width.peek(), |held| held.max(*row_width.peek()));
            held.set(Some(width));
            still.sprung();
            chosen_rows.set_if_modified(Vec::new());
            chosen.set(target);
        };
        let (hover_springs, hover_areas, hover_accepts) = (
            springs.clone(),
            row_areas.clone(),
            self.drop_destination
                .as_ref()
                .map(|(accepts, _)| accepts.clone()),
        );
        let root = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Group)
            .a11y_alt(&*self.label)
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let pressed = drag_start.peek().clone();
                if let Some((start, chosen)) = pressed
                    && (event.global_location() - start).length() as f32 > DRAG.threshold
                {
                    drag_start.set(None);
                    rename_press(rename_clock);
                    if let Some(payload) = &payload {
                        let areas = drag_areas.borrow();
                        let tiles: Vec<DragTile> = chosen
                            .iter()
                            .filter_map(|path| {
                                let node = node_at(&dragged_nodes, path)?;
                                let image = drag_image.as_ref()?.call(path.clone());
                                Some(drag_tile(&drag_style, node, image, areas.get(path)?, start))
                            })
                            .collect();
                        let picture = (!tiles.is_empty()).then(|| DragPicture {
                            tiles,
                            ..picture.clone()
                        });
                        kit.send(StartDrag::new(payload.call(chosen), picture));
                    }
                }
                if let Some((depth, from, width, all)) = *resizing.peek() {
                    let dragged = (width + event.global_location().x as f32 - from)
                        .max(DISCLOSURE.min_column_width);
                    // Option resizes every column with the one dragged (O'Reilly, "Mac OS X: The Missing Manual",
                    // Column View).
                    let resized = match all {
                        true => 0..column_count,
                        false => depth..depth + 1,
                    };
                    widths
                        .write()
                        .extend(resized.map(|column| (column, dragged)));
                }
            })
            .on_global_pointer_up(move |_| {
                resizing.set_if_modified(None);
                drag_start.set_if_modified(None);
            })
            // The hover's end after the drop events closes the drop, as on Linux it follows at once.
            .map(hover_accepts, |root, accepts| {
                root.on_global_file_hover(move |event: Event<FileEventData>| {
                    still.hovered(event.cursor);
                    let at = (event.cursor.x as f32, event.cursor.y as f32).into();
                    let over = hover_areas
                        .borrow()
                        .iter()
                        .find(|(row, area)| area.contains(at) && is_shown(&shown_columns, row))
                        .map(|(row, _)| row.clone())
                        .filter(|row| accepts.call(row.clone()));
                    if over == *hover_row.peek() {
                        return;
                    }
                    hover_row.set(over.clone());
                    hover_springs.set(hover_springs.get() + 1);
                    if let Some(target) = over {
                        let (hover, springs) = (hover_springs.get(), hover_springs.clone());
                        timers.after(
                            Duration::from_millis(DRAG.spring_delay_ms as u64),
                            move || {
                                if springs.get() == hover {
                                    spring_to(target.clone());
                                }
                            },
                        );
                    }
                })
            })
            .map(drop_end, |root, (_, action)| {
                let ending = springs.clone();
                root.on_global_file_hover_cancelled(move |_| {
                    ending.set(ending.get() + 1);
                    hover_row.set_if_modified(None);
                    still.ended();
                    held_width.set_if_modified(None);
                    let (target, mut paths) = std::mem::take(&mut *ended.borrow_mut());
                    // A drop's files come once per element they bubble through; each is kept once.
                    let mut seen = HashSet::new();
                    paths.retain(|path| seen.insert(path.clone()));
                    let origin = sprung_from.peek().clone();
                    if origin.is_some() {
                        sprung_from.set(None);
                    }
                    match target.filter(|_| !paths.is_empty()) {
                        Some(target) => action.call((paths, target)),
                        None => {
                            if let Some((origin, origin_rows)) = origin {
                                path.set(origin);
                                rows.set(origin_rows);
                            }
                        }
                    }
                })
            })
            .on_key_down(move |event: Event<KeyboardEventData>| {
                if key_editing {
                    return;
                }
                let current = path.peek().clone();
                let (column, lead) = match current.split_last() {
                    Some((&last, parent)) if !focus_inside(&nodes, &current, &rows.peek()) => {
                        (parent.to_vec(), Some(last))
                    }
                    _ => (current.clone(), None),
                };
                let siblings = column_nodes(&nodes, &column);
                let relative: Vec<usize> = lead.into_iter().collect();
                let below =
                    |step: Option<Vec<usize>>| step.map(|step| [&column[..], &step].concat());
                let command = event
                    .modifiers
                    .intersects(Modifiers::META | Modifiers::CONTROL);
                let alt = !command && event.modifiers.contains(Modifiers::ALT);
                let shift = event.modifiers.contains(Modifiers::SHIFT);
                // ⇧-arrows add the next row of the column and ⌘A takes it all, as NSBrowser's.
                if event.key == Key::Named(NamedKey::Enter)
                    && !command
                    && let Some(rename) = key_renames
                        .as_ref()
                        .filter(|_| lead.is_some() && rows.peek().len() <= 1)
                {
                    event.stop_propagation();
                    rename.call(current.clone());
                    return;
                }
                let extended = match &event.key {
                    Key::Named(key @ (NamedKey::ArrowUp | NamedKey::ArrowDown))
                        if shift && !command && lead.is_some() =>
                    {
                        let lead = lead.unwrap_or_default();
                        let next = match key {
                            NamedKey::ArrowUp => lead.checked_sub(1),
                            _ => Some(lead + 1).filter(|&next| next < siblings.len()),
                        };
                        next.map(|next| {
                            let mut chosen = rows.peek().clone();
                            chosen.extend([lead, next]);
                            ([&column[..], &[next]].concat(), chosen)
                        })
                    }
                    Key::Character(letter) if command && letter.eq_ignore_ascii_case("a") => {
                        let count = siblings.len();
                        let lead = lead.unwrap_or(0).min(count.saturating_sub(1));
                        (count > 0).then(|| ([&column[..], &[lead]].concat(), (0..count).collect()))
                    }
                    _ => None,
                };
                if let Some((next, mut chosen)) = extended {
                    chosen.sort_unstable();
                    chosen.dedup();
                    event.stop_propagation();
                    rows.set_if_modified(chosen);
                    path.set(next);
                    return;
                }
                let next = match &event.key {
                    Key::Named(NamedKey::ArrowDown) if command => {
                        if let Some(primary) = key_primary.as_ref().filter(|_| lead.is_some()) {
                            event.stop_propagation();
                            primary.call(current.clone());
                        }
                        None
                    }
                    // ⌥↑ and ⌥↓ go to the first and last item of the column, as Finder's.
                    Key::Named(NamedKey::ArrowUp) if alt => {
                        below(column_step(siblings, &relative, NamedKey::Home))
                    }
                    Key::Named(NamedKey::ArrowDown) if alt => {
                        below(column_step(siblings, &relative, NamedKey::End))
                    }
                    Key::Named(NamedKey::Tab) if tab_selects && !command => {
                        let next = tab_step(siblings, &relative, shift);
                        if next.is_some() {
                            // Without prevent_default Freya also moves the focus on Tab.
                            event.prevent_default();
                        }
                        below(next)
                    }
                    Key::Named(NamedKey::ArrowLeft) if !command => {
                        (!column.is_empty()).then(|| column.clone())
                    }
                    Key::Named(key) if !command => below(column_step(siblings, &relative, *key)),
                    // Space springs the folder under a file drag at once.
                    Key::Character(typed) if typed == " " && hover_row.peek().is_some() => {
                        let target = hover_row.peek().clone();
                        if let Some(target) = target {
                            event.stop_propagation();
                            springs.set(springs.get() + 1);
                            spring_to(target);
                        }
                        None
                    }
                    Key::Character(letters)
                        if !command && !event.modifiers.contains(Modifiers::ALT) =>
                    {
                        let mut state = typed.peek().clone();
                        let Some(buffer) = type_select_prefix(&mut state, letters) else {
                            return;
                        };
                        let found = type_select(siblings.iter().map(|node| &*node.title), &buffer);
                        typed.set(state);
                        below(found.map(|index| vec![index]))
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    event.stop_propagation();
                    if let Some(&row) = next.last() {
                        rows.set_if_modified(vec![row]);
                    }
                    path.set(next);
                }
            })
            .expanded()
            .background(paints.fill(&style.background))
            .child(
                ScrollView::new()
                    .direction(Direction::Horizontal)
                    .scroll_position(shown)
                    .expanded()
                    .child(
                        rect()
                            .direction(Direction::Horizontal)
                            .height(Size::fill())
                            .map(*held_width.read(), |columns, held| {
                                columns.min_width(Size::px(held))
                            })
                            .on_sized(move |event: Event<SizedEventData>| {
                                row_width.set_if_modified(event.area.width());
                            })
                            .children(views)
                            .maybe_child(preview),
                    ),
            );
        self.overrides.apply(root)
    }
}

// What ends a node's row: its tag dots, then a folder's chevron in `ink`. Finder's dots end a file's row a chevron's
// width in too, so they line up with a folder's.
fn trail(node: &TreeNode, chevron_size: f32, ink: Rgba) -> Option<Element> {
    let chevron = node
        .has_children()
        .then(|| symbol(Symbol::ChevronRight, chevron_size, ink).into_element());
    if node.tag_dots.is_empty() {
        return chevron;
    }
    Some(
        rect()
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(TAG_DOTS.chevron_gap)
            .child(TagDots::new(node.tag_dots.clone()))
            .child(chevron.unwrap_or_else(|| rect().width(Size::px(chevron_size)).into_element()))
            .into_element(),
    )
}

// The longest name of each of `columns`, by its depth, within `DISCLOSURE.fitted_column_width`.
fn fitted_widths(
    nodes: &[TreeNode],
    columns: &[Vec<usize>],
    style: &OutlineViewStyle,
    divider_width: f32,
) -> HashMap<usize, f32> {
    let [narrowest, most] = DISCLOSURE.fitted_column_width;
    columns
        .iter()
        .map(|prefix| {
            let names = column_nodes(nodes, prefix)
                .iter()
                .map(|node| (&node.title, row_chrome(style, node) + divider_width));
            let longest = widest(names, style.font);
            (prefix.len(), longest.clamp(narrowest, most))
        })
        .collect()
}

// A tree by its identity: a view gets another only when something in it changed, and comparing every node on each render
// is what this saves.
struct SameTree(Rc<Vec<TreeNode>>);

impl PartialEq for SameTree {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

// The paths of `rows` in the column at `path`.
fn in_column(path: &[usize], rows: &[usize]) -> Vec<Vec<usize>> {
    rows.iter().map(|row| [path, &[*row]].concat()).collect()
}

// The nodes of the column that shows the children of the node at `path`.
fn column_nodes<'a>(nodes: &'a [TreeNode], path: &[usize]) -> &'a [TreeNode] {
    match path {
        [] => nodes,
        _ => node_at(nodes, path).map_or(&[], |node| &node.children),
    }
}

// Finder's grip: two bars, each a light and a shaded line, mirrored about a line's gap.
fn column_grip(style: &OutlineViewStyle, paints: &Paints) -> Rect {
    let (light, shade) = &style.column_grip;
    let line = |fill: &ShapeStyle| {
        rect()
            .width(Size::px(DISCLOSURE.column_grip_line))
            .height(Size::fill())
            .background(paints.fill(&StateValue::new(fill.clone())))
    };
    rect()
        .direction(Direction::Horizontal)
        .height(Size::px(DISCLOSURE.column_grip))
        .child(line(light))
        .child(line(shade))
        .child(rect().width(Size::px(DISCLOSURE.column_grip_line)))
        .child(line(shade))
        .child(line(light))
}

// A column scrolls its chosen row into view when the choice changes, as NSBrowser's `scrollRowToVisible:`. It holds
// the rows `first..` of its `count`, and reports the page it scrolls to so the browser builds the rows near it.
#[derive(PartialEq)]
struct BrowserColumn {
    prefix: Vec<usize>,
    chosen: Option<usize>,
    rows: Vec<Element>,
    first: usize,
    count: usize,
    row_height: f32,
    pages: State<HashMap<Vec<usize>, (usize, usize)>>,
}

impl Component for BrowserColumn {
    fn render_key(&self) -> DiffKey {
        DiffKey::from(&self.prefix)
    }

    fn render(&self) -> impl IntoElement {
        let controller = use_scroll_controller();
        let (_, offset): (i32, i32) = controller.into();
        let (row_height, viewport) = (self.row_height.max(1.0), controller.viewport().1);
        let page_rows = (viewport / row_height).ceil() as usize;
        let page = scrolled_page(offset, row_height, page_rows);
        let (prefix, mut pages) = (self.prefix.clone(), self.pages);
        use_side_effect_with_deps(&(page, page_rows), move |&(page, page_rows)| {
            if page_rows > 0 && pages.peek().get(&prefix) != Some(&(page, page_rows)) {
                pages.write().insert(prefix.clone(), (page, page_rows));
            }
        });
        // The ScrollView pads its rows by the bars over it; a revealed row clears them too, as the collection's does.
        let insets = crate::modifiers::use_safe_area_insets();
        let cleared = insets.top + insets.bottom;
        use_side_effect_with_deps(
            &(self.chosen, viewport > 0.0),
            move |&(chosen, laid_out)| {
                if let Some(row) = chosen.filter(|_| laid_out) {
                    let top = TABLE.body_inset + row as f32 * row_height;
                    controller.reveal_y(top, top + row_height + cleared);
                }
            },
        );
        rect()
            .width(Size::flex(1.0))
            .height(Size::fill())
            .on_sized(move |event: Event<SizedEventData>| {
                controller.set_viewport((event.area.width(), event.area.height()));
            })
            .child(
                ScrollView::new().controller(controller).expanded().child(
                    rect()
                        .width(Size::fill())
                        .height(Size::px(TABLE.body_inset + self.count as f32 * row_height))
                        .padding(Gaps::new(
                            TABLE.body_inset + self.first as f32 * row_height,
                            0.0,
                            0.0,
                            0.0,
                        ))
                        .children(self.rows.clone()),
                ),
            )
    }
}

fn open_menu(menu: &Option<ContextMenu>, target: (Vec<usize>, Option<usize>), at: CursorPoint) {
    if let Some((menu, on_activate)) = menu {
        let items = menu.call(target);
        if !items.is_empty() {
            open_context_menu(items, at, on_activate.clone());
        }
    }
}

/// Whether `row` is a row of a column shown now (`shown`: each column's path and the rows it builds).
fn is_shown(shown: &[(Vec<usize>, Range<usize>)], row: &[usize]) -> bool {
    row.split_last().is_some_and(|(&index, column)| {
        shown
            .iter()
            .any(|(prefix, built)| prefix == column && built.contains(&index))
    })
}

// The rows a column of `count` builds: its page in view, `(page, rows a page)`, and one page each side; before the
// column has laid out, its first rows.
fn built_rows(page: Option<(usize, usize)>, count: usize) -> Range<usize> {
    let (page, rows) = page.unwrap_or((0, FIRST_PAGE_ROWS));
    (page.saturating_sub(1) * rows).min(count)..((page + 2) * rows).min(count)
}

const FIRST_PAGE_ROWS: usize = 64;

fn scrolled_page(offset: i32, row_height: f32, page_rows: usize) -> usize {
    ((-offset).max(0) as f32 / row_height) as usize / page_rows.max(1)
}

type BrowserDrop = (
    Callback<Vec<usize>, bool>,
    Callback<(Vec<PathBuf>, Vec<usize>), ()>,
);

pub(crate) fn pressed(
    path: &[usize],
    rows: &[usize],
    target: &[usize],
    (command, shift): (bool, bool),
) -> (Vec<usize>, Vec<usize>) {
    let Some((&index, column)) = target.split_last() else {
        return (Vec::new(), Vec::new());
    };
    let lead = path
        .split_last()
        .filter(|(_, parent)| *parent == column)
        .map(|(&lead, _)| lead);
    match (lead, command, shift) {
        (Some(lead), true, _) => {
            let mut chosen: Vec<usize> = match rows.contains(&lead) {
                true => rows.to_vec(),
                false => vec![lead],
            };
            match chosen.iter().position(|&row| row == index) {
                Some(at) => {
                    chosen.remove(at);
                }
                None => chosen.push(index),
            }
            chosen.sort_unstable();
            let next = match chosen.contains(&index) {
                true => Some(index),
                false => chosen.last().copied(),
            };
            match next {
                Some(next) => ([column, &[next]].concat(), chosen),
                None => (column.to_vec(), chosen),
            }
        }
        (Some(lead), false, true) => (
            target.to_vec(),
            (lead.min(index)..=lead.max(index)).collect(),
        ),
        _ => (target.to_vec(), vec![index]),
    }
}

fn column_step(nodes: &[TreeNode], path: &[usize], key: NamedKey) -> Option<Vec<usize>> {
    let Some((&last, parent)) = path.split_last() else {
        let end = nodes.len().checked_sub(1)?;
        return match key {
            NamedKey::ArrowDown | NamedKey::ArrowRight | NamedKey::Home => Some(vec![0]),
            NamedKey::End => Some(vec![end]),
            _ => None,
        };
    };
    let siblings = match parent {
        [] => nodes.len(),
        _ => node_at(nodes, parent)?.children.len(),
    };
    match key {
        NamedKey::ArrowUp => Some([parent, &[last.saturating_sub(1)]].concat()),
        NamedKey::ArrowDown => {
            Some([parent, &[(last + 1).min(siblings.saturating_sub(1))]].concat())
        }
        NamedKey::ArrowRight => node_at(nodes, path)
            .filter(|node| !node.children.is_empty())
            .map(|_| [path, &[0]].concat()),
        NamedKey::ArrowLeft => (!parent.is_empty()).then(|| parent.to_vec()),
        NamedKey::Home => Some([parent, &[0]].concat()),
        NamedKey::End => Some([parent, &[siblings.saturating_sub(1)]].concat()),
        _ => None,
    }
}

/// Whether the keys act in the column of `path`'s last node rather than in the column that holds it: no row of
/// that column is chosen and the node has one, as Finder's column view with nothing chosen in the open folder.
fn focus_inside(nodes: &[TreeNode], path: &[usize], rows: &[usize]) -> bool {
    rows.is_empty() && node_at(nodes, path).is_some_and(TreeNode::has_children)
}

/// The path Tab (or ⇧Tab, `back`) picks in the chosen item's column: the next (previous) item by title, whatever the
/// order shown, as Finder's.
fn tab_step(nodes: &[TreeNode], path: &[usize], back: bool) -> Option<Vec<usize>> {
    let (parent, at) = match path.split_last() {
        Some((&last, parent)) => (parent, Some(last)),
        None => (&[][..], None),
    };
    let siblings = match parent {
        [] => nodes,
        _ => &node_at(nodes, parent)?.children[..],
    };
    let titles = siblings.iter().map(|node| &*node.title);
    Some([parent, &[tab_select(titles, at, back)?]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_toggles_or_extends_rows_only_in_the_column_of_the_paths_last_node() {
        let plain = (false, false);
        let (command, shift) = ((true, false), (false, true));
        // A plain press chooses one row; so do ⌘ and ⇧ in another column.
        assert_eq!(
            pressed(&[1, 2], &[2], &[1, 5], plain),
            (vec![1, 5], vec![5])
        );
        assert_eq!(pressed(&[1, 2], &[2], &[0], command), (vec![0], vec![0]));
        // ⌘ adds a row and leads with it, then removes rows down to none, which leaves the column's node.
        assert_eq!(
            pressed(&[1, 2], &[2], &[1, 5], command),
            (vec![1, 5], vec![2, 5])
        );
        assert_eq!(
            pressed(&[1, 5], &[2, 5], &[1, 5], command),
            (vec![1, 2], vec![2])
        );
        assert_eq!(pressed(&[1, 2], &[2], &[1, 2], command), (vec![1], vec![]));
        // ⇧ chooses the range from the last chosen row.
        assert_eq!(
            pressed(&[1, 2], &[2], &[1, 5], shift),
            (vec![1, 5], vec![2, 3, 4, 5])
        );
    }

    #[test]
    fn rows_group_under_their_open_folders() {
        let nodes = vec![
            TreeNode::new("a")
                .expanded(true)
                .child(TreeNode::new("b").expanded(true).child(TreeNode::new("c"))),
            TreeNode::new("d").expanded(true).child(TreeNode::new("e")),
            TreeNode::new("f"),
        ];
        let made = RefCell::new(Vec::new());
        let rows = visible_rows(&nodes, &open_paths(&nodes))
            .into_iter()
            .map(|(path, _)| (path, rect().into_element()));
        let top = branches(rows, |folder, rows| {
            made.borrow_mut().push((folder, rows.len()));
            rect().into_element()
        });
        assert_eq!(top.len(), 5);
        assert_eq!(
            made.into_inner(),
            [(vec![0, 0], 1), (vec![0], 2), (vec![1], 1)]
        );
    }

    fn titles(window: &freya_testing::TestingRunner) -> Vec<(String, f32, f32)> {
        window.find_many(|node, element| {
            freya_core::elements::label::Label::try_downcast(element).map(|label| {
                let area = node.layout().area;
                (label.text.to_string(), area.min_x(), area.min_y())
            })
        })
    }

    fn folders() -> impl IntoElement {
        let leaf = |name: &'static str| TreeNode::new(name).icon(Image::system(Symbol::Document));
        OutlineView::new(
            "Files",
            vec![
                TreeNode::new("Folder")
                    .icon(Image::system(Symbol::Folder))
                    .expanded(true)
                    .child(leaf("Inside")),
                leaf("File"),
                leaf("Last"),
            ],
        )
    }

    fn folders_window() -> freya_testing::TestingRunner {
        let (mut window, ()) = freya_testing::TestingRunner::new(
            folders,
            torin::prelude::Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        window
    }

    #[test]
    fn a_folder_and_a_file_of_one_level_start_their_titles_at_the_same_point() {
        let titles = titles(&folders_window());
        assert_eq!(titles[0].1, titles[2].1);
    }

    #[test]
    fn a_row_with_a_document_is_a_point_taller_than_one_with_a_folder() {
        let titles = titles(&folders_window());
        assert_eq!(titles[3].2 - titles[2].2, DISCLOSURE.row_height + 1.0);
    }

    #[test]
    fn a_closed_folder_slides_its_rows_away_before_they_go() {
        let mut window = folders_window();
        window.click_cursor((18.0, 22.0));
        window.sync_and_update();
        assert_eq!(titles(&window).len(), 4);
        window.poll_n(Duration::from_millis(10), 60);
        window.sync_and_update();
        assert_eq!(titles(&window).len(), 3);
    }

    #[test]
    fn column_step_moves_within_a_column_and_between_columns() {
        let nodes = vec![
            TreeNode::new("a")
                .child(TreeNode::new("a1"))
                .child(TreeNode::new("a2")),
            TreeNode::new("b"),
        ];
        assert_eq!(column_step(&nodes, &[], NamedKey::ArrowDown), Some(vec![0]));
        assert_eq!(
            column_step(&nodes, &[0], NamedKey::ArrowDown),
            Some(vec![1])
        );
        assert_eq!(
            column_step(&nodes, &[1], NamedKey::ArrowDown),
            Some(vec![1])
        );
        assert_eq!(
            column_step(&nodes, &[0], NamedKey::ArrowRight),
            Some(vec![0, 0])
        );
        assert_eq!(column_step(&nodes, &[1], NamedKey::ArrowRight), None);
        assert_eq!(
            column_step(&nodes, &[0, 1], NamedKey::ArrowLeft),
            Some(vec![0])
        );
        assert_eq!(
            column_step(&nodes, &[0, 0], NamedKey::ArrowUp),
            Some(vec![0, 0])
        );
    }

    #[test]
    fn column_keys_go_to_the_ends_and_tab_by_title() {
        let nodes = vec![
            TreeNode::new("c"),
            TreeNode::new("a").child(TreeNode::new("a1")),
            TreeNode::new("b"),
        ];
        assert_eq!(column_step(&nodes, &[1], NamedKey::Home), Some(vec![0]));
        assert_eq!(column_step(&nodes, &[1], NamedKey::End), Some(vec![2]));
        assert_eq!(tab_step(&nodes, &[1], false), Some(vec![2]));
        assert_eq!(tab_step(&nodes, &[2], false), Some(vec![0]));
        assert_eq!(tab_step(&nodes, &[2], true), Some(vec![1]));
        assert_eq!(tab_step(&nodes, &[], false), Some(vec![1]));
        assert_eq!(tab_step(&nodes, &[1, 0], false), Some(vec![1, 0]));
        assert_eq!(column_step(&nodes, &[], NamedKey::End), Some(vec![2]));
        assert_eq!(column_step(&nodes, &[], NamedKey::ArrowUp), None);
    }

    #[test]
    fn keys_act_in_a_folders_own_column_while_none_of_its_rows_is_chosen() {
        let nodes = vec![
            TreeNode::new("a").child(TreeNode::new("a1")),
            TreeNode::new("b"),
        ];
        assert!(focus_inside(&nodes, &[0], &[]));
        assert!(!focus_inside(&nodes, &[0], &[0]));
        assert!(!focus_inside(&nodes, &[1], &[]));
        assert!(!focus_inside(&nodes, &[], &[]));
    }

    thread_local! {
        static FRAME: std::cell::Cell<Area> = std::cell::Cell::new(Area::default());
        static PATH: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
        static DEPTH: std::cell::Cell<Option<State<usize>>> = const { std::cell::Cell::new(None) };
    }

    use crate::modifiers::{VerticalEdge, ViewModifiers};

    const BAR: f32 = 50.0;

    // Six columns of sixty folders, the path through the fiftieth of each, over a bar: wider and taller than the window.
    fn deep_browser() -> impl IntoElement {
        let level = |below: Option<Vec<TreeNode>>| -> Vec<TreeNode> {
            (0..60)
                .map(|index| {
                    let node =
                        TreeNode::new(format!("{index}")).icon(Image::system(Symbol::Folder));
                    match (index, &below) {
                        (50, Some(below)) => below.iter().cloned().fold(node, TreeNode::child),
                        _ => node.expandable(true),
                    }
                })
                .collect()
        };
        let depth = use_state(|| 6);
        DEPTH.set(Some(depth));
        let mut nodes = level(None);
        for _ in 1..*depth.read() {
            nodes = level(Some(nodes));
        }
        let selection = use_state(Vec::new);
        PATH.set(Some(selection));
        rect()
            .expanded()
            .child(
                Browser::new("Columns", nodes)
                    .selection(selection)
                    .on_selection_frame(|frame| FRAME.set(frame)),
            )
            .safe_area_bar(VerticalEdge::Bottom, rect().height(Size::px(BAR)))
    }

    thread_local! {
        static DROPS: std::cell::RefCell<Vec<(Vec<PathBuf>, Vec<usize>)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    fn dropping_browser() -> impl IntoElement {
        let nodes = vec![
            TreeNode::new("folder").child(TreeNode::new("inside")),
            TreeNode::new("file"),
        ];
        Browser::new("x", nodes).drop_destination(
            |path: Vec<usize>| path == [0],
            |dropped: (Vec<PathBuf>, Vec<usize>)| {
                DROPS.with(|drops| drops.borrow_mut().push(dropped))
            },
        )
    }

    fn drop_at(window: &mut freya_testing::TestingRunner, y: f64, path: &str) {
        use freya_core::integration::{FileEventName, PlatformEvent};
        for (name, files) in [
            (FileEventName::FileDrop, vec![PathBuf::from(path)]),
            (FileEventName::FileHoverCancelled, vec![]),
        ] {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(30.0, y),
                file_paths: files,
            });
            window.sync_and_update();
        }
    }

    #[test]
    fn only_rows_of_the_columns_shown_now_take_a_drag() {
        let shown = vec![(vec![], 0..3), (vec![1], 0..2), (vec![2], 40..80)];
        assert!(is_shown(&shown, &[2]));
        assert!(is_shown(&shown, &[1, 1]));
        assert!(!is_shown(&shown, &[1, 2]));
        assert!(!is_shown(&shown, &[0, 0]));
        assert!(!is_shown(&shown, &[]));
        assert!(is_shown(&shown, &[2, 40]));
        assert!(!is_shown(&shown, &[2, 39]));
    }

    #[test]
    fn a_row_height_with_a_fraction_keeps_the_page_in_view() {
        assert_eq!(scrolled_page(-44_406, 24.67, 25), 72);
        assert_eq!(scrolled_page(-2_400, 24.0, 25), 4);
        assert_eq!(scrolled_page(10, 24.67, 0), 0);
    }

    #[test]
    fn a_column_builds_the_page_in_view_and_one_each_side() {
        assert_eq!(built_rows(None, 10), 0..10);
        assert_eq!(built_rows(None, 1000), 0..2 * FIRST_PAGE_ROWS);
        assert_eq!(built_rows(Some((0, 20)), 1000), 0..40);
        assert_eq!(built_rows(Some((3, 20)), 1000), 40..100);
        assert_eq!(built_rows(Some((49, 20)), 1000), 960..1000);
    }

    #[test]
    fn a_drop_reaches_the_folder_row_it_falls_on_or_else_its_column() {
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) =
            freya_testing::TestingRunner::new(dropping_browser, size, |_| {}, 1.0);
        window.sync_and_update();
        drop_at(&mut window, 250.0, "/tmp/below.txt");
        drop_at(&mut window, 10.0, "/tmp/on.txt");
        let drops = DROPS.with(|drops| drops.borrow().clone());
        assert_eq!(drops[0], (vec![PathBuf::from("/tmp/below.txt")], vec![]));
        assert_eq!(drops[1], (vec![PathBuf::from("/tmp/on.txt")], vec![0]));
    }

    thread_local! {
        static SPRUNG_PATH: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
        static SPRUNG_ROWS: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
    }

    fn springing_browser() -> impl IntoElement {
        let nodes = vec![
            TreeNode::new("folder").child(TreeNode::new("inside")),
            TreeNode::new("a"),
            TreeNode::new("b"),
        ];
        let (path, rows) = (use_state(|| vec![2]), use_state(|| vec![1, 2]));
        SPRUNG_PATH.set(Some(path));
        SPRUNG_ROWS.set(Some(rows));
        Browser::new("x", nodes)
            .selection(path)
            .multiple_selection(rows)
            .drop_destination(
                |path: Vec<usize>| path == [0],
                |_: (Vec<PathBuf>, Vec<usize>)| {},
            )
    }

    #[test]
    fn a_drag_that_ends_without_a_drop_chooses_the_path_and_rows_it_found_again() {
        use freya_core::integration::{FileEventName, PlatformEvent};
        let (timers, queue) = crate::platform::Timers::for_tests();
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(
            springing_browser,
            size,
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        let hover = |window: &mut freya_testing::TestingRunner, name| {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(30.0, 10.0),
                file_paths: vec![],
            });
            window.sync_and_update();
        };
        let (path, rows) = (SPRUNG_PATH.get(), SPRUNG_ROWS.get());
        let (path, rows) = (path.expect("the browser's path"), rows.expect("its rows"));
        let chosen = || (path.peek().clone(), rows.peek().clone());
        hover(&mut window, FileEventName::FileHover);
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, spring) in due {
            window.run_in(|| spring());
        }
        window.sync_and_update();
        assert_eq!(chosen(), (vec![0], vec![]));
        hover(&mut window, FileEventName::FileHoverCancelled);
        assert_eq!(chosen(), (vec![2], vec![1, 2]));
    }

    thread_local! {
        static LANDED: std::cell::RefCell<Vec<Vec<usize>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    // Four columns, wider than the window: each level's "0" opens the next, and "1" is a folder of its own.
    fn shortening_browser() -> impl IntoElement {
        let level = |below: Option<Vec<TreeNode>>| -> Vec<TreeNode> {
            let first = below
                .into_iter()
                .flatten()
                .fold(TreeNode::new("0"), TreeNode::child);
            vec![first, TreeNode::new("1").child(TreeNode::new("x"))]
        };
        let nodes = level(Some(level(Some(level(Some(level(None)))))));
        let path = use_state(|| vec![0, 0, 0]);
        Browser::new("x", nodes).selection(path).drop_destination(
            |_: Vec<usize>| true,
            |(_, target): (Vec<PathBuf>, Vec<usize>)| {
                LANDED.with(|landed| landed.borrow_mut().push(target))
            },
        )
    }

    #[test]
    fn a_release_right_after_a_spring_that_shortens_the_path_drops_nowhere() {
        use freya_core::integration::{FileEventName, PlatformEvent};
        let (timers, queue) = crate::platform::Timers::for_tests();
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(
            shortening_browser,
            size,
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        for _ in 0..4 {
            window.sync_and_update();
        }
        let y = (TABLE.body_inset + 1.5 * DISCLOSURE.row_height) as f64;
        let send = |window: &mut freya_testing::TestingRunner, name, x: f64, file: Option<&str>| {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(x, y),
                file_paths: file.map(PathBuf::from).into_iter().collect(),
            });
            window.sync_and_update();
        };
        let drag = |window: &mut freya_testing::TestingRunner, moves: bool| {
            // The second column's folder "1" lies under x = 30 while the window shows the last three columns.
            send(window, FileEventName::FileHover, 30.0, None);
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, spring) in due {
                window.run_in(|| spring());
            }
            for _ in 0..4 {
                window.sync_and_update();
            }
            let x = if moves { 31.0 } else { 30.0 };
            if moves {
                send(window, FileEventName::FileHover, x, None);
            }
            send(window, FileEventName::FileDrop, x, Some("/tmp/f.txt"));
            send(window, FileEventName::FileHoverCancelled, x, None);
            LANDED.with(|landed| landed.borrow_mut().drain(..).collect::<Vec<_>>())
        };
        assert_eq!(drag(&mut window, false), Vec::<Vec<usize>>::new());
        assert_eq!(drag(&mut window, true), vec![vec![0, 1]]);
    }

    #[test]
    fn a_browser_shows_its_last_column_and_each_columns_chosen_row_above_the_bars() {
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(deep_browser, size, |_| {}, 1.0);
        window.sync_and_update();
        let mut path = PATH.get().expect("the browser's path");
        // The path arrives after the browser first lays out, as an app's does once it lists the folders above.
        window.run_in(|| path.set(vec![50; 6]));
        for _ in 0..6 {
            window.sync_and_update();
        }
        let shown = || {
            let frame = FRAME.get();
            frame.min_x() >= 0.0
                && frame.max_x() <= size.width
                && frame.min_y() >= 0.0
                && frame.max_y() <= size.height - BAR
        };
        assert!(shown());
        // Another folder: fewer columns, and the nodes change with the path, as an app's do when it navigates.
        let mut depth = DEPTH.get().expect("the tree's depth");
        for levels in [3, 6] {
            window.run_in(|| {
                depth.set(levels);
                path.set(vec![50; levels]);
            });
            for _ in 0..6 {
                window.sync_and_update();
            }
            assert!(shown(), "after {levels} levels");
        }
    }

    fn two_columns() -> impl IntoElement {
        let folder =
            |index: usize| TreeNode::new(format!("{index}")).icon(Image::system(Symbol::Folder));
        let nodes = (0..10)
            .map(|index| match index {
                5 => (0..10).map(folder).fold(folder(index), TreeNode::child),
                _ => folder(index),
            })
            .collect();
        let selection = use_state(|| vec![5, 5]);
        Browser::new("Columns", nodes)
            .selection(selection)
            .on_selection_frame(|frame| FRAME.set(frame))
    }

    #[test]
    fn dragging_a_columns_divider_sets_its_width_down_to_the_minimum() {
        let size = torin::prelude::Size2D::new(800.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(two_columns, size, |_| {}, 1.0);
        let settle = |window: &mut freya_testing::TestingRunner| {
            for _ in 0..3 {
                window.sync_and_update();
            }
        };
        settle(&mut window);
        let before = FRAME.get().min_x();
        let divider = DISCLOSURE.column_width - DISCLOSURE.column_divider_inset - 5.0;
        let mut drag = |from: f64, to: f64| {
            window.press_cursor((from, 150.0));
            window.move_cursor((to, 150.0));
            window.release_cursor((to, 150.0));
            settle(&mut window);
            FRAME.get().min_x() - before
        };
        assert_eq!(drag(divider as f64, divider as f64 + 50.0), 50.0);
        // NSBrowser's `minColumnWidth`, 100 on macOS 27, stops a narrower drag.
        assert_eq!(
            drag(divider as f64 + 50.0, 0.0),
            DISCLOSURE.min_column_width - DISCLOSURE.column_width
        );
    }

    #[test]
    fn double_clicking_a_columns_divider_fits_it_to_its_longest_name() {
        let size = torin::prelude::Size2D::new(800.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(two_columns, size, |_| {}, 1.0);
        for _ in 0..3 {
            window.sync_and_update();
        }
        let before = FRAME.get().min_x();
        let divider = (DISCLOSURE.column_width - DISCLOSURE.column_divider_inset - 5.0) as f64;
        window.click_cursor((divider, 150.0));
        window.click_cursor((divider, 150.0));
        for _ in 0..3 {
            window.sync_and_update();
        }
        // One-digit names fit in the narrowest fitted width.
        assert_eq!(
            FRAME.get().min_x() - before,
            DISCLOSURE.fitted_column_width[0] - DISCLOSURE.column_width
        );
    }

    thread_local! {
        static RENAMED: std::cell::RefCell<Vec<Vec<usize>>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn renamable() -> impl IntoElement {
        let path = use_state(|| vec![1]);
        Browser::new("Columns", vec![TreeNode::new("a"), TreeNode::new("b")])
            .selection(path)
            .prefers_default_focus(true)
            .rename_action(|path: Vec<usize>| RENAMED.with_borrow_mut(|renamed| renamed.push(path)))
    }

    fn draggable_renamable() -> impl IntoElement {
        let path = use_state(|| vec![0]);
        Browser::new(
            "Columns",
            vec![
                TreeNode::new("a name long enough to press"),
                TreeNode::new("b"),
            ],
        )
        .selection(path)
        .draggable(|_| DragPayload::Text(String::new()))
        .rename_action(|path: Vec<usize>| RENAMED.with_borrow_mut(|renamed| renamed.push(path)))
    }

    #[test]
    fn a_drag_from_the_sole_chosen_name_starts_no_rename() {
        use freya_core::integration::{MouseEventName, PlatformEvent};
        let (timers, queue) = crate::platform::Timers::for_tests();
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(
            draggable_renamable,
            size,
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        let mouse = |window: &mut freya_testing::TestingRunner, name, x: f64| {
            window.send_event(PlatformEvent::Mouse {
                name,
                cursor: (x, 10.0).into(),
                button: Some(MouseButton::Left),
            });
            window.sync_and_update();
        };
        mouse(&mut window, MouseEventName::MouseDown, 40.0);
        mouse(
            &mut window,
            MouseEventName::MouseMove,
            40.0 + 2.0 * DRAG.threshold as f64,
        );
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        assert!(!due.is_empty());
        for (_, pending) in due {
            window.run_in(|| pending());
        }
        assert!(RENAMED.with_borrow(|renamed| renamed.is_empty()));
    }

    #[test]
    fn return_renames_the_sole_chosen_node() {
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(renamable, size, |_| {}, 1.0);
        for _ in 0..3 {
            window.sync_and_update();
        }
        window.press_key(Key::Named(NamedKey::Enter));
        window.sync_and_update();
        assert_eq!(
            RENAMED.with_borrow(|renamed| renamed.clone()),
            vec![vec![1]]
        );
    }

    #[test]
    fn a_right_press_on_another_row_leaves_it_the_only_one_chosen_and_return_renames_it() {
        use freya_core::integration::{MouseEventName, PlatformEvent};
        thread_local! {
            static ROWS: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
            static OPENED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
        }
        let columns = || {
            let (path, rows) = (use_state(|| vec![1]), use_state(|| vec![0, 1]));
            PATH.set(Some(path));
            ROWS.set(Some(rows));
            let nodes = ["a", "b", "c"].map(TreeNode::new).to_vec();
            let browser = Browser::new("Columns", nodes)
                .selection(path)
                .multiple_selection(rows)
                .prefers_default_focus(true)
                .primary_action(|_: Vec<usize>| OPENED.set((OPENED.get().0 + 1, OPENED.get().1)))
                .rename_action(|path: Vec<usize>| {
                    RENAMED.with_borrow_mut(|renamed| renamed.push(path));
                });
            // The keys the app hears: ⌘↓ is the browser's.
            rect()
                .expanded()
                .on_key_down(|_| OPENED.set((OPENED.get().0, OPENED.get().1 + 1)))
                .child(browser)
        };
        let size = torin::prelude::Size2D::new(600.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(columns, size, |_| {}, 1.0);
        for _ in 0..3 {
            window.sync_and_update();
        }
        let press = |window: &mut freya_testing::TestingRunner, row: f32| {
            let y = TABLE.body_inset + (row + 0.5) * DISCLOSURE.row_height;
            window.send_event(PlatformEvent::Mouse {
                name: MouseEventName::MouseDown,
                cursor: CursorPoint::new(60.0, f64::from(y)),
                button: Some(MouseButton::Right),
            });
            window.sync_and_update();
        };
        let (path, rows) = (PATH.get(), ROWS.get());
        let (path, rows) = (path.expect("the path"), rows.expect("the rows"));
        let chosen = || (path.peek().clone(), rows.peek().clone());
        press(&mut window, 0.0);
        assert_eq!(chosen(), (vec![0], vec![0, 1]));
        press(&mut window, 2.0);
        assert_eq!(chosen(), (vec![2], vec![2]));
        window.press_key(Key::Named(NamedKey::Enter));
        window.sync_and_update();
        assert_eq!(RENAMED.with_borrow(|renamed| renamed.clone()), [vec![2]]);
        window.send_event(PlatformEvent::Keyboard {
            name: freya_core::integration::KeyboardEventName::KeyDown,
            key: Key::Named(NamedKey::ArrowDown),
            code: Code::ArrowDown,
            modifiers: Modifiers::META,
        });
        window.sync_and_update();
        assert_eq!(OPENED.get(), (1, 0));
    }

    #[test]
    fn an_assistive_app_can_press_a_columns_row() {
        let columns = || {
            Browser::new("Columns", vec![TreeNode::new("a"), TreeNode::new("b")])
                .selection(use_state(Vec::new))
        };
        let size = torin::prelude::Size2D::new(300.0, 200.0);
        let (mut window, ()) = freya_testing::TestingRunner::new(columns, size, |_| {}, 1.0);
        window.sync_and_update();
        let rows = window.find_many(|_, element| {
            let node = element.accessibility().builder.clone();
            (node.role() == AccessibilityRole::TreeItem)
                .then(|| node.supports_action(AccessibilityAction::Click))
        });
        assert_eq!(rows, [true, true]);
    }
}
