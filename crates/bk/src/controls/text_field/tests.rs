use std::cell::Cell;
use std::time::Duration;

use ctdesign::FOCUS_RING;

use super::*;
use crate::modifiers::StyleModifiers;

fn focused_field<E: IntoElement>(
    field: impl Fn(State<String>) -> E + 'static,
) -> freya_testing::TestingRunner {
    let app = move || field(use_state(String::new)).into_element();
    let (mut window, ()) = freya_testing::TestingRunner::new(
        app,
        torin::prelude::Size2D::new(300.0, 100.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    window.click_cursor((100.0, 10.0));
    window.poll_n(std::time::Duration::ZERO, 5);
    window
}

fn draws_a_focus_ring<E: IntoElement>(field: impl Fn(State<String>) -> E + 'static) -> bool {
    let mut window = focused_field(field);
    window.poll_n(Duration::from_millis(5), 120);
    let color = window.run_in(|| crate::theme::color(crate::theme::resolved().focus_ring));
    let outer = Border::new()
        .width(FOCUS_RING.width)
        .alignment(BorderAlignment::Outer)
        .fill(color);
    window
        .find(|_, element| element.style().borders.contains(&outer).then_some(()))
        .is_some()
}

#[test]
fn a_framed_field_draws_the_systems_focus_ring_and_a_plain_one_draws_none() {
    assert!(draws_a_focus_ring(|text| TextField::new(text, "Name")));
    assert!(draws_a_focus_ring(|text| SearchField::new(text, "Search")));
    assert!(draws_a_focus_ring(|text| {
        crate::combo_box::ComboBox::new(text, "Shell")
    }));
    assert!(!draws_a_focus_ring(|text| {
        TextField::new(text, "Name").style(TextFieldStyle::plain)
    }));
}

#[test]
fn the_clear_button_of_a_search_field_empties_it_on_release_and_keeps_the_focus() {
    thread_local!(static QUERY: Cell<Option<State<String>>> = const { Cell::new(None) });
    let mut window = focused_field(|mut query| {
        use_hook(|| query.set("notes".to_owned()));
        QUERY.set(Some(query));
        SearchField::new(query, "Search")
    });
    let query = QUERY.get().expect("the query");
    let clear = window
        .find(|node, element| {
            let builder = &element.accessibility().builder;
            (builder.label() == Some(text!("clear-search"))).then(|| node.layout().area)
        })
        .expect("the clear button")
        .center();
    let clear = (f64::from(clear.x), f64::from(clear.y));
    let role = |window: &freya_testing::TestingRunner| {
        let focused = window.run_in(|| Platform::get().current_window().focused_accessibility_node);
        focused.peek().role()
    };
    window.press_cursor(clear);
    window.release_cursor((clear.0, 90.0));
    assert_eq!(*query.peek(), "notes");
    window.click_cursor(clear);
    window.poll_n(Duration::ZERO, 5);
    assert_eq!(*query.peek(), "");
    assert_eq!(role(&window), AccessibilityRole::TextInput);
    window.write_text("a");
    assert_eq!(*query.peek(), "a");
}

// The opacity of the focus ring, of the final one, and how far it goes out of the field.
fn focus_ring(window: &freya_testing::TestingRunner) -> Option<(f32, f32)> {
    let rest = window.run_in(|| crate::theme::resolved().focus_ring);
    window.find(|_, element| {
        let style = element.style();
        let ring = style.borders.iter().find(|border| {
            border.alignment == BorderAlignment::Outer && border.width.top >= FOCUS_RING.width
        })?;
        let alpha = f32::from(ring.fill.a()) / 255.0;
        Some((alpha / rest.a, ring.width.top))
    })
}

fn first_focus_ring(window: &mut freya_testing::TestingRunner) -> (f32, f32) {
    (0..200)
        .find_map(|_| {
            window.poll_n(Duration::from_millis(1), 1);
            focus_ring(window)
        })
        .expect("a ring")
}

#[test]
fn the_focus_ring_closes_in_on_a_clicked_field_and_drops_at_once() {
    let mut window = shown(|| {
        let field = use_hook(AccessibilityId::new_unique);
        rect()
            .child(SearchField::new(use_state(String::new), "Name").a11y_id(field))
            .child(
                rect()
                    .width(Size::px(50.0))
                    .height(Size::px(20.0))
                    .on_press(move |_| field.request_unfocus()),
            )
    });
    window.move_cursor((100.0, 10.0));
    window.click_cursor((100.0, 10.0));
    let (opacity, width) = first_focus_ring(&mut window);
    assert!(
        opacity < 1.0 && width > FOCUS_RING.width,
        "{opacity} {width}"
    );
    window.poll_n(Duration::from_millis(5), 120);
    let (opacity, width) = focus_ring(&window).expect("the ring at rest");
    assert!((opacity - 1.0).abs() < 0.02, "{opacity}");
    assert_eq!(width, FOCUS_RING.width);
    window.click_cursor((10.0, 35.0));
    window.poll_n(Duration::ZERO, 3);
    assert_eq!(focus_ring(&window), None);
}

#[test]
fn every_field_brings_its_ring_in_on_a_click() {
    let clicked = |mut window: freya_testing::TestingRunner| {
        window.move_cursor((100.0, 10.0));
        window.click_cursor((100.0, 10.0));
        let (_, width) = first_focus_ring(&mut window);
        assert!(width > FOCUS_RING.width, "{width}");
    };
    clicked(shown(|| TextField::new(use_state(String::new), "Name")));
    clicked(shown(|| {
        SecureField::new(use_state(PasswordField::default), "Name")
    }));
    clicked(shown(|| {
        crate::combo_box::ComboBox::new(use_state(String::new), "Name")
    }));
}

#[test]
fn a_focus_from_code_closes_the_ring_in_also_under_reduce_motion() {
    fn focused(by_key: bool, field: impl Fn() -> Element + 'static) {
        let mut window = shown(move || {
            crate::theme::use_appearance(|config| config.reduced_motion = true);
            field()
        });
        if by_key {
            window.press_key(Key::Named(NamedKey::Tab));
        }
        let (opacity, width) = first_focus_ring(&mut window);
        assert!(
            opacity < 1.0 && width > FOCUS_RING.width,
            "{opacity} {width}"
        );
    }
    focused(false, || {
        TextField::new(use_state(String::new), "Name")
            .auto_focus(true)
            .into_element()
    });
    focused(true, || {
        crate::token_field::TokenField::new(use_state(Vec::new), "Tags").into_element()
    });
    focused(true, || {
        crate::controls::NumberField::new("Copies", use_state(|| 1.0)).into_element()
    });
}

#[test]
fn a_focused_token_field_draws_the_systems_focus_ring() {
    assert!(draws_a_focus_ring(|_| {
        crate::token_field::TokenField::new(use_state(Vec::new), "Tags")
    }));
}

#[test]
fn selected_text_takes_the_systems_highlight_in_every_field() {
    let highlight = |window: freya_testing::TestingRunner| {
        let system = window.run_in(|| color(crate::theme::resolved().text_highlight));
        let drawn = window.find(|_, element| {
            (element as &dyn Any)
                .downcast_ref::<ParagraphElement>()
                .map(|text| text.cursor_style_data.highlight_color)
        });
        drawn == Some(system)
    };
    assert!(highlight(focused_field(|text| TextField::new(text, ""))));
    assert!(highlight(focused_field(|text| SearchField::new(text, ""))));
    assert!(highlight(focused_field(|text| {
        crate::combo_box::ComboBox::new(text, "")
    })));
    assert!(highlight(focused_field(|_| {
        crate::token_field::TokenField::new(use_state(Vec::new), "")
    })));
}

#[test]
fn a_focused_field_draws_one_caret_in_the_accent() {
    for window in [
        focused_field(|text| TextField::new(text, "Name")),
        focused_field(|text| SearchField::new(text, "Search")),
        focused_field(|text| crate::text_editor::TextEditor::new(text, "Notes")),
        focused_field(|_| crate::token_field::TokenField::new(use_state(Vec::new), "")),
    ] {
        let accent = window.run_in(|| color(crate::theme::resolved().control_accent));
        // Freya paints no element whose area is empty.
        let carets = window.find_many(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<Caret>()
                .map(|caret| (caret.color, node.layout().area.is_empty()))
        });
        assert_eq!(carets, [(accent, false)]);
        let freyas = window.find(|_, element| {
            (element as &dyn Any)
                .downcast_ref::<ParagraphElement>()
                .and_then(|text| text.cursor_index)
        });
        assert_eq!(freyas, None);
    }
}

#[test]
fn a_caret_covers_its_whole_text_when_the_text_fills_the_field() {
    let lines = || "line\n".repeat(20);
    let long = || "a long line that runs on past the end of its field ".repeat(4);
    for window in [
        focused_field(|text| {
            TextField::new(text, "Name").style(|style| TextFieldStyle {
                height: 12.0,
                ..style
            })
        }),
        focused_field(move |_| TextField::new(use_state(long), "Name")),
        focused_field(move |_| {
            crate::text_editor::TextEditor::new(use_state(lines), "Notes").height(Size::px(60.0))
        }),
    ] {
        let size = |found: Option<torin::prelude::Size2D>| found.unwrap();
        let caret = size(window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<Caret>()
                .map(|_| node.layout().area.size)
        }));
        let text = size(window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<ParagraphElement>()
                .map(|_| node.layout().visible_area().size)
        }));
        assert!(
            caret.width >= text.width && caret.height >= text.height,
            "{caret:?} {text:?}"
        );
    }
}

