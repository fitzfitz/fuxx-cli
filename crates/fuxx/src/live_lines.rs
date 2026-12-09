//! Live changes, the pure part: compare two texts line by line, and keep a record of who changed
//! each line of an open file and when.
//!
//! Pure — the caller passes the times in — so every rule is unit-tested. Lines are compared
//! without their terminators (the file tab passes its lines with `\r` and `\n` trimmed), so a
//! CRLF file and its LF twin, or a missing final newline, never count as a change.

use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

/// How long a comparison may take before we give up (the diff is then only approximate).
pub const LIMIT: Duration = Duration::from_millis(50);
/// How long a changed line keeps glowing.
pub const WARM: Duration = Duration::from_secs(60);

/// Which new lines are new or changed (`blocks`, merged runs), and where each old line went
/// (`new_of_old`; `None` means it was removed or changed).
#[derive(Clone, Debug, PartialEq)]
pub struct Compared {
    pub blocks: Vec<Range<usize>>,
    pub new_of_old: Vec<Option<usize>>,
}

/// Compares `old` with `new`. Returns `None` when it ran out of time (`limit`), because then the
/// answer would only be a rough guess.
pub fn compare(old: &[&str], new: &[&str], limit: Duration) -> Option<Compared> {
    let start = Instant::now();
    let ops = capture_diff_slices_deadline(Algorithm::Myers, old, new, Some(start + limit));
    if start.elapsed() >= limit {
        return None;
    }
    let mut blocks: Vec<Range<usize>> = Vec::new();
    let mut new_of_old = vec![None; old.len()];
    for op in ops {
        match op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for k in 0..len {
                    new_of_old[old_index + k] = Some(new_index + k);
                }
            }
            DiffOp::Insert { .. } | DiffOp::Replace { .. } => {
                let r = op.new_range();
                if r.is_empty() {
                    continue;
                }
                match blocks.last_mut() {
                    Some(last) if last.end == r.start => last.end = r.end,
                    _ => blocks.push(r),
                }
            }
            DiffOp::Delete { .. } => {}
        }
    }
    Some(Compared { blocks, new_of_old })
}

/// Where `c` removed old lines with nothing new in their place: the new text's line each gap
/// is before (the text's length for a gap at its end), in order; a gap at or touching a
/// changed block (a replace) is not one.
pub fn deleted_edges(c: &Compared) -> Vec<usize> {
    let mut edges: Vec<usize> = Vec::new();
    // The new line after the last old line kept so far: where a gap opening now is.
    let mut next = 0;
    let mut in_gap = false;
    for to in &c.new_of_old {
        match to {
            Some(new) => {
                next = new + 1;
                in_gap = false;
            }
            None if !in_gap => {
                in_gap = true;
                edges.push(next);
            }
            None => {}
        }
    }
    edges.retain(|&e| !c.blocks.iter().any(|b| b.start <= e && e <= b.end));
    edges.dedup();
    edges
}

/// Who changed a line.
#[derive(Clone, Debug, PartialEq)]
pub enum Who {
    Agent(AgentMark),
    You,
}

/// An agent as shown on a line: its name, the letter drawn, and its colour if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentMark {
    pub name: Arc<str>,
    pub letter: char,
    pub rgb: Option<u32>,
}

/// Whether we know who changed the line, or only guess from what was running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sure {
    Exact,
    Guess,
}

/// One line's mark: who, how sure, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub who: Who,
    pub sure: Sure,
    pub when: SystemTime,
}

/// One optional mark per line, plus the blocks of the latest change.
#[derive(Clone, Default)]
pub struct LineRecord {
    marks: Vec<Option<Mark>>,
    last: Vec<Range<usize>>,
}

impl LineRecord {
    /// A record for a file just opened: `lines` lines, none marked.
    pub fn baseline(lines: usize) -> LineRecord {
        LineRecord {
            marks: vec![None; lines],
            last: Vec::new(),
        }
    }

