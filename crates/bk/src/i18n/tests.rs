use super::*;

#[test]
fn spanish_has_the_ids_of_english_and_no_locale_has_more() {
    let unmatched =
        ctappearance::language::unmatched_ids(|| fluent_language_loader!(), &Localizations);
    assert!(unmatched.is_empty(), "{unmatched:?}");
}
