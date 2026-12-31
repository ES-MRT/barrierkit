use ctdesign::{ControlSize, Rgba, SEARCH_FIELD};
use freya_components::input::{Input, InputColorsThemePartial, InputLayoutThemePartial};
use freya_components::scrollviews::ScrollView;
use freya_components::theming::macros::Preference;
use freya_core::current_context::CurrentContext;
use freya_core::element::EventHandlerType;
use freya_core::elements::paragraph::ParagraphElement;
use freya_core::elements::rect::RectElement;
use freya_core::events::name::EventName;
use freya_core::prelude::*;
use freya_edit::UseEditable;
use std::any::Any;
use std::borrow::Cow;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size};
use zeroize::Zeroizing;

use crate::accessibility::AccessibilityModifiers;
use crate::caret::{BlinkingCaret, Caret, Place, faded, use_caret_opacity};
use crate::context_menu::{Spelling, edit_menu};
use crate::controls::{InFormRow, dimmed, outer_hairline};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::{use_disabled, use_environment};
use crate::focus::use_focus_target;
use crate::i18n::text;
use crate::interaction::{
    closing_ring, control_state, use_interaction, use_ring_progress, window_shows_focus,
};
use crate::layout::ambient;
use crate::password::PasswordField;
use crate::platform::{EditShortcut, KitSender};
use crate::spelling::{InputParagraphs, Squiggles, char_index, use_misspellings};
use crate::style::text_style;
use crate::styles::{
    ControlState, ControlStyle, Painted, Paints, SearchFieldStyle, SecureFieldStyle, Shape,
    ShapeStyle, StateValue, TextFieldStyle, Theme, TokenFieldStyle, resolve, resolve_from,
};
use crate::symbol::{Symbol, stroked_symbol};
use crate::text_editor::{compose, group_typing, replace_text, sync_selection};
use crate::text_selection::highlight_color;
use crate::theme::color;

