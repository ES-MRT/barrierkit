use crate::elements::{Overrides, forward_overrides};
use crate::modifiers::{VerticalEdge, ViewModifiers};
use crate::scroll::ScrollView;
use ctdesign::{
    BG_WINDOW_DARK, BG_WINDOW_DARK_TINT, BG_WINDOW_LIGHT, BODY, HAIRLINE, Rgba,
    SCROLL_POCKET_HOVER_IN_MS, SCROLL_POCKET_HOVER_OUT_MS, SETTINGS, SPACE_4, SUBHEADLINE,
};
use freya_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use torin::prelude::{Alignment, Area, Direction, Gaps, Position, Size};

use crate::animation::use_animated_opacity;
use crate::app::{
    Action, Shortcut, ShortcutKey, defaults::restoration_file, read_toml, use_menu_action,
    write_toml,
};
use crate::binding::Binding;
use crate::buttons::HelpLink;
use crate::controls::SearchField;
use crate::main_menu::{MenuHandle, use_menu_enabled};
use crate::menu::{CheckState, MenuIcon, MenuItem};
use crate::sidebar::{Sidebar, SidebarAccount, SidebarItem, SidebarSection};
use crate::style::{Palette, text};
use crate::styles::{
    Animation, ControlState, CornerStyle, FormStyle, Gradient, Painted, Paints, SearchFieldStyle,
    SettingsWindowStyle, Shape, ShapeStyle, SidebarItemStyle, SidebarStyle, StateValue, StyleScope,
    SymbolTileStyle, Theme, TitlebarStyle, appearance_index, content_background, per_scheme,
    resolve,
};
use crate::symbol::Symbol;
use crate::titlebar::Titlebar;
use crate::views::form::Form;
use crate::views::navigation::{GO_BACK, GO_FORWARD, History, NavigationButtons};
use crate::views::search::SearchIndex;
use crate::views::split::{NarrowSidebar, SidebarLayout, SidebarToggle, SplitView};
use crate::views::table::Visibility;
use crate::views::toolbar::ToolbarContent;

use crate::i18n::text;
use crate::patterns::search_popover::{Entry, SearchResults, moved_cursor, use_search_popover};

/// View ▸ Search of System Settings: moves the keyboard to the sidebar's search field.
pub const SEARCH: Action = Action::new("settings-search", || text!("search"))
    .shortcut(Shortcut::new(Modifiers::CONTROL, ShortcutKey::Char('f')));

const SHOW_PANE: &str = "settings-pane:";

/// System Settings' View menu: Back, Forward, Search and, in place of the last item, the window's panes by title with the shown one checked.
pub fn view_items() -> Vec<MenuItem> {
    vec![
        GO_BACK.item(false),
        GO_FORWARD.item(false),
        MenuItem::Separator,
        SEARCH
            .item(true)
            .with_icon(MenuIcon::System(Symbol::MagnifyingGlass)),
        MenuItem::Separator,
        MenuItem::action(SHOW_PANE, "").with_enabled(false),
    ]
}

fn pane_items(mut panes: Vec<(&'static str, Cow<'static, str>)>, shown: &str) -> Vec<MenuItem> {
    panes.sort_by_key(|(_, title)| title.to_lowercase());
    panes
        .into_iter()
        .map(|(id, title)| {
            MenuItem::action(format!("{SHOW_PANE}{id}"), title)
                .with_check(CheckState::Checkbox(id == shown))
        })
        .collect()
}

#[derive(Clone, PartialEq)]
pub struct Pane {
    pub id: &'static str,
    pub title: Cow<'static, str>,
    symbol: Symbol,
    tint: Rgba,
    form: Form,
    toolbar: Vec<ToolbarContent>,
    pages: Vec<Pane>,
    topics: Vec<Cow<'static, str>>,
}

/// The settings window's history, read while a pane renders: `open` shows another pane or page, as System Settings' links to other panes.
#[derive(Clone, Copy)]
pub struct PageLink(State<History<&'static str>>);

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

impl Pane {
    pub fn new(
        id: &'static str,
        title: impl Into<Cow<'static, str>>,
        symbol: Symbol,
        tint: Rgba,
        form: Form,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            symbol,
            tint,
            form,
            toolbar: Vec::new(),
            pages: Vec::new(),
            topics: Vec::new(),
        }
    }

    /// A setting the search finds that is not a row of the pane's form, such as a section its own view draws.
    pub fn topic(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.topics.push(title.into());
        self
    }

    /// An item of the title bar while the pane shows, as [`Titlebar::toolbar`].
    pub fn toolbar(mut self, content: impl Into<ToolbarContent>) -> Self {
        self.toolbar.push(content.into());
        self
    }

    pub fn page(mut self, page: Pane) -> Self {
        self.pages.push(page);
        self
    }

    fn with_pages(&self) -> Vec<&Pane> {
        std::iter::once(self)
            .chain(self.pages.iter().flat_map(Pane::with_pages))
            .collect()
    }
}

