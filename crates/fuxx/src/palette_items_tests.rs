use super::*;

#[test]
fn palette_scopes_cycle_round() {
    assert_eq!(Scope::All.next(), Scope::Actions);
    assert_eq!(Scope::Settings.next(), Scope::All);
    assert_eq!(Scope::All.prev(), Scope::Settings);
    assert_eq!(Scope::Actions.prev(), Scope::All);
    for s in Scope::ALL {
        assert_eq!(s.next().prev(), s);
        assert!(!s.label().is_empty());
        assert!(!s.placeholder().is_empty());
        if let Some(k) = s.kind() {
            assert_eq!(Scope::of(k), s);
        }
    }
    assert_eq!(Scope::All.kind(), None);
    assert_eq!(Scope::Files.label(), "Files");
    assert_eq!(Scope::Files.placeholder(), "Open a file");
    assert_eq!(
        Scope::Workspaces.placeholder(),
        "Go to a workspace \u{2014} number, name, group or question"
    );
    assert_eq!(
        parse_query(Scope::All, "> split"),
        (Scope::Actions, "split")
    );
    assert_eq!(
        parse_query(Scope::Workspaces, ">x"),
        (Scope::Workspaces, ">x")
    );
    assert_eq!(parse_query(Scope::All, "split"), (Scope::All, "split"));
}

/// Choosing a scope with `>` typed on All (Actions shown): the `>` was the Actions shortcut,
/// so it goes (with the spaces after it) and the rest of the text stays; otherwise the
/// text is kept as typed.
#[test]
fn choosing_a_scope_drops_the_actions_prefix() {
    assert_eq!(text_for_scope(Scope::All, "> split"), Some("split"));
    assert_eq!(text_for_scope(Scope::All, ">"), Some(""));
    assert_eq!(text_for_scope(Scope::All, "split"), None);
    assert_eq!(text_for_scope(Scope::All, " >split"), None);
    // On a narrowed scope `>` is just a letter.
    assert_eq!(text_for_scope(Scope::Workspaces, ">x"), None);
    assert_eq!(text_for_scope(Scope::Actions, ">x"), None);
}

#[test]
fn palette_step_toggles_and_rescopes() {
    assert_eq!(palette_step(None, Scope::All), Step::Open);
    assert_eq!(palette_step(Some(Scope::All), Scope::All), Step::Close);
    assert_eq!(
        palette_step(Some(Scope::All), Scope::Workspaces),
        Step::Rescope
    );
    assert_eq!(palette_step(Some(Scope::Files), Scope::All), Step::Rescope);
}

#[test]
fn palette_key_kinds() {
    assert_eq!(Key::Workspace(1).kind(), Kind::Workspace);
    assert_eq!(Key::Preset(0).kind(), Kind::Action);
    assert_eq!(Key::File("a".into()).kind(), Kind::File);
    assert_eq!(Key::Setting("x").kind(), Kind::Setting);
    assert_eq!(Key::More(Kind::File).kind(), Kind::File);
}

#[test]
fn palette_recent_keeps_the_last_twenty_newest_first() {
    let mut r = Recent::default();
    for i in 0..25 {
        r.push(Key::Workspace(i));
    }
    let all: Vec<_> = r.iter().cloned().collect();
    assert_eq!(all.len(), RECENT_MAX);
    assert_eq!(all[0], Key::Workspace(24));
    assert_eq!(all[19], Key::Workspace(5));
    assert_eq!(r.rank(&Key::Workspace(24)), Some(0));
    assert_eq!(r.rank(&Key::Workspace(0)), None);
    r.push(Key::Workspace(10));
    assert_eq!(r.iter().next(), Some(&Key::Workspace(10)));
    assert_eq!(r.iter().count(), RECENT_MAX);
    assert_eq!(r.rank(&Key::Workspace(24)), Some(1));
    r.push(Key::More(Kind::File));
    assert_eq!(r.iter().count(), RECENT_MAX);
    assert_eq!(r.rank(&Key::More(Kind::File)), None);
    assert_eq!(r.iter().next(), Some(&Key::Workspace(10)));
}

