// The Command Reference list: what `fuxx help` says, parsed into entries ready to show.
// Pure: it reads text and builds text. The panel that shows it is elsewhere.

use std::path::Path;

/// One command (or one form of it) in the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandEntry {
    /// The section it sits under.
    pub group: &'static str,
    /// The usage line(s), each trimmed.
    pub usage: Vec<String>,
    /// What it does, on one line.
    pub description: String,
}

/// The whole reference: the entries, then the closing notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub entries: Vec<CommandEntry>,
    pub footer: Vec<String>,
}

/// The column where descriptions start in `fuxx help`'s text.
const DESC_COL: usize = 39;

/// The section a command's first word belongs to. An unknown word lands in "fuxx itself".
fn group_of(word: &str) -> &'static str {
    match word {
        "ls" | "new" | "close" | "focus" | "rename" => "Sessions",
        "send" | "key" | "paste" | "read" | "status" | "question" | "answer" | "wait"
        | "events" => "Driving a session",
        "note" | "progress" | "notify" => "Sidebar and banners",
        "equalize" | "presets" => "Layout",
        "browser" | "link" => "Browser",
        _ => "fuxx itself",
    }
}

/// Split a line into its usage part and description part, if it has both: at `DESC_COL` when
/// the text lines up there, else at a run of three spaces (a usage that overflows the column).
fn split_line(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    if b.len() > DESC_COL
        && b[DESC_COL - 1] == b' '
        && b[DESC_COL] != b' '
        && line.is_char_boundary(DESC_COL)
    {
        return Some((line[..DESC_COL].trim(), &line[DESC_COL..]));
    }
    let text = line.trim_start();
    let at = text.find("   ")?;
    Some((&text[..at], text[at..].trim_start()))
}

/// An entry being built: its usage lines and the pieces of its description.
struct Pending {
    usage: Vec<String>,
    desc: Vec<String>,
}

impl Pending {
    fn finish(self) -> Option<CommandEntry> {
        let first = self.usage.first()?;
        let group = group_of(first.split_whitespace().next().unwrap_or(""));
        Some(CommandEntry {
            group,
            usage: self.usage,
            description: self.desc.join(" "),
        })
    }
}

/// Parse `fuxx help`'s text.
pub fn parse_usage(usage: &str) -> Reference {
    let mut entries = Vec::new();
    let mut footer = Vec::new();
    let mut cur: Option<Pending> = None;
    for line in usage.lines() {
        if line.trim().is_empty() || line.starts_with("usage:") {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            footer.push(line.trim_end().to_string());
            continue;
        }
        if indent == 2 {
            if let Some(entry) = cur.take().and_then(Pending::finish) {
                entries.push(entry);
            }
            cur = Some(Pending {
                usage: Vec::new(),
                desc: Vec::new(),
            });
        }
        let split = split_line(line);
        if split.is_none() && indent == 7 && line.trim_start().starts_with("Every ") {
            footer.push(line.trim().to_string());
            continue;
        }
        let Some(p) = cur.as_mut() else { continue };
        match split {
            Some((u, d)) => {
                if !u.is_empty() {
                    p.usage.push(u.to_string());
                }
                p.desc.push(d.trim().to_string());
            }
            None if indent <= 6 => p.usage.push(line.trim().to_string()),
            None => p.desc.push(line.trim().to_string()),
        }
    }
    if let Some(entry) = cur.take().and_then(Pending::finish) {
        entries.push(entry);
    }
    Reference { entries, footer }
}

/// `path` as one shell word: single-quoted when it has whitespace or shell metacharacters.
fn shell_word(path: &str) -> String {
    let plain = !path.is_empty()
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+=:,@%~".contains(c));
    if plain {
        path.to_string()
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

/// The entry for `claude mcp add`, which `fuxx help` does not list.
pub fn mcp_entry(exe: &Path) -> CommandEntry {
    CommandEntry {
        group: "MCP setup",
        usage: vec![format!(
            "claude mcp add fuxx -- {}",
            shell_word(&exe.display().to_string())
        )],
        description: "Lets Claude Code drive fuxx (scripting needs fuxx running).".to_string(),
    }
}

/// The reference for `exe`: `fuxx help`'s commands, then the MCP setup.
pub fn reference(exe: &Path) -> Reference {
    let mut r = parse_usage(crate::cli::USAGE);
    r.entries.push(mcp_entry(exe));
    r
}

/// Whether `entry` matches a search `query` (usage, description or group, ignoring case).
pub fn entry_matches(entry: &CommandEntry, query: &str) -> bool {
    let q = query.to_lowercase();
    entry.usage.iter().any(|u| u.to_lowercase().contains(&q))
        || entry.description.to_lowercase().contains(&q)
        || entry.group.to_lowercase().contains(&q)
}

#[cfg(test)]
#[path = "help_commands_tests.rs"]
mod tests;
