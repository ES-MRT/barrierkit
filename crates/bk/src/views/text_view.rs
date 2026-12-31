use std::borrow::Cow;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use freya_core::prelude::*;
use freya_edit::*;
use torin::prelude::{Area, CursorPoint, Gaps, Size};

use crate::caret::{BlinkingCaret, Caret, Place};
use crate::elements::{Overrides, forward_overrides};
use crate::interaction::{refused_first_responder, window_shows_focus};
use crate::style::sized_font;
use crate::styles::{ControlState, Paints, ShapeStyle, StateValue, TextViewStyle, Theme, resolve};
use crate::text_editor::{EDITING_KEYS, compose, group_typing, holds, press_key, shown_text};
use crate::text_selection::{SelectedLineEnds, highlight_color};
use crate::theme::color;

#[derive(Clone, PartialEq)]
pub struct KeyPress {
    pub key: Key,
    pub modifiers: Modifiers,
    pub cursor_utf16: usize,
}

#[derive(PartialEq)]
pub struct TextView {
    value: State<String>,
    family: Cow<'static, str>,
    size: f32,
    line_height: f32,
    ink: Color,
    cursor: Option<Color>,
    style: Theme,
    width: Size,
    height: Size,
    auto_focus: bool,
    selection: Option<Range<usize>>,
    on_focus_change: Option<Callback<bool, ()>>,
    on_key: Option<Callback<KeyPress, bool>>,
    overrides: Overrides,
}

impl TextView {
    pub fn new(
        value: State<String>,
        family: impl Into<Cow<'static, str>>,
        size: f32,
        line_height: f32,
        ink: Color,
    ) -> Self {
        Self {
            value,
            family: family.into(),
            size,
            line_height,
            ink,
            cursor: None,
            style: Theme::tengen(),
            width: Size::fill(),
            height: Size::auto(),
            auto_focus: false,
            selection: None,
            on_focus_change: None,
            on_key: None,
            overrides: Overrides::default(),
        }
    }

