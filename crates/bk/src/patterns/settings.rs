use crate::elements::{Overrides, forward_overrides};
use crate::scroll::ScrollView;
use ctdesign::{Rgba, SETTINGS};
use freya_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

use crate::app::{defaults::restoration_file, read_toml, write_toml};
use crate::controlled::use_mirror;
use crate::controls::SearchField;
use crate::sidebar::{Sidebar, SidebarAccount, SidebarItem, SidebarSection};
use crate::styles::{SettingsWindowStyle, Theme, resolve};
use crate::symbol::Symbol;
use crate::titlebar::Titlebar;
use crate::views::form::Form;
use crate::views::navigation::{History, NavigationButtons};
use crate::views::search::SearchIndex;
use crate::views::split::{NarrowSidebar, SidebarLayout, SidebarToggle, SplitView};

use super::search_popover::{Entry, SearchResults, moved_cursor, use_search_popover};
use crate::i18n::text;

const RECENTS: usize = 3;

#[derive(Clone, PartialEq)]
pub struct Pane {
    pub id: &'static str,
    pub title: Cow<'static, str>,
    symbol: Symbol,
    tint: Rgba,
    form: Form,
    pages: Vec<Pane>,
}

#[derive(Clone, Copy)]
pub(crate) struct PageLink(State<History<&'static str>>);

impl PageLink {
    pub(crate) fn current() -> Option<Self> {
        try_consume_context()
    }

    pub(crate) fn open(self, id: &'static str) {
        let mut history = self.0;
        history.write().push(id);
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
            pages: Vec::new(),
        }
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
    groups: Vec<PaneGroup>,
    suggestions: Option<&'static [&'static str]>,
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
            groups: Vec::new(),
            suggestions: None,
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

    pub fn suggestions(mut self, pane_ids: &'static [&'static str]) -> Self {
        self.suggestions = Some(pane_ids);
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

    fn panes(&self) -> impl Iterator<Item = &Pane> {
        self.groups
            .iter()
            .flat_map(|group| group.panes.iter())
            .flat_map(Pane::with_pages)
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
    sidebar: Option<SidebarLayout>,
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
        {
            index.add(
                (pane.id, Some(row.title.clone())),
                row.title.clone(),
                row.keywords,
            );
        }
    }
    index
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
        let recents: State<Vec<&'static str>> =
            use_state(|| saved.recents.iter().filter_map(known).collect());
        let mut layout = use_state(|| saved.sidebar);
        use_side_effect(move || {
            let state = Restored {
                pane: history.read().current().to_string(),
                recents: recents.read().iter().map(|id| id.to_string()).collect(),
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
        let mut search_focused = use_state(|| false);
        let mut field_area = use_state(Area::default);
        let mut chosen = use_state(|| false);
        use_side_effect(move || {
            if *chosen.read() {
                chosen.set(false);
                search_id.request_unfocus();
            }
        });
        let mut dismissed_at: State<Option<String>> = use_state(|| None);
        let mut cursor: State<Option<(String, usize)>> = use_state(|| None);
        let mut highlighted: State<Option<Cow<'static, str>>> = use_state(|| None);
        let current = *history.read().current();
        let panes: Vec<&Pane> = self.panes().collect();
        let pane = panes.iter().find(|pane| pane.id == current).copied();

        let open = move |id: &'static str, row: Option<Cow<'static, str>>| {
            let mut history = history;
            let mut recents = recents;
            Callback::new(move |_| {
                history.write().push(id);
                highlighted.set(row.clone());
                dismissed_at.set(Some(query.peek().clone()));
                chosen.set(true);
                let mut recents = recents.write();
                recents.retain(|recent| *recent != id);
                recents.insert(0, id);
                recents.truncate(RECENTS);
            })
        };
        let text = query.read().clone();
        let dismissed = dismissed_at.read().as_ref() == Some(&text);
        let searching = *search_focused.read() && !dismissed;
        let shown_pane = panes
            .iter()
            .find(|pane| pane.with_pages().iter().any(|page| page.id == current))
            .map_or(current, |pane| pane.id);
        let shown_pane = use_mirror(shown_pane, move |id| open(id, None).call(()));
        let item = |pane: &Pane| {
            SidebarItem::new(pane.title.clone())
                .symbol_tile(pane.symbol, pane.tint)
                .tag(shown_pane, pane.id)
                .emphasized(!searching)
                .into_element()
        };
        let result =
            |pane: &Pane, title: Cow<'static, str>, row: Option<Cow<'static, str>>| Entry::Result {
                tile: Some((pane.symbol, pane.tint)),
                title,
                subtitle: row.as_ref().map(|_| pane.title.clone()),
                on_select: open(pane.id, row),
            };
        let by_id = |id: &&'static str| panes.iter().find(|pane| pane.id == *id).copied();

        let mut entries = Vec::new();
        if !text.trim().is_empty() {
            let hits = index(&panes).search(&text);
            if hits.is_empty() {
                entries.push(Entry::Header(text!("no-results").into()));
            }
            for hit in hits {
                let (id, row) = hit.key;
                if let Some(pane) = by_id(&id) {
                    entries.push(result(pane, hit.title, row));
                }
            }
        } else if let Some(suggestions) = self.suggestions {
            entries.push(Entry::Header(text!("suggestions").into()));
            entries.extend(
                suggestions
                    .iter()
                    .filter_map(by_id)
                    .map(|pane| result(pane, pane.title.clone(), None)),
            );
            let recent: Vec<Entry> = recents
                .read()
                .iter()
                .filter_map(by_id)
                .map(|pane| result(pane, pane.title.clone(), None))
                .collect();
            if !recent.is_empty() {
                entries.push(Entry::Header(text!("recents").into()));
                entries.extend(recent);
            }
        }
        let popover_open = *search_focused.read() && !dismissed && !entries.is_empty();
        let choices: Vec<Callback<(), ()>> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Result { on_select, .. } => Some(on_select.clone()),
                Entry::Header(_) | Entry::Separator => None,
            })
            .collect();
        let active = cursor
            .read()
            .as_ref()
            .filter(|(at, _)| *at == text)
            .map(|(_, index)| *index);
        let typed = text.clone();
        let on_navigate = move |key: NamedKey| {
            if !popover_open {
                return;
            }
            let next = match key {
                NamedKey::ArrowDown | NamedKey::ArrowUp => moved_cursor(active, choices.len(), key),
                NamedKey::Enter => {
                    if let Some(choice) = active.and_then(|i| choices.get(i)) {
                        choice.call(());
                    }
                    return;
                }
                _ => return,
            };
            cursor.set(next.map(|index| (typed.clone(), index)));
        };
        use_search_popover(
            popover_open.then(|| SearchResults {
                entries,
                accent_highlight: text.trim().is_empty(),
                active,
            }),
            *field_area.read(),
            &self.style,
            move || {
                let mut dismissed_at = dismissed_at;
                dismissed_at.set(Some(query.peek().clone()));
            },
        );

        let mut sidebar = Sidebar::new().traffic_lights(true).child(
            rect()
                .width(Size::fill())
                .margin(Gaps::new(0.0, 0.0, style.search_gap, 0.0))
                .on_sized(move |event: Event<SizedEventData>| {
                    field_area.set_if_modified(event.area)
                })
                .child(
                    SearchField::new(query, text!("search"))
                        .a11y_id(search_id)
                        .on_navigate(on_navigate)
                        .on_focus_change(move |focused| {
                            search_focused.set(focused);
                            if focused {
                                dismissed_at.set(None);
                            }
                        }),
                ),
        );
        if let Some((initials, name, detail)) = &self.account {
            sidebar = sidebar.child(SidebarAccount::new(
                initials.clone(),
                name.clone(),
                detail.clone(),
            ));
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

        let (pinned, scrolling) = match pane.map(|pane| pane.form.split_pinned()) {
            Some((pinned, scrolling)) => (pinned, Some(scrolling)),
            None => (None, None),
        };
        let detail =
            rect()
                .expanded()
                .direction(Direction::Vertical)
                .child(
                    Titlebar::new()
                        .with_sidebar(true)
                        .spacing(style.toolbar_spacing)
                        .title(pane.map(|pane| pane.title.clone()).unwrap_or_default())
                        .left(
                            rect()
                                .direction(Direction::Horizontal)
                                .cross_align(Alignment::Center)
                                .spacing(style.navigation_spacing)
                                .maybe_child(self.sidebar_toggle.then_some(SidebarToggle))
                                .child(NavigationButtons::new(history)),
                        ),
                )
                .maybe_child(pinned)
                .child(ScrollView::new().top_line(true).maybe_child(
                    scrolling.map(|form| form.highlighted(highlighted.read().clone())),
                ));

        let restored = saved.sidebar.unwrap_or(SidebarLayout {
            width: SETTINGS.sidebar_width as f32,
            visible: true,
        });
        let root = SplitView::new(sidebar, detail)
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
