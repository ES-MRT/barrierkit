use std::cell::RefCell;

use ctdesign::SYSTEM_SIZE_ASCENT;
use freya_engine::prelude::{
    Canvas as SkCanvas, FontArguments, FontCollection, FontMgr, FontStyle, Paint, ParagraphBuilder,
    ParagraphStyle, Point, Slant, TextStyle, Typeface, TypefaceFontProvider, VariationCoordinate,
    VariationPosition, Weight, Width,
};
use skia_safe::{Font, FourByteTag, GlyphId};

use crate::elements::system_line_height;
use crate::fonts::track;
use crate::platform::SYSTEM_FONTS;
use crate::symbol::RecentCache;

/// SwiftUI's `Font.Design`: which of the system's faces. A system without them draws its own nearest one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontDesign {
    #[default]
    Default,
    Serif,
    Rounded,
}

/// SwiftUI's `Font.system(size:weight:design:)` for text that a canvas draws, at any place of the face's design space.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemFont {
    size: f32,
    weight: i32,
    design: FontDesign,
    italic: bool,
    monospaced_digit: bool,
    tracking: f32,
    axes: Vec<(u32, f32)>,
}

/// A name in a font file: four letters in one number.
fn tag(name: &str) -> u32 {
    name.bytes()
        .fold(0, |tag, letter| (tag << 8) | u32::from(letter))
}

type Key = (FontDesign, bool, i32, u32, Vec<(u32, u32)>);

/// A face at its place, and what the system adds after each of its letters.
#[derive(Clone)]
struct Placed {
    fonts: FontCollection,
    face: Typeface,
    tracking: f32,
}

thread_local! {
    static PLACED: RefCell<RecentCache<Key, Placed>> = RefCell::new(RecentCache::new(64));
}

impl SystemFont {
    pub fn new(size: f32) -> Self {
        Self {
            size,
            weight: 400,
            design: FontDesign::Default,
            italic: false,
            monospaced_digit: false,
            tracking: 0.0,
            axes: Vec::new(),
        }
    }

    /// 100 to 900 in hundreds, as the kit's other weights: 400 is regular, 600 semibold.
    pub fn weight(mut self, weight: i32) -> Self {
        self.weight = weight.clamp(100, 900) / 100 * 100;
        self
    }