use crate::help_shortcuts::{Describe, binding_pairs, describe};
use crate::preferences::palette_settings;
use fuxx_term::status::Status;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// The whole binding table, as `main` binds it with persistent sessions on.
fn real_pairs() -> Vec<(String, String)> {
    let mut bindings = crate::new_bindings().to_vec();
    bindings.extend(crate::key_bindings());
    bindings.extend(crate::persistent_bindings());
    binding_pairs(&bindings)
}

fn action_name(run: Run) -> Option<String> {
    match run {
        Run::Action(make) => Some(make().name().to_string()),
        Run::NewBrowserTab => None,
    }
}

#[test]
fn every_bound_or_menu_action_is_in_the_palette_or_left_out() {
    let in_palette: Vec<String> = COMMANDS.iter().filter_map(|c| action_name(c.run)).collect();
    let decided =
        |action: &str| in_palette.iter().any(|a| a == action) || NOT_IN_PALETTE.contains(&action);
    for (action, keystroke) in real_pairs() {
        if matches!(describe(&action), Describe::Listed(..)) {
            assert!(decided(&action), "bound {action} ({keystroke})");
        }
    }
    let menu = crate::menu_action_names();
    // The walk reaches every menu, submenus included.
    for expected in [
        "fuxx::CheckForUpdates",
        "workspace::LaunchPreset9",
        "edit::Cut",
        "workspace::EqualizePanes",
        "window::Zoom",
        "help::ShowLogs",
        "fuxx::QuitAndEndSessions",
    ] {
        assert!(menu.iter().any(|m| m == expected), "{expected} not walked");
    }
    for action in &menu {
        assert!(decided(action), "menu {action}");
    }
    let mut names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), COMMANDS.len(), "COMMANDS names unique");
}

/// Batch 3, chore 1: what each tab-bar button does is a palette command too (its name
/// `BarButton::command`), so the keyboard reaches all of it.
#[test]
fn every_bar_button_action_is_a_palette_command() {
    for button in crate::tab_bar::BarButton::ALL {
        let name = button.command();
        assert!(
            COMMANDS.iter().any(|c| c.name == name),
            "{button:?}: no palette command {name}"
        );
    }
}

#[test]
fn the_palette_offers_agent_tabs_after_new_browser_tab_only_locally() {
    let pairs = real_pairs();
    for focused in [Focused::Terminal, Focused::Agent] {
        let mut rows = action_rows(focused, false, true, &[], &pairs);
        add_agent_rows(&mut rows, true);
        let at = rows
            .iter()
            .position(|r| r.name == "New Browser Tab")
            .expect("New Browser Tab");
        assert_eq!(rows[at + 1].name, "New Claude Tab");
        assert_eq!(rows[at + 1].key, Key::NewAgent("claude"));
        assert_eq!(rows[at + 1].key.kind(), Kind::Action);
    }
    let mut rows = action_rows(Focused::Terminal, false, true, &[], &pairs);
    add_agent_rows(&mut rows, false);
    assert!(!rows.iter().any(|r| matches!(r.key, Key::NewAgent(_))));
    // A focused agent tab gets no terminal's, file's or browser's actions: only its own
    // (batch 3, chore 2: Rewind Last Prompt).
    let agent = action_rows(Focused::Agent, true, true, &[], &pairs);
    let nothing = action_rows(Focused::Nothing, true, true, &[], &pairs);
    let own: Vec<&str> = names(&agent)
        .into_iter()
        .filter(|n| !names(&nothing).contains(n))
        .collect();
    assert_eq!(own, ["Rewind Last Prompt"]);
    assert_eq!(names(&agent).len(), names(&nothing).len() + 1);
    let terminal = action_rows(Focused::Terminal, true, true, &[], &pairs);
    assert!(!names(&terminal).contains(&"Rewind Last Prompt"));
}

/// Batch 3, chore 8: the oldest question an agent waits on is one command away from any
/// tab, with ⌘⇧A beside it.
#[test]
fn answer_waiting_question_is_offered_everywhere_with_its_keys() {
    let pairs = real_pairs();
    for focused in [
        Focused::Terminal,
        Focused::Agent,
        Focused::File,
        Focused::Nothing,
    ] {
        let mut rows = action_rows(focused, false, true, &[], &pairs);
        keep_answer_row(&mut rows, false);
        assert!(
            !rows.iter().any(|r| r.name == ANSWER_WAITING),
            "{focused:?}: listed only while a question waits"
        );
        let mut rows = action_rows(focused, false, true, &[], &pairs);
        keep_answer_row(&mut rows, true);
        let row = rows
            .iter()
            .find(|r| r.name == "Answer Waiting Question")
            .unwrap_or_else(|| panic!("{focused:?}: no Answer Waiting Question"));
        assert_eq!(
            row.keys.as_deref(),
            Some("\u{21e7}\u{2318}A"),
            "{focused:?}"
        );
    }
}

