use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use crate::scroll::{ScrollController, ScrollView};
use ctdesign::Rgba;
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Size};

use crate::adornments::Divider;
use crate::interaction::{control_state, use_interaction};
use crate::layout::ambient;
use crate::platform::{
    PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupId, PopupSpec, Popups, anchor_rect,
};
use crate::sidebar::SymbolTile;
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    ControlState, DividerStyle, Paints, SettingsWindowStyle, SymbolTileStyle, Theme, resolve,
};
use crate::symbol::Symbol;

#[derive(Clone, PartialEq)]
pub(crate) enum Entry {
    Header(Cow<'static, str>),
    Separator,
    Result {
        tile: Option<(Symbol, Rgba)>,
        title: Cow<'static, str>,
        subtitle: Option<Cow<'static, str>>,
        on_select: Callback<(), ()>,
    },
}

impl Entry {
    fn height(&self, style: &SettingsWindowStyle, suggesting: bool) -> f32 {
        match self {
            Self::Header(_) => style.header_height,
            Self::Separator => separator_height(),
            Self::Result { subtitle, .. } => result_height(style, subtitle.as_deref(), suggesting),
        }
    }
}

fn padding_x(style: &SettingsWindowStyle, suggesting: bool) -> f32 {
    match suggesting {
        true => style.suggestion_padding_x,
        false => style.result_padding_x,
    }
}

fn separator_height() -> f32 {
    let divider: DividerStyle = resolve(&Theme::tengen());
    divider.thickness + 2.0 * ctdesign::MENU_POPOVER.separator_margin
}

fn result_height(style: &SettingsWindowStyle, subtitle: Option<&str>, suggesting: bool) -> f32 {
    match (subtitle, suggesting) {
        (None, true) => style.suggestion_height,
        (None, false) => style.result_height,
        (Some(_), _) => style.result_subtitle_height,
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct SearchResults {
    pub(crate) entries: Vec<Entry>,
    pub(crate) accent_highlight: bool,
    pub(crate) active: Option<usize>,
}

/// The row ↑ or ↓ moves to among `count` rows; ↑ from the first leaves none.
pub(crate) fn moved_cursor(active: Option<usize>, count: usize, key: NamedKey) -> Option<usize> {
    match key {
        NamedKey::ArrowDown => count
            .checked_sub(1)
            .map(|last| active.map_or(0, |index| (index + 1).min(last))),
        NamedKey::ArrowUp => active.and_then(|index| index.checked_sub(1)),
        _ => active,
    }
}

/// Gives a focused `list` its arrows: they choose the row beside the `chosen` one and scroll to it.
pub(crate) fn list_keys(
    list: Rect,
    (chosen, count): (Option<usize>, usize),
    (first, row_height): (f32, f32),
    scroll: ScrollController,
    choose: impl Fn(usize) + 'static,
) -> Rect {
    list.on_key_down(move |event: Event<KeyboardEventData>| {
        let Key::Named(key @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) = event.key else {
            return;
        };
        event.stop_propagation();
        if let Some(next) = moved_cursor(chosen, count, key) {
            choose(next);
            let top = first + next as f32 * row_height;
            scroll.reveal_y(top, top + row_height);
        }
    })
}

type Placement = ((i32, i32, u32, u32), (u32, u32));

fn popover_height(entries: &[Entry], style: &SettingsWindowStyle, suggesting: bool) -> f32 {
    let content: f32 = entries
        .iter()
        .map(|entry| entry.height(style, suggesting))
        .sum();
    content.min(style.popover_max_height)
}

fn close(popups: &Popups, shown: &Cell<Option<(PopupId, Placement)>>) {
    if let Some((id, _)) = shown.take() {
        popups.close(id);
    }
}

pub(crate) fn use_search_popover(
    results: Option<SearchResults>,
    field: Area,
    theme: &Theme,
    on_dismissed: impl Fn() + 'static,
) {
    let popups: Option<Popups> = try_consume_root_context();
    let shown = use_hook(|| Rc::new(Cell::new(None::<(PopupId, Placement)>)));
    let mut content = use_state(SearchResults::default);
    let (owned_popups, owned_shown) = (popups.clone(), shown.clone());
    use_drop(move || {
        if let Some(popups) = &owned_popups {
            close(popups, &owned_shown);
        }
    });
    let Some(popups) = popups else {
        return;
    };
    let style: SettingsWindowStyle = resolve(theme);
    let Some(results) = results.filter(|_| field.size.width > 0.0) else {
        close(&popups, &shown);
        return;
    };
    let suggesting = results.accent_highlight;
    let height = popover_height(&results.entries, &style, suggesting) + 2.0 * style.popover_padding;
    let outset = if suggesting {
        style.suggestion_outset
    } else {
        0.0
    };
    let field = field.inflate(outset, 0.0);
    let gap = if suggesting {
        style.suggestion_gap
    } else {
        style.popover_gap
    };
    let placement = (
        anchor_rect(field),
        (field.size.width.round() as u32, height.ceil() as u32),
    );
    content.set_if_modified(results);
    let spec = |on_dismissed| PopupSpec {
        anchor_rect: placement.0,
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        offset: (0, gap.round() as i32),
        size: placement.1,
        constraint_adjustment: PopupConstraintAdjustment {
            slide_x: true,
            slide_y: true,
            ..PopupConstraintAdjustment::default()
        },
        grab: false,
        sheet: false,
        control_center: false,
        search_suggestions: suggesting,
        on_dismissed,
        turn: 0.0,
    };
    match shown.get() {
        Some((_, placed)) if placed == placement => {}
        Some((id, _)) => {
            popups.reposition(id, spec(None));
            shown.set(Some((id, placement)));
        }
        None => {
            let opened = Rc::new(Cell::new(None));
            let dismissed: Rc<dyn Fn()> = {
                let (shown, opened) = (shown.clone(), opened.clone());
                Rc::new(move || {
                    if shown.get().map(|(id, _)| id) == opened.get() {
                        shown.set(None);
                        on_dismissed();
                    }
                })
            };
            let view = AppComponent::new(SearchPopover {
                results: content,
                theme: theme.clone(),
            });
            let id = popups.open(spec(Some(dismissed)), view);
            opened.set(Some(id));
            shown.set(Some((id, placement)));
        }
    }
}

struct SearchPopover {
    results: State<SearchResults>,
    theme: Theme,
}

impl App for SearchPopover {
    fn render(&self) -> impl IntoElement {
        let style: SettingsWindowStyle = resolve(&self.theme);
        let SearchResults {
            entries,
            accent_highlight,
            active,
        } = self
            .results
            .try_read()
            .map(|results| results.clone())
            .unwrap_or_default();
        let state = ControlState::default();
        let paints = Paints::current(state);
        let height = popover_height(&entries, &style, accent_highlight);
        let padding_x = padding_x(&style, accent_highlight);
        let mut index = 0..;
        let rows = entries.into_iter().map(|entry| match entry {
            Entry::Header(title) => rect()
                .height(Size::px(style.header_height))
                .padding(Gaps::new(0.0, padding_x, 0.0, padding_x))
                .main_align(Alignment::Center)
                .child(text(
                    title,
                    style.header_font,
                    paints.color(style.header.resolve(state)),
                ))
                .into_element(),
            Entry::Separator => rect()
                .height(Size::px(separator_height()))
                .padding(Gaps::new(0.0, padding_x, 0.0, padding_x))
                .main_align(Alignment::Center)
                .child(Divider::new())
                .into_element(),
            Entry::Result {
                tile,
                title,
                subtitle,
                on_select,
            } => SearchResult {
                tile,
                title,
                subtitle,
                on_select,
                accent_highlight,
                active: index.next() == active,
                style: self.theme.clone(),
            }
            .into_element(),
        });
        rect()
            .expanded()
            .padding(Gaps::new_all(style.popover_padding))
            .painted(&paints, &style.popover_background)
            .child(
                ScrollView::new()
                    .width(Size::fill())
                    .height(Size::px(height))
                    .children(rows),
            )
    }
}

#[derive(PartialEq)]
struct SearchResult {
    tile: Option<(Symbol, Rgba)>,
    title: Cow<'static, str>,
    subtitle: Option<Cow<'static, str>>,
    on_select: Callback<(), ()>,
    accent_highlight: bool,
    active: bool,
    style: Theme,
}

impl Component for SearchResult {
    fn render(&self) -> impl IntoElement {
        let (title, subtitle) = (self.title.clone(), self.subtitle.clone());
        let on_select = self.on_select.clone();
        let style: SettingsWindowStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = ControlState {
            hovered: self.active || interaction.hovered(),
            ..control_state(interaction, false)
        };
        let paints = Paints::current(state);
        let (background, title_ink, subtitle_ink) = if self.accent_highlight {
            (
                &style.suggestion_background,
                &style.suggestion_title,
                &style.suggestion_subtitle,
            )
        } else {
            (
                &style.result_background,
                &style.result_title,
                &style.result_subtitle,
            )
        };
        let height = result_height(&style, subtitle.as_deref(), self.accent_highlight);
        let radius = style.result_shape.corner_radius(height, height, ambient());
        let row = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::ListItem)
            .a11y_alt(&*title)
            .width(Size::fill())
            .height(Size::px(height))
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .spacing(match self.accent_highlight {
                true => style.suggestion_spacing,
                false => style.result_spacing,
            })
            .padding(Gaps::new(
                0.0,
                padding_x(&style, self.accent_highlight),
                0.0,
                padding_x(&style, self.accent_highlight),
            ))
            .corner_radius(radius)
            .painted(&paints, background)
            .on_press(move |_| on_select.call(()))
            .maybe_child(self.tile.map(|(symbol, tint)| {
                let tile = match self.accent_highlight {
                    true => Some(style.suggestion_tile),
                    false => None,
                };
                SymbolTile::new(symbol, tint).style(move |tile_style| SymbolTileStyle {
                    size: tile.unwrap_or(tile_style.size),
                    ..tile_style
                })
            }))
            .child(
                rect()
                    .width(Size::flex(1.0))
                    .direction(Direction::Vertical)
                    .child(
                        text(
                            title,
                            style.title_font,
                            paints.color(title_ink.resolve(state)),
                        )
                        .text_overflow(TextOverflow::Ellipsis),
                    )
                    .maybe_child(subtitle.map(|subtitle| {
                        text(
                            subtitle,
                            style.subtitle_font,
                            paints.color(subtitle_ink.resolve(state)),
                        )
                    })),
            );
        interaction.focus_ring(row, radius.top_left())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_within_the_rows_and_up_from_the_first_leaves_none() {
        assert_eq!(moved_cursor(None, 3, NamedKey::ArrowDown), Some(0));
        assert_eq!(moved_cursor(Some(2), 3, NamedKey::ArrowDown), Some(2));
        assert_eq!(moved_cursor(Some(0), 3, NamedKey::ArrowUp), None);
        assert_eq!(moved_cursor(None, 0, NamedKey::ArrowDown), None);
    }

    #[test]
    fn a_popover_whose_field_went_before_its_first_drawing_draws_no_results() {
        thread_local!(static RESULTS: Cell<Option<State<SearchResults>>> = const { Cell::new(None) });
        #[derive(PartialEq)]
        struct Field;
        impl Component for Field {
            fn render(&self) -> impl IntoElement {
                RESULTS.set(Some(use_state(SearchResults::default)));
                rect()
            }
        }
        let window = || {
            let mut gone = use_state(|| false);
            use_side_effect(move || gone.set_if_modified(true));
            match gone.read().then(|| RESULTS.get()).flatten() {
                Some(results) => rect().child(AppComponent::new(SearchPopover {
                    results,
                    theme: Theme::tengen(),
                })),
                None => rect().child(Field),
            }
        };
        let size = torin::prelude::Size2D::new(300.0, 200.0);
        let (mut window, _) = freya_testing::TestingRunner::new(window, size, |_| {}, 1.0);
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert!(RESULTS.get().expect("the field drew").try_peek().is_none());
    }
}