#[derive(Clone, PartialEq)]
pub struct SecureField {
    field: State<PasswordField>,
    title: Cow<'static, str>,
    prompt: Option<Cow<'static, str>>,
    width: Size,
    auto_focus: bool,
    revealed: bool,
    disabled: bool,
    on_submit: Option<Callback<Zeroizing<String>, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl SecureField {
    pub fn new(field: State<PasswordField>, title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            field,
            title: title.into(),
            prompt: None,
            width: Size::fill(),
            auto_focus: false,
            revealed: false,
            disabled: false,
            on_submit: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// The help text of the empty field, in place of the title; an empty one shows none.
    pub fn prompt(mut self, prompt: impl Into<Cow<'static, str>>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SecureFieldStyle) -> SecureFieldStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn on_submit(mut self, callback: impl Into<Callback<Zeroizing<String>, ()>>) -> Self {
        self.on_submit = Some(callback.into());
        self
    }
}

forward_overrides!(SecureField);

impl Component for SecureField {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let field_style: TextFieldStyle = resolve(&self.style);
        let style: SecureFieldStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let help = help_text(self.title.clone(), self.prompt.clone());
        let mut field = self.field;
        let on_submit = self.on_submit.clone();
        let shown = if self.revealed {
            field.read().revealed()
        } else {
            field.read().masked()
        };
        let height = field_style.height;
        let margin_y = (height - field_style.font.line_height as f32) / 2.0;
        let ink = paints.color(field_style.text.resolve(state));
        let radius = field_style.shape.corner_radius(height, height, ambient());
        // A text field shows that it takes the keys however it got them, as AppKit's does.
        let focused = interaction.focused() && window_shows_focus();
        let typed = shown.chars().count();
        let accent = color(paints.color(&ShapeStyle::Accent));
        let caret_color = faded(accent, use_caret_opacity(focused.then_some(typed)));
        let (dot, pitch) = style.dot;
        let (inset, drop) = style.dot_offset;
        let caret_offset = match typed == 0 || self.revealed {
            true => -style.caret / 2.0,
            false => pitch - dot - inset,
        };
        // It takes no width, so the text stays in place when the focus comes.
        let caret = focused.then(|| {
            rect().width(Size::px(0.0)).height(Size::fill()).child(
                rect()
                    .width(Size::px(style.caret))
                    .height(Size::fill())
                    .corner_radius(style.caret / 2.0)
                    .offset_x(caret_offset)
                    .background(caret_color),
            )
        });
        let align = match field_style.text_align {
            TextAlign::Center => Alignment::Center,
            TextAlign::End | TextAlign::Right => Alignment::End,
            _ => Alignment::Start,
        };
        // Without a text the caret stands where one would start, over the help text.
        let caret = match typed {
            0 => caret.map(|caret| {
                rect()
                    .position(Position::new_absolute())
                    .layer(Layer::Relative(1))
                    .width(Size::percent(100.0))
                    .height(Size::fill())
                    .direction(Direction::Horizontal)
                    .main_align(align.clone())
                    .child(caret)
            }),
            _ => caret,
        };
        let element = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::PasswordInput)
            .accessibility_label(&*self.title)
            .a11y_auto_focus(self.auto_focus)
            .maybe(!disabled, |el| el.cursor(CursorIcon::Text))
            .width(self.width.clone())
            .height(Size::px(height))
            .padding(Gaps::new(
                margin_y,
                field_style.padding_x,
                margin_y,
                field_style.padding_x,
            ))
            .corner_radius(radius)
            .painted(&paints, &field_style.background)
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let unhandled_return =
                    on_submit.is_none() && event.key == Key::Named(NamedKey::Enter);
                if disabled || unhandled_return {
                    return;
                }
                let secret = field.write().handle_key(&event.key, event.modifiers);
                if let Some(secret) = secret {
                    event.prevent_default();
                    if let Some(callback) = &on_submit {
                        callback.call(secret);
                    }
                }
            })
            .direction(Direction::Horizontal)
            .main_align(align)
            .child(if typed == 0 {
                let ink = paints.color(field_style.placeholder.resolve(state));
                crate::style::text(help, field_style.font, ink).into_element()
            } else if self.revealed {
                crate::style::text(shown, field_style.font, ink).into_element()
            } else {
                rect()
                    .height(Size::px(field_style.font.line_height as f32))
                    .padding(Gaps::new(0.0, 0.0, 0.0, inset))
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(pitch - dot)
                    .offset_y(drop)
                    .children(shown.chars().map(|_| {
                        rect()
                            .width(Size::px(dot))
                            .height(Size::px(dot))
                            .corner_radius(dot / 2.0)
                            .background(color(ink))
                            .into_element()
                    }))
                    .into_element()
            })
            .maybe_child(caret)
            .with(|el| field_border(el, &field_style.border, state, &paints));
        self.overrides.apply(dimmed(element, field_style.opacity))
    }
}

#[derive(PartialEq)]
pub struct TextField {
    value: State<String>,
    title: Cow<'static, str>,
    prompt: Option<Cow<'static, str>>,
    width: Size,
    auto_focus: bool,
    autocorrection_disabled: bool,
    disabled: bool,
    on_submit: Option<Callback<String, ()>>,
    on_navigate: Option<Callback<NamedKey, ()>>,
    selection: Option<State<Range<usize>>>,
    style: Theme,
    overrides: Overrides,
}

