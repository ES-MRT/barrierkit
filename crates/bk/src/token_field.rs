use ctdesign::TEXT_FIELD;
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Content, Direction, Gaps, Size};

use crate::context_menu::edit_menu;
use crate::controls::{FieldInput, default_pre_key, dimmed, input, outer_hairline, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_is_enabled;
use crate::focus::use_focus_target;
use crate::fonts::measure_face;
use crate::interaction::{closing_ring, use_ring_progress, window_shows_focus};
use crate::style::{text_style, with_font};
use crate::styles::Painted;
use crate::styles::{ControlState, LayoutDirection, Paints, Theme, TokenFieldStyle, resolve};

#[derive(PartialEq)]
pub struct TokenField {
    tokens: State<Vec<String>>,
    placeholder: Cow<'static, str>,
    width: Size,
    style: Theme,
    overrides: Overrides,
}

impl TokenField {
    pub fn new(tokens: State<Vec<String>>, placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self {
            tokens,
            placeholder: placeholder.into(),
            width: Size::fill(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(TokenFieldStyle) -> TokenFieldStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }
}

fn commit_token(tokens: &mut Vec<String>, draft: &str) -> bool {
    let token = draft.trim().trim_end_matches(',').trim();
    if token.is_empty() {
        return false;
    }
    tokens.push(token.to_owned());
    true
}

pub(crate) fn token_chip(token: String, selected: bool, style: &TokenFieldStyle) -> Rect {
    let paints = Paints::current(ControlState::default());
    let (fill, ink) = if selected {
        (&style.selected_token, &style.selected_token_label)
    } else {
        (&style.token, &style.token_label)
    };
    let height = style.token_height;
    rect()
        .height(Size::px(height))
        .padding(Gaps::new(
            0.0,
            style.token_padding_x,
            0.0,
            style.token_padding_x,
        ))
        .corner_radius(style.token_shape.corner_radius(
            height,
            height,
            LayoutDirection::LeftToRight,
        ))
        .main_align(Alignment::Center)
        .offset_y(-style.token_label_lift)
        .painted(&paints, fill)
        .a11y_role(AccessibilityRole::ListItem)
        .a11y_alt(token.clone())
        .a11y_builder(move |node| node.set_selected(selected))
        .child(
            with_font(label().text(token), style.font)
                .max_lines(1)
                .color(paints.fill(ink)),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokenKey {
    Backspace,
    Delete,
    Left,
    Right,
}

fn token_selection(
    chosen: Option<usize>,
    count: usize,
    key: TokenKey,
) -> (Option<usize>, Option<usize>) {
    let last = count.checked_sub(1);
    match (key, chosen) {
        (TokenKey::Backspace | TokenKey::Delete, Some(index)) if index < count => {
            (None, Some(index))
        }
        (TokenKey::Backspace | TokenKey::Left, None) => (last, None),
        (TokenKey::Left, Some(index)) => (Some(index.saturating_sub(1)), None),
        (TokenKey::Right, Some(index)) => (Some(index + 1).filter(|next| *next < count), None),
        _ => (None, None),
    }
}

forward_overrides!(TokenField);

impl Component for TokenField {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TokenFieldStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let ink = |paint| paints.color(paint);
        let mut tokens = self.tokens;
        let mut draft = use_state(String::new);
        let mut chosen = use_state(|| None::<usize>);
        let input_id = use_hook(AccessibilityId::new_unique);
        use_focus_target(input_id);
        let focus = use_focus(input_id);
        // As in AppKit, leaving the field makes what is written a token; a button would otherwise act without it.
        use_side_effect(move || {
            if !focus.read().is_focused() && !draft.peek().trim().is_empty() {
                let text = std::mem::take(&mut *draft.write());
                commit_token(&mut tokens.write(), &text);
            }
        });
        let enabled = use_is_enabled();
        let state = ControlState::default();
        let margin_y = (style.height - style.font.line_height as f32) / 2.0;
        let empty = tokens.read().is_empty();
        // As in AppKit, the text of a field without tokens starts where a text field's does, before the first token's place.
        let (padding_x, caret_room) = match empty {
            true => (
                style.padding_x.min(TEXT_FIELD.padding_x),
                TEXT_FIELD.caret / 2.0,
            ),
            false => (style.padding_x, 0.0),
        };
        let input = input(
            draft,
            if empty {
                self.placeholder.clone()
            } else {
                "".into()
            },
            [
                ink(style.text.resolve(state)),
                ink(style.placeholder.resolve(state)),
            ],
            CornerRadius::new_all(0.0),
            Gaps::new(margin_y, 0.0, margin_y, caret_room),
        )
        .width(if empty {
            Size::fill()
        } else {
            let typed = measure_face(&draft.read(), style.font);
            Size::px(style.input_width.max(typed + TEXT_FIELD.caret))
        })
        .height(Size::px(style.height))
        .a11y_id(input_id)
        .enabled(enabled)
        .on_pre_key_down(move |event: Event<KeyboardEventData>| {
            let empty = draft.peek().is_empty();
            let count = tokens.peek().len();
            let key = match &event.key {
                Key::Named(NamedKey::Backspace) if empty => Some(TokenKey::Backspace),
                Key::Named(NamedKey::Delete) if empty => Some(TokenKey::Delete),
                Key::Named(NamedKey::ArrowLeft) if empty => Some(TokenKey::Left),
                Key::Named(NamedKey::ArrowRight) if empty => Some(TokenKey::Right),
                _ => None,
            };
            if let Some(key) = key {
                let (next, removed) = token_selection(*chosen.peek(), count, key);
                if let Some(index) = removed {
                    tokens.write().remove(index);
                }
                chosen.set(next);
                event.stop_propagation();
                return false;
            }
            chosen.set_if_modified(None);
            match &event.key {
                Key::Named(NamedKey::Enter) => {
                    let text = draft.peek().clone();
                    if commit_token(&mut tokens.write(), &text) {
                        draft.set(String::new());
                    }
                    false
                }
                Key::Character(c) if c == "," => {
                    let text = draft.peek().clone();
                    if commit_token(&mut tokens.write(), &text) {
                        draft.set(String::new());
                    }
                    event.stop_propagation();
                    false
                }
                _ => default_pre_key(&event),
            }
        });
        let height = style.height;
        let line = |key: String, drop: f32, item: Element| {
            rect()
                .key(key)
                .height(Size::px(height))
                .main_align(Alignment::Center)
                .offset_y(drop)
                .child(item)
                .into_element()
        };
        let chips = self
            .tokens
            .read()
            .clone()
            .into_iter()
            .enumerate()
            .map(|(index, token)| {
                let chip = token_chip(token.clone(), *chosen.read() == Some(index), &style)
                    .maybe(enabled, |chip| {
                        chip.on_press(move |_| {
                            chosen.set(Some(index));
                            input_id.request_focus();
                        })
                    })
                    .into_element();
                line(format!("{index}:{token}"), style.token_drop, chip)
            });
        let focused = focus.read().is_focused();
        let ring = use_ring_progress(focused);
        let field = edit_menu(
            text_style(rect().width(self.width.clone()), style.font),
            input_id,
            true,
            (true, true),
            None,
        )
        .a11y_role(AccessibilityRole::List)
        .a11y_alt(&*self.placeholder)
        .maybe(enabled, |field| {
            field.on_press(move |_| input_id.request_focus())
        })
        .min_height(Size::px(style.height))
        .padding(Gaps::new(0.0, padding_x, 0.0, padding_x - caret_room))
        .corner_radius(style.shape.corner_radius(
            style.height,
            style.height,
            LayoutDirection::LeftToRight,
        ))
        .painted(&paints, &style.background)
        .map(style.border.as_ref(), |el, (paint, _)| {
            el.border(outer_hairline(paints.color(paint)))
        })
        .map(
            style
                .border
                .as_ref()
                .filter(|_| focused && window_shows_focus()),
            |el, _| closing_ring(el, 0.0, crate::theme::resolved().focus_ring, ring),
        )
        .direction(Direction::Horizontal)
        .content(Content::Wrap {
            wrap_spacing: Some(style.gap),
        })
        .cross_align(Alignment::Center)
        .spacing(style.gap)
        .children(chips)
        .child(line(
            String::from("input"),
            0.0,
            FieldInput(input, draft, None, None).into_element(),
        ));
        self.overrides
            .apply(dimmed(shadowed(field, &style.shadows), style.opacity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_token_trims_commas_and_skips_blank_drafts() {
        let mut tokens = Vec::new();
        assert!(commit_token(&mut tokens, " mail@example.com, "));
        assert!(!commit_token(&mut tokens, ",,"));
        assert!(!commit_token(&mut tokens, "  "));
        assert_eq!(tokens, ["mail@example.com"]);
    }

    #[test]
    fn backspace_selects_the_last_token_then_removes_it() {
        assert_eq!(
            token_selection(None, 3, TokenKey::Backspace),
            (Some(2), None)
        );
        assert_eq!(
            token_selection(Some(2), 3, TokenKey::Backspace),
            (None, Some(2))
        );
        assert_eq!(token_selection(None, 0, TokenKey::Backspace), (None, None));
        assert_eq!(token_selection(None, 3, TokenKey::Delete), (None, None));
    }

    #[test]
    fn arrows_move_the_selection_and_right_past_the_last_returns_to_the_text() {
        assert_eq!(token_selection(Some(0), 3, TokenKey::Left), (Some(0), None));
        assert_eq!(
            token_selection(Some(1), 3, TokenKey::Right),
            (Some(2), None)
        );
        assert_eq!(token_selection(Some(2), 3, TokenKey::Right), (None, None));
    }
}
