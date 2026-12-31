use super::*;

#[cfg(feature = "thumbnailing")]
#[test]
fn a_cmap_splits_mixed_length_codes_and_maps_cids() {
    let cmap = CMap::parse(
        b"1 begincodespacerange <00> <80> <8140> <9FFC> endcodespacerange \
          1 begincidrange <8140> <8142> 633 endcidrange 1 begincidchar <41> 34 endcidchar",
    );
    assert_eq!(cmap.code_length(b"A"), 1);
    assert_eq!(cmap.code_length(&[0x81, 0x41]), 2);
    assert_eq!(cmap.cid(0x8141), 634);
    assert_eq!(cmap.cid(0x41), 34);
    let huge = CMap::parse(b"1 begincidrange <0000> <FFFF> 4294967295 endcidrange");
    assert_eq!(huge.cid(5), u32::MAX);
}

#[test]
fn a_code_space_with_unequal_bounds_is_dropped() {
    let cmap = CMap::parse(b"begincodespacerange <0000> <FF> endcodespacerange");
    assert_eq!(cmap.code_length(&[0, 0]), 2);
}

#[test]
fn a_to_unicode_cmap_maps_chars_and_ranges() {
    let cmap = CMap::parse(b"beginbfchar <01> <0041> endbfchar beginbfrange <02> <03> <0061> <04> <05> [<0078> <0079>] endbfrange");
    assert_eq!(cmap.unicode[&1], "A");
    assert_eq!(cmap.unicode[&3], "b");
    assert_eq!(cmap.unicode[&5], "y");
}

#[test]
fn to_unicode_targets_keep_ligatures_and_surrogate_pairs() {
    let cmap = CMap::parse(
        b"beginbfchar <01> <00660069> <02> <D835DC00> endbfchar beginbfrange <03> <04> <D835DC00> endbfrange",
    );
    assert_eq!(cmap.unicode[&1], "fi");
    assert_eq!(cmap.unicode[&2], "\u{1D400}");
    assert_eq!(cmap.unicode[&4], "\u{1D401}");
}

#[test]
fn a_cmap_stops_at_its_entry_limit() {
    let space = "begincodespacerange <00> <FF> endcodespacerange ";
    let cmap = CMap::parse(space.repeat(MAX_CMAP_ENTRIES + 10).as_bytes());
    assert_eq!(cmap.spaces.len(), MAX_CMAP_ENTRIES);
}

#[test]
fn a_target_past_the_limit_is_not_copied_to_each_code_of_its_range() {
    let range = |target: &str| format!("beginbfrange <0000> <FFFF> <{target}> endbfrange");
    let longest = CMap::parse(range(&"0041".repeat(MAX_TARGET / 2)).as_bytes());
    assert_eq!(longest.unicode.len(), 65_536);
    let hostile = CMap::parse(range(&"0041".repeat(MAX_TARGET / 2 + 1)).as_bytes());
    assert!(hostile.unicode.is_empty());
}
