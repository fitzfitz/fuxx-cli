use super::edge::{PANE_COLUMN_MIN, clamp, drawn_width, width_for_edge};
use super::follow::{Follow, REFRESH, back_off, lookup_due, resolve_folder, root_from};
use super::strip::{SWITCH_GAP, SWITCH_SEGMENT, SWITCH_SEGMENT_RADIUS, SWITCH_SIDE};
use super::*;
use crate::restore::decode;
use crate::terminal_layout::TerminalData;
use fuxx_ui::theme::tokens::size::CARD_INSET;
use std::path::{Path, PathBuf};

#[test]
fn a_file_without_the_right_sidebar_opens_it_closed_and_300_wide() {
    let saved = decode(r#"{"version":2,"sessions":[{}]}"#).expect("loads");
    let mut state = RightSidebarState::new();
    state.hidden = false;
    state.width = 410.0;
    state.load(&saved);
    assert!(state.hidden);
    assert_eq!(state.width, 300.0);
    // As saved: shown, and a width out of range comes back in it.
    let saved =
        decode(r#"{"version":2,"right_sidebar_hidden":false,"right_sidebar_width":1200.0}"#)
            .expect("loads");
    state.load(&saved);
    assert!(!state.hidden);
    assert_eq!(state.width, 560.0);
}

/// Your report "agent tab doesnt update the right panel": a terminal is followed itself, an agent tab by its
/// folder (its own test), and a page or a file keeps what was followed.
#[test]
fn a_tab_is_followed_as_its_kind_says() {
    let terminal = crate::terminal_tab_item::terminal_facts(7, None);
    assert_eq!(terminal.follow, Follow::Terminal(7));
    let page = crate::browser_tab_item::browser_facts(None);
    assert_eq!(page.follow, Follow::Keep);
}

#[test]
fn the_git_tab_hides_outside_a_repo() {
    // Your words: "hide git tab if the folder is not git". Only once that's known: while
    // the folder's root is being looked up the tab stays (no flicker).
    assert_eq!(
        Panel::shown(Some(false), true),
        vec![Panel::Files, Panel::Activity, Panel::Agents]
    );
    assert_eq!(Panel::shown(Some(true), true), Panel::ALL.to_vec());
    assert_eq!(
        Panel::shown(None, true),
        Panel::ALL.to_vec(),
        "not known yet"
    );
    // Changes chosen in a folder that isn't a repo: Files shows.
    assert_eq!(Panel::Changes.shown_as(Some(false), false), Panel::Files);
    assert_eq!(Panel::Changes.shown_as(None, false), Panel::Changes);
    assert_eq!(
        Panel::Activity.shown_as(Some(false), false),
        Panel::Activity
    );
}

#[test]
fn panels_are_files_changes_activity_and_load_by_key() {
    assert_eq!(
        Panel::ALL,
        [Panel::Files, Panel::Changes, Panel::Activity, Panel::Agents]
    );
    let labels = Panel::ALL.map(Panel::label);
    assert_eq!(labels, ["Files", "Changes", "Activity", "Agents"]);
    let keys = Panel::ALL.map(Panel::key);
    assert_eq!(keys, ["files", "changes", "activity", "agents"]);
    for panel in Panel::ALL {
        assert_eq!(Panel::from_key(Some(panel.key())), panel);
    }
    assert_eq!(Panel::from_key(Some("changes")), Panel::Changes);
    // Missing or unknown (a newer or hand-edited file): Files.
    assert_eq!(Panel::from_key(None), Panel::Files);
    assert_eq!(Panel::from_key(Some("bogus")), Panel::Files);
    assert_eq!(Panel::from_key(Some("Changes")), Panel::Files);
    assert_eq!(Panel::default(), Panel::Files);
    // Loaded with the rest of the sidebar's state.
    let mut state = RightSidebarState::new();
    let saved = decode(r#"{"version":2,"right_sidebar_panel":"activity"}"#).expect("loads");
    state.load(&saved);
    assert_eq!(state.panel, Panel::Activity);
    state.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(state.panel, Panel::Files);
}

#[test]
fn its_width_stays_between_220_and_560() {
    assert_eq!(clamp(Some(100.0)), 220.0);
    assert_eq!(clamp(Some(900.0)), 560.0);
    assert_eq!(clamp(Some(333.0)), 333.0);
    assert_eq!(clamp(None), 300.0);
    assert_eq!(clamp(Some(f32::NAN)), 300.0);
}

#[test]
fn its_left_edge_follows_the_pointer() {
    // M11al §6.7: the pointer is on the 1 px hairline left of the panel, and the panel
    // ends where the card does, `CARD_INSET` short of the window's right. In a 1280 pt
    // window, the pointer at x = 971.5 (the middle of the line at 971) makes it 300 wide
    // (972 to 1272); 80 left, 80 wider.
    assert_eq!(width_for_edge(1280.0, 971.5), 300.0);
    assert_eq!(width_for_edge(1280.0, 891.5), 380.0);
    // Never past its bounds.
    assert_eq!(width_for_edge(1280.0, 1270.0), 220.0);
    assert_eq!(width_for_edge(1280.0, 10.0), 560.0);
}

#[test]
fn a_local_terminal_folder_is_its_report_else_the_kernels_else_where_it_started() {
    let report = Some(PathBuf::from("/a/reported"));
    let cwd = || Some(PathBuf::from("/a/cwd"));
    let project = Some(PathBuf::from("/a/project"));
    let got = resolve_folder(report.clone(), false, cwd, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/reported")));
    let got = resolve_folder(None, false, cwd, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/cwd")));
    let got = resolve_folder(None, false, || None, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/project")));
    assert_eq!(resolve_folder(None, false, || None, None), None);
}

#[test]
fn an_ssh_terminal_folder_is_only_what_it_reported() {
    // The kernel's answer and the start folder are this Mac's, not the far machine's.
    let asked = std::cell::Cell::new(false);
    let cwd = || {
        asked.set(true);
        Some(PathBuf::from("/local/cwd"))
    };
    let project = Some(PathBuf::from("/local/project"));
    assert_eq!(resolve_folder(None, true, cwd, project.clone()), None);
    assert!(!asked.get(), "no kernel lookup for an ssh terminal");
    let got = resolve_folder(Some(PathBuf::from("/srv/app")), true, || None, project);
    assert_eq!(got.as_deref(), Some(Path::new("/srv/app")));
}

#[test]
fn a_narrow_window_keeps_the_panes_200_wide() {
    // Room for it: drawn as wide as saved.
    assert_eq!(drawn_width(300.0, 1280.0, 240.0), 300.0);
    // 700 wide with the left sidebar's 240: the card is flush against the sidebar and
    // `CARD_INSET` from the window's right, the card's left edge and the hairline take 1
    // each, the panes keep 200, so 250 is drawn.
    assert_eq!(drawn_width(300.0, 700.0, 240.0), 250.0);
    // Without the left sidebar (the card `CARD_INSET` from the window's left too): 500
    // wide leaves it 282.
    assert_eq!(drawn_width(300.0, 518.0, 0.0), 300.0);
    assert_eq!(drawn_width(300.0, 500.0, 0.0), 282.0);
    assert_eq!(drawn_width(560.0, 500.0, 0.0), 282.0);
    // Too narrow for any of it: none drawn, never less.
    assert_eq!(drawn_width(300.0, 300.0, 240.0), 0.0);
    assert_eq!(PANE_COLUMN_MIN, 200.0);
}

/// Where the hairline left of the panel is drawn (its left x) for a panel `width` wide in
/// a window `window_width` wide (M11al §3.2): the panel runs to the card's outer right,
/// `CARD_INSET` from the window's right, the 1 px line just left of it.
fn hairline_left(window_width: f32, width: f32) -> f32 {
    window_width - CARD_INSET - width - HAIRLINE
}

/// The panes' width from inside the card's 1 px left edge to the hairline (M11al §3.1: the
/// card is flush against a shown left sidebar `left` wide, else `CARD_INSET` from the
/// window's left).
fn panes_width(width: f32, window_width: f32, left: f32) -> f32 {
    let card_left = if left > 0.0 { left } else { CARD_INSET };
    let line = if width > 0.0 {
        hairline_left(window_width, width)
    } else {
        window_width - CARD_INSET
    };
    line - card_left - HAIRLINE
}

#[test]
fn width_for_edge_puts_the_hairline_under_the_pointer() {
    // M11al §6.7: the 6 pt grab strip is centred on the hairline, so the pointer is on the
    // line: the panel's width for pointer x puts the line's middle at x, less than half a
    // point off (the old maths, a 6 pt gap's middle, missed it by exactly that). The same
    // with the left sidebar hidden or 290 wide: the panel's right is the card's, which no
    // left sidebar moves.
    let window = 1280.0;
    for left in [0.0, 290.0] {
        for x in [720.0, 760.25, 900.5, 971.5, 1000.0, 1050.0] {
            let width = width_for_edge(window, x);
            // Room for it in this window: drawn as wide as it is.
            assert_eq!(
                drawn_width(width, window, left),
                width,
                "x {x}, left {left}"
            );
            let middle = hairline_left(window, width) + HAIRLINE / 2.0;
            assert!(
                (middle - x).abs() < 0.5,
                "x {x}, left {left}: the hairline's middle at {middle}"
            );
        }
    }
}

#[test]
fn drawn_width_keeps_the_panes_their_minimum() {
    // An 800 pt window beside a 290 pt left sidebar: 300 drawn, the panes keep at least
    // `PANE_COLUMN_MIN`.
    let drawn = drawn_width(300.0, 800.0, 290.0);
    assert_eq!(drawn, 300.0);
    assert!(panes_width(drawn, 800.0, 290.0) >= PANE_COLUMN_MIN);
    // Narrower: the panel gives way, the panes keep exactly their minimum.
    for (window, left) in [(520.0, 290.0), (700.0, 290.0), (600.0, 0.0), (450.0, 0.0)] {
        let drawn = drawn_width(560.0, window, left);
        assert!(drawn > 0.0 && drawn < 560.0, "{window}, {left}: {drawn}");
        assert_eq!(
            panes_width(drawn, window, left),
            PANE_COLUMN_MIN,
            "{window}, {left}"
        );
    }
    // 520 beside 290 leaves the panel 20 (520 − 290 − 200 − `CARD_INSET` − the card's left
    // edge − the hairline).
    assert_eq!(drawn_width(300.0, 520.0, 290.0), 20.0);
    // No room left for it: none drawn (never less), the panes keep the whole card.
    for (window, left) in [(499.0, 290.0), (440.0, 240.0), (217.0, 0.0), (200.0, 0.0)] {
        assert_eq!(drawn_width(300.0, window, left), 0.0, "{window}, {left}");
    }
    assert!(panes_width(0.0, 499.0, 290.0) >= PANE_COLUMN_MIN);
}

#[test]
fn it_refreshes_on_a_new_terminal_or_every_two_seconds() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    // Never looked up, or for another terminal: now.
    assert!(lookup_due(None, 7, now));
    assert!(lookup_due(Some((6, now)), 7, now));
    // The same terminal: once 2 s have passed.
    assert!(!lookup_due(
        Some((7, now)),
        7,
        now + Duration::from_millis(1999)
    ));
    assert!(lookup_due(Some((7, now)), 7, now + REFRESH));
}

#[test]
fn a_failed_status_backs_off_to_30_s_and_a_good_one_resets_it() {
    let mut wait = REFRESH;
    let mut seen = Vec::new();
    for _ in 0..6 {
        wait = back_off(wait, false);
        seen.push(wait.as_secs());
    }
    assert_eq!(seen, [4, 8, 16, 30, 30, 30]);
    assert_eq!(back_off(wait, true), REFRESH);
    assert_eq!(back_off(REFRESH, true), REFRESH);
}

/// git's answer to "which repo is this folder in": a top folder (a repo's root), "not a
/// repo" (exit 128, or no git: the folder is the root), or no answer (failed, slower than
/// the cap): no root, to ask again later.
#[test]
fn a_root_is_a_repo_s_top_else_the_folder_and_no_answer_is_none() {
    let real = Path::new("/w/app/src");
    assert_eq!(
        root_from(real, Some(Some(PathBuf::from("/w/app")))),
        Some((PathBuf::from("/w/app"), true, Some(PathBuf::from("src"))))
    );
    assert_eq!(
        root_from(real, Some(None)),
        Some((real.to_path_buf(), false, Some(PathBuf::new())))
    );
    assert_eq!(root_from(real, None), None);
}

/// Part 4: one system for the three panels (note 73): 28 pt rows, a 42 pt header, 14 / 12 pt
/// text, 16 pt icons, pills inset 6 pt so everything starts on the 12 pt edge.
#[test]
fn the_switch_shows_each_panel_as_an_icon_with_its_name_in_the_tooltip() {
    // Your call (2026-11-20): "a full width tab with icons only, tooltip for the label".
    use fuxx_ui::icons::Icon;
    assert_eq!(
        Panel::ALL.map(Panel::icon),
        [Icon::Folder, Icon::GitCompare, Icon::Activity, Icon::Users]
    );
    assert_eq!(
        Panel::ALL.map(Panel::label),
        ["Files", "Changes", "Activity", "Agents"]
    );
}

#[test]
fn agents_panel_only_while_an_agent_is_followed() {
    assert_eq!(
        Panel::shown(Some(true), false),
        [Panel::Files, Panel::Changes, Panel::Activity]
    );
    assert_eq!(
        Panel::shown(Some(false), true),
        [Panel::Files, Panel::Activity, Panel::Agents]
    );
    assert_eq!(Panel::Agents.shown_as(Some(true), false), Panel::Files);
    assert_eq!(Panel::Agents.shown_as(None, true), Panel::Agents);
    assert_eq!(Panel::Changes.shown_as(Some(false), true), Panel::Files);
    assert_eq!(Panel::Agents.icon(), fuxx_ui::icons::Icon::Users);
}

#[test]
fn an_agent_tab_lists_its_agent_and_folder_only_when_recorded() {
    use crate::right_sidebar_agents::agent_sessions_of;
    let agent = |provider: &str| {
        crate::agent_tab::tab_item::AgentData {
            provider: provider.into(),
            cwd: PathBuf::from("/w/api"),
            conversation: None,
            mode: None,
            title: None,
            model: None,
            effort: None,
            classic: None,
            account: None,
        }
        .boxed()
    };
    assert_eq!(
        agent_sessions_of(agent("claude").as_ref()),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    // A Native tab's id names its protocol too; the record keeps the agent's plain name (review finding 1).
    assert_eq!(
        agent_sessions_of(agent("claude+native").as_ref()),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(
        agent_sessions_of(agent("codex+native").as_ref()),
        Some(("codex".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(agent_sessions_of(agent("agy").as_ref()), None);
    assert_eq!(agent_sessions_of(agent("my-own-agent").as_ref()), None);
    assert_eq!(agent_sessions_of(TerminalData::boxed(3).as_ref()), None);
}

#[test]
fn the_agents_scope_loads_with_the_sidebar() {
    use crate::agent_sessions::Scope;
    let mut state = RightSidebarState::new();
    assert_eq!(state.agents_scope, Scope::Project);
    let saved = decode(r#"{"version":2,"right_sidebar_agents_scope":"all"}"#).expect("loads");
    state.load(&saved);
    assert_eq!(state.agents_scope, Scope::All);
    state.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(state.agents_scope, Scope::Project);
}

#[test]
fn agents_chosen_refreshes_files_at_once() {
    // With Agents chosen but no agent tab followed, Files stands in: "refresh now" must reach it.
    let mut state = RightSidebarState::new();
    state.panel = Panel::Agents;
    state.files.refreshed = Some(std::time::Instant::now());
    state.refresh_now();
    assert!(state.files.refreshed.is_none());
}

#[test]
fn the_agents_list_is_made_only_once_its_panel_shows() {
    use crate::right_sidebar_agents::agents_group_wanted;
    assert!(agents_group_wanted(Panel::Agents, false));
    assert!(!agents_group_wanted(Panel::Agents, true), "sidebar closed");
    assert!(!agents_group_wanted(Panel::Files, false));
}

#[test]
fn the_switch_is_a_row_of_28_pt_squares() {
    // The tabs: no track, 28 pt squares as the pane tabs, corners 8, 2 apart, 8 from the
    // strip's side, left-aligned.
    assert_eq!((SWITCH_SIDE, SWITCH_GAP, SWITCH_SEGMENT), (8.0, 2.0, 28.0));
    assert_eq!(SWITCH_SEGMENT_RADIUS, 8.0);
    assert_eq!(SWITCH_SEGMENT, crate::tab_bar::TAB);
}