fn shown<E: IntoElement>(field: impl Fn() -> E + 'static) -> freya_testing::TestingRunner {
    let app = move || rect().width(Size::px(200.0)).child(field());
    let size = torin::prelude::Size2D::new(300.0, 100.0);
    let (mut window, ()) = freya_testing::TestingRunner::new(app, size, |_| {}, 1.0);
    window.sync_and_update();
    window
}

fn text_area(window: &freya_testing::TestingRunner) -> torin::prelude::Area {
    let area = window.find(|node, element| {
        (element as &dyn Any)
            .downcast_ref::<ParagraphElement>()
            .map(|_| {
                let layout = node.layout();
                torin::prelude::Area::new(layout.inner_area.origin.cast_unit(), layout.area.size)
            })
    });
    area.expect("the field draws its text in a paragraph")
}

#[test]
fn a_misspelling_is_underlined_when_its_text_fills_the_field() {
    let words = || "xqzzt ".repeat(40);
    let lines = || "xqzzt\n".repeat(20);
    for (height, window) in [
        (
            22.0,
            shown(move || {
                let field = TextField::new(use_state(words), "").style(|style| TextFieldStyle {
                    height: 22.0,
                    ..style
                });
                rect().height(Size::px(22.0)).child(field)
            }),
        ),
        (
            60.0,
            shown(move || {
                crate::text_editor::TextEditor::new(use_state(lines), "").height(Size::px(60.0))
            }),
        ),
    ] {
        let underlined = window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<Squiggles>()
                .map(|_| node.layout().area.height())
        });
        assert!(underlined.unwrap() >= height, "{underlined:?}");
    }
}