impl TextField {
    pub fn new(value: State<String>, title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            value,
            title: title.into(),
            prompt: None,
            width: Size::fill(),
            auto_focus: false,
            autocorrection_disabled: false,
            disabled: false,
            on_submit: None,
            on_navigate: None,
            selection: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// The help text of the empty field, in place of the title; an empty one shows none.
    pub fn prompt(mut self, prompt: impl Into<Cow<'static, str>>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: TextFieldStyle| style.sized(size))
    }

    pub fn autocorrection_disabled(mut self, disabled: bool) -> Self {
        self.autocorrection_disabled = disabled;
        self
    }

    pub fn on_submit(mut self, callback: impl Into<Callback<String, ()>>) -> Self {
        self.on_submit = Some(callback.into());
        self
    }

    pub fn on_navigate(mut self, callback: impl Into<Callback<NamedKey, ()>>) -> Self {
        self.on_navigate = Some(callback.into());
        self
    }

    /// SwiftUI's `TextField(text:selection:)`: the selected character range, empty for the caret, kept in step
    /// both ways; the app sets it to place the caret.
    pub fn selection(mut self, selection: State<Range<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }

    pub fn style(mut self, restyle: impl Fn(TextFieldStyle) -> TextFieldStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }
}

forward_overrides!(TextField);

impl Component for TextField {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TextFieldStyle = resolve(&self.style);
        let field = use_hook(AccessibilityId::new_unique);
        crate::accessibility::use_settable_value(field, self.value);
        let editor = use_state(|| None);
        crate::text_replacement::use_text_replacement(self.value, editor);
        let (state, _, mut hovered) = use_field_state(field, self.disabled);
        let disabled = state.disabled;
        let paints = Paints::current(state);
        let ink = |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(state));
        let margin_y = (style.height - style.font.line_height as f32) / 2.0;
        let radius = style
            .shape
            .corner_radius(style.height, style.height, ambient());
        let help = help_text(self.title.clone(), self.prompt.clone());
        let input = input(
            self.value,
            help.clone(),
            [ink(&style.text), ink(&style.placeholder)],
            radius,
            Gaps::new(margin_y, style.padding_x, margin_y, style.padding_x),
        )
        .height(Size::px(style.height))
        .text_align(style.text_align)
        .enabled(!disabled)
        .auto_focus(self.auto_focus)
        .map(self.on_submit.clone(), |input, on_submit| {
            input.on_submit(move |text: String| on_submit.call(text))
        })
        .map(self.on_navigate.clone(), |input, on_navigate| {
            input.on_pre_key_down(move |event: Event<KeyboardEventData>| match &event.key {
                Key::Named(
                    key @ (NamedKey::ArrowUp
                    | NamedKey::ArrowDown
                    | NamedKey::PageUp
                    | NamedKey::PageDown),
                ) => {
                    event.stop_propagation();
                    event.prevent_default();
                    on_navigate.call(*key);
                    false
                }
                _ => default_pre_key(&event),
            })
        });
        let mut index = use_state(|| None);
        let holder = use_state(ParagraphHolder::default);
        let padding_x = style.padding_x;
        let text_left = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(padding_x)));
        let left = text_left.clone();
        let value = self.value;
        let checked = !self.autocorrection_disabled && !disabled;
        let ranges = use_misspellings(value, checked);
        let root = edit_menu(
            dimmed(
                text_style(rect().width(self.width.clone()), style.font),
                style.opacity,
            ),
            field,
            true,
            (true, true),
            checked.then(|| Spelling {
                value,
                index,
                replace: Callback::new(move |(word, guess): (Range<usize>, String)| {
                    if let Some(editable) = *editor.peek() {
                        replace_text(editable, value, word, &guess);
                    }
                }),
            }),
        )
        .child(
            rect()
                .width(Size::fill())
                .corner_radius(radius)
                .background(color(ink(&style.background)))
                .with(|el| field_border(el, &style.border, state, &paints))
                .on_pointer_over(move |_| hovered.set_if_modified(true))
                .on_pointer_out(move |_| hovered.set_if_modified(false))
                .on_secondary_down(move |event: Event<PressEventData>| {
                    if let (PressEventData::Mouse(mouse), Some(inner)) =
                        (event.data(), holder.peek().0.borrow().as_ref())
                    {
                        let x = (mouse.element_location.x as f32 - left.get())
                            * inner.scale_factor as f32;
                        let position = inner
                            .paragraph
                            .get_glyph_position_at_coordinate((x, 0.0))
                            .position;
                        index.set(Some(char_index(&value.peek(), position.max(0) as usize)));
                    }
                })
                .child(FieldInput(
                    input.a11y_id(field),
                    self.value,
                    self.selection,
                    Some(editor),
                ))
                .maybe_child((!ranges.is_empty()).then(|| {
                    crate::glass::leaf(Squiggles {
                        holder: holder.read().clone(),
                        input: try_consume_root_context::<InputParagraphs>().map(|inputs| {
                            inputs.watch(field);
                            (field, inputs)
                        }),
                        text_left,
                        ranges,
                        color: ink(&style.misspelling),
                        offset: (0.0, 0.0),
                        layout: crate::glass::layout(
                            Size::fill(),
                            Size::px(style.height),
                            Position::new_absolute(),
                        ),
                    })
                })),
        );
        let root = root.accessibility_label(&*self.title).a11y_builder(|node| {
            crate::accessibility::mark_field(node, &help, !self.value.read().is_empty())
        });
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct SearchField {
    value: State<String>,
    placeholder: Cow<'static, str>,
    width: Size,
    auto_focus: bool,
    on_focus_change: Option<Callback<bool, ()>>,
    on_navigate: Option<Callback<NamedKey, ()>>,
    tab_navigates: bool,
    a11y_id: Option<AccessibilityId>,
    tokens: Option<State<Vec<String>>>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl SearchField {
    pub fn tokens(mut self, tokens: State<Vec<String>>) -> Self {
        self.tokens = Some(tokens);
        self
    }

    pub fn new(value: State<String>, placeholder: impl Into<Cow<'static, str>>) -> Self {
        Self {
            value,
            placeholder: placeholder.into(),
            width: Size::fill(),
            auto_focus: false,
            on_focus_change: None,
            on_navigate: None,
            tab_navigates: false,
            a11y_id: None,
            tokens: None,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: SearchFieldStyle| style.sized(size))
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SearchFieldStyle) -> SearchFieldStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn a11y_id(mut self, a11y_id: AccessibilityId) -> Self {
        self.a11y_id = Some(a11y_id);
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn on_focus_change(mut self, callback: impl Into<Callback<bool, ()>>) -> Self {
        self.on_focus_change = Some(callback.into());
        self
    }

    pub fn on_navigate(mut self, callback: impl Into<Callback<NamedKey, ()>>) -> Self {
        self.on_navigate = Some(callback.into());
        self
    }

    /// `on_navigate` also receives Tab and ⇧Tab, as a path field that completes, and the focus stays.
    pub fn tab_navigates(mut self, navigates: bool) -> Self {
        self.tab_navigates = navigates;
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }
}

forward_overrides!(SearchField);

impl Component for SearchField {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let pinned = use_environment::<crate::sidebar::PinnedSearch>().0;
        let mut base = SearchFieldStyle::tengen();
        if pinned {
            base = base.measured(SEARCH_FIELD.sidebar);
        }
        let mut style = resolve_from(base, &self.style);
        let mut width = use_state(|| 0.0f32);
        let on_glass = pinned && crate::glass::native_glass();
        if on_glass {
            style.background = StateValue::new(ShapeStyle::Clear);
            style.border = StateValue::new(ShapeStyle::Clear).focused(ShapeStyle::Accent);
        }
        // SwiftUI's searchable tokens are capsules, where NSTokenField's are 2 pt rounded rectangles.
        let token_style = TokenFieldStyle {
            token_shape: Shape::Capsule,
            token_label_lift: 0.0,
            ..resolve(&Theme::tengen())
        };
        let mut value = self.value;
        let padding = style.padding_x;
        let icon = style.icon_size;
        let (glyph, offset, clear) = (style.glyph, style.glyph_offset, style.clear_size);
        let gap = style.icon_gap;
        let height = style.height;
        let a11y_id = use_hook(|| self.a11y_id.unwrap_or_else(AccessibilityId::new_unique));
        crate::accessibility::use_settable_value(a11y_id, self.value);
        let (state, focus, mut hovered) = use_field_state(a11y_id, self.disabled);
        let disabled = state.disabled;
        let paints = Paints::current(state);
        let ink = |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(state));
        let on_focus_change = use_reactive(&self.on_focus_change);
        let mut reported = use_state(|| false);
        use_side_effect(move || {
            let focused = focus.read().is_focused();
            if *reported.peek() != focused {
                reported.set(focused);
                if let Some(callback) = &*on_focus_change.peek() {
                    callback.call(focused);
                }
            }
        });
        let mut tokens_width = use_state(|| 0.0f32);
        let tokens = self.tokens;
        let shown_tokens = tokens
            .map(|tokens| tokens.read().clone())
            .unwrap_or_default();
        let leading = padding
            + icon
            + gap
            + if shown_tokens.is_empty() {
                0.0
            } else {
                *tokens_width.read() + gap
            };
        let margin_y = (height - style.font.line_height as f32) / 2.0;
        let radius = style.shape.corner_radius(height, height, ambient());
        let on_navigate = self.on_navigate.clone();
        let tab_navigates = self.tab_navigates;
        let runtime = KitSender::get();
        let clearable = !value.read().is_empty() || !shown_tokens.is_empty();
        let input = input(
            value,
            self.placeholder.clone(),
            [ink(&style.text), ink(&style.placeholder)],
            radius,
            Gaps::new(margin_y, padding + icon + gap, margin_y, leading),
        )
        .height(Size::px(height))
        .enabled(!disabled)
        .a11y_id(a11y_id)
        .auto_focus(self.auto_focus)
        .maybe(on_navigate.is_some() || tokens.is_some(), |input| {
            input.on_pre_key_down(move |event: Event<KeyboardEventData>| match &event.key {
                Key::Named(NamedKey::Tab) if !tab_navigates => false,
                Key::Named(
                    key @ (NamedKey::ArrowUp
                    | NamedKey::ArrowDown
                    | NamedKey::Enter
                    | NamedKey::Tab),
                ) if on_navigate.is_some() => {
                    // Without prevent_default Freya also moves the focus on Tab.
                    event.stop_propagation();
                    event.prevent_default();
                    if let Some(on_navigate) = &on_navigate {
                        let before = value.peek().clone();
                        on_navigate.call(*key);
                        // Freya's Input keeps its caret in place when its text is set from outside (freya-components 0.5.4, input.rs).
                        if *value.peek() != before {
                            runtime.send(EditShortcut {
                                field: a11y_id,
                                key: Key::Named(NamedKey::End),
                            });
                        }
                    }
                    false
                }
                Key::Named(NamedKey::Backspace) if value.peek().is_empty() => {
                    if let Some(mut tokens) = tokens {
                        tokens.write().pop();
                    }
                    event.stop_propagation();
                    false
                }
                _ => default_pre_key(&event),
            })
        })
        .maybe(clearable, |input| {
            input.trailing(
                rect()
                    .offset_x(style.clear_offset.0)
                    .offset_y(style.clear_offset.1)
                    .child(
                        rect()
                            .a11y_role(AccessibilityRole::Button)
                            .a11y_alt(text!("clear-search"))
                            .maybe(!disabled, |clear| {
                                clear
                                    // Freya forgets the press of a node whose ancestor prevents the default, as `Input` does.
                                    .on_pointer_down(|event: Event<PointerEventData>| {
                                        if event.is_primary() {
                                            event.stop_propagation();
                                        }
                                    })
                                    .on_press(move |_| {
                                        value.set(String::new());
                                        if let Some(mut tokens) = tokens {
                                            tokens.set(Vec::new());
                                        }
                                        a11y_id.request_focus();
                                    })
                            })
                            .width(Size::px(clear.0))
                            .height(Size::px(clear.0))
                            .corner_radius(clear.0 / 2.0)
                            .background(color(ink(&style.clear_background)))
                            .center()
                            .child(stroked_symbol(
                                Symbol::XMark,
                                clear.1,
                                clear.2,
                                ink(&style.clear_icon),
                            )),
                    ),
            )
        });

        let root = edit_menu(
            dimmed(
                text_style(rect().width(self.width.clone()), style.font),
                style.opacity,
            )
            .corner_radius(radius)
            .background(color(ink(&style.background)))
            .with(|el| field_border(el, &style.border, state, &paints))
            .on_pointer_over(move |_| hovered.set_if_modified(true))
            .on_pointer_out(move |_| hovered.set_if_modified(false)),
            a11y_id,
            true,
            (true, true),
            None,
        )
        .maybe(on_glass, |el| {
            el.on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.area.width())
            })
        })
        .maybe_child((on_glass && *width.read() > 0.0).then(|| {
            crate::platform::backdrop::Declared::glass(
                height / 2.0,
                (*width.read(), height),
                (0.0, 0.0),
                crate::platform::backdrop::GlassLook::default(),
            )
        }))
        .child(FieldInput(input, self.value, None, None))
        .child(
            rect()
                .position(
                    Position::new_absolute()
                        .left(padding + (icon - glyph.0) / 2.0 + offset.0)
                        .top((height - glyph.0) / 2.0 + offset.1),
                )
                .child(stroked_symbol(
                    Symbol::MagnifyingGlass,
                    glyph.0,
                    glyph.1,
                    ink(&style.icon),
                )),
        )
        .maybe(!shown_tokens.is_empty(), |el| {
            el.child(
                rect()
                    .position(
                        Position::new_absolute()
                            .left(padding + icon + gap)
                            .top((height - token_style.token_height) / 2.0),
                    )
                    .direction(Direction::Horizontal)
                    .spacing(token_style.gap)
                    .on_sized(move |event: Event<SizedEventData>| {
                        tokens_width.set_if_modified(event.area.width());
                    })
                    .children(shown_tokens.into_iter().map(|token| {
                        crate::token_field::token_chip(token, false, &token_style).into_element()
                    })),
            )
        });
        let root = root.a11y_builder(|node| {
            crate::accessibility::mark_field(node, &self.placeholder, !self.value.read().is_empty())
        });
        self.overrides.apply(root)
    }
}

