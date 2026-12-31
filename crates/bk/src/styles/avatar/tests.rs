use super::index_of;

#[test]
fn a_name_keeps_its_color() {
    assert_eq!(index_of("", 12), 5381 % 12);
    assert_eq!(index_of("A", 12), ((5381 * 33) ^ 65) % 12);
}
