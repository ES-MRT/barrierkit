use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use ctdesign::{Rgba, SPELLING};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::paragraph::{ParagraphElement, ParagraphHolderInner};
use freya_core::integration::FxHashMap;
use freya_core::node_id::NodeId;
use freya_core::prelude::*;
use freya_core::tree::{DiffModifies, Tree};
use freya_engine::prelude::{Paint, PaintStyle, Paragraph as SkParagraph};
use torin::prelude::Gaps;

use crate::platform::spelling;

thread_local! {
    static ACCEPTED: State<HashSet<String>> = State::create_global(HashSet::new());
}

pub fn personal_words(list: &str) -> HashSet<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn known(word: &str) -> bool {
    spelling::correctly_spelled(word) || ACCEPTED.with(|accepted| accepted.read().contains(word))
}

pub(crate) fn ignore(word: String) {
    ACCEPTED.with(|accepted| {
        let mut accepted = *accepted;
        accepted.write().insert(word);
    });
}

pub(crate) fn learn(word: String) {
    spelling::learn(word.clone());
    ignore(word);
}

pub fn dictionary_name(names: &[String], tag: &str) -> Option<String> {
    let tag = tag.replace('-', "_");
    let language = tag.split('_').next().unwrap_or(&tag);
    if names.contains(&tag) {
        return Some(tag);
    }
    let mut regional: Vec<&String> = names
        .iter()
        .filter(|name| *name == language || name.starts_with(&format!("{language}_")))
        .collect();
    regional.sort();
    regional.first().map(|name| (*name).clone())
}

// The Unicode «Combining Diacritical Marks» blocks: a decomposed letter stays one word.
fn is_combining_mark(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

pub fn words(text: &str) -> Vec<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let joins = |index: usize| {
        matches!(chars[index], '\'' | '’')
            && index > 0
            && chars[index - 1].is_alphanumeric()
            && chars
                .get(index + 1)
                .is_some_and(|next| next.is_alphanumeric())
    };
    let mut found = Vec::new();
    let mut start = None;
    for index in 0..=chars.len() {
        let inside = index < chars.len()
            && (chars[index].is_alphanumeric()
                || joins(index)
                || start.is_some() && is_combining_mark(chars[index]));
        match (inside, start) {
            (true, None) => start = Some(index),
            (false, Some(from)) => {
                if !chars[from..index].iter().any(char::is_ascii_digit) {
                    found.push(from..index);
                }
                start = None;
            }
            _ => {}
        }
    }
    found
}

pub fn misspelled(text: &str, known: impl Fn(&str) -> bool) -> Vec<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    words(text)
        .into_iter()
        .filter(|range| !known(&chars[range.clone()].iter().collect::<String>()))
        .collect()
}

