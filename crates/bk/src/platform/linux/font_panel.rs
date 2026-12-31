//! The kit's Fonts panel on Linux: AppKit composes it on macOS (ADR 0118), so this Freya panel only compiles there.
use ctdesign::{BUTTON, CAPTION, DISCLOSURE, FONT_PANEL, HAIRLINE, SPACE_1, SPACE_2, SPACE_3};
use freya_core::prelude::*;
use freya_engine::prelude::{FontMgr, FontStyle};
use torin::prelude::{Area, Direction, Gaps, Size};

use crate::controlled::use_latest;
use crate::controls::TextField;
use crate::font_panel::{faces, parse_size, remember};
use crate::i18n::text;
use crate::popover::Popover;
use crate::rich_text::FontChoice;
use crate::scroll::ScrollView;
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

pub(crate) fn panel_size() -> (f32, f32) {
    (
        DISCLOSURE.column_width * FONT_PANEL.name_columns + FONT_PANEL.size_column,
        DISCLOSURE.row_height * FONT_PANEL.visible_rows,
    )
}

pub(crate) fn show(anchor: Area, initial: FontChoice, on_change: Callback<FontChoice, ()>) {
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
        let rows: OutlineViewStyle = resolve(&Theme::tengen());
        let focused = ControlState {
            focused: true,
            ..ControlState::default()
        };
        let paints = Paints::current(focused);
        let row =
            |node: &TreeNode, selected: bool, lead: Option<Element>, trail: Option<Element>| {
                crate::views::tree::row(
                    &rows, &paints, focused, node, selected, lead, trail, None, None,
                )
            };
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
            let mut recent = recent;
            remember(&mut recent.write(), &next.family);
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

        let collection_rows = COLLECTIONS.into_iter().map(|choice| {
            row(
                &TreeNode::new(collection_name(choice)),
                choice == *collection.read(),
                None,
                None,
            )
            .on_press(move |_| collection.set(choice))
            .into_element()
        });
        let family_rows = shown.iter().map(|family| {
            let chosen = *family == current.family;
            let mut set = set.clone();
            let next = FontChoice {
                family: family.clone(),
                ..current.clone()
            };
            row(&TreeNode::new(family.clone()), chosen, None, None)
                .on_press(move |_| {
                    let faces = faces(&styles(&next.family));
                    let (bold, italic) = if faces.contains(&(next.bold, next.italic)) {
                        (next.bold, next.italic)
                    } else {
                        (false, false)
                    };
                    set(FontChoice {
                        bold,
                        italic,
                        ..next.clone()
                    });
                })
                .into_element()
        });
        let face_rows = available.into_iter().map(|face| {
            let chosen = face == (current.bold, current.italic);
            let mut set = set.clone();
            let next = FontChoice {
                bold: face.0,
                italic: face.1,
                ..current.clone()
            };
            row(&TreeNode::new(face_name(face)), chosen, None, None)
                .on_press(move |_| set(next.clone()))
                .into_element()
        });
        let size_rows = FONT_PANEL.sizes.into_iter().map(|size| {
            let chosen = size == current.size;
            let mut set = set.clone();
            let next = FontChoice {
                size,
                ..current.clone()
            };
            row(&TreeNode::new(size.to_string()), chosen, None, None)
                .on_press(move |_| {
                    typed.set(size.to_string());
                    set(next.clone());
                })
                .into_element()
        });
        let column =
            |label: &'static str, width: Size, top: Option<Element>, rows: Vec<Element>| {
                rect()
                    .a11y_role(AccessibilityRole::List)
                    .a11y_alt(label)
                    .width(width)
                    .height(Size::fill())
                    .direction(Direction::Vertical)
                    .content(torin::prelude::Content::flex())
                    .spacing(SPACE_1)
                    .child(text(label, CAPTION, palette.secondary_label))
                    .maybe_child(top)
                    .child(
                        ScrollView::new()
                            .width(Size::fill())
                            .height(Size::flex(1.0))
                            .children(rows),
                    )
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
                    .child(column(
                        text!("font-collection"),
                        Size::flex(1.0),
                        None,
                        collection_rows.collect(),
                    ))
                    .child(column(
                        text!("font-family"),
                        Size::flex(1.0),
                        None,
                        family_rows.collect(),
                    ))
                    .child(column(
                        text!("font-typeface"),
                        Size::flex(1.0),
                        None,
                        face_rows.collect(),
                    ))
                    .child(column(
                        text!("font-size"),
                        Size::px(FONT_PANEL.size_column),
                        Some(TextField::new(typed, text!("font-size")).into_element()),
                        size_rows.collect(),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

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
