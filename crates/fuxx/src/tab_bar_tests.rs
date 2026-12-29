use super::*;
use fuxx_browser_ui::tab::BROWSER_TITLE;
use fuxx_terminal_ui::layout::{TerminalData, terminal_in};
use fuxx_ui::theme::Theme;

#[test]
fn done_while_not_shown_is_unseen() {
    assert!(done_unseen_after(
        Status::Working,
        Status::Done,
        false,
        false
    ));
}

#[test]
fn done_while_shown_is_seen() {
    assert!(!done_unseen_after(
        Status::Working,
        Status::Done,
        true,
        false
    ));
}

#[test]
fn staying_done_keeps_what_it_was() {
    assert!(done_unseen_after(Status::Done, Status::Done, true, true));
    assert!(!done_unseen_after(Status::Done, Status::Done, false, false));
}

#[test]
fn leaving_done_clears_unseen() {
    assert!(!done_unseen_after(
        Status::Done,
        Status::Working,
        false,
        true
    ));
    assert!(!done_unseen_after(
        Status::Done,
        Status::Waiting,
        false,
        true
    ));
}

#[test]
fn idle_and_done_draw_no_mark() {
    assert_eq!(tab_mark(Status::Idle, false), None);
    assert_eq!(tab_mark(Status::Done, false), None);
}

#[test]
fn working_and_waiting_keep_their_marks() {
    assert_eq!(tab_mark(Status::Working, false), Some(TabMark::Working));
    assert_eq!(tab_mark(Status::Waiting, false), Some(TabMark::Waiting));
}

#[test]
fn an_unseen_finish_draws_the_dot() {
    assert_eq!(tab_mark(Status::Done, true), Some(TabMark::Unseen));
}

#[test]
fn natural_width_reserves_no_dot_for_a_seen_done() {
    let seen_done = natural_width(80.0, tab_mark(Status::Done, false).is_some());
    assert_eq!(seen_done, natural_width(80.0, false));
    assert!(natural_width(80.0, tab_mark(Status::Working, false).is_some()) > seen_done);
}

#[test]
fn a_flying_tab_shows_the_plane_and_keeps_its_title_width() {
    assert_eq!(plane_room(false), 0.0);
    assert_eq!(
        natural_width(80.0 + plane_room(true), false),
        natural_width(80.0, false) + PART_GAP + PLANE
    );
}

fn ui() -> UiColors {
    Theme::default().ui()
}

/// What terminal `sN`'s kind tells the bar at `now`, `secs` into `status`; `title`: the program's own.
fn terminal(
    id: u64,
    (label, title): (&str, Option<&str>),
    status: Status,
    secs: u64,
    now: std::time::Instant,
) -> TabFacts {
    let look = crate::terminal_host::tab_item::TerminalLook {
        label: label.to_string().into(),
        title: title.map(|t| t.to_string().into()),
        status,
        since: now - Duration::from_secs(secs),
    };
    crate::terminal_host::tab_item::terminal_facts(id, Some(look))
}

/// The tooltip of a pane's one terminal tab, that long in `status`.
fn terminal_tip(label: &str, title: Option<&str>, status: Status, secs: u64) -> String {
    let now = std::time::Instant::now();
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![fuxx_workspace::model::Tab {
            id: TabId(10),
            data: TerminalData::boxed(1),
        }],
        active: TabId(10),
    };
    let facts = terminal(1, (label, title), status, secs, now);
    bar_tabs(&pane, |_, _| Some(facts.clone()), now)[0]
        .tip
        .clone()
}

#[test]
fn a_terminal_keeps_its_icon_whatever_its_status_a_browser_a_globe() {
    // M11al: the status mark no longer takes the icon's place (it follows the title), so
    // the icon depends on the kind only (and a busy terminal's tab keeps `>_`, see
    // `bar_tabs_follow_the_pane_in_order_with_titles_icons_and_the_active_one`).
    // A browser's, as its kind tells the bar (Arch 3b).
    assert_eq!(
        crate::browser_host::tab_item::browser_facts(None).icon,
        TabIcon::Globe
    );
}