/// `misspelled(new)` from `old` and its `found` ranges: only the lines an edit touched are checked again.
pub(crate) fn misspelled_after_edit(
    old: &str,
    found: &[Range<usize>],
    new: &str,
    known: impl Fn(&str) -> bool,
) -> Vec<Range<usize>> {
    let (old_chars, new_chars): (Vec<char>, Vec<char>) =
        (old.chars().collect(), new.chars().collect());
    // The same text again means the dictionary or the accepted words changed, so every word is checked again.
    if old_chars == new_chars {
        return misspelled(new, known);
    }
    let prefix = old_chars
        .iter()
        .zip(&new_chars)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = old_chars[prefix..]
        .iter()
        .rev()
        .zip(new_chars[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let start = new_chars[..prefix]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |newline| newline + 1);
    let edited_end = new_chars.len() - suffix;
    let end = new_chars[edited_end..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(new_chars.len(), |newline| edited_end + newline);
    let old_end = end + old_chars.len() - new_chars.len();
    let lines: String = new_chars[start..end].iter().collect();
    let shift = |range: &Range<usize>| {
        range.start + new_chars.len() - old_chars.len()
            ..range.end + new_chars.len() - old_chars.len()
    };
    found
        .iter()
        .filter(|range| range.end <= start)
        .cloned()
        .chain(
            misspelled(&lines, known)
                .into_iter()
                .map(|range| range.start + start..range.end + start),
        )
        .chain(
            found
                .iter()
                .filter(|range| range.start >= old_end)
                .map(shift),
        )
        .collect()
}

pub fn word_at(text: &str, index: usize) -> Option<Range<usize>> {
    words(text)
        .into_iter()
        .find(|range| range.start <= index && index <= range.end)
}

pub fn replace_chars(text: &str, range: Range<usize>, with: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars[..range.start].iter().collect::<String>()
        + with
        + &chars[range.end..].iter().collect::<String>()
}

pub(crate) fn utf16_range(text: &str, range: &Range<usize>) -> Range<usize> {
    let offset = |end: usize| text.chars().take(end).map(char::len_utf16).sum();
    offset(range.start)..offset(range.end)
}

pub(crate) fn use_misspellings(value: State<String>, checked: bool) -> Vec<Range<usize>> {
    let loaded = use_reactive(&(checked && spelling::ready()));
    let checked_last = use_hook(|| Rc::new(RefCell::new((String::new(), Vec::new()))));
    let ranges = use_memo(move || {
        let text = value.read();
        if !(*loaded.read() && spelling::ready()) {
            *checked_last.borrow_mut() = (String::new(), Vec::new());
            return Vec::new();
        }
        let mut last = checked_last.borrow_mut();
        let found = misspelled_after_edit(&last.0, &last.1, &text, known);
        let ranges = utf16_ranges(&text, &found);
        *last = (text.clone(), found);
        ranges
    });
    ranges.read().clone()
}

fn utf16_ranges(text: &str, ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut chars = text.chars();
    let (mut position, mut units) = (0, 0);
    let mut offset = |end: usize| {
        units += chars
            .by_ref()
            .take(end - position)
            .map(char::len_utf16)
            .sum::<usize>();
        position = end;
        units
    };
    ranges
        .iter()
        .map(|range| offset(range.start)..offset(range.end))
        .collect()
}

pub(crate) fn char_index(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= utf16
        })
        .count()
}

pub(crate) struct Suggestion {
    pub word: String,
    pub range: Range<usize>,
    pub guesses: Vec<String>,
}

pub(crate) fn suggestion(text: &str, index: usize) -> Option<Suggestion> {
    if !spelling::ready() {
        return None;
    }
    let range = word_at(text, index)?;
    let word: String = text.chars().skip(range.start).take(range.len()).collect();
    if known(&word) {
        return None;
    }
    Some(Suggestion {
        guesses: spelling::guesses(&word),
        word,
        range,
    })
}

type InputParagraph = (Rc<SkParagraph>, f64, Gaps, (f32, f32));

#[derive(Clone, Default)]
pub(crate) struct InputParagraphs(Rc<RefCell<FxHashMap<AccessibilityId, Option<InputParagraph>>>>);

impl PartialEq for InputParagraphs {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl InputParagraphs {
    pub(crate) fn watch(&self, field: AccessibilityId) {
        self.0.borrow_mut().entry(field).or_insert(None);
    }

    // Freya 0.5 renders an element without the tree, so the runner finds Input's paragraph after layout.
    pub(crate) fn refresh(&self, tree: &Tree) {
        self.0.borrow_mut().retain(|field, slot| {
            let Some((node, element)) = input_paragraph(tree, *field) else {
                return false;
            };
            *slot = element.sk_paragraph.0.borrow().as_ref().and_then(|inner| {
                let origin = tree.layout.get(&node)?.visible_area().origin;
                let padding = inner.padding;
                Some((
                    inner.paragraph.clone(),
                    inner.scale_factor,
                    padding,
                    (origin.x + padding.left(), origin.y + padding.top()),
                ))
            });
            true
        });
    }
}

#[derive(PartialEq)]
pub(crate) struct Squiggles {
    pub holder: ParagraphHolder,
    pub input: Option<(AccessibilityId, InputParagraphs)>,
    pub text_left: Rc<Cell<f32>>,
    pub ranges: Vec<Range<usize>>,
    pub color: Rgba,
    pub offset: (f32, f32),
    pub layout: LayoutData,
}

fn input_paragraph(tree: &Tree, field: AccessibilityId) -> Option<(NodeId, &ParagraphElement)> {
    let root = tree
        .accessibility_state
        .iter()
        .find_map(|(node, state)| (state.a11y_id == field).then_some(*node))?;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let element: Option<&dyn ElementExt> = tree.elements.get(&node).map(|e| &**e);
        if let Some(paragraph) = element.and_then(|e| (e as &dyn Any).downcast_ref()) {
            return Some((node, paragraph));
        }
        pending.extend(tree.children.get(&node).into_iter().flatten().rev());
    }
    None
}

