//! How an agent's program is updated (M11bk): what each provider says about its own (`Updates`), who owns the installed
//! program (`owner`), what to offer (`offer`), one update from start to end (`order`), npm's registry (`registry`) and
//! the line a failure shows (`why`), and what is kept between launches (`state`). Pure: the app runs the programs. Must not: name an agent.

mod offer;
mod order;
mod owner;
mod registry;
mod state;
mod why;

pub use offer::{Offer, offer};
pub use order::{Done, Hands, carry_out};
pub use owner::{Owner, can_pin, command, owner};
pub use registry::{latest_in, latest_url};
pub use state::{StateError, UpdatesState};
pub use why::why;

/// What a provider says about updating its program (`Provider::updates`).
#[derive(Debug, PartialEq, Eq)]
pub struct Updates {
    /// Its name in Settings.
    pub label: &'static str,
    /// The program that is updated, as it is found on the PATH.
    pub program: &'static str,
    /// Its npm package: where its newest version is known from, and what updates it when npm owns it.
    pub package: Option<&'static str>,
    /// Its own updater, for a program npm doesn't own.
    pub own: Option<OwnUpdater>,
    /// It updates itself in the background: fuxx never does it by itself.
    pub by_itself: bool,
    /// It lists its models before any conversation is opened, so it can be asked once after an update.
    pub lists_models: bool,
}

/// An agent's own updater.
#[derive(Debug, PartialEq, Eq)]
pub struct OwnUpdater {
    /// Its command line, the program first.
    pub words: &'static [&'static str],
    /// It takes the version to go to as its last word.
    pub takes_version: bool,
}

#[cfg(test)]
mod providers_tests;
