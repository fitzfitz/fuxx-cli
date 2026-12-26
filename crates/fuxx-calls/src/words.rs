//! Every sentence a call puts in front of an agent or in a chat: who a message is from, what an `@tab:` pill means,
//! how an ask ended. Must not: decide anything.

use crate::calls::Waiting;
use crate::handle;

/// The longest message, answer or read handed to an agent, in characters.
pub const MAX_CHARS: usize = 40_000;

const FROM: &str = "From the fuxx tab ";
/// Without it a called agent calls the asking tab back in most runs, needing your approval for nothing; with these
/// words none did in 18 (Claude and Codex, 2026-12-27).
const REPLY: &str = "). Your final message is sent back to it as the answer; don't call its tab";

/// `message` as the called tab gets it: one line saying who asks, then the message. In the text itself, so the agent
/// reads it and a chat restored later still has it (`marked`).
pub fn mark(from: &str, agent: &str, message: &str) -> String {
    format!("{FROM}{from} ({agent}{REPLY}:\n\n{message}")
}

/// Who sent a message `mark` made, and the message; none for your own.
pub fn marked(said: &str) -> Option<(&str, &str)> {
    let (line, message) = said.strip_prefix(FROM)?.split_once(":\n\n")?;
    let (from, agent) = line.strip_suffix(REPLY)?.split_once(" (")?;
    let is_handle = handle::clean(from).as_deref() == Some(from);
    (is_handle && !agent.contains('\n')).then_some((from, message))
}

const NOTE: &str = "(@tab:";
const NOTE_IS: &str = " is another agent tab open in fuxx: ";
const NOTE_END: &str =
    ". Reach it with the fuxx_tabs tools: read_tab to look at its chat, ask_tab to ask it.)";

/// What a message naming `@tab:<handle>` tells your agent about that tab.
pub fn note(handle: &str, agent: &str, folder: &str) -> String {
    format!("{NOTE}{handle}{NOTE_IS}{agent} in {folder}{NOTE_END}")
}

/// Whether `line` is one `note` made, and nothing that only looks like it.
fn is_note(line: &str) -> bool {
    let about = (line.strip_prefix(NOTE)).and_then(|l| l.strip_suffix(NOTE_END));
    about
        .and_then(|about| about.split_once(NOTE_IS))
        .is_some_and(|(name, place)| {
            handle::clean(name).as_deref() == Some(name) && !place.contains('\n')
        })
}

/// `said` as you typed it: without the notes `note` put after it.
pub fn without_notes(said: &str) -> &str {
    let mut typed = said;
    while let Some((before, last)) = typed.rsplit_once("\n\n")
        && is_note(last)
    {
        typed = before;
    }
    typed
}

/// How an ask came back to its caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The called tab's last words of that turn.
    Answer(String),
    /// You stopped it there, with what it had written.
    Stopped(Option<String>),
    /// You turned the waiting message down there.
    TurnedDown,
    Closed,
    Failed(String),
    /// Its conversation is open in a terminal, which has it now.
    InClassic,
    /// The caller's own tool can't wait longer.
    StillWorking(Waiting),
}

impl Ending {
    /// What the caller's agent reads; `tab` is the called tab's handle.
    pub fn words(&self, tab: &str) -> String {
        match self {
            Ending::Answer(said) if said.trim().is_empty() => {
                format!("`{tab}` finished without saying anything; read_tab shows what it did")
            }
            Ending::Answer(said) => cut(said),
            Ending::Stopped(Some(said)) if !said.trim().is_empty() => format!(
                "`{tab}` was stopped before it finished. It had written:\n\n{}",
                cut(said)
            ),
            Ending::Stopped(_) => format!("`{tab}` was stopped before it answered"),
            Ending::TurnedDown => format!("the user turned the message down in `{tab}`"),
            Ending::Closed => format!("`{tab}` was closed before it answered"),
            Ending::Failed(why) => format!("`{tab}` couldn't answer: {why}"),
            Ending::InClassic => {
                format!("`{tab}` is open in classic view, so it can't take messages now")
            }
            Ending::StillWorking(Waiting::Running) => format!(
                "`{tab}` is still working on it. Its answer stays in that tab: read it later with read_tab"
            ),
            Ending::StillWorking(Waiting::InQueue) => format!(
                "`{tab}` is busy and hasn't started on it yet; your message waits there. Read its answer later with \
                 read_tab"
            ),
        }
    }
}

fn cut(said: &str) -> String {
    match said.char_indices().nth(MAX_CHARS) {
        Some((at, _)) => format!("{}\n\n(cut at {MAX_CHARS} characters)", &said[..at]),
        None => said.to_string(),
    }
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
