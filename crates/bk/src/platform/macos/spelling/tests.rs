use super::*;

#[test]
fn the_system_checker_flags_a_misspelling_and_guesses_the_word() {
    assert!(correctly_spelled("sentence"));
    assert!(!correctly_spelled("misteaks"));
    assert!(!guesses("misteaks").is_empty());
}
