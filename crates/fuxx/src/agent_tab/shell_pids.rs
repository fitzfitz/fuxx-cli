//! Background shells known only by their process (M11bj: Gemini's "moved to background (PID: N)"; Gemini says
//! nothing when one ends): while any runs, each `PID_EVERY` the tab checks off the UI thread whether its process is
//! still there; one that is gone ends through the tab's own event path, so its row, the shells tab and the banner
//! follow as for any agent's end. fuxx never stops a process it didn't start.

use std::time::Duration;

use gpui::{AppContext as _, Context};

use super::AgentTab;
use fuxx_agent::providers::{Event, ShellEnd};

/// How often a watched process is checked.
const PID_EVERY: Duration = Duration::from_secs(1);

impl AgentTab {
    /// A shell known only by its process started: watch until none is left running.
    pub(crate) fn watch_shell_pids(&mut self, cx: &mut Context<Self>) {
        if self.pid_watch.is_some() {
            return;
        }
        self.pid_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PID_EVERY).await;
                let pids = this
                    .update(cx, |this, _| this.conversation.shells().watched_pids())
                    .unwrap_or_default();
                if pids.is_empty() {
                    let _ = this.update(cx, |this, _| this.pid_watch = None);
                    break;
                }
                let gone: Vec<u32> = cx
                    .background_spawn(async move {
                        pids.into_iter()
                            .filter(|&pid| !i32::try_from(pid).is_ok_and(fuxx_base::proc::alive))
                            .collect()
                    })
                    .await;
                let kept = this.update(cx, |this, cx| {
                    let ended: Vec<Event> = this
                        .conversation
                        .shells()
                        .gone_pids(|pid| !gone.contains(&pid))
                        .into_iter()
                        .map(|id| Event::ShellEnded {
                            id,
                            end: ShellEnd::Done,
                            output: None,
                        })
                        .collect();
                    if !ended.is_empty() {
                        this.on_events(ended, cx);
                    }
                });
                if kept.is_err() {
                    break;
                }
            }
        }));
    }
}
