use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{NSNotFound, NSRange, NSString};

pub(crate) fn ready() -> bool {
    true
}

pub(crate) async fn loaded() {}

pub(crate) fn correctly_spelled(word: &str) -> bool {
    let found = NSSpellChecker::sharedSpellChecker()
        .checkSpellingOfString_startingAt(&NSString::from_str(word), 0);
    found.location == NSNotFound as usize
}

// With no language the checker guesses one from the word alone and often finds no guesses, so each preferred language is tried.
pub(crate) fn guesses(word: &str) -> Vec<String> {
    let checker = NSSpellChecker::sharedSpellChecker();
    let word = NSString::from_str(word);
    let in_language = |language: Option<&NSString>| {
        checker
            .guessesForWordRange_inString_language_inSpellDocumentWithTag(
                NSRange::new(0, word.length()),
                &word,
                language,
                0,
            )
            .map(|guesses| guesses.iter().map(|guess| guess.to_string()).collect())
            .unwrap_or_default()
    };
    std::iter::once(in_language(None))
        .chain(
            checker
                .userPreferredLanguages()
                .iter()
                .map(|language| in_language(Some(&language))),
        )
        .find(|guesses: &Vec<String>| !guesses.is_empty())
        .unwrap_or_default()
}

pub(crate) fn learn(word: String) {
    NSSpellChecker::sharedSpellChecker().learnWord(&NSString::from_str(&word));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_checker_flags_a_misspelling_and_guesses_the_word() {
        assert!(correctly_spelled("sentence"));
        assert!(!correctly_spelled("misteaks"));
        assert!(!guesses("misteaks").is_empty());
    }
}
