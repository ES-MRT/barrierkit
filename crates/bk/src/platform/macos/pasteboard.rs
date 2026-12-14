use std::path::{Path, PathBuf};

use freya_engine::prelude::EncodedImageFormat;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSGraphicsContext, NSImage, NSPasteboard,
    NSPasteboardItem, NSPasteboardNameDrag, NSPasteboardTypeFileURL, NSPasteboardTypeHTML,
    NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF, NSPasteboardWriting,
    NSWorkspace,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSPoint, NSRect, NSSize, NSString, NSURL};

use crate::drag::{Area, DragPayload, DragPicture, Icon};
use crate::portal::file_uri;

fn board(name: Option<&str>) -> Retained<NSPasteboard> {
    match name {
        Some(name) => NSPasteboard::pasteboardWithName(&NSString::from_str(name)),
        None => NSPasteboard::generalPasteboard(),
    }
}

fn item_with(
    entries: &[(&NSString, &str)],
    data: &[(&NSString, &[u8])],
) -> Retained<NSPasteboardItem> {
    let item = NSPasteboardItem::new();
    for (kind, text) in entries {
        item.setString_forType(&NSString::from_str(text), kind);
    }
    for (kind, bytes) in data {
        item.setData_forType(&NSData::with_bytes(bytes), kind);
    }
    item
}

fn tiff_of(png: &[u8]) -> Option<Retained<NSData>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png))?.TIFFRepresentation()
}

pub(crate) fn items(payload: &DragPayload) -> Vec<Retained<NSPasteboardItem>> {
    // SAFETY: these are AppKit's own constant strings, valid for the life of the process.
    let (string, html, file, png, tiff) = unsafe {
        (
            NSPasteboardTypeString,
            NSPasteboardTypeHTML,
            NSPasteboardTypeFileURL,
            NSPasteboardTypePNG,
            NSPasteboardTypeTIFF,
        )
    };
    match payload {
        DragPayload::Text(text) => vec![item_with(&[(string, text)], &[])],
        DragPayload::Html { text, html: markup } => {
            vec![item_with(&[(string, text), (html, markup)], &[])]
        }
        DragPayload::Image(bytes) => {
            let item = item_with(&[], &[(png, bytes)]);
            if let Some(tiff_bytes) = tiff_of(bytes) {
                item.setData_forType(&tiff_bytes, tiff);
            }
            vec![item]
        }
        DragPayload::Files(paths) => paths
            .iter()
            .map(|path| {
                item_with(
                    &[(file, &file_uri(path)), (string, &path.to_string_lossy())],
                    &[],
                )
            })
            .collect(),
    }
}

pub(crate) fn write(name: Option<&str>, payload: &DragPayload) -> bool {
    let writers: Vec<_> = items(payload)
        .into_iter()
        .map(ProtocolObject::<dyn NSPasteboardWriting>::from_retained)
        .collect();
    let board = board(name);
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&writers))
}

pub(crate) const DRAG_IMAGE: f64 = 32.0;

fn drag_image(payload: &DragPayload, index: usize) -> Option<Retained<NSImage>> {
    match payload {
        DragPayload::Image(bytes) => {
            NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
        }
        DragPayload::Files(paths) => paths.get(index).map(|path| {
            NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&path.to_string_lossy()))
        }),
        DragPayload::Text(_) | DragPayload::Html { .. } => {
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str("doc.text"),
                None,
            )
        }
    }
}

// The icon AppKit shows for `path`, the one Finder draws, `side` points square at `scale` pixels a point.
fn icon_pixels(path: &Path, side: f32, scale: f64) -> Option<Icon> {
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path.to_str()?));
    let pixels = (f64::from(side) * scale).ceil().max(1.0) as usize;
    let mut rgba = vec![0u8; pixels * pixels * 4];
    // SAFETY: the name is CoreGraphics' own constant.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // SAFETY: `rgba` holds `pixels` × `pixels` premultiplied RGBA pixels and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            pixels,
            pixels,
            8,
            pixels * 4,
            Some(&srgb),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGContext::scale_ctm(Some(&context), scale, scale);
    let previous = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(
        &NSGraphicsContext::graphicsContextWithCGContext_flipped(&context, false),
    ));
    let square = NSSize::new(f64::from(side), f64::from(side));
    image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), square));
    NSGraphicsContext::setCurrentContext(previous.as_deref());
    drop(context);
    Some((pixels as i32, rgba))
}