    pub fn design(mut self, design: FontDesign) -> Self {
        self.design = design;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// Digits of one width, so that a number that changes stands still.
    pub fn monospaced_digit(mut self) -> Self {
        self.monospaced_digit = true;
        self
    }

    /// Points after each letter, added to what the system puts there at this size.
    pub fn tracking(mut self, tracking: f32) -> Self {
        self.tracking = tracking;
        self
    }

    /// A place on one axis of a variable face, as `"wght"` or `"wdth"`; an axis the face lacks is left out.
    /// Without `"opsz"` the face takes its optical size from the size.
    pub fn axis(mut self, name: &str, value: f32) -> Self {
        self.axes.push((tag(name), value));
        self
    }

    fn style(&self) -> FontStyle {
        let slant = if self.italic {
            Slant::Italic
        } else {
            Slant::Upright
        };
        FontStyle::new(Weight::from(self.weight), Width::NORMAL, slant)
    }

    fn placed(&self) -> Placed {
        let axes = self.axes.iter().map(|(name, at)| (*name, at.to_bits()));
        let key = (
            self.design,
            self.italic,
            self.weight,
            self.size.to_bits(),
            axes.collect(),
        );
        PLACED.with_borrow_mut(|cache| {
            cache.get(&key).unwrap_or_else(|| {
                let placed = self.place();
                cache.insert(key, placed.clone());
                placed
            })
        })
    }

    fn place(&self) -> Placed {
        let families: &[&str] = match self.design {
            FontDesign::Default => &[SYSTEM_FONTS.0],
            FontDesign::Serif => &[".AppleSystemUIFontSerif", "serif"],
            FontDesign::Rounded => &[".AppleSystemUIFontRounded", SYSTEM_FONTS.0],
        };
        let (system, style) = (FontMgr::default(), self.style());
        let face = (families.iter())
            .find_map(|family| system.match_family_style(family, style))
            .or_else(|| system.legacy_make_typeface(None, style))
            .unwrap_or_else(|| Font::default().typeface());
        // Skia pins the optical size of a face.
        let mut wanted = vec![(tag("opsz"), self.size)];
        wanted.extend(&self.axes);
        let coordinates: Vec<VariationCoordinate> = face
            .variation_design_parameters()
            .into_iter()
            .flatten()
            .filter_map(|axis| {
                let (_, value) =
                    (wanted.iter()).rfind(|(tag, _)| axis.tag == FourByteTag::from(*tag))?;
                Some(VariationCoordinate {
                    axis: axis.tag,
                    value: value.clamp(axis.min, axis.max),
                })
            })
            .collect();
        let position = VariationPosition {
            coordinates: &coordinates,
        };
        let arguments = FontArguments::new().set_variation_design_position(position);
        let face = match coordinates.is_empty() {
            true => face,
            false => face.clone_with_arguments(&arguments).unwrap_or(face),
        };
        // Measured: CoreText sets these closer than their tables say, in font units, and takes whole units.
        let closer = match self.design {
            FontDesign::Default => 0.0,
            FontDesign::Serif => 12.0,
            FontDesign::Rounded => 92.0,
        };
        let tracking = face
            .copy_table_data(tag("trak"))
            .and_then(|table| track(table.as_bytes(), self.size))
            .zip(face.units_per_em())
            .map_or(0.0, |(units, em)| {
                (units.trunc() - closer) * self.size / em as f32
            });
        let mut faces = TypefaceFontProvider::new();
        faces.register_typeface(face.clone(), Some("face"));
        let mut fonts = FontCollection::new();
        fonts.set_asset_font_manager(Some(faces.into()));
        fonts.set_default_font_manager(system, None);
        Placed {
            fonts,
            face,
            tracking,
        }
    }

    /// The font for one letter's outline; [`SystemFont::resolve`] shapes text.
    pub fn font(&self) -> Font {
        let mut font = Font::new(self.placed().face, self.size);
        font.set_subpixel(true);
        font
    }

    /// SwiftUI's `GraphicsContext.resolve(_:)` for a `Text`: `text` laid out in lines of at most `max_width`.
    pub fn resolve(&self, text: &str, max_width: f32) -> ResolvedText {
        let Placed {
            fonts,
            face,
            tracking,
        } = self.placed();
        let tracking = tracking + self.tracking;
        let (ascent, line) = match self.design {
            FontDesign::Serif => {
                let (_, metrics) = Font::new(&face, self.size).metrics();
                let ascent = (-metrics.ascent).round();
                (ascent, ascent + metrics.descent.round())
            }
            _ => (
                (self.size * SYSTEM_SIZE_ASCENT).round(),
                system_line_height(self.size),
            ),
        };
        let mut style = TextStyle::new();
        style
            .set_font_families(&["face"])
            .set_font_style(face.font_style())
            .set_font_size(self.size)
            .set_letter_spacing(tracking)
            .set_height(line / self.size)
            .set_height_override(true);
        if self.monospaced_digit {
            style.add_font_feature("tnum", 1);
        }
        let mut whole = ParagraphStyle::new();
        // It would cut the width to whole points.
        whole.set_apply_rounding_hack(false);
        let mut builder = ParagraphBuilder::new(&whole, fonts);
        builder.push_style(&style).add_text(text);
        let mut paragraph = builder.build();
        // The width of a text is itself a sum with an error.
        paragraph.layout(max_width + 0.01);
        // Skia puts half of the tracking before a letter, SwiftUI all of it behind.
        let shift = Point::new(-tracking / 2.0, ascent - paragraph.alphabetic_baseline());
        let mut runs = Vec::new();
        paragraph.visit(|_, run| {
            let Some(run) = run else { return };
            let origin = run.origin() + shift;
            runs.push(Run {
                font: run.font().clone(),
                glyphs: run.glyphs().to_vec(),
                places: run.positions().iter().map(|at| origin + *at).collect(),
                starts: run.utf8_starts().to_vec(),
            });
        });
        ResolvedText {
            runs,
            width: paragraph.longest_line(),
            height: line * paragraph.line_number() as f32,
            baseline: ascent,
        }
    }
}

#[derive(Clone)]
struct Run {
    font: Font,
    glyphs: Vec<GlyphId>,
    places: Vec<Point>,
    starts: Vec<u32>,
}

/// SwiftUI's `GraphicsContext.ResolvedText`: text laid out for a canvas, and its size in points.
#[derive(Clone)]
pub struct ResolvedText {
    runs: Vec<Run>,
    pub width: f32,
    pub height: f32,
    /// From the top to the baseline of the first line.
    pub baseline: f32,
}

/// One letter of a [`ResolvedText`].
#[derive(Clone, Copy)]
pub struct Glyph<'a> {
    pub font: &'a Font,
    pub id: GlyphId,
    /// The left end of its baseline, from the top left corner of the text.
    pub at: Point,
    /// The byte of the text it stands for.
    pub byte: usize,
}

