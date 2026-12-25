//! Simple: optional tools a BarrierKit app opts into, each behind its own Cargo feature
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

#[cfg(feature = "thumbnailing")]
pub mod exif;
#[cfg(feature = "metadata")]
pub mod metadata;
#[cfg(feature = "mime")]
pub mod mime;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "text")]
pub mod text;
#[cfg(feature = "thumbnailing")]
pub mod thumbnailing;