// The title of a `Form` row is already beside its field, so only a prompt helps there.
fn help_text(title: Cow<'static, str>, prompt: Option<Cow<'static, str>>) -> Cow<'static, str> {
    match prompt {
        Some(prompt) => prompt,
        None if use_environment::<InFormRow>().titled => Cow::default(),
        None => title,
    }
}

// Freya's `Input` tracks its own hover and focus and reports neither.
pub(crate) fn use_field_state(
    field: AccessibilityId,
    disabled: bool,
) -> (ControlState, Memo<Focus>, State<bool>) {
    use_focus_target(field);
    let focus = use_focus(field);
    let disabled = use_disabled(disabled);
    let hovered = use_state(|| false);
    let state = ControlState {
        hovered: *hovered.read(),
        focused: !matches!(*focus.read(), Focus::Not),
        disabled,
        ..ControlState::default()
    };
    (state, focus, hovered)
}

// The kit draws the border and the ring of Freya's `Input`, whose own focused border is 2 wide, opaque and inside.
pub(crate) fn field_border(
    element: Rect,
    border: &StateValue<ShapeStyle>,
    state: ControlState,
    paints: &Paints,
) -> Rect {
    let unfocused = ControlState {
        focused: false,
        ..state
    };
    let ring = use_ring_progress(state.focused);
    let element = element.border(outer_hairline(paints.color(border.resolve(unfocused))));
    match border.focus_ring(paints) {
        Some(color) if ring > 0.0 && window_shows_focus() => {
            closing_ring(element, 0.0, color, ring)
        }
        _ => element,
    }
}

