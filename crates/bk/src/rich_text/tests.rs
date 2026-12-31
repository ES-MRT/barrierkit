use super::*;

fn run(range: Range<usize>, set: impl Fn(&mut RunStyle)) -> StyleRun {
    let mut style = RunStyle::default();
    set(&mut style);
    StyleRun { range, style }
}

#[test]
fn the_last_run_over_a_character_wins_in_its_look_and_in_its_link() {
    let linked = |url: &'static str| move |style: &mut RunStyle| style.link = Some(url.to_owned());
    let runs = [run(0..6, linked("first")), run(2..4, linked("last"))];
    assert_eq!(link_at(&runs, 1), Some("first"));
    assert_eq!(link_at(&runs, 3), Some("last"));
    let merged = Stretches::new(&runs, 5).merged();
    let ranges: Vec<Range<usize>> = merged.into_iter().map(|run| run.range).collect();
    assert_eq!(ranges, [0..2, 2..4, 4..5]);
}

#[test]
fn an_edit_moves_the_runs_after_it_and_what_is_typed_inherits_all_but_the_link() {
    let bold = |style: &mut RunStyle| style.bold = true;
    let link = |style: &mut RunStyle| {
        style.bold = true;
        style.link = Some("url".to_owned());
    };
    let runs = [run(0..2, link), run(4..6, bold)];
    assert_eq!(
        restyle_after_edit(&runs, "éa cde", "éaxy cde"),
        [run(0..2, link), run(2..4, bold), run(6..8, bold)]
    );
    assert_eq!(
        restyle_after_edit(&runs, "éa cde", "éde"),
        [run(0..1, link), run(1..3, bold)]
    );
    assert_eq!(restyle_after_edit(&runs, "éa cde", ""), []);
}

#[test]
fn a_backward_or_far_range_changes_nothing_and_does_not_panic() {
    let runs = [run(0..2, |style| style.italic = true)];
    #[expect(clippy::reversed_empty_ranges)]
    for range in [5..1, 9..12] {
        assert_eq!(toggle(&runs, 4, range, Emphasis::Bold), runs);
    }
    assert_eq!(
        toggle(&runs, 4, 1..9, Emphasis::Bold)[1],
        run(1..2, |style| {
            style.italic = true;
            style.bold = true;
        })
    );
}
