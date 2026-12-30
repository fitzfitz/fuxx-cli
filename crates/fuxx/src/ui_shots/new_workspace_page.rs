//! The scenes of a workspace opened on the New Tab page (chore 2026-12-30): ⌘N, a folder's and a host's group +, ⇧⌘T.

use std::path::PathBuf;
use std::rc::Rc;

use fuxx_term::ssh_target::SshTarget;
use fuxx_workspace::model::WorkspaceId;
use fuxx_workspace::model::groups::GroupKey;
use gpui::{AnyWindowHandle, Context, Entity, VisualTestAppContext, Window, px, size};

use super::harness::press_keys;
use super::new_tab_page::{MY_APP, from_claude, look, page_shown};
use super::{
    Kind, Scene, Slot, Themes, render_with, settle_frames, shoot_with, shot_theme, shot_themes,
    slotted,
};
use crate::agent_tab::tab_item::AgentData;
use crate::new_tab::{Choice, Lit, NewKind, NewTabPlan};
use crate::restore::{Launch, SavedSession};
use crate::sidebar::SidebarRow;
use crate::workspace::{At, Workspace};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/new_tab/",
    "crates/fuxx/src/workspace.rs",
    "crates/fuxx/src/terminal_host/ssh.rs",
    "crates/fuxx/src/sidebar.rs",
];

const OTHER: &str = "/Users/me/code/other";

const fn state(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "new-workspace-page",
        run: new_workspace_page,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    state("new-workspace-page-keys", new_workspace_page_keys),
    state("new-workspace-page-host", new_workspace_page_host),
    state("new-workspace-page-ssh", new_workspace_page_ssh),
    state("new-workspace-page-late", new_workspace_page_late),
];

fn focused(cx: &mut VisualTestAppContext, ws: &Entity<Workspace>) -> WorkspaceId {
    cx.read(|cx| ws.read(cx).model.focused_workspace())
        .expect("a workspace")
}

fn count(cx: &mut VisualTestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.read(|cx| ws.read(cx).model.workspaces().len())
}

/// The agent tab in front, and its folder.
fn agent_folder(cx: &mut VisualTestAppContext, ws: &Entity<Workspace>) -> Option<PathBuf> {
    cx.read(|cx| {
        let model = &ws.read(cx).model;
        let data = model.data_of::<AgentData>(model.focused_tab()?)?;
        Some(data.cwd.clone())
    })
}

/// The + of `key`'s group in the sidebar.
fn group_plus(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    key: GroupKey,
) {
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.add_to_group(&key, window, cx))
    })
    .expect("the window");
    settle_frames(cx, window);
}

/// ⌘N from a claude tab: a second workspace, in front, named "New Tab", the page in it with claude chosen.
fn new_workspace_page() {
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::default();
        let build = from_claude(theme, slot.clone());
        let dims = size(px(1100.0), px(760.0));
        let name = "new-workspace-page";
        let path = shoot_with(name, slug, &theme, dims, build, move |cx, window| {
            let ws = slotted(&slot);
            settle_frames(cx, window);
            let from = focused(cx, &ws);
            press_keys(cx, window, "cmd-n");
            settle_frames(cx, window);
            assert_eq!(count(cx, &ws), 2, "{slug}: one more workspace");
            let page = page_shown(cx, &ws).expect("⌘N shows the page");
            let model = look(cx, &page).0;
            assert!(matches!(model.lit, Some(Lit::Agent(_))), "{slug}: claude");
            let new = focused(cx, &ws);
            assert_ne!(new, from, "{slug}: in front");
            cx.read(|cx| {
                let ws = ws.read(cx);
                assert_eq!(ws.workspace_label(new).as_ref(), "New Tab", "{slug}");
                assert_eq!(ws.workspace_group(new), ws.workspace_group(from), "{slug}");
                let rows = ws.rows(std::time::Instant::now());
                let who = rows.iter().find_map(|row| match row {
                    SidebarRow::Workspace(row) if row.workspace == new => Some(row.who.label()),
                    _ => None,
                });
                assert_eq!(who.as_deref(), Some("Nothing open yet"), "{slug}: no shell");
            });
        });
        println!("ui-shots: {}", path.display());
    }
}

