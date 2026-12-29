use super::*;
use fuxx_workspace::model::{TabId, WorkspaceId};

const WS: Spot = Spot::Fold(Fold::Workspace(WorkspaceId(1)));
const NEXT_WS: Spot = Spot::Fold(Fold::Workspace(WorkspaceId(2)));
const QUIET: Spot = Spot::Fold(Fold::QuietTabs(WorkspaceId(1)));
const FUXX: Spot = Spot::Fold(Fold::Fuxx);
const SENT: Spot = Spot::Sort(Sort::First);
const RECEIVED: Spot = Spot::Sort(Sort::Second);

fn tab(n: u64) -> Spot {
    Spot::Fold(Fold::Tab(TabId(n)))
}

fn key(s: &str) -> Keystroke {
    Keystroke::parse(s).expect("a keystroke")
}

/// The gauges, two tabs and a quiet line in a workspace, another workspace, fuxx.
fn drawn() -> Vec<Spot> {
    vec![
        SENT,
        RECEIVED,
        WS,
        tab(1),
        tab(2),
        QUIET,
        NEXT_WS,
        tab(3),
        FUXX,
    ]
}

fn press(does: Does, at: Spot) -> Option<Act> {
    act(does, Some(at), &drawn(), &Folds::default())
}

#[test]
fn what_each_key_does() {
    for (k, want) in [
        ("down", Some(Does::Move(1))),
        ("up", Some(Does::Move(-1))),
        ("enter", Some(Does::Press)),
        ("space", Some(Does::Press)),
        ("right", Some(Does::Open(true))),
        ("left", Some(Does::Open(false))),
        ("cmd-enter", Some(Does::GoToTab)),
        ("cmd-down", None),
        ("shift-enter", None),
        ("a", None),
    ] {
        assert_eq!(does(&key(k)), want, "{k}");
    }
}

#[test]
fn the_arrows_walk_the_rows_and_stop_at_the_ends() {
    let from = |at: Option<Spot>, by: i32| act(Does::Move(by), at, &drawn(), &Folds::default());
    assert_eq!(from(None, 1), Some(Act::Stand(SENT)));
    assert_eq!(from(Some(tab(2)), 1), Some(Act::Stand(QUIET)));
    assert_eq!(from(Some(WS), -1), Some(Act::Stand(RECEIVED)));
    assert_eq!(from(Some(FUXX), 1), Some(Act::Stand(FUXX)));
    assert_eq!(from(Some(SENT), -1), Some(Act::Stand(SENT)));
    assert_eq!(act(Does::Move(1), None, &[], &Folds::default()), None);
}

#[test]
fn a_press_does_what_a_click_does() {
    assert_eq!(press(Does::Press, RECEIVED), Some(Act::Sort(Sort::Second)));
    assert_eq!(
        press(Does::Press, WS),
        Some(Act::Toggle(Fold::Workspace(WorkspaceId(1))))
    );
    assert_eq!(
        press(Does::Press, QUIET),
        Some(Act::Toggle(Fold::QuietTabs(WorkspaceId(1))))
    );
    let port = Spot::Port(3000);
    let ports = [WS, port];
    let press = act(Does::Press, Some(port), &ports, &Folds::default());
    assert_eq!(press, Some(Act::OpenPort(3000)));
    assert_eq!(act(Does::Press, None, &ports, &Folds::default()), None);
}

#[test]
fn left_folds_and_then_goes_to_the_title() {
    let mut folds = Folds::default();
    let one = Fold::Tab(TabId(2));
    let open = act(Does::Open(true), Some(tab(2)), &drawn(), &folds);
    assert_eq!(open, Some(Act::Toggle(one)));
    folds.toggle(one);
    let again = act(Does::Open(true), Some(tab(2)), &drawn(), &folds);
    assert_eq!(again, None, "open already");
    let left = act(Does::Open(false), Some(tab(2)), &drawn(), &folds);
    assert_eq!(left, Some(Act::Toggle(one)));
    assert_eq!(
        press(Does::Open(false), tab(2)),
        Some(Act::Stand(WS)),
        "closed: its title"
    );
    assert_eq!(press(Does::Open(false), QUIET), Some(Act::Stand(WS)));
    assert_eq!(press(Does::Open(false), tab(3)), Some(Act::Stand(NEXT_WS)));
    assert_eq!(press(Does::Open(false), FUXX), None, "it has no title");
    let title = press(Does::Open(false), WS);
    assert_eq!(title, Some(Act::Toggle(Fold::Workspace(WorkspaceId(1)))));
    let port = Spot::Port(80);
    let left = act(
        Does::Open(false),
        Some(port),
        &[WS, port],
        &Folds::default(),
    );
    assert_eq!(left, Some(Act::Stand(WS)));
}

#[test]
fn left_and_right_choose_between_the_gauges() {
    assert_eq!(press(Does::Open(true), SENT), Some(Act::Stand(RECEIVED)));
    assert_eq!(press(Does::Open(false), RECEIVED), Some(Act::Stand(SENT)));
}

#[test]
fn going_to_a_tab_needs_a_tab() {
    assert_eq!(press(Does::GoToTab, tab(1)), Some(Act::GoTo(tab(1))));
    assert_eq!(press(Does::GoToTab, WS), None);
    assert_eq!(press(Does::GoToTab, FUXX), None);
    let port = Spot::Port(80);
    let go = act(Does::GoToTab, Some(port), &[port], &Folds::default());
    assert_eq!(go, Some(Act::GoTo(port)));
}

#[test]
fn the_cursor_survives_its_row() {
    let before = drawn();
    let without = |gone: &[Spot]| -> Vec<Spot> {
        let kept = before.iter().filter(|s| !gone.contains(s));
        kept.copied().collect()
    };
    let at = |cursor: Spot, now: &[Spot]| settle(Some(cursor), &before, now);
    assert_eq!(at(tab(1), &before), Some(tab(1)));
    assert_eq!(
        at(tab(1), &without(&[tab(1)])),
        Some(tab(2)),
        "the next row"
    );
    let end = without(&[FUXX, tab(3)]);
    assert_eq!(at(tab(3), &end), Some(NEXT_WS), "else the one before");
    assert_eq!(at(tab(1), &[]), None);
    assert_eq!(settle(None, &before, &before), None);
}
