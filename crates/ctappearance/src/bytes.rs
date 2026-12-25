/// `bytes` as Finder writes a size: decimal units, KB whole, MB with one decimal, GB and up with two.
pub fn byte_count(bytes: u64) -> String {
    const UNITS: [(&str, u64, usize); 4] = [
        ("TB", 1_000_000_000_000, 2),
        ("GB", 1_000_000_000, 2),
        ("MB", 1_000_000, 1),
        ("KB", 1_000, 0),
    ];
    match UNITS.iter().find(|(_, size, _)| bytes >= *size) {
        Some((unit, size, decimals)) => {
            format!("{:.*} {unit}", *decimals, bytes as f64 / *size as f64)
        }
        None => format!("{bytes} bytes"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_unit_has_finders_decimals() {
        let written = [999, 1_000, 1_250_000, 1_250_000_000, 2_000_000_000_000].map(byte_count);
        assert_eq!(
            written,
            ["999 bytes", "1 KB", "1.2 MB", "1.25 GB", "2.00 TB"]
        );
    }
}
