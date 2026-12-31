//! A PDF reader written from scratch for hostile input: its structure, page tree and text, and with the
//! `thumbnailing` feature its pages rendered on Skia as PDFKit's `PDFPage.thumbnail(of:for:)` draws them
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

#[cfg(feature = "thumbnailing")]
mod ccitt;
mod cmap;
#[cfg(feature = "thumbnailing")]
mod color;
mod content;
mod crypt;
mod encoding;
mod file;
mod filter;
#[cfg(feature = "thumbnailing")]
pub(crate) mod font;
#[cfg(feature = "thumbnailing")]
mod fontfile;
#[cfg(feature = "thumbnailing")]
mod function;
#[cfg(feature = "thumbnailing")]
mod image;
#[cfg(feature = "thumbnailing")]
mod layout;
mod lexer;
pub(crate) mod limits;
#[cfg(feature = "thumbnailing")]
mod metrics;
mod object;
mod outline;
#[cfg(feature = "thumbnailing")]
mod render;
#[cfg(all(test, feature = "thumbnailing"))]
mod tests;
mod text;
#[cfg(feature = "thumbnailing")]
mod tiles;

use std::collections::HashSet;
use std::fmt;

use crate::pdf::file::File;
#[cfg(feature = "thumbnailing")]
pub use crate::pdf::layout::{Rect, TextLayout};
#[cfg(feature = "thumbnailing")]
use crate::pdf::limits::MAX_SIDE;
use crate::pdf::limits::{MAX_NESTING, MAX_PAGES};
use crate::pdf::object::{Dict, Object};
pub use crate::pdf::outline::Outline;
#[cfg(feature = "thumbnailing")]
pub use crate::pdf::tiles::{
    CancelToken, MAX_ZOOM_LEVEL, MIN_ZOOM_LEVEL, TILE_SIDE, Tile, TileCache, TileKey, level_scale,
    tile_count, zoom_level,
};

#[derive(Debug)]
pub enum Error {
    NotPdf,
    Encrypted,
    Damaged,
    Limit(&'static str),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPdf => f.write_str("not a PDF"),
            Self::Encrypted => f.write_str("the PDF needs a password"),
            Self::Damaged => f.write_str("the file is damaged"),
            Self::Limit(limit) => write!(f, "the file passes the {limit} limit"),
            Self::Cancelled => f.write_str("the rendering was cancelled"),
        }
    }
}

impl std::error::Error for Error {}

/// A PDF opened from its bytes, as PDFKit's `PDFDocument(data:)`.
pub struct Document<'a> {
    file: File<'a>,
    pages: Vec<PageNode>,
}

#[derive(Clone)]
struct PageNode {
    number: u32,
    dict: Dict,
    resources: Object,
    #[cfg(feature = "thumbnailing")]
    media: [f32; 4],
    #[cfg(feature = "thumbnailing")]
    crop: Option<[f32; 4]>,
    #[cfg(feature = "thumbnailing")]
    rotate: i64,
}

/// A page of a [`Document`], as PDFKit's `PDFPage`.
#[cfg(feature = "thumbnailing")]
pub struct Page<'a> {
    document: &'a Document<'a>,
    node: &'a PageNode,
}

// `%PDF-` within the first KiB, where viewers accept it.
fn header(bytes: &[u8]) -> Option<usize> {
    lexer::find(&bytes[..bytes.len().min(1024)], b"%PDF-")
}

impl<'a> Document<'a> {
    /// Reads the document's structure and page tree; fails on a file that is no PDF, needs a password or has no
    /// readable catalog. An encrypted file whose user password is empty opens, as in Preview.
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::with_password(bytes, "")
    }

    /// `new` for a file that needs a password, its user's or its owner's, as PDFKit's `PDFDocument.unlock(withPassword:)`.
    pub fn with_password(bytes: &'a [u8], password: &str) -> Result<Self, Error> {
        let file = File::open(bytes, password)?;
        let mut pages = Vec::new();
        let catalog = file.catalog().ok_or(Error::Damaged)?;
        let root = catalog
            .dict()
            .and_then(|catalog| file.get(catalog, b"Pages"))
            .ok_or(Error::Damaged)?;
        let inherited = PageNode {
            number: 0,
            dict: Dict::new(),
            resources: Object::Null,
            #[cfg(feature = "thumbnailing")]
            media: [0.0, 0.0, 612.0, 792.0],
            #[cfg(feature = "thumbnailing")]
            crop: None,
            #[cfg(feature = "thumbnailing")]
            rotate: 0,
        };
        let number = catalog
            .dict()
            .and_then(|catalog| catalog.get(&b"Pages"[..]))
            .map_or(0, reference);
        collect_pages(
            &file,
            &root,
            number,
            &inherited,
            &mut HashSet::new(),
            0,
            &mut pages,
        )?;
        Ok(Self { file, pages })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The text of every page in order, a newline between lines and pages, cut at `max_bytes` of UTF-8.
    pub fn text(&self, max_bytes: usize) -> String {
        text::extract(&self.file, &self.pages, max_bytes)
    }

    /// The text of `key` in the Info dictionary (`Title`, `Author`, `CreationDate`…), as PDFKit's
    /// `PDFDocument.documentAttributes`; None when it is missing or empty.
    pub fn info(&self, key: &str) -> Option<String> {
        let info = self.file.get(&self.file.trailer, b"Info")?;
        let value = self.file.get(info.dict()?, key.as_bytes())?;
        let text = outline::text_string(value.string()?);
        (!text.trim().is_empty()).then(|| text.trim().to_owned())
    }

    /// The page at `index`, from 0; None past the last page.
    #[cfg(feature = "thumbnailing")]
    pub fn page(&self, index: usize) -> Option<Page<'_>> {
        Some(Page {
            document: self,
            node: self.pages.get(index)?,
        })
    }
}

