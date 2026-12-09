use super::*;
use std::path::PathBuf;

fn preset(name: &str) -> Preset {
    Preset {
        name: name.to_string(),
        command: name.to_string(),
    }
}

#[test]
fn rows_are_folder_presets_then_plain() {
    assert_eq!(
        rows(3),
        vec![
            Row::Folder,
            Row::Preset(0),
            Row::Preset(1),
            Row::Preset(2),
            Row::Plain
        ]
    );
    assert_eq!(rows(0), vec![Row::Folder, Row::Plain]);
}

#[test]
fn step_wraps() {
    let r = rows(2);
    assert_eq!(step(&r, Row::Plain, true), Row::Folder);
    assert_eq!(step(&r, Row::Folder, false), Row::Plain);
    assert_eq!(step(&r, Row::Folder, true), Row::Preset(0));
    assert_eq!(step(&r, Row::Preset(1), true), Row::Plain);
    assert_eq!(step(&r, Row::Preset(0), false), Row::Folder);
}

#[test]
fn default_row_picks_the_first_found() {
    use Found::*;
    assert_eq!(default_row(&[Checking; 3]), Row::Preset(0));
    assert_eq!(default_row(&[No, Yes, Yes]), Row::Preset(1));
    assert_eq!(default_row(&[No, No]), Row::Plain);
    assert_eq!(default_row(&[Unknown, No]), Row::Preset(0));
    assert_eq!(default_row(&[]), Row::Plain);
}

#[test]
fn start_launch_leaves_home_without_a_folder() {
    let home = PathBuf::from("/Users/me");
    let plain = start_launch(&home, Some(&home), &Choice::Plain);
    assert_eq!(plain.saved.project, None);
    assert_eq!(plain.saved.preset, None);
    assert!(!plain.run_preset);

    let codex = preset("codex");
    let app = start_launch(
        Path::new("/w/app"),
        Some(&home),
        &Choice::Preset(codex.clone()),
    );
    assert_eq!(app.saved.project, Some(PathBuf::from("/w/app")));
    assert_eq!(app.saved.preset, Some(codex));
    assert!(app.run_preset);

    // No home known: any folder is a project.
    let any = start_launch(Path::new("/Users/me"), None, &Choice::Plain);
    assert_eq!(any.saved.project, Some(PathBuf::from("/Users/me")));
}

#[test]
fn pick_effect_replaces_only_an_alone_first_terminal() {
    let first = Origin::FirstRun { over: 1 };
    let agent = Choice::Preset(preset("claude"));
    let open = |close_after| Effect::Open { close_after };
    assert_eq!(
        pick_effect(first, true, &Choice::Plain, true),
        Effect::JustClose
    );
    assert_eq!(pick_effect(first, true, &agent, true), open(Some(1)));
    assert_eq!(
        pick_effect(first, true, &Choice::Plain, false),
        open(Some(1))
    );
    assert_eq!(pick_effect(first, false, &agent, false), open(None));
    assert_eq!(
        pick_effect(Origin::Help, true, &Choice::Plain, true),
        open(None)
    );
}

/// Chore 41: with an agent chosen in the home folder, the card says agents work where they
/// start; a plain terminal, or a project, says nothing.
#[test]
fn folder_nudge_only_for_an_agent_at_home() {
    let agent = Choice::Preset(preset("claude"));
    assert!(folder_nudge(true, &agent));
    assert!(!folder_nudge(true, &Choice::Plain));
    assert!(!folder_nudge(false, &agent));
}

/// Chore 41: a built-in agent not found on the PATH shows how to install it (by its
/// program, so `claude --model sonnet` is still Claude); found, or a program fuxx has no
/// command for, nothing.
#[test]
fn install_hint_for_a_missing_builtin() {
    let claude = preset("claude");
    assert_eq!(
        install_hint(Found::No, &claude),
        Some("curl -fsSL https://claude.ai/install.sh | bash")
    );
    let sonnet = Preset {
        name: "sonnet".into(),
        command: "claude --model sonnet".into(),
    };
    assert!(install_hint(Found::No, &sonnet).is_some(), "by its program");
    assert_eq!(install_hint(Found::Yes, &claude), None);
    assert_eq!(install_hint(Found::Checking, &claude), None);
    assert_eq!(install_hint(Found::Unknown, &claude), None);
    assert_eq!(install_hint(Found::No, &preset("aider")), None);
}

#[test]
fn labels_follow_the_choice() {
    assert_eq!(
        start_label(&Choice::Preset(preset("claude"))),
        "Start claude"
    );
    assert_eq!(start_label(&Choice::Plain), "Open Terminal");
    assert_eq!(status_word(Found::Checking), Some("Checking\u{2026}"));
    assert_eq!(status_word(Found::No), Some("Not found on your PATH"));
    assert_eq!(status_word(Found::Yes), None);
    assert_eq!(status_word(Found::Unknown), None);
}
