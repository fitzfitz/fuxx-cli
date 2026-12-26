//! What to offer for an installed agent, from its version, the newest one and who owns it.

use super::{Owner, Updates};
use fuxx_base::version::Version;

/// What an agent's row offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    UpToDate,
    /// A newer version; `by_itself`: fuxx may update to it without being asked.
    Newer {
        to: Version,
        by_itself: bool,
    },
    /// A newer major version: yours to take, in a terminal.
    Major(Version),
    /// A newer version of a program fuxx can't update.
    ByHand(Version),
    /// It updates itself; its newest version isn't known.
    UpdatesItself,
}

/// What to offer for version `now`, `latest` being the newest known and `bad` one that didn't work with fuxx.
pub fn offer(
    now: Version,
    latest: Option<Version>,
    owner: &Owner,
    updates: &Updates,
    bad: Option<Version>,
) -> Offer {
    if updates.by_itself {
        return Offer::UpdatesItself;
    }
    match latest {
        Some(to) if to > now => match owner {
            _ if to.0 > now.0 => Offer::Major(to),
            Owner::Elsewhere => Offer::ByHand(to),
            Owner::Npm { .. } | Owner::Itself => Offer::Newer {
                to,
                by_itself: bad != Some(to),
            },
        },
        _ => Offer::UpToDate,
    }
}

#[cfg(test)]
#[path = "offer_tests.rs"]
mod tests;