#[derive(Clone, PartialEq)]
pub struct PaneGroup {
    title: Option<Cow<'static, str>>,
    panes: Vec<Pane>,
}

impl PaneGroup {
    pub fn new(title: Option<Cow<'static, str>>) -> Self {
        Self {
            title,
            panes: Vec::new(),
        }
    }

    pub fn pane(mut self, pane: Pane) -> Self {
        self.panes.push(pane);
        self
    }
}

#[derive(PartialEq)]
pub struct SettingsWindow {
    restoration: Option<&'static str>,
    account: Option<(Cow<'static, str>, Cow<'static, str>, Cow<'static, str>)>,
    account_picture: Option<Bytes>,
    account_pane: Option<Pane>,
    notice: Option<(Cow<'static, str>, Cow<'static, str>, &'static str)>,
    groups: Vec<PaneGroup>,
    suggestions: &'static [&'static str],
    help: Option<Callback<&'static str, ()>>,
    sidebar_range: Option<(f32, f32)>,
    sidebar_resizable: bool,
    sidebar_toggle: bool,
    narrow_sidebar: NarrowSidebar,
    style: Theme,
    overrides: Overrides,
}

impl SettingsWindow {
    pub fn new() -> Self {
        Self {
            restoration: None,
            account: None,
            account_picture: None,
            account_pane: None,
            notice: None,
            groups: Vec::new(),
            suggestions: &[],
            help: None,
            sidebar_range: None,
            sidebar_resizable: true,
            sidebar_toggle: true,
            narrow_sidebar: NarrowSidebar::Overlay,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SettingsWindowStyle) -> SettingsWindowStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    /// Panes that lead "Suggestions" under the empty search field until visits rank others above them; unknown ids are skipped.
    pub fn suggestions(mut self, pane_ids: &'static [&'static str]) -> Self {
        self.suggestions = pane_ids;
        self
    }

    /// Ends every pane and page with a [`HelpLink`], as System Settings; a press calls back with the id of the one shown.
    pub fn help(mut self, open: impl Into<Callback<&'static str, ()>>) -> Self {
        self.help = Some(open.into());
        self
    }

    pub fn restoration(mut self, app_id: &'static str) -> Self {
        self.restoration = Some(app_id);
        self
    }

    pub fn account(
        mut self,
        initials: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.account = Some((initials.into(), name.into(), detail.into()));
        self
    }

    /// The bytes of a picture file, drawn in the account row instead of the initials.
    pub fn account_picture(mut self, picture: Option<Bytes>) -> Self {
        self.account_picture = picture;
        self
    }

    /// The pane a press on the account row opens, as System Settings' Apple Account; without it the row does nothing.
    pub fn account_pane(mut self, pane: Pane) -> Self {
        self.account_pane = Some(pane);
        self
    }

    /// A row under the account that opens the pane or page `id`, with how many things wait there, as System Settings'
    /// "Software Update Available".
    pub fn notice(
        mut self,
        title: impl Into<Cow<'static, str>>,
        count: impl Into<Cow<'static, str>>,
        id: &'static str,
    ) -> Self {
        self.notice = Some((title.into(), count.into(), id));
        self
    }

    pub fn sidebar_range(mut self, range: Option<(f32, f32)>) -> Self {
        self.sidebar_range = range;
        self
    }

    pub fn sidebar_resizable(mut self, resizable: bool) -> Self {
        self.sidebar_resizable = resizable;
        self
    }

    pub fn sidebar_toggle(mut self, toggle: bool) -> Self {
        self.sidebar_toggle = toggle;
        self
    }

    pub fn narrow_sidebar(mut self, narrow_sidebar: NarrowSidebar) -> Self {
        self.narrow_sidebar = narrow_sidebar;
        self
    }

    pub fn group(mut self, group: PaneGroup) -> Self {
        self.groups.push(group);
        self
    }

    fn sidebar_panes(&self) -> impl Iterator<Item = &Pane> {
        self.groups
            .iter()
            .flat_map(|group| group.panes.iter())
            .chain(&self.account_pane)
    }

