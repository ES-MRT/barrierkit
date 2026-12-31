use std::any::{Any, TypeId};
use std::borrow::Cow;

use ctdesign::{
    Font, LABEL_GAP, LABEL_ICON_FRAME, LABEL_ICON_HEIGHT, LABEL_ICON_WIDTH, SPACE_1, SPACE_2,
    STACK_COLUMN_GAPS, STACK_TEXT_ABOVE, STACK_TEXT_BELOW, STACK_TEXT_SIZES, SYSTEM_SIZE_ASCENT,
    SYSTEM_SIZE_DESCENT, SYSTEM_SIZE_LEADING,
};
use freya_core::integration::EventHandlers;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Direction, Gaps, Size};

use crate::controls::Checkbox;
use crate::layout::Spacer;
use crate::rich_text::styled_spans;
use crate::style::Palette;
use crate::style::{sized_font, with_pitch};
use crate::styled_text::{Inline, Piece, explicit, layered};
use crate::styles::{
    ControlState, InTextStyleScope, OnSelection, Paints, ShapeStyle, TextStyle, Theme, resolve,
};
use crate::symbol::{Image, Symbol};
use crate::titlebar::Titlebar;

macro_rules! forward_element {
    ($outer:ident) => {
        $crate::elements::forward_element!($outer, $crate::layout::resolve_spacers);
    };
    ($outer:ident, custom_from) => {
        impl ::freya_core::prelude::KeyExt for $outer {
            fn key_mut(&mut self) -> &mut ::freya_core::prelude::DiffKey {
                self.0.key_mut()
            }
        }

        impl ::freya_core::prelude::EventHandlersExt for $outer {
            fn event_handlers_mut(&mut self) -> &mut ::freya_core::integration::EventHandlers {
                self.0.event_handlers_mut()
            }
        }

        impl ::freya_core::prelude::AccessibilityExt for $outer {
            fn accessibility_data_mut(&mut self) -> &mut ::freya_core::prelude::AccessibilityData {
                self.0.accessibility_data_mut()
            }
        }

        impl ::freya_core::prelude::TextStyleExt for $outer {
            fn text_style_data_mut(&mut self) -> &mut ::freya_core::prelude::TextStyleData {
                self.0.text_style_data_mut()
            }
        }

        impl ::freya_core::prelude::LayerExt for $outer {
            fn layer_mut(&mut self) -> &mut ::freya_core::prelude::Layer {
                self.0.layer_mut()
            }
        }

        impl ::freya_core::prelude::LayoutExt for $outer {
            fn layout_mut(&mut self) -> &mut ::freya_core::prelude::LayoutData {
                self.0.layout_mut()
            }
        }

        impl ::freya_core::prelude::EffectExt for $outer {
            fn effect_mut(&mut self) -> &mut ::freya_core::prelude::EffectData {
                ::freya_core::prelude::EffectExt::effect_mut(&mut self.0)
            }
        }

        impl ::freya_core::prelude::ContainerExt for $outer {}

        impl ::freya_core::prelude::MaybeExt for $outer {}
    };
    ($outer:ident, $resolve:path) => {
        impl From<$outer> for ::freya_core::prelude::Element {
            fn from(value: $outer) -> Self {
                $resolve(value.0.into())
            }
        }

        $crate::elements::forward_element!($outer, custom_from);
    };
}

macro_rules! forward_container {
    ($outer:ident) => {
        $crate::elements::forward_container!($outer, $crate::layout::resolve_spacers);
    };
    ($outer:ident, $resolve:path) => {
        $crate::elements::forward_element!($outer, $resolve);

        impl ::freya_core::prelude::ChildrenExt for $outer {
            fn children_mut(&mut self) -> &mut Vec<::freya_core::prelude::Element> {
                self.0.children_mut()
            }
        }

        impl ::freya_core::prelude::StyleExt for $outer {
            fn style_mut(&mut self) -> &mut ::freya_core::prelude::StyleState {
                self.0.style_mut()
            }
        }

        impl ::freya_core::prelude::ContainerWithContentExt for $outer {}

        impl ::freya_core::prelude::ScrollableExt for $outer {
            fn effect_mut(&mut self) -> &mut ::freya_core::prelude::EffectData {
                ::freya_core::prelude::ScrollableExt::effect_mut(&mut self.0)
            }
        }

        impl ::freya_core::prelude::BackgroundExt for $outer {}

        impl ::freya_core::prelude::DecorationExt for $outer {}
    };
}

