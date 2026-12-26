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
    /// The version before is there still, or again.
    Failed(String),
    /// `bad` didn't work with fuxx: `back` is there again.
    PutBack {
        bad: Version,
        back: Version,
    },
    /// This version doesn't work with fuxx, and the one before couldn't be put back.
    Stuck(Version),
}

/// Carries out an update to `to` (none: the newest). `can_pin`: the version before can be put back.
pub fn carry_out(hands: &dyn Hands, to: Option<Version>, can_pin: bool) -> Done {
    let before = hands.version();
    // You updated it yourself while this waited: never back to an older one.
    if before.zip(to).is_some_and(|(now, to)| now >= to) {
        return Done::Same;
    }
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
    check(hands, before.filter(|_| can_pin), after, to, said.err())
}

/// Ends an update from `before` to `to` that fuxx closed in the middle of: what it left is checked as any update's.
pub fn settle(
    hands: &dyn Hands,
    before: Option<Version>,
    to: Option<Version>,
    can_pin: bool,
) -> Done {
    let after = hands.version();
    if after.is_some() && after == before {
        return Done::Same;
    }
    let said = "fuxx closed before it ended".to_string();
    check(hands, before.filter(|_| can_pin), after, to, Some(said))
}

/// Asks the version an update left (`after`; none: it can't say one) for its first answer, and puts `back` there when it
/// gives none. `said`: why the updater itself failed, if it did: then a program left broken is its doing, not `to`'s.
fn check(
    hands: &dyn Hands,
    back: Option<Version>,
    after: Option<Version>,
    to: Option<Version>,
    said: Option<String>,
) -> Done {
    if let Some(now) = after
        && (hands.answers() || hands.answers())
    {
        return Done::Updated(now);
    }
    let bad = after.or(to.filter(|_| said.is_none()));
    let is_back = back.is_some_and(|back| {
        let _ = hands.install(Some(back));
        hands.version() == Some(back)
    });
    let line = said.unwrap_or_else(|| "It doesn't start any more".into());
    match (bad, back) {
        (Some(bad), Some(back)) if is_back => Done::PutBack { bad, back },
        (Some(bad), _) => Done::Stuck(bad),
        (None, Some(back)) if !is_back => {
            Done::Failed(format!("{line}, and {back} couldn't be put back"))
        }
        (None, _) => Done::Failed(line),
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
