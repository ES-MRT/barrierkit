use std::cell::Cell;

use freya_core::integration::{ImeEventName, KeyboardEventName, PlatformEvent};
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

thread_local! {
    static SELECTION: Cell<Option<State<Range<usize>>>> = const { Cell::new(None) };
    static VALUE: Cell<Option<State<String>>> = const { Cell::new(None) };
    static STYLES: Cell<Option<State<Vec<StyleRun>>>> = const { Cell::new(None) };
}

fn value() -> State<String> {
    let value = use_state(|| "hello".to_owned());
    VALUE.set(Some(value));
    value
}

fn text_editor() -> Element {
    TextEditor::new(value(), "Notes").into_element()
}

fn text_view() -> Element {
    crate::views::text_view::TextView::new(value(), "", 13.0, 1.2, Color::BLACK)
        .height(Size::px(100.0))
        .auto_focus(true)
        .into_element()
}

fn focused_on(field: fn() -> Element) -> TestingRunner {
    let (mut window, _) = TestingRunner::new(field, Size2D::new(300.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    window.click_cursor((60.0, 10.0));
    window.sync_and_update();
    window
}

fn command(window: &mut TestingRunner, letter: &str) {
    window.send_event(PlatformEvent::Keyboard {
        name: KeyboardEventName::KeyDown,
        key: Key::Character(letter.to_owned()),
        code: Code::Unidentified,
        modifiers: Modifiers::META | Modifiers::CONTROL,
    });
    window.sync_and_update();
}

fn editor() -> impl IntoElement {
    let value = use_state(|| "hello".to_owned());
    let selection = use_state(|| 3..3);
    SELECTION.set(Some(selection));
    TextEditor::new(value, "Notes").selection(selection)
}

#[test]
fn the_caret_of_an_empty_editor_is_inside_its_border_and_padding() {
    let empty = || TextEditor::new(use_state(String::new), "Notes");
    let (mut window, _) = TestingRunner::new(empty, Size2D::new(300.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    window.click_cursor((100.0, 10.0));
    window.poll_n(std::time::Duration::ZERO, 5);
    let caret = window.find(|_, element| {
        (element as &dyn std::any::Any)
            .downcast_ref::<Caret>()
            .map(|caret| caret.offset)
    });
    let border = ctdesign::HAIRLINE;
    assert_eq!(
        caret,
        Some((border + ctdesign::TEXT_EDITOR.line_fragment_padding, border))
    );
}

#[test]
fn a_selection_past_the_text_is_clamped_and_written_back() {
    let (mut window, _) = TestingRunner::new(editor, Size2D::new(300.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    let mut selection = SELECTION.get().expect("the editor rendered");
    assert_eq!(*selection.peek(), 3..3);
    window.run_in(|| selection.set(20..30));
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(*selection.peek(), 5..5);
    window.run_in(|| selection.set(1..4));
    window.sync_and_update();
    assert_eq!(*selection.peek(), 1..4);
}

#[test]
fn a_composition_replaces_the_selected_text_and_undo_takes_back_the_run_typed() {
    let fields: [fn() -> Element; 3] = [
        || crate::controls::TextField::new(value(), "Name").into_element(),
        text_editor,
        text_view,
    ];
    for field in fields {
        let mut window = focused_on(field);
        command(&mut window, "a");
        // A dead key: its accent shows, goes, and the letter arrives.
        for text in ["´", ""] {
            window.send_event(PlatformEvent::ImePreedit {
                name: ImeEventName::Preedit,
                text: text.to_owned(),
                cursor: None,
            });
            window.sync_and_update();
        }
        for letter in ["á", "b", "c"] {
            window.write_text(letter);
            window.sync_and_update();
            std::thread::sleep(Duration::from_millis(20));
        }
        let value = VALUE.get().expect("the field rendered");
        assert_eq!(*value.peek(), "ábc");
        command(&mut window, "z");
        assert_eq!(*value.peek(), "hello");
    }
}

#[test]
fn return_replaces_the_selected_text() {
    for field in [text_editor, text_view] {
        let mut window = focused_on(field);
        command(&mut window, "a");
        window.press_key(Key::Named(NamedKey::Enter));
        window.sync_and_update();
        let value = VALUE.get().expect("the field rendered");
        assert_eq!(*value.peek(), "\n");
        command(&mut window, "z");
        assert_eq!(*value.peek(), "hello");
    }
}

#[test]
fn escape_closes_the_find_bar_and_typing_goes_on_in_the_text() {
    let mut window = focused_on(text_editor);
    let fields = |window: &TestingRunner| {
        window
            .find_many(|_, element| {
                let role = element.accessibility().builder.role();
                (role == AccessibilityRole::TextInput).then_some(())
            })
            .len()
    };
    command(&mut window, "f");
    window.poll_n(Duration::ZERO, 5);
    assert_eq!(fields(&window), 1);
    window.press_key(Key::Named(NamedKey::Escape));
    window.poll_n(Duration::ZERO, 5);
    assert_eq!(fields(&window), 0);
    window.write_text("!");
    window.sync_and_update();
    let value = VALUE.get().expect("the editor rendered");
    assert!(value.peek().contains('!'));
}

#[test]
fn undo_takes_back_the_styles_with_the_text_and_on_their_own() {
    fn bold() -> Vec<StyleRun> {
        vec![StyleRun {
            range: 0..5,
            style: crate::rich_text::RunStyle {
                bold: true,
                ..Default::default()
            },
        }]
    }
    let mut window = focused_on(|| {
        let styles = use_state(bold);
        STYLES.set(Some(styles));
        TextEditor::new(value(), "Notes")
            .styles(styles)
            .into_element()
    });
    let value = VALUE.get().expect("the editor rendered");
    let styles = STYLES.get().expect("the editor rendered");
    command(&mut window, "a");
    window.press_key(Key::Named(NamedKey::Backspace));
    window.sync_and_update();
    assert_eq!((value.peek().as_str(), styles.peek().len()), ("", 0));
    command(&mut window, "z");
    assert_eq!(
        (value.peek().clone(), styles.peek().clone()),
        ("hello".to_owned(), bold())
    );
    command(&mut window, "a");
    command(&mut window, "b");
    assert!(styles.peek().is_empty());
    command(&mut window, "z");
    assert_eq!(
        (value.peek().clone(), styles.peek().clone()),
        ("hello".to_owned(), bold())
    );
    command(&mut window, "y");
    assert!(styles.peek().is_empty());
}

#[test]
fn undo_of_the_typing_keeps_the_styles_the_app_wrote_since() {
    let mut window = focused_on(|| {
        let styles = use_state(Vec::new);
        STYLES.set(Some(styles));
        TextEditor::new(value(), "Notes")
            .styles(styles)
            .into_element()
    });
    let value = VALUE.get().expect("the editor rendered");
    let mut styles = STYLES.get().expect("the editor rendered");
    window.press_key(Key::Named(NamedKey::End));
    window.write_text("!");
    window.sync_and_update();
    assert_eq!(*value.peek(), "hello!");
    let bold = crate::rich_text::toggle(&[], 6, 0..2, Emphasis::Bold);
    window.run_in(|| styles.set(bold.clone()));
    window.sync_and_update();
    command(&mut window, "z");
    assert_eq!((value.peek().as_str(), &*styles.peek()), ("hello", &bold));
    command(&mut window, "y");
    assert_eq!((value.peek().as_str(), &*styles.peek()), ("hello!", &bold));
}
