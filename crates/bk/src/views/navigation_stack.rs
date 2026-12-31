//! A stack of pages that the app edits as a path, and the push and pop of UIKit.

use std::borrow::Cow;

use ctdesign::{NAVIGATION_DIM, NAVIGATION_PARALLAX, Rgba};
use freya_core::prelude::*;
use torin::prelude::{Position, Size};

use crate::animation::{pixel_aligned, use_animated_opacity};
use crate::controls::Button;
use crate::elements::forward_key;
use crate::styles::Animation;
use crate::theme::color;

/// SwiftUI's `NavigationPath`, typed: the routes pushed over the root page, last on top.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationPath<R> {
    routes: Vec<R>,
}

impl<R> Default for NavigationPath<R> {
    fn default() -> Self {
        Self { routes: Vec::new() }
    }
}

impl<R> NavigationPath<R> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, route: R) {
        self.routes.push(route);
    }

    pub fn pop(&mut self) -> Option<R> {
        self.routes.pop()
    }

    pub fn truncate(&mut self, len: usize) {
        self.routes.truncate(len);
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }
}

// Where page `index` is, in pixels from the left edge, when the stack shows page `position` (a fraction while it moves): the pages
// above come in from the right edge and the pages below leave PARALLAX of the width to the left (0 on macOS: the page below stays).
fn page_offset(index: usize, position: f32, width: f32) -> f32 {
    let behind = index as f32 - position;
    if behind >= 0.0 {
        behind * width
    } else {
        NAVIGATION_PARALLAX * width * behind.max(-1.0)
    }
}

fn page_dim(index: usize, position: f32) -> f32 {
    NAVIGATION_DIM * (position - index as f32).clamp(0.0, 1.0)
}

// Under Reduce Motion the pages stay in place and cross-fade.
fn page_opacity(index: usize, position: f32) -> f32 {
    (1.0 - (index as f32 - position).abs()).max(0.0)
}

fn visible(position: f32, pages: usize) -> std::ops::RangeInclusive<usize> {
    let low = (position.floor().max(0.0) as usize).min(pages.saturating_sub(1));
    let high = (position.ceil().max(0.0) as usize).min(pages.saturating_sub(1));
    low..=high
}

/// SwiftUI's `NavigationStack`: the root page, and one page per route of the path through `destination`.
#[derive(PartialEq)]
pub struct NavigationStack<R: Clone + PartialEq + 'static> {
    path: State<NavigationPath<R>>,
    root: Element,
    destination: Callback<R, Element>,
    key: DiffKey,
}

impl<R: Clone + PartialEq + 'static> NavigationStack<R> {
    pub fn new<V: IntoElement + 'static>(
        path: State<NavigationPath<R>>,
        root: impl IntoElement,
        destination: impl Fn(&R) -> V + 'static,
    ) -> Self {
        Self {
            path,
            root: root.into_element(),
            destination: Callback::new(move |route: R| destination(&route).into_element()),
            key: DiffKey::None,
        }
    }
}

/// The path of the `NavigationStack` above, so a deep child pushes and pops without a callback chain.
pub fn use_navigation_path<R: Clone + 'static>() -> State<NavigationPath<R>> {
    consume_context()
}

/// SwiftUI's `NavigationLink(value:)`: a button that pushes `route` onto the path of the stack above it.
#[derive(PartialEq)]
pub struct NavigationLink<R: Clone + PartialEq + 'static> {
    label: Cow<'static, str>,
    route: R,
    key: DiffKey,
}

impl<R: Clone + PartialEq + 'static> NavigationLink<R> {
    pub fn new(label: impl Into<Cow<'static, str>>, route: R) -> Self {
        Self {
            label: label.into(),
            route,
            key: DiffKey::None,
        }
    }
}

impl<R: Clone + PartialEq + 'static> KeyExt for NavigationLink<R> {
    fn key_mut(&mut self) -> &mut DiffKey {
        &mut self.key
    }
}

impl<R: Clone + PartialEq + 'static> Component for NavigationLink<R> {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let path = try_consume_context::<State<NavigationPath<R>>>();
        let route = self.route.clone();
        Button::new(self.label.clone())
            .disabled(path.is_none())
            .on_press(move |_| {
                if let Some(mut path) = path {
                    path.write().push(route.clone());
                }
            })
    }
}

impl<R: Clone + PartialEq + 'static> KeyExt for NavigationStack<R> {
    fn key_mut(&mut self) -> &mut DiffKey {
        &mut self.key
    }
}

impl<R: Clone + PartialEq + 'static> Component for NavigationStack<R> {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        use_provide_context(|| self.path);
        let mut shown = self.path.read().routes.clone();
        let mut size = use_state(|| 0.0f32);
        let mut last_shown = use_state(Vec::<R>::new);
        let depth = shown.len();
        let target = depth as f32;
        let position = use_animated_opacity(target, Animation::None);
        if position != target {
            shown.extend(last_shown.peek().iter().skip(depth).cloned());
        }
        if *last_shown.peek() != shown {
            last_shown.set(shown.clone());
        }
        let width = *size.read();
        let dissolves = crate::theme::resolved().reduced_motion;
        let pages = visible(position, shown.len() + 1);
        let top = *pages.end();
        let left_edge = move |index: usize| {
            if dissolves {
                0.0
            } else {
                pixel_aligned(page_offset(index, position, width))
            }
        };
        rect()
            .width(Size::fill())
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .on_sized(move |event: Event<SizedEventData>| {
                size.set_if_modified(event.area.width());
            })
            .children(pages.map(|index| {
                let page = if index == 0 {
                    self.root.clone()
                } else {
                    self.destination.call(shown[index - 1].clone())
                };
                let dim = page_dim(index, position);
                let left = left_edge(index);
                // Freya paints by depth, not page by page: a page ends where the one over it begins, or their texts mix.
                let (clip, laid_out) = if index < top && !dissolves {
                    (Size::px(left_edge(index + 1) - left), Size::px(width))
                } else {
                    (Size::fill(), Size::fill())
                };
                rect()
                    .key(index)
                    .position(Position::new_absolute().left(left).top(0.0))
                    .width(clip)
                    .height(Size::fill())
                    .overflow(Overflow::Clip)
                    .maybe(dissolves, |el| el.opacity(page_opacity(index, position)))
                    .child(
                        rect()
                            .width(laid_out)
                            .height(Size::fill())
                            .center()
                            .child(page)
                            .maybe_child((dim > 0.0).then(|| {
                                rect()
                                    .position(Position::new_absolute().left(0.0).top(0.0))
                                    .width(Size::fill())
                                    .height(Size::fill())
                                    .background(color(Rgba {
                                        a: dim,
                                        ..Rgba::TRANSPARENT
                                    }))
                            })),
                    )
            }))
    }
}

#[cfg(test)]
mod tests;
