//! What you did last, to go on with from the New Tab page: this project's agent chats fuxx recorded, and the last web
//! page. Pure over what it is given. Must not: read the record or the history itself, or open anything.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fuxx_browser_ui::history::Visit;

use super::model::Choice;
use crate::agent_sessions::{Entry, date_label};

/// One thing to go on with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LastThing {
    Chat {
        /// Its provider's name.
        agent: String,
        cwd: PathBuf,
        id: String,
        title: String,
        /// Unix seconds: when it was last used.
        seen: u64,
    },
    Page {
        url: String,
        title: String,
        seen: u64,
    },
}

/// A thing to go on with as it is listed, and how long ago that was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastRow {
    pub thing: LastThing,
    pub when: String,
}

/// What `last_things` picks from.
pub struct Known<'a> {
    pub sessions: &'a [Entry],
    /// The sessions open in a tab, and the ones being deleted.
    pub open: &'a HashSet<String>,
    pub deleting: &'a HashSet<String>,
    /// The browser's history: empty while it isn't kept.
    pub visits: &'a [Visit],
    pub open_urls: &'a [String],
}

impl LastThing {
    pub fn title(&self) -> &str {
        match self {
            LastThing::Chat { title, .. } | LastThing::Page { title, .. } => title,
        }
    }

    /// Unix seconds: when it was last used.
    pub fn seen(&self) -> u64 {
        match self {
            LastThing::Chat { seen, .. } | LastThing::Page { seen, .. } => *seen,
        }
    }

    /// Going on with it.
    pub fn choice(&self) -> Choice {
        match self {
            LastThing::Chat { agent, cwd, id, .. } => Choice::Resume {
                agent: agent.clone(),
                cwd: cwd.clone(),
                id: id.clone(),
            },
            LastThing::Page { url, .. } => Choice::Url(url.clone()),
        }
    }
}

/// How many are offered.
const MOST: usize = 3;
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// What to go on with in `project`, last used first: its chats that have a title, aren't open and aren't being deleted,
/// and the last page visited that isn't open. A page takes one chat's place.
pub fn last_things(project: Option<&Path>, known: &Known) -> Vec<LastThing> {
    let page = known.visits.iter();
    let page = page.filter(|v| !known.open_urls.contains(&v.url));
    let page = page.max_by_key(|v| v.last_visit).map(|v| {
        let title = v.title.trim();
        LastThing::Page {
            url: v.url.clone(),
            title: if title.is_empty() { &v.url } else { title }.to_string(),
            seen: v.last_visit,
        }
    });
    let chats = known.sessions.iter().filter_map(|e| {
        let title = e
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())?;
        let ours = Some(e.project.as_path()) == project;
        let free = !known.open.contains(&e.id) && !known.deleting.contains(&e.id);
        (ours && free).then(|| LastThing::Chat {
            agent: e.agent.clone(),
            cwd: e.project.clone(),
            id: e.id.clone(),
            title: title.to_string(),
            seen: e.seen,
        })
    });
    let newest = |things: &mut Vec<LastThing>| things.sort_by_key(|t| std::cmp::Reverse(t.seen()));
    let mut things: Vec<LastThing> = chats.collect();
    newest(&mut things);
    things.truncate(MOST - usize::from(page.is_some()));
    things.extend(page);
    newest(&mut things);
    things
}

/// How long before `now` it was `seen`: "Just now", "12m ago", "2h ago" the same day, then the day.
pub fn when(seen: u64, now: u64, utc_offset: i64) -> String {
    let ago = now.saturating_sub(seen);
    let day = |at: u64| fuxx_base::dates::local_day(at as i64, utc_offset);
    match ago {
        ..MINUTE => "Just now".into(),
        MINUTE..HOUR => format!("{}m ago", ago / MINUTE),
        _ if day(seen) == day(now) => format!("{}h ago", ago / HOUR),
        _ => date_label(seen, now, utc_offset),
    }
}

#[cfg(test)]
#[path = "last_tests.rs"]
mod tests;
