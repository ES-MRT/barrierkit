use std::ops::Range;

// A gap wider than this share of the glyph's height between two glyphs of a line reads as a space.
const WORD_GAP: f32 = 0.2;

/// A rectangle on a page in points, from its top-left corner with y down, after its crop box and rotation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Rect {
    fn is_empty(&self) -> bool {
        self.max_x <= self.min_x || self.max_y <= self.min_y
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        (self.min_x..self.max_x).contains(&x) && (self.min_y..self.max_y).contains(&y)
    }

    fn union(&self, other: &Rect) -> Rect {
        Rect {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    // Half the shorter height in common, so a neighbour's ascender or descender stays on its line.
    fn same_line(&self, other: &Rect) -> bool {
        let overlap = self.max_y.min(other.max_y) - self.min_y.max(other.min_y);
        let shorter = (self.max_y - self.min_y).min(other.max_y - other.min_y);
        overlap > 0.0 && shorter > 0.0 && overlap >= shorter * 0.5
    }
}

/// A page's text in reading order, a space between words and a newline between lines, with the bounds of each
/// character, as PDFKit's `PDFPage.string` and `characterBounds(at:)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLayout {
    string: String,
    bounds: Vec<Rect>,
}

impl TextLayout {
    pub fn string(&self) -> &str {
        &self.string
    }

    /// The bounds of the character at `index`, counted in chars; empty for a space or newline added between words.
    pub fn character_bounds(&self, index: usize) -> Option<Rect> {
        self.bounds.get(index).copied()
    }

    /// The character under the point, else the nearest one on its line, as PDFKit's `PDFPage.characterIndex(at:)`.
    pub fn character_index(&self, x: f32, y: f32) -> Option<usize> {
        let drawn = || {
            self.bounds
                .iter()
                .enumerate()
                .filter(|(_, rect)| !rect.is_empty())
        };
        drawn()
            .find(|(_, rect)| rect.contains(x, y))
            .or_else(|| {
                drawn()
                    .filter(|(_, rect)| (rect.min_y..rect.max_y).contains(&y))
                    .min_by(|(_, a), (_, b)| {
                        let distance = |rect: &Rect| ((rect.min_x + rect.max_x) * 0.5 - x).abs();
                        distance(a).total_cmp(&distance(b))
                    })
            })
            .map(|(index, _)| index)
    }

    /// One rectangle per line of the characters in `range`, to highlight a selection or a search hit.
    pub fn selection_bounds(&self, range: Range<usize>) -> Vec<Rect> {
        let mut lines: Vec<Rect> = Vec::new();
        let count = self.bounds.len();
        for rect in
            &self.bounds[range.start.min(count)..range.end.clamp(range.start.min(count), count)]
        {
            if rect.is_empty() {
                continue;
            }
            match lines.last_mut() {
                Some(line) if line.same_line(rect) => *line = line.union(rect),
                _ => lines.push(*rect),
            }
        }
        lines
    }

    /// The char ranges where `query` appears, ignoring case, as PDFKit's `PDFDocument.findString(_:withOptions:)`
    /// with `.caseInsensitive`.
    pub fn find(&self, query: &str) -> Vec<Range<usize>> {
        let fold = |text: &str| -> Vec<char> {
            text.chars()
                .map(|char| char.to_lowercase().next().unwrap_or(char))
                .collect()
        };
        let (text, query) = (fold(&self.string), fold(query));
        if query.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut start = 0;
        while let Some(at) = text
            .get(start..)
            .and_then(|rest| rest.windows(query.len()).position(|window| window == query))
        {
            found.push(start + at..start + at + query.len());
            start += at + query.len();
        }
        found
    }

    /// A layout sent across the sandbox: one rect per char of `string`, or None.
    pub(crate) fn from_parts(string: String, bounds: Vec<Rect>) -> Option<Self> {
        (string.chars().count() == bounds.len()).then_some(Self { string, bounds })
    }

    pub(crate) fn bounds(&self) -> &[Rect] {
        &self.bounds
    }

    /// Adds a glyph's text drawn in `rect`, after a space or a newline when it starts a word or a line.
    pub(crate) fn push(&mut self, text: &str, rect: Rect) {
        let count = text.chars().count();
        if count == 0 || rect.is_empty() {
            return;
        }
        if let Some(last) = self
            .bounds
            .iter()
            .rev()
            .find(|rect| !rect.is_empty())
            .copied()
        {
            if !last.same_line(&rect) {
                self.separate(
                    '\n',
                    Rect {
                        min_x: last.max_x,
                        max_x: last.max_x,
                        ..last
                    },
                );
            } else if rect.min_x - last.max_x > (rect.max_y - rect.min_y) * WORD_GAP {
                self.separate(
                    ' ',
                    Rect {
                        min_x: last.max_x,
                        max_x: rect.min_x,
                        ..last
                    },
                );
            }
        }
        let width = (rect.max_x - rect.min_x) / count as f32;
        for (index, char) in text.chars().enumerate() {
            let min_x = rect.min_x + width * index as f32;
            self.string.push(char);
            self.bounds.push(Rect {
                min_x,
                max_x: min_x + width,
                ..rect
            });
        }
    }

    fn separate(&mut self, separator: char, rect: Rect) {
        if self.string.ends_with(char::is_whitespace) {
            return;
        }
        self.string.push(separator);
        self.bounds.push(Rect {
            min_y: rect.min_y,
            max_y: rect.min_y,
            ..rect
        });
    }
}

#[cfg(test)]
mod tests;