// Mirrors Input's default pre-handler for one line (freya-components 0.5.3, input.rs).
const EDIT_KEYS: [&str; 5] = ["a", "c", "v", "x", "z"];

pub(crate) fn default_pre_key(event: &Event<KeyboardEventData>) -> bool {
    match &event.key {
        Key::Named(NamedKey::Enter | NamedKey::Escape | NamedKey::Shift) => true,
        Key::Named(NamedKey::Tab | NamedKey::Meta) => false,
        Key::Character(key)
            if event.modifiers.contains(Modifiers::META)
                && !EDIT_KEYS.contains(&key.to_lowercase().as_str()) =>
        {
            false
        }
        _ => {
            event.stop_propagation();
            event.prevent_default();
            true
        }
    }
}

// Freya's `Input` keeps the selection color and the caret of its paragraph to itself (freya-components 0.5.4,
// input.rs), so the kit restyles what it renders. Freya also breaks a line of any other alignment than Left at the
// field's edge (freya-core 0.5.4, paragraph.rs), so the kit aligns the box of the text, which then scrolls.
#[derive(PartialEq)]
pub(crate) struct FieldInput(
    pub Input,
    pub State<String>,
    pub Option<State<Range<usize>>>,
    /// Where the parent finds the editor of the `Input`.
    pub Option<State<Option<UseEditable>>>,
);

