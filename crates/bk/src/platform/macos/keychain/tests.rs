use super::*;

#[test]
fn attributes_survive_the_service_string_with_escapes_inside_them() {
    let attributes = HashMap::from([("app", "a=b&c"), ("note", "50%3D%26%25")]);
    let found = attributes_of(&service(&attributes)).unwrap();
    assert_eq!(found["app"], "a=b&c");
    assert_eq!(found["note"], "50%3D%26%25");
    assert!(holds(&attributes, &found));
}
