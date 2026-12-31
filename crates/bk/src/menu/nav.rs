use super::*;

#[derive(Default)]
pub(super) struct HoverState {
    pub(super) last: Option<(Instant, CursorPoint)>,
    pub(super) pending: Option<HoverPending>,
    pub(super) generation: u64,
    // The row the menu opened under: AppKit lights it only once the pointer moves.
    pub(super) opened_under: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct HoverPending {
    pub(super) generation: u64,
    pub(super) target_index: usize,
    pub(super) from: CursorPoint,
    pub(super) to_top: CursorPoint,
    pub(super) to_bottom: CursorPoint,
}

pub(super) fn point_in_triangle(
    p: CursorPoint,
    a: CursorPoint,
    b: CursorPoint,
    c: CursorPoint,
) -> bool {
    let sign = |p1: CursorPoint, p2: CursorPoint, p3: CursorPoint| {
        (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
    };
    let d1 = sign(p, a, b);
    let d2 = sign(p, b, c);
    let d3 = sign(p, c, a);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

pub(super) fn first_selectable(items: &[MenuItem]) -> Option<usize> {
    items.iter().position(|item| item.selectable())
}

pub(super) fn last_selectable(items: &[MenuItem]) -> Option<usize> {
    items.iter().rposition(|item| item.selectable())
}

pub(super) fn next_selectable(
    items: &[MenuItem],
    current: Option<usize>,
    delta: isize,
) -> Option<usize> {
    let len = items.len();
    if len == 0 {
        return None;
    }
    let start = current
        .map(|i| (i as isize + delta).rem_euclid(len as isize) as usize)
        .unwrap_or_else(|| if delta > 0 { 0 } else { len - 1 });
    let mut index = start;
    loop {
        if items[index].selectable() {
            return Some(index);
        }
        index = (index as isize + delta.signum()).rem_euclid(len as isize) as usize;
        if index == start {
            return None;
        }
    }
}

pub(super) fn activate_at(items: &[MenuItem], index: usize) -> Option<String> {
    match items.get(index)? {
        MenuItem::Action { id, enabled, .. } if *enabled => Some(id.clone()),
        _ => None,
    }
}

pub(super) fn activate_or_open(ctx: &SubmenuCtx, items: &[MenuItem], index: usize) {
    if let Some(id) = activate_at(items, index) {
        (ctx.choose)(index, id);
    } else if let Some(MenuItem::Submenu { items: sub, .. }) = items.get(index) {
        open_child_popup(ctx, index, sub, items, true);
    }
}

/// `NSMenu`'s type select: letters typed without a pause light the first row whose title starts with them.
#[derive(Default)]
pub(super) struct TypeSelect {
    letters: String,
    last: Option<Instant>,
}

impl TypeSelect {
    pub(super) fn typing(&self) -> bool {
        self.last
            .is_some_and(|last| last.elapsed() < TYPE_SELECT_PAUSE)
    }

    pub(super) fn find(&mut self, typed: &str, items: &[MenuItem]) -> Option<usize> {
        if !self.typing() {
            self.letters.clear();
        }
        self.letters.push_str(&search::fold(typed));
        self.last = Some(Instant::now());
        items.iter().position(|item| {
            item.selectable()
                && item
                    .label()
                    .is_some_and(|label| search::fold(label).starts_with(&self.letters))
        })
    }
}

#[cfg(test)]
mod tests;
