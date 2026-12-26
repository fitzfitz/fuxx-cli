//! What a row of Settings → Agents → Updates holds and says, and when a check is due. Pure.

use super::runner::By;
use fuxx_agent::updates::{Done, Offer, Owner, Updates};
use fuxx_base::version::Version;

/// One installed agent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AgentRow {
    pub(crate) agent: &'static str,
    pub(crate) updates: &'static Updates,
    /// Its version; none when it can't say.
    pub(crate) now: Option<Version>,
    pub(crate) owner: Owner,
    pub(crate) offer: Offer,
    /// The newest version couldn't be asked for.
    pub(crate) offline: bool,
    pub(crate) doing: Doing,
    /// How its last update ended.
    pub(crate) ended: Option<Done>,
}

/// What happens to it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Doing {
    Nothing,
    Checking,
    /// Another agent's update runs: it is next.
    Next,
    /// So many of its tabs are at work: it waits for them.
    Waiting(usize),
    Updating,
}

impl Doing {
    /// An update waits or runs.
    pub(crate) fn under_way(&self) -> bool {
        matches!(self, Doing::Next | Doing::Waiting(_) | Doing::Updating)
    }
}

/// Why a check is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// Its own time came.
    Schedule,
    PageOpened,
    /// Check now.
    Asked,
}

/// How long the page's rows are fresh enough when it opens again.
const PAGE_FRESH: u64 = 10 * 60;

/// Whether to check at `now` (Unix seconds), the last check being at `last`.
pub(crate) fn due(why: Why, last: Option<u64>, now: u64) -> bool {
    match why {
        Why::Schedule | Why::Asked => true,
        Why::PageOpened => last.is_none_or(|at| now.saturating_sub(at) >= PAGE_FRESH),
    }
}

/// What an update that wants its turn does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Not wanted any more.
    Drop,
    /// Another one runs.
    Wait,
    Go,
}

/// The step of an update asked for `by` (none: taken back), the switch being `on` and `another` running.
pub(super) fn next_step(by: Option<By>, on: bool, another: bool) -> Step {
    match by {
        None => Step::Drop,
        // Switched off while it waited: only yours goes on.
        Some(By::Itself) if !on => Step::Drop,
        Some(_) if another => Step::Wait,
        Some(_) => Step::Go,
    }
}

/// How long after an update by itself failed fuxx tries again.
const TRY_AGAIN: u64 = 24 * 60 * 60;

/// Whether fuxx may try again at `now`, its last try having failed at `failed`.
pub(super) fn may_retry(failed: Option<u64>, now: u64) -> bool {
    failed.is_none_or(|at| now.saturating_sub(at) >= TRY_AGAIN)
}

impl AgentRow {
    /// The version its update goes to.
    pub(super) fn newer(&self) -> Option<Version> {
        match self.offer {
            Offer::Newer { to, .. } => Some(to),
            _ => None,
        }
    }

    /// Its line, under its name.
    pub(crate) fn words(&self) -> String {
        let versions = self.now.map(|now| match self.offer {
            Offer::Newer { to, .. } | Offer::Major(to) | Offer::ByHand(to) => {
                format!("{now} \u{2192} {to}")
            }
            Offer::UpToDate | Offer::UpdatesItself => now.to_string(),
        });
        let said = match &self.doing {
            Doing::Checking => "Checking\u{2026}".to_string(),
            Doing::Next => "Waiting for another update".into(),
            Doing::Waiting(1) => "Waiting for 1 tab to finish".into(),
            Doing::Waiting(n) => format!("Waiting for {n} tabs to finish"),
            Doing::Updating => "Updating\u{2026}".into(),
            Doing::Nothing => match (&self.ended, &versions) {
                (Some(Done::Updated(to)), _) => return format!("Updated to {to}"),
                (Some(Done::PutBack { bad, back }), _) => {
                    return format!("{bad} didn't work with fuxx; back on {back}");
                }
                (Some(Done::Stuck(bad)), _) => {
                    return format!(
                        "{bad} doesn't work with fuxx, and the version before couldn't be put back"
                    );
                }
                (Some(Done::Failed(why)), _) => format!("Couldn't update: {why}"),
                (Some(Done::Same), Some(_)) => "Up to date".into(),
                (_, None) => return "Couldn't read its version".into(),
                (None, Some(versions)) => match self.offer {
                    Offer::Newer { .. } => return versions.clone(),
                    Offer::Major(_) => "A new major version: update it in a terminal".into(),
                    Offer::ByHand(_) => "Update it the way you installed it".into(),
                    Offer::UpdatesItself => "Updates itself".into(),
                    Offer::UpToDate if self.offline => "Couldn't check for a newer version".into(),
                    Offer::UpToDate => "Up to date".into(),
                },
            },
        };
        match versions {
            Some(versions) => format!("{versions} \u{b7} {said}"),
            None => said,
        }
    }

    /// Its last update left the version before there, or something broken.
    pub(crate) fn went_wrong(&self) -> bool {
        let ended = self.ended.as_ref();
        self.doing == Doing::Nothing
            && ended.is_some_and(|d| !matches!(d, Done::Updated(_) | Done::Same))
    }

    /// Its button's word, when there is something to press.
    pub(crate) fn button(&self) -> Option<&'static str> {
        if self.now.is_none() || self.doing.under_way() || self.doing == Doing::Checking {
            return None;
        }
        match self.offer {
            Offer::Newer { .. } => Some("Update"),
            Offer::UpdatesItself => Some("Update now"),
            Offer::UpToDate | Offer::Major(_) | Offer::ByHand(_) => None,
        }
    }
}