fn texts(window: &freya_testing::TestingRunner) -> Vec<String> {
    window.find_many(|_, element| {
        let element = element as &dyn Any;
        element
            .downcast_ref::<freya_core::elements::label::LabelElement>()
            .map(|label| label.text.to_string())
            .or_else(|| {
                let paragraph = element.downcast_ref::<ParagraphElement>()?;
                Some(paragraph.spans.iter().map(|span| &*span.text).collect())
            })
            .filter(|text| !text.is_empty())
    })
}

fn fields(prompt: Option<&'static str>) -> [Element; 2] {
    let mut secret = SecureField::new(use_state(PasswordField::default), "Title");
    let mut plain = TextField::new(use_state(String::new), "Title");
    if let Some(prompt) = prompt {
        (secret, plain) = (secret.prompt(prompt), plain.prompt(prompt));
    }
    [secret.into_element(), plain.into_element()]
}

#[test]
fn a_text_field_keeps_its_selection_in_step_with_the_apps() {
    type States = (State<String>, State<Range<usize>>);
    thread_local! {
        static STATES: Cell<Option<States>> = const { Cell::new(None) };
    }
    let mut window = shown(|| {
        let states = (use_state(|| "año nuevo".to_owned()), use_state(|| 0..0));
        STATES.set(Some(states));
        TextField::new(states.0, "Name")
            .selection(states.1)
            .auto_focus(true)
    });
    window.poll_n(Duration::ZERO, 5);
    let (mut value, mut selection) = STATES.get().expect("the field rendered");
    let drawn = |window: &freya_testing::TestingRunner| {
        window.find(|_, element| {
            let paragraph = (element as &dyn Any).downcast_ref::<ParagraphElement>()?;
            paragraph.highlights.first().copied()
        })
    };
    window.press_key(Key::Named(NamedKey::ArrowRight));
    window.poll_n(Duration::ZERO, 3);
    assert_eq!(*selection.peek(), 1..1);
    window.run_in(|| selection.set(4..9));
    window.poll_n(Duration::ZERO, 3);
    assert_eq!(drawn(&window), Some((4, 9)));
    window.run_in(|| {
        value.set("a longer text".to_owned());
        selection.set(13..13);
    });
    window.poll_n(Duration::ZERO, 3);
    window.write_text("!");
    window.poll_n(Duration::ZERO, 3);
    assert_eq!(*value.peek(), "a longer text!");
    assert_eq!(*selection.peek(), 14..14);
    window.run_in(|| selection.set(20..30));
    window.poll_n(Duration::ZERO, 3);
    assert_eq!(*selection.peek(), 14..14);
}

