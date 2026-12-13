//! M11aq: the commit message an agent is asked for (✦), and what fuxx keeps of its answer.

use super::*;
use fuxx_git::commit::StagedDiff;

#[test]
fn each_agent_writes_a_message_once_in_text() {
    let claude = claude::CLAUDE
        .message_probe("say it")
        .expect("claude writes");
    assert_eq!(
        claude.argv,
        [
            "claude",
            "-p",
            "say it",
            "--output-format",
            "text",
            "--model",
            "haiku",
            "--no-session-persistence",
            "--tools",
            ""
        ],
        "no tools: it only writes (the review: it never commits)"
    );
    let agy = agy::AGY.message_probe("say it").expect("agy writes");
    assert_eq!(agy.argv, ["agy", "-p", "say it", "--output-format", "text"]);
}

#[test]
fn the_prompt_carries_the_diff_and_says_what_was_left_out() {
    let diff = StagedDiff {
        text: "+changed\n".into(),
        skipped: vec![".env".into()],
        cut: true,
    };
    let prompt = commit_message_prompt(&diff);
    assert!(prompt.contains("+changed"), "{prompt}");
    assert!(prompt.contains(".env"), "names what was left out: {prompt}");
    assert!(prompt.contains("72"), "one short line: {prompt}");
    assert!(
        prompt.to_lowercase().contains("cut"),
        "says it was cut: {prompt}"
    );
}

#[test]
fn only_the_message_line_is_kept() {
    assert_eq!(
        clean_message("Add commit field\n").as_deref(),
        Some("Add commit field")
    );
    assert_eq!(
        clean_message("```\nFix the bar\n```").as_deref(),
        Some("Fix the bar"),
        "out of a fence"
    );
    assert_eq!(
        clean_message("\"Fix it\"").as_deref(),
        Some("Fix it"),
        "unquoted"
    );
    assert_eq!(
        clean_message("Commit message: Fix it").as_deref(),
        Some("Fix it"),
        "no label"
    );
    assert_eq!(
        clean_message("\n\nFirst line\n\nA body").as_deref(),
        Some("First line"),
        "the first line"
    );
    assert_eq!(clean_message("  \n```\n```\n"), None, "nothing");
}

#[test]
fn no_fixture_names_a_real_home() {
    // Recordings are scrubbed (`scripts/record-agent-fixture.py`): a home folder shows as
    // `~` or `/Users/me`, never someone's. The pins' snapshots too (Arch 2c): what a translator
    // makes of a recording must not carry the home of whoever ran it.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/providers");
    let files = ["fixtures", "snapshots"]
        .iter()
        .flat_map(|d| std::fs::read_dir(src.join(d)).unwrap());
    for entry in files {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for (i, _) in text.match_indices("/Users/") {
            let rest = &text[i + "/Users/".len()..];
            assert!(
                rest.starts_with("me/") || rest.starts_with("me\"") || rest.starts_with("me "),
                "{}: a real home folder at byte {i}",
                path.display()
            );
        }
    }
}

#[test]
fn a_program_is_found_on_the_path() {
    assert!(on_path("sh", Some("/usr/bin:/bin")));
    assert!(!on_path("fuxx-no-such-program", Some("/usr/bin:/bin")));
    assert!(!on_path("sh", Some("")), "nowhere to look");
}
