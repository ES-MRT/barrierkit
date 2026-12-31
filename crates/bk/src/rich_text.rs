use std::collections::BTreeMap;
use std::ops::Range;

use ctdesign::MONO;
use freya_core::prelude::*;

use crate::style::sized_font;
use crate::styles::{Paints, ShapeStyle};
use crate::theme::color;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub link: Option<String>,
    pub family: Option<String>,
    pub size: Option<f32>,
    pub foreground_style: Option<ShapeStyle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontChoice {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StyleRun {
    pub range: Range<usize>,
    pub style: RunStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Emphasis {
    Bold,
    Italic,
    Underline,
}

impl Emphasis {
    fn of(self, style: &mut RunStyle) -> &mut bool {
        match self {
            Self::Bold => &mut style.bold,
            Self::Italic => &mut style.italic,
            Self::Underline => &mut style.underline,
        }
    }
}

/// The style that starts at each character where it changes, up to `length`; the last run over a character wins.
struct Stretches {
    starts: BTreeMap<usize, RunStyle>,
    length: usize,
}

impl Stretches {
    fn new(runs: &[StyleRun], length: usize) -> Self {
        let mut stretches = Self {
            starts: BTreeMap::from([(0, RunStyle::default())]),
            length,
        };
        for run in runs {
            for style in stretches.styles_in(&run.range) {
                *style = run.style.clone();
            }
        }
        stretches
    }

    fn at(&self, index: usize) -> RunStyle {
        let style = self.starts.range(..=index).next_back();
        style.map(|(_, style)| style.clone()).unwrap_or_default()
    }

    fn cut(&mut self, at: usize) {
        let style = self.at(at);
        self.starts.entry(at).or_insert(style);
    }

    fn styles_in(&mut self, range: &Range<usize>) -> impl Iterator<Item = &mut RunStyle> {
        let end = range.end.min(self.length);
        let start = range.start.min(end);
        self.cut(start);
        self.cut(end);
        self.starts.range_mut(start..end).map(|(_, style)| style)
    }

    /// Every stretch in order, with equal neighbors merged.
    fn merged(self) -> Vec<StyleRun> {
        let mut runs: Vec<StyleRun> = Vec::new();
        let length = self.length;
        for (start, style) in self.starts.into_iter().filter(|(at, _)| *at < length) {
            if let Some(run) = runs.last_mut() {
                if run.style == style {
                    continue;
                }
                run.range.end = start;
            }
            runs.push(StyleRun {
                range: start..length,
                style,
            });
        }
        runs
    }

    fn runs(self) -> Vec<StyleRun> {
        let mut runs = self.merged();
        runs.retain(|run| run.style != RunStyle::default());
        runs
    }
}

fn runs_from(styles: &[RunStyle]) -> Vec<StyleRun> {
    let mut runs: Vec<StyleRun> = Vec::new();
    for (index, style) in styles.iter().enumerate() {
        if *style == RunStyle::default() {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.range.end == index && run.style == *style => run.range.end += 1,
            _ => runs.push(StyleRun {
                range: index..index + 1,
                style: style.clone(),
            }),
        }
    }
    runs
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

pub fn restyle_after_edit(runs: &[StyleRun], old: &str, new: &str) -> Vec<StyleRun> {
    if runs.is_empty() {
        return Vec::new();
    }
    let (removed, inserted) = edited(old, new);
    let start = old[..removed.start].chars().count();
    let old_end = start + old[removed.clone()].chars().count();
    let new_end = start + new[inserted].chars().count();
    let rest = old[removed.end..].chars().count();
    let mut stretches = Stretches::new(runs, old_end + rest);
    let inherited = start
        .checked_sub(1)
        .map_or_else(RunStyle::default, |index| RunStyle {
            link: None,
            ..stretches.at(index)
        });
    stretches.cut(old_end);
    let after = stretches.starts.split_off(&old_end);
    stretches.starts.split_off(&start);
    stretches.starts.insert(start, inherited);
    let moved = after
        .into_iter()
        .map(|(at, style)| (at - old_end + new_end, style));
    stretches.starts.extend(moved);
    stretches.length = new_end + rest;
    stretches.runs()
}

pub fn toggle(
    runs: &[StyleRun],
    length: usize,
    range: Range<usize>,
    emphasis: Emphasis,
) -> Vec<StyleRun> {
    let mut stretches = Stretches::new(runs, length);
    let on = !stretches.styles_in(&range).all(|style| *emphasis.of(style));
    for style in stretches.styles_in(&range) {
        *emphasis.of(style) = on;
    }
    stretches.runs()
}

fn style_at(runs: &[StyleRun], index: usize) -> Option<&RunStyle> {
    let run = runs.iter().rev().find(|run| run.range.contains(&index))?;
    Some(&run.style)
}

pub fn font_at(runs: &[StyleRun], length: usize, index: usize) -> FontChoice {
    let style = style_at(runs, index)
        .filter(|_| index < length)
        .cloned()
        .unwrap_or_default();
    FontChoice {
        family: style
            .family
            .unwrap_or_else(|| ctdesign::BODY.family.to_owned()),
        size: style.size.unwrap_or(ctdesign::BODY.size as f32),
        bold: style.bold,
        italic: style.italic,
    }
}

pub fn apply_font(
    runs: &[StyleRun],
    length: usize,
    range: Range<usize>,
    font: &FontChoice,
) -> Vec<StyleRun> {
    let mut stretches = Stretches::new(runs, length);
    for style in stretches.styles_in(&range) {
        style.family = Some(font.family.clone());
        style.size = Some(font.size);
        style.bold = font.bold;
        style.italic = font.italic;
    }
    stretches.runs()
}

pub fn link_at(runs: &[StyleRun], index: usize) -> Option<&str> {
    style_at(runs, index)?.link.as_deref()
}

type Delimiter = (&'static str, fn(&mut RunStyle));

const DELIMITERS: [Delimiter; 6] = [
    ("***", |style| {
        style.bold = true;
        style.italic = true;
    }),
    ("**", |style| style.bold = true),
    ("__", |style| style.bold = true),
    ("~~", |style| style.strikethrough = true),
    ("*", |style| style.italic = true),
    ("_", |style| style.italic = true),
];

/// Parses inline Markdown (`**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, `[title](url)`, `\*`) into the plain text and its runs; markers without a closing mate stay literal.
pub fn markdown(source: &str) -> (String, Vec<StyleRun>) {
    let mut text = String::new();
    let mut styles = Vec::new();
    inline(source, &RunStyle::default(), &mut text, &mut styles);
    (text, runs_from(&styles))
}

fn inline(source: &str, base: &RunStyle, text: &mut String, styles: &mut Vec<RunStyle>) {
    let mut rest = source;
    let mut before = None;
    while let Some(first) = rest.chars().next() {
        let used = construct(rest, before, base, text, styles).unwrap_or_else(|| {
            text.push(first);
            styles.push(base.clone());
            first.len_utf8()
        });
        before = rest[..used].chars().last();
        rest = &rest[used..];
    }
}

fn push(text: &mut String, styles: &mut Vec<RunStyle>, content: &str, style: &RunStyle) {
    text.push_str(content);
    styles.extend(content.chars().map(|_| style.clone()));
}

// The bytes of `rest` a construct takes, after it wrote the construct's text and styles.
fn construct(
    rest: &str,
    before: Option<char>,
    base: &RunStyle,
    text: &mut String,
    styles: &mut Vec<RunStyle>,
) -> Option<usize> {
    let body = &rest[rest.chars().next()?.len_utf8()..];
    match rest.chars().next()? {
        '\\' => {
            let escaped = body.chars().next().filter(char::is_ascii_punctuation)?;
            push(text, styles, &escaped.to_string(), base);
            return Some(1 + escaped.len_utf8());
        }
        '`' => {
            let end = body.find('`').filter(|end| *end > 0)?;
            let code = RunStyle {
                family: Some(MONO.family.to_owned()),
                ..base.clone()
            };
            push(text, styles, &body[..end], &code);
            return Some(end + 2);
        }
        '[' => {
            let title_end = body.find("](")?;
            let url_end = title_end + 2 + body[title_end + 2..].find(')')?;
            let link = RunStyle {
                link: Some(body[title_end + 2..url_end].to_owned()),
                ..base.clone()
            };
            inline(&body[..title_end], &link, text, styles);
            return Some(url_end + 2);
        }
        _ => {}
    }
    DELIMITERS.iter().find_map(|(delimiter, apply)| {
        let inner = rest.strip_prefix(delimiter)?;
        let underscore = delimiter.starts_with('_');
        if inner.is_empty()
            || inner.starts_with(char::is_whitespace)
            || underscore && before.is_some_and(char::is_alphanumeric)
        {
            return None;
        }
        let close = closing(inner, delimiter)?;
        let mut style = base.clone();
        apply(&mut style);
        inline(&inner[..close], &style, text, styles);
        Some(delimiter.len() + close + delimiter.len())
    })
}

// A closing mate follows a non-space and, for a single mark or an underscore, is not part of a longer run.
fn closing(inner: &str, delimiter: &str) -> Option<usize> {
    let mark = delimiter.chars().next()?;
    inner
        .match_indices(delimiter)
        .map(|(at, _)| at)
        .find(|&at| {
            let after = &inner[at + delimiter.len()..];
            let before = inner[..at].chars().last();
            at > 0
                && before.is_some_and(|c| !c.is_whitespace())
                && (delimiter.len() > 1 && mark != '_'
                    || before != Some(mark) && !after.starts_with(mark))
                && (mark != '_' || !after.starts_with(char::is_alphanumeric))
        })
}

/// One Freya span for each run of equal style, with the link of the run; `link` colors links.
pub(crate) fn styled_spans(
    text: &str,
    runs: &[StyleRun],
    paints: &Paints,
    link: ctdesign::Rgba,
) -> Vec<(Span<'static>, Option<String>)> {
    if runs.is_empty() {
        return vec![(Span::new(text.to_owned()), None)];
    }
    let mut spans = Vec::new();
    let mut rest = text;
    for StyleRun { range, style } in Stretches::new(runs, text.chars().count()).merged() {
        let end = rest.char_indices().nth(range.len());
        let (run, after) = rest.split_at(end.map_or(rest.len(), |(at, _)| at));
        rest = after;
        let mut span = Span::new(run.to_owned());
        if style.bold {
            span = span.font_weight(FontWeight::BOLD);
        }
        if style.italic {
            span = span.font_slant(FontSlant::Italic);
        }
        let families: Vec<&str> = style
            .family
            .iter()
            .flat_map(|list| list.split(','))
            .map(str::trim)
            .collect();
        if let Some(size) = style.size {
            let first = families.first().copied().unwrap_or(ctdesign::BODY.family);
            span = sized_font(span, first, size);
        }
        for family in families {
            span = span.font_family(crate::fonts::system_family(family).to_owned());
        }
        if let Some(foreground) = &style.foreground_style {
            span = span.color(color(paints.color(foreground)));
        }
        if style.link.is_some() {
            span = span.color(color(link));
        }
        if style.link.is_some() || style.underline {
            span = span.text_decoration(TextDecoration::Underline);
        } else if style.strikethrough {
            span = span.text_decoration(TextDecoration::LineThrough);
        }
        spans.push((span, style.link));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(range: Range<usize>, set: impl Fn(&mut RunStyle)) -> StyleRun {
        let mut style = RunStyle::default();
        set(&mut style);
        StyleRun { range, style }
    }

    #[test]
    fn the_last_run_over_a_character_wins_in_its_look_and_in_its_link() {
        let linked =
            |url: &'static str| move |style: &mut RunStyle| style.link = Some(url.to_owned());
        let runs = [run(0..6, linked("first")), run(2..4, linked("last"))];
        assert_eq!(link_at(&runs, 1), Some("first"));
        assert_eq!(link_at(&runs, 3), Some("last"));
        let merged = Stretches::new(&runs, 5).merged();
        let ranges: Vec<Range<usize>> = merged.into_iter().map(|run| run.range).collect();
        assert_eq!(ranges, [0..2, 2..4, 4..5]);
    }

    #[test]
    fn an_edit_moves_the_runs_after_it_and_what_is_typed_inherits_all_but_the_link() {
        let bold = |style: &mut RunStyle| style.bold = true;
        let link = |style: &mut RunStyle| {
            style.bold = true;
            style.link = Some("url".to_owned());
        };
        let runs = [run(0..2, link), run(4..6, bold)];
        assert_eq!(
            restyle_after_edit(&runs, "éa cde", "éaxy cde"),
            [run(0..2, link), run(2..4, bold), run(6..8, bold)]
        );
        assert_eq!(
            restyle_after_edit(&runs, "éa cde", "éde"),
            [run(0..1, link), run(1..3, bold)]
        );
        assert_eq!(restyle_after_edit(&runs, "éa cde", ""), []);
    }

    #[test]
    fn a_backward_or_far_range_changes_nothing_and_does_not_panic() {
        let runs = [run(0..2, |style| style.italic = true)];
        #[expect(clippy::reversed_empty_ranges)]
        for range in [5..1, 9..12] {
            assert_eq!(toggle(&runs, 4, range, Emphasis::Bold), runs);
        }
        assert_eq!(
            toggle(&runs, 4, 1..9, Emphasis::Bold)[1],
            run(1..2, |style| {
                style.italic = true;
                style.bold = true;
            })
        );
    }
}