#[test]
fn an_empty_field_shows_its_prompt_or_else_its_title() {
    let help = |prompt| texts(&shown(move || rect().children(fields(prompt))));
    assert_eq!(help(None), ["Title", "Title"]);
    assert_eq!(help(Some("Required")), ["Required", "Required"]);
    assert!(help(Some("")).is_empty());
}

#[test]
fn a_field_centers_its_help_text_and_its_secret_when_its_style_asks_for_it() {
    let middles = |typed: &'static str| {
        let window = shown(move || {
            let secret = use_state(|| {
                let mut secret = PasswordField::default();
                typed.chars().for_each(|c| secret.insert(c));
                secret
            });
            rect()
                .child(SecureField::new(secret, "Title"))
                .child(TextField::new(use_state(|| typed.to_string()), "Title"))
                .control_style(|style: TextFieldStyle| TextFieldStyle {
                    text_align: TextAlign::Center,
                    ..style
                })
        });
        let dot = SecureFieldStyle::tengen().dot.0;
        window.find_many(|node, element| {
            let any = element as &dyn Any;
            let text = any.is::<ParagraphElement>()
                || any.is::<freya_core::elements::label::LabelElement>();
            let area = node.layout().visible_area();
            let is_dot = area.width() == dot && area.height() == dot;
            (text || is_dot).then(|| area.center().x)
        })
    };
    let [help, plain] = middles("")[..] else {
        panic!("a help text in each field")
    };
    assert!((help - 100.0).abs() < 1.0, "{help}");
    assert!((plain - 100.0).abs() < 1.0, "{plain}");
    let [first, last, plain] = middles("xy")[..] else {
        panic!("two dots and a text")
    };
    assert!(((first + last) / 2.0 - 100.0).abs() < 1.5, "{first} {last}");
    assert!((plain - 100.0).abs() < 1.0, "{plain}");
}