#[test]
fn the_tooltip_adds_status_and_age_while_busy() {
    assert_eq!(
        tip("shell", Status::Idle, Duration::from_secs(900), 0),
        "shell"
    );
    assert_eq!(
        tip(
            "claude",
            Status::Waiting,
            Duration::from_secs(4 * 60 + 12),
            0
        ),
        "claude — waiting 4m"
    );
    assert_eq!(
        tip("codex", Status::Working, Duration::from_secs(32), 0),
        "codex — working 32s"
    );
}

#[test]
fn the_tooltip_adds_the_program_s_title_on_a_second_line_when_it_says_more() {
    assert_eq!(
        terminal_tip("fuxx-cli", Some("me@mac:~/fuxx-cli"), Status::Idle, 0),
        "fuxx-cli\nme@mac:~/fuxx-cli"
    );
    assert_eq!(
        terminal_tip("api", Some("✳ Fix the tests"), Status::Working, 32),
        "api — working 32s\n✳ Fix the tests"
    );
    // The same as the name, or blank: nothing more.
    assert_eq!(terminal_tip("vim", Some("vim"), Status::Idle, 0), "vim");
    assert_eq!(terminal_tip("vim", Some(" "), Status::Idle, 0), "vim");
}

#[test]
fn bar_tabs_follow_the_pane_in_order_with_titles_icons_and_the_active_one() {
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![
            fuxx_workspace::model::Tab {
                id: TabId(10),
                data: TerminalData::boxed(1),
            },
            fuxx_workspace::model::Tab {
                id: TabId(11),
                data: fuxx_browser_ui::tab::BrowserData::new(None).boxed(),
            },
            fuxx_workspace::model::Tab {
                id: TabId(12),
                data: TerminalData::boxed(2),
            },
            fuxx_workspace::model::Tab {
                id: TabId(13),
                data: TerminalData::boxed(9),
            },
        ],
        active: TabId(12),
    };
    let now = std::time::Instant::now();
    let tabs = bar_tabs(
        &pane,
        |_, data| {
            Some(match terminal_in(data) {
                Some(1) => terminal(1, ("shell", None), Status::Idle, 0, now),
                Some(2) => terminal(2, ("claude", None), Status::Waiting, 95, now),
                Some(id) => crate::terminal_host::tab_item::terminal_facts(id, None),
                None => crate::browser_host::tab_item::browser_facts(None),
            })
        },
        now,
    );
    let ids: Vec<TabId> = tabs.iter().map(|t| t.tab).collect();
    assert_eq!(ids, [TabId(10), TabId(11), TabId(12), TabId(13)]);
    let titles: Vec<&str> = tabs.iter().map(|t| t.title.as_ref()).collect();
    assert_eq!(titles, ["shell", BROWSER_TITLE, "claude", "Terminal"]);
    let icons: Vec<TabIcon> = tabs.iter().map(|t| t.icon).collect();
    assert_eq!(
        icons,
        [
            TabIcon::Terminal,
            TabIcon::Globe,
            TabIcon::Terminal,
            TabIcon::Terminal
        ]
    );
    let active: Vec<bool> = tabs.iter().map(|t| t.active).collect();
    assert_eq!(active, [false, false, true, false]);
    // A double click renames a terminal's, not a page's.
    assert!(tabs[0].click_renames && !tabs[1].click_renames);
    assert_eq!(tabs[1].status, Status::Idle);
    assert_eq!(tabs[2].tip, "claude — waiting 1m");
    assert_eq!(tabs[3].tip, "Terminal");
    // A terminal's mark is its `sN`; a page has none.
    assert_eq!(tabs[0].mark, Some(("tab", 1)));
    assert_eq!(tabs[1].mark, None);
    assert!(!tabs[0].attachable && !tabs[1].attachable);
}