    pub fn cursor(mut self, cursor: Color) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn style(mut self, restyle: impl Fn(TextViewStyle) -> TextViewStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn on_key(mut self, callback: impl Into<Callback<KeyPress, bool>>) -> Self {
        self.on_key = Some(callback.into());
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn height(mut self, height: Size) -> Self {
        self.height = height;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// The characters selected when the view appears, as `NSTextView.selectedRange`.
    pub fn selection(mut self, characters: Range<usize>) -> Self {
        self.selection = Some(characters);
        self
    }

    pub fn on_focus_change(mut self, callback: impl Into<Callback<bool, ()>>) -> Self {
        self.on_focus_change = Some(callback.into());
        self
    }
}

fn rgba(color: Color) -> ctdesign::Rgba {
    ctdesign::Rgba::rgba8(
        color.r(),
        color.g(),
        color.b(),
        f32::from(color.a()) / 255.0,
    )
}

forward_overrides!(TextView);

impl Component for TextView {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let (ink, cursor) = (rgba(self.ink), self.cursor.map(rgba));
        let instance = self.style.clone();
        let style: TextViewStyle = resolve(&Theme::tengen().style(move |style: TextViewStyle| {
            instance.apply(TextViewStyle {
                text: StateValue::new(ShapeStyle::Color(ink)),
                cursor: cursor.map_or(style.cursor, |cursor| {
                    StateValue::new(ShapeStyle::Color(cursor))
                }),
                ..style
            })
        }));
        let a11y_id = use_hook(AccessibilityId::new_unique);
        crate::accessibility::use_settable_value(a11y_id, self.value);
        let focus = use_focus(a11y_id);
        let state = ControlState {
            focused: focus().is_focused(),
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let holder = use_state(ParagraphHolder::default);
        let mut area = use_state(Area::default);
        let mut dragging = use_state(|| false);
        let mut value = self.value;
        let mut editable = use_editable(|| value.read().to_string(), EditableConfig::new);
        use_hook(|| group_typing(editable));
        let selection = self.selection.clone();
        use_hook(move || {
            if let Some(characters) = selection {
                let count = value.peek().chars().count();
                let mut editor = editable.editor_mut().write();
                let range = (
                    editor.char_to_utf16_cu(characters.start.min(count)),
                    editor.char_to_utf16_cu(characters.end.min(count)),
                );
                editor.set_selection(range);
            }
        });
        let on_focus_change = use_reactive(&self.on_focus_change);
        let mut reported = use_state(|| false);
        use_side_effect(move || {
            let focused = focus.read().is_focused();
            if *reported.peek() != focused {
                reported.set(focused);
                if let Some(callback) = &*on_focus_change.peek() {
                    callback.call(focused);
                }
            }
        });

        if !holds(&editable.editor().read(), &value.read()) {
            let mut editor = editable.editor_mut().write();
            editor.clear_preedit();
            editor.set(&value.read());
            editor.editor_history_mut().clear();
            editor.clear_selection();
        }

        let on_key = self.on_key.clone();
        let on_key_down = move |event: Event<KeyboardEventData>| {
            if let Some(on_key) = &on_key {
                let press = KeyPress {
                    key: event.key.clone(),
                    modifiers: event.modifiers,
                    cursor_utf16: editable.editor().peek().cursor_pos(),
                };
                if on_key.call(press) {
                    return;
                }
            }
            // freya-edit 0.5.0 types any character even with Super or Ctrl held; a key
            // equivalent never types in an NSTextView.
            if event
                .modifiers
                .intersects(Modifiers::META | Modifiers::CONTROL)
                && matches!(&event.key, Key::Character(typed) if !EDITING_KEYS.contains(&typed.as_str()))
            {
                return;
            }
            if event.key == Key::Named(NamedKey::Escape) {
                a11y_id.request_unfocus();
                return;
            }
            press_key(editable, &event.key, event.modifiers, &holder.peek());
            let text = editable.editor().read().committed_text();
            if *value.peek() != text {
                value.set(text);
            }
        };
        let on_key_up = move |event: Event<KeyboardEventData>| {
            editable.process_event(EditableEvent::KeyUp { key: &event.key });
        };
        let on_ime_preedit =
            move |event: Event<ImePreeditEventData>| compose(editable, value, &event.text);
        let in_text = move |mut location: CursorPoint| {
            location.x -= area.peek().min_x() as f64;
            location.y -= area.peek().min_y() as f64;
            location
        };
        let on_focus_press = move |event: Event<FocusPressEventData>| {
            event.stop_propagation();
            event.prevent_default();
            dragging.set_if_modified(true);
            editable.process_event(EditableEvent::Down {
                location: in_text(event.global_location()),
                editor_line: EditorLine::SingleParagraph,
                holder: &holder.read(),
            });
            a11y_id.request_focus();
        };
        let on_global_pointer_move = move |event: Event<PointerEventData>| {
            if a11y_id.is_focused() && *dragging.read() {
                editable.process_event(EditableEvent::Move {
                    location: in_text(event.global_location()),
                    editor_line: EditorLine::SingleParagraph,
                    holder: &holder.read(),
                });
            }
        };
        let on_global_pointer_up = move |_: Event<PointerEventData>| {
            editable.process_event(EditableEvent::Release);
            dragging.set_if_modified(false);
        };
        // A press outside releases the focus, as AppKit moves the first responder on mouse down; a
        // release would also end a view that a menu item opened on its press.
        let padding_x = style.padding_x;
        let on_global_pointer_down = move |event: Event<PointerEventData>| {
            let at = event.global_location();
            let view = area.peek().inflate(padding_x, 0.0);
            if a11y_id.is_focused()
                && !view.contains((at.x as f32, at.y as f32).into())
                && !refused_first_responder(at)
            {
                a11y_id.request_unfocus();
            }
        };

        let focused = focus().is_focused();
        let editor = editable.editor().read();
        let selection = focused
            .then(|| editor.get_visible_selection(EditorLine::SingleParagraph))
            .flatten();
        let shown = use_hook(|| Rc::new(RefCell::default()));
        let text = shown_text(&shown, &editor);
        let offset = (padding_x, 0.0);
        let wide = self.width != Size::auto();
        let line_ends = selection.filter(|_| wide).map(|range| {
            crate::glass::leaf(SelectedLineEnds {
                holder: holder.read().clone(),
                text: text.clone(),
                range,
                offset,
                color: highlight_color(),
            })
        });
        let selecting = selection.is_some_and(|(from, to)| from != to);
        let caret = (focused && !selecting && window_shows_focus()).then(|| {
            BlinkingCaret(Caret {
                holder: holder.read().clone(),
                text: text.clone(),
                index: editor.cursor_pos(),
                align: TextAlign::Start,
                offset,
                color: color(paints.color(style.cursor.resolve(state))),
                place: Place::default(),
            })
        });
        let mut paragraph = paragraph()
            .holder(holder.read().clone())
            .on_sized(move |event: Event<SizedEventData>| area.set(event.visible_area))
            .width(within(&self.width))
            .height(within(&self.height))
            .with(|el| sized_font(el, &self.family, self.size))
            .line_height(self.line_height / self.size)
            .color(color(paints.color(style.text.resolve(state))))
            .highlight_color(highlight_color())
            .highlights(selection.map(|selection| vec![selection]));
        paragraph = if editor.has_preedit() {
            let (before, preedit, after) = editor.preedit_text_segments();
            paragraph
                .span(before)
                .span(Span::new(preedit).text_decoration(TextDecoration::Underline))
                .span(after)
        } else {
            paragraph.span(text.to_string())
        };

        let root = rect()
            .a11y_id(a11y_id)
            .a11y_focusable(true)
            .a11y_auto_focus(self.auto_focus)
            .a11y_role(AccessibilityRole::MultilineTextInput)
            .on_focus_press(on_focus_press)
            .on_key_down(on_key_down)
            .on_key_up(on_key_up)
            .on_ime_preedit(on_ime_preedit)
            .on_global_pointer_move(on_global_pointer_move)
            .on_global_pointer_up(on_global_pointer_up)
            .on_global_pointer_down(on_global_pointer_down)
            .cursor(CursorIcon::Text)
            .width(self.width.clone())
            .height(self.height.clone())
            .maybe_child(line_ends)
            .child(
                rect()
                    .width(within(&self.width))
                    .height(within(&self.height))
                    .padding(Gaps::new_symmetric(0.0, padding_x))
                    .child(paragraph),
            )
            .maybe_child(caret);
        let filled = !self.value.read().is_empty();
        let root =
            root.a11y_builder(move |node| crate::accessibility::mark_field(node, "", filled));
        self.overrides.apply(root)
    }
}

fn within(root: &Size) -> Size {
    if *root == Size::auto() {
        Size::auto()
    } else {
        Size::fill()
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use freya_core::elements::paragraph::ParagraphElement;
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    #[test]
    fn a_click_in_the_padding_puts_the_accent_caret_in_the_text() {
        let view = || {
            TextView::new(
                use_state(|| "hello".into()),
                "Inter",
                13.0,
                16.0,
                Color::RED,
            )
        };
        let (mut window, ()) = TestingRunner::new(view, Size2D::new(200.0, 40.0), |_| {}, 1.0);
        window.sync_and_update();
        let text = window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<ParagraphElement>()
                .map(|_| node.layout().visible_area().min_x())
        });
        let padding = ctdesign::TEXT_EDITOR.line_fragment_padding;
        assert_eq!(text, Some(padding));
        window.click_cursor((2.0, 8.0));
        window.poll_n(std::time::Duration::ZERO, 5);
        let accent = window.run_in(|| color(crate::theme::resolved().control_accent));
        let caret = window.find(|_, element| {
            (element as &dyn Any)
                .downcast_ref::<Caret>()
                .map(|caret| (caret.index, caret.offset.0, caret.color))
        });
        assert_eq!(caret, Some((0, padding, accent)));
    }

    #[test]
    fn a_press_outside_takes_the_keyboard_but_for_a_button_that_refuses_first_responder() {
        use crate::prelude::*;
        for refuses in [false, true] {
            let presses = Rc::new(std::cell::Cell::new(0));
            let counted = presses.clone();
            let window = move || {
                let counted = counted.clone();
                let text = TextView::new(use_state(String::new), "Inter", 13.0, 16.0, Color::RED);
                let button = IconButton::new(Symbol::ChevronDown, "More");
                rect().child(text.height(Size::px(20.0))).child(
                    button
                        .refuses_first_responder(refuses)
                        .on_press(move |_| counted.set(counted.get() + 1)),
                )
            };
            let (mut window, ()) =
                TestingRunner::new(window, Size2D::new(200.0, 60.0), |_| {}, 1.0);
            window.sync_and_update();
            window.click_cursor((10.0, 10.0));
            let typing = window.sync_and_update().focus;
            window.click_cursor((10.0, 30.0));
            assert_eq!(window.sync_and_update().focus == typing, refuses);
            assert_eq!(presses.get(), 1, "refuses: {refuses}");
        }
    }
}