/// ⌘N then Escape is as before; ⌘N twice makes a claude workspace; a folder's + starts claude in that folder; ⇧⌘T is the
/// page with Terminal chosen, in the workspace's folder.
fn new_workspace_page_keys() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    let dims = size(px(1100.0), px(760.0));
    render_with(&theme, dims, build, move |cx, window| {
        let ws = slotted(&slot);
        settle_frames(cx, window);
        let from = focused(cx, &ws);
        press_keys(cx, window, "cmd-n escape");
        settle_frames(cx, window);
        assert_eq!((count(cx, &ws), focused(cx, &ws)), (1, from), "Escape");
        assert_eq!(agent_folder(cx, &ws), Some(MY_APP.into()), "the claude tab");

        press_keys(cx, window, "cmd-n cmd-n");
        settle_frames(cx, window);
        assert_eq!(count(cx, &ws), 2, "⌘N twice: one workspace, not two");
        assert_ne!(focused(cx, &ws), from);
        assert_eq!(agent_folder(cx, &ws), Some(MY_APP.into()));
        assert!(page_shown(cx, &ws).is_none(), "claude took its place");

        group_plus(cx, window, &ws, GroupKey::Folder(OTHER.into()));
        assert_eq!(count(cx, &ws), 3);
        let there = focused(cx, &ws);
        let group = cx.read(|cx| ws.read(cx).workspace_group(there));
        assert_eq!(
            group,
            Some(GroupKey::Folder(OTHER.into())),
            "from the start"
        );
        press_keys(cx, window, "enter");
        settle_frames(cx, window);
        assert_eq!(agent_folder(cx, &ws), Some(OTHER.into()), "claude is there");
        assert_eq!(focused(cx, &ws), there, "in the same workspace");

        press_keys(cx, window, "cmd-shift-t");
        settle_frames(cx, window);
        let page = page_shown(cx, &ws).expect("⇧⌘T shows the page");
        assert_eq!(look(cx, &page).0.lit, Some(Lit::Icon(NewKind::Terminal)));
        let origin = cx.read(|cx| ws.read(cx).focused_page_origin().cloned());
        let origin = origin.expect("the page's");
        assert_eq!((origin.project, origin.folder), (Some(OTHER.into()), None));
        assert_eq!(count(cx, &ws), 3, "a tab, not a workspace");
        // ⌘N from a page that is one tab of several is a new workspace.
        press_keys(cx, window, "cmd-n");
        settle_frames(cx, window);
        assert_eq!(count(cx, &ws), 4);
    });
    println!("ui-shots: new-workspace-page-keys ok");
}

/// A host's +: Terminal, Browser and File there, no agents; with only a browser tab in it the workspace is still on the
/// host, so its next terminal is too.
fn new_workspace_page_host() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    let dims = size(px(1100.0), px(760.0));
    render_with(&theme, dims, build, move |cx, window| {
        let ws = slotted(&slot);
        settle_frames(cx, window);
        group_plus(cx, window, &ws, GroupKey::Host("devbox".into()));
        let page = page_shown(cx, &ws).expect("the page");
        let model = look(cx, &page).0;
        assert!(model.agents.is_empty(), "agents run on this Mac");
        assert_eq!(model.lit, Some(Lit::Icon(NewKind::Terminal)));
        let there = focused(cx, &ws);
        let on_host = |cx: &mut VisualTestAppContext, when: &str| {
            cx.read(|cx| {
                let ws = ws.read(cx);
                let host = Some(GroupKey::Host("devbox".into()));
                assert_eq!(ws.workspace_group(there), host, "{when}");
                assert!(ws.workspace_is_ssh(there), "{when}");
                let target = ws.active_ssh().map(|t| t.host);
                assert_eq!(target.as_deref(), Some("devbox"), "{when}");
                let origin = ws.origin_here();
                assert!(!origin.local, "{when}");
                assert_eq!(origin.ssh.map(|t| t.host).as_deref(), Some("devbox"));
            })
        };
        on_host(cx, "the page");
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let pane = ws.model.focused_pane().expect("a pane");
                let tab = ws.model.focused_tab();
                ws.run_new_tab_choice(pane, Choice::New(NewKind::Browser), tab, window, cx)
            })
        })
        .expect("the window");
        settle_frames(cx, window);
        assert!(page_shown(cx, &ws).is_none(), "the browser took its place");
        assert_eq!(focused(cx, &ws), there);
        on_host(cx, "a browser tab alone");
        let plan = cx.read(|cx| ws.read(cx).origin_here().plan);
        assert_eq!(plan, NewTabPlan::Browser);
    });
    println!("ui-shots: new-workspace-page-host ok");
}

/// Run `act` on the workspace, and draw.
fn on<T>(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> T,
) -> T {
    let told = cx
        .update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| act(ws, window, cx))
        })
        .expect("the window");
    settle_frames(cx, window);
    told
}

