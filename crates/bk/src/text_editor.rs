use ctdesign::{Rgba, TEXT_EDITOR};
use freya_core::elements::paragraph::ParagraphCursorExt;
use freya_core::prelude::*;
use freya_edit::{
    EditableConfig, EditableEvent, EditorHistory, EditorLine, HistoryTransaction, RopeEditor,
    TextEditor as _, UseEditable, use_editable,
};
use freya_engine::prelude::{RectHeightStyle, RectWidthStyle};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};
use torin::prelude::{Alignment, Area, Content, CursorPoint, Direction, Gaps, Size};

use crate::compact::IconButton;
use crate::controls::{Button, ControlSize, SearchField};
use crate::elements::{Overrides, forward_overrides};
use crate::focus::use_focus_target;
use crate::font_panel::show_font_panel;
use crate::i18n::text;
use crate::rich_text::{
    Emphasis, FontChoice, StyleRun, apply_font, font_at, link_at, restyle_after_edit, styled_spans,
    toggle,
};
use crate::style::{text, text_style};
use crate::symbol::Symbol;

use crate::caret::{BlinkingCaret, Caret, Place};
use crate::context_menu::{Spelling, edit_menu};
use crate::controls::dimmed;
use crate::interaction::{ring, window_shows_focus};
use crate::layout::ambient;
use crate::scroll::{ScrollController, ScrollView, use_scroll_controller};
use crate::spelling::{Squiggles, char_index, use_misspellings, utf16_range};
use crate::styles::Painted;
use crate::styles::{
    ControlState, Paints, ShapeStyle, StateValue, TextEditorStyle, Theme, resolve,
};
use crate::text_selection::{SelectedLineEnds, highlight_color};
use crate::theme::{color, resolved};

pub(crate) const EDITING_KEYS: [&str; 6] = ["a", "c", "x", "v", "z", "y"];

#[derive(PartialEq)]
pub struct TextEditor {
    value: State<String>,
    placeholder: Cow<'static, str>,
    height: Size,
    styles: Option<State<Vec<StyleRun>>>,
    selection: Option<State<Range<usize>>>,
    style: Theme,
    overrides: Overrides,
}

