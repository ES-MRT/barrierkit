use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use ctdesign::{Rgba, SPELLING};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::paragraph::{ParagraphElement, ParagraphHolderInner};
use freya_core::integration::FxHashMap;
use freya_core::node_id::NodeId;
use freya_core::prelude::*;
use freya_core::tree::{DiffModifies, Tree};
use freya_engine::prelude::{Canvas, Paint, PaintStyle, Paragraph as SkParagraph};
use torin::prelude::Gaps;

use crate::platform::spelling;
use crate::platform::timer::{SPELLING_PAUSE, SPELLING_TURN};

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

fn misspelled(text: &str, known: impl Fn(&str) -> bool) -> Vec<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    words(text)
        .into_iter()
        .filter(|range| !known(&chars[range.clone()].iter().collect::<String>()))
        .collect()
}

/// The misspelled words of `text` found so far, in characters; `pending`, in bytes, is whole lines still to check.
#[derive(Default)]
struct Checked {
    text: String,
    accepted: usize,
    found: Vec<Range<usize>>,
    pending: Range<usize>,
    next: Option<TaskHandle>,
}

impl Checked {
    /// Leaves pending only the lines an edit touched, or every one when there are more `accepted` words.
    fn follow(&mut self, text: &str, accepted: usize) {
        if self.accepted != accepted {
            self.accepted = accepted;
            self.text.clear();
            self.found.clear();
            self.pending = 0..0;
        }
        if self.text == text {
            return;
        }
        let (was, now) = edited(&self.text, text);
        let mut start = text[..now.start].rfind('\n').map_or(0, |at| at + 1);
        let mut end = was.end + text[now.end..].find('\n').unwrap_or(text.len() - now.end);
        if !self.pending.is_empty() {
            start = start.min(self.pending.start);
            end = end.max(self.pending.end);
        }
        let count = |text: &str| text.chars().count();
        let (first, last) = (count(&self.text[..start]), count(&self.text[..end]));
        let (old, new) = (count(&self.text), count(text));
        self.found
            .retain(|range| range.end <= first || range.start >= last);
        for range in self.found.iter_mut().filter(|range| range.start >= last) {
            *range = range.start + new - old..range.end + new - old;
        }
        self.pending = start..end + text.len() - self.text.len();
        text.clone_into(&mut self.text);
    }

    // shortcut: a line is checked whole, until a text of one endless line has to be checked in turns too.
    fn go_on(&mut self, known: impl Fn(&str) -> bool, mut tired: impl FnMut() -> bool) {
        let mut at = self.text[..self.pending.start].chars().count();
        let mut place = self.found.partition_point(|range| range.start < at);
        while !self.pending.is_empty() {
            let rest = &self.text[self.pending.clone()];
            let line = rest.split_inclusive('\n').next().unwrap_or(rest);
            let found = misspelled(line, &known);
            let count = found.len();
            let moved = found
                .into_iter()
                .map(|range| range.start + at..range.end + at);
            self.found.splice(place..place, moved);
            place += count;
            at += line.chars().count();
            self.pending.start += line.len();
            if tired() {
                break;
            }
        }
    }
}

