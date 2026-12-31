//! The kit's Fonts panel, for a system without its own: on macOS AppKit composes it (ADR 0118).
use ctdesign::{BUTTON, CAPTION, DISCLOSURE, FONT_PANEL, HAIRLINE, SPACE_1, SPACE_2, SPACE_3};
use freya_core::prelude::*;
use freya_engine::prelude::{FontMgr, FontStyle};
use torin::prelude::{Area, Direction, Gaps, Size};

use crate::controlled::use_latest;
use crate::controls::TextField;
use crate::font_panel::{faces, parse_size, remember};
use crate::i18n::text;
use crate::interaction::use_interaction;
use crate::popover::Popover;
use crate::rich_text::FontChoice;
use crate::scroll::{ScrollView, use_scroll_controller};
use crate::search_popover::list_keys;
use crate::style::{Palette, sized_font, text};
use crate::styles::{ControlState, OutlineViewStyle, Paints, Theme, resolve};
use crate::theme::color;
use crate::views::tree::TreeNode;

// The system's managers: the default one first, then those of the fonts registered with `register_font`.
fn managers() -> Vec<FontMgr> {
    let own = crate::fonts::OWN.with(|own| own.borrow().clone().map(FontMgr::from));
    std::iter::once(FontMgr::default()).chain(own).collect()
}

fn face_name(face: (bool, bool)) -> &'static str {
    match face {
        (false, false) => text!("typeface-regular"),
        (false, true) => text!("typeface-italic"),
        (true, false) => text!("typeface-bold"),
        (true, true) => text!("typeface-bold-italic"),
    }
}