    fn panes(&self) -> impl Iterator<Item = &Pane> {
        self.sidebar_panes().flat_map(Pane::with_pages)
    }
}

impl Default for SettingsWindow {
    fn default() -> Self {
        Self::new()
    }
}

type Hit = (&'static str, Option<Cow<'static, str>>);

#[derive(Clone, Default, Serialize, Deserialize)]
struct Restored {
    pane: String,
    #[serde(default)]
    recents: Vec<String>,
    #[serde(default)]
    visits: HashMap<String, u32>,
    #[serde(default)]
    sidebar: Option<SidebarLayout>,
}

fn suggested(
    first: &[&'static str],
    panes: &[&'static str],
    visits: &HashMap<&'static str, u32>,
    count: usize,
) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    for id in first.iter().filter(|id| panes.contains(id)).chain(panes) {
        if !ids.contains(id) {
            ids.push(id);
        }
    }
    ids.sort_by_key(|id| std::cmp::Reverse(visits.get(id).copied().unwrap_or(0)));
    ids.truncate(count);
    ids
}

fn visited(recents: &mut Vec<&'static str>, id: &'static str, kept: usize) {
    recents.retain(|recent| *recent != id);
    recents.insert(0, id);
    recents.truncate(kept);
}

pub fn index(panes: &[&Pane]) -> SearchIndex<Hit> {
    let mut index = SearchIndex::new();
    for pane in panes {
        index.add((pane.id, None), pane.title.clone(), &[]);
        for row in pane
            .form
            .sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .filter(|row| !row.title.is_empty())
        {
            index.add(
                (pane.id, Some(row.title.clone())),
                row.title.clone(),
                row.keywords,
            );
        }
        for topic in &pane.topics {
            index.add((pane.id, Some(topic.clone())), topic.clone(), &[]);
        }
    }
    index
}

fn sidebar_theme() -> Theme {
    Theme::tengen()
        .style(|style: SidebarStyle| SidebarStyle {
            lights_gap: SETTINGS.sidebar_search_top,
            ..style
        })
        .style(|style: SearchFieldStyle| SearchFieldStyle {
            height: SETTINGS.search_height - 2.0 * HAIRLINE,
            background: StateValue::new(ShapeStyle::Color(crate::theme::resolved().tint_part(
                ctappearance::TintPart::Controls,
                SETTINGS.search_fill[appearance_index()],
            ))),
            border: StateValue::new(ShapeStyle::Color(SETTINGS.search_rim[appearance_index()]))
                .focused(ShapeStyle::Accent),
            ..style
        })
        .style(|style: SidebarItemStyle| SidebarItemStyle {
            height: SETTINGS.sidebar_item_height,
            padding_x: SETTINGS.sidebar_item_padding_x,
            spacing: SETTINGS.sidebar_item_gap,
            ..style
        })
}

fn detail_theme() -> Theme {
    Theme::tengen()
        .style(|style: FormStyle| {
            let [_, right, bottom, left] = style.padding;
            let [_, header_right, header_bottom, header_left] = style.header_padding;
            FormStyle {
                padding: [SETTINGS.form_padding_top, right, bottom, left],
                header_padding: [
                    SETTINGS.form_header_padding_top,
                    header_right,
                    header_bottom,
                    header_left,
                ],
                header_font: ctdesign::Font {
                    weight: SETTINGS.form_header_weight,
                    ..style.header_font
                },
                detail_font: SUBHEADLINE,
                ..style
            }
        })
        .style(|style: SymbolTileStyle| SymbolTileStyle {
            size: SETTINGS.form_row_icon,
            symbol_size: SETTINGS.form_row_glyph,
            shape: Shape::RoundedRectangle {
                radius: SETTINGS.form_row_icon_radius,
                style: CornerStyle::Continuous,
            },
            ..style
        })
}

fn linked_pane(uri: &str, pane_ids: &[&'static str]) -> Option<&'static str> {
    let (_, wanted) = uri.split_once(':')?;
    pane_ids.iter().copied().find(|id| *id == wanted)
}

fn settings_file(app_id: &str) -> std::path::PathBuf {
    restoration_file(app_id, &format!("{app_id}.settings"))
}

forward_overrides!(SettingsWindow);

impl Component for SettingsWindow {
    fn render(&self) -> impl IntoElement {
        let style: SettingsWindowStyle = resolve(&self.style);
        let first = self.panes().next().map(|pane| pane.id).unwrap_or_default();
        let restoration = self.restoration;
        let saved = use_hook(|| {
            restoration
                .map(|app_id| read_toml::<Restored>(&settings_file(app_id)))
                .unwrap_or_default()
        });
        let known = |id: &String| self.panes().map(|pane| pane.id).find(|known| known == id);
        let history = use_state(|| History::new(known(&saved.pane).unwrap_or(first)));
        use_hook(|| provide_context(PageLink(history)));
        use_menu_enabled(GO_BACK.id, history.read().can_go_back());
        use_menu_enabled(GO_FORWARD.id, history.read().can_go_forward());
        let menu = use_hook(try_consume_root_context::<MenuHandle>);
        let pane_ids: Vec<&'static str> = self.panes().map(|pane| pane.id).collect();
        crate::document::use_open_url(Callback::new(move |url| {
            if let crate::document::OpenedUrl::Other(uri) = url
                && let Some(id) = linked_pane(&uri, &pane_ids)
            {
                let mut history = history;
                history.write().push(id);
            }
        }));
        let mut recents: State<Vec<&'static str>> =
            use_state(|| saved.recents.iter().filter_map(known).collect());
        let mut visits: State<HashMap<&'static str, u32>> = use_state(|| {
            saved
                .visits
                .iter()
                .filter_map(|(id, count)| Some((known(id)?, *count)))
                .collect()
        });
        use_side_effect(move || {
            let current = *history.read().current();
            visited(
                &mut recents.write(),
                current,
                SETTINGS.search_recents as usize,
            );
            *visits.write().entry(current).or_default() += 1;
        });
        let mut layout = use_state(|| saved.sidebar);
        use_side_effect(move || {
            let state = Restored {
                pane: history.read().current().to_string(),
                recents: recents.read().iter().map(|id| id.to_string()).collect(),
                visits: visits
                    .read()
                    .iter()
                    .map(|(id, count)| (id.to_string(), *count))
                    .collect(),
                sidebar: *layout.read(),
            };
            if let Some(app_id) = restoration
                && let Err(error) = write_toml(&settings_file(app_id), &state)
            {
                tracing::warn!(%error, "settings: the state was not saved");
            }
        });
        let query = use_state(String::new);
        let search_id = use_a11y();
        let searched = use_state(|| 0u32);
        use_menu_action(move |id| {
            if id == SEARCH.id {
                let mut searched = searched;
                *searched.write() += 1;
            }
        });
        use_side_effect(move || {
            if *searched.read() > 0 {
                search_id.request_focus();
            }
        });
        let mut search_focused = use_state(|| false);
        let highlighted: State<Option<Cow<'static, str>>> = use_state(|| None);
        let current = *history.read().current();
        let panes: Vec<&Pane> = self.panes().collect();
        let pane = panes.iter().find(|pane| pane.id == current).copied();

        let open = move |(id, row): Hit| {
            let (mut history, mut highlighted) = (history, highlighted);
            history.write().push(id);
            highlighted.set(row);
        };
        let typed = query.read().clone();
        let searching = !typed.trim().is_empty();
        let shown_pane = panes
            .iter()
            .find(|pane| pane.with_pages().iter().any(|page| page.id == current))
            .map_or(current, |pane| pane.id);
        let sidebar_panes: Vec<&'static str> = self.sidebar_panes().map(|pane| pane.id).collect();
        if let Some(menu) = &menu {
            let titled = self
                .sidebar_panes()
                .map(|pane| (pane.id, pane.title.clone()))
                .collect();
            menu.replace_items(SHOW_PANE, pane_items(titled, shown_pane));
        }
        let listed_panes = sidebar_panes.clone();
        use_menu_action(move |id| {
            if let Some(wanted) = id.strip_prefix(SHOW_PANE)
                && let Some(pane) = listed_panes.iter().find(|pane| **pane == wanted)
            {
                open((*pane, None));
            }
        });
        let pane_selection = Binding::new(
            move || shown_pane,
            move |id| {
                if id != shown_pane {
                    open((id, None));
                }
            },
        );
        let shown_hit = move || (current, highlighted.read().clone());
        let hit_selection = Binding::new(shown_hit, move |hit| {
            if hit != shown_hit() {
                open(hit);
            }
        });
        let item = |pane: &Pane| {
            SidebarItem::new(pane.title.clone())
                .symbol_tile(pane.symbol, pane.tint)
                .tag(pane_selection.clone(), pane.id)
                .emphasized(!*search_focused.read())
                .into_element()
        };
        let by_id = |id: &&'static str| panes.iter().find(|pane| pane.id == *id).copied();
        let hits: Vec<Hit> = if searching {
            index(&panes)
                .search(&typed)
                .into_iter()
                .map(|hit| hit.key)
                .collect()
        } else {
            Vec::new()
        };
        let results = hits.iter().filter_map(|(id, row)| {
            let pane = by_id(id)?;
            let item = match row {
                Some(row) => SidebarItem::new(row.clone()).subtitle(pane.title.clone()),
                None => SidebarItem::new(pane.title.clone()),
            };
            Some(
                item.symbol_tile(pane.symbol, pane.tint)
                    .tag(hit_selection.clone(), (*id, row.clone()))
                    .emphasized(!*search_focused.read())
                    .into_element(),
            )
        });
        let chosen = hits
            .iter()
            .position(|hit| *hit == (current, highlighted.read().clone()));
        let mut field_area = use_state(Area::default);
        let mut dismissed = use_state(|| false);
        let mut cursor = use_state(|| None::<usize>);
        let mut chosen_suggestion = use_state(|| false);
        use_side_effect(move || {
            if *chosen_suggestion.read() {
                chosen_suggestion.set(false);
                search_id.request_unfocus();
            }
        });
        let suggest = move |id: &'static str| {
            Callback::new(move |()| {
                open((id, None));
                dismissed.set(true);
                chosen_suggestion.set(true);
            })
        };
        let row = |pane: &Pane| Entry::Result {
            tile: Some((pane.symbol, pane.tint)),
            title: pane.title.clone(),
            subtitle: None,
            on_select: suggest(pane.id),
        };
        let listed = |title: Cow<'static, str>, ids: &[&'static str]| {
            let rows: Vec<Entry> = ids.iter().filter_map(by_id).map(row).collect();
            (!rows.is_empty())
                .then_some(Entry::Header(title))
                .into_iter()
                .chain(rows)
        };
        let suggestions = suggested(
            self.suggestions,
            &sidebar_panes,
            &visits.read(),
            SETTINGS.search_suggestions as usize,
        );
        let entries: Vec<Entry> = listed(text!("suggestions").into(), &suggestions)
            .chain(listed(text!("recents").into(), &recents.read()))
            .collect();
        let choices: Vec<Callback<(), ()>> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Result { on_select, .. } => Some(on_select.clone()),
                Entry::Header(_) | Entry::Separator => None,
            })
            .collect();
        let suggesting =
            *search_focused.read() && !searching && !*dismissed.read() && !choices.is_empty();
        let active = cursor.read().filter(|_| suggesting);
        use_search_popover(
            suggesting.then_some(SearchResults {
                entries,
                accent_highlight: true,
                active,
            }),
            *field_area.read(),
            &self.style,
            move || {
                let mut dismissed = dismissed;
                dismissed.set(true);
            },
        );
        let navigated = hits.clone();
        let on_navigate = move |key: NamedKey| {
            if suggesting {
                match key {
                    NamedKey::Enter => {
                        if let Some(choice) = active.and_then(|index| choices.get(index)) {
                            choice.call(());
                        }
                    }
                    key => cursor.set(moved_cursor(active, choices.len(), key)),
                }
                return;
            }
            let next = match key {
                NamedKey::Enter => chosen.or(Some(0)),
                key => moved_cursor(chosen, navigated.len(), key),
            };
            if let Some(hit) = next.and_then(|index| navigated.get(index)) {
                open(hit.clone());
            }
        };

        let search_gap = style.search_gap;
        let mut sidebar = Sidebar::new()
            .traffic_lights(true)
            .style(move |style| SidebarStyle {
                search_gap,
                ..style
            })
            .searchable(
                rect()
                    .width(Size::fill())
                    .on_global_key_down(move |event: Event<KeyboardEventData>| {
                        if event.key == Key::Named(NamedKey::Escape) && *search_focused.peek() {
                            dismissed.set(true);
                        }
                    })
                    .on_sized(move |event: Event<SizedEventData>| {
                        field_area.set_if_modified(event.area)
                    })
                    .child(
                        SearchField::new(query, text!("search"))
                            .a11y_id(search_id)
                            .on_navigate(on_navigate)
                            .on_focus_change(move |focused| {
                                search_focused.set(focused);
                                dismissed.set(false);
                                cursor.set(None);
                            }),
                    ),
            );
        if searching {
            sidebar = if hits.is_empty() {
                sidebar.child(
                    rect()
                        .width(Size::fill())
                        .padding(Gaps::new_all(SPACE_4))
                        .center()
                        .child(text(
                            text!("no-results"),
                            BODY,
                            Palette::current().secondary_label,
                        )),
                )
            } else {
                sidebar.children(results)
            };
        } else {
            if let Some((initials, name, detail)) = &self.account {
                let row = SidebarAccount::new(initials.clone(), name.clone(), detail.clone())
                    .picture(self.account_picture.clone())
                    .emphasized(!*search_focused.read());
                sidebar = sidebar.child(match &self.account_pane {
                    Some(pane) => row.tag(pane_selection.clone(), pane.id),
                    None => row,
                });
            }
            if let Some((title, count, id)) = &self.notice {
                sidebar = sidebar
                    .child(
                        SidebarItem::new(title.clone())
                            .badge(count.clone())
                            .tag(pane_selection.clone(), *id),
                    )
                    .child(rect().height(Size::px(SETTINGS.sidebar_group_gap as f32)));
            }
            for (index, group) in self.groups.iter().enumerate() {
                let items = group.panes.iter().map(item);
                sidebar = match group.title.clone() {
                    Some(title) => sidebar.child(SidebarSection::new(title).children(items)),
                    None if index > 0 => sidebar
                        .child(rect().height(Size::px(SETTINGS.sidebar_group_gap as f32)))
                        .children(items),
                    None => sidebar.children(items),
                };
            }
        }

        let (pinned, scrolling) = match pane.map(|pane| pane.form.split_pinned()) {
            Some((pinned, scrolling)) => (
                pinned.map(|form| form.key(current)),
                Some(scrolling.key(current)),
            ),
            None => (None, None),
        };
        let help = self
            .help
            .clone()
            .map(|open| HelpLink::new().on_press(move |()| open.call(current)));
        let titlebar = Titlebar::new()
            .with_sidebar(true)
            .spacing(style.toolbar_spacing)
            .title(pane.map(|pane| pane.title.clone()).unwrap_or_default())
            .left(
                rect()
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(style.navigation_spacing)
                    .maybe_child(self.sidebar_toggle.then_some(SidebarToggle))
                    .child(NavigationButtons::divided(history)),
            );
        let titlebar = pane
            .into_iter()
            .flat_map(|pane| pane.toolbar.iter().cloned())
            .fold(titlebar, Titlebar::toolbar);
        let titlebar = match pinned {
            Some(_) => titlebar.toolbar_background_visibility(Visibility::Hidden),
            None => titlebar,
        };
        let solid = pinned.is_some();
        let bar = rect().width(Size::fill()).child(HoverBand {
            titlebar: titlebar.into_element(),
            solid,
        });
        let detail = rect()
            .expanded()
            .painted(
                &Paints::current(ControlState::default()),
                &content_background(),
            )
            .child(ScrollView::new().maybe_child(
                scrolling.map(|form| form.help(help).highlighted(highlighted.read().clone())),
            ))
            .safe_area_bar(
                VerticalEdge::Top,
                match pinned {
                    Some(pinned) => pinned_band(bar.child(pinned)),
                    None => bar,
                },
            )
            .inactive_band()
            .solid(solid);

        let mut restored = saved.sidebar.unwrap_or(SidebarLayout {
            width: SETTINGS.sidebar_width as f32,
            visible: true,
        });
        if !self.sidebar_resizable {
            restored.width = SETTINGS.sidebar_width as f32;
        }
        let sidebar_theme = use_hook(sidebar_theme);
        let detail_theme = use_hook(detail_theme);
        let root = SplitView::new(
            StyleScope::new(sidebar_theme, sidebar),
            StyleScope::new(detail_theme, detail),
        )
        .sidebar_width(restored.width)
        .sidebar_visible(restored.visible)
        .resizable(self.sidebar_resizable)
        .narrow_sidebar(self.narrow_sidebar)
        .on_layout(move |sidebar| layout.set(Some(sidebar)))
        .map(self.sidebar_range, |split, (min, max)| {
            split.sidebar_range(min, max)
        });
        self.overrides.delegate(root)
    }
}

