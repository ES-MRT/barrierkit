use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use freya_components::selectable_text::SelectableText;
use freya_core::elements::paragraph::ParagraphElement;
use freya_core::integration::EventHandlers;
use freya_core::prelude::*;
use torin::prelude::CursorPoint;

use crate::elements::forward_key;
use crate::environment::{OpenUrlAction, use_environment};
use crate::text_editor::char_under;

/// A run of equal style and the link it opens, if any.
pub(crate) type Piece = (Span<'static>, Option<String>);

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Inline {
    pub(crate) pieces: Vec<Piece>,
    pub(crate) selectable: bool,
    pub(crate) line_height: f32,
    pub(crate) max_lines: Option<usize>,
}

impl Inline {
    pub(crate) fn is_plain(&self) -> bool {
        self.pieces.is_empty() && !self.selectable
    }
}

// The fields that differ from the default text: what the author set on this Text and the theme did not.
pub(crate) fn explicit(own: &TextStyleData, default: &TextStyleData) -> TextStyleData {
    fn set<T: Clone + PartialEq + Default>(own: &T, default: &T) -> T {
        if own == default {
            T::default()
        } else {
            own.clone()
        }
    }
    TextStyleData {
        color: set(&own.color, &default.color),
        font_size: set(&own.font_size, &default.font_size),
        font_families: set(&own.font_families, &default.font_families),
        text_decoration: set(&own.text_decoration, &default.text_decoration),
        font_slant: set(&own.font_slant, &default.font_slant),
        font_weight: set(&own.font_weight, &default.font_weight),
        font_width: set(&own.font_width, &default.font_width),
        letter_spacing: set(&own.letter_spacing, &default.letter_spacing),
        text_shadows: set(&own.text_shadows, &default.text_shadows),
        ..TextStyleData::default()
    }
}

// `over` where it is set, else `under`.
pub(crate) fn layered(under: &TextStyleData, over: &TextStyleData) -> TextStyleData {
    fn pick<T: Clone + Default + PartialEq>(under: &T, over: &T) -> T {
        if *over == T::default() {
            under.clone()
        } else {
            over.clone()
        }
    }
    TextStyleData {
        color: pick(&under.color, &over.color),
        font_size: pick(&under.font_size, &over.font_size),
        font_families: pick(&under.font_families, &over.font_families),
        text_decoration: pick(&under.text_decoration, &over.text_decoration),
        font_slant: pick(&under.font_slant, &over.font_slant),
        font_weight: pick(&under.font_weight, &over.font_weight),
        font_width: pick(&under.font_width, &over.font_width),
        letter_spacing: pick(&under.letter_spacing, &over.letter_spacing),
        text_shadows: pick(&under.text_shadows, &over.text_shadows),
        ..under.clone()
    }
}

#[derive(Clone, PartialEq)]
struct Links {
    text: Rc<str>,
    lengths: Rc<[(usize, Option<String>)]>,
}

impl Links {
    fn of(pieces: &[Piece]) -> Option<Self> {
        pieces.iter().any(|(_, link)| link.is_some()).then(|| Self {
            text: pieces
                .iter()
                .map(|(span, _)| &*span.text)
                .collect::<String>()
                .into(),
            lengths: pieces
                .iter()
                .map(|(span, link)| (span.text.chars().count(), link.clone()))
                .collect(),
        })
    }

    fn under(&self, holder: &ParagraphHolder, location: CursorPoint) -> Option<&str> {
        let mut index = char_under(holder, &self.text, location)?;
        for (length, link) in self.lengths.iter() {
            if index < *length {
                return link.as_deref();
            }
            index -= length;
        }
        None
    }
}

fn is_secondary(event: &Event<PointerEventData>) -> bool {
    matches!(event.data(), PointerEventData::Mouse(mouse) if mouse.button != Some(MouseButton::Left))
}

/// A selectable text whose links open on a click that selects nothing, as in an `NSTextView`.
// `SelectableText` keeps its paragraph to itself (freya-components 0.5.4, selectable_text.rs), so the links are
// looked for in the one it renders.
#[derive(Clone, PartialEq)]
struct SelectableLinks(SelectableText, Links);

impl Component for SelectableLinks {
    fn render(&self) -> impl IntoElement {
        let shown = use_hook(|| Rc::new(RefCell::new((ParagraphHolder::default(), false))));
        let mut over_link = use_state(|| false);
        let open_url = use_environment::<OpenUrlAction>();
        let link_at = {
            let (shown, links) = (shown.clone(), self.1.clone());
            Rc::new(move |location, clicked: bool| {
                let (holder, selecting) = &*shown.borrow();
                let link = links.under(holder, location)?;
                (!clicked || !selecting).then(|| link.to_owned())
            })
        };
        let hovered = link_at.clone();
        let text = self
            .0
            .clone()
            .on_pointer_move(move |event: Event<PointerEventData>| {
                over_link.set_if_modified(hovered(event.element_location(), false).is_some());
            })
            .on_pointer_press(move |event: Event<PointerEventData>| {
                if is_secondary(&event) {
                    return;
                }
                if let Some(link) = link_at(event.element_location(), true) {
                    open_url.call(link);
                }
            });
        let mut element = text.render().into_element();
        if let Element::Element { element: field, .. } = &mut element
            && let Some(paragraph) = (&**field as &dyn Any).downcast_ref::<ParagraphElement>()
        {
            let selecting = paragraph.highlights.iter().any(|(from, to)| from != to);
            *shown.borrow_mut() = (paragraph.sk_paragraph.clone(), selecting);
            if *over_link.read() {
                let mut paragraph = paragraph.clone();
                paragraph.effect.get_or_insert_default().cursor = Some(CursorIcon::Pointer);
                *field = Rc::new(paragraph);
            }
        }
        element
    }
}

pub(crate) fn element(label: &mut Label, content: &str, mut inline: Inline) -> Element {
    if inline.pieces.is_empty() {
        inline.pieces.push((Span::new(content.to_owned()), None));
    }
    StyledText {
        base: label.text_style_data_mut().clone(),
        layout: label.layout_mut().clone(),
        effect: EffectExt::effect_mut(label).clone(),
        accessibility: label.accessibility_data_mut().clone(),
        handlers: label.event_handlers_mut().clone(),
        layer: *label.layer_mut(),
        key: label.key_mut().clone(),
        inline,
    }
    .into()
}

#[derive(Clone, PartialEq)]
struct StyledText {
    base: TextStyleData,
    layout: LayoutData,
    effect: EffectData,
    accessibility: AccessibilityData,
    handlers: EventHandlers,
    layer: Layer,
    key: DiffKey,
    inline: Inline,
}

impl Component for StyledText {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let holder = use_state(ParagraphHolder::default);
        let mut over_link = use_state(|| false);
        let spans = self.inline.pieces.iter().map(|(span, _)| span.clone());
        let links = Links::of(&self.inline.pieces);
        if self.inline.selectable {
            let text = spans
                .fold(SelectableText::new(), |text, span| text.span(span))
                .layout(self.layout.clone())
                .accessibility(self.accessibility.clone())
                .text_style(self.base.clone())
                .event_handlers(self.handlers.clone())
                .layer(self.layer)
                .max_lines(self.inline.max_lines)
                .line_height(self.inline.line_height);
            return rect()
                .effect(self.effect.clone())
                .child(match links {
                    Some(links) => SelectableLinks(text, links).into_element(),
                    None => text.into_element(),
                })
                .into_element();
        }
        let open_url = use_environment::<OpenUrlAction>();
        paragraph()
            .layout(self.layout.clone())
            .effect(self.effect.clone())
            .accessibility(self.accessibility.clone())
            .text_style(self.base.clone())
            .event_handlers(self.handlers.clone())
            .layer(self.layer)
            .max_lines(self.inline.max_lines)
            .line_height(self.inline.line_height)
            .holder(holder.read().clone())
            .spans_iter(spans)
            .map(links, |paragraph, links| {
                let hovered = links.clone();
                paragraph
                    .cursor(if *over_link.read() {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    })
                    .on_pointer_move(move |event: Event<PointerEventData>| {
                        let link = hovered.under(&holder.peek(), event.element_location());
                        over_link.set_if_modified(link.is_some());
                    })
                    .on_pointer_down(move |event: Event<PointerEventData>| {
                        if is_secondary(&event) {
                            return;
                        }
                        if let Some(link) = links.under(&holder.peek(), event.element_location()) {
                            open_url.call(link.to_owned());
                        }
                    })
            })
            .into_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::Size2D;

    use crate::prelude::*;

    thread_local!(static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

    fn window(selectable: bool) -> TestingRunner {
        let app = move || {
            let text = Text::markdown("[Homepage](https://example.org) of the app");
            rect()
                .child(text.text_selection(selectable))
                .environment(OpenUrlAction::new(|url| {
                    OPENED.with(|opened| opened.borrow_mut().push(url))
                }))
        };
        let (mut window, _) = TestingRunner::new(app, Size2D::new(400.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window
    }

    #[test]
    fn a_pressed_link_goes_to_the_open_url_action_of_its_environment() {
        for selectable in [false, true] {
            let mut window = window(selectable);
            window.click_cursor((10.0, 8.0));
            window.click_cursor((130.0, 8.0));
            window.sync_and_update();
            assert_eq!(OPENED.take(), ["https://example.org"], "{selectable}");
        }
    }

    #[test]
    fn a_drag_over_a_link_selects_it_and_does_not_open_it() {
        let mut window = window(true);
        window.press_cursor((10.0, 8.0));
        window.sync_and_update();
        window.move_cursor((40.0, 8.0));
        window.sync_and_update();
        window.release_cursor((40.0, 8.0));
        window.sync_and_update();
        assert_eq!(OPENED.take(), Vec::<String>::new());
    }
}
