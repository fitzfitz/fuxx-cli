//! One update from start to end: install, look whether the version changed, ask the program for its first answer, and
//! put the version before back when it gives none. Must not: run anything (`Hands` does).

use fuxx_base::version::Version;

/// What an update needs done. Each call blocks.
pub trait Hands {
    /// The installed program's version now; None when it can't say.
    fn version(&self) -> Option<Version>;
    /// Updates to `to` (none: the newest); Err is the line to show.
    fn install(&self, to: Option<Version>) -> Result<(), String>;
    /// Whether the program, started once, answers fuxx's first message.
    fn answers(&self) -> bool;
}

/// How an update ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Updated(Version),
    /// Nothing newer was there.
    Same,
    Failed(String),
    /// `bad` didn't work with fuxx: `back` is there again.
    PutBack {
        bad: Version,
        back: Version,
    },
}

/// Carries out an update to `to` (none: the newest). `can_pin`: the version before can be put back.
pub fn carry_out(hands: &dyn Hands, to: Option<Version>, can_pin: bool) -> Done {
    let before = hands.version();
    let said = hands.install(to);
    // The version says whether it changed, not the updater's exit code.
    let after = hands.version();
    if after.is_some() && after == before {
        return match said {
            Err(line) => Done::Failed(line),
            Ok(()) if to.is_some() => {
                Done::Failed("It finished, but the version didn't change".into())
            }
            Ok(()) => Done::Same,
        };
    }
    if let Some(now) = after
        && (hands.answers() || hands.answers())
    {
        return Done::Updated(now);
    }
    let Some(bad) = after.or(to) else {
        return Done::Failed(
            said.err()
                .unwrap_or_else(|| "It doesn't start any more".into()),
        );
    };
    let Some(back) = before.filter(|_| can_pin) else {
        return Done::Failed(format!("{bad} didn't work with fuxx"));
    };
    let _ = hands.install(Some(back));
    if hands.version() == Some(back) {
        return Done::PutBack { bad, back };
    }
    Done::Failed(format!(
        "{bad} didn't work with fuxx, and {back} couldn't be put back"
    ))
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
