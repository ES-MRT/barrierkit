use crate::elements::forward_container;
use freya_core::prelude::*;
use torin::prelude::{Direction, Size};

use crate::app::{Action, Shortcut, ShortcutKey, use_menu_action};
use crate::compact::{IconButton, toolbar_style};
use crate::i18n::text;
use crate::styles::{ShapeStyle, StateValue, ToolGroupStyle, appearance_index};
use crate::symbol::Symbol;
use crate::titlebar::WindowToolbarStyle;
use ctdesign::{SETTINGS, TOOLGROUP};

pub const GO_BACK: Action = Action::new("go-back", || text!("go-back"))
    .shortcut(Shortcut::new(Modifiers::ALT, ShortcutKey::Left));
pub const GO_FORWARD: Action = Action::new("go-forward", || text!("go-forward"))
    .shortcut(Shortcut::new(Modifiers::ALT, ShortcutKey::Right));

#[derive(Clone, Debug, PartialEq)]
pub struct History<T> {
    entries: Vec<T>,
    position: usize,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(root: T) -> Self {
        Self {
            entries: vec![root],
            position: 0,
        }
    }

    pub fn current(&self) -> &T {
        &self.entries[self.position]
    }

    pub fn push(&mut self, entry: T) {
        if *self.current() == entry {
            return;
        }
        self.entries.truncate(self.position + 1);
        self.entries.push(entry);
        self.position += 1;
    }

    /// `Location.replace`: `entry` takes the place of the current page, which leaves the history with the pages ahead of it; over the page before, it only goes back.
    pub fn replace(&mut self, entry: T) {
        self.entries.truncate(self.position + 1);
        if self.back_list().last() == Some(&entry) {
            self.entries.pop();
            self.position -= 1;
        } else {
            self.entries[self.position] = entry;
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.position > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.position + 1 < self.entries.len()
    }

    pub fn back(&mut self) {
        if self.can_go_back() {
            self.position -= 1;
        }
    }

    pub fn forward(&mut self) {
        if self.can_go_forward() {
            self.position += 1;
        }
    }

    /// `WKBackForwardList.backList`: the pages before the current one, oldest first.
    pub fn back_list(&self) -> &[T] {
        &self.entries[..self.position]
    }

    /// `WKBackForwardList.forwardList`: the pages after the current one, nearest first.
    pub fn forward_list(&self) -> &[T] {
        &self.entries[self.position + 1..]
    }

    /// `WKWebView.go(to:)`: moves `offset` pages, back when negative; an offset past either end does nothing.
    pub fn go(&mut self, offset: isize) {
        if let Some(position) = self
            .position
            .checked_add_signed(offset)
            .filter(|position| *position < self.entries.len())
        {
            self.position = position;
        }
    }
}

pub struct NavigationButtons(Rect);

impl NavigationButtons {
    pub fn new<T: Clone + PartialEq + 'static>(history: State<History<T>>) -> Self {
        Self::build(history, false)
    }

    /// The arrows of System Settings, with a line between them.
    pub fn divided<T: Clone + PartialEq + 'static>(history: State<History<T>>) -> Self {
        Self::build(history, true)
    }

    fn build<T: Clone + PartialEq + 'static>(history: State<History<T>>, divided: bool) -> Self {
        let mut back = history;
        let mut forward = history;
        let mut keys = history;
        Self(
            rect()
                .direction(Direction::Horizontal)
                .height(Size::auto())
                .on_global_key_down(move |event: Event<KeyboardEventData>| {
                    let pressed = |action: Action| {
                        action
                            .shortcut
                            .is_some_and(|shortcut| shortcut.matches(event.modifiers, &event.key))
                    };
                    if pressed(GO_BACK) {
                        keys.write().back();
                    } else if pressed(GO_FORWARD) {
                        keys.write().forward();
                    }
                })
                .child(HistoryMenuActions(history))
                .child(
                    crate::controls::ToolGroup::new()
                        .style(move |style: ToolGroupStyle| match divided {
                            true => ToolGroupStyle {
                                separator: Some(StateValue::new(ShapeStyle::Color(
                                    SETTINGS.toolbar_divider[appearance_index()],
                                ))),
                                separator_size: (
                                    style.separator_size.0,
                                    SETTINGS.toolbar_divider_height,
                                ),
                                ..style
                            },
                            // AppKit's platter follows its first and last glyph, and a chevron is the narrowest.
                            false
                                if toolbar_style() == Some(WindowToolbarStyle::UnifiedCompact) =>
                            {
                                ToolGroupStyle {
                                    padding: -TOOLGROUP.compact_navigation_inset,
                                    ..style
                                }
                            }
                            false => style,
                        })
                        .child(
                            IconButton::new(Symbol::ChevronLeft, GO_BACK.title())
                                .disabled(!history.read().can_go_back())
                                .on_press(move |_| back.write().back()),
                        )
                        .child(
                            IconButton::new(Symbol::ChevronRight, GO_FORWARD.title())
                                .disabled(!history.read().can_go_forward())
                                .on_press(move |_| forward.write().forward()),
                        ),
                ),
        )
    }
}

forward_container!(NavigationButtons);

/// The settings window's history, read while a pane renders: `open` shows another pane or page, as System Settings' links to other panes.
#[derive(Clone, Copy)]
pub struct PageLink(pub(crate) State<History<&'static str>>);

impl PageLink {
    pub fn current() -> Option<Self> {
        try_consume_context()
    }

    pub fn open(self, id: &'static str) {
        let mut history = self.0;
        history.write().push(id);
    }

    /// Shows `id` in place of the page shown, which leaves the history: for a page whose subject was just deleted.
    pub fn replace(self, id: &'static str) {
        let mut history = self.0;
        history.write().replace(id);
    }
}

#[derive(PartialEq)]
struct HistoryMenuActions<T: 'static>(State<History<T>>);

// A menu item with the shortcut takes the key before the buttons' global key handler.
impl<T: Clone + PartialEq + 'static> Component for HistoryMenuActions<T> {
    fn render(&self) -> impl IntoElement {
        let history = self.0;
        use_menu_action(move |id| {
            let mut history = history;
            if id == GO_BACK.id {
                history.write().back();
            } else if id == GO_FORWARD.id {
                history.write().forward();
            }
        });
        rect()
    }
}

#[cfg(test)]
mod tests {
    use super::History;

    #[test]
    fn lists_and_jumps_through_the_pages() {
        let mut history = History::new("a");
        for page in ["b", "c", "d"] {
            history.push(page);
        }
        history.back();
        assert_eq!(history.back_list(), ["a", "b"]);
        assert_eq!(history.forward_list(), ["d"]);
        history.go(-2);
        assert_eq!(*history.current(), "a");
        history.go(-1);
        assert_eq!(*history.current(), "a");
        history.go(3);
        assert_eq!(*history.current(), "d");
        history.go(1);
        assert_eq!(*history.current(), "d");
    }

    #[test]
    fn a_replaced_page_leaves_the_history_with_the_pages_ahead_of_it() {
        let mut history = History::new("a");
        for page in ["b", "c", "d"] {
            history.push(page);
        }
        history.back();
        history.replace("b");
        assert_eq!(*history.current(), "b");
        assert_eq!(history.back_list(), ["a"]);
        assert!(!history.can_go_forward());
        history.replace("e");
        assert_eq!(*history.current(), "e");
        assert_eq!(history.back_list(), ["a"]);
        history.back();
        history.replace("f");
        assert_eq!(*history.current(), "f");
        assert!(!history.can_go_back() && !history.can_go_forward());
    }
}
