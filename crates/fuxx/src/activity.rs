//! A terminal's activity log (M11h): its status changes, `fuxx note` lines and `fuxx progress`
//! updates, newest last, in memory only, the last `MAX`. Pure: the caller passes the time in.
//! The Activity panel draws it.

use fuxx_term::command_name::{Ending, Finished};
use fuxx_term::status::Status;
use std::collections::VecDeque;
use std::time::{Duration, SystemTime};

/// Entries kept per terminal; older ones fall off.
pub const MAX: usize = 200;

/// A command that ran this long is logged when it ends (M11q); a shorter one only when it failed.
pub const COMMAND_MIN: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The terminal turned `status`; `lasted` is how long the status before it had lasted.
    Status {
        status: Status,
        lasted: Duration,
        question: Option<String>,
    },
    Note(String),
    Progress(u8, Option<String>),
    /// A command at the shell prompt ended (M11q): its short form (or `command`), how, and how
    /// long it ran.
    Command {
        name: String,
        ending: Ending,
        ran: Duration,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub at: SystemTime,
    pub kind: Kind,
}

#[derive(Default, Debug)]
pub struct ActivityLog {
    entries: VecDeque<Entry>,
}

impl ActivityLog {
    fn push(&mut self, at: SystemTime, kind: Kind) {
        if self.entries.len() >= MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { at, kind });
    }

    /// A real status change (the caller skips non-changes).
    pub fn status(
        &mut self,
        status: Status,
        lasted: Duration,
        question: Option<String>,
        at: SystemTime,
    ) {
        self.push(
            at,
            Kind::Status {
                status,
                lasted,
                question,
            },
        );
    }

    /// A command that ended: an entry only when it ran `COMMAND_MIN` or failed.
    pub fn command(&mut self, fin: &Finished, at: SystemTime) {
        if fin.ran >= COMMAND_MIN || fin.ending.failed() {
            self.push(
                at,
                Kind::Command {
                    name: fin.name().to_string(),
                    ending: fin.ending,
                    ran: fin.ran,
                },
            );
        }
    }

    /// A note: blank, cleared or the same as the last note entry is nothing.
    pub fn note(&mut self, note: Option<&str>, at: SystemTime) {
        let Some(note) = note.map(str::trim).filter(|n| !n.is_empty()) else {
            return;
        };
        let last = self.entries.iter().rev().find_map(|e| match &e.kind {
            Kind::Note(n) => Some(n.as_str()),
            _ => None,
        });
        if last != Some(note) {
            self.push(at, Kind::Note(note.to_string()));
        }
    }

    /// Something that happened, in its own words (an agent tab that couldn't start or ended
    /// with an error): a note, kept even when it says what an earlier one did (it happened
    /// again). Blank is nothing.
    pub fn happened(&mut self, what: &str, at: SystemTime) {
        let what = what.trim();
        if !what.is_empty() {
            self.push(at, Kind::Note(what.to_string()));
        }
    }

    /// A progress update: cleared is nothing; right after a progress entry it replaces that one.
    pub fn progress(&mut self, progress: Option<(u8, Option<String>)>, at: SystemTime) {
        let Some((percent, label)) = progress else {
            return;
        };
        let kind = Kind::Progress(percent, label);
        match self.entries.back_mut() {
            Some(last) if matches!(last.kind, Kind::Progress(..)) => *last = Entry { at, kind },
            _ => self.push(at, kind),
        }
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `HH:MM`, 24-hour, at `utc_offset_secs` east of UTC.
pub fn clock_hm(unix_secs: i64, utc_offset_secs: i64) -> String {
    let day = (unix_secs + utc_offset_secs).rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

/// `45 s`, `11 min`, `1 h 5 min`, `2 h`.
pub fn lasted_label(d: Duration) -> String {
    let secs = d.as_secs();
    if secs < 60 {
        return format!("{secs} s");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins} min");
    }
    match mins % 60 {
        0 => format!("{} h", mins / 60),
        m => format!("{} h {m} min", mins / 60),
    }
}

/// An event's words (M11v part 4): a status's word (`Done`, its time on the second line), a
/// note's text, `Progress 42% · build`, a command's `pnpm build — Done in 3m 12s`.
pub fn event_title(kind: &Kind) -> String {
    match kind {
        Kind::Status { status, .. } => match status {
            Status::Idle => "Idle".into(),
            Status::Working => "Cultivating".into(),
            Status::Waiting => "Needs input".into(),
            Status::Done => "Done".into(),
        },
        Kind::Note(n) => n.clone(),
        Kind::Progress(p, Some(l)) => format!("Progress {p}% \u{b7} {l}"),
        Kind::Progress(p, None) => format!("Progress {p}%"),
        Kind::Command { name, ending, ran } => Finished {
            short: Some(name.clone()),
            ending: *ending,
            ran: *ran,
        }
        .logged(),
    }
}

/// An event's faint second line: how long it worked, under Done (`Worked 11 min`); `Note`
/// under a note. None for the others (a question has its box, progress its bar).
pub fn event_detail(kind: &Kind) -> Option<String> {
    match kind {
        Kind::Status {
            status: Status::Done,
            lasted,
            ..
        } => Some(format!("Worked {}", lasted_label(*lasted))),
        Kind::Note(_) => Some("Note".into()),
        _ => None,
    }
}

/// The day (from 1970-01-01) `unix_secs` falls on, `utc_offset_secs` east of UTC.
pub fn local_day(unix_secs: i64, utc_offset_secs: i64) -> i64 {
    (unix_secs + utc_offset_secs).div_euclid(86_400)
}

/// Day `day` (from 1970-01-01) as (year, month 1–12, day 1–31), in the proleptic Gregorian
/// calendar (H. Hinnant's `civil_from_days`).
pub fn civil_date(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// A day's heading over its events (part 4): `Today`, else its date (`10 Nov`; `11 Nov 2025`
/// in another year). The panel draws it in capitals.
pub fn day_heading(day: i64, today: i64) -> String {
    if day == today {
        return "Today".into();
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m, d) = civil_date(day);
    let month = MONTHS[(m - 1) as usize];
    if y == civil_date(today).0 {
        format!("{d} {month}")
    } else {
        format!("{d} {month} {y}")
    }
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
