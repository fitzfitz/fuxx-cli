//! A command block on its way out of its terminal (M11aa Task 11): what a drag of it carries, and the text it becomes
//! where it lands. Must not: know who takes it.

use super::Outcome;

/// Copy Command and Output: `$ <command>`, a newline, the output.
pub fn with_command(cmd: &str, output: &str) -> String {
    format!("$ {cmd}\n{output}")
}

/// A command block dragged by its chip's command (M11aa Task 11): which block, its command and
/// outcome as the chip showed them, and its terminal, whose grid its output is read from when
/// it is dropped on an agent tab (`Workspace::attach_block`).
#[derive(Clone)]
pub struct BlockDrag {
    pub id: String,
    pub command: Option<String>,
    pub outcome: Outcome,
    pub core: crate::terminal::TerminalCore,
}

/// Without its terminal (which has no `Debug`).
impl std::fmt::Debug for BlockDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockDrag")
            .field("id", &self.id)
            .field("command", &self.command)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

/// The same block: a block id names one terminal's block (each terminal's ids start at a
/// random number, `blocks::Tagger::new`), so the terminal isn't compared.
impl PartialEq for BlockDrag {
    fn eq(&self, other: &Self) -> bool {
        (&self.id, &self.command, self.outcome) == (&other.id, &other.command, other.outcome)
    }
}

/// The most output bytes a dropped block attaches (its tail).
pub const ATTACH_CAP: usize = 64 * 1024;

/// What a dropped block attaches to your next message: `$ <command>` (none without a command),
/// `(exit <code>)` (only for a reported code: `Ok` is exit 0, `Failed(code)`), then the output;
/// over `ATTACH_CAP` bytes only its tail is kept (from a character boundary), under a first line
/// `… (earlier output cut)`.
pub fn attachment_text(command: Option<&str>, outcome: Outcome, output: &str) -> String {
    let mut body = String::new();
    let code = match outcome {
        Outcome::Ok => Some(0),
        Outcome::Failed(code) => Some(code),
        Outcome::Unknown | Outcome::Running => None,
    };
    if let Some(code) = code {
        body.push_str(&format!("(exit {code})\n"));
    }
    if output.len() > ATTACH_CAP {
        let mut start = output.len() - ATTACH_CAP;
        while !output.is_char_boundary(start) {
            start += 1;
        }
        body.push_str("… (earlier output cut)\n");
        body.push_str(&output[start..]);
    } else {
        body.push_str(output);
    }
    match command {
        Some(cmd) => with_command(cmd, &body),
        None => body,
    }
}

#[cfg(test)]
#[path = "drag_tests.rs"]
mod tests;
