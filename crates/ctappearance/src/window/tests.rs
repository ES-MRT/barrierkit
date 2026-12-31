use super::*;

#[test]
fn a_wrong_value_leaves_the_other_keys_as_the_file_has_them() {
    let text = "double_click_titlebar = 3\ngreen_button = \"zoom\"";
    let read: WindowBehavior = toml::from_str(text).unwrap();
    let expected = WindowBehavior {
        green_button: GreenButtonAction::Zoom,
        ..WindowBehavior::default()
    };
    assert_eq!(read, expected);
}