fn names(rows: &[ActionRow]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn the_switch_branch_command_needs_a_repo() {
    let pairs = real_pairs();
    let out = action_rows(Focused::Terminal, false, false, &[], &pairs);
    assert!(!names(&out).contains(&"Switch branch\u{2026}"));
    let inside = action_rows(Focused::Terminal, false, true, &[], &pairs);
    assert!(names(&inside).contains(&"Switch branch\u{2026}"));
    // Not with a browser or a file in front, even in a repo.
    let file = action_rows(Focused::File, false, true, &[], &pairs);
    assert!(!names(&file).contains(&"Switch branch\u{2026}"));
}

#[test]
fn actions_apply_only_where_they_work() {
    let pairs = real_pairs();
    let terminal = action_rows(Focused::Terminal, false, true, &[], &pairs);
    let t = names(&terminal);
    assert!(t.contains(&"Copy") && t.contains(&"Paste"));
    assert!(!t.contains(&"Find in File\u{2026}"));
    assert!(!t.contains(&"Reload Page"));
    assert!(!t.contains(&"Quit fuxx and End All Sessions"));
    assert!(t.contains(&"Quit fuxx") && t.contains(&"New Browser Tab"));
    let file = action_rows(Focused::File, false, true, &[], &pairs);
    let f = names(&file);
    assert!(f.contains(&"Find in File\u{2026}") && f.contains(&"Copy"));
    assert!(!f.contains(&"Paste"));
    let browser = action_rows(Focused::Browser, true, true, &[], &pairs);
    let b = names(&browser);
    assert!(b.contains(&"Reload Page"));
    assert!(b.contains(&"Quit fuxx and End All Sessions"));
    assert!(!b.contains(&"Copy"));
    let nothing = action_rows(Focused::Nothing, false, true, &[], &pairs);
    let n = names(&nothing);
    assert!(!n.contains(&"Copy") && !n.contains(&"Find in File\u{2026}"));
    assert!(n.contains(&"Split Right"));
    assert!(applies(Place::Anywhere, Focused::Nothing, false, true));
    assert!(applies(Place::TerminalOrFile, Focused::File, false, true));
    assert!(!applies(Place::Persistent, Focused::Terminal, false, true));
}

#[test]
fn fold_all_is_a_file_command() {
    let pairs = real_pairs();
    let file = action_rows(Focused::File, false, true, &[], &pairs);
    let f = names(&file);
    assert!(f.contains(&"Fold All") && f.contains(&"Unfold All"));
    assert!(f.contains(&"Show All Unchanged Lines"));
    let terminal = action_rows(Focused::Terminal, false, true, &[], &pairs);
    let t = names(&terminal);
    assert!(!t.contains(&"Fold All") && !t.contains(&"Unfold All"));
    assert!(!t.contains(&"Show All Unchanged Lines"));
}

#[test]
fn action_rows_carry_keys_and_presets() {
    let pairs = real_pairs();
    let presets = ["Claude".to_string(), "Codex".to_string()];
    let rows = action_rows(Focused::Terminal, false, true, &presets, &pairs);
    let find = |name: &str| rows.iter().find(|r| r.name == name).expect(name);
    assert_eq!(
        find("Split Down").keys.as_deref(),
        Some("\u{21e7}\u{2318}D")
    );
    assert_eq!(
        find("Scroll Up a Page").keys.as_deref(),
        Some("\u{21e7}\u{21de} / \u{2318}\u{2191}")
    );
    assert_eq!(find("Move Workspace Up").keys, None);
    assert_eq!(find("Split Right").key, Key::Action("Split Right"));
    assert!(find("Split Right").rest.contains("Panes"));
    assert!(
        find("New Workspace in Folder\u{2026}")
            .rest
            .contains("open folder")
    );
    let at = rows
        .iter()
        .position(|r| r.name == "Open Browser\u{2026}")
        .expect("Open Browser");
    let claude = &rows[at + 1];
    assert_eq!(claude.name, "Start Claude");
    assert_eq!(claude.key, Key::Preset(0));
    assert_eq!(claude.keys.as_deref(), Some("\u{2303}\u{2318}1"));
    assert_eq!(claude.group, ShortcutGroup::Workspaces);
    assert!(claude.rest.contains("agent preset"));
    assert_eq!(rows[at + 2].name, "Start Codex");
    assert_eq!(rows[at + 2].key, Key::Preset(1));
    assert_eq!(rows[at + 3].name, "New Tab");
    // Only the first nine presets have a key, so only they have a row.
    let many: Vec<String> = (0..12).map(|n| format!("p{n}")).collect();
    let rows = action_rows(Focused::Nothing, false, true, &many, &pairs);
    assert_eq!(
        rows.iter()
            .filter(|r| matches!(r.key, Key::Preset(_)))
            .count(),
        9
    );
}

fn entry(now: Instant, id: u64, label: &str, group: &str, status: Status, secs: u64) -> Entry {
    Entry {
        id,
        label: label.into(),
        group: Some(group.into()),
        status,
        since: now - Duration::from_secs(secs),
        question: None,
        color: None,
    }
}

/// The switcher scenes' eight workspaces (ids 10–17 for #1–#8). Most urgent first: claude,
/// agent, tests, build, codex, deploy, shell, logs.
fn eight() -> Vec<Entry> {
    let now = Instant::now();
    let mut all = vec![
        entry(now, 10, "claude", "api", Status::Waiting, 252),
        entry(now, 11, "codex", "api", Status::Working, 32),
        entry(now, 12, "tests", "api", Status::Done, 720),
        entry(now, 13, "shell", "api", Status::Idle, 0),
        entry(now, 14, "agent", "web", Status::Waiting, 95),
        entry(now, 15, "build", "web", Status::Done, 40),
        entry(now, 16, "deploy", "build-box", Status::Working, 180),
        entry(now, 17, "logs", "build-box", Status::Idle, 0),
    ];
    all[0].question = Some("Do you want to make this edit to auth.rs?".into());
    all
}

const URGENT: [u64; 8] = [10, 14, 12, 15, 11, 16, 13, 17];

fn yes(_: &Key) -> bool {
    true
}

/// Every action (each in its own place's rows), in table order.
fn every_action() -> Vec<ActionRow> {
    let pairs = real_pairs();
    let mut all = action_rows(Focused::Terminal, true, true, &[], &pairs);
    for row in action_rows(Focused::Browser, true, true, &[], &pairs)
        .into_iter()
        .chain(action_rows(Focused::File, true, true, &[], &pairs))
    {
        if !all.iter().any(|r| r.key == row.key) {
            all.push(row);
        }
    }
    let place = |r: &ActionRow| COMMANDS.iter().position(|c| Key::Action(c.name) == r.key);
    all.sort_by_key(place);
    all
}

struct Fixture {
    workspaces: Vec<Entry>,
    actions: Vec<ActionRow>,
    settings: Vec<PaletteSetting>,
    recent: Recent,
}

impl Fixture {
    fn new() -> Self {
        Fixture {
            workspaces: eight(),
            actions: action_rows(Focused::Terminal, false, true, &[], &real_pairs()),
            settings: palette_settings(),
            recent: Recent::default(),
        }
    }
    fn sources<'a>(&'a self, scope: Scope, query: &'a str, files: Files<'a>) -> Sources<'a> {
        Sources {
            scope,
            query,
            workspaces: &self.workspaces,
            actions: &self.actions,
            settings: &self.settings,
            files,
            recent: &self.recent,
            valid: &yes,
        }
    }
    fn compose(&self, scope: Scope, query: &str) -> Vec<Line> {
        compose(&self.sources(scope, query, Files::Note(NO_FOLDER)))
    }
}

