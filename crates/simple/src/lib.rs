//! Simple: optional tools a BarrierKit app opts into, each behind its own Cargo feature
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

#[cfg(feature = "disks")]
pub mod disks;
#[cfg(feature = "thumbnailing")]
pub mod exif;
#[cfg(feature = "launch")]
pub mod launch;
#[cfg(feature = "metadata")]
pub mod metadata;
#[cfg(feature = "mime")]
pub mod mime;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "recents")]
pub mod recents;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "text")]
pub mod text;
#[cfg(feature = "thumbnailing")]
pub mod thumbnailing;