macro_rules! forward_overrides {
    ($outer:ident) => {
        impl ::freya_core::prelude::KeyExt for $outer {
            fn key_mut(&mut self) -> &mut ::freya_core::prelude::DiffKey {
                &mut self.overrides.key
            }
        }

        impl ::freya_core::prelude::LayoutExt for $outer {
            fn layout_mut(&mut self) -> &mut ::freya_core::prelude::LayoutData {
                &mut self.overrides.layout
            }
        }

        impl ::freya_core::prelude::StyleExt for $outer {
            fn style_mut(&mut self) -> &mut ::freya_core::prelude::StyleState {
                &mut self.overrides.style
            }
        }

        impl ::freya_core::prelude::EffectExt for $outer {
            fn effect_mut(&mut self) -> &mut ::freya_core::prelude::EffectData {
                &mut self.overrides.effect
            }
        }

        impl ::freya_core::prelude::EventHandlersExt for $outer {
            fn event_handlers_mut(&mut self) -> &mut ::freya_core::integration::EventHandlers {
                &mut self.overrides.handlers
            }
        }

        impl ::freya_core::prelude::AccessibilityExt for $outer {
            fn accessibility_data_mut(&mut self) -> &mut ::freya_core::prelude::AccessibilityData {
                &mut self.overrides.accessibility
            }
        }

        impl ::freya_core::prelude::ContainerExt for $outer {}

        impl ::freya_core::prelude::BackgroundExt for $outer {}

        impl ::freya_core::prelude::DecorationExt for $outer {}
    };
    // Inside its `impl Component`: `.key(..)` keeps the state of a control in a list.
    () => {
        fn render_key(&self) -> ::freya_core::prelude::DiffKey {
            self.overrides.key.clone().or(self.default_key())
        }
    };
}

// For a component without `Overrides`, with its own `key` field.
macro_rules! forward_key {
    ($outer:ident) => {
        impl ::freya_core::prelude::KeyExt for $outer {
            fn key_mut(&mut self) -> &mut ::freya_core::prelude::DiffKey {
                &mut self.key
            }
        }
    };
    () => {
        fn render_key(&self) -> ::freya_core::prelude::DiffKey {
            self.key.clone().or(self.default_key())
        }
    };
}

pub(crate) use forward_container;
pub(crate) use forward_element;
pub(crate) use forward_key;
pub(crate) use forward_overrides;

#[derive(Default, Clone, PartialEq)]
pub(crate) struct Overrides {
    pub(crate) key: DiffKey,
    pub(crate) layout: LayoutData,
    pub(crate) style: StyleState,
    pub(crate) effect: EffectData,
    pub(crate) handlers: EventHandlers,
    pub(crate) accessibility: AccessibilityData,
}

macro_rules! take_set {
    ($root:expr, $set:expr, $unset:expr; $($field:ident),+) => {
        $(if $set.$field != $unset.$field {
            $root.$field = $set.$field.clone();
        })+
    };
}

