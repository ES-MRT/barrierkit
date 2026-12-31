use freya_testing::TestingRunner;
use torin::prelude::{Area, Size2D};

use super::*;
use crate::prelude::*;

fn form() -> impl IntoElement {
    Form::new().section(
        Section::new()
            .row(Row::value("Status", "Normal").detail("Read a minute ago"))
            .row(Row::navigation("Focus", |_| {}).badge("Off"))
            .row(
                Row::navigation("FileVault", |_| {})
                    .with_value("On")
                    .detail("The disk is encrypted"),
            ),
    )
}

fn texts() -> Vec<(String, Area, Option<f32>)> {
    let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
    window.sync_and_update();
    window.find_many(|node, element| {
        freya_core::prelude::Label::try_downcast(element).map(|label| {
            let size = label.text_style_data.font_size.map(f32::from);
            (label.text.to_string(), node.layout().area, size)
        })
    })
}

#[test]
fn a_row_keeps_its_key_when_others_come_go_or_change_title() {
    let mut keys = Keys::default();
    let mut of =
        |titles: &'static [&'static str]| keys.of(titles.iter().map(|title| Cow::Borrowed(*title)));
    let first = of(&["Name", "Mail", ""]);
    assert_eq!(of(&["Name", "Mail", ""]), first);
    let more = of(&["New", "Name", "Mail", ""]);
    assert_eq!(more[1..], first);
    assert!(!first.contains(&more[0]));
    assert_eq!(of(&["New", "Name", "Mail (2)", ""]), more);
    assert_eq!(of(&["Mail (2)", "Name"]), [more[2], more[1]]);
    assert_eq!(of(&[]), Vec::<u64>::new());
    let same = of(&["", "", ""]);
    assert!(same[0] != same[1] && same[1] != same[2]);
}

type Shown = (State<bool>, State<String>);

thread_local!(static SHOWN: std::cell::Cell<Option<Shown>> = const { std::cell::Cell::new(None) });

#[test]
fn the_focus_stays_in_its_field_when_a_row_and_a_section_appear_above() {
    for columns in [false, true] {
        let form = move || {
            let (name, mail) = (use_state(String::new), use_state(String::new));
            let error = use_state(|| false);
            SHOWN.set(Some((error, mail)));
            let error = *error.read();
            let name = Row::new("Name").control(TextField::new(name, "Name"));
            let mail = Row::new("Mail").control(TextField::new(mail, "Mail"));
            let form = Form::new().style(move |style| FormStyle { columns, ..style });
            if error {
                let taken = Row::value("Error", "Taken");
                form.section(Section::new().row(Row::value("Notice", "Read this")))
                    .section(Section::new().row(name).row(taken).row(mail))
            } else {
                form.section(Section::new().row(name).row(mail))
            }
        };
        let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        window.press_key(Key::Named(NamedKey::Tab));
        window.press_key(Key::Named(NamedKey::Tab));
        window.sync_and_update();
        let (mut error, mail) = SHOWN.get().expect("the states");
        window.run_in(|| error.set(true));
        window.sync_and_update();
        window.write_text("a@b.c");
        window.sync_and_update();
        assert_eq!(&*mail.peek(), "a@b.c", "{columns}");
    }
}

#[test]
fn a_row_stays_mounted_when_one_or_a_title_appears_above_it() {
    use crate::elements::tests::Counted;
    thread_local!(static MORE: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) });
    for title in [false, true] {
        let form = move || {
            let more = use_state(|| false);
            MORE.set(Some(more));
            let row = Row::new("Name").control(rect().child(Counted));
            let above = Row::value("Notice", "Read this");
            Form::new().section(match (*more.read(), title) {
                (true, true) => Section::titled("Person").row(row),
                (true, false) => Section::new().row(above).row(row),
                (false, _) => Section::new().row(row),
            })
        };
        let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
        window.sync_and_update();
        Counted::take();
        let mut more = MORE.get().expect("the state");
        window.run_in(|| more.set(true));
        window.sync_and_update();
        window.sync_and_update();
        assert_eq!(Counted::take(), 0, "title: {title}");
    }
}

#[test]
fn a_secure_field_takes_the_row_of_a_form_as_a_text_field_does() {
    let form = || {
        let (text, secret) = (use_state(String::new), use_state(Default::default));
        Form::new().section(
            Section::new()
                .row(Row::new("Name").control(TextField::new(text, "Name").prompt("Needed")))
                .row(Row::new("Name").control(SecureField::new(secret, "Name").prompt("Needed"))),
        )
    };
    let (mut window, _) = TestingRunner::new(form, Size2D::new(460.0, 300.0), |_| {}, 1.0);
    window.sync_and_update();
    let fields = window.find_many(|node, element| {
        let role = element.accessibility().builder.role();
        let field = [
            AccessibilityRole::TextInput,
            AccessibilityRole::PasswordInput,
        ];
        let area = node.layout().area;
        let bordered = element
            .style()
            .borders
            .iter()
            .any(|border| border.is_visible());
        field
            .contains(&role)
            .then(|| (area.min_x(), area.size, bordered))
    });
    let [text, secret] = fields[..] else {
        panic!("two fields")
    };
    assert_eq!(text, secret);
    assert!(!secret.2);
    let help = window.find_many(|node, element| {
        let label = freya_core::prelude::Label::try_downcast(element)?;
        (label.text == "Needed").then(|| node.layout().area.max_x())
    });
    let end = secret.0 + secret.1.width - ctdesign::TEXT_FIELD.plain_padding_x;
    assert_eq!(help.last(), Some(&end));
}

#[test]
fn a_detail_sits_two_points_under_its_title() {
    let texts = texts();
    let area = |wanted: &str| {
        let found = texts.iter().find(|(text, ..)| text == wanted);
        found.map(|(_, area, _)| *area).expect("the text")
    };
    assert_eq!(
        area("Read a minute ago").min_y() - area("Status").max_y(),
        2.0
    );
}

#[test]
fn a_form_in_columns_reaches_the_edges() {
    let form = || {
        Form::new()
            .style(FormStyle::columns)
            .section(Section::new().row(Row::value("Status", "Normal")))
    };
    let (mut window, _) = TestingRunner::new(form, Size2D::new(320.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    let row = window.find(|node, element| {
        let area = node.layout().area;
        (element.layout().layout.direction == Direction::Horizontal && area.height() < 100.0)
            .then_some(area)
    });
    let row = row.expect("the row");
    assert_eq!((row.min_x(), row.max_x()), (0.0, 320.0));
}

#[test]
fn a_badge_is_smaller_than_a_value() {
    let texts = texts();
    let size = |wanted: &str| {
        let found = texts.iter().find(|(text, ..)| text == wanted);
        found.and_then(|(_, _, size)| *size).expect("the size")
    };
    assert_eq!((size("Off"), size("Normal")), (10.0, 13.0));
    assert_eq!(size("On"), 13.0);
}

#[test]
fn a_value_is_on_the_line_of_its_title() {
    let texts = texts();
    let area = |wanted: &str| {
        let found = texts.iter().find(|(text, ..)| text == wanted);
        found.map(|(_, area, _)| *area).expect("the text")
    };
    assert_eq!(area("Normal").min_y(), area("Status").min_y());
    assert_eq!(area("On").min_y(), area("FileVault").min_y());
    assert_eq!(area("Normal").max_x() - area("On").max_x(), 17.0);
}
