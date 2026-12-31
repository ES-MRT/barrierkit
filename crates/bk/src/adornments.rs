use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

use ctdesign::{Rgba, TAG_DOTS};
use freya_components::image_viewer::{ImageSource, ImageViewer};
use freya_core::prelude::*;
use freya_engine::prelude::{BlendMode, Color4f, Paint, Point as SkPoint, SaveLayerRec};
use torin::prelude::{Gaps, Size};

use crate::canvas::{Canvas, CanvasContext};
use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_container, forward_overrides};
use crate::environment::use_is_enabled;
use crate::interaction::{control_state, use_interaction};
use crate::style::{text, with_font};
use crate::styles::{
    AvatarStyle, BadgeStyle, ControlState, DividerStyle, LayoutDirection, LinkStyle, Painted,
    Paints, Theme, resolve,
};
use crate::symbol::{Symbol, symbol};

pub struct Badge(Rect, Cow<'static, str>, Theme);

impl Badge {
    pub fn new(content: impl Into<Cow<'static, str>>) -> Self {
        Self::styled(content.into(), Theme::tengen())
    }

    /// Call it first: it rebuilds the view and drops the modifiers set before it.
    pub fn style(self, restyle: impl Fn(BadgeStyle) -> BadgeStyle + 'static) -> Self {
        Self::styled(self.1, self.2.style(restyle))
    }

    fn styled(content: Cow<'static, str>, theme: Theme) -> Self {
        let style: BadgeStyle = resolve(&theme);
        let paints = Paints::current(ControlState::default());
        let ink = paints.color(style.label.resolve(ControlState::default()));
        let badge = rect()
            .height(Size::px(style.height))
            .min_width(Size::px(style.min_width))
            .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
            .corner_radius(style.shape.corner_radius(
                style.height,
                style.height,
                LayoutDirection::LeftToRight,
            ))
            .center()
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .child(text(content.clone(), style.font, ink));
        Self(shadowed(badge, &style.shadows), content, theme)
    }
}

forward_container!(Badge);

pub struct Divider(Rect, Theme);

impl Divider {
    pub fn new() -> Self {
        Self::styled(Theme::tengen())
    }

    /// Call it first: it rebuilds the view and drops the modifiers set before it.
    pub fn style(self, restyle: impl Fn(DividerStyle) -> DividerStyle + 'static) -> Self {
        Self::styled(self.1.style(restyle))
    }

    fn styled(theme: Theme) -> Self {
        let style: DividerStyle = resolve(&theme);
        let paints = Paints::current(ControlState::default());
        Self(
            rect()
                .a11y_role(AccessibilityRole::Splitter)
                .width(Size::fill())
                .height(Size::px(style.thickness))
                .background(paints.fill(&style.line)),
            theme,
        )
    }
}

impl Default for Divider {
    fn default() -> Self {
        Self::new()
    }
}

forward_container!(Divider);

pub struct Avatar(Rect, String, Theme, Option<ImageSource>);

/// The first letters of the first and the last word of a name.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    [words.next(), words.next_back()]
        .into_iter()
        .flatten()
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

impl Avatar {
    pub fn new(initials: &str) -> Self {
        Self::styled(initials.to_string(), Theme::tengen(), None)
    }

    pub fn named(name: &str) -> Self {
        Self::new(&initials(name))
    }

    /// A picture file (`PathBuf`) or its `Bytes`; the initials stay while it loads and when it cannot be read.
    pub fn picture(self, picture: impl Into<ImageSource>) -> Self {
        Self::styled(self.1, self.2, Some(picture.into()))
    }

    /// Call it first: it rebuilds the view and drops the modifiers set before it.
    pub fn style(self, restyle: impl Fn(AvatarStyle) -> AvatarStyle + 'static) -> Self {
        Self::styled(self.1, self.2.style(restyle), self.3)
    }

    fn styled(initials: String, theme: Theme, picture: Option<ImageSource>) -> Self {
        let style: AvatarStyle = resolve(&theme);
        let paints = Paints::current(ControlState::default());
        let ink = paints.color(style.label.resolve(ControlState::default()));
        let avatar = rect()
            .a11y_role(AccessibilityRole::Image)
            .a11y_alt(initials.clone())
            .width(Size::px(style.size))
            .height(Size::px(style.size))
            .corner_radius(style.shape.corner_radius(
                style.size,
                style.size,
                LayoutDirection::LeftToRight,
            ))
            .center()
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref());
        let lettering = match initials.is_empty() {
            true => symbol(Symbol::Person, style.font.size as f32, ink).into_element(),
            false => text(initials.clone(), style.font, ink).into_element(),
        };
        let avatar = match &picture {
            Some(source) => avatar.overflow(Overflow::Clip).child(
                ImageViewer::new(source.clone())
                    .width(Size::fill())
                    .height(Size::fill())
                    .aspect_ratio(AspectRatio::Max)
                    .image_cover(ImageCover::Center)
                    .loading_placeholder(lettering.clone())
                    .error_renderer(move |_| lettering.clone()),
            ),
            None => avatar.child(lettering),
        };
        Self(shadowed(avatar, &style.shadows), initials, theme, picture)
    }
}