impl ResolvedText {
    /// Draws the text with its top left corner at `at`.
    pub fn draw(&self, canvas: &SkCanvas, at: impl Into<Point>, paint: &Paint) {
        let at = at.into();
        for run in &self.runs {
            canvas.draw_glyphs_at(&run.glyphs, run.places.as_slice(), at, &run.font, paint);
        }
    }

    /// The letters in reading order, to draw or place each on its own.
    pub fn glyphs(&self) -> impl Iterator<Item = Glyph<'_>> {
        self.runs.iter().flat_map(|run| {
            (0..run.glyphs.len()).map(|index| Glyph {
                font: &run.font,
                id: run.glyphs[index],
                at: run.places[index],
                byte: run.starts[index] as usize,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_wraps_and_is_as_tall_as_its_lines() {
        let font = SystemFont::new(15.0);
        let text = "Morning! Did the tent dry out?";
        let wide = font.resolve(text, 1000.0);
        let narrow = font.resolve(text, 120.0);
        assert_eq!(wide.height, 19.0);
        assert!(narrow.height >= 38.0 && narrow.width <= 121.0);
        // Exactly as wide as it needs: still one line.
        assert_eq!(font.resolve(text, wide.width).height, 19.0);
        let bytes: Vec<usize> = wide.glyphs().map(|glyph| glyph.byte).collect();
        assert_eq!(bytes, (0..text.len()).collect::<Vec<_>>());
        let last = narrow.glyphs().last().unwrap();
        assert!(last.at.y > 19.0 && last.byte == text.len() - 1);
    }

    #[test]
    fn lines_are_as_wide_as_core_text_makes_them() {
        if SYSTEM_FONTS.0 == "sans-serif" {
            return;
        }
        let serif = |size| SystemFont::new(size).design(FontDesign::Serif);
        for (text, font, width) in [
            (
                "The City Keeps Its Own Moons",
                serif(76.0).axis("wght", 810.0),
                1118.703,
            ),
            ("office fish floor affluent stiff", serif(15.5), 202.810),
            (
                "Nobody decided what colour the night should be. It was added up, one lamp at a time.",
                serif(22.0).italic(),
                779.468,
            ),
            (
                "it works on",
                SystemFont::new(15.0)
                    .weight(700)
                    .design(FontDesign::Rounded),
                78.354,
            ),
            (
                "38 lines in 0.04 ms",
                SystemFont::new(13.0).monospaced_digit(),
                115.21,
            ),
        ] {
            let line = font.resolve(text, f32::INFINITY);
            assert!((line.width - width).abs() < 0.1, "{text}: {}", line.width);
        }
    }
}
