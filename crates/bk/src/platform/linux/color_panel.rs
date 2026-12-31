use ctdesign::Rgba;

// Linux has no system panel: `false` opens the kit's.
pub(crate) fn present(_color: Rgba) -> bool {
    false
}

pub(crate) fn shown() -> bool {
    false
}