impl Overrides {
    // A field equal to its default counts as unset, so the control keeps its own value.
    // An Event cannot be cloned, so handlers cannot chain with the control's own: they sit around it.
    pub(crate) fn apply<E>(&self, mut root: E) -> Element
    where
        E: LayoutExt + StyleExt + EffectExt + AccessibilityExt + IntoElement,
    {
        let unset = Self::default();
        take_set!(root.layout_mut().layout, self.layout.layout, unset.layout.layout;
            width, height, minimum_width, minimum_height, maximum_width, maximum_height,
            visible_width, visible_height, padding, margin, position);
        take_set!(root.style_mut(), self.style, unset.style; background, corner_radius);
        root.style_mut()
            .borders
            .extend(self.style.borders.iter().cloned());
        root.style_mut()
            .shadows
            .extend(self.style.shadows.iter().cloned());
        if self.effect != unset.effect {
            take_set!(root.effect_mut(), self.effect, unset.effect;
                cursor, cursor_visible, overflow, rotation, scale, transform_origin, opacity, blur);
        }
        crate::accessibility::merge(
            &mut root.accessibility_data_mut().builder,
            &self.accessibility.builder,
        );
        if self.handlers.is_empty() {
            root.into_element()
        } else {
            let mut wrapper = rect().event_handlers(self.handlers.clone());
            let (outer, inner) = (
                &mut wrapper.layout_mut().layout,
                &mut root.layout_mut().layout,
            );
            // `on_sized` also asks layout to report the frame; the handlers move to this wrapper, so the request does too.
            outer.has_layout_references = self.layout.layout.has_layout_references;
            // The parent places the wrapper, so what the control asks of its parent goes with it.
            std::mem::swap(&mut outer.position, &mut inner.position);
            for (outer, inner) in [
                (&mut outer.width, &mut inner.width),
                (&mut outer.height, &mut inner.height),
            ] {
                if matches!(inner, Size::Flex(_)) {
                    *outer = std::mem::replace(inner, Size::fill());
                }
            }
            wrapper.child(root).into_element()
        }
    }

    pub(crate) fn delegate<C>(&self, mut inner: C) -> C
    where
        C: LayoutExt + StyleExt + EffectExt + EventHandlersExt + AccessibilityExt,
    {
        crate::accessibility::merge(
            &mut inner.accessibility_data_mut().builder,
            &self.accessibility.builder,
        );
        inner
            .layout(self.layout.clone())
            .style(self.style.clone())
            .effect(self.effect.clone())
            .event_handlers(self.handlers.clone())
    }
}

