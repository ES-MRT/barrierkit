use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction, Gaps, Size};

use crate::animation::{pixel_aligned, use_animated};
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::environment::use_is_enabled;
use crate::interaction::{control_state, use_interaction};
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    ControlState, DisclosureGroupStyle, GroupBoxStyle, LayoutDirection, Paints, Theme, resolve,
};
use crate::symbol::{Symbol, stroked_symbol};
use crate::views::list::ListRow;

// A right chevron that turns to point down as `progress` goes from 0 to 1, and moves from `closed` to `open`.
pub(crate) fn turning_chevron(
    chevron: impl IntoElement,
    progress: f32,
    closed: (f32, f32),
    open: (f32, f32),
) -> Rect {
    let at = |from: f32, to: f32| from + (to - from) * progress;
    rect()
        .offset_x(at(closed.0, open.0))
        .offset_y(at(closed.1, open.1))
        .child(rect().rotate(90.0 * progress).child(chevron))
}

// The rows of a disclosure unrolling from under their header: `progress` 1 is the natural height, which `measured` keeps from the last layout.
pub(crate) fn drawer(
    progress: f32,
    mut measured: State<f32>,
    children: impl IntoIterator<Item = Element>,
) -> Rect {
    let height = *measured.read();
    let unrolled = pixel_aligned(progress * height);
    rect()
        .width(Size::fill())
        .height(if progress < 1.0 {
            Size::px(unrolled)
        } else {
            Size::auto()
        })
        .offset_y(unrolled - height)
        .maybe(progress < 1.0, |el| el.overflow(Overflow::Clip))
        .direction(Direction::Vertical)
        .child(
            rect()
                .width(Size::fill())
                .direction(Direction::Vertical)
                .on_sized(move |event: Event<SizedEventData>| {
                    measured.set_if_modified(event.data().area.size.height);
                })
                .children(children),
        )
}

#[derive(PartialEq)]
pub struct GroupBox {
    label: Option<Cow<'static, str>>,
    children: Vec<Element>,
    style: Theme,
    overrides: Overrides,
    key: DiffKey,
}

