use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use ctdesign::{ControlSize, MENU_POPOVER, Rgba};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

use crate::accessibility::AccessibilityModifiers;
use crate::binding::Binding;
use crate::choices::Choice;
use crate::controls::{dimmed, opacity_when, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_disabled;
use crate::interaction::{control_state, use_interaction};
use crate::menu::{CheckState, MenuDelegate, MenuIcon, MenuItem, MenuView};
use crate::platform::{
    PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupId, PopupSpec, Popups,
};
use crate::style::with_font;
use crate::styles::Painted;
use crate::styles::{LayoutDirection, Paints, PopUpButtonStyle, Theme, resolve};
use crate::symbol::{
    Image, ImageScale, Symbol, SymbolWeight, SystemLook, control_symbol, stroked_symbol,
};

#[derive(PartialEq)]
pub struct PopUpButton {
    label: Cow<'static, str>,
    items: Vec<(Cow<'static, str>, Option<MenuIcon>)>,
    section_headers: Vec<(usize, Cow<'static, str>)>,
    separators: Vec<usize>,
    disabled_items: Vec<usize>,
    selected: Binding<usize>,
    pulls_down: bool,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl PopUpButton {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: impl Into<Binding<usize>>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            section_headers: Vec::new(),
            separators: Vec::new(),
            disabled_items: Vec::new(),
            selected: selection.into(),
            pulls_down: false,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(PopUpButtonStyle) -> PopUpButtonStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: PopUpButtonStyle| style.sized(size))
    }

    pub fn item(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.items.push((label.into(), None));
        self
    }

    pub fn icon_item(mut self, label: impl Into<Cow<'static, str>>, icon: MenuIcon) -> Self {
        self.items.push((label.into(), Some(icon)));
        self
    }

    /// An item drawn dimmed that cannot be chosen, as an `NSMenuItem` whose `isEnabled` is false.
    pub fn disabled_item(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.disabled_items.push(self.items.len());
        self.item(label)
    }

    pub fn section_header(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.section_headers.push((self.items.len(), title.into()));
        self
    }

    pub fn separator(mut self) -> Self {
        self.separators.push(self.items.len());
        self
    }

    pub fn pulls_down(mut self, pulls_down: bool) -> Self {
        self.pulls_down = pulls_down;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(PopUpButton);

impl Component for PopUpButton {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: PopUpButtonStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let choice = Choice(self.selected.clone());
        let mut area = use_state(Area::default);
        let pulls_down = self.pulls_down;
        let current = if pulls_down {
            0
        } else {
            (0..self.items.len()).find(|&i| choice.is(i)).unwrap_or(0)
        };
        let items = self.items.clone();
        let section_headers = self.section_headers.clone();
        let separators = self.separators.clone();
        let disabled_items = self.disabled_items.clone();
        let size = style.indicator_size;
        let leading_padding = style.leading_padding;
        let indicator_radius =
            style
                .indicator_shape
                .corner_radius(size, size, LayoutDirection::LeftToRight);
        let radius =
            style
                .shape
                .corner_radius(style.height, style.height, LayoutDirection::LeftToRight);
        let indicator = rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(indicator_radius)
            .padding(Gaps::new(
                if pulls_down {
                    2.0 * style.pulldown_chevron.1
                } else {
                    0.0
                },
                0.0,
                0.0,
                0.0,
            ))
            .center()
            .painted(&paints, &style.indicator)
            .bordered(&paints, style.indicator_border.as_ref())
            .child(if pulls_down {
                stroked_symbol(
                    Symbol::ChevronDown,
                    style.pulldown_chevron.0,
                    style.chevron_stroke,
                    paints.color(style.chevron.resolve(state)),
                )
                .into_element()
            } else {
                // AppKit draws a pop-up's arrows at the control's font size, semibold, small (Finder, macOS 27).
                let look = SystemLook {
                    points: style.font.size as f32,
                    weight: SymbolWeight::Semibold,
                    scale: ImageScale::Small,
                };
                control_symbol(
                    Symbol::ChevronUpDown,
                    style.chevron_size,
                    style.chevron_stroke,
                    paints.color(style.chevron.resolve(state)),
                    look,
                )
            });

        let reserved = style.gap + size;
        let button = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::ComboBox)
            .a11y_alt(&*self.label)
            .map(
                self.items.get(current).filter(|_| !pulls_down),
                |el, item| el.accessibility_value(&*item.0),
            )
            .height(Size::px(style.height))
            .padding(Gaps::new(0.0, style.trailing_padding, 0.0, leading_padding))
            .corner_radius(radius)
            .painted(&paints, &style.background)
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .main_align(Alignment::SpaceBetween)
            .spacing(style.gap)
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .maybe(!disabled, |button| {
                button.on_press(move |_| {
                    let mut content = *area.read();
                    content.origin.x += leading_padding;
                    // A disabled item has no select callback, so the menu draws it dimmed.
                    let selects = (0..items.len())
                        .map(|i| (!disabled_items.contains(&i)).then(|| choice.select(i)))
                        .collect();
                    open_menu(
                        &items,
                        &section_headers,
                        &separators,
                        current,
                        content,
                        selects,
                        pulls_down,
                    )
                })
            })
            .child(
                // AppKit keeps a pop-up's arrows at the bezel's trailing edge when it is wider than its title,
                // and truncates the title at its tail when the bezel is narrower.
                rect()
                    .max_width(Size::func_data(
                        move |space| Some(space.available_parent - reserved),
                        &reserved.to_bits(),
                    ))
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(style.gap)
                    .maybe_child(
                        self.items
                            .get(current)
                            .and_then(|item| item.1.clone())
                            .and_then(|icon| {
                                button_icon(
                                    icon,
                                    style.icon_size,
                                    paints.color(style.label.resolve(state)),
                                )
                            }),
                    )
                    .child(
                        with_font(
                            label().text(
                                self.items
                                    .get(current)
                                    .map(|item| item.0.clone())
                                    .unwrap_or_default(),
                            ),
                            style.font,
                        )
                        .max_lines(1)
                        .text_overflow(TextOverflow::Ellipsis)
                        .margin(Gaps::new(0.0, 0.0, 2.0 * style.label_lift, 0.0))
                        .color(paints.fill(&style.label)),
                    ),
            )
            .child(shadowed(indicator, &style.indicator_shadows));
        let opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);
        let root = interaction.focus_ring(dimmed(button, opacity), radius.top_left());
        self.overrides.apply(root)
    }
}

fn button_icon(icon: MenuIcon, size: f32, ink: Rgba) -> Option<Element> {
    let side = Size::px(size);
    let width = Size::px(size * crate::menu::icon_aspect(&icon));
    match icon {
        MenuIcon::Svg(svg) => Some(
            crate::symbol::svg_viewer(svg.as_bytes().to_vec())
                .width(width)
                .height(side)
                .into_element(),
        ),
        MenuIcon::Swatch(fill) => Some(
            rect()
                .width(side.clone())
                .height(side)
                .corner_radius(size / 2.0)
                .background(crate::theme::color(fill))
                .into_element(),
        ),
        MenuIcon::System(glyph) => Some(Image::system(glyph).size(size).color(ink).into_element()),
        MenuIcon::Image(bytes) => Some(Image::data(bytes).size(size).into_element()),
    }
}

fn open_menu(
    items: &[(Cow<'static, str>, Option<MenuIcon>)],
    section_headers: &[(usize, Cow<'static, str>)],
    separators: &[usize],
    current: usize,
    area: Area,
    selects: Vec<Option<Callback<(), ()>>>,
    pulls_down: bool,
) {
    let mut entries = Vec::new();
    let mut current_entry = 0;
    for (index, (label, icon)) in items.iter().enumerate() {
        if pulls_down && index == 0 {
            continue;
        }
        if separators.contains(&index) {
            entries.push(MenuItem::Separator);
        }
        for (_, title) in section_headers.iter().filter(|(at, _)| *at == index) {
            if !entries.is_empty() {
                entries.push(MenuItem::Separator);
            }
            entries.push(MenuItem::header(title.clone()));
        }
        if index == current {
            current_entry = entries.len();
        }
        entries.push(
            MenuItem::action(index.to_string(), label.clone())
                .with_check(CheckState::Checkbox(!pulls_down && index == current))
                .with_enabled(selects.get(index).is_some_and(Option::is_some))
                .with_icon(icon.clone()),
        );
    }
    open_popover_menu(
        entries,
        if pulls_down {
            PopupAnchor::BottomLeft
        } else {
            PopupAnchor::TopLeft
        },
        crate::platform::anchor_rect(area),
        (!pulls_down).then_some(current_entry),
        move |id| {
            if let Some(Some(select)) = id.parse::<usize>().ok().and_then(|i| selects.get(i)) {
                select.call(());
            }
        },
    );
}

pub(crate) fn open_popover_menu(
    entries: Vec<MenuItem>,
    anchor: PopupAnchor,
    anchor_rect: (i32, i32, u32, u32),
    over: Option<usize>,
    on_activate: impl Fn(String) + 'static,
) {
    open_popover_menu_closing(entries, anchor, anchor_rect, over, on_activate, None, None);
}

/// As `open_popover_menu`, calling `on_dismissed` once the menu closes, chosen from or dismissed.
pub(crate) fn open_popover_menu_closing(
    entries: Vec<MenuItem>,
    anchor: PopupAnchor,
    anchor_rect: (i32, i32, u32, u32),
    over: Option<usize>,
    on_activate: impl Fn(String) + 'static,
    on_dismissed: Option<Rc<dyn Fn()>>,
    delegate: Option<MenuDelegate>,
) -> PopupId {
    // The compositor draws its glass under a kit client's menus (Malaysia ADR 0071), in a window too.
    let palette = crate::theme::over_glass(crate::styles::popover_style());
    let size = MenuView::preferred_size(&entries, palette);
    let offset = over.map_or((0, 0), |index| {
        let above: f32 = entries[..index]
            .iter()
            .map(|item| item.height(palette))
            .sum();
        let inset =
            MENU_POPOVER.padding + crate::menu::last_leading_column_inset(&entries, palette);
        (
            -(inset.round() as i32),
            -((MENU_POPOVER.padding + above).round() as i32),
        )
    });
    let popups = Popups::get();
    let root = Rc::new(Cell::new(None));
    let close_root = {
        let (popups, root) = (popups.clone(), root.clone());
        move || {
            if let Some(id) = root.get() {
                popups.close(id);
            }
        }
    };
    let mut view = MenuView::new(entries, on_activate, close_root)
        .with_popover_metrics()
        .style(crate::theme::over_glass)
        .reveal(over);
    let spec = PopupSpec {
        anchor_rect,
        anchor,
        // A menu anchored at a frame's bottom centre hangs centred under it; any other from the frame's corner.
        gravity: match anchor {
            PopupAnchor::Bottom => PopupGravity::Bottom,
            _ => PopupGravity::BottomRight,
        },
        offset,
        size: (size.0.ceil() as u32, size.1.ceil() as u32),
        constraint_adjustment: PopupConstraintAdjustment {
            flip_x: true,
            flip_y: over.is_none(),
            slide_x: true,
            slide_y: true,
            resize_y: true,
        },
        grab: true,
        sheet: false,
        control_center: false,
        search_suggestions: false,
        on_dismissed,
        turn: 0.0,
    };
    if let Some(delegate) = delegate {
        view = view.with_delegate(delegate).with_popup_spec(spec.clone());
    }
    let id = popups.open(spec, AppComponent::new(view));
    root.set(Some(id));
    id
}
