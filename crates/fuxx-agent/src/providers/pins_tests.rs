//! Pins for Arch 2c (the providers moving into `fuxx-agent`): how every recorded agent stream
//! reads as a conversation, and each agent's launch lines. A diff here is a change you would see.

use super::*;
use crate::agent_conversation::Conversation;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/providers/fixtures")
}

/// Every stdout recording (`<provider>-….jsonl`, not a transcript read as history) as the
/// conversation its provider's translator makes of it.
#[test]
fn fixture_conversations_are_unchanged() {
    let mut names: Vec<String> = std::fs::read_dir(fixtures_dir())
        .expect("the fixtures folder")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".jsonl") && !n.contains("transcript"))
        .collect();
    names.sort();
    let mut pinned = 0;
    for name in names {
        let Some(provider) = name.split('-').next().and_then(by_name) else {
            continue;
        };
        let text = std::fs::read_to_string(fixtures_dir().join(&name)).expect("a fixture");
        let mut t = provider.translator();
        let mut c = Conversation::new();
        c.you("go".into(), Vec::new());
        for line in text.lines() {
            for e in t.decode(line) {
                c.apply(e);
            }
        }
        let stem = name.trim_end_matches(".jsonl").to_string();
        insta::with_settings!({ prepend_module_to_snapshot => false }, {
            insta::assert_debug_snapshot!(stem, (c.items(), c.lanes()));
        });
        pinned += 1;
    }
    assert!(pinned > 40, "only {pinned} fixtures pinned");
}

/// Each agent's command lines: a resumed start, a fresh branched one, and its own terminal UI.
#[test]
fn provider_launch_lines_are_unchanged() {
    let resumed = Start {
        cwd: PathBuf::from("/Users/me/proj"),
        resume: Some("11111111-2222-3333-4444-555555555555".into()),
        new_id: None,
        mode: Some("plan".into()),
        model: Some("opus".into()),
        effort: Some("high".into()),
        extra_args: vec!["--verbose".into()],
        branch: None,
        env: vec![("CLAUDE_CONFIG_DIR".into(), "/Users/me/.claude-work".into())],
    };
    let branched = Start {
        resume: None,
        new_id: Some("66666666-7777-8888-9999-000000000000".into()),
        branch: Some(Branch {
            from: "11111111-2222-3333-4444-555555555555".into(),
            at: Some("msg-1".into()),
        }),
        ..resumed.clone()
    };
    let ids = [
        "claude",
        "agy",
        "codex",
        "gemini",
        "opencode",
        "claude+acp",
        "agy+acp",
        "codex+acp",
        "gemini+acp",
        "opencode+acp",
    ];
    let lines: Vec<_> = ids
        .iter()
        .filter_map(|id| Some((id, by_name(id)?)))
        .map(|(id, p)| {
            (
                id,
                p.info().name,
                p.program(),
                p.info().logo,
                p.argv(&resumed),
                p.argv(&branched),
                p.classic_argv("abc123"),
            )
        })
        .collect();
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_debug_snapshot!("provider_launch_lines", lines);
    });
}