/// A host reached with tmux: a workspace whose terminal stays on it, a browser tab beside that in front, starts the next
/// workspace there too; so does one whose terminal is gone, and one that never had any.
fn new_workspace_page_ssh() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    render_with(
        &theme,
        size(px(1100.0), px(760.0)),
        build,
        move |cx, window| {
            let ws = slotted(&slot);
            settle_frames(cx, window);
            let devbox = SshTarget {
                host: "devbox".into(),
                tmux: true,
                tmux_name: None,
            };
            let there = |cx: &mut VisualTestAppContext, when: &str| {
                let origin = cx.read(|cx| ws.read(cx).origin_here());
                let host = origin.ssh.map(|t| (t.host, t.tmux));
                assert_eq!(host, Some(("devbox".into(), true)), "{when}");
                assert_eq!((origin.local, origin.project), (false, None), "{when}");
            };
            let target = devbox.clone();
            on(cx, window, &ws, |ws, window, cx| {
                let origin = ws.origin_here().on_host(target);
                ws.open_workspace_page(origin, window, cx);
            });
            there(cx, "its page");
            on(cx, window, &ws, |ws, window, cx| {
                let pane = ws.model.focused_pane().expect("a pane");
                let page = ws.model.focused_tab();
                ws.run_new_tab_choice(pane, Choice::New(NewKind::Browser), page, window, cx)
            });
            there(cx, "a browser alone: how it was reached is kept");

            let launch = Launch {
                saved: SavedSession {
                    ssh: Some(devbox),
                    ..Default::default()
                },
                run_preset: false,
            };
            let id = on(cx, window, &ws, |ws, window, cx| {
                let cat = Some(vec!["/bin/cat".to_string()]);
                ws.open_now(launch, At::New, cat, None, window, cx);
                let id = ws.sessions.active().expect("its terminal").id;
                let pane = ws.model.focused_pane().expect("a pane");
                ws.new_browser_tab_at(pane, None, window, cx);
                id
            });
            assert!(cx.read(|cx| ws.read(cx).sessions.active().is_none()));
            there(cx, "a browser beside its terminal");
            press_keys(cx, window, "cmd-n");
            settle_frames(cx, window);
            there(cx, "⌘N from it");
            press_keys(cx, window, "escape");
            settle_frames(cx, window);
            on(cx, window, &ws, |ws, window, cx| {
                let index = ws.index_of(id).expect("the terminal");
                ws.close_at(index, window, cx)
            });
            there(cx, "its terminal gone");
        },
    );
    println!("ui-shots: new-workspace-page-ssh ok");
}

/// Around the page: a file is looked for in the folder it is for; none opens while the saved sessions reopen; and a
/// terminal that opens once you closed the page's workspace ends, you stay where you were.
fn new_workspace_page_late() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    render_with(
        &theme,
        size(px(1100.0), px(760.0)),
        build,
        move |cx, window| {
            let ws = slotted(&slot);
            settle_frames(cx, window);
            let from = cx.read(|cx| ws.read(cx).model.focused_tab());
            group_plus(cx, window, &ws, GroupKey::Folder(OTHER.into()));
            let folder = cx.read(|cx| ws.read(cx).palette_folder(cx));
            assert_eq!(folder, Some((OTHER.into(), false)), "File looks there");
            press_keys(cx, window, "escape");
            settle_frames(cx, window);
            group_plus(cx, window, &ws, GroupKey::Host("devbox".into()));
            let far = cx.read(|cx| ws.read(cx).palette_folder(cx));
            assert_eq!(far.map(|(_, ssh)| ssh), Some(true), "not this Mac's files");
            press_keys(cx, window, "escape");
            settle_frames(cx, window);
            assert_eq!(count(cx, &ws), 1);

            on(cx, window, &ws, |ws, _, _| ws.restoring = true);
            press_keys(cx, window, "cmd-n");
            settle_frames(cx, window);
            assert_eq!(count(cx, &ws), 1, "still reopening");
            on(cx, window, &ws, |ws, _, _| ws.restoring = false);

            press_keys(cx, window, "cmd-n");
            settle_frames(cx, window);
            let sessions = cx.read(|cx| ws.read(cx).sessions.items().len());
            on(cx, window, &ws, |ws, window, cx| {
                let page = ws.model.focused_tab().expect("the page");
                let to = ws.page_picked(page);
                ws.close_tab(page, window, cx);
                assert_eq!(ws.model.workspaces().len(), 1, "you closed it");
                // The background service answers now: its pane gone, the terminal has a workspace of its own.
                let id = ws.open_unnamed_shot_session(None, "", window, cx);
                assert_eq!(ws.model.workspaces().len(), 2);
                ws.land_pick(to, Some(id), window, cx);
            });
            cx.read(|cx| {
                let ws = ws.read(cx);
                assert_eq!(ws.model.workspaces().len(), 1, "it ended");
                assert_eq!(ws.sessions.items().len(), sessions);
                assert_eq!(ws.model.focused_tab(), from, "where you were");
            });
        },
    );
    println!("ui-shots: new-workspace-page-late ok");
}