impl Squiggles {
    fn draw(&self, context: &RenderContext, paragraph: &SkParagraph, (left, top): (f32, f32)) {
        let scale = context.scale_factor as f32;
        let (dot, pitch) = (SPELLING.dot * scale, SPELLING.pitch * scale);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Fill);
        paint.set_color(crate::theme::color(self.color));
        for range in &self.ranges {
            for rect in paragraph.get_rects_for_range(
                range.clone(),
                freya_engine::prelude::RectHeightStyle::Tight,
                freya_engine::prelude::RectWidthStyle::Tight,
            ) {
                let y = top + rect.rect.bottom - dot / 2.0;
                let width = rect.rect.width() - dot;
                let count = (width / pitch).floor().max(0.0);
                let start = left + rect.rect.left + dot / 2.0 + (width - count * pitch) / 2.0;
                for step in 0..=count as usize {
                    let x = start + step as f32 * pitch;
                    context.canvas.draw_circle((x, y), dot / 2.0, &paint);
                }
            }
        }
    }

    fn draw_in_input(
        &self,
        context: &RenderContext,
        field: AccessibilityId,
        inputs: &InputParagraphs,
    ) {
        let Some((paragraph, scale_factor, padding, origin)) =
            inputs.0.borrow().get(&field).cloned().flatten()
        else {
            return;
        };
        let inner = ParagraphHolderInner {
            paragraph,
            scale_factor,
            padding,
        };
        let area = context.layout_node.visible_area();
        let scale = context.scale_factor as f32;
        self.text_left.set((origin.0 - area.min_x()) / scale);
        let paragraph = inner.paragraph.clone();
        *self.holder.0.borrow_mut() = Some(inner);
        context.canvas.save();
        context.canvas.clip_rect(
            freya_engine::prelude::Rect::new(
                area.min_x(),
                area.min_y(),
                area.max_x(),
                area.max_y(),
            ),
            None,
            None,
        );
        self.draw(context, &paragraph, origin);
        context.canvas.restore();
    }
}

impl ElementExt for Squiggles {
    fn changed(&self, other: &std::rc::Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &std::rc::Rc<dyn ElementExt>) -> DiffModifies {
        crate::style_diff(self, other)
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        if let Some((field, inputs)) = &self.input {
            self.draw_in_input(&context, *field, inputs);
            return;
        }
        let Some(inner) = self
            .holder
            .0
            .borrow()
            .as_ref()
            .map(|inner| inner.paragraph.clone())
        else {
            return;
        };
        let area = context.layout_node.visible_area();
        let scale = context.scale_factor as f32;
        let origin = (
            area.min_x() + self.offset.0 * scale,
            area.min_y() + self.offset.1 * scale,
        );
        self.draw(&context, &inner, origin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_finds_what_a_full_check_finds() {
        let known = |word: &str| !word.starts_with('x');
        let edits = [
            ("", "ok xa\nfine xb"),
            ("ok xa\nfine xb", "ok xa\nfine xb xc"),
            ("ok xa\nfine xb xc", "ok\nnew xd line\nfine xb xc"),
            ("ok\nnew xd line\nfine xb xc", "ok\nfine xb xc"),
            ("a xe b", "a xxe b"),
            ("xf\n\nxg", "xf\n\nxg\n"),
            ("xh xh", "xh"),
        ];
        for (old, new) in edits {
            let found = misspelled(old, known);
            assert_eq!(
                misspelled_after_edit(old, &found, new, known),
                misspelled(new, known),
                "{old:?} -> {new:?}"
            );
        }
    }
}
