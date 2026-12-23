use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use freya_core::prelude::*;
use torin::prelude::{Position, Size, Size2D};

use crate::animation::{use_animated, use_animated_opacity};
use crate::elements::forward_key;
use crate::layout::direction::{ambient, mirrored_x};
use crate::layout::{Layout, Placement};
use crate::styles::{Animation, LayoutDirection};

/// Subviews side by side, centred in their line, that go on in a new line when one does not fit. The container needs a width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowLayout {
    pub spacing: f32,
    pub line_spacing: f32,
}

impl FlowLayout {
    pub const fn new(spacing: f32) -> Self {
        Self {
            spacing,
            line_spacing: spacing,
        }
    }

    /// The subviews of each line; one wider than the line gets a line of its own.
    fn lines<'a>(&self, subviews: &'a [Size2D], available: f32) -> Vec<&'a [Size2D]> {
        let mut lines = Vec::new();
        let (mut start, mut used) = (0, 0.0);
        for (index, subview) in subviews.iter().enumerate() {
            let next = used + self.spacing + subview.width;
            if index > start && next > available {
                lines.push(&subviews[start..index]);
                start = index;
            }
            used = if index == start { subview.width } else { next };
        }
        if start < subviews.len() {
            lines.push(&subviews[start..]);
        }
        lines
    }
}

impl Layout for FlowLayout {
    fn place_subviews(&self, proposal: Size2D, subviews: &[Size2D]) -> Placement {
        let mut origins = Vec::with_capacity(subviews.len());
        let (mut widest, mut y) = (0.0f32, 0.0);
        for line in self.lines(subviews, proposal.width) {
            let height = line.iter().map(|size| size.height).fold(0.0, f32::max);
            let mut x = 0.0;
            for size in line {
                origins.push((x, y + (height - size.height) / 2.0));
                widest = widest.max(x + size.width);
                x += size.width + self.spacing;
            }
            y += height + self.line_spacing;
        }
        Placement {
            size: Size2D::new(widest, (y - self.line_spacing).max(0.0)),
            origins,
        }
    }
}

/// A [`Layout`] over the width it is offered whose subviews spring to their new places, as SwiftUI's
/// `.animation(_:value:)` on a layout. One that comes later fades in, and one that goes fades out where it was; give
/// each a `.key(..)`.
#[derive(PartialEq)]
pub struct AnimatedLayout<L: Layout> {
    layout: L,
    animation: Animation,
    subviews: Vec<Element>,
    key: DiffKey,
}

impl<L: Layout> AnimatedLayout<L> {
    pub fn new(layout: L, animation: Animation) -> Self {
        Self {
            layout,
            animation,
            subviews: Vec::new(),
            key: DiffKey::None,
        }
    }

    pub fn child(mut self, subview: impl IntoElement) -> Self {
        self.subviews.push(subview.into_element());
        self
    }

    pub fn children(self, subviews: impl IntoIterator<Item = impl IntoElement>) -> Self {
        subviews.into_iter().fold(self, Self::child)
    }

    fn keyed(&self) -> Vec<(DiffKey, Element)> {
        self.subviews
            .iter()
            .enumerate()
            .map(|(index, subview)| {
                let (Element::Component { key, .. } | Element::Element { key, .. }) = subview;
                let key = match key {
                    DiffKey::U64(_) => key.clone(),
                    _ => DiffKey::DefaultU64(index as u64),
                };
                (key, subview.clone())
            })
            .collect()
    }
}

impl<L: Layout> KeyExt for AnimatedLayout<L> {
    fn key_mut(&mut self) -> &mut DiffKey {
        &mut self.key
    }
}

impl<L: Layout> Component for AnimatedLayout<L> {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let mut width = use_state(|| 0.0f32);
        let sizes = use_state(HashMap::<DiffKey, Size2D>::new);
        let last = use_hook(|| Rc::new(RefCell::new(Vec::<(DiffKey, Element)>::new())));
        let last_height = use_hook(|| Rc::new(Cell::new(0.0f32)));
        let mut is_placed = use_state(|| false);

        let current = self.keyed();
        // A subview that has faded out drops its size.
        let leaving: Vec<_> = last
            .take()
            .into_iter()
            .filter(|(key, _)| {
                sizes.read().contains_key(key) && !current.iter().any(|(other, _)| other == key)
            })
            .collect();

        let available = *width.read();
        let known: Option<Vec<Size2D>> = current
            .iter()
            .map(|(key, _)| sizes.read().get(key).copied())
            .collect();
        let origins = known.filter(|_| available > 0.0).map(|known| {
            let proposal = Size2D::new(available, f32::INFINITY);
            let placement = self.layout.place_subviews(proposal, &known);
            last_height.set(placement.size.height);
            let mirrored = ambient() == LayoutDirection::RightToLeft;
            placement
                .origins
                .iter()
                .zip(&known)
                .map(|(&(x, y), size)| match mirrored {
                    true => (mirrored_x(x, size.width, available), y),
                    false => (x, y),
                })
                .collect::<Vec<_>>()
        });
        let animated = *is_placed.read();
        let height = use_animated(
            last_height.get(),
            if animated {
                self.animation
            } else {
                Animation::None
            },
        );
        let has_origins = origins.is_some();
        use_side_effect_with_deps(&has_origins, move |has| {
            if *has {
                is_placed.set_if_modified(true);
            }
        });

