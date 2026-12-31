use super::*;
use crate::symbol::Symbol;

#[test]
fn every_name_has_a_glyph_of_its_own_that_skia_reads() {
    for (name, is_solid, path) in GLYPHS {
        let symbol = Symbol::Named(name);
        assert_eq!(symbol.glyph(), symbol);
        assert_eq!((symbol.path(), symbol.is_solid()), (*path, *is_solid));
        assert_eq!(Symbol::from_name(symbol.name()), Some(symbol));
        assert!(
            skia_safe::utils::parse_path::from_svg(path).is_some(),
            "{name}"
        );
    }
    assert_eq!(glyph("no.such.symbol"), None);
}