fn family_names() -> Vec<String> {
    let mut names: Vec<String> = managers()
        .iter()
        .flat_map(|manager| manager.family_names().collect::<Vec<_>>())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

fn styles(family: &str) -> Vec<FontStyle> {
    managers()
        .iter()
        .flat_map(|manager| {
            let mut set = manager.match_family(family);
            (0..set.count())
                .map(|index| set.style(index).0)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn fixed_pitch(family: &str) -> bool {
    managers().iter().any(|manager| {
        manager
            .match_family(family)
            .match_style(FontStyle::normal())
            .is_some_and(|typeface| typeface.is_fixed_pitch())
    })
}

thread_local! {
    static RECENT: State<Vec<String>> = State::create_global(Vec::new());
}

#[derive(Clone, Copy, PartialEq)]
enum Collection {
    All,
    Recent,
    FixedWidth,
}

const COLLECTIONS: [Collection; 3] = [Collection::All, Collection::Recent, Collection::FixedWidth];

fn collection_name(collection: Collection) -> &'static str {
    match collection {
        Collection::All => text!("font-collection-all"),
        Collection::Recent => text!("font-collection-recent"),
        Collection::FixedWidth => text!("font-collection-fixed"),
    }
}

fn panel_size() -> (f32, f32) {
    (
        DISCLOSURE.column_width * FONT_PANEL.name_columns + FONT_PANEL.size_column,
        DISCLOSURE.row_height * FONT_PANEL.visible_rows,
    )
}

pub(super) fn show(anchor: Area, initial: FontChoice, on_change: Callback<FontChoice, ()>) {
    let (width, height) = panel_size();
    Popover::new((width + 2.0 * SPACE_3, height + 2.0 * SPACE_3), move || {
        rect()
            .padding(SPACE_3)
            .child(FontPanel {
                initial: initial.clone(),
                on_change: on_change.clone(),
            })
            .into_element()
    })
    .show(anchor);
}

#[derive(PartialEq)]
struct FontPanel {
    initial: FontChoice,
    on_change: Callback<FontChoice, ()>,
}

impl Component for FontPanel {
    fn render(&self) -> impl IntoElement {
        let palette = Palette::current();
        let initial = self.initial.clone();
        let mut font = use_state(|| initial);
        let families = use_hook(family_names);
        let fixed = use_hook(|| {
            families
                .iter()
                .filter(|family| fixed_pitch(family))
                .cloned()
                .collect::<Vec<_>>()
        });
        let mut collection = use_state(|| Collection::All);
        let recent = RECENT.with(|recent| *recent);
        let current = font.read().clone();
        let on_change = use_latest(self.on_change.clone());
        let set = move |next: FontChoice| {
            // The recent ones keep their order while they are the ones shown, or the arrows would never pass the second.
            if *collection.peek() != Collection::Recent {
                let mut recent = recent;
                remember(&mut recent.write(), &next.family);
            }
            font.set(next.clone());
            let on_change = on_change.borrow().clone();
            on_change.call(next);
        };
        let mut typed = use_state(|| current.size.to_string());
        let mut apply_typed = set.clone();
        use_side_effect(move || {
            if let Some(size) = parse_size(&typed.read())
                && size != font.peek().size
            {
                // The peek ends here: `apply_typed` writes the same state.
                let next = FontChoice {
                    size,
                    ..font.peek().clone()
                };
                apply_typed(next);
            }
        });
        let available = faces(&styles(&current.family));
        let shown: Vec<String> = match *collection.read() {
            Collection::All => families.clone(),
            Collection::Recent => recent.read().clone(),
            Collection::FixedWidth => fixed.clone(),
        };

        let collections = Column {
            label: text!("font-collection"),
            width: Size::flex(1.0),
            top: None,
            rows: COLLECTIONS.map(|it| collection_name(it).to_owned()).into(),
            chosen: COLLECTIONS.iter().position(|it| it == &*collection.read()),
            on_choose: Callback::new(move |index: usize| collection.set(COLLECTIONS[index])),
        };
        let choose_family = {
            let (families, mut set, current) = (shown.clone(), set.clone(), current.clone());
            move |index: usize| {
                let family = families[index].clone();
                let faces = faces(&styles(&family));
                let keeps = faces.contains(&(current.bold, current.italic));
                set(FontChoice {
                    family,
                    size: current.size,
                    bold: keeps && current.bold,
                    italic: keeps && current.italic,
                });
            }
        };
        let family_column = Column {
            label: text!("font-family"),
            width: Size::flex(1.0),
            top: None,
            chosen: shown.iter().position(|family| *family == current.family),
            rows: shown,
            on_choose: Callback::new(choose_family),
        };
        let choose_face = {
            let (faces, mut set, current) = (available.clone(), set.clone(), current.clone());
            move |index: usize| {
                let (bold, italic) = faces[index];
                set(FontChoice {
                    bold,
                    italic,
                    ..current.clone()
                });
            }
        };
        let faces_column = Column {
            label: text!("font-typeface"),
            width: Size::flex(1.0),
            top: None,
            rows: available
                .iter()
                .map(|face| face_name(*face).to_owned())
                .collect(),
            chosen: available
                .iter()
                .position(|face| *face == (current.bold, current.italic)),
            on_choose: Callback::new(choose_face),
        };
        let choose_size = {
            let (mut set, current) = (set.clone(), current.clone());
            move |index: usize| {
                let size = FONT_PANEL.sizes[index];
                typed.set(size.to_string());
                set(FontChoice {
                    size,
                    ..current.clone()
                });
            }
        };
        let sizes = Column {
            label: text!("font-size"),
            width: Size::px(FONT_PANEL.size_column),
            top: Some(
                TextField::new(typed, text!("font-size"))
                    .autocorrection_disabled(true)
                    .into_element(),
            ),
            rows: FONT_PANEL.sizes.iter().map(f32::to_string).collect(),
            chosen: FONT_PANEL
                .sizes
                .iter()
                .position(|size| *size == current.size),
            on_choose: Callback::new(choose_size),
        };
        let preview = sized_font(
            label().text(format!("{} {}", current.family, current.size)),
            &current.family,
            current.size,
        )
        .color(color(palette.label))
        .max_lines(1)
        .maybe(current.bold, |preview| {
            preview.font_weight(FontWeight::BOLD)
        })
        .maybe(current.italic, |preview| {
            preview.font_slant(FontSlant::Italic)
        });
        rect()
            .expanded()
            .direction(Direction::Vertical)
            .spacing(SPACE_2)
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(DISCLOSURE.row_height * FONT_PANEL.preview_rows))
                    .corner_radius(BUTTON.radius)
                    .border(
                        Border::new()
                            .width(HAIRLINE)
                            .alignment(BorderAlignment::Inner)
                            .fill(color(palette.card_border)),
                    )
                    .overflow(Overflow::Clip)
                    .center()
                    .child(preview),
            )
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .direction(Direction::Horizontal)
                    .spacing(SPACE_1)
                    .padding(Gaps::new(0.0, SPACE_1, 0.0, SPACE_1))
                    .content(torin::prelude::Content::flex())
                    .child(collections)
                    .child(family_column)
                    .child(faces_column)
                    .child(sizes),
            )
    }
}

