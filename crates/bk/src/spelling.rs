use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{LazyLock, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Instant, SystemTime};

use ctdesign::{Rgba, SPELLING};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::paragraph::{ParagraphElement, ParagraphHolderInner};
use freya_core::integration::FxHashMap;
use freya_core::node_id::NodeId;
use freya_core::prelude::*;
use freya_core::tree::{DiffModifies, Tree};
use freya_engine::prelude::{Paint, PaintStyle, Paragraph as SkParagraph};
use spellbook::Dictionary;
use torin::prelude::Gaps;

use crate::platform::FILE_POLL;

static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();
static PERSONAL: LazyLock<Mutex<Personal>> = LazyLock::new(Mutex::default);

#[derive(Default)]
struct Personal {
    path: Option<PathBuf>,
    words: HashSet<String>,
    pending: Vec<String>,
    stamp: Option<SystemTime>,
    looked: Option<Instant>,
    unreadable: bool,
}

impl Personal {
    fn open(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.refresh();
        self.save();
    }

    // Every render asks for the dictionary; the list changes only by hand or from another app, so a look a second.
    fn refresh(&mut self) {
        let Some(path) = &self.path else { return };
        if self
            .looked
            .is_some_and(|looked| looked.elapsed() < FILE_POLL)
        {
            return;
        }
        self.looked = Some(Instant::now());
        let stamp = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok();
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => {
                // The file is left untouched: appending to it could bury what is unreadable.
                tracing::warn!(%error, path = %path.display(), "BarrierKit: could not read the personal dictionary");
                self.unreadable = true;
                return;
            }
        };
        self.words = personal_words(&text);
        self.unreadable = false;
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        if self.unreadable || self.pending.is_empty() {
            return;
        }
        let glued =
            std::fs::read(path).is_ok_and(|bytes| bytes.last().is_some_and(|&last| last != b'\n'));
        let saved = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
            })
            .and_then(|mut file| {
                if glued {
                    writeln!(file)?;
                }
                self.pending
                    .iter()
                    .try_for_each(|word| writeln!(file, "{word}"))
            });
        match saved {
            Ok(()) => self.pending.clear(),
            Err(error) => tracing::warn!(%error, "BarrierKit: could not save the learned word"),
        }
    }
}

fn personal() -> MutexGuard<'static, Personal> {
    crate::lock(&PERSONAL)
}

thread_local! {
    static ACCEPTED: State<HashSet<String>> = State::create_global(HashSet::new());
}

pub(crate) fn dictionary() -> Option<&'static Dictionary> {
    personal().refresh();
    static LOAD: Once = Once::new();
    LOAD.call_once(|| {
        std::thread::spawn(|| {
            let _ = DICTIONARY.set(load());
        });
    });
    DICTIONARY.get()?.as_ref()
}

fn load() -> Option<Dictionary> {
    let dirs = dictionary_dirs();
    let names: Vec<(PathBuf, String)> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".dic")?.to_owned();
            Some((path.with_extension(""), name))
        })
        .collect();
    let listed: Vec<String> = names.iter().map(|(_, name)| name.clone()).collect();
    let chosen = crate::i18n::languages()
        .iter()
        .find_map(|tag| dictionary_name(&listed, tag))?;
    let (base, _) = names.iter().find(|(_, name)| *name == chosen)?;
    if let Some(path) = personal_list(&chosen) {
        personal().open(path);
    }
    let aff = std::fs::read_to_string(base.with_extension("aff")).ok()?;
    let dic = std::fs::read_to_string(base.with_extension("dic")).ok()?;
    match Dictionary::new(&aff, &dic) {
        Ok(dictionary) => Some(dictionary),
        Err(error) => {
            tracing::warn!(%error, dictionary = %chosen, "BarrierKit: could not read the dictionary");
            None
        }
    }
}

// Hunspell's search path: DICPATH first, then the hunspell and myspell data dirs (hunspell(1)).
fn dictionary_dirs() -> Vec<PathBuf> {
    let paths = |name: &str| {
        std::env::var_os(name)
            .map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut dirs = paths("DICPATH");
    for base in ctappearance::xdg::data_home()
        .into_iter()
        .chain(ctappearance::xdg::data_dirs())
    {
        dirs.push(base.join("hunspell"));
        dirs.push(base.join("myspell"));
    }
    dirs
}

// Enchant's per-user word list, shared with GTK and GNOME apps (enchant(5)).
fn personal_list(name: &str) -> Option<PathBuf> {
    Some(
        ctappearance::xdg::config_home()?
            .join("enchant")
            .join(format!("{name}.dic")),
    )
}

pub fn personal_words(list: &str) -> HashSet<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn known(dictionary: &Dictionary, word: &str) -> bool {
    dictionary.check(word)
        || personal().words.contains(word)
        || ACCEPTED.with(|accepted| accepted.read().contains(word))
}

pub(crate) fn ignore(word: String) {
    ACCEPTED.with(|accepted| {
        let mut accepted = *accepted;
        accepted.write().insert(word);
    });
}

pub(crate) fn learn(word: String) {
    {
        let mut personal = personal();
        personal.pending.push(word.clone());
        personal.save();
    }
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
    let loaded = use_reactive(&(checked && dictionary().is_some()));
    let checked_last = use_hook(|| Rc::new(RefCell::new((String::new(), Vec::new()))));
    let ranges = use_memo(move || {
        let text = value.read();
        let Some(dictionary) = loaded.read().then(dictionary).flatten() else {
            *checked_last.borrow_mut() = (String::new(), Vec::new());
            return Vec::new();
        };
        let mut last = checked_last.borrow_mut();
        let found = misspelled_after_edit(&last.0, &last.1, &text, |word| known(dictionary, word));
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
    let dictionary = dictionary()?;
    let range = word_at(text, index)?;
    let word: String = text.chars().skip(range.start).take(range.len()).collect();
    if known(dictionary, &word) {
        return None;
    }
    let mut guesses = Vec::new();
    dictionary.suggest(&word, &mut guesses);
    Some(Suggestion {
        word,
        range,
        guesses,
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
                Some((
                    inner.paragraph.clone(),
                    inner.scale_factor,
                    inner.padding,
                    (origin.x, origin.y),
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
        let dot = SPELLING.dot * context.scale_factor as f32;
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
                let y = top + rect.rect.bottom + dot / 2.0;
                let width = rect.rect.width() - dot;
                let count = (width / (dot * 2.0)).floor().max(0.0);
                let start = left + rect.rect.left + dot / 2.0 + (width - count * dot * 2.0) / 2.0;
                for step in 0..=count as usize {
                    let x = start + step as f32 * dot * 2.0;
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