impl Component for FieldInput {
    fn render(&self) -> impl IntoElement {
        let mut element = self.0.render().into_element();
        let synced = use_hook(|| Rc::new(RefCell::new(None)));
        let editable = use_hook(|| {
            let editable = input_editable();
            if let Some(editable) = editable {
                group_typing(editable);
            }
            if let Some(mut found) = self.3 {
                found.set(editable);
            }
            editable
        });
        if let (Some(selection), Some(editable)) = (self.2, editable) {
            sync_selection(editable, selection, &mut synced.borrow_mut());
        }
        if let Element::Element {
            elements,
            element: field,
            ..
        } = &mut element
        {
            // `Input`'s own handler leaves the selected text in place.
            if let Some(editable) = editable
                && let Some(composing) = (&**field as &dyn Any).downcast_ref::<RectElement>()
                && composing
                    .event_handlers
                    .contains_key(&EventName::ImePreedit)
            {
                let value = self.1;
                let mut composing = composing.clone();
                composing.event_handlers.insert(
                    EventName::ImePreedit,
                    EventHandlerType::ImePreedit(EventHandler::new(
                        move |event: Event<ImePreeditEventData>| {
                            compose(editable, value, &event.text)
                        },
                    )),
                );
                *field = Rc::new(composing);
            }
            for child in elements {
                if let Some(restyled) = restyled_text(child, self.1) {
                    *child = restyled;
                }
            }
        }
        element
    }
}