// System Settings lights its title bar while the pointer is over it in an active window: the band of a scrolled form, faded in with nothing under it to blur (docs/barrierkit/12-patterns.md).
#[derive(PartialEq)]
struct HoverBand {
    titlebar: Element,
    solid: bool,
}

impl Component for HoverBand {
    fn render(&self) -> impl IntoElement {
        let mut hovered = use_state(|| false);
        let mut frame = use_state(Area::default);
        let (target, duration) = match *hovered.read() {
            true => (1.0, SCROLL_POCKET_HOVER_IN_MS),
            false => (0.0, SCROLL_POCKET_HOVER_OUT_MS),
        };
        let progress = use_animated_opacity(
            target,
            Animation::Custom {
                duration_ms: duration.into(),
                curve: ctdesign::ease_in_ease_out,
            },
        );
        let bar = *frame.read();
        let scrolled = !self.solid
            && crate::titlebar::scroll_under(bar.max_y(), bar.min_x(), bar.max_x(), true);
        let lit = progress > 0.0
            && !scrolled
            && crate::platform::window_activated()
            && crate::glass::composed_by_compositor();
        rect()
            .width(Size::fill())
            .on_sized(move |event: Event<SizedEventData>| frame.set_if_modified(event.area))
            .on_pointer_over(move |_| hovered.set_if_modified(true))
            .on_pointer_out(move |_| hovered.set_if_modified(false))
            .maybe_child(lit.then(|| {
                let resolved = crate::theme::resolved();
                let ground = per_scheme([BG_WINDOW_LIGHT, BG_WINDOW_DARK, BG_WINDOW_DARK_TINT]);
                let (scale, offset) = crate::group::pocket_tone(resolved.scheme.is_dark());
                let tone = |level: f32| (level * scale + offset).min(1.0);
                let band = Rgba {
                    r: tone(ground.r),
                    g: tone(ground.g),
                    b: tone(ground.b),
                    a: 1.0,
                };
                let band = resolved.tint_part(ctappearance::TintPart::Window, band);
                let (line, thickness) = TitlebarStyle::line();
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .height(Size::px(bar.height()))
                    .main_align(Alignment::End)
                    .opacity(progress)
                    .background(crate::theme::color(band))
                    .child(
                        rect()
                            .width(Size::fill())
                            .height(Size::px(thickness))
                            .background(
                                Paints::current(ControlState::default())
                                    .fill(&StateValue::new(line)),
                            ),
                    )
            }))
            .child(self.titlebar.clone())
    }
}

