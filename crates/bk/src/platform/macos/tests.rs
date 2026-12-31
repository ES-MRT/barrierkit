use crate::menu::format_shortcut;

#[test]
fn kit_menus_draw_control_as_command_in_mac_order() {
    assert_eq!(format_shortcut("Ctrl+D"), "⌘D");
    assert_eq!(format_shortcut("Ctrl+Shift+Super+Alt+D"), "⌃⌥⇧⌘D");
}
