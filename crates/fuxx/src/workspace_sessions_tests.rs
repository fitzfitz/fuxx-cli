//! Which tab or terminal shows a recorded session (the Agents panel redesign, chore 2026-12-21).

use std::collections::HashMap;

use fuxx_agent::providers::claude::CLAUDE;
use fuxx_term::procs;

use super::{CLASSIC, GO_TO, Reach, Shows, classic_refused, holding_terminal, reach_in};
use crate::workspace_agent::Holder;
use fuxx_workspace::model::TabId;

/// A window showing s1 in agent tab 1 and s2 in classic terminal s9.
fn window() -> Shows {
    Shows {
        agent_tabs: vec![(TabId(1), "s1".to_string())],
        classics: HashMap::from([("s2".to_string(), 9)]),
    }
}

#[test]
fn reach_finds_each_kind_in_this_window() {
    let here = [window()];
    assert_eq!(
        reach_in(&here, "s1", GO_TO),
        Some((0, Reach::Agent(TabId(1))))
    );
    assert_eq!(reach_in(&here, "s2", GO_TO), Some((0, Reach::Classic(9))));
    assert_eq!(reach_in(&here, "s2", CLASSIC), Some((0, Reach::Classic(9))));
    assert_eq!(reach_in(&here, "nope", CLASSIC), None);
}

#[test]
fn reach_takes_the_wanted_kind_from_any_window_first() {
    // Here: s1 in a classic terminal; another window: s1 in an agent tab (2026-12-21 review).
    let here = Shows {
        agent_tabs: Vec::new(),
        classics: HashMap::from([("s1".to_string(), 7)]),
    };
    let windows = [here, window()];
    assert_eq!(
        reach_in(&windows, "s1", GO_TO),
        Some((1, Reach::Agent(TabId(1))))
    );
    assert_eq!(
        reach_in(&windows, "s1", CLASSIC),
        Some((0, Reach::Classic(7)))
    );
    // Of one kind, this window before another.
    let both = [window(), window()];
    assert_eq!(
        reach_in(&both, "s1", GO_TO),
        Some((0, Reach::Agent(TabId(1))))
    );
}

/// fuxx's terminal s4 (shell 500) runs `claude --resume c1`, a helper under it; c2's `claude` runs outside fuxx.
const TABLE: &str = "\
  500     1   500   600 Ss   -zsh
  600   500   600   600 S+   claude --resume c1
  610   600   600   600 S+   node helper
  700     1   700   700 S+   claude --resume c2
";

#[test]
fn the_terminal_holding_a_session_is_the_one_whose_shell_runs_it() {
    let t = procs::parse_ps(TABLE);
    let shells = [(3, 400), (4, 500)];
    assert_eq!(holding_terminal(&t, &CLAUDE, "c1", &shells), Some(4));
    assert_eq!(
        holding_terminal(&t, &CLAUDE, "c2", &shells),
        None,
        "outside fuxx"
    );
    assert_eq!(holding_terminal(&t, &CLAUDE, "c3", &shells), None, "nobody");
}

#[test]
fn a_refused_classic_view_says_why_and_where() {
    assert_eq!(
        classic_refused("Claude", &Holder::Held, Some("api")),
        "Claude already runs this session in api — quit it there to open a classic view."
    );
    assert_eq!(
        classic_refused("Claude", &Holder::Held, None),
        "Claude already runs this session in another terminal — quit it there to open a classic view."
    );
    assert_eq!(
        classic_refused("Claude", &Holder::Unchecked, None),
        "Couldn't check whether Claude already runs this session — try again."
    );
}
