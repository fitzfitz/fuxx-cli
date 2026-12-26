//! A tab's chat as another tab's agent reads it: what you said, what its agent said, each tool step as a line. Built
//! from the newest line back, and no further than was asked for, so its cost follows what is read, not the chat's
//! length. Must not: look at a subagent's steps (the app leaves them out).

use crate::words::MAX_CHARS;

/// One line of a chat, handed over newest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    User(String),
    Agent(String),
    /// A tool step; `ok` none while it runs.
    Step {
        text: String,
        ok: Option<bool>,
    },
}

/// How much to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Much {
    /// The last so many messages of the user's, and what followed each.
    Turns(u32),
    All,
}

impl Default for Much {
    fn default() -> Self {
        Much::Turns(3)
    }
}

pub fn read(newest_first: impl Iterator<Item = Line>, much: Much) -> String {
    let mut parts: Vec<String> = Vec::new();
    let (mut size, mut turns) = (0, 0);
    let mut head = None;
    // Steps next to each other stand as one list.
    let mut in_steps = false;
    for line in newest_first {
        let step = matches!(line, Line::Step { .. });
        let user = matches!(line, Line::User(_));
        let said = words(line);
        size += said.chars().count();
        if size > MAX_CHARS {
            head = Some("(the earlier part is left out)".to_string());
            break;
        }
        match parts.last_mut() {
            Some(last) if step && in_steps => *last = format!("{said}\n{last}"),
            _ => parts.push(said),
        }
        in_steps = step;
        turns += u32::from(user);
        if user && much == Much::Turns(turns) {
            let which = match turns {
                1 => "the last turn".to_string(),
                n => format!("the last {n} turns"),
            };
            head = Some(format!("({which}; more with `turns` or `all`)"));
            break;
        }
    }
    if parts.is_empty() && head.is_none() {
        return "Nothing has been said in this tab yet.".into();
    }
    parts.extend(head);
    parts.reverse();
    parts.join("\n\n")
}

fn words(line: Line) -> String {
    match line {
        Line::User(said) => format!("User: {said}"),
        Line::Agent(said) => format!("Agent: {said}"),
        Line::Step { text, ok } => {
            let end = match ok {
                Some(true) => "",
                Some(false) => " (failed)",
                None => " (running)",
            };
            format!("- {text}{end}")
        }
    }
}

#[cfg(test)]
#[path = "transcript_tests.rs"]
mod tests;