impl TextEditor {
    pub fn new(value: State<String>, placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self {
            value,
            placeholder: placeholder.into(),
            height: Size::fill(),
            styles: None,
            selection: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(TextEditorStyle) -> TextEditorStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn styles(mut self, styles: State<Vec<StyleRun>>) -> Self {
        self.styles = Some(styles);
        self
    }

    pub fn height(mut self, height: Size) -> Self {
        self.height = height;
        self
    }

    /// SwiftUI's `TextEditor(text:selection:)`: the selected character range, empty for the caret, kept in step
    /// both ways; the app sets it to place the caret.
    pub fn selection(mut self, selection: State<Range<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }
}

pub(crate) fn char_under(
    holder: &ParagraphHolder,
    text: &str,
    location: CursorPoint,
) -> Option<usize> {
    let holder = holder.0.borrow();
    let inner = holder.as_ref()?;
    let scale = inner.scale_factor;
    let (x, y) = ((location.x * scale) as f32, (location.y * scale) as f32);
    let caret = inner
        .paragraph
        .get_glyph_position_at_coordinate((x, y))
        .position
        .max(0) as usize;
    [caret, caret.saturating_sub(1)]
        .into_iter()
        .find_map(|utf16| {
            let index = char_index(text, utf16);
            let range = utf16_range(text, &(index..index + 1));
            inner
                .paragraph
                .get_rects_for_range(range, RectHeightStyle::Max, RectWidthStyle::Tight)
                .iter()
                .any(|found| {
                    let rect = found.rect;
                    (rect.left..rect.right).contains(&x) && (rect.top..rect.bottom).contains(&y)
                })
                .then_some(index)
        })
}

// The app's range is applied when it changes; otherwise the editor's own moves are written back to it.
pub(crate) fn sync_selection(
    mut editable: UseEditable,
    mut selection: State<Range<usize>>,
    synced: &mut Option<Range<usize>>,
) {
    let wanted = selection.read().clone();
    if synced.as_ref() != Some(&wanted) {
        let mut editor = editable.editor_mut().write();
        let length = editor.len_chars();
        let end = wanted.end.min(length);
        let start = wanted.start.min(end);
        let (from, to) = (editor.char_to_utf16_cu(start), editor.char_to_utf16_cu(end));
        if from == to {
            editor.clear_selection();
            editor.move_cursor_to(to);
        } else {
            editor.set_selection((from, to));
        }
        *synced = Some(wanted);
        return;
    }
    let current = {
        let editor = editable.editor().peek();
        let cursor = editor.cursor_pos();
        let (from, to) = editor.get_selection().unwrap_or((cursor, cursor));
        editor.utf16_cu_to_char(from.min(to))..editor.utf16_cu_to_char(from.max(to))
    };
    if current != wanted {
        *synced = Some(current.clone());
        selection.set(current);
    }
}

/// Shows `text` as the text under composition; an empty one ends it.
pub(crate) fn compose(mut editable: UseEditable, mut value: State<String>, text: &str) {
    let mut editor = editable.editor_mut().write();
    if text.is_empty() {
        return editor.clear_preedit();
    }
    // Freya inserts it at the caret and keeps the selected text, which a composition replaces (freya-edit 0.5.4,
    // rope_editor.rs).
    if remove_selection(&mut editor) {
        value.set(editor.committed_text());
    }
    editor.set_preedit(text);
}

pub(crate) fn holds(editor: &RopeEditor, text: &str) -> bool {
    if editor.has_preedit() {
        editor.committed_text() == text
    } else {
        *editor.rope() == *text
    }
}

/// The text of `editor`, copied from it only when it changes.
pub(crate) fn shown_text(shown: &RefCell<Rc<String>>, editor: &RopeEditor) -> Rc<String> {
    let mut shown = shown.borrow_mut();
    if *editor.rope() != *shown.as_str() {
        *shown = Rc::new(editor.rope().to_string());
    }
    shown.clone()
}

fn remove_selection(editor: &mut RopeEditor) -> bool {
    let Some((from, to)) = editor.get_selection_range() else {
        return false;
    };
    editor.remove(from..to);
    editor.clear_selection();
    editor.move_cursor_to(from);
    true
}

pub(crate) fn press_key(
    mut editable: UseEditable,
    key: &Key,
    modifiers: Modifiers,
    holder: &ParagraphHolder,
) {
    // Freya breaks the line beside the selected text, which a new line replaces (freya-edit 0.5.4, text_editor.rs).
    if *key == Key::Named(NamedKey::Enter) {
        remove_selection(&mut editable.editor_mut().write());
    }
    editable.process_event(EditableEvent::KeyDown {
        key,
        modifiers,
        editor_line: Some(EditorLine::SingleParagraph),
        holder: Some(holder),
    });
}

/// Undo takes back a run of typing, not one letter: Freya groups only what comes within 10 ms (freya-edit 0.5.4,
/// use_editable.rs).
pub(crate) fn group_typing(mut editable: UseEditable) {
    *editable.editor_mut().write().editor_history_mut() =
        EditorHistory::new(Duration::from_millis(TEXT_EDITOR.typing_undo_ms));
}

/// Makes `change` an undo step of its own, as an edit between two `NSTextView.breakUndoCoalescing()`.
fn undo_step(editor: &mut RopeEditor, change: impl FnOnce(&mut RopeEditor)) {
    let history = editor.editor_history_mut();
    history.clear_redos();
    history.transactions.push(HistoryTransaction {
        timestamp: Instant::now(),
        changes: Vec::new(),
    });
    history.current_transaction = history.transactions.len();
    change(editor);
    let grouped = Duration::from_millis(TEXT_EDITOR.typing_undo_ms + 1);
    if let Some(step) = editor.editor_history_mut().transactions.last_mut() {
        step.timestamp = Instant::now()
            .checked_sub(grouped)
            .unwrap_or(step.timestamp);
    }
}

/// Puts `with` in place of `chars` as one undo step; the caret keeps its place in the text around them.
pub(crate) fn replace_text(
    mut editable: UseEditable,
    mut value: State<String>,
    chars: Range<usize>,
    with: &str,
) {
    let mut editor = editable.editor_mut().write();
    editor.clear_preedit();
    let from = editor.char_to_utf16_cu(chars.start);
    let to = editor.char_to_utf16_cu(chars.end);
    let cursor = editor.cursor_pos();
    let mut length = 0;
    undo_step(&mut editor, |editor| {
        editor.remove(from..to);
        length = editor.insert(with, from);
    });
    editor.clear_selection();
    editor.move_cursor_to(if cursor < from {
        cursor
    } else {
        cursor.max(to) - to + from + length
    });
    value.set(editor.committed_text());
}

/// A text's runs and, for each step of its undo history, which keeps the text alone, the runs it had there.
// shortcut: a copy of all the runs for each step, until a text has many thousands of them.
#[derive(Clone, Copy)]
struct StyledSteps {
    editable: UseEditable,
    styles: Option<State<Vec<StyleRun>>>,
    steps: State<HashMap<usize, Vec<StyleRun>>>,
    // The runs the editor wrote last: any others are the app's, and the steps before them know nothing of those.
    written: State<Vec<StyleRun>>,
}

impl StyledSteps {
    fn step(&self) -> usize {
        self.editable
            .editor()
            .peek()
            .editor_history()
            .current_change()
    }

    fn remember(mut self) {
        if let Some(styles) = self.styles {
            let step = self.step();
            let mut steps = self.steps.write();
            if *styles.peek() != *self.written.peek() {
                steps.clear();
            }
            steps.insert(step, styles.peek().clone());
        }
    }

    fn write(mut self, runs: Vec<StyleRun>) {
        if let Some(mut styles) = self.styles {
            self.written.set(runs.clone());
            styles.set_if_modified(runs);
        }
    }

    /// Whether the runs of the step the history is at are known, and are back.
    fn restore(self) -> bool {
        let runs = self.steps.peek().get(&self.step()).cloned();
        runs.map(|runs| self.write(runs)).is_some()
    }

    fn follow_edit(self, old: &str, new: &str) {
        if let Some(styles) = self.styles {
            let runs = restyle_after_edit(&styles.peek(), old, new);
            self.write(runs);
        }
    }

    fn restyle(mut self, runs: Vec<StyleRun>) {
        self.remember();
        undo_step(&mut self.editable.editor_mut().write(), |_| {});
        self.write(runs);
    }
}

fn reveal_cursor(
    holder: &ParagraphHolder,
    text: &str,
    cursor: usize,
    scroll: ScrollController,
    padding_y: f32,
) {
    if let Some(inner) = holder.0.borrow().as_ref() {
        let scale = inner.scale_factor as f32;
        let rect = inner.paragraph.cursor_rect(text, cursor, TextAlign::Start);
        scroll.reveal_y(
            rect.top / scale + padding_y,
            rect.bottom / scale + padding_y,
        );
    }
}

fn link_under(
    holder: &ParagraphHolder,
    text: &str,
    styles: Option<State<Vec<StyleRun>>>,
    location: CursorPoint,
) -> Option<String> {
    let styles = styles?;
    let index = char_under(holder, text, location)?;
    link_at(&styles.peek(), index).map(str::to_owned)
}

type StyledSpans = (Rc<String>, Vec<StyleRun>, Vec<Rgba>, Vec<Span<'static>>);

fn remembered_spans(
    known: &RefCell<Option<StyledSpans>>,
    text: &Rc<String>,
    runs: &[StyleRun],
    paints: &Paints,
    link: Rgba,
) -> Vec<Span<'static>> {
    let inks: Vec<Rgba> = runs
        .iter()
        .filter_map(|run| run.style.foreground_style.as_ref())
        .map(|paint| paints.color(paint))
        .chain([link])
        .collect();
    let mut known = known.borrow_mut();
    if let Some((_, _, _, spans)) = known.as_ref().filter(|(old_text, old_runs, old_inks, _)| {
        old_text == text && old_runs == runs && *old_inks == inks
    }) {
        return spans.clone();
    }
    let spans: Vec<Span<'static>> = styled_spans(text, runs, paints, link)
        .into_iter()
        .map(|(span, _)| span)
        .collect();
    *known = Some((text.clone(), runs.to_vec(), inks, spans.clone()));
    spans
}

forward_overrides!(TextEditor);

impl Component for TextEditor {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TextEditorStyle = resolve(&self.style);
        let a11y_id = use_hook(AccessibilityId::new_unique);
        use_focus_target(a11y_id);
        let focused = use_focus(a11y_id).read().is_focused();
        let holder = use_state(ParagraphHolder::default);
        let mut area = use_state(Area::default);
        let mut hovering = use_state(|| false);
        let state = ControlState {
            hovered: *hovering.read(),
            focused,
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let ink = |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(state));
        let (padding_x, padding_y) = (style.padding_x, style.padding_y);
        let mut dragging = use_state(|| false);
        let mut value = self.value;
        let styles = self.styles;
        let mut editable = use_editable(|| value.read().to_string(), EditableConfig::new);
        use_hook(|| group_typing(editable));
        let steps = StyledSteps {
            editable,
            styles,
            steps: use_state(HashMap::new),
            written: use_state(Vec::new),
        };
        let mut finding = use_state(|| false);
        let mut history = use_state(|| (false, false));
        let mut spell_index = use_state(|| None);
        let mut over_link = use_state(|| false);
        let query = use_state(String::new);
        let current = use_state(|| 0usize);
        let scroll = use_scroll_controller();
        let styled = use_hook(|| Rc::new(RefCell::new(None)));
        use_side_effect(move || {
            if !*finding.read() {
                return;
            }
            let found = find_matches(&value.peek(), &query.read());
            let index = (*current.read()).min(found.len().saturating_sub(1));
            if let Some(&range) = found.get(index) {
                let mut editor = editable.editor_mut().write();
                let range = (
                    editor.char_to_utf16_cu(range.0),
                    editor.char_to_utf16_cu(range.1),
                );
                editor.set_selection(range);
                if let Some(inner) = holder.peek().0.borrow().as_ref() {
                    let scale = inner.scale_factor as f32;
                    if let Some(rect) = inner
                        .paragraph
                        .get_rects_for_range(
                            range.0..range.1,
                            RectHeightStyle::Max,
                            RectWidthStyle::Tight,
                        )
                        .first()
                    {
                        scroll.reveal_y(
                            rect.rect.top / scale + padding_y,
                            rect.rect.bottom / scale + padding_y,
                        );
                    }
                }
            }
        });

        if !holds(&editable.editor().read(), &value.read()) {
            let mut editor = editable.editor_mut().write();
            editor.clear_preedit();
            editor.set(&value.read());
            editor.editor_history_mut().clear();
            editor.clear_selection();
            history.set_if_modified((false, false));
        }
        let synced = use_hook(|| Rc::new(RefCell::new(None)));
        if let Some(selection) = self.selection {
            sync_selection(editable, selection, &mut synced.borrow_mut());
        }

        let on_key_down = move |event: Event<KeyboardEventData>| {
            if event.key == Key::Character("f".into())
                && event.modifiers.contains(Modifiers::CONTROL)
            {
                finding.set(true);
                return;
            }
            if event.key == Key::Named(NamedKey::Escape) {
                a11y_id.request_unfocus();
                return;
            }
            if let (Some(styles), true) = (
                styles,
                event.key == Key::Character("t".into())
                    && event.modifiers.contains(Modifiers::CONTROL),
            ) {
                let editor = editable.editor().peek();
                let start = editor
                    .get_selection()
                    .map(|(from, to)| editor.utf16_cu_to_char(from.min(to)))
                    .unwrap_or_else(|| editor.utf16_cu_to_char(editor.cursor_pos()));
                let initial = font_at(&styles.peek(), editor.rope().len_chars(), start);
                show_font_panel(
                    *area.peek(),
                    initial,
                    // The panel outlives the editor: a pick after its window closed must not read a dropped State.
                    Callback::new(move |font: FontChoice| {
                        let (Some(editor), Some(current)) =
                            (editable.editor().try_peek(), styles.try_peek())
                        else {
                            return;
                        };
                        let (from, to) = editor
                            .get_selection()
                            .map(|(from, to)| (from.min(to), from.max(to)))
                            .unwrap_or((editor.cursor_pos(), editor.cursor_pos()));
                        let range = editor.utf16_cu_to_char(from)..editor.utf16_cu_to_char(to);
                        let length = editor.rope().len_chars();
                        let next = apply_font(&current, length, range, &font);
                        drop((editor, current));
                        steps.restyle(next);
                        history.set_if_modified((true, false));
                    }),
                );
                return;
            }
            let emphasis = match &event.key {
                Key::Character(c) if c == "b" => Some(Emphasis::Bold),
                Key::Character(c) if c == "i" => Some(Emphasis::Italic),
                Key::Character(c) if c == "u" => Some(Emphasis::Underline),
                _ => None,
            };
            if let (Some(styles), Some(emphasis), true) = (
                styles,
                emphasis,
                event.modifiers.contains(Modifiers::CONTROL),
            ) {
                let editor = editable.editor().peek();
                if let Some((from, to)) = editor.get_selection_range() {
                    let (from, to) = (editor.utf16_cu_to_char(from), editor.utf16_cu_to_char(to));
                    let length = editor.rope().len_chars();
                    let next = toggle(&styles.peek(), length, from..to, emphasis);
                    drop(editor);
                    steps.restyle(next);
                    history.set_if_modified((true, false));
                }
                return;
            }
            let chord = event
                .modifiers
                .intersects(Modifiers::CONTROL | Modifiers::META);
            let redo = Key::Character("y".into());
            let key = match &event.key {
                Key::Character(c)
                    if chord
                        && c.eq_ignore_ascii_case("z")
                        && event.modifiers.contains(Modifiers::SHIFT) =>
                {
                    &redo
                }
                key => key,
            };
            // freya-edit 0.5.4 types any character even with Super or Ctrl held.
            if chord
                && matches!(key, Key::Character(typed) if !EDITING_KEYS.contains(&typed.as_str()))
            {
                return;
            }
            steps.remember();
            let step = steps.step();
            press_key(editable, key, event.modifiers, &holder.peek());
            let through_history = chord
                && steps.step() != step
                && matches!(key, Key::Character(c) if c == "z" || c == "y");
            let restored = through_history && steps.restore();
            let editor = editable.editor().read();
            let undoable = editor.editor_history();
            history.set_if_modified((undoable.can_undo(), undoable.can_redo()));
            drop(editor);
            let text = editable.editor().read().committed_text();
            if *value.peek() != text {
                if !restored {
                    steps.follow_edit(&value.peek(), &text);
                }
                value.set(text);
                spell_index.set_if_modified(None);
            }
            let cursor = editable.editor().read().cursor_pos();
            reveal_cursor(&holder.peek(), &value.peek(), cursor, scroll, padding_y);
        };
        let on_press = move |event: Event<PointerEventData>| {
            let location = event.element_location();
            match event.data() {
                PointerEventData::Mouse(mouse) if mouse.button == Some(MouseButton::Right) => {
                    if let Some(inner) = holder.peek().0.borrow().as_ref() {
                        let scale = inner.scale_factor;
                        let position = inner
                            .paragraph
                            .get_glyph_position_at_coordinate((
                                (location.x * scale) as f32,
                                (location.y * scale) as f32,
                            ))
                            .position;
                        spell_index.set(Some(char_index(&value.peek(), position.max(0) as usize)));
                    }
                    return;
                }
                PointerEventData::Mouse(mouse) if mouse.button != Some(MouseButton::Left) => return,
                _ => {}
            }
            event.stop_propagation();
            event.prevent_default();
            spell_index.set_if_modified(None);
            if let Some(link) = link_under(&holder.peek(), &value.peek(), styles, location) {
                spawn(async move { crate::portal::open_uri(&link, false).await });
                return;
            }
            dragging.set_if_modified(true);
            if !value.peek().is_empty() {
                editable.process_event(EditableEvent::Down {
                    location,
                    editor_line: EditorLine::SingleParagraph,
                    holder: &holder.read(),
                });
            }
            a11y_id.request_focus();
        };
        let on_drag = move |event: Event<PointerEventData>| {
            if focused && *dragging.read() {
                let origin = area.read().origin;
                let mut location = event.global_location();
                location.x -= f64::from(origin.x);
                location.y -= f64::from(origin.y);
                editable.process_event(EditableEvent::Move {
                    location,
                    editor_line: EditorLine::SingleParagraph,
                    holder: &holder.read(),
                });
            }
        };
        let on_release = move |_: Event<PointerEventData>| {
            editable.process_event(EditableEvent::Release);
            if *dragging.peek() {
                dragging.set(false);
            } else if focused && !*hovering.peek() {
                a11y_id.request_unfocus();
            }
        };

        let empty = value.read().is_empty() && !editable.editor().read().has_preedit();
        let editor = editable.editor().read();
        let selection = (focused || *finding.read())
            .then(|| editor.get_visible_selection(EditorLine::SingleParagraph))
            .flatten();
        let shown = use_hook(|| Rc::new(RefCell::default()));
        let text_shown = shown_text(&shown, &editor);
        let line_ends = selection.map(|range| {
            crate::glass::leaf(SelectedLineEnds {
                holder: holder.read().clone(),
                text: text_shown.clone(),
                range,
                offset: (padding_x, padding_y),
                color: highlight_color(),
            })
        });
        let paragraph = paragraph()
            .holder(holder.read().clone())
            .width(Size::fill())
            .line_height(style.font.line_height as f32 / style.font.size as f32)
            .on_sized(move |event: Event<SizedEventData>| {
                area.set(event.visible_area);
                // A new line grows the paragraph after the key that typed it, so the cursor is revealed again here.
                if a11y_id.is_focused() {
                    let cursor = editable.editor().peek().cursor_pos();
                    reveal_cursor(&holder.peek(), &value.peek(), cursor, scroll, padding_y);
                }
            })
            .on_pointer_down(on_press)
            .on_pointer_move(move |event: Event<PointerEventData>| {
                let over = link_under(
                    &holder.peek(),
                    &value.peek(),
                    styles,
                    event.element_location(),
                )
                .is_some();
                if over != *over_link.peek() {
                    over_link.set(over);
                }
            })
            .cursor(if *over_link.read() {
                CursorIcon::Pointer
            } else {
                CursorIcon::Text
            })
            .highlight_color(highlight_color())
            .highlights(selection.map(|selection| vec![selection]))
            .color(paints.fill(if empty {
                &style.placeholder
            } else {
                &style.text
            }))
            .spans_iter(if empty {
                vec![Span::new(self.placeholder.clone())].into_iter()
            } else {
                remembered_spans(
                    &styled,
                    &text_shown,
                    self.styles
                        .as_ref()
                        .map(|styles| styles.read())
                        .as_deref()
                        .map_or(&[], Vec::as_slice),
                    &paints,
                    ink(&style.link),
                )
                .into_iter()
            });
        let has_selection = editor.get_selection().is_some();
        let selecting = editor
            .get_visible_selection(EditorLine::SingleParagraph)
            .is_some_and(|(from, to)| from != to);
        let caret = (focused && !selecting && window_shows_focus()).then(|| {
            BlinkingCaret(Caret {
                holder: holder.read().clone(),
                text: if empty {
                    Rc::new(self.placeholder.to_string())
                } else {
                    text_shown.clone()
                },
                index: editor.cursor_pos(),
                align: TextAlign::Start,
                offset: (padding_x, padding_y),
                color: color(paints.color(&ShapeStyle::Accent)),
                place: Place::default(),
            })
        });
        let line = style.font.line_height as f32 + 2.0 * padding_y;
        let radius = style.shape.corner_radius(line, line, ambient());
        let field = edit_menu(
            dimmed(text_style(rect(), style.font), style.opacity),
            a11y_id,
            has_selection,
            *history.read(),
            Some(Spelling {
                value,
                index: spell_index,
                replace: Callback::new(move |(word, guess): (Range<usize>, String)| {
                    let old = value.peek().clone();
                    steps.remember();
                    replace_text(editable, value, word, &guess);
                    steps.follow_edit(&old, &value.peek());
                    history.set_if_modified((true, false));
                }),
            }),
        )
        .a11y_id(a11y_id)
        .a11y_focusable(true)
        .a11y_role(AccessibilityRole::MultilineTextInput)
        .a11y_alt(self.placeholder.to_string())
        .a11y_builder(|node| {
            node.set_value(value.read().clone());
            node.set_placeholder(self.placeholder.to_string());
        })
        .width(Size::fill())
        .height(self.height.clone())
        .corner_radius(radius)
        .painted(&paints, &style.background)
        .bordered(&paints, style.border.as_ref())
        .on_key_down(on_key_down)
        .on_key_up(move |event: Event<KeyboardEventData>| {
            editable.process_event(EditableEvent::KeyUp { key: &event.key });
        })
        .on_ime_preedit(move |event: Event<ImePreeditEventData>| {
            compose(editable, value, &event.text)
        })
        .cursor(CursorIcon::Text)
        .on_pointer_enter(move |_| hovering.set(true))
        .on_pointer_leave(move |_| hovering.set(false))
        .on_pointer_press(move |_| a11y_id.request_focus())
        .on_global_pointer_move(on_drag)
        .on_global_pointer_up(on_release)
        .child(
            ScrollView::new()
                .controller(scroll)
                .autohides(false)
                .expanded()
                .child(
                    rect()
                        .width(Size::fill())
                        .maybe_child(line_ends)
                        .child(
                            rect()
                                .width(Size::fill())
                                .padding(Gaps::new_symmetric(padding_y, padding_x))
                                .child(paragraph),
                        )
                        .child(Misspellings {
                            value,
                            holder: holder.read().clone(),
                            color: ink(&style.misspelling),
                            offset: (padding_x, padding_y),
                        })
                        .maybe_child(caret),
                ),
        );
        let field = if focused && style.border.is_some() {
            ring(field, radius.top_left(), resolved().accent)
        } else {
            field
        };
        if !*finding.read() {
            return self.overrides.apply(field);
        }
        let total = find_matches(&value.read(), &query.read()).len();
        let shown = (*current.read()).min(total.saturating_sub(1));
        let status = match total {
            _ if query.read().is_empty() => String::new(),
            0 => text!("find-none").to_owned(),
            _ => text!(
                "find-count",
                current = (shown + 1).to_string(),
                total = total.to_string()
            ),
        };
        let step = move |delta: isize| {
            let mut current = current;
            let total = find_matches(&value.peek(), &query.peek()).len();
            if total > 0 {
                let next = (*current.peek() as isize + delta).rem_euclid(total as isize);
                current.set(next as usize);
            }
        };
        let bar = rect()
            .width(Size::fill())
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .spacing(style.find_bar_spacing)
            .on_key_down(move |event: Event<KeyboardEventData>| {
                if event.key == Key::Named(NamedKey::Escape) {
                    finding.set(false);
                    a11y_id.request_focus();
                }
            })
            .child(
                rect().width(Size::flex(1.0)).child(
                    SearchField::new(query, text!("search"))
                        .auto_focus(true)
                        .on_navigate(move |key| {
                            step(if key == NamedKey::ArrowUp { -1 } else { 1 })
                        }),
                ),
            )
            .child(text(status, style.caption_font, ink(&style.caption)))
            .child(
                IconButton::new(Symbol::ChevronUp, text!("find-previous"))
                    .disabled(total == 0)
                    .on_press(move |_| step(-1)),
            )
            .child(
                IconButton::new(Symbol::ChevronDown, text!("find-next"))
                    .disabled(total == 0)
                    .on_press(move |_| step(1)),
            )
            .child(
                Button::new(text!("find-done"))
                    .size(ControlSize::Small)
                    .on_press(move |_| {
                        finding.set(false);
                        a11y_id.request_focus();
                    }),
            );
        let root = rect()
            .width(Size::fill())
            .height(self.height.clone())
            .spacing(style.spacing)
            .child(bar)
            .child(field.height(Size::flex(1.0)))
            .content(Content::flex());
        self.overrides.apply(root)
    }
}

/// The marks of an editor's misspelled words, on their own: a long check changes them many times a second.
#[derive(PartialEq)]
struct Misspellings {
    value: State<String>,
    holder: ParagraphHolder,
    color: Rgba,
    offset: (f32, f32),
}

impl Component for Misspellings {
    fn render(&self) -> impl IntoElement {
        crate::glass::leaf(Squiggles {
            holder: self.holder.clone(),
            input: None,
            text_left: Default::default(),
            ranges: use_misspellings(self.value, true),
            color: self.color,
            offset: self.offset,
            layout: crate::glass::whole_content(),
        })
    }
}

fn find_matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let text: Vec<char> = text.chars().map(fold).collect();
    let query: Vec<char> = query.chars().map(fold).collect();
    let mut found = Vec::new();
    let mut start = 0;
    while start + query.len() <= text.len() {
        if text[start..start + query.len()] == query[..] {
            found.push((start, start + query.len()));
            start += query.len();
        } else {
            start += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_core::integration::{ImeEventName, KeyboardEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    thread_local! {
        static SELECTION: Cell<Option<State<Range<usize>>>> = const { Cell::new(None) };
        static VALUE: Cell<Option<State<String>>> = const { Cell::new(None) };
        static STYLES: Cell<Option<State<Vec<StyleRun>>>> = const { Cell::new(None) };
    }

    fn value() -> State<String> {
        let value = use_state(|| "hello".to_owned());
        VALUE.set(Some(value));
        value
    }

    fn text_editor() -> Element {
        TextEditor::new(value(), "Notes").into_element()
    }

    fn text_view() -> Element {
        crate::views::text_view::TextView::new(value(), "", 13.0, 1.2, Color::BLACK)
            .height(Size::px(100.0))
            .auto_focus(true)
            .into_element()
    }

    fn focused_on(field: fn() -> Element) -> TestingRunner {
        let (mut window, _) = TestingRunner::new(field, Size2D::new(300.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        window.click_cursor((60.0, 10.0));
        window.sync_and_update();
        window
    }

    fn command(window: &mut TestingRunner, letter: &str) {
        window.send_event(PlatformEvent::Keyboard {
            name: KeyboardEventName::KeyDown,
            key: Key::Character(letter.to_owned()),
            code: Code::Unidentified,
            modifiers: Modifiers::META | Modifiers::CONTROL,
        });
        window.sync_and_update();
    }

    fn editor() -> impl IntoElement {
        let value = use_state(|| "hello".to_owned());
        let selection = use_state(|| 3..3);
        SELECTION.set(Some(selection));
        TextEditor::new(value, "Notes").selection(selection)
    }

    #[test]
    fn the_caret_of_an_empty_editor_is_inside_its_border_and_padding() {
        let empty = || TextEditor::new(use_state(String::new), "Notes");
        let (mut window, _) = TestingRunner::new(empty, Size2D::new(300.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        window.click_cursor((100.0, 10.0));
        window.poll_n(std::time::Duration::ZERO, 5);
        let caret = window.find(|_, element| {
            (element as &dyn std::any::Any)
                .downcast_ref::<Caret>()
                .map(|caret| caret.offset)
        });
        let border = ctdesign::HAIRLINE;
        assert_eq!(
            caret,
            Some((border + ctdesign::TEXT_EDITOR.line_fragment_padding, border))
        );
    }

    #[test]
    fn a_selection_past_the_text_is_clamped_and_written_back() {
        let (mut window, _) = TestingRunner::new(editor, Size2D::new(300.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let mut selection = SELECTION.get().expect("the editor rendered");
        assert_eq!(*selection.peek(), 3..3);
        window.run_in(|| selection.set(20..30));
        window.sync_and_update();
        window.sync_and_update();
        assert_eq!(*selection.peek(), 5..5);
        window.run_in(|| selection.set(1..4));
        window.sync_and_update();
        assert_eq!(*selection.peek(), 1..4);
    }

    #[test]
    fn a_composition_replaces_the_selected_text_and_undo_takes_back_the_run_typed() {
        let fields: [fn() -> Element; 3] = [
            || crate::controls::TextField::new(value(), "Name").into_element(),
            text_editor,
            text_view,
        ];
        for field in fields {
            let mut window = focused_on(field);
            command(&mut window, "a");
            // A dead key: its accent shows, goes, and the letter arrives.
            for text in ["´", ""] {
                window.send_event(PlatformEvent::ImePreedit {
                    name: ImeEventName::Preedit,
                    text: text.to_owned(),
                    cursor: None,
                });
                window.sync_and_update();
            }
            for letter in ["á", "b", "c"] {
                window.write_text(letter);
                window.sync_and_update();
                std::thread::sleep(Duration::from_millis(20));
            }
            let value = VALUE.get().expect("the field rendered");
            assert_eq!(*value.peek(), "ábc");
            command(&mut window, "z");
            assert_eq!(*value.peek(), "hello");
        }
    }

    #[test]
    fn return_replaces_the_selected_text() {
        for field in [text_editor, text_view] {
            let mut window = focused_on(field);
            command(&mut window, "a");
            window.press_key(Key::Named(NamedKey::Enter));
            window.sync_and_update();
            let value = VALUE.get().expect("the field rendered");
            assert_eq!(*value.peek(), "\n");
            command(&mut window, "z");
            assert_eq!(*value.peek(), "hello");
        }
    }

    #[test]
    fn escape_closes_the_find_bar_and_typing_goes_on_in_the_text() {
        let mut window = focused_on(text_editor);
        let fields = |window: &TestingRunner| {
            window
                .find_many(|_, element| {
                    let role = element.accessibility().builder.role();
                    (role == AccessibilityRole::TextInput).then_some(())
                })
                .len()
        };
        command(&mut window, "f");
        window.poll_n(Duration::ZERO, 5);
        assert_eq!(fields(&window), 1);
        window.press_key(Key::Named(NamedKey::Escape));
        window.poll_n(Duration::ZERO, 5);
        assert_eq!(fields(&window), 0);
        window.write_text("!");
        window.sync_and_update();
        let value = VALUE.get().expect("the editor rendered");
        assert!(value.peek().contains('!'));
    }

    #[test]
    fn undo_takes_back_the_styles_with_the_text_and_on_their_own() {
        fn bold() -> Vec<StyleRun> {
            vec![StyleRun {
                range: 0..5,
                style: crate::rich_text::RunStyle {
                    bold: true,
                    ..Default::default()
                },
            }]
        }
        let mut window = focused_on(|| {
            let styles = use_state(bold);
            STYLES.set(Some(styles));
            TextEditor::new(value(), "Notes")
                .styles(styles)
                .into_element()
        });
        let value = VALUE.get().expect("the editor rendered");
        let styles = STYLES.get().expect("the editor rendered");
        command(&mut window, "a");
        window.press_key(Key::Named(NamedKey::Backspace));
        window.sync_and_update();
        assert_eq!((value.peek().as_str(), styles.peek().len()), ("", 0));
        command(&mut window, "z");
        assert_eq!(
            (value.peek().clone(), styles.peek().clone()),
            ("hello".to_owned(), bold())
        );
        command(&mut window, "a");
        command(&mut window, "b");
        assert!(styles.peek().is_empty());
        command(&mut window, "z");
        assert_eq!(
            (value.peek().clone(), styles.peek().clone()),
            ("hello".to_owned(), bold())
        );
        command(&mut window, "y");
        assert!(styles.peek().is_empty());
    }

    #[test]
    fn undo_of_the_typing_keeps_the_styles_the_app_wrote_since() {
        let mut window = focused_on(|| {
            let styles = use_state(Vec::new);
            STYLES.set(Some(styles));
            TextEditor::new(value(), "Notes")
                .styles(styles)
                .into_element()
        });
        let value = VALUE.get().expect("the editor rendered");
        let mut styles = STYLES.get().expect("the editor rendered");
        window.press_key(Key::Named(NamedKey::End));
        window.write_text("!");
        window.sync_and_update();
        assert_eq!(*value.peek(), "hello!");
        let bold = crate::rich_text::toggle(&[], 6, 0..2, Emphasis::Bold);
        window.run_in(|| styles.set(bold.clone()));
        window.sync_and_update();
        command(&mut window, "z");
        assert_eq!((value.peek().as_str(), &*styles.peek()), ("hello", &bold));
        command(&mut window, "y");
        assert_eq!((value.peek().as_str(), &*styles.peek()), ("hello!", &bold));
    }
}
