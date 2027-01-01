//! fuxx's actions as ACP's: a message (its images, or their markers for an agent that takes none), an answer to an ask,
//! a stop, a live setting by the agent's own option ids, "Ask Main about it" as a message. Every action is decided
//! here (an exhaustive match), so a new one forces a choice. Owns: nothing; the adapter's asks and option ids.

use super::adapter::AcpTranslator;
use super::asks::Ask;
use super::catalog::{EFFORT, MODEL};
use super::drafts;
use crate::providers::Action;
use fuxx_acp::{AcpAction, ImageBlock, SessionId};

impl AcpTranslator {
    pub(super) fn action(&mut self, action: &Action) -> Option<AcpAction> {
        Some(match action {
            Action::Send {
                text,
                images,
                files,
                id,
            } => AcpAction::Send {
                tag: id.clone(),
                text: text.clone(),
                files: files.clone(),
                images: images
                    .iter()
                    .map(|p| ImageBlock {
                        mime_type: p.media_type.to_string(),
                        data: p.data.to_string(),
                        // An agent that takes no images gets the picture's marker in the text (`[Image #1]`).
                        path: p.label.as_deref().unwrap_or_default().to_string(),
                    })
                    .collect(),
            },
            Action::Allow { id } => AcpAction::Allow {
                ask: self.permission(id)?,
            },
            Action::AlwaysAllow { id } => AcpAction::AlwaysAllow {
                ask: self.permission(id)?,
            },
            Action::Deny { id, .. } => match self.asks.remove(id)? {
                Ask::Permission(ask) => AcpAction::Deny { ask },
                Ask::Question(ask, _) => AcpAction::Skip { ask },
            },
            Action::Answer { id, answers } => match self.asks.remove(id)? {
                Ask::Question(ask, questions) => AcpAction::Answer {
                    ask,
                    answers: drafts::answers(&questions, answers),
                },
                Ask::Permission(_) => return None,
            },
            Action::Interrupt => AcpAction::Interrupt,
            Action::ReadLimits => AcpAction::ReadLimits,
            Action::NewConversation => AcpAction::NewSession,
            Action::Compact => AcpAction::Compact,
            Action::StopSubagent { lane } => AcpAction::StopSubagent {
                lane: SessionId(lane.clone()),
            },
            Action::SetMode { mode } => {
                self.own_calls.mode_asked(mode);
                AcpAction::SetMode(mode.clone())
            }
            Action::SetModel { model } => AcpAction::SetConfig {
                option: self.options.get(MODEL)?.clone(),
                value: model.clone(),
            },
            Action::SetEffort { effort } => AcpAction::SetConfig {
                option: self.options.get(EFFORT)?.clone(),
                value: effort.clone(),
            },
            // The closing bar's "Ask Main about it" on a lane: a message to the main agent naming the subagent (I5;
            // the same words as agy's stream translator).
            Action::About {
                label, text, live, ..
            } => {
                let state = if *live {
                    "which is still working"
                } else {
                    "which has finished"
                };
                let label = label.replace('"', "'").replace('\n', " ");
                AcpAction::Send {
                    text: format!("About your subagent \"{label}\", {state}:\n\n{text}"),
                    images: Vec::new(),
                    files: Vec::new(),
                    tag: None,
                }
            }
            // ■ on a shell its agent said it can stop (M11bj: Codex's).
            Action::StopShell { id } => AcpAction::StopShell { id: id.clone() },
            // Not offered over ACP (gaps in note 95): `Provider` says so, so the tab never sends them.
            Action::Relay { .. }
            | Action::AllowInto { .. }
            | Action::RewindFiles { .. }
            | Action::CancelQueued { .. } => return None,
        })
    }
}
