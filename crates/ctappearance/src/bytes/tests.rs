use super::*;

#[test]
fn each_unit_has_finders_decimals() {
    let written = [999, 1_000, 1_250_000, 1_250_000_000, 2_000_000_000_000].map(byte_count);
    assert_eq!(
        written,
        ["999 bytes", "1 KB", "1.2 MB", "1.25 GB", "2.00 TB"]
    );
}