#[test]
fn the_caret_of_an_empty_field_stands_where_its_text_would_start() {
    let caret = |align, secret: bool| {
        let mut window = shown(move || {
            let field = match secret {
                true => SecureField::new(use_state(PasswordField::default), "Title")
                    .auto_focus(true)
                    .into_element(),
                false => TextField::new(use_state(String::new), "Title")
                    .auto_focus(true)
                    .into_element(),
            };
            rect()
                .child(field)
                .control_style(move |style: TextFieldStyle| TextFieldStyle {
                    text_align: align,
                    ..style
                })
        });
        window.poll_n(Duration::ZERO, 3);
        let width = SecureFieldStyle::tengen().caret;
        let x = window.find(|node, element| {
            let area = node.layout().area;
            match (element as &dyn Any).downcast_ref::<Caret>() {
                Some(caret) => {
                    let holder = caret.holder.0.borrow();
                    Some(area.min_x() + holder.as_ref()?.padding.left())
                }
                None => (secret && area.width() == width).then(|| area.center().x),
            }
        });
        x.expect("a caret")
    };
    let edge = TextFieldStyle::tengen().padding_x;
    for (align, at) in [
        (TextAlign::Start, edge),
        (TextAlign::Center, 100.0),
        (TextAlign::End, 200.0 - edge),
    ] {
        for secret in [true, false] {
            let x = caret(align, secret);
            assert!((x - at).abs() <= 1.0, "{align:?} {secret} {x} {at}");
        }
    }
}

#[test]
fn a_typed_secret_replaces_the_help_text() {
    let window = shown(|| {
        let secret = use_state(|| {
            let mut secret = PasswordField::default();
            secret.insert('x');
            secret
        });
        SecureField::new(secret, "Password")
    });
    assert!(texts(&window).is_empty());
}

#[test]
fn a_field_in_a_titled_form_row_shows_only_its_prompt() {
    use crate::styles::FormStyle;
    use crate::views::form::{Form, Row, Section};
    for columns in [false, true] {
        let form = move |title: &'static str, prompt| {
            texts(&shown(move || {
                let rows = fields(prompt)
                    .into_iter()
                    .map(|field| Row::new(title).control(field));
                let form = Form::new().section(rows.fold(Section::new(), Section::row));
                match columns {
                    true => form.style(FormStyle::columns),
                    false => form,
                }
            }))
        };
        assert_eq!(form("Row", None), ["Row", "Row"]);
        let prompted = ["Row", "Required", "Row", "Required"];
        assert_eq!(form("Row", Some("Required")), prompted);
        assert_eq!(form("", None), ["Title", "Title"]);
    }
}

#[test]
fn a_field_keeps_its_title_as_its_accessible_name_whatever_its_help_text() {
    for prompt in ["", "Required"] {
        let window = shown(move || rect().children(fields(Some(prompt))));
        let named = window.find_many(|_, element| {
            let data = element.accessibility();
            (data.builder.label() == Some("Title")).then_some(())
        });
        assert_eq!(named.len(), 2, "{prompt:?}");
    }
}

#[test]
fn a_text_longer_than_its_field_stays_on_one_endless_line_at_either_side() {
    for align in [TextAlign::Start, TextAlign::End] {
        let window = shown(move || {
            TextField::new(use_state(|| "several words ".repeat(20)), "").style(move |style| {
                TextFieldStyle {
                    text_align: align,
                    ..style
                }
            })
        });
        let text = text_area(&window);
        assert!(text.width() > 1000.0, "{align:?} {text:?}");
    }
}

#[test]
fn a_number_starts_its_field_and_ends_it_in_a_grouped_form() {
    use crate::views::form::{Form, Row, Section};
    let number = || crate::controls::NumberField::new("Copies", use_state(|| 7.0));
    let alone = text_area(&shown(number));
    assert_eq!(alone.min_x(), ctdesign::TEXT_FIELD.padding_x);
    let row = text_area(&shown(move || {
        Form::new().section(Section::new().row(Row::new("Copies").control(number())))
    }));
    assert!(row.min_x() > 100.0);
}

