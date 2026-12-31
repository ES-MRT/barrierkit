//! Thumbnails as QuickLookThumbnailing makes them, the freedesktop way: a renderer per format (PDF first, written
//! from scratch), the Thumbnail Managing Standard's cache names and keys, and a `.thumbnailer` program
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

pub mod cache;
pub mod declared;
pub mod image;
pub mod page;
pub mod png;
pub mod queue;
pub mod reader;
pub mod sandbox;
pub mod thumbnailer;
