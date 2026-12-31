use std::borrow::Cow;

use accesskit::Live;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size};

use crate::adornments::Divider;
use crate::animation::{use_animated, use_animated_opacity, use_reduced_motion};
use crate::controls::Button;
use crate::elements::{Overrides, forward_overrides};
use crate::style::text;
use crate::styles::{BannerStyle, ButtonStyle, ControlState, Painted, Paints, Theme, resolve};

/// A message in a bar over a view, with an optional button. Put it in `.safe_area_bar(VerticalEdge::Top, ..)`.
#[derive(PartialEq)]
pub struct Banner {
    title: Cow<'static, str>,
    is_presented: bool,
    icon: Option<Element>,
    button: Option<(Cow<'static, str>, Callback<(), ()>)>,
    prominent: bool,
    style: Theme,
    overrides: Overrides,
}

impl Banner {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: title.into(),
            is_presented: true,
            icon: None,
            button: None,
            prominent: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// Slides the banner in and out; the view under it moves with it.
    pub fn is_presented(mut self, is_presented: bool) -> Self {
        self.is_presented = is_presented;
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_element());
        self
    }

    pub fn button(
        mut self,
        title: impl Into<Cow<'static, str>>,
        on_press: impl Into<Callback<(), ()>>,
    ) -> Self {
        self.button = Some((title.into(), on_press.into()));
        self
    }

    /// Fills the button with the accent.
    pub fn prominent(mut self, prominent: bool) -> Self {
        self.prominent = prominent;
        self
    }

    pub fn style(mut self, restyle: impl Fn(BannerStyle) -> BannerStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(Banner);

impl Component for Banner {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: BannerStyle = resolve(&self.style);
        let target = f32::from(self.is_presented);
        let shown = use_animated(target, style.animation);
        let opacity = use_animated_opacity(target, style.animation).clamp(0.0, 1.0);
        // With less motion the bar only fades, and its room goes once it is gone.
        let shown = match *use_reduced_motion().read() {
            true => f32::from(opacity > 0.0),
            false => shown,
        };
        if !self.is_presented && shown <= 0.0 {
            return rect().width(Size::fill()).into_element();
        }
        let state = ControlState::default();
        let paints = Paints::current(state);
        let ink = paints.color(style.label.resolve(state));
        let prominent = self.prominent;
        let button = self.button.clone().map(|(title, on_press)| {
            Button::new(title)
                .style(move |style| match prominent {
                    true => ButtonStyle::bordered_prominent(style),
                    false => style,
                })
                .on_press(on_press)
        });
        let divider = Divider::new();
        let bar = rect()
            .position(
                Position::new_absolute()
                    .left(0.0)
                    .top(style.height * (shown - 1.0)),
            )
            .width(Size::fill())
            .height(Size::px(style.height))
            .content(Content::Flex)
            .opacity(opacity)
            .interactive(self.is_presented)
            .a11y_role(AccessibilityRole::Status)
            .a11y_alt(&*self.title)
            .painted(&paints, &style.background)
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .direction(Direction::Horizontal)
                    .content(Content::Flex)
                    .cross_align(Alignment::Center)
                    .spacing(style.spacing)
                    .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
                    .child(
                        rect()
                            .width(Size::flex(1.0))
                            .direction(Direction::Horizontal)
                            .cross_align(Alignment::Center)
                            .spacing(style.icon_spacing)
                            .maybe_child(self.icon.clone())
                            .child(
                                text(self.title.clone(), style.font, ink)
                                    .a11y_builder(|node| node.set_live(Live::Polite)),
                            ),
                    )
                    .maybe_child(button),
            )
            .child(divider);
        self.overrides
            .apply(
                rect()
                    .width(Size::fill())
                    .height(Size::px(style.height * shown))
                    .overflow(Overflow::Clip)
                    .child(bar),
            )
            .into_element()
    }
}
