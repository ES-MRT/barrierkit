use super::*;

#[test]
fn a_value_is_accepted_only_with_its_kinds_type_and_inside_its_range_or_choices() {
    assert!(ValueKind::Number(0.0, 1.0).accepts(&toml::Value::Integer(1)));
    assert!(!ValueKind::Number(0.0, 1.0).accepts(&toml::Value::Float(1.5)));
    assert!(!ValueKind::Integer(0, 23).accepts(&toml::Value::Float(3.0)));
    assert!(ValueKind::Choice(&["light", "dark"]).accepts(&"dark".into()));
    assert!(!ValueKind::Choice(&["light", "dark"]).accepts(&"dim".into()));
    assert!(ValueKind::Color.accepts(&toml::Value::Array(vec![0.into(), 0.5.into(), 1.into()])));
    assert!(!ValueKind::Color.accepts(&toml::Value::Array(vec![0.into(), 2.into(), 1.into()])));
    assert!(!ValueKind::Switch.accepts(&"true".into()));
}