/// M11bl: a finished tab's tip says what still runs in place of its status; a busy one's its status.
#[test]
fn the_tabs_tip_says_what_still_runs() {
    let age = Duration::from_secs(240);
    for status in [Status::Done, Status::Idle] {
        let said = tip("fix tests", status, age, 2);
        assert_eq!(said, "fix tests — 2 running");
    }
    let working = tip("fix tests", Status::Working, age, 0);
    assert_eq!(
        working,
        format!("fix tests — {} 4m", Status::Working.as_str())
    );
}

/// A tab's mark and whether it attaches are its kind's answer (an agent's `aN`, while its slot says so).
#[test]
fn a_tab_is_marked_as_its_kind_says() {
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![fuxx_workspace::model::Tab {
            id: TabId(10),
            data: fuxx_browser_ui::tab::BrowserData::new(None).boxed(),
        }],
        active: TabId(10),
    };
    let facts = crate::tab_facts::TabFacts {
        mark: Some((crate::sidebar::AGENT_MARK, 4)),
        attachable: true,
        ..crate::browser_host::tab_item::browser_facts(None)
    };
    let tabs = bar_tabs(&pane, |_, _| Some(facts.clone()), std::time::Instant::now());
    assert_eq!(tabs[0].mark, Some((crate::sidebar::AGENT_MARK, 4)));
    assert!(tabs[0].attachable);
}

#[test]
fn a_terminal_tab_s_tooltip_carries_its_program_s_title() {
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![fuxx_workspace::model::Tab {
            id: TabId(10),
            data: TerminalData::boxed(1),
        }],
        active: TabId(10),
    };
    let now = std::time::Instant::now();
    let program = Some("me@mac:~/fuxx-cli");
    let facts = terminal(1, ("fuxx-cli", program), Status::Idle, 0, now);
    let tabs = bar_tabs(&pane, |_, _| Some(facts.clone()), now);
    assert_eq!(tabs[0].title.as_ref(), "fuxx-cli");
    assert_eq!(tabs[0].tip, "fuxx-cli\nme@mac:~/fuxx-cli");
}

#[test]
fn tile_glyphs_take_their_kind_s_colour() {
    // M11al §4.3: a terminal's and a browser's glyph in the accent, a file's in `text_dim`,
    // an agent's in its provider's colour, held to the marks' floor on the tile.
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        assert_eq!(tile_ink(&ui, TabIcon::Terminal), ui.accent, "{name}");
        assert_eq!(tile_ink(&ui, TabIcon::Globe), ui.accent, "{name}");
        let file = TabIcon::File(fuxx_ui::icons::file_icons::FileLogo("file"));
        assert_eq!(tile_ink(&ui, file), ui.text_dim, "{name}");
        let agent = TabIcon::Agent {
            badge: "CC",
            rgb: 0x7a4a2a,
            logo: None,
        };
        let ink = tile_ink(&ui, agent);
        let floor = fuxx_ui::theme::tokens::MARK_MIN;
        assert!(
            fuxx_ui::theme::tokens::contrast(ink, ui.card_lift) >= floor,
            "{name}: {ink:?} on the tile"
        );
        let brown = Rgb {
            r: 0x7a,
            g: 0x4a,
            b: 0x2a,
        };
        assert_eq!(
            ink,
            fuxx_ui::theme::readable(brown, &[ui.card_lift], floor),
            "{name}"
        );
    }
}

#[test]
fn look_active_focused_is_tab_active() {
    let ui = ui();
    // M11al: the focused pane's shown tab has the accent wash, full text, no hover change.
    for status in [Status::Idle, Status::Working, Status::Waiting, Status::Done] {
        assert_eq!(
            look(&ui, status, true, true),
            Look {
                fill: Some(ui.tab_active),
                hover: None,
                text: ui.text,
            },
            "{status:?}"
        );
    }
}