pub struct Text(freya_core::prelude::Label, Cow<'static, str>, Theme, Inline);

impl Text {
    pub fn new(content: impl Into<Cow<'static, str>>) -> Self {
        Self::styled(content.into(), Theme::tengen())
    }

    /// Reads inline Markdown (`**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, `[title](url)`); `new` shows its string as it is.
    pub fn markdown(source: &str) -> Self {
        let (content, runs) = crate::rich_text::markdown(source);
        let mut text = Self::new(content.clone());
        if !runs.is_empty() {
            text.3.pieces = styled_spans(
                &content,
                &runs,
                &Paints::current(ControlState::default()),
                crate::theme::resolved().link,
            );
            for (span, _) in text.3.pieces.iter_mut().filter(|(_, link)| link.is_some()) {
                span.text_style_data.text_decoration = None;
            }
        }
        text
    }

    /// Call it first: it rebuilds the view and keeps only the Markdown runs, `selectable` and `line_limit`.
    pub fn style(self, restyle: impl Fn(TextStyle) -> TextStyle + 'static) -> Self {
        let inline = self.3;
        let text = Self::styled(self.1, self.2.style(restyle));
        let inline = Inline {
            line_height: text.3.line_height,
            ..inline
        };
        Self(text.0.max_lines(inline.max_lines), text.1, text.2, inline)
    }

    pub fn font(mut self, font: Font) -> Self {
        let font = font.scaled(crate::theme::resolved().text_size);
        self.3.line_height = font.line_pitch as f32 / font.size as f32;
        Self(with_pitch(self.0, font), self.1, self.2, self.3)
    }

    /// A size outside the text styles, in SF's optical variant for it and with the line SwiftUI gives `.system(size:)`.
    pub fn font_size(mut self, size: impl Into<FontSize>) -> Self {
        let size = f32::from(size.into());
        let style: TextStyle = resolve(&self.2);
        let line = system_line_height(size) / size;
        self.3.line_height = line;
        let view = sized_font(self.0, style.font.family, size)
            .line_height(line)
            .margin(Gaps::new(0.0, 0.0, 0.0, 0.0));
        Self(view, self.1, self.2, self.3)
    }

    pub fn line_limit(mut self, lines: usize) -> Self {
        self.3.max_lines = Some(lines);
        Self(self.0.max_lines(lines), self.1, self.2, self.3)
    }

    pub fn bold(self, active: bool) -> Self {
        if active {
            self.font_weight(FontWeight::BOLD)
        } else {
            self
        }
    }

    pub fn italic(self, active: bool) -> Self {
        if active {
            self.font_slant(FontSlant::Italic)
        } else {
            self
        }
    }

    pub fn underline(self, active: bool) -> Self {
        if active {
            self.text_decoration(TextDecoration::Underline)
        } else {
            self
        }
    }

    pub fn strikethrough(self, active: bool) -> Self {
        if active {
            self.text_decoration(TextDecoration::LineThrough)
        } else {
            self
        }
    }

    /// Lets the reader select the text with the pointer and copy it; a link of a selectable text does not open.
    pub fn text_selection(mut self, enabled: bool) -> Self {
        self.3.selectable = enabled;
        self
    }

    fn styled(content: Cow<'static, str>, theme: Theme) -> Self {
        let style: TextStyle = resolve(&theme);
        let paints = Paints::current(ControlState::default());
        let inline = Inline {
            line_height: style.font.line_pitch as f32 / style.font.size as f32,
            ..Inline::default()
        };
        let view = with_pitch(label().text(content.clone()), style.font)
            .max_lines(None)
            .color(paints.fill(&style.foreground));
        Self(view, content, theme, inline)
    }

    // The runs of this text with what its author set on it, ready to sit beside the runs of another.
    fn runs(mut self) -> Vec<Piece> {
        let mut default = Self::new("");
        let own = explicit(
            self.0.text_style_data_mut(),
            default.0.text_style_data_mut(),
        );
        if self.3.pieces.is_empty() {
            let mut span = Span::new(self.1.into_owned());
            span.text_style_data = own;
            return vec![(span, None)];
        }
        let mut pieces = self.3.pieces;
        for (span, _) in &mut pieces {
            span.text_style_data = layered(&own, &span.text_style_data);
        }
        pieces
    }
}

impl std::ops::Add for Text {
    type Output = Text;

    fn add(self, other: Text) -> Text {
        let mut joined = Text::new(format!("{}{}", self.1, other.1));
        joined.3.selectable = self.3.selectable || other.3.selectable;
        joined.3.pieces = self.runs().into_iter().chain(other.runs()).collect();
        joined
    }
}

impl From<Text> for Element {
    fn from(mut value: Text) -> Self {
        if value.3.is_plain() {
            return crate::layout::resolve_mirrored(value.0.into());
        }
        crate::styled_text::element(&mut value.0, &value.1, value.3)
    }
}

forward_element!(Text, custom_from);

impl TextOverflowExt for Text {}

// SwiftUI rounds SF's ascent and descent apart and adds a point of leading at some sizes (measured 8-96 pt on macOS 27.2).
pub(crate) fn system_line_height(size: f32) -> f32 {
    let leading = SYSTEM_SIZE_LEADING.contains(&size.round());
    (size * SYSTEM_SIZE_ASCENT).round()
        + (size * SYSTEM_SIZE_DESCENT).round()
        + f32::from(u8::from(leading))
}

// Rows below a `List` draw a `Label` as SwiftUI does: the symbol tinted with the accent, or in the ink of a focused selection.
#[derive(Clone, Copy)]
pub(crate) struct ListRow;

pub struct Label(Rect);

impl Label {
    pub fn new(title: impl Into<Cow<'static, str>>, image: Symbol) -> Self {
        let style: TextStyle = resolve(&Theme::tengen());
        let paints = Paints::current(ControlState::default());
        let in_list = try_consume_context::<ListRow>().is_some();
        let compact = !in_list && try_consume_context::<InTextStyleScope>().is_some();
        let on_selection =
            try_consume_context::<OnSelection>().is_some_and(|selected| *selected.0.read());
        let tint = ShapeStyle::Color(Palette::current().accent);
        let foreground = if in_list && !on_selection {
            &tint
        } else {
            style.foreground.resolve(ControlState::default())
        };
        let points = style.font.size as f32;
        let icon = Image::system(image).color(paints.color(foreground));
        let (icon, gap) = if compact {
            let icon = rect()
                .width(Size::px(points))
                .height(Size::px(points))
                .center()
                .child(icon.size(points));
            (icon.into_element(), SPACE_1)
        } else if in_list {
            let icon = rect()
                .width(Size::px(LABEL_ICON_WIDTH))
                .height(Size::px(LABEL_ICON_HEIGHT))
                .center()
                .child(icon.size(points * LABEL_ICON_FRAME));
            (icon.into_element(), LABEL_GAP)
        } else {
            (
                icon.font_size(points).cap_centered().into_element(),
                SPACE_2,
            )
        };
        Self(
            stack(Direction::Horizontal)
                .spacing(gap)
                .child(icon)
                .child(Text::new(title)),
        )
    }
}

forward_container!(Label, crate::layout::resolve_mirrored);

// What a view is to its neighbours in a column: SwiftUI spaces a text, a symbol, a label, a checkbox and any other
// control by their own preferred distances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Neighbor {
    Text,
    Image,
    Label,
    Checkbox,
    Control,
}

