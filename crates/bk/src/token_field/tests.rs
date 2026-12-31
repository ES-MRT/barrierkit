use super::*;

#[test]
fn commit_token_trims_commas_and_skips_blank_drafts() {
    let mut tokens = Vec::new();
    assert!(commit_token(&mut tokens, " mail@example.com, "));
    assert!(!commit_token(&mut tokens, ",,"));
    assert!(!commit_token(&mut tokens, "  "));
    assert_eq!(tokens, ["mail@example.com"]);
}

#[test]
fn backspace_selects_the_last_token_then_removes_it() {
    assert_eq!(
        token_selection(None, 3, TokenKey::Backspace),
        (Some(2), None)
    );
    assert_eq!(
        token_selection(Some(2), 3, TokenKey::Backspace),
        (None, Some(2))
    );
    assert_eq!(token_selection(None, 0, TokenKey::Backspace), (None, None));
    assert_eq!(token_selection(None, 3, TokenKey::Delete), (None, None));
}

#[test]
fn arrows_move_the_selection_and_right_past_the_last_returns_to_the_text() {
    assert_eq!(token_selection(Some(0), 3, TokenKey::Left), (Some(0), None));
    assert_eq!(
        token_selection(Some(1), 3, TokenKey::Right),
        (Some(2), None)
    );
    assert_eq!(token_selection(Some(2), 3, TokenKey::Right), (None, None));
}
