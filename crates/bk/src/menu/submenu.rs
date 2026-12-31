use super::*;

pub(super) fn item_top(index: usize, items: &[MenuItem], m: MenuPalette) -> f32 {
    items[..index].iter().map(|item| item.height(m)).sum()
}

pub(super) fn submenu_positioner(opens_left: bool) -> (PopupAnchor, PopupGravity) {
    if opens_left {
        (PopupAnchor::TopLeft, PopupGravity::BottomLeft)
    } else {
        (PopupAnchor::TopRight, PopupGravity::BottomRight)
    }
}

// In the parent's surface coordinates, as a child popup's anchor comes: `parent_width` and the row both sit inside the
// shadow margin the kit draws around a popup the system does not frame.
pub(super) fn submenu_anchor_rect(
    index: usize,
    items: &[MenuItem],
    m: MenuPalette,
    parent_width: f32,
    shift: f32,
    margin: f32,
) -> (i32, i32, u32, u32) {
    (
        margin as i32,
        (margin + item_top(index, items, m) + m.padding - shift) as i32,
        (parent_width - 2.0 * margin).max(1.0) as u32,
        m.item_height as u32,
    )
}

#[derive(Clone)]
pub(super) struct SubmenuCtx {
    pub(super) popup: Option<PopupHandle>,
    pub(super) popups: Option<Popups>,
    pub(super) m: MenuPalette,
    pub(super) size: (f32, f32),
    pub(super) margin: f32,
    pub(super) palette_source: PaletteSource,
    pub(super) on_activate: Rc<dyn Fn(String)>,
    pub(super) on_dismiss_all: Rc<dyn Fn()>,
    pub(super) choose: Rc<dyn Fn(usize, String)>,
    pub(super) open_child_id: Rc<Cell<Option<PopupId>>>,
    pub(super) open_child_index: State<Option<usize>>,
    pub(super) opens_left: bool,
    pub(super) delegate: Option<MenuDelegate>,
}

impl SubmenuCtx {
    pub(super) fn open_child(&self) -> Option<usize> {
        self.open_child_index.try_peek().and_then(|index| *index)
    }

    pub(super) fn close_child(&self) {
        if let Some(id) = self.open_child_id.take()
            && let Some(popups) = &self.popups
        {
            popups.close(id);
        }
        show_open_child(self.open_child_index, None);
    }

    fn child_view(&self, items: Vec<MenuItem>, submenu: Option<String>) -> MenuView {
        let on_activate = self.on_activate.clone();
        let on_dismiss_all = self.on_dismiss_all.clone();
        let mut view = MenuView::new(items, move |id| on_activate(id), move || on_dismiss_all());
        view.delegate = self.delegate.clone().filter(|_| submenu.is_some());
        view.submenu = submenu;
        self.palette_source.inherit(view)
    }
}

// A submenu's timers and dismissal can come after its parent menu and the state are gone.
fn show_open_child(mut open_child_index: State<Option<usize>>, index: Option<usize>) {
    if open_child_index
        .try_peek()
        .is_some_and(|open| *open != index)
        && let Some(mut open) = open_child_index.try_write()
    {
        *open = index;
    }
}

/// With `by_key` the submenu opens on its first row, as AppKit's; under the pointer it lights none.
pub(super) fn open_child_popup(
    ctx: &SubmenuCtx,
    index: usize,
    sub_items: &[MenuItem],
    parent_items: &[MenuItem],
    by_key: bool,
) {
    let Some(popup) = &ctx.popup else { return };
    if ctx.open_child_id.get().is_some() && ctx.open_child() == Some(index) {
        return;
    }
    ctx.close_child();
    let submenu = match parent_items.get(index) {
        Some(MenuItem::Submenu { id, .. }) => id.clone(),
        _ => None,
    };
    if let (Some(delegate), Some(id)) = (&ctx.delegate, &submenu) {
        (delegate.will_open)(id);
    }
    let m = ctx.m;
    let child_size = MenuView::preferred_size(sub_items, m);
    let (open_child_id, open_child_index) = (ctx.open_child_id.clone(), ctx.open_child_index);
    let dismissed_id = Rc::new(Cell::new(None::<PopupId>));
    let on_dismissed = {
        let dismissed_id = dismissed_id.clone();
        move || {
            if dismissed_id.get() == open_child_id.get() {
                open_child_id.set(None);
                show_open_child(open_child_index, None);
            }
        }
    };
    let inset = m.padding;
    let (anchor, gravity) = submenu_positioner(ctx.opens_left);
    let spec = PopupSpec {
        anchor_rect: submenu_anchor_rect(
            index,
            parent_items,
            m,
            ctx.size.0,
            popup.scroll_shift(),
            ctx.margin,
        ),
        anchor,
        gravity,
        offset: (
            if ctx.opens_left { 1 } else { -1 } * ctdesign::MENU_SUBMENU_OVERLAP as i32,
            -(inset as i32),
        ),
        size: (child_size.0 as u32, child_size.1 as u32),
        constraint_adjustment: PopupConstraintAdjustment {
            flip_x: true,
            slide_y: true,
            resize_y: true,
            ..PopupConstraintAdjustment::default()
        },
        grab: true,
        sheet: false,
        control_center: false,
        search_suggestions: false,
        on_dismissed: Some(Rc::new(on_dismissed)),
        turn: 0.0,
    };
    let child_view = ctx
        .child_view(sub_items.to_vec(), submenu)
        .with_popup_spec(spec.clone());
    let child_view = MenuView {
        lights_first: by_key,
        ..child_view
    };
    let id = popup.open_child(spec, AppComponent::new(child_view));
    dismissed_id.set(Some(id));
    ctx.open_child_id.set(Some(id));
    show_open_child(ctx.open_child_index, Some(index));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_submenu_anchors_on_its_row_inside_the_kits_shadow_margin() {
        let m = ctdesign::MENU_LIGHT;
        assert_eq!(
            submenu_anchor_rect(0, &[], m, 200.0 + 62.0, 0.0, 31.0),
            (31, (31.0 + m.padding) as i32, 200, m.item_height as u32)
        );
        assert_eq!(submenu_anchor_rect(0, &[], m, 200.0, 0.0, 0.0).2, 200);
    }
}