impl Neighbor {
    fn of<C: 'static>() -> Self {
        let id = TypeId::of::<C>();
        if id == TypeId::of::<Text>() {
            Self::Text
        } else if id == TypeId::of::<Image>() {
            Self::Image
        } else if id == TypeId::of::<Label>() {
            Self::Label
        } else if id == TypeId::of::<Checkbox>() {
            Self::Checkbox
        } else {
            Self::Control
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Text | Self::Image | Self::Label => 2,
            Self::Checkbox => 1,
            Self::Control => 0,
        }
    }
}

pub(crate) fn column_gap(above: Neighbor, below: Neighbor) -> f32 {
    STACK_COLUMN_GAPS[above as usize * 5 + below as usize]
}

// SwiftUI's gap between a text and the view beside it grows with the text's size, measured per text style on macOS 27.2.
fn text_gap(size: f32, deltas: [f32; 8]) -> f32 {
    STACK_TEXT_SIZES
        .iter()
        .zip(deltas)
        .min_by(|(a, _), (b, _)| (*a - size).abs().total_cmp(&(*b - size).abs()))
        .map_or(0.0, |(_, delta)| delta)
}

// The views at one edge of a child of a column, each with its text size: a row shows all of its own there.
type Edge = Vec<(Neighbor, f32)>;

// The edges that a child gives to the views above and below it. A stack gives those of its children, unless its padding or its height keeps them apart; a spacer has none, nor a toolbar, which SwiftUI keeps out of the stack.
fn edges<C: 'static>(child: &mut C) -> [Edge; 2] {
    if [TypeId::of::<Titlebar>(), TypeId::of::<Spacer>()].contains(&TypeId::of::<C>()) {
        return Default::default();
    }
    let child: &mut dyn Any = child;
    let inner = if let Some(HStack(rect, edges)) = child.downcast_mut::<HStack>() {
        joined(rect, edges)
    } else if let Some(VStack(rect, edges, ..)) = child.downcast_mut::<VStack>() {
        joined(rect, edges)
    } else {
        Default::default()
    };
    let size = child
        .downcast_mut::<Text>()
        .and_then(|text| text.0.text_style_data_mut().font_size)
        .map_or(0.0, f32::from);
    inner.map(|edge| match edge.is_empty() {
        true => vec![(Neighbor::of::<C>(), size)],
        false => edge,
    })
}

fn joined(rect: &mut Rect, [top, bottom]: &[Edge; 2]) -> [Edge; 2] {
    let layout = &rect.layout_mut().layout;
    let hugs = layout.height == Size::default();
    let kept = |edge: &Edge, padding: f32| match hugs && padding == 0.0 {
        true => edge.clone(),
        false => Edge::new(),
    };
    [
        kept(top, layout.padding.top()),
        kept(bottom, layout.padding.bottom()),
    ]
}

// Two rows keep the widest gap among their views; one with a text, a symbol or a label decides before one with a checkbox, and that before one of two controls.
fn edge_gap(above: &Edge, below: &Edge) -> f32 {
    above
        .iter()
        .flat_map(|above| below.iter().map(move |below| neighbor_gap(*above, *below)))
        .max_by(|(rank, gap), (other_rank, other)| rank.cmp(other_rank).then(gap.total_cmp(other)))
        .map_or(0.0, |(_, gap)| gap)
}