#[test]
fn look_active_unfocused_is_card_lift() {
    let ui = ui();
    // An unfocused split pane's shown tab: a neutral wash a step above the other pills
    // (no per-pane ring, M11al §3.3; pills, chore 2026-11-20).
    for status in [Status::Idle, Status::Waiting] {
        assert_eq!(
            look(&ui, status, true, false),
            Look {
                fill: Some(ui.card_lift),
                hover: None,
                text: ui.text,
            },
            "{status:?}"
        );
    }
}

#[test]
fn look_inactive_is_a_quiet_pill_with_faint_text() {
    let ui = ui();
    // Every tab is a pill (chore 2026-11-20); the others quieter than the shown one (spec
    // B-C, "inactive tabs … slightly more darker"): `tab_idle`, `tab_idle_hover` under the
    // pointer, and faint text; in the focused pane or not.
    for focused in [true, false] {
        for status in [Status::Idle, Status::Working, Status::Done] {
            assert_eq!(
                look(&ui, status, false, focused),
                Look {
                    fill: Some(ui.tab_idle),
                    hover: Some(ui.tab_idle_hover),
                    text: ui.tab_idle_text,
                },
                "{status:?}, focused {focused}"
            );
        }
    }
}

/// Spec B-C: an inactive tab sits between the card and the shown tab, so the shown one
/// stands out; its icon is quieter on dark themes until it is hovered.
#[test]
fn inactive_tabs_are_quieter_than_the_shown_one() {
    use fuxx_ui::theme::tokens::{contrast, relative_luminance};
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let l = relative_luminance;
        let (card, idle, hover, active) = (
            l(ui.card),
            l(ui.tab_idle),
            l(ui.tab_idle_hover),
            l(ui.tab_active),
        );
        let between = |x: f32| {
            (x - card) * (active - card) >= 0.0 && (x - card).abs() < (active - card).abs()
        };
        assert!(
            between(idle) && between(hover),
            "{name}: idle {idle} hover {hover}"
        );
        // Its title quieter than faint text (your words, 2026-11-22: "inactive tab make the
        // text more transparent"), still a mark's floor on its fill.
        for on in [ui.tab_idle, ui.tab_idle_hover] {
            let got = contrast(ui.tab_idle_text, on);
            assert!(
                got >= fuxx_ui::theme::tokens::MARK_MIN - 0.01,
                "{name}: title {got:.2}"
            );
            assert!(
                got < contrast(ui.text_faint, on),
                "{name}: quieter than faint ({got:.2})"
            );
        }
        let dark = theme.is_dark();
        assert_eq!(
            icon_opacity(false, dark),
            if dark { 0.75 } else { 1.0 },
            "{name}"
        );
        assert_eq!(icon_opacity(true, dark), 1.0, "{name}");
    }
}

#[test]
fn a_tab_is_a_small_pill() {
    // Your reference (2026-11-20): a pill, not that big.
    assert_eq!(TAB, 28.0);
    assert_eq!(TAB_RADIUS, TAB / 2.0);
}

#[test]
fn a_tab_is_as_wide_as_its_title_between_the_bounds() {
    // The tile, the title, the ×, each a gap apart, inside the padding.
    let parts = 2.0 * TAB_PAD + TILE + 2.0 * PART_GAP + CLOSE;
    assert_eq!(natural_width(60.0, false), parts + 60.0);
    // A status dot takes its own gap.
    assert_eq!(natural_width(60.0, true), parts + 60.0 + PART_GAP + 8.0);
    // Never narrower than the least, nor wider than the most.
    assert_eq!(natural_width(1.0, false), TAB_MIN_WIDTH);
    assert_eq!(natural_width(900.0, true), TAB_MAX_WIDTH);
}