fn item(key: Key) -> Line {
    Line::Item {
        key,
        positions: Vec::new(),
    }
}

fn keys(lines: &[Line]) -> Vec<Key> {
    lines
        .iter()
        .filter_map(|l| match l {
            Line::Item { key, .. } => Some(key.clone()),
            _ => None,
        })
        .collect()
}

fn headers(lines: &[Line]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|l| match l {
            Line::Header(h) => Some(h.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn empty_all_shows_recent_workspaces_and_actions() {
    let mut f = Fixture::new();
    f.recent.push(Key::Workspace(12));
    f.recent.push(Key::Action("Split Right"));
    let n = f.actions.len();
    let lines = f.compose(Scope::All, "");
    let mut want = vec![
        Line::Header("Recent".into()),
        item(Key::Action("Split Right")),
        item(Key::Workspace(12)),
        Line::Header("Workspaces".into()),
    ];
    want.extend([10, 14, 15, 11, 16].map(|id| item(Key::Workspace(id))));
    want.push(Line::More {
        kind: Kind::Workspace,
        count: 2,
    });
    want.push(Line::Header("Actions".into()));
    want.extend(
        [
            "New Workspace",
            "New Workspace in Folder\u{2026}",
            "New SSH Workspace\u{2026}",
            "Rename Workspace\u{2026}",
            "Move Workspace Up",
        ]
        .map(|a| item(Key::Action(a))),
    );
    want.push(Line::More {
        kind: Kind::Action,
        count: n - 6,
    });
    assert_eq!(lines, want);

    // A Recent key that no longer stands for anything is skipped, and its item is back in
    // its section.
    let gone = |k: &Key| *k != Key::Workspace(12);
    let mut s = f.sources(Scope::All, "", Files::Note(NO_FOLDER));
    s.valid = &gone;
    let lines = compose(&s);
    assert_eq!(
        &lines[..3],
        &[
            Line::Header("Recent".into()),
            item(Key::Action("Split Right")),
            Line::Header("Workspaces".into()),
        ]
    );
    assert_eq!(keys(&lines)[1..6], [10, 14, 12, 15, 11].map(Key::Workspace));
}

#[test]
fn typing_orders_sections_by_their_best_match() {
    let f = Fixture::new();
    let glow = f.compose(Scope::All, "glow");
    assert_eq!(glow[0], Line::Header("Settings".into()));
    assert!(matches!(
        &glow[1],
        Line::Item {
            key: Key::Setting("Cursor breathing glow"),
            ..
        }
    ));

    let split = f.compose(Scope::All, "split");
    assert_eq!(split[0], Line::Header("Actions".into()));
    assert_eq!(
        keys(&split)[..2],
        [Key::Action("Split Right"), Key::Action("Split Down")]
    );
    let Line::Item { positions, .. } = &split[1] else {
        panic!("an item")
    };
    assert_eq!(positions, &[0, 1, 2, 3, 4]);
    assert!(!headers(&split).contains(&"Recent"));

    let three = f.compose(Scope::All, "3");
    assert_eq!(three[0], Line::Header("Workspaces".into()));
    assert_eq!(three[1], item(Key::Workspace(12)));

    let root = Path::new("/w/fuxx-cli");
    let hits: Vec<FileHit> = (0..7)
        .map(|i| FileHit {
            rel: format!("src/main{i}.rs"),
            positions: vec![4, 5, 6, 7],
            score: 200 - i,
        })
        .collect();
    let files = Files::Ready {
        root,
        root_name: "fuxx-cli",
        hits: &hits,
        total: 7,
        capped: false,
        walked: false,
    };
    let main = compose(&f.sources(Scope::All, "main", files));
    let at = main
        .iter()
        .position(|l| *l == Line::Header("Files in fuxx-cli".into()))
        .expect("a Files section");
    let mut want: Vec<Line> = (0..5)
        .map(|i| Line::Item {
            key: Key::File(root.join(format!("src/main{i}.rs"))),
            positions: vec![4, 5, 6, 7],
        })
        .collect();
    want.push(Line::More {
        kind: Kind::File,
        count: 2,
    });
    assert_eq!(main[at + 1..at + 7], want[..]);
    // The best file outscores the rest, so Files leads.
    assert_eq!(at, 0);

    assert!(f.compose(Scope::All, "zzqqxx").is_empty());
    for files in [Files::Listing, Files::Note(SSH_NOTE), Files::Failed] {
        let lines = compose(&f.sources(Scope::All, "main", files));
        assert!(!headers(&lines).iter().any(|h| h.starts_with("Files")));
        assert!(!lines.iter().any(|l| matches!(l, Line::Note(_))));
    }
    // On All, the cap note follows the files.
    let capped = Files::Ready {
        root,
        root_name: "fuxx-cli",
        hits: &hits[..2],
        total: 2,
        capped: true,
        walked: false,
    };
    let lines = compose(&f.sources(Scope::All, "main", capped));
    assert_eq!(lines[3], Line::Note(CAPPED.into()));
}

#[test]
fn narrowed_scopes_list_everything() {
    let mut f = Fixture::new();
    let ws = f.compose(Scope::Workspaces, "");
    assert_eq!(keys(&ws), URGENT.map(Key::Workspace));
    assert!(!ws.iter().any(|l| matches!(l, Line::More { .. })));

    f.actions = every_action();
    let actions = f.compose(Scope::Actions, "");
    assert_eq!(
        headers(&actions),
        [
            "Workspaces",
            "Tabs",
            "Panes",
            "Terminal",
            "Browser pages",
            "Window & app"
        ]
    );
    // Each row under its own group's heading, every action once.
    let mut heading = "";
    for line in &actions {
        match line {
            Line::Header(h) => heading = h,
            Line::Item { key, .. } => {
                let row = f.actions.iter().find(|r| r.key == *key).expect("a row");
                assert_eq!(row.group.label(), heading, "{}", row.name);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(keys(&actions).len(), f.actions.len());

    let settings = f.compose(Scope::Settings, "");
    assert_eq!(
        headers(&settings),
        [
            "General",
            "Agents",
            "Appearance",
            "Sessions",
            "Storage",
            "Browser",
            "Sound",
            "Remote",
            "Plugins"
        ]
    );
    assert_eq!(
        keys(&settings).len(),
        41,
        "M11bk: the agents' versions and their switch; M11be: Storage's measure; M11bh: Remote's Telegram row; M11bg: the usage ping and What's sent; Festive: the snow switch; M11x: Banner sound too; M11y: two plugin controls; M11ab: Commands as cards; the agent box sweep; prompt suggestions; Open links in; Ask before closing a tab; M11av: the one Agents choice; M11aw: Agent accounts; the temp-files chore: Temp files and its days; M11az: Sessions fuxx started and its days"
    );

    let root = Path::new("/w/fuxx-cli");
    let ready = |hits, total, capped| Files::Ready {
        root,
        root_name: "fuxx-cli",
        hits,
        total,
        capped,
        walked: false,
    };
    assert_eq!(
        compose(&f.sources(Scope::Files, "", ready(&[], 0, false))),
        [Line::Note("Type to search files in fuxx-cli".into())]
    );
    let many: Vec<FileHit> = (0..250)
        .map(|i| FileHit {
            rel: format!("x{i}"),
            positions: vec![0],
            score: 40,
        })
        .collect();
    let lines = compose(&f.sources(Scope::Files, "x", ready(&many, 250, false)));
    assert_eq!(keys(&lines).len(), 200);
    assert_eq!(
        lines.last(),
        Some(&Line::Note("\u{2026} 50 more files".into()))
    );
    for scope_query in [(Scope::Files, ""), (Scope::Files, "x")] {
        let (scope, query) = scope_query;
        assert_eq!(
            compose(&f.sources(scope, query, Files::Note(SSH_NOTE))),
            [Line::Note(SSH_NOTE.into())]
        );
        assert_eq!(
            compose(&f.sources(scope, query, Files::Listing)),
            [Line::Note(LISTING.into())]
        );
        assert_eq!(
            compose(&f.sources(scope, query, Files::Failed)),
            [Line::Note(FAILED.into())]
        );
    }
    assert_eq!(
        compose(&f.sources(Scope::Files, "zzz", ready(&[], 0, true))),
        [Line::Note(CAPPED.into())]
    );
    assert!(compose(&f.sources(Scope::Files, "zzz", ready(&[], 0, false))).is_empty());
    let lines = compose(&f.sources(Scope::Files, "x", ready(&many[..3], 3, true)));
    assert_eq!(keys(&lines).len(), 3);
    assert_eq!(lines.last(), Some(&Line::Note(CAPPED.into())));

    // Nothing typed: Recent of that kind first, not repeated below; but Workspaces (⌘P) is
    // exactly the old list, with no Recent.
    f.recent.push(Key::Workspace(17));
    f.recent.push(Key::Action("Split Right"));
    let ws = f.compose(Scope::Workspaces, "");
    assert_eq!(ws[0], Line::Header("Workspaces".into()));
    assert!(!headers(&ws).contains(&"Recent"));
    assert_eq!(keys(&ws), URGENT.map(Key::Workspace));
    let actions = f.compose(Scope::Actions, "");
    assert_eq!(actions[0], Line::Header("Recent".into()));
    assert_eq!(actions[1], item(Key::Action("Split Right")));
    assert_eq!(
        keys(&actions)
            .iter()
            .filter(|k| **k == Key::Action("Split Right"))
            .count(),
        1
    );
    let file = Key::File(root.join("src/a.rs"));
    f.recent.push(file.clone());
    assert_eq!(
        compose(&f.sources(Scope::Files, "", ready(&[], 0, false))),
        [
            Line::Header("Recent".into()),
            item(file),
            Line::Note("Type to search files in fuxx-cli".into())
        ]
    );
}

#[test]
fn a_cut_short_walk_says_only_part_is_searched() {
    let f = Fixture::new();
    let root = Path::new("/w/notes");
    let hits = [FileHit {
        rel: "main.md".into(),
        positions: vec![0, 1, 2, 3],
        score: 100,
    }];
    let walked = |hits, walked| Files::Ready {
        root,
        root_name: "notes",
        hits,
        total: hits.len(),
        capped: true,
        walked,
    };
    let walk_note = Line::Note(CAPPED_WALK.into());
    // Every place the cap note shows: Files empty, a miss, after the hits, and on All.
    let empty = compose(&f.sources(Scope::Files, "", walked(&[], true)));
    assert_eq!(empty.last(), Some(&walk_note));
    let miss = compose(&f.sources(Scope::Files, "zzz", walked(&[], true)));
    assert_eq!(miss, std::slice::from_ref(&walk_note));
    let found = compose(&f.sources(Scope::Files, "main", walked(&hits, true)));
    assert_eq!(found.last(), Some(&walk_note));
    let all = compose(&f.sources(Scope::All, "main", walked(&hits, true)));
    assert!(all.contains(&walk_note), "{all:?}");
    assert!(!all.contains(&Line::Note(CAPPED.into())));
    // git's cap keeps its own words.
    let git = compose(&f.sources(Scope::Files, "zzz", walked(&[], false)));
    assert_eq!(git, [Line::Note(CAPPED.into())]);
}

#[test]
fn compose_keeps_keys_stable() {
    let mut f = Fixture::new();
    for (scope, query) in [
        (Scope::Workspaces, ""),
        (Scope::All, "a"),
        (Scope::Actions, ""),
    ] {
        let before: HashSet<Key> = keys(&f.compose(scope, query)).into_iter().collect();
        f.workspaces[7].status = Status::Waiting;
        let lines = f.compose(scope, query);
        let after: HashSet<Key> = keys(&lines).into_iter().collect();
        assert_eq!(before, after, "{scope:?} {query:?}");
        // Every selectable key appears once.
        assert_eq!(keys(&lines).len(), after.len());
        f.workspaces[7].status = Status::Idle;
    }
    // logs is now urgent, so it moved, but the same rows are there.
    f.workspaces[7].status = Status::Waiting;
    assert_eq!(
        keys(&f.compose(Scope::Workspaces, ""))[2],
        Key::Workspace(17)
    );

    let lines = vec![
        Line::Header("Recent".into()),
        item(Key::Workspace(1)),
        Line::Note("n".into()),
        Line::More {
            kind: Kind::File,
            count: 3,
        },
        item(Key::Setting("Theme")),
    ];
    assert_eq!(selectable(&lines), [1, 3, 4]);
}

#[test]
fn welcome_is_found_in_the_palette() {
    let find = |name: &str| COMMANDS.iter().find(|c| c.name == name).expect(name);
    let welcome = find("Welcome to fuxx");
    let tips = find("Show Tips Card");
    for query in ["welcome", "first run", "intro", "start agent"] {
        assert!(
            match_item(query, welcome.name, &[welcome.keywords], None).is_some(),
            "{query}"
        );
    }
    assert!(match_item("welcome tips", tips.name, &[tips.keywords], None).is_some());
    for c in [welcome, tips] {
        assert_eq!(c.group, ShortcutGroup::WindowAndApp, "{}", c.name);
        assert_eq!(c.place, Place::Anywhere, "{}", c.name);
    }
    assert!(COMMANDS.iter().all(|c| c.name != "Show Welcome Tips"));
}

const BLOCK_COMMANDS: [&str; 6] = [
    "Previous Command",
    "Next Command",
    "Copy Command Output",
    "Copy Command",
    "Copy Command and Output",
    "Rerun Command",
];

#[test]
fn block_commands_are_found() {
    let f = Fixture::new();
    let found = |query: &str| keys(&f.compose(Scope::Actions, query));
    for query in ["command", "block"] {
        let got = found(query);
        for name in BLOCK_COMMANDS {
            assert!(
                got.contains(&Key::Action(name)),
                "{query:?} finds {name}: {got:?}"
            );
        }
    }
    assert!(found("run again").contains(&Key::Action("Rerun Command")));
    assert!(found("jump").contains(&Key::Action("Previous Command")));
    for name in BLOCK_COMMANDS {
        let c = COMMANDS.iter().find(|c| c.name == name).expect(name);
        assert_eq!(c.place, Place::Terminal, "{name}");
        assert_eq!(c.group, ShortcutGroup::Terminal, "{name}");
    }
    // The three with keys show them.
    let row = |name: &str| {
        f.actions
            .iter()
            .find(|r| r.name == name)
            .expect(name)
            .keys
            .clone()
    };
    assert_eq!(
        row("Previous Command").as_deref(),
        Some("\u{21e7}\u{2318}\u{2191}")
    );
    assert_eq!(
        row("Next Command").as_deref(),
        Some("\u{21e7}\u{2318}\u{2193}")
    );
    assert_eq!(
        row("Copy Command Output").as_deref(),
        Some("\u{21e7}\u{2318}C")
    );
    for name in ["Copy Command", "Copy Command and Output", "Rerun Command"] {
        assert_eq!(row(name), None, "{name} has no key");
    }
    // Not where there is no terminal.
    let file = action_rows(Focused::File, false, true, &[], &real_pairs());
    assert!(!names(&file).contains(&"Rerun Command"));
}

#[test]
fn loose_and_number_matches() {
    let f = Fixture::new();
    let auth = f.compose(Scope::All, "auth.rs");
    assert_eq!(auth[0], Line::Header("Workspaces".into()));
    assert_eq!(auth[1], item(Key::Workspace(10)));
    // Keys typed as words find their action. (On All, the command-block rows, whose names
    // fuzzy-match "cmd d", fill the section first: Split Right is under its "… more".)
    let cmd = f.compose(Scope::Actions, "cmd d");
    assert!(cmd.contains(&item(Key::Action("Split Right"))));
    // On All it is still found, under the actions' "… more" (which opens that list).
    let all = f.compose(Scope::All, "cmd d");
    let shown = keys(&all);
    assert!(!shown.contains(&Key::Action("Split Right")), "{shown:?}");
    let matched = keys(&cmd).len();
    assert!(
        all.contains(&Line::More {
            kind: Kind::Action,
            count: matched - SECTION_CAP
        }),
        "{all:?}"
    );
    let four = f.compose(Scope::All, "#4");
    assert_eq!(keys(&four)[0], Key::Workspace(13));
    // A group finds its workspaces, most urgent first.
    let web = f.compose(Scope::Workspaces, "web");
    assert_eq!(keys(&web), [Key::Workspace(14), Key::Workspace(15)]);
    assert_eq!(more_label(Kind::File, 1), "\u{2026} 1 more file");
    assert_eq!(more_label(Kind::Workspace, 3), "\u{2026} 3 more workspaces");
    assert_eq!(more_label(Kind::Setting, 2), "\u{2026} 2 more settings");
    assert_eq!(more_label(Kind::Action, 1), "\u{2026} 1 more action");
}