// `Input` shows its editor to no one (freya-components 0.5.4, input.rs), but `FieldInput` renders it in its own scope, so
// the editor is one of the hooks there.
fn input_editable() -> Option<UseEditable> {
    CurrentContext::with(|context| {
        let scopes = context.scopes_storages.borrow();
        let hooks = &scopes.get(&context.scope_id)?.values;
        hooks.iter().find_map(|hook| hook.downcast_ref()).copied()
    })
}

fn restyled_text(child: &Element, value: State<String>) -> Option<Element> {
    let Element::Component { props, .. } = child else {
        return None;
    };
    let mut scroll = (&**props as &dyn Any).downcast_ref::<ScrollView>()?.clone();
    let text = scroll.children_mut().first_mut()?;
    let Element::Element { element, .. } = &*text else {
        return None;
    };
    let mut paragraph = (&**element as &dyn Any)
        .downcast_ref::<ParagraphElement>()?
        .clone();
    paragraph.cursor_style_data = CursorStyleData {
        highlight_color: highlight_color(),
        ..CursorStyleData::default()
    };
    let align = paragraph
        .text_style_data
        .text_align
        .replace(TextAlign::Left)
        .unwrap_or_default();
    let centered = align == TextAlign::Center;
    let pushed = centered || matches!(align, TextAlign::End | TextAlign::Right);
    if pushed {
        paragraph.layout.layout.minimum_width = Size::Inner;
    }
    let selecting = paragraph.highlights.iter().any(|(from, to)| from != to);
    let caret = paragraph
        .cursor_index
        .take()
        .filter(|_| !selecting && window_shows_focus())
        .map(|index| {
            BlinkingCaret(Caret {
                holder: paragraph.sk_paragraph.clone(),
                text: Rc::new(paragraph.spans.iter().map(|span| &*span.text).collect()),
                index,
                align: TextAlign::Left,
                offset: (0.0, 0.0),
                color: color(Paints::current(ControlState::default()).color(&ShapeStyle::Accent)),
                place: Place::default(),
            })
        });
    // Three spans are a text under composition.
    let shows_help = value.read().is_empty() && paragraph.spans.len() == 1;
    let padding = Size::px(paragraph.layout.layout.padding.horizontal());
    let line = rect()
        .maybe(!pushed, |el| el.min_width(Size::percent(100.0)))
        .child(crate::glass::leaf(paragraph));
    let space = || rect().width(Size::flex(1.0)).min_width(Size::px(0.0));
    let aligned = |line: Rect| {
        rect()
            .direction(Direction::Horizontal)
            .content(Content::Flex)
            .child(space())
            .child(line)
            .maybe_child(centered.then(space))
    };
    *text = match pushed {
        // Without a text the caret stands where one would start, over the help text.
        true if shows_help => aligned(line).maybe_child(caret.map(|caret| {
            aligned(rect().width(padding).child(caret))
                .position(Position::new_absolute())
                .width(Size::percent(100.0))
        })),
        true => aligned(line.maybe_child(caret)),
        false => line.maybe_child(caret),
    }
    .into_element();
    Some(scroll.into())
}