#[test]
fn look_waiting_inactive_keeps_its_tint() {
    let ui = ui();
    for focused in [true, false] {
        assert_eq!(
            look(&ui, Status::Waiting, false, focused),
            Look {
                fill: Some(ui.waiting_tint),
                hover: Some(ui.waiting_hover),
                text: ui.text_faint,
            },
            "focused {focused}"
        );
    }
}

#[test]
fn the_buttons_are_plus_the_splits_and_the_right_sidebar() {
    assert_eq!(
        BarButton::ALL,
        [
            BarButton::NewTab,
            BarButton::SplitRight,
            BarButton::SplitDown,
            BarButton::RightSidebar
        ]
    );
    // + opens the new tab menu (chore 2026-11-23); ⌘T alone makes a tab like the last.
    assert_eq!(
        BarButton::ALL.map(BarButton::tooltip),
        [
            "New Tab",
            "Split Right (⌘D)",
            "Split Down (⇧⌘D)",
            "Toggle right sidebar (⌥⌘\\)"
        ]
    );
    // + follows the last tab; the splits and the right sidebar's stay pinned on the right
    // (batch 3, chore 1: the ⋯ is gone).
    assert_eq!(
        BarButton::PINNED,
        [
            BarButton::SplitRight,
            BarButton::SplitDown,
            BarButton::RightSidebar
        ]
    );
}

/// Batch 3, chore 1: the splits on every pane's bar, 4 apart, 8 before the toggle (top
/// right only); a narrow pane (`BarPlace::narrow`) hides them, ⌘D and ⇧⌘D still work.
#[test]
fn the_pinned_buttons_follow_the_bars_place() {
    let place = |top_right, narrow| BarPlace {
        top_right,
        narrow,
        ..BarPlace::default()
    };
    assert_eq!(
        pinned_buttons(place(true, false)),
        [
            (BarButton::SplitRight, 0.0),
            (BarButton::SplitDown, BUTTON_GAP),
            (BarButton::RightSidebar, SPLIT_TO_TOGGLE)
        ]
    );
    assert_eq!(
        pinned_buttons(place(false, false)),
        [
            (BarButton::SplitRight, 0.0),
            (BarButton::SplitDown, BUTTON_GAP)
        ]
    );
    assert_eq!(
        pinned_buttons(place(true, true)),
        [(BarButton::RightSidebar, 0.0)]
    );
    assert!(pinned_buttons(place(false, true)).is_empty());
    assert_eq!((BUTTON, BUTTON_ICON, SPLIT_TO_TOGGLE), (24.0, 14.0, 8.0));
}

#[test]
fn the_gap_shows_where_a_dragged_tab_would_land() {
    // codex (2 of 4, 120 px) dragged along its own bar: the gap moves, the tabs between
    // slide aside.
    let own = Some(2);
    assert_eq!(
        tab_offsets(4, own, Landing::Here(1), 120.0),
        [0.0, 120.0, 0.0, 0.0]
    );
    assert_eq!(
        tab_offsets(4, own, Landing::Here(3), 120.0),
        [0.0, 0.0, 0.0, -120.0]
    );
    // Over another pane's bar, the gap opens there (before its second tab) ...
    assert_eq!(
        tab_offsets(3, None, Landing::Here(1), 120.0),
        [0.0, 120.0, 120.0]
    );
    // ... and its own bar closes up; as over a sidebar row that takes it.
    assert_eq!(
        tab_offsets(4, own, Landing::Elsewhere, 120.0),
        [0.0, 0.0, 0.0, -120.0]
    );
    // Over nothing that takes it: the gap is back at its own place.
    assert_eq!(tab_offsets(4, own, Landing::Nowhere, 120.0), [0.0; 4]);
    // A bar it isn't over and didn't come from: still.
    assert_eq!(tab_offsets(3, None, Landing::Elsewhere, 120.0), [0.0; 3]);
    assert_eq!(tab_offsets(3, None, Landing::Nowhere, 120.0), [0.0; 3]);
}