impl GroupBox {
    pub fn new(label: Option<Cow<'static, str>>) -> Self {
        Self {
            label,
            children: Vec::new(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
            key: DiffKey::None,
        }
    }

    pub fn style(mut self, restyle: impl Fn(GroupBoxStyle) -> GroupBoxStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

forward_key!(GroupBox);

forward_overrides!(GroupBox);

impl Component for GroupBox {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: GroupBoxStyle = resolve(&self.style);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let root = rect()
            .direction(Direction::Vertical)
            .spacing(style.spacing)
            .a11y_role(AccessibilityRole::Group)
            .maybe(self.label.is_some(), |el| {
                el.a11y_alt(self.label.as_deref().unwrap_or_default())
            })
            .maybe_child(self.label.clone().map(|label| {
                rect()
                    .height(Size::px(style.label_height))
                    .padding(Gaps::new(0.0, 0.0, 0.0, style.label_inset))
                    .child(text(
                        label,
                        style.font,
                        paints.color(style.label.resolve(state)),
                    ))
            }))
            .child(
                rect()
                    .direction(Direction::Vertical)
                    .cross_align(Alignment::Center)
                    .padding(Gaps::new_all(style.padding))
                    .corner_radius(style.shape.corner_radius(
                        0.0,
                        0.0,
                        LayoutDirection::LeftToRight,
                    ))
                    .painted(&paints, &style.background)
                    .bordered(&paints, style.border.as_ref())
                    .children(self.children.clone()),
            );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct DisclosureGroup {
    label: Cow<'static, str>,
    expanded: bool,
    is_expanded: Option<State<bool>>,
    children: Vec<Element>,
    style: Theme,
    overrides: Overrides,
    key: DiffKey,
}

impl DisclosureGroup {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            expanded: false,
            is_expanded: None,
            children: Vec::new(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
            key: DiffKey::None,
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(DisclosureGroupStyle) -> DisclosureGroupStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The open state in the caller's hands, as SwiftUI's `DisclosureGroup(isExpanded:)`; it wins over `expanded`.
    pub fn is_expanded(mut self, expanded: State<bool>) -> Self {
        self.is_expanded = Some(expanded);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

forward_key!(DisclosureGroup);

forward_overrides!(DisclosureGroup);

impl Component for DisclosureGroup {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: DisclosureGroupStyle = resolve(&self.style);
        let initial = self.expanded;
        let own = use_state(|| initial);
        let mut expanded = self.is_expanded.unwrap_or(own);
        let interaction = use_interaction();
        let disabled = !use_is_enabled();
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let open = *expanded.read();
        let progress = use_animated(f32::from(u8::from(open)), style.animation);
        let measured = use_state(|| 0.0f32);
        let in_list = try_consume_context::<ListRow>().is_some();
        let header = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_expanded(open))
            .height(Size::px(style.row_height))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .maybe(!disabled, |el| el.on_press(move |_| expanded.toggle()))
            .child(
                rect()
                    .width(Size::px(style.lead_width))
                    .center()
                    .child(turning_chevron(
                        stroked_symbol(
                            Symbol::ChevronRight,
                            style.chevron_size.0,
                            style.chevron_size.1,
                            paints.color(style.chevron.resolve(state)),
                        ),
                        if in_list {
                            f32::from(u8::from(open))
                        } else {
                            progress
                        },
                        style.chevron_offset,
                        style.open_chevron_offset,
                    )),
            )
            .child(text(
                self.label.clone(),
                style.font,
                paints.color(style.label.resolve(state)),
            ));
        let root = rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .child(interaction.focus_ring(header, 0.0))
            .maybe(open || progress > 0.0, |el| {
                el.child(
                    drawer(
                        progress,
                        measured,
                        [rect()
                            .width(Size::fill())
                            .direction(Direction::Vertical)
                            .maybe(!in_list, |el| el.cross_align(Alignment::Center))
                            .children(self.children.clone())
                            .into_element()],
                    )
                    .padding(Gaps::new(0.0, 0.0, 0.0, style.indent)),
                )
            });
        self.overrides.apply(root)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use freya_testing::TestingRunner;
    use torin::prelude::Area;

    use super::*;
    use crate::views::list::List;

    fn child(name: &'static str) -> Rect {
        rect()
            .a11y_alt(name)
            .width(Size::px(40.0))
            .height(Size::px(20.0))
    }

    fn area(window: &TestingRunner, name: &str) -> Option<Area> {
        window.find(|node, element| {
            (element.accessibility().builder.label() == Some(name)).then(|| node.layout().area)
        })
    }

    fn window(view: fn() -> Element) -> TestingRunner {
        let page = move || rect().width(Size::px(200.0)).child(view());
        let (mut window, ()) = TestingRunner::new(page, (200.0, 200.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        window
    }

    #[test]
    fn a_group_box_hugs_its_content_unless_the_content_fills() {
        let hugging = || {
            GroupBox::new(Some("Box".into()))
                .child(child("a"))
                .into_element()
        };
        let filling = || {
            GroupBox::new(Some("Box".into()))
                .child(rect().width(Size::fill()).height(Size::px(20.0)))
                .into_element()
        };
        let wide = |view| area(&window(view), "Box").map(|area| area.width());
        assert_eq!(
            wide(hugging),
            Some(40.0 + 2.0 * ctdesign::GROUP_BOX.padding)
        );
        assert_eq!(wide(filling), Some(200.0));
    }

    #[test]
    fn a_disclosure_group_centers_its_content_outside_a_list_alone() {
        let group = || {
            DisclosureGroup::new("Group")
                .expanded(true)
                .child(child("content"))
                .into_element()
        };
        let listed = || {
            List::new("Rows", vec!["Group".into()])
                .row(|_| {
                    DisclosureGroup::new("Group")
                        .expanded(true)
                        .child(child("content"))
                })
                .into_element()
        };
        let middle = |view| area(&window(view), "content").map(|area| area.center().x);
        assert_eq!(middle(group), Some(100.0));
        assert!(middle(listed).is_some_and(|x| x < 90.0));
    }

    #[test]
    fn a_disclosure_group_alone_opens_on_the_default_spring() {
        let view = || {
            DisclosureGroup::new("Group")
                .child(child("content"))
                .into_element()
        };
        let mut window = window(view);
        window.click_cursor((20.0, 8.0));
        window.sync_and_update();
        window.poll(Duration::from_millis(5), Duration::from_millis(320));
        let early = area(&window, "content").map(|area| area.min_y());
        window.poll(Duration::from_millis(5), Duration::from_millis(400));
        let settled = area(&window, "content").map(|area| area.min_y());
        assert!(early.is_some() && early < settled);
    }
}
