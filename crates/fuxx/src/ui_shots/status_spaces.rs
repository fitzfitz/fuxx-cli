//! A made-up Mac for the status bar's popovers (M11bo): three workspaces with a colour, one grey, two quiet, and the window
//! the Resources, Network and Ports scenes open their popover in. Must not: have scenes of its own.

use super::*;
use crate::agent_tab::tab_item::AgentData;
use fuxx_term::resources::{Breakdown, Cost, Owner, OwnerCost, Program};
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_workspace::model::{TabId, WorkspaceId};
use std::collections::HashMap;

const MB: u64 = 1024 * 1024;

/// A program in a tab: its name, how many run, its CPU (% of one core) and its MB.
type Runs = &'static [(&'static str, usize, f32, u64)];

/// A tab: its agent's title (a terminal without one), and its programs.
type Tab = (Option<&'static str>, Runs);

/// The made-up Mac's workspaces.
const SPACES: [(&str, &[Tab]); 6] = [
    (
        "my-app",
        &[
            (None, &[("next start", 1, 1.8, 1119), ("zsh", 1, 0.0, 8)]),
            (
                Some("Add the export screen"),
                &[
                    ("next dev", 1, 169.5, 1946),
                    ("tsc --watch", 1, 112.3, 1126),
                    ("vitest", 4, 98.6, 820),
                    ("claude", 1, 6.1, 312),
                    ("MCP servers", 5, 0.4, 199),
                ],
            ),
        ],
    ),
    (
        "fuxx-cli",
        &[
            (None, &[("zsh", 1, 0.0, 4)]),
            (
                Some("New worktree from the tab"),
                &[
                    ("rustc", 3, 289.4, 3482),
                    ("cargo test", 1, 22.8, 540),
                    ("claude", 1, 8.3, 402),
                    ("MCP servers", 5, 0.0, 78),
                ],
            ),
            (Some("Make the app greener"), &[]),
        ],
    ),
    (
        "website",
        &[(
            Some("Refactor the home page"),
            &[
                ("MCP servers", 11, 0.0, 886),
                ("Google Chrome", 9, 0.1, 790),
                ("claude", 2, 0.1, 270),
            ],
        )],
    ),
    (
        "web-game",
        &[(Some("Build the level editor"), &[("claude", 1, 0.2, 240)])],
    ),
    ("docs", &[(None, &[("zsh", 1, 0.0, 6)])]),
    ("notes", &[(None, &[("zsh", 1, 0.0, 5)])]),
];

/// The made-up workspaces and their tabs, in `SPACES`' order.
pub(super) struct Shown {
    pub spaces: Vec<WorkspaceId>,
    pub tabs: Vec<Vec<TabId>>,
}

/// `SPACES` in a window's workspace, their programs read (`busy` times as busy), the popover closed.
pub(super) fn spaces_workspace(
    busy: f32,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> (Workspace, Shown) {
    // The websites' and the game's one tab is an agent's.
    const TERMINALS: [ShotSession; 4] = [
        shot("zsh", API, Status::Idle, 0, SHELL_TEXT),
        shot("zsh", WEB, Status::Idle, 0, SHELL_TEXT),
        shot("zsh", API, Status::Idle, 0, SHELL_TEXT),
        shot("zsh", WEB, Status::Idle, 0, SHELL_TEXT),
    ];
    let mut ws = sidebar_workspace(&TERMINALS, None, 0, &[], window, cx);
    ws.sidebar.hint_dismissed = true;
    let agent = |title: &str| AgentData {
        title: Some(title.into()),
        ..AgentData::new("claude", PathBuf::from(API))
    };
    let mut terminals = (ws.sessions.items().iter().map(|s| s.id))
        .collect::<Vec<_>>()
        .into_iter();
    let mut shown = Shown {
        spaces: Vec::new(),
        tabs: Vec::new(),
    };
    let mut programs = HashMap::new();
    for (name, tabs) in SPACES {
        let first = match tabs[0].0 {
            Some(title) => {
                let end = ws.model.workspaces().len();
                let made = ws.model.new_workspace(end, agent(title).boxed());
                made.expect("a workspace").tab
            }
            None => {
                let id = terminals.next().expect("a terminal");
                ws.model.terminal_tab(id).expect("its tab")
            }
        };
        let (space, pane) = ws.model.locate(first).expect("its place");
        let mut ids = vec![first];
        for (title, _) in &tabs[1..] {
            let data = agent(title.expect("an agent's")).boxed();
            ids.push(ws.model.add_tab(pane, data).expect("a tab").tab);
        }
        ws.model.set_name(space, Some(name.into()));
        for (id, (_, runs)) in ids.iter().zip(tabs) {
            programs.insert(Owner::Tab(*id), made_up(runs, busy));
        }
        shown.spaces.push(space);
        shown.tabs.push(ids);
    }
    let own: Runs = &[("App", 1, 12.6, 391), ("Background service", 1, 1.4, 37)];
    programs.insert(Owner::Fuxx, made_up(own, busy));
    ws.resources.sleepy.insert(shown.tabs[2][0]);
    let b = breakdown_of(&programs);
    ws.resources.set_for_shots(b, programs);
    (ws, shown)
}

fn made_up(runs: Runs, busy: f32) -> Vec<Program> {
    let program = |(name, count, cpu, mb): &(&str, usize, f32, u64)| Program {
        name: (*name).into(),
        count: *count,
        cost: Cost {
            footprint: mb * MB,
            cpu: cpu * busy,
        },
        processes: (0..*count as u32)
            .map(|i| (4100 + i, (*name).into()))
            .collect(),
        ended: false,
    };
    runs.iter().map(program).collect()
}

fn breakdown_of(programs: &HashMap<Owner<TabId>, Vec<Program>>) -> Breakdown<TabId> {
    let sum = |all: &mut dyn Iterator<Item = &Program>| {
        all.fold(Cost::default(), |sum, p| Cost {
            footprint: sum.footprint + p.cost.footprint,
            cpu: sum.cpu + p.cost.cpu,
        })
    };
    let owners = (programs.iter())
        .map(|(owner, all)| OwnerCost {
            owner: *owner,
            cost: sum(&mut all.iter()),
            rows: Vec::new(),
        })
        .collect();
    let total = sum(&mut programs.values().flatten());
    let mut mac = shot_mac();
    mac.cpu = total.cpu + 96.0;
    mac.memory_used = total.footprint + 5530 * MB;
    Breakdown {
        total,
        owners,
        mac: Some(mac),
    }
}

/// The scenes' Mac: 10 cores, 8 of them busy, and 17 of 24 GB in use.
pub(super) fn shot_mac() -> fuxx_term::resources::MacUse {
    fuxx_term::resources::MacUse {
        cores: 10,
        cpu: 800.0,
        memory_used: 17 * 1024 * MB,
        memory_total: 24 * 1024 * MB,
    }
}

/// As tall as a scene may be: the popover gets 540 of it, and scrolls when its rows need more.
const TALL: f32 = 900.0;

/// The popover `open` opens over the made-up Mac (`busy` times as busy) once `set` has had it, in both themes; `act`: what is done
/// before the picture.
pub(super) fn popover_scene(
    scene: &str,
    busy: f32,
    open: fn(&mut Workspace, &mut Window, &mut Context<Workspace>),
    set: impl Fn(&mut Workspace, &Shown) + Copy + 'static,
    act: impl Fn(&mut VisualTestAppContext, AnyWindowHandle, &gpui::Entity<Workspace>) + Copy + 'static,
) {
    use std::cell::RefCell;
    use std::rc::Rc;

    let dims = size(px(760.0), px(TALL));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let keep = slot.clone();
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_sidebar_shot(theme, cx);
            let ws = cx.new(|cx| {
                let (mut ws, shown) = spaces_workspace(busy, window, cx);
                open(&mut ws, window, cx);
                set(&mut ws, &shown);
                ws
            });
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let _ = frame_fresh(cx, window);
            act(cx, window, &ws);
            slot.borrow_mut().take();
        };
        let path = shoot_with(scene, slug, &theme, dims, build, act);
        println!("ui-shots: {}", path.display());
    }
}
