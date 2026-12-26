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
            insta::assert_debug_snapshot!(stem, (c.items(), c.lanes(), c.status()));
        });
        pinned += 1;
    }
    assert!(pinned > 40, "only {pinned} fixtures pinned");
}

/// Every native agent's recording (`fuxx-acp`'s fixtures: what Claude, agy, Gemini and opencode
/// sent over their protocol) as the conversation its native tab makes of it, and its status.
#[test]
fn native_conversations_are_unchanged() {
    use crate::providers::test_support::{acp_start, acp_translator, decode_lines};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuxx-acp/tests/fixtures");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("fuxx-acp's fixtures")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("acp-") && n.ends_with(".jsonl"))
        .collect();
    names.sort();
    let (mut pinned, mut skipped) = (0, Vec::new());
    for name in names {
        let agent = name
            .trim_start_matches("acp-")
            .split('-')
            .next()
            .unwrap_or("");
        let id = format!("{agent}+acp");
        if by_name(&id).is_none() {
            skipped.push(name);
            continue;
        }
        let text = std::fs::read_to_string(dir.join(&name)).expect("a fixture");
        let mut t = acp_translator(&id, &acp_start(None));
        let mut c = Conversation::new();
        c.you("go".into(), Vec::new());
        for e in decode_lines(&mut t, &text).0 {
            c.apply(e);
        }
        let stem = format!("native-{}", name.trim_end_matches(".jsonl"));
        insta::with_settings!({ prepend_module_to_snapshot => false }, {
            insta::assert_debug_snapshot!(stem, (c.items(), c.lanes(), c.status()));
        });
        pinned += 1;
    }
    assert!(
        skipped.is_empty(),
        "recordings of no native agent: {skipped:?}"
    );
    assert!(pinned > 0, "no native recording found");
}

/// Each agent's command lines: a resumed start, a fresh branched one, and its own terminal UI.
#[test]
fn provider_launch_lines_are_unchanged() {
    let resumed = Start {
        tools: None,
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

/// M11bj review: the turn-end rule reads a command still running at its turn's end as a background shell, so a
/// translator that never ends a call would show one. No recording (stream or native) leaves a shell running unless
/// it recorded one on purpose (`background`, `daemon`).
#[test]
fn no_recording_leaves_a_shell_running() {
    use crate::providers::test_support::{acp_start, acp_translator, decode_lines};
    let on_purpose = |name: &str| name.contains("background") || name.contains("daemon");
    let mut checked = 0;
    let mut running = Vec::new();
    let stream = std::fs::read_dir(fixtures_dir()).expect("the fixtures folder");
    for name in stream.filter_map(|e| e.ok()?.file_name().into_string().ok()) {
        if !name.ends_with(".jsonl") || name.contains("transcript") || on_purpose(&name) {
            continue;
        }
        let Some(provider) = name.split('-').next().and_then(by_name) else {
            continue;
        };
        let text = std::fs::read_to_string(fixtures_dir().join(&name)).expect("a fixture");
        let mut t = provider.translator();
        let mut c = Conversation::new();
        c.you("go".into(), Vec::new());
        text.lines()
            .flat_map(|l| t.decode(l))
            .for_each(|e| c.apply(e));
        let (done, all) = c.shells().counts();
        if done < all {
            running.push(name);
        }
        checked += 1;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuxx-acp/tests/fixtures");
    for name in std::fs::read_dir(&dir)
        .expect("fuxx-acp's fixtures")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
    {
        if !name.starts_with("acp-") || !name.ends_with(".jsonl") || on_purpose(&name) {
            continue;
        }
        let agent = name
            .trim_start_matches("acp-")
            .split('-')
            .next()
            .unwrap_or("");
        let id = format!("{agent}+acp");
        if by_name(&id).is_none() {
            continue;
        }
        let text = std::fs::read_to_string(dir.join(&name)).expect("a fixture");
        let mut t = acp_translator(&id, &acp_start(None));
        let mut c = Conversation::new();
        c.you("go".into(), Vec::new());
        decode_lines(&mut t, &text)
            .0
            .into_iter()
            .for_each(|e| c.apply(e));
        let (done, all) = c.shells().counts();
        if done < all {
            running.push(name);
        }
        checked += 1;
    }
    assert!(checked > 60, "only {checked} recordings read");
    assert!(running.is_empty(), "a shell left running: {running:?}");
}
