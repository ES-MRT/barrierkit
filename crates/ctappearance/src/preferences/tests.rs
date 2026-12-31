use super::*;

#[test]
fn changed_keys_lists_added_removed_and_different_values_only() {
    let old: toml::Table = toml::from_str("a = 1\nb = 2\nc = 3").unwrap();
    let new: toml::Table = toml::from_str("a = 1\nb = 5\nd = 4").unwrap();
    let mut keys = changed_keys(&old, &new);
    keys.sort();
    assert_eq!(keys, ["b", "c", "d"]);
    assert!(changed_keys(&old, &old).is_empty());
}

#[test]
fn a_value_survives_its_literal() {
    let table: toml::Table = toml::from_str("v = { a = [1, 2], b = \"x\\\"y\" }").unwrap();
    let value = &table["v"];
    assert_eq!(&parse_value(&value.to_string()).unwrap(), value);
    assert!(parse_value("1\nother = 2").is_err());
}