    /// Carries each old mark to where its line went, then stamps the changed blocks with `mark`.
    pub fn apply(&mut self, c: &Compared, new_len: usize, mark: Mark) {
        let mut next: Vec<Option<Mark>> = vec![None; new_len];
        for (old, to) in c.new_of_old.iter().enumerate() {
            let Some(to) = to else { continue };
            let moved = self.marks.get_mut(old).and_then(Option::take);
            if let (Some(m), Some(slot)) = (moved, next.get_mut(*to)) {
                *slot = Some(m);
            }
        }
        for block in &c.blocks {
            for line in block.clone() {
                if let Some(slot) = next.get_mut(line) {
                    *slot = Some(mark.clone());
                }
            }
        }
        self.marks = next;
        self.last = c.blocks.clone();
    }

    /// Changes who and how sure for the lines of the latest change only.
    pub fn revise_last(&mut self, who: Who, sure: Sure) {
        for block in &self.last {
            for line in block.clone() {
                if let Some(Some(m)) = self.marks.get_mut(line) {
                    m.who = who.clone();
                    m.sure = sure;
                }
            }
        }
    }

    /// Drops every mark and starts again with `lines` lines.
    pub fn clear(&mut self, lines: usize) {
        *self = LineRecord::baseline(lines);
    }

    pub fn mark(&self, line: usize) -> Option<&Mark> {
        self.marks.get(line).and_then(Option::as_ref)
    }

    /// Whether any line is marked.
    pub fn any(&self) -> bool {
        self.marks.iter().any(Option::is_some)
    }

    /// The agent that made the newest mark of an agent (the last, among marks made together).
    pub fn newest_agent(&self) -> Option<&AgentMark> {
        self.marks
            .iter()
            .flatten()
            .filter_map(|m| match &m.who {
                Who::Agent(a) => Some((m.when, a)),
                Who::You => None,
            })
            .max_by_key(|(when, _)| *when)
            .map(|(_, a)| a)
    }

    /// The blocks of the latest change.
    pub fn last_blocks(&self) -> &[Range<usize>] {
        &self.last
    }

    /// Runs of neighbouring lines still glowing at the same level, as (lines, level); lines of
    /// separate changes (another time) are separate runs, so each change gets its own words.
    pub fn warm_blocks(&self, now: SystemTime) -> Vec<(Range<usize>, u8)> {
        let mut out: Vec<(Range<usize>, u8)> = Vec::new();
        let mut run_when: Option<SystemTime> = None;
        for (line, m) in self.marks.iter().enumerate() {
            let Some(m) = m else { continue };
            let age = now.duration_since(m.when).unwrap_or(Duration::ZERO);
            let Some(level) = glow_level(age) else {
                continue;
            };
            match out.last_mut() {
                Some((r, l)) if r.end == line && *l == level && run_when == Some(m.when) => {
                    r.end = line + 1
                }
                _ => {
                    out.push((line..line + 1, level));
                    run_when = Some(m.when);
                }
            }
        }
        out
    }
}

/// How brightly a line of this age glows: 3 (fresh), 2, 1, or `None` once it has cooled.
pub fn glow_level(age: Duration) -> Option<u8> {
    match age.as_secs_f64() {
        s if s < 15.0 => Some(3),
        s if s < 35.0 => Some(2),
        s if s < WARM.as_secs_f64() => Some(1),
        _ => None,
    }
}

/// "just now" for the first seconds, then "12 s ago".
pub fn age_words(age: Duration) -> String {
    let s = age.as_secs();
    if s < 5 {
        "just now".to_string()
    } else {
        format!("{s} s ago")
    }
}

/// The letter drawn for a name: its first letter or digit, uppercased; `?` if it has none.
pub fn letter_of(name: &str) -> char {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('?')
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)] // one block is the common case
#[path = "live_lines_tests.rs"]
mod tests;
