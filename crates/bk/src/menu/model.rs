use super::*;
use crate::i18n::text;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    None,
    Checkbox(bool),
    Radio(bool),
    Mixed,
    Minimized,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuIcon {
    Svg(Arc<str>),
    Swatch(Rgba),
    System(Symbol),
    Image(Bytes),
}

impl MenuIcon {
    pub fn svg(s: impl Into<Arc<str>>) -> Self {
        Self::Svg(s.into())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    Action {
        id: String,
        label: Cow<'static, str>,
        shortcut: Option<Cow<'static, str>>,
        enabled: bool,
        check: CheckState,
        icon: Option<MenuIcon>,
        badge: Option<Cow<'static, str>>,
        alternate: bool,
    },
    Submenu {
        id: Option<String>,
        label: Cow<'static, str>,
        enabled: bool,
        items: Vec<MenuItem>,
        icon: Option<MenuIcon>,
    },
    /// A section title; with an icon or a detail line it is the summary row that heads a share menu.
    Header {
        label: Cow<'static, str>,
        icon: Option<MenuIcon>,
        detail: Option<Cow<'static, str>>,
    },
    Separator,
    Palette {
        items: Vec<MenuItem>,
    },
    /// The search field atop AppKit's Help menu; its text is `MenuDelegate::query`.
    Search {
        placeholder: Cow<'static, str>,
    },
}

impl MenuItem {
    pub fn action(id: impl Into<String>, label: impl Into<Cow<'static, str>>) -> Self {
        Self::Action {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            enabled: true,
            check: CheckState::None,
            icon: None,
            badge: None,
            alternate: false,
        }
    }

    pub fn palette(items: Vec<MenuItem>) -> Self {
        Self::Palette { items }
    }

    pub fn with_badge(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        if let MenuItem::Action { badge, .. } = &mut self {
            *badge = Some(text.into());
        }
        self
    }

    pub fn placeholder(label: impl Into<Cow<'static, str>>) -> Self {
        Self::action("", label).with_enabled(false)
    }

    pub fn search(placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self::Search {
            placeholder: placeholder.into(),
        }
    }

    pub fn header(label: impl Into<Cow<'static, str>>) -> Self {
        Self::Header {
            label: label.into(),
            icon: None,
            detail: None,
        }
    }

    pub fn submenu(label: impl Into<Cow<'static, str>>, items: Vec<MenuItem>) -> Self {
        Self::Submenu {
            id: None,
            label: label.into(),
            enabled: true,
            items,
            icon: None,
        }
    }

    pub fn with_id(mut self, value: impl Into<String>) -> Self {
        if let Self::Submenu { id, .. } = &mut self {
            *id = Some(value.into());
        }
        self
    }

    pub fn with_shortcut(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        if let Self::Action { shortcut, .. } = &mut self {
            *shortcut = Some(text.into());
        }
        self
    }

    pub fn with_enabled(mut self, value: bool) -> Self {
        if let Self::Action { enabled, .. } | Self::Submenu { enabled, .. } = &mut self {
            *enabled = value;
        }
        self
    }

    /// `NSMenuItem.isAlternate`: the item takes the row of the one above it while Option is held and is hidden otherwise,
    /// in the macOS menu bar and in the kit's own menus.
    pub fn with_alternate(mut self, value: bool) -> Self {
        if let Self::Action { alternate, .. } = &mut self {
            *alternate = value;
        }
        self
    }

    pub fn with_check(mut self, state: CheckState) -> Self {
        if let Self::Action { check, .. } = &mut self {
            *check = state;
        }
        self
    }

    pub fn with_icon(mut self, value: impl Into<Option<MenuIcon>>) -> Self {
        if let Self::Action { icon, .. } | Self::Submenu { icon, .. } | Self::Header { icon, .. } =
            &mut self
        {
            *icon = value.into();
        }
        self
    }

    /// A header's second line, as a share menu's «kind · size» under the item's name.
    pub fn with_detail(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        if let Self::Header { detail, .. } = &mut self {
            *detail = Some(text.into());
        }
        self
    }

