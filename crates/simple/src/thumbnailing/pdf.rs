//! PDF previews rendered from scratch on Skia: a page as PDFKit's `PDFPage.thumbnail(of:for:)` draws it
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

mod ccitt;
mod color;
mod content;
mod encoding;
mod file;
mod filter;
mod font;
mod fontfile;
mod function;
mod image;
mod lexer;
mod limits;
mod metrics;
mod object;
mod render;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use crate::thumbnailing::Error;
use crate::thumbnailing::pdf::file::File;
use crate::thumbnailing::pdf::limits::{MAX_NESTING, MAX_PAGES, MAX_SIDE};
use crate::thumbnailing::pdf::object::{Dict, Object};

/// A PDF opened from its bytes, as PDFKit's `PDFDocument(data:)`.
pub struct Document {
    file: File,
    pages: Vec<PageNode>,
}

#[derive(Clone)]
struct PageNode {
    dict: Dict,
    resources: Object,
    media: [f32; 4],
    crop: Option<[f32; 4]>,
    rotate: i64,
}

/// A page of a [`Document`], as PDFKit's `PDFPage`.
pub struct Page<'a> {
    document: &'a Document,
    node: &'a PageNode,
}

/// Whether `bytes` are a PDF: `%PDF-` within their first KiB, where viewers accept it.
pub fn is_pdf(bytes: &[u8]) -> bool {
    header(bytes).is_some()
}

fn header(bytes: &[u8]) -> Option<usize> {
    lexer::find(&bytes[..bytes.len().min(1024)], b"%PDF-")
}

impl Document {
    /// Reads the document's structure and page tree; fails on a file that is no PDF, is encrypted or has no
    /// readable catalog.
    pub fn new(bytes: &[u8]) -> Result<Self, Error> {
        let file = File::open(bytes)?;
        let mut pages = Vec::new();
        let catalog = file.catalog().ok_or(Error::Damaged)?;
        let root = catalog
            .dict()
            .and_then(|catalog| file.get(catalog, b"Pages"))
            .ok_or(Error::Damaged)?;
        let inherited = PageNode {
            dict: Dict::new(),
            resources: Object::Null,
            media: [0.0, 0.0, 612.0, 792.0],
            crop: None,
            rotate: 0,
        };
        collect_pages(&file, &root, &inherited, &mut HashSet::new(), 0, &mut pages)?;
        Ok(Self { file, pages })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The page at `index`, from 0; None past the last page.
    pub fn page(&self, index: usize) -> Option<Page<'_>> {
        Some(Page {
            document: self,
            node: self.pages.get(index)?,
        })
    }
}

impl Page<'_> {
    /// A PNG of the page on white paper, its longer side `size` pixels (at most 4096), its crop box and rotation
    /// applied.
    pub fn thumbnail(&self, size: u32) -> Result<Vec<u8>, Error> {
        render::thumbnail(&self.document.file, self.node, size.clamp(1, MAX_SIDE))
    }
}

fn collect_pages(
    file: &File,
    node: &Object,
    inherited: &PageNode,
    seen: &mut HashSet<*const Dict>,
    depth: usize,
    pages: &mut Vec<PageNode>,
) -> Result<(), Error> {
    let Some(dict) = node.dict() else {
        return Ok(());
    };
    if depth > MAX_NESTING || !seen.insert(dict as *const Dict) {
        return Ok(());
    }
    if pages.len() >= MAX_PAGES {
        return Err(Error::Limit("page count"));
    }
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
        Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
    };
    let here = PageNode {
        dict: dict.clone(),
        resources: file
            .get(dict, b"Resources")
            .unwrap_or_else(|| inherited.resources.clone()),
        media: rect(b"MediaBox").unwrap_or(inherited.media),
        crop: rect(b"CropBox").or(inherited.crop),
        rotate: file
            .get(dict, b"Rotate")
            .and_then(|rotate| rotate.int())
            .unwrap_or(inherited.rotate),
    };
    match file.get(dict, b"Kids").as_ref().and_then(Object::array) {
        Some(kids) => {
            for kid in kids {
                collect_pages(file, &file.resolve(kid), &here, seen, depth + 1, pages)?;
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
