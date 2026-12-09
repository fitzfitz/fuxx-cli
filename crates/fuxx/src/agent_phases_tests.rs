use super::*;

#[test]
fn reads_and_searches_are_looking_around() {
    assert_eq!(phase_of(Glyph::Read), Phase::Looking);
    assert_eq!(phase_of(Glyph::Search), Phase::Looking);
    assert_eq!(Phase::Looking.word(), "Looking around");
}

#[test]
fn commands_ran() {
    assert_eq!(phase_of(Glyph::Command), Phase::Ran);
    assert_eq!(phase_of(Glyph::Script), Phase::Ran);
    assert_eq!(phase_of(Glyph::Running), Phase::Ran);
}

#[test]
fn edits_are_changing() {
    assert_eq!(phase_of(Glyph::Edit), Phase::Changing);
}

#[test]
fn checks_are_checking() {
    for g in [
        Glyph::Passed,
        Glyph::Failed,
        Glyph::Planned,
        Glyph::Check,
        Glyph::Cleared,
    ] {
        assert_eq!(phase_of(g), Phase::Checking, "{g:?}");
    }
}

#[test]
fn bands_merge_runs_of_one_phase() {
    use Phase::*;
    assert_eq!(
        bands(&[Looking, Looking, Ran, Changing, Changing]),
        [(Looking, 0..2), (Ran, 2..3), (Changing, 3..5)]
    );
    assert_eq!(bands(&[]), []);
    assert_eq!(
        bands(&[Looking, Ran, Looking]),
        [(Looking, 0..1), (Ran, 1..2), (Looking, 2..3)]
    );
}

#[test]
fn the_column_tip_names_the_action() {
    assert_eq!(
        column_tip(4, "Read tab_bar.rs, lines 1280–1296"),
        "#5 · Read tab_bar.rs, lines 1280–1296"
    );
}
