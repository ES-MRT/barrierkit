use super::*;

#[test]
fn enter_on_an_empty_field_submits_an_empty_secret_once() {
    let mut field = PasswordField::default();
    let enter = Key::Named(NamedKey::Enter);
    let secret = field.handle_key(&enter, Modifiers::empty());
    assert_eq!(secret.as_deref().map(String::as_str), Some(""));
    assert_eq!(field.handle_key(&enter, Modifiers::empty()), None);
}
