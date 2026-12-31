use std::time::Duration;

// The input is hostile: every size, count, depth and time a file can choose is bounded here.
pub(crate) const MAX_FILE: usize = 512 << 20;
pub(crate) const MAX_OBJECTS: usize = 8 << 20;
pub(crate) const MAX_NESTING: usize = 64;
pub(crate) const MAX_RESOLVE: usize = 32;
pub(crate) const MAX_DECODED: usize = 256 << 20;
pub(crate) const MAX_DECODED_PER_FILE: usize = 512 << 20;
#[cfg(feature = "thumbnailing")]
pub(crate) const MAX_IMAGE_PIXELS: u64 = 1 << 26;
pub(crate) const MAX_PAGES: usize = 1 << 20;
pub(crate) const MAX_FORM_DEPTH: usize = 12;
pub(crate) const MAX_OPERATORS: u64 = 8 << 20;
/// Of each piece of work: opening the file, one page, the text of all its pages.
pub(crate) const MAX_TIME: Duration = Duration::from_secs(20);
pub(crate) const MAX_FILTERS: usize = 16;
#[cfg(feature = "thumbnailing")]
pub(crate) const MAX_SIDE: u32 = 4096;
#[cfg(feature = "thumbnailing")]
pub(crate) const MAX_FUNCTION_SAMPLES: usize = 1 << 20;
#[cfg(feature = "thumbnailing")]
pub(crate) const MAX_FUNCTION_NODES: usize = 4096;