// A list of the panel; a click or an arrow chooses at once, as in `NSFontPanel`.
#[derive(PartialEq)]
struct Column {
    label: &'static str,
    width: Size,
    top: Option<Element>,
    rows: Vec<String>,
    chosen: Option<usize>,
    on_choose: Callback<usize, ()>,
}

impl Component for Column {
    fn render(&self) -> impl IntoElement {
        let style: OutlineViewStyle = resolve(&Theme::tengen());
        let focused = ControlState {
            focused: true,
            ..ControlState::default()
        };
        let paints = Paints::current(focused);
        let interaction = use_interaction();
        let scroll = use_scroll_controller();
        let rows = self.rows.iter().enumerate().map(|(index, name)| {
            let choose = self.on_choose.clone();
            let node = TreeNode::new(name.clone());
            let chosen = self.chosen == Some(index);
            crate::views::tree::row(
                &style, &paints, focused, &node, chosen, None, None, None, None,
            )
            .on_press(move |_| choose.call(index))
            .into_element()
        });
        let choose = self.on_choose.clone();
        let list = list_keys(
            interaction.attach(rect(), true),
            (self.chosen, self.rows.len()),
            (0.0, style.row_height),
            scroll,
            move |index| choose.call(index),
        )
        .a11y_role(AccessibilityRole::List)
        .a11y_alt(self.label)
        .width(Size::fill())
        .height(Size::flex(1.0))
        .child(
            ScrollView::new()
                .controller(scroll)
                .expanded()
                .children(rows),
        );
        rect()
            .width(self.width.clone())
            .height(Size::fill())
            .direction(Direction::Vertical)
            .content(torin::prelude::Content::flex())
            .spacing(SPACE_1)
            .child(text(
                self.label,
                CAPTION,
                Palette::current().secondary_label,
            ))
            .maybe_child(self.top.clone())
            .child(interaction.focus_ring(list, BUTTON.radius))
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    #[test]
    fn the_arrows_choose_a_size_in_the_panel() {
        thread_local! {
            static SIZE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
        }
        fn sizes() -> impl IntoElement {
            Column {
                label: "Size",
                width: Size::fill(),
                top: None,
                rows: FONT_PANEL.sizes.iter().map(f32::to_string).collect(),
                chosen: Some(0),
                on_choose: Callback::new(|index: usize| SIZE.set(Some(FONT_PANEL.sizes[index]))),
            }
        }
        let (mut window, _) = TestingRunner::new(sizes, Size2D::new(100.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        for key in [NamedKey::Tab, NamedKey::ArrowDown] {
            window.press_key(Key::Named(key));
            window.sync_and_update();
        }
        assert_eq!(SIZE.get(), Some(FONT_PANEL.sizes[1]));
    }

    #[test]
    fn a_size_typed_in_the_panel_reaches_the_app() {
        thread_local! {
            static SIZE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
        }
        fn panel() -> impl IntoElement {
            FontPanel {
                initial: FontChoice {
                    family: "Helvetica".into(),
                    size: 1.0,
                    bold: false,
                    italic: false,
                },
                on_change: Callback::new(|font: FontChoice| SIZE.set(Some(font.size))),
            }
        }
        let (mut window, _) = TestingRunner::new(panel, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        let field = window
            .find(|node, element| {
                (element.accessibility().builder.role() == AccessibilityRole::TextInput)
                    .then(|| node.layout().area.center())
            })
            .expect("the size field");
        window.click_cursor((f64::from(field.x), f64::from(field.y)));
        window.sync_and_update();
        window.write_text("2");
        window.sync_and_update();
        assert_eq!(SIZE.get(), Some(12.0));
    }
}