fn word_at(text: &str, index: usize) -> Option<Range<usize>> {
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

/// The bytes that an edit from `old` to `new` took out of `old`, and those it put in `new`.
pub(crate) fn edited(old: &str, new: &str) -> (Range<usize>, Range<usize>) {
    let same = |(a, b): &(u8, u8)| a == b;
    let shortest = old.len().min(new.len());
    let mut start = old.bytes().zip(new.bytes()).take_while(same).count();
    while !old.is_char_boundary(start) {
        start -= 1;
    }
    let ends = old.bytes().rev().zip(new.bytes().rev());
    let mut tail = ends.take(shortest - start).take_while(same).count();
    while !old.is_char_boundary(old.len() - tail) {
        tail -= 1;
    }
    (start..old.len() - tail, start..new.len() - tail)
}

pub(crate) fn utf16_range(text: &str, range: &Range<usize>) -> Range<usize> {
    let offset = |end: usize| text.chars().take(end).map(char::len_utf16).sum();
    offset(range.start)..offset(range.end)
}

pub(crate) fn use_misspellings(value: State<String>, checked: bool) -> Vec<Range<usize>> {
    let mut arrived = use_state(|| ());
    arrived.read();
    let ready = checked && spelling::ready();
    use_side_effect_with_deps(&(checked && !ready), move |waiting| {
        if *waiting {
            spawn(async move {
                spelling::loaded().await;
                arrived.write();
            });
        }
    });
    let ready = use_reactive(&ready);
    let mut turn = use_state(|| ());
    let last = use_hook(|| Rc::new(RefCell::new(Checked::default())));
    let ranges = use_memo(move || {
        turn.read();
        let text = value.read();
        let mut last = last.borrow_mut();
        if let Some(next) = last.next.take() {
            next.cancel();
        }
        if !(*ready.read() && spelling::ready()) {
            *last = Checked::default();
            return Vec::new();
        }
        last.follow(&text, ACCEPTED.with(|accepted| accepted.read().len()));
        let start = Instant::now();
        last.go_on(known, || start.elapsed() > SPELLING_TURN);
        if !last.pending.is_empty() {
            last.next = Some(spawn(async move {
                timer(SPELLING_PAUSE).await;
                turn.write();
            }));
        }
        utf16_ranges(&text, &last.found)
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

/// The UTF-16 units of the lines of `paragraph`, which starts at `top`, that the canvas lets through, and of one more
/// at each end: a position there is before or after all of them, whatever the direction of the text.
fn visible(canvas: &Canvas, paragraph: &SkParagraph, top: f32) -> Range<usize> {
    let Some(clip) = canvas.local_clip_bounds() else {
        return 0..0;
    };
    let line = paragraph.height() / paragraph.line_number().max(1) as f32;
    let (above, below) = (clip.top - top - line, clip.bottom - top + line);
    let at = |y: f32| {
        paragraph
            .get_glyph_position_at_coordinate((0.0, y))
            .position
            .max(0) as usize
    };
    let start = if above <= 0.0 { 0 } else { at(above) };
    let end = if below >= paragraph.height() {
        usize::MAX
    } else {
        at(below)
    };
    start..end
}

impl Squiggles {
    fn draw(&self, context: &RenderContext, paragraph: &SkParagraph, (left, top): (f32, f32)) {
        let scale = context.scale_factor as f32;
        let (dot, pitch) = (SPELLING.dot * scale, SPELLING.pitch * scale);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Fill);
        paint.set_color(crate::theme::color(self.color));
        let visible = visible(context.canvas, paragraph, top);
        let shown = |range: &&Range<usize>| range.end > visible.start && range.start < visible.end;
        for range in self.ranges.iter().filter(shown) {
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
    use freya_engine::prelude::{ParagraphBuilder, ParagraphStyle, raster_n32_premul};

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
            // The edit comes after the whole old text was checked, or only its first line.
            for tired in [false, true] {
                let mut checked = Checked::default();
                checked.follow(old, 0);
                checked.go_on(known, || tired);
                checked.follow(new, 0);
                checked.go_on(known, || false);
                assert_eq!(checked.found, misspelled(new, known), "{old:?} -> {new:?}");
            }
        }
    }

    #[test]
    fn only_the_lines_that_show_have_their_marks_drawn() {
        let style = ParagraphStyle::default();
        let mut builder = ParagraphBuilder::new(&style, crate::fonts::collection());
        builder.add_text("word\n".repeat(100));
        let mut paragraph = builder.build();
        paragraph.layout(200.0);
        let line = paragraph.height() / paragraph.line_number() as f32;
        let mut surface = raster_n32_premul((200, (3.0 * line) as i32)).unwrap();
        let mut shown = |top: f32| visible(surface.canvas(), &paragraph, top * line);
        let (first, last) = (shown(-50.0).start / 5, shown(-50.0).end / 5);
        assert!((48..=50).contains(&first) && (53..=55).contains(&last));
        assert_eq!(shown(0.0).start, 0);
        assert_eq!(shown(-98.0).end, usize::MAX);
    }

    #[test]
    fn a_long_text_is_checked_a_line_a_turn_and_again_when_a_word_is_accepted() {
        let starts = |checked: &Checked| -> Vec<usize> {
            checked.found.iter().map(|range| range.start).collect()
        };
        let mut checked = Checked::default();
        checked.follow("xa ñu\nxb\nok", 0);
        for found in [vec![0], vec![0, 6], vec![0, 6]] {
            checked.go_on(|word| !word.starts_with('x'), || true);
            assert_eq!(starts(&checked), found);
        }
        assert!(checked.pending.is_empty());
        checked.follow("xa ñu\nxb\nok", 1);
        checked.go_on(|word| word != "xb", || false);
        assert_eq!(starts(&checked), [6]);
    }
}
