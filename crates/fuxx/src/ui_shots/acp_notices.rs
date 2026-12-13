//! M11av's notice scenes (chore after M11av): a resumed ACP tab whose agent starts another conversation, and an ACP
//! tab whose program isn't installed — said once, in fuxx's words.

use gpui::AnyWindowHandle;

use super::Scene;
use super::acp::{ASK, DIMS, visual};
use super::agent::{feed, scene_with};
use crate::agent_tab::AgentTab;
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::{Event, Start, by_name};

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[
    visual("acp-resume-notice", acp_resume_notice),
    visual("acp-install-missing", acp_install_missing),
];

fn shows_error_or_notice(t: &AgentTab, words: &str) -> bool {
    t.shot_items()
        .iter()
        .any(|i| matches!(i, Item::Notice(x) | Item::Error(x) if x.contains(words)))
}

/// A resumed Claude ACP tab whose agent starts another conversation: the tab says the resume failed, once; no
/// "Conversation restored" (an ACP agent replays its history itself).
fn acp_resume_notice() {
    let provider = by_name("claude+acp").expect("Claude over ACP");
    let start = Start {
        resume: Some("old-session".into()),
        ..super::agent::start()
    };
    scene_with(
        provider,
        start,
        "acp-resume-notice",
        DIMS,
        |n, cx, _: AnyWindowHandle, tab| {
            // Booted (an ACP agent's history comes from the agent: none read here), then a message: the run resumes.
            feed(cx, tab, |t, cx| t.shot_history(Vec::new(), cx));
            feed(cx, tab, |t, cx| t.send(ASK.into(), cx));
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Started {
                        conversation: "new-session".into(),
                        model: Some("opus".into()),
                    }],
                    cx,
                )
            });
            cx.update(|cx| {
                let t = tab.read(cx);
                assert!(
                    shows_error_or_notice(t, crate::agent_tab::BAD_RESUME_NOTICE),
                    "{n}: the failed resume is said"
                );
                assert!(
                    !shows_error_or_notice(t, crate::agent_tab::RESTORED_NOTICE),
                    "{n}: no \"Conversation restored\""
                );
            });
        },
    );
}

/// A Claude ACP tab whose program isn't there: the install line, not the OS's words.
fn acp_install_missing() {
    let provider = by_name("claude+acp").expect("Claude over ACP");
    let start = Start {
        cwd: "/".into(),
        ..super::agent::start()
    };
    scene_with(
        provider,
        start,
        "acp-install-missing",
        DIMS,
        |n, cx, _: AnyWindowHandle, tab| {
            feed(cx, tab, |t, cx| {
                t.shot_process(
                    fuxx_agent::agent_process::ProcessEvent::SpawnFailed(
                        "No such file or directory (os error 2)".into(),
                    ),
                    cx,
                )
            });
            cx.update(|cx| {
                assert!(
                    shows_error_or_notice(tab.read(cx), "isn't installed. Install it with"),
                    "{n}"
                )
            });
        },
    );
}