fn neighbor_gap(
    (above, above_size): (Neighbor, f32),
    (below, below_size): (Neighbor, f32),
) -> (u8, f32) {
    let rank = above.rank().max(below.rank());
    let mut gap = column_gap(above, below);
    if gap > 0.0 && above == Neighbor::Text && below != Neighbor::Text {
        gap += text_gap(above_size, STACK_TEXT_ABOVE);
    }
    if gap > 0.0 && below == Neighbor::Text && above != Neighbor::Text {
        gap += text_gap(below_size, STACK_TEXT_BELOW);
    }
    (rank, gap)
}

// The rect, the top and bottom edges, where the gaps sit among the children and whether the gaps adapt.
pub struct VStack(Rect, [Edge; 2], Vec<usize>, bool);

impl VStack {
    pub fn new() -> Self {
        Self(
            stack(Direction::Vertical).spacing(0.0),
            Default::default(),
            Vec::new(),
            true,
        )
    }

    pub fn child<C: IntoElement + 'static>(self, mut child: C) -> Self {
        let edges = edges(&mut child);
        self.push(edges, child.into_element())
    }

    pub fn maybe_child<C: IntoElement + 'static>(self, child: Option<C>) -> Self {
        match child {
            Some(child) => self.child(child),
            None => self,
        }
    }

    pub fn children<C: IntoElement + 'static>(self, children: impl IntoIterator<Item = C>) -> Self {
        children.into_iter().fold(self, Self::child)
    }

    // A spacing set by hand replaces the distances of the neighbours.
    pub fn spacing(mut self, spacing: f32) -> Self {
        for index in self.2.drain(..).rev() {
            self.0.children_mut().remove(index);
        }
        self.3 = false;
        self.0 = self.0.spacing(spacing);
        self
    }

    fn push(mut self, [top, bottom]: [Edge; 2], child: Element) -> Self {
        if self.3 {
            let gap = edge_gap(&self.1[1], &top);
            if gap > 0.0 {
                self.2.push(self.0.children_mut().len());
                self.0
                    .children_mut()
                    .push(rect().height(Size::px(gap)).into_element());
            }
        }
        self.0.children_mut().push(child);
        if self.1[0].is_empty() {
            self.1[0] = top;
        }
        self.1[1] = bottom;
        self
    }
}

impl Default for VStack {
    fn default() -> Self {
        Self::new()
    }
}

forward_container!(VStack, crate::layout::resolve_mirrored);

pub struct HStack(Rect, [Edge; 2]);

impl HStack {
    pub fn new() -> Self {
        Self(stack(Direction::Horizontal), Default::default())
    }

    pub fn child<C: IntoElement + 'static>(mut self, mut child: C) -> Self {
        for (row, edge) in self.1.iter_mut().zip(edges(&mut child)) {
            row.extend(edge);
        }
        self.0 = self.0.child(child);
        self
    }

    pub fn maybe_child<C: IntoElement + 'static>(self, child: Option<C>) -> Self {
        match child {
            Some(child) => self.child(child),
            None => self,
        }
    }
}

impl Default for HStack {
    fn default() -> Self {
        Self::new()
    }
}

forward_container!(HStack, crate::layout::resolve_mirrored);

fn stack(direction: Direction) -> Rect {
    rect()
        .direction(direction)
        .main_align(Alignment::Center)
        .cross_align(Alignment::Center)
        .spacing(SPACE_2)
}