#[test]
fn a_drop_puts_the_tab_exactly_where_the_gap_was() {
    use fuxx_workspace::model::split_tree::Axis;
    use fuxx_workspace::model::{Model, Tab};
    let term = |id| TerminalData::boxed(id);
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    for id in 2..=4 {
        m.add_tab(a.pane, term(id)).unwrap();
    }
    let b = m.split(a.pane, Axis::Row, term(5)).unwrap();
    m.add_tab(b.pane, term(6)).unwrap();
    let ids = |m: &Model, pane| -> Vec<TabId> {
        m.pane(pane)
            .unwrap()
            .tabs
            .iter()
            .map(|t: &Tab| t.id)
            .collect()
    };
    let left = ids(&m, a.pane);
    // Every tab of the left bar to every slot of its own bar: it ends up at that slot (its
    // own slot: nothing to do, a click), and the others keep their order.
    for (at, &tab) in left.iter().enumerate() {
        for slot in 0..left.len() {
            let gap = gap_for_slot(slot, Some(at));
            let drop = TabDrop::Bar { pane: a.pane, gap };
            let mut moved = m.clone();
            match m.drop_place(tab, drop) {
                None => assert_eq!(slot, at, "{at} to {slot}"),
                Some((pane, index)) => {
                    assert_eq!((pane, index), (a.pane, slot), "{at} to {slot}");
                    moved.move_tab(tab, pane, index).unwrap();
                    let after = ids(&moved, a.pane);
                    assert_eq!(after[slot], tab, "{at} to {slot}");
                    let mut others = left.clone();
                    others.retain(|t| *t != tab);
                    let mut rest = after.clone();
                    rest.retain(|t| *t != tab);
                    assert_eq!(rest, others, "{at} to {slot}");
                }
            }
        }
    }
    // Into the other bar: the slot is the index there.
    let right = ids(&m, b.pane);
    for slot in 0..=right.len() {
        let drop = TabDrop::Bar {
            pane: b.pane,
            gap: gap_for_slot(slot, None),
        };
        let (pane, index) = m.drop_place(left[1], drop).unwrap();
        assert_eq!((pane, index), (b.pane, slot));
        let mut moved = m.clone();
        moved.move_tab(left[1], pane, index).unwrap();
        assert_eq!(ids(&moved, b.pane)[slot], left[1]);
    }
}

#[test]
fn a_file_tab_shows_its_file_name_and_glyph_and_its_path_in_the_tooltip() {
    let data = crate::file_tab::data::FileData::new(
        "/w/api/src/main.rs".into(),
        fuxx_text::row_map::FileMode::Plain,
    );
    let file = data.clone().boxed();
    let rust = TabIcon::File(fuxx_ui::icons::file_icons::FileLogo("rust"));
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![
            fuxx_workspace::model::Tab {
                id: TabId(10),
                data: TerminalData::boxed(1),
            },
            fuxx_workspace::model::Tab {
                id: TabId(11),
                data: file,
            },
        ],
        active: TabId(11),
    };
    let tabs = bar_tabs(
        &pane,
        |_, _| Some(crate::file_tab::tab_item::file_facts(&data)),
        std::time::Instant::now(),
    );
    assert_eq!(tabs[1].title.as_ref(), "main.rs");
    assert_eq!(tabs[1].icon, rust, "the icons chore: its kind's logo");
    assert_eq!(tabs[1].tip, "/w/api/src/main.rs");
    assert!(!tabs[1].click_renames);
    assert_eq!(tabs[1].status, Status::Idle);
    assert!(tabs[1].active);
}