/// Finder's picture of a drag of `paths`, the tiles of `picture` in order, and its bounds from the
/// pointer.
pub(crate) fn drag_picture(
    paths: &[PathBuf],
    picture: &DragPicture,
    scale: f64,
) -> Option<(Retained<NSImage>, Area)> {
    let icons: Vec<Option<Icon>> = paths
        .iter()
        .zip(&picture.tiles)
        .map(|(path, tile)| icon_pixels(path, tile.icon.2, scale))
        .collect();
    let (mut raster, bounds) = picture.raster(&icons, scale as f32)?;
    let png = raster
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png))?;
    image.setSize(NSSize::new(f64::from(bounds.2), f64::from(bounds.3)));
    Some((image, bounds))
}

pub(crate) fn drag_board(
    payload: &DragPayload,
) -> (Retained<NSPasteboard>, Option<Retained<NSImage>>) {
    // SAFETY: an AppKit constant string, valid for the life of the process.
    let name = unsafe { NSPasteboardNameDrag }.to_string();
    match payload {
        // The synchronous drag fails in CoreDrag (-1850) with one pasteboard item a file; the legacy list
        // of paths drags them all, and AppKit hands readers one file URL item each.
        DragPayload::Files(paths) if paths.len() > 1 => {
            let board = board(Some(&name));
            let names: Vec<Retained<NSString>> = paths
                .iter()
                .map(|path| NSString::from_str(&path.to_string_lossy()))
                .collect();
            // SAFETY: an AppKit constant string, valid for the life of the process; the board has no
            // owner, and its property list is an array of strings, as the type asks.
            #[allow(deprecated)]
            unsafe {
                let filenames = objc2_app_kit::NSFilenamesPboardType;
                board.declareTypes_owner(&NSArray::from_slice(&[filenames]), None);
                board.setPropertyList_forType(&NSArray::from_retained_slice(&names), filenames);
            }
        }
        _ => {
            write(Some(&name), payload);
        }
    }
    (board(Some(&name)), drag_image(payload, 0))
}

fn png_of_tiff(tiff: &NSData) -> Option<Vec<u8>> {
    let representation = NSBitmapImageRep::imageRepWithData(tiff)?;
    // SAFETY: an empty dictionary is a valid set of properties for PNG.
    let png = unsafe {
        representation
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}

// Finder may hand a file-reference URL (`file:///.file/id=…`), which only NSURL resolves to a path.
pub(crate) fn files(board: &NSPasteboard) -> Vec<PathBuf> {
    // SAFETY: an AppKit constant string, valid for the life of the process.
    let file = unsafe { NSPasteboardTypeFileURL };
    board
        .pasteboardItems()
        .iter()
        .flatten()
        .filter_map(|item| {
            let text = item.stringForType(file)?;
            let url = NSURL::URLWithString(&text)?;
            Some(PathBuf::from(url.filePathURL()?.path()?.to_string()))
        })
        .collect()
}

pub(crate) fn read(name: Option<&str>) -> Option<DragPayload> {
    // SAFETY: these are AppKit's own constant strings, valid for the life of the process.
    let (string, html, png, tiff) = unsafe {
        (
            NSPasteboardTypeString,
            NSPasteboardTypeHTML,
            NSPasteboardTypePNG,
            NSPasteboardTypeTIFF,
        )
    };
    let board = board(name);
    let files = files(&board);
    if !files.is_empty() {
        return Some(DragPayload::Files(files));
    }
    let first = board.pasteboardItems()?.firstObject()?;
    if let Some(bytes) = first.dataForType(png) {
        return Some(DragPayload::Image(bytes.to_vec()));
    }
    if let Some(bytes) = first.dataForType(tiff).and_then(|data| png_of_tiff(&data)) {
        return Some(DragPayload::Image(bytes));
    }
    let text = first.stringForType(string).map(|text| text.to_string());
    match (text, first.stringForType(html)) {
        (text, Some(markup)) => Some(DragPayload::Html {
            text: text.unwrap_or_default(),
            html: markup.to_string(),
        }),
        (Some(text), None) => Some(DragPayload::Text(text)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_reference_url_resolves_to_its_path() {
        let path = std::env::current_exe().unwrap().canonicalize().unwrap();
        let reference = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
            .fileReferenceURL()
            .unwrap()
            .absoluteString()
            .unwrap();
        assert!(reference.to_string().contains("/.file/id="));
        let board = NSPasteboard::pasteboardWithUniqueName();
        board.clearContents();
        // SAFETY: an AppKit constant string, valid for the life of the process.
        board.setString_forType(&reference, unsafe { NSPasteboardTypeFileURL });
        assert_eq!(files(&board), vec![path]);
    }
}