        let placed =
            |(key, content): &(DiffKey, Element), place: Option<(f32, f32)>, leaves| Placed {
                key: key.clone(),
                content: content.clone(),
                place,
                leaves,
                fades_in: animated,
                available,
                animation: self.animation,
                sizes,
            };
        let gone: Vec<_> = leaving
            .iter()
            .map(|subview| placed(subview, None, true))
            .collect();
        let shown: Vec<_> = current
            .iter()
            .enumerate()
            .map(|(index, subview)| {
                let place = origins.as_ref().and_then(|origins| origins.get(index));
                placed(subview, place.copied(), false)
            })
            .collect();
        last.replace(leaving.into_iter().chain(current).collect());
        rect()
            .width(Size::fill())
            .height(Size::px(height))
            .on_sized(move |event: Event<SizedEventData>| width.set_if_modified(event.area.width()))
            .children(gone)
            .children(shown)
    }
}

/// Measures its subview and moves it to `place`; without a place it stays where it was.
#[derive(PartialEq)]
struct Placed {
    key: DiffKey,
    content: Element,
    place: Option<(f32, f32)>,
    leaves: bool,
    fades_in: bool,
    available: f32,
    animation: Animation,
    sizes: State<HashMap<DiffKey, Size2D>>,
}

impl Component for Placed {
    fn render(&self) -> impl IntoElement {
        let (leaves, mut sizes) = (self.leaves, self.sizes);
        let last = use_hook(|| Rc::new(Cell::new(None::<(f32, f32)>)));
        let had_place = last.get().is_some();
        let place = self.place.or(last.get());
        last.set(place);
        let when = |animates: bool| match animates {
            true => self.animation,
            false => Animation::None,
        };
        let (x, y) = place.unwrap_or_default();
        let x = use_animated(x, when(had_place));
        let y = use_animated(y, when(had_place));
        let fades_in = use_hook(|| self.fades_in);
        let is_shown = place.is_some() && !leaves;
        let opacity = use_animated_opacity(f32::from(is_shown), when(fades_in || leaves));
        let is_gone = leaves && opacity <= 0.01;
        let key = self.key.clone();
        use_side_effect_with_deps(&is_gone, {
            let key = key.clone();
            move |is_gone| {
                if *is_gone {
                    sizes.write().remove(&key);
                }
            }
        });
        rect()
            .position(Position::new_absolute().left(x).top(y))
            .opacity(opacity.clamp(0.0, 1.0))
            .interactive(!leaves)
            .max_width(Size::px(self.available.max(1.0)))
            .on_sized(move |event: Event<SizedEventData>| {
                let size = event.area.size;
                if !leaves && sizes.peek().get(&key) != Some(&size) {
                    sizes.write().insert(key.clone(), size);
                }
            })
            .child(self.content.clone())
    }

    fn render_key(&self) -> DiffKey {
        self.key.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use freya_core::elements::label::Label;
    use freya_testing::TestingRunner;

    use super::*;
    use crate::elements::Text;

    #[test]
    fn a_subview_that_does_not_fit_starts_a_line() {
        let lines = |widths: &[f32]| -> Vec<usize> {
            let sizes: Vec<_> = widths
                .iter()
                .map(|width| Size2D::new(*width, 10.0))
                .collect();
            let flow = FlowLayout::new(5.0);
            flow.lines(&sizes, 100.0)
                .iter()
                .map(|line| line.len())
                .collect()
        };
        assert!(lines(&[]).is_empty());
        assert_eq!(lines(&[45.0, 50.0]), [2]);
        assert_eq!(lines(&[45.0, 51.0]), [1, 1]);
        assert_eq!(lines(&[200.0, 10.0, 10.0]), [1, 2]);
        assert_eq!(lines(&[10.0, 200.0, 10.0]), [1, 1, 1]);
    }

    #[test]
    fn a_lower_subview_is_centred_in_its_line() {
        let sizes = [Size2D::new(40.0, 24.0), Size2D::new(20.0, 20.0)];
        let flow = FlowLayout::new(6.0);
        let wide = flow.place_subviews(Size2D::new(100.0, 0.0), &sizes);
        assert_eq!(wide.origins, [(0.0, 0.0), (46.0, 2.0)]);
        assert_eq!(wide.size, Size2D::new(66.0, 24.0));
        let narrow = flow.place_subviews(Size2D::new(50.0, 0.0), &sizes);
        assert_eq!(narrow.size, Size2D::new(40.0, 50.0));
    }

    thread_local!(static WORDS: Cell<Option<State<Vec<&'static str>>>> = const { Cell::new(None) });

    #[test]
    fn a_subview_leaves_in_place_and_the_next_takes_its_place() {
        let (mut window, _) = TestingRunner::new(
            || {
                let words = use_state(|| vec!["one", "two"]);
                WORDS.set(Some(words));
                let animation = Animation::Ease { duration_ms: 40 };
                AnimatedLayout::new(FlowLayout::new(4.0), animation).children(
                    words
                        .read()
                        .iter()
                        .map(|word| rect().key(*word).child(Text::new(*word)))
                        .collect::<Vec<_>>(),
                )
            },
            Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        let left = |window: &TestingRunner, word: &str| {
            window.find(|node, element| {
                let text = Label::try_downcast(element)?;
                (text.text == word).then(|| node.layout().area.min_x())
            })
        };
        let settle = |window: &mut TestingRunner| {
            window.poll(Duration::from_millis(5), Duration::from_millis(300));
            window.sync_and_update();
        };
        settle(&mut window);
        assert_eq!(left(&window, "one"), Some(0.0));
        assert!(left(&window, "two").is_some_and(|x| x > 4.0));
        let mut words = WORDS.get().expect("the words");
        window.run_in(|| words.set(vec!["two", "three"]));
        window.sync_and_update();
        assert_eq!(left(&window, "one"), Some(0.0));
        settle(&mut window);
        assert_eq!(left(&window, "one"), None);
        assert_eq!(left(&window, "two"), Some(0.0));
        assert!(left(&window, "three").is_some_and(|x| x > 4.0));
    }
}
