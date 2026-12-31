use super::*;

/// The kit's own tests give the same answer whatever the settings of who runs them.
pub(super) fn settings() -> (AppearanceConfig, Option<Rgba>) {
    (AppearanceConfig::default(), None)
}