// freya-components 0.5.3 pads the paragraph inside its ScrollView, so the left inset scrolls away; leading stays: https://docs.rs/crate/freya-components/0.5.3/source/src/input.rs
const LEADING_WRAP: f32 = 8.0;
// Half of the caret, which the text's origin centers, stays inside what the ScrollView clips.
const CARET_ROOM: f32 = ctdesign::TEXT_FIELD.caret / 2.0;

pub(crate) fn input(
    value: State<String>,
    placeholder: impl Into<Cow<'static, str>>,
    [text, placeholder_color]: [Rgba; 2],
    corner_radius: CornerRadius,
    inner_margin: Gaps,
) -> Input {
    let color = |c: Rgba| Some(Preference::Specific(color(c)));
    let text_left = inner_margin.left();
    let wrapped = text_left >= LEADING_WRAP + CARET_ROOM;
    let scrolled_left = match wrapped {
        true => CARET_ROOM,
        false => text_left,
    };
    let inner_margin = Gaps::new(
        inner_margin.top(),
        inner_margin.right().max(CARET_ROOM),
        inner_margin.bottom(),
        scrolled_left,
    );
    Input::new(value)
        .maybe(wrapped, |input| {
            input.leading(rect().width(Size::px(text_left - LEADING_WRAP - CARET_ROOM)))
        })
        .placeholder(placeholder)
        .width(Size::fill())
        .theme_colors(InputColorsThemePartial {
            background: color(Rgba::TRANSPARENT),
            focus_background: color(Rgba::TRANSPARENT),
            border_fill: color(Rgba::TRANSPARENT),
            focus_border_fill: color(Rgba::TRANSPARENT),
            color: color(text),
            placeholder_color: color(placeholder_color),
        })
        .theme_layout(InputLayoutThemePartial {
            corner_radius: Some(Preference::Specific(corner_radius)),
            padding: Some(Preference::Specific(inner_margin)),
        })
}

#[cfg(test)]
mod tests;