// macOS 27's Displays: the title bar and the section under it share a band that shades down to a line, and rows scroll away behind it.
fn pinned_band(bar: Rect) -> Rect {
    let shade = ShapeStyle::Color(SETTINGS.form_pinned_shade[appearance_index()]);
    let (line, thickness) = TitlebarStyle::line();
    let state = ControlState::default();
    let paints = Paints::current(state);
    let ground = match content_background() {
        ground if *ground.resolve(state) != ShapeStyle::Clear => ground,
        _ => StateValue::new(ShapeStyle::WindowBackground),
    };
    let shaded = bar.painted(
        &paints,
        &StateValue::new(ShapeStyle::Gradient(Gradient::new(
            0.0,
            vec![(ShapeStyle::Clear, 0.0), (shade, 100.0)],
        ))),
    );
    rect()
        .width(Size::fill())
        .painted(&paints, &ground)
        .child(shaded)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(thickness))
                .background(paints.fill(&StateValue::new(line))),
        )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::views::form::Section;

    thread_local! {
        static LINK: Cell<Option<PageLink>> = const { Cell::new(None) };
    }

    #[derive(PartialEq)]
    struct MountedOn(&'static str);

    impl Component for MountedOn {
        fn render(&self) -> impl IntoElement {
            LINK.set(PageLink::current());
            label().text(format!("mounted on {}", use_hook(|| self.0)))
        }
    }

    #[test]
    fn a_page_does_not_take_the_hooks_of_the_page_shown_before_it() {
        let page = |id| {
            let form = Form::new().section(Section::new().child(MountedOn(id)));
            Pane::new(id, id, Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
        };
        let settings = move || {
            SettingsWindow::new().group(PaneGroup::new(None).pane(page("one")).pane(page("two")))
        };
        let size = Size2D::new(800.0, 600.0);
        let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
        window.sync_and_update();
        LINK.take().expect("the first page rendered").open("two");
        window.sync_and_update();
        window.sync_and_update();
        let shown = window.find(|_, element| {
            Label::try_downcast(element)
                .filter(|label| label.text.starts_with("mounted on"))
                .map(|label| label.text.to_string())
        });
        assert_eq!(shown.as_deref(), Some("mounted on two"));
    }

    #[test]
    fn the_title_bar_lights_up_only_while_the_pointer_is_over_it() {
        let page = |pinned: bool| {
            let form = Form::new().section(Section::new().child(MountedOn("row")));
            let form = match pinned {
                true => form.pinned(Section::new().header(label().text("pinned"))),
                false => form,
            };
            Pane::new("one", "one", Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
        };
        for pinned in [false, true] {
            let settings = move || {
                use_hook(|| {
                    provide_root_context(crate::platform::backdrop::BackdropSupport(true));
                });
                crate::theme::use_appearance(|config| config.reduce_transparency = false);
                SettingsWindow::new().group(PaneGroup::new(None).pane(page(pinned)))
            };
            let size = Size2D::new(800.0, 600.0);
            let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
            let band = |window: &mut TestingRunner, (x, y): (f64, f64), steps: u32| {
                window.move_cursor((x, y));
                window.poll_n(Duration::from_millis(10), steps);
                window.find(|node, element| {
                    let area = node.layout().area;
                    let opacity = Rect::try_downcast(element)?.effect.as_ref()?.opacity?;
                    (area.min_y() == 0.0 && area.max_x() == size.width).then_some((area, opacity))
                })
            };
            window.sync_and_update();
            assert_eq!(band(&mut window, (600.0, 400.0), 5), None, "over the rows");
            assert_eq!(band(&mut window, (60.0, 20.0), 5), None, "over the sidebar");
            let (area, opacity) = band(&mut window, (600.0, 20.0), 40).expect("over the bar");
            assert_eq!((area.height(), opacity), (52.0, 1.0), "the title bar alone");
            let back = f64::from(area.min_x()) + 40.0;
            assert!(
                band(&mut window, (back, 26.0), 45).is_some(),
                "over a button"
            );
            assert_eq!(band(&mut window, (600.0, 400.0), 60), None, "after leaving");
        }
    }

    #[test]
    fn a_pinned_section_keeps_its_height_and_the_rows_start_under_it() {
        let settings = || {
            let form = Form::new()
                .pinned(Section::new().header(label().text("pinned").height(Size::px(200.0))))
                .section(Section::new().header(label().text("scrolling")));
            SettingsWindow::new().group(PaneGroup::new(None).pane(Pane::new(
                "one",
                "one",
                Symbol::Gear,
                Rgba::rgb8(0, 0, 0),
                form,
            )))
        };
        let size = Size2D::new(800.0, 600.0);
        let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let area = |name: &str| {
            window
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text == name)
                        .map(|_| node.layout().area)
                })
                .expect("the section is drawn")
        };
        assert_eq!(area("pinned").height(), 200.0);
        assert!(area("scrolling").min_y() >= area("pinned").max_y());
    }

    #[test]
    fn the_help_button_under_the_last_section_calls_back_with_the_page_shown() {
        thread_local! {
            static HELPED: Cell<&'static str> = const { Cell::new("") };
        }
        let settings = || {
            let form = Form::new().section(Section::new().child(MountedOn("one")));
            SettingsWindow::new()
                .help(|id| HELPED.set(id))
                .group(PaneGroup::new(None).pane(Pane::new(
                    "one",
                    "one",
                    Symbol::Gear,
                    Rgba::rgb8(0, 0, 0),
                    form,
                )))
        };
        let size = Size2D::new(800.0, 600.0);
        let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let side = ctdesign::BUTTON.height;
        let help = window
            .find(|node, _| {
                let area = node.layout().area;
                (area.size == Size2D::new(side, side) && area.min_x() > size.width / 2.0)
                    .then_some(area)
            })
            .expect("a help button at the trailing edge");
        let center = help.center().to_f64();
        window.click_cursor((center.x, center.y));
        window.sync_and_update();
        assert_eq!(HELPED.get(), "one");
    }

    #[test]
    fn a_press_on_the_account_row_opens_its_pane() {
        let page = |id| {
            let form = Form::new().section(Section::new().child(MountedOn(id)));
            Pane::new(id, id, Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
        };
        let settings = move || {
            SettingsWindow::new()
                .account("JA", "Jane Appleseed", "Local account")
                .account_pane(page("account"))
                .group(PaneGroup::new(None).pane(page("one")))
        };
        let size = Size2D::new(800.0, 600.0);
        let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let shown = |window: &TestingRunner| {
            window.find(|_, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text.starts_with("mounted on"))
                    .map(|label| label.text.to_string())
            })
        };
        assert_eq!(shown(&window).as_deref(), Some("mounted on one"));
        let name = window
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text == "Jane Appleseed")
                    .map(|_| node.layout().area)
            })
            .expect("the account row");
        let center = name.center().to_f64();
        window.click_cursor((center.x, center.y));
        window.sync_and_update();
        window.sync_and_update();
        assert_eq!(shown(&window).as_deref(), Some("mounted on account"));
    }

    #[test]
    fn the_view_menu_lists_the_panes_by_title_whatever_the_case_and_checks_the_shown_one() {
        let panes = vec![
            ("wifi", "Wi-Fi".into()),
            ("general", "General".into()),
            ("icloud", "iCloud".into()),
            ("printers", "Impresoras".into()),
        ];
        let listed: Vec<(String, bool)> = pane_items(panes, "icloud")
            .into_iter()
            .filter_map(|item| match item {
                MenuItem::Action { id, check, .. } => {
                    Some((id, check == CheckState::Checkbox(true)))
                }
                _ => None,
            })
            .collect();
        let expected = [
            ("settings-pane:general", false),
            ("settings-pane:icloud", true),
            ("settings-pane:printers", false),
            ("settings-pane:wifi", false),
        ];
        assert_eq!(
            listed,
            expected.map(|(id, checked)| (id.to_owned(), checked))
        );
    }

    #[test]
    fn suggestions_are_the_most_visited_panes_and_the_apps_own_picks_lead_among_equals() {
        let panes = ["wifi", "bluetooth", "network", "vpn", "energy"];
        let none = HashMap::new();
        assert_eq!(
            suggested(&["energy", "sound"], &panes, &none, 3),
            ["energy", "wifi", "bluetooth"]
        );
        let visits = HashMap::from([("vpn", 5), ("network", 2), ("energy", 2)]);
        assert_eq!(
            suggested(&["energy"], &panes, &visits, 4),
            ["vpn", "energy", "network", "wifi"]
        );
    }

    #[test]
    fn a_visited_pane_moves_to_the_front_of_the_recents_once_and_the_oldest_fall_off() {
        let mut recents = vec!["wifi", "bluetooth", "vpn"];
        visited(&mut recents, "vpn", 3);
        assert_eq!(recents, ["vpn", "wifi", "bluetooth"]);
        visited(&mut recents, "energy", 3);
        assert_eq!(recents, ["energy", "vpn", "wifi"]);
        visited(&mut recents, "energy", 3);
        assert_eq!(recents, ["energy", "vpn", "wifi"]);
    }

    #[test]
    fn a_settings_address_opens_the_pane_named_after_its_scheme() {
        let panes = ["wifi", "bluetooth"];
        assert_eq!(
            linked_pane("x-malaysia-settings:bluetooth", &panes),
            Some("bluetooth")
        );
        assert_eq!(linked_pane("x-malaysia-settings:sound", &panes), None);
        assert_eq!(linked_pane("wifi", &panes), None);
    }
}