#[cfg(test)]
thread_local!(static MOUNTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// A view that counts its mounts, for the tests of what must not mount its content again.
#[cfg(test)]
#[derive(PartialEq)]
pub(crate) struct Counted;

#[cfg(test)]
impl Counted {
    /// The mounts since the last call.
    pub(crate) fn take() -> u32 {
        MOUNTS.take()
    }
}

#[cfg(test)]
impl Component for Counted {
    fn render(&self) -> impl IntoElement {
        use_hook(|| MOUNTS.set(MOUNTS.get() + 1));
        rect().width(Size::px(30.0)).height(Size::px(30.0))
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;

    use super::*;

    #[test]
    fn a_key_given_to_a_control_is_the_one_its_list_compares() {
        let (mut window, ()) = TestingRunner::new(
            || {
                let count = use_state(|| 1i64);
                let stepper = || crate::compact::Stepper::new("Copies", count, 1, 9);
                let third = stepper().key(3).render_key();
                assert_eq!(third, stepper().key(3).render_key());
                assert_ne!(third, stepper().key(4).render_key());
                assert_ne!(third, stepper().render_key());
                rect()
            },
            (10.0, 10.0).into(),
            |_| {},
            1.0,
        );
        window.sync_and_update();
    }

    #[test]
    fn a_custom_size_line_is_as_tall_as_swiftuis() {
        let measured = [
            (10.0, 13.0),
            (13.0, 16.0),
            (17.0, 20.0),
            (20.0, 24.0),
            (48.0, 56.0),
            (96.0, 113.0),
        ];
        for (size, line) in measured {
            assert_eq!(system_line_height(size), line, "{size} pt");
        }
    }

    fn heights(mut column: VStack) -> Vec<f32> {
        let gap = |child: &Element| {
            let Element::Element { element, .. } = child else {
                return None;
            };
            match element.layout().layout.height {
                Size::Pixels(height) => Some(height.get()),
                _ => None,
            }
        };
        column.0.children_mut().iter().filter_map(gap).collect()
    }

    #[test]
    fn a_column_spaces_a_row_by_the_views_in_it() {
        let (mut window, ()) = TestingRunner::new(rect, (10.0, 10.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.run_in(|| {
            let gap = |column: VStack| heights(column).first().map_or(0.0, |gap| gap.round());
            let button = || rect();
            let row = || HStack::new().child(button()).child(Text::new("Text"));
            assert_eq!(gap(VStack::new().child(button()).child(button())), 8.0);
            assert_eq!(gap(VStack::new().child(button()).child(row())), 5.0);
            assert_eq!(gap(VStack::new().child(row()).child(button())), 8.0);
            assert_eq!(
                gap(VStack::new().child(button()).child(row().padding(4.0))),
                8.0
            );
            let texts = || VStack::new().child(Text::new("a")).child(Text::new("b"));
            assert_eq!(gap(VStack::new().child(texts()).child(texts())), 0.0);
            let spaced = || HStack::new().child(Text::new("a")).child(Spacer::new());
            assert_eq!(gap(VStack::new().child(spaced()).child(spaced())), 0.0);
        });
    }

    #[test]
    fn a_handler_leaves_a_control_where_its_position_or_its_flexible_width_puts_it() {
        use crate::prelude::Button;
        use torin::prelude::{Content, Position};
        let area = |button: fn() -> Button| {
            let view = move || {
                rect()
                    .expanded()
                    .direction(Direction::Horizontal)
                    .content(Content::flex())
                    .main_align(Alignment::End)
                    .child(rect().width(Size::px(50.0)))
                    .child(button())
            };
            let (mut window, ()) = TestingRunner::new(view, (400.0, 100.0).into(), |_| {}, 1.0);
            window.sync_and_update();
            window.find(|node, element| {
                (element.accessibility().builder.role() == AccessibilityRole::Button)
                    .then(|| node.layout().area)
            })
        };
        fn placed() -> Button {
            Button::new("Add").position(Position::new_absolute().left(20.0).top(30.0))
        }
        fn wide() -> Button {
            ContainerSizeExt::width(Button::new("Add"), Size::flex(1.0))
        }
        assert_eq!(area(placed), area(|| placed().on_pointer_enter(|_| {})));
        assert_eq!(area(wide), area(|| wide().on_pointer_enter(|_| {})));
    }

    #[test]
    fn a_label_starts_its_title_after_the_symbols_own_width() {
        let start = |symbol: Symbol| {
            let view = move || rect().child(Label::new("Title", symbol));
            let (mut window, ()) = TestingRunner::new(view, (200.0, 40.0).into(), |_| {}, 1.0);
            window.sync_and_update();
            window.find(|node, element| {
                freya_core::prelude::Label::try_downcast(element)
                    .map(|_| node.layout().area.min_x())
            })
        };
        let folder = start(Symbol::Folder).unwrap();
        assert!(folder > start(Symbol::Trash).unwrap() + 2.0);
        assert!((folder - 27.0).abs() < 1.5, "{folder}");
    }
}