#[cfg(feature = "thumbnailing")]
impl Page<'_> {
    /// A PNG of the page on white paper, its longer side `size` pixels (at most 4096), its crop box and rotation
    /// applied.
    pub fn thumbnail(&self, size: u32) -> Result<Vec<u8>, Error> {
        render::thumbnail(&self.document.file, self.node, size.clamp(1, MAX_SIDE))
    }

    /// The page's text and the bounds of each character, as PDFKit's `PDFPage.string` and `characterBounds(at:)`.
    pub fn text_layout(&self) -> Result<TextLayout, Error> {
        render::text_layout(&self.document.file, self.node)
    }

    /// The page's width and height in points, after its crop box and rotation.
    pub fn size(&self) -> (f32, f32) {
        render::page_size(self.node)
    }

    /// The page drawn once, under the renderer's limits, to cut into tiles at any zoom level; `cancel` stops it.
    pub fn record(&self, cancel: CancelToken) -> Result<RecordedPage, Error> {
        Ok(RecordedPage {
            picture: render::record(&self.document.file, self.node, cancel)?,
            size: self.size(),
        })
    }
}

/// A page drawn once by [`Page::record`].
#[cfg(feature = "thumbnailing")]
pub struct RecordedPage {
    picture: skia_safe::Picture,
    size: (f32, f32),
}

#[cfg(feature = "thumbnailing")]
impl RecordedPage {
    /// The tile `column`, `row` at zoom `level`; None past the page's edge.
    pub fn tile(&self, level: i32, column: u32, row: u32) -> Option<Tile> {
        render::tile(&self.picture, self.size, level_scale(level), column, row)
    }
}

fn reference(object: &Object) -> u32 {
    match object {
        Object::Ref(number, _) => *number,
        _ => 0,
    }
}

fn collect_pages(
    file: &File,
    node: &Object,
    number: u32,
    inherited: &PageNode,
    seen: &mut HashSet<u32>,
    depth: usize,
    pages: &mut Vec<PageNode>,
) -> Result<(), Error> {
    let Some(dict) = node.dict() else {
        return Ok(());
    };
    file.in_time()?;
    // By object number: a stream too big for the cache comes back at a new address each time it resolves.
    if depth > MAX_NESTING || (number != 0 && !seen.insert(number)) {
        return Ok(());
    }
    if pages.len() >= MAX_PAGES {
        return Err(Error::Limit("page count"));
    }
    #[cfg(feature = "thumbnailing")]
    let rect = |key: &[u8]| {
        let values: Vec<f32> = file
            .get(dict, key)?
            .array()?
            .iter()
            .filter_map(|value| file.resolve(value).float())
            .collect();
        let [x0, y0, x1, y1] = values[..] else {
            return None;
        };
        ((x1 - x0).is_finite() && (y1 - y0).is_finite())
            .then(|| [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
    };
    let here = PageNode {
        number,
        dict: dict.clone(),
        resources: file
            .get(dict, b"Resources")
            .unwrap_or_else(|| inherited.resources.clone()),
        #[cfg(feature = "thumbnailing")]
        media: rect(b"MediaBox").unwrap_or(inherited.media),
        #[cfg(feature = "thumbnailing")]
        crop: rect(b"CropBox").or(inherited.crop),
        #[cfg(feature = "thumbnailing")]
        rotate: file
            .get(dict, b"Rotate")
            .and_then(|rotate| rotate.int())
            .unwrap_or(inherited.rotate),
    };
    match file.get(dict, b"Kids").as_ref().and_then(Object::array) {
        Some(kids) => {
            for kid in kids {
                collect_pages(
                    file,
                    &file.resolve(kid),
                    reference(kid),
                    &here,
                    seen,
                    depth + 1,
                    pages,
                )?;
            }
        }
        None if file
            .get(dict, b"Type")
            .is_none_or(|kind| kind.is_name(b"Page")) =>
        {
            pages.push(here)
        }
        None => {}
    }
    Ok(())
}