#[test]
fn a_browser_tab_shows_its_page_s_title() {
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![
            fuxx_workspace::model::Tab {
                id: TabId(10),
                data: fuxx_browser_ui::tab::BrowserData::new(None).boxed(),
            },
            fuxx_workspace::model::Tab {
                id: TabId(11),
                data: fuxx_browser_ui::tab::BrowserData::new(Some("https://docs.rs/".into()))
                    .boxed(),
            },
        ],
        active: TabId(11),
    };
    let page = |tab| (tab == TabId(11)).then_some("Docs.rs");
    let tabs = bar_tabs(
        &pane,
        |tab, _| Some(crate::browser_host::tab_item::browser_facts(page(tab))),
        std::time::Instant::now(),
    );
    let titles: Vec<&str> = tabs.iter().map(|t| t.title.as_ref()).collect();
    assert_eq!(titles, [BROWSER_TITLE, "Docs.rs"]);
    assert_eq!(tabs[1].tip, "Docs.rs");
}

#[test]
fn an_agent_tab_shows_its_badge_title_and_tip() {
    let pane = Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![
            fuxx_workspace::model::Tab {
                id: TabId(20),
                data: crate::agent_tab::tab_item::AgentData {
                    provider: "claude".into(),
                    cwd: "/w".into(),
                    conversation: None,
                    mode: None,
                    title: Some("fix tests".into()),
                    model: None,
                    effort: None,
                    classic: None,
                    account: None,
                    handle: None,
                    renamed: None,
                    worked: None,
                }
                .boxed(),
            },
            fuxx_workspace::model::Tab {
                id: TabId(21),
                data: crate::agent_tab::tab_item::AgentData {
                    provider: "claude".into(),
                    cwd: "/w".into(),
                    conversation: None,
                    mode: None,
                    title: None,
                    model: None,
                    effort: None,
                    classic: None,
                    account: None,
                    handle: None,
                    renamed: None,
                    worked: None,
                }
                .boxed(),
            },
        ],
        active: TabId(20),
    };
    let now = std::time::Instant::now();
    let look = |status| crate::agent_tab::tab_item::AgentLook {
        id: 1,
        label: "Claude".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: Some(crate::logos::Logo::Claude),
        status,
        since: now - Duration::from_secs(4 * 60),
        asleep: false,
        running: 0,
        attachable: false,
    };
    let data = |tab: TabId| {
        let kind = &pane
            .tabs
            .iter()
            .find(|t| t.id == tab)
            .expect("its tab")
            .data;
        crate::agent_tab::tab_item::agent_of(kind.as_ref())
            .expect("an agent tab")
            .clone()
    };
    let tabs = bar_tabs(
        &pane,
        |tab, _| {
            Some(if tab == TabId(20) {
                crate::agent_tab::tab_item::agent_facts(
                    &data(tab),
                    Some(&look(Status::Waiting)),
                    Some("fix-tests"),
                    None,
                )
            } else {
                crate::agent_tab::tab_item::agent_facts(
                    &data(tab),
                    Some(&look(Status::Idle)),
                    None,
                    Some("Forked from fix tests at \u{201c}go\u{201d}"),
                )
            })
        },
        now,
    );
    assert_eq!(
        tabs[0].icon,
        TabIcon::Agent {
            badge: "CC",
            rgb: 0x7a4a2a,
            logo: Some(crate::logos::Logo::Claude),
        }
    );
    assert_eq!(tabs[0].title.as_ref(), "fix tests");
    assert_eq!(tabs[0].handle.as_deref(), Some("fix-tests"));
    assert_eq!(tabs[0].label().as_ref(), "fix-tests \u{b7} fix tests");
    assert_eq!(tabs[0].tip, "fix-tests \u{b7} fix tests — waiting 4m");
    assert_eq!(tabs[0].status, Status::Waiting);
    assert!(!tabs[0].click_renames);
    // Untitled: its provider's label; a fork says where it came from under it.
    assert_eq!(tabs[1].title.as_ref(), "Claude");
    assert_eq!(tabs[1].label().as_ref(), "Claude", "no handle, no dot");
    assert_eq!(
        tabs[1].tip,
        "Claude\nForked from fix tests at \u{201c}go\u{201d}"
    );
}
