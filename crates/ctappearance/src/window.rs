use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GreenButtonAction {
    #[default]
    #[serde(alias = "fullscreen")]
    Focus,
    Zoom,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DoubleClickAction {
    Fill,
    Minimize,
    #[default]
    Zoom,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct WindowBehavior {
    #[serde(deserialize_with = "crate::config::lenient")]
    pub double_click_titlebar: DoubleClickAction,
    #[serde(deserialize_with = "crate::config::lenient")]
    pub green_button: GreenButtonAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarAction {
    Focus,
    Maximize,
    Minimize,
    None,
}

pub fn read_window_behavior() -> WindowBehavior {
    crate::load_domain("window")
}

pub fn green_action(action: GreenButtonAction, fixed_width: bool) -> TitlebarAction {
    match action {
        GreenButtonAction::Focus if fixed_width => TitlebarAction::Maximize,
        GreenButtonAction::Focus => TitlebarAction::Focus,
        GreenButtonAction::Zoom => TitlebarAction::Maximize,
        GreenButtonAction::None => TitlebarAction::None,
    }
}

pub fn double_click_action(action: DoubleClickAction, zoomable: bool) -> TitlebarAction {
    match action {
        DoubleClickAction::Fill | DoubleClickAction::Zoom if zoomable => TitlebarAction::Maximize,
        DoubleClickAction::Fill | DoubleClickAction::Zoom => TitlebarAction::None,
        DoubleClickAction::Minimize => TitlebarAction::Minimize,
        DoubleClickAction::None => TitlebarAction::None,
    }
}

#[cfg(test)]
mod tests {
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
}