    pub(super) fn enabled(&self) -> bool {
        match self {
            MenuItem::Action { enabled, .. } => *enabled,
            MenuItem::Submenu { enabled, .. } => *enabled,
            MenuItem::Palette { items } => items.iter().any(MenuItem::enabled),
            MenuItem::Header { .. } | MenuItem::Separator | MenuItem::Search { .. } => false,
        }
    }

    pub(super) fn selectable(&self) -> bool {
        matches!(
            self,
            MenuItem::Action { .. } | MenuItem::Submenu { .. } | MenuItem::Palette { .. }
        ) && self.enabled()
    }

    // The rows a person counts in a menu: each cell of a palette is one, a title and a line are none.
    pub(super) fn commands(&self) -> usize {
        match self {
            MenuItem::Action { .. } | MenuItem::Submenu { .. } => 1,
            MenuItem::Palette { items } => items.len(),
            MenuItem::Header { .. } | MenuItem::Separator | MenuItem::Search { .. } => 0,
        }
    }

    pub(crate) fn checked(&self) -> bool {
        matches!(
            self,
            MenuItem::Action {
                check: CheckState::Checkbox(true) | CheckState::Radio(true),
                ..
            }
        )
    }

    pub fn label(&self) -> Option<&str> {
        match self {
            MenuItem::Action { label, .. }
            | MenuItem::Submenu { label, .. }
            | MenuItem::Header { label, .. } => Some(label),
            MenuItem::Separator | MenuItem::Palette { .. } | MenuItem::Search { .. } => None,
        }
    }

    pub(super) fn shortcut(&self) -> Option<Cow<'static, str>> {
        match self {
            MenuItem::Action { shortcut, .. } => {
                shortcut.as_deref().map(|s| format_shortcut(s).into())
            }
            MenuItem::Submenu { .. }
            | MenuItem::Header { .. }
            | MenuItem::Separator
            | MenuItem::Palette { .. }
            | MenuItem::Search { .. } => None,
        }
    }

    pub(crate) fn height(&self, m: MenuPalette) -> f32 {
        match self {
            MenuItem::Separator => m.separator_height + m.separator_margin_y * 2.0,
            MenuItem::Header {
                icon: None,
                detail: None,
                ..
            } => m.header_height,
            MenuItem::Header { .. } => m.summary_height,
            MenuItem::Search { .. } => m.search_height + 2.0 * m.search_margin_y,
            _ => m.item_height,
        }
    }
}

pub fn normalize_separators(items: &mut Vec<MenuItem>) {
    for item in items.iter_mut() {
        if let MenuItem::Submenu { items, .. } = item {
            normalize_separators(items);
        }
    }
    let mut after_separator = true;
    items.retain(|item| {
        if matches!(item, MenuItem::Separator) {
            let keep = !after_separator;
            after_separator = true;
            keep
        } else {
            after_separator = false;
            true
        }
    });
    while matches!(items.last(), Some(MenuItem::Separator)) {
        items.pop();
    }
}

pub(super) fn with_empty_hint(items: &[MenuItem]) -> Cow<'_, [MenuItem]> {
    if items.is_empty() {
        Cow::Owned(vec![MenuItem::placeholder(text!("no-items"))])
    } else {
        Cow::Borrowed(items)
    }
}

/// The rows a menu shows: each alternate stands in for the item above it while Option is held, and is hidden otherwise.
pub(super) fn with_alternates(items: &[MenuItem], option: bool) -> Vec<MenuItem> {
    items
        .iter()
        .fold(Vec::with_capacity(items.len()), |mut shown, item| {
            match item {
                MenuItem::Action {
                    alternate: true, ..
                } => {
                    if option && let Some(primary @ MenuItem::Action { .. }) = shown.last_mut() {
                        *primary = item.clone();
                    }
                }
                _ => shown.push(item.clone()),
            }
            shown
        })
}

#[cfg(test)]
mod tests;