#[test]
fn the_prompt_of_a_token_field_starts_where_a_text_fields_does() {
    let field = text_area(&shown(|| TextField::new(use_state(String::new), "Tags")));
    let tokens = text_area(&shown(|| {
        crate::token_field::TokenField::new(use_state(Vec::new), "Tags")
    }));
    assert_eq!(field.origin, tokens.origin);
}

#[test]
fn a_field_of_a_columns_form_is_as_tall_as_any_other() {
    use crate::styles::FormStyle;
    use crate::views::form::{Form, Row, Section};
    let height = |window: freya_testing::TestingRunner| {
        window.find(|node, element| {
            (element.accessibility().builder.role() == AccessibilityRole::TextInput)
                .then(|| node.layout().area.height())
        })
    };
    let field = || TextField::new(use_state(String::new), "Name");
    let form = shown(move || {
        Form::new()
            .style(FormStyle::columns)
            .section(Section::new().row(Row::new("Name").control(field())))
    });
    assert_eq!(height(form), height(shown(field)));
}

#[test]
fn a_disabled_search_field_keeps_its_magnifier() {
    let icon = SearchFieldStyle::tengen().icon;
    let disabled = ControlState {
        disabled: true,
        ..ControlState::default()
    };
    assert_eq!(
        icon.resolve(disabled),
        icon.resolve(ControlState::default())
    );
}

fn focus_kept_and_tabs_navigated(tab_navigates: bool) -> (bool, u32) {
    thread_local! {
        static TABS: Cell<u32> = const { Cell::new(0) };
    }
    let search = move || {
        rect()
            .child(
                SearchField::new(use_state(String::new), "Search")
                    .auto_focus(true)
                    .on_navigate(|key: NamedKey| {
                        TABS.set(TABS.get() + u32::from(key == NamedKey::Tab))
                    })
                    .tab_navigates(tab_navigates),
            )
            .child(crate::controls::Button::new("Back"))
    };
    let (mut window, _) = freya_testing::TestingRunner::new(
        search,
        torin::prelude::Size2D::new(400.0, 300.0),
        |_| {},
        1.0,
    );
    let mut focus = window.sync_and_update().focus;
    for _ in 0..2 {
        focus = window.sync_and_update().focus;
    }
    window.press_key(Key::Named(NamedKey::Tab));
    (window.sync_and_update().focus == focus, TABS.get())
}

#[test]
fn tab_moves_the_focus_on_from_a_search_field_that_navigates() {
    assert_eq!(focus_kept_and_tabs_navigated(false), (false, 0));
}

#[test]
fn tab_reaches_on_navigate_and_keeps_the_focus_in_a_search_field_that_asks_for_it() {
    assert_eq!(focus_kept_and_tabs_navigated(true), (true, 1));
}

fn keys_pressed_after_tab(completes: bool) -> Vec<Key> {
    let pressed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sender = KitSender(std::rc::Rc::new({
        let pressed = pressed.clone();
        move |sent| {
            if let crate::platform::Sent::Kit(event) = sent
                && let Ok(shortcut) = event.downcast::<EditShortcut>()
            {
                pressed.borrow_mut().push(shortcut.key);
            }
        }
    }));
    let path = move || {
        let mut text = use_state(String::new);
        SearchField::new(text, "Path")
            .auto_focus(true)
            .on_navigate(move |_| {
                if completes {
                    text.set("/usr/".into());
                }
            })
            .tab_navigates(true)
    };
    let (mut window, ()) = freya_testing::TestingRunner::new(
        path,
        torin::prelude::Size2D::new(400.0, 300.0),
        |runner| {
            runner.provide_root_context(move || sender);
        },
        1.0,
    );
    for _ in 0..3 {
        window.sync_and_update();
    }
    window.press_key(Key::Named(NamedKey::Tab));
    window.sync_and_update();
    pressed.take()
}

#[test]
fn a_navigate_key_that_changes_the_text_asks_for_the_caret_at_its_end() {
    assert_eq!(keys_pressed_after_tab(true), [Key::Named(NamedKey::End)]);
    assert_eq!(keys_pressed_after_tab(false), []);
}
