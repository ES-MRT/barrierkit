use super::*;

#[test]
fn a_glob_matches_either_case_of_each_letter_that_has_one() {
    assert_eq!(glob("tar.gz"), "*.[tT][aA][rR].[gG][zZ]");
    assert_eq!(glob("maß2"), "*.[mM][aA]ß2");
}