forward_container!(Avatar);

#[derive(PartialEq)]
pub struct Link {
    text: Cow<'static, str>,
    on_press: Option<Callback<(), ()>>,
    style: Theme,
    overrides: Overrides,
}

impl Link {
    pub fn new(text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            text: text.into(),
            on_press: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(LinkStyle) -> LinkStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }
}

forward_overrides!(Link);

impl Component for Link {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: LinkStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = !use_is_enabled();
        let paints = Paints::current(control_state(interaction, disabled));
        let on_press = self.on_press.clone();
        let link = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Link)
            .a11y_alt(&*self.text)
            .map(on_press.filter(|_| !disabled), |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .child(
                with_font(label().text(self.text.clone()), style.font)
                    .max_lines(1)
                    .color(paints.fill(&style.label)),
            );
        self.overrides
            .apply(interaction.focus_ring(dimmed(link, style.opacity), 0.0))
    }
}

/// Finder's tag dots: one dot per `(fill, rim)`, the first leftmost and on top, each cut out of the dots behind it.
#[derive(Clone, PartialEq)]
pub struct TagDots(Vec<(Rgba, Rgba)>);

impl TagDots {
    pub fn new(dots: Vec<(Rgba, Rgba)>) -> Self {
        Self(dots)
    }

    pub(crate) fn width(count: usize) -> f32 {
        TAG_DOTS.diameter + TAG_DOTS.step * count.saturating_sub(1) as f32
    }
}

impl Component for TagDots {
    fn render(&self) -> impl IntoElement {
        let dots = self.0.clone();
        let mut hasher = DefaultHasher::new();
        dots.iter()
            .flat_map(|(fill, rim)| [fill.r, fill.g, fill.b, fill.a, rim.r, rim.g, rim.b, rim.a])
            .for_each(|channel| channel.to_bits().hash(&mut hasher));
        let width = Self::width(dots.len());
        rect()
            .width(Size::px(width))
            .height(Size::px(TAG_DOTS.diameter))
            .child(Canvas::new(
                hasher.finish(),
                move |context: &mut CanvasContext| {
                    // The canvas is the dots' own box: every length follows its height, the diameter.
                    let unit = context.height / TAG_DOTS.diameter;
                    let radius = context.height / 2.0;
                    context.canvas.save_layer(&SaveLayerRec::default());
                    for (index, (fill, rim)) in dots.iter().enumerate().rev() {
                        let center =
                            SkPoint::new(radius + index as f32 * TAG_DOTS.step * unit, radius);
                        let mut paint = Paint::default();
                        paint.set_anti_alias(true);
                        paint.set_blend_mode(BlendMode::Clear);
                        context
                            .canvas
                            .draw_circle(center, radius + TAG_DOTS.gap * unit, &paint);
                        paint.set_blend_mode(BlendMode::SrcOver);
                        for (tone, inset) in [(rim, 0.0), (fill, TAG_DOTS.rim * unit)] {
                            paint
                                .set_color(Color4f::new(tone.r, tone.g, tone.b, tone.a).to_color());
                            context.canvas.draw_circle(center, radius - inset, &paint);
                        }
                    }
                    context.canvas.restore();
                },
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use freya_testing::TestingRunner;

    use super::*;

    #[test]
    fn a_picture_that_cannot_be_read_leaves_the_initials() {
        let broken = || Avatar::named("Ada Berg").picture(Bytes::from_static(b"not a picture"));
        let (mut test, ()) = TestingRunner::new(broken, (100.0, 100.0).into(), |_| {}, 1.0);
        let letters = |test: &TestingRunner| {
            test.find(|_, element| Label::try_downcast(element).map(|label| label.text))
        };
        test.sync_and_update();
        assert_eq!(letters(&test).as_deref(), Some("AB"));
        test.poll_n(Duration::from_millis(5), 40);
        assert_eq!(letters(&test).as_deref(), Some("AB"));
    }

    #[test]
    fn initials_come_from_the_first_and_the_last_word() {
        assert_eq!(initials("Ada Maria  Berg "), "AB");
        assert_eq!(initials("élan"), "É");
        assert_eq!(initials("  "), "");
    }

    #[test]
    fn a_badge_is_a_little_wider_than_tall_and_hugs_its_text() {
        let size = |content: &'static str| {
            let (mut window, ()) = TestingRunner::new(
                move || rect().child(Badge::new(content)),
                (100.0, 100.0).into(),
                |_| {},
                1.0,
            );
            window.sync_and_update();
            window.find(|node, _| {
                let area = node.layout().area;
                (area.height() == 17.0).then_some(area.width())
            })
        };
        assert_eq!(size("1"), Some(18.0));
        assert!(size("128").is_some_and(|width| (24.0..28.0).contains(&width)));
    }
}
