use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction, Gaps, Size};

use crate::animation::use_animated;
use crate::disclosure::{drawer, turning_chevron};
use crate::elements::{ListRow, Overrides, forward_overrides};
use crate::environment::use_is_enabled;
use crate::interaction::{control_state, use_interaction};
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    ControlState, DisclosureGroupStyle, GroupBoxStyle, LayoutDirection, Paints, Theme, resolve,
};
use crate::symbol::{Symbol, stroked_symbol};

#[derive(PartialEq)]
pub struct GroupBox {
    label: Option<Cow<'static, str>>,
    children: Vec<Element>,
    style: Theme,
    overrides: Overrides,
}

impl GroupBox {
    pub fn new(label: Option<Cow<'static, str>>) -> Self {
        Self {
            label,
            children: Vec::new(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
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

forward_overrides!(GroupBox);

impl Component for GroupBox {
    forward_overrides!();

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

forward_overrides!(DisclosureGroup);

impl Component for DisclosureGroup {
    forward_overrides!();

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
mod tests;
