//! The left sidebar with tabs in worktrees (M11bm).

use super::*;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[Scene {
    name: "sidebar-worktrees",
    run: scenes,
    themes: Themes::Both,
    serial: false,
    kind: Kind::Visual,
    sources: &[
        "crates/fuxx/src/sidebar.rs",
        "crates/fuxx/src/workspace_homes.rs",
        "crates/fuxx/src/workspace_git.rs",
        "crates/fuxx-workspace/src/model/groups.rs",
    ],
}];

const FIX: &str = "/Users/me/wt/fix-login-flash";
const CHART: &str = "/Users/me/wt/usage-chart";

/// A worktree's tabs in their project's group (M11bm), each with its branch under its name; one that waits says its
/// question. A workspace with only an agent tab too.
///
/// Panics unless they are in api's group, still start new tabs in their worktree, and dropped out of the group and back
/// have nothing recorded.
fn scenes() {
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use crate::agent_tab::tab_item::AgentData;
    use crate::sidebar::{SidebarRow, place_lines};
    use fuxx_workspace::model::Placed;
    use fuxx_workspace::model::groups::GroupKey;

    const SESSIONS: [ShotSession; 4] = [
        shot("api", API, Status::Working, 32, AGENT_TEXT),
        shot("web", WEB, Status::Idle, 0, SHELL_TEXT),
        shot("fix the login", FIX, Status::Idle, 0, SHELL_TEXT),
        shot("claude", CHART, Status::Waiting, 60, CLAUDE_PROMPT),
    ];
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_sidebar_shot(theme, cx);
            cx.new(|cx| {
                let mut ws = sidebar_workspace(&SESSIONS, None, 0, &[], window, cx);
                ws.sidebar.hint_dismissed = true;
                let agent = AgentData {
                    title: Some("Usage per day".into()),
                    ..AgentData::new("claude", PathBuf::from(CHART))
                };
                let end = ws.model.workspaces().len();
                let lone = ws.model.new_workspace(end, agent.boxed()).expect("opened");
                let lone = lone.workspace;
                ws.model.set_home(lone, Some(Placed::Folder(CHART.into())));
                ws.worktree_for_shots(FIX, API, "fix-login-flash");
                ws.worktree_for_shots(CHART, API, "usage-chart");

                let api = GroupKey::Folder(API.into());
                let web = GroupKey::Folder(WEB.into());
                let groups: Vec<_> = ws.sidebar_groups().into_iter().flatten().collect();
                let want = [&api, &api, &api, &api, &web].map(Clone::clone);
                assert_eq!(groups, want, "sidebar-worktrees: groups");
                let fix = ws
                    .sessions
                    .position(|s| s.project.as_deref() == Some(Path::new(FIX)));
                let fix = ws.workspace_of(fix.expect("fix")).expect("its workspace");
                for (at, folder) in [(fix, FIX), (lone, CHART)] {
                    assert_eq!(ws.workspace_project(at), Some(folder.into()), "new tabs");
                }
                // Closing a tab keeps a workspace from before its folder was remembered in its worktree.
                ws.model.set_home(fix, None);
                ws.learn_home(fix);
                let home = ws.model.workspace(fix).and_then(|w| w.home.clone());
                assert_eq!(home, Some(Placed::Folder(FIX.into())), "what it remembers");
                let placed =
                    |ws: &Workspace| ws.model.workspace(fix).and_then(|w| w.placed.clone());
                ws.sidebar.drop_at = Some((0, None, 0));
                ws.drop_workspace(fix, cx);
                assert_eq!(placed(&ws), Some(Placed::Ungrouped), "dragged out");
                ws.sidebar.drop_at = Some((1, Some(api.clone()), 1));
                ws.drop_workspace(fix, cx);
                assert_eq!(
                    (placed(&ws), ws.workspace_group(fix)),
                    (None, Some(api)),
                    "back"
                );

                let rows = ws.rows_in_view(Instant::now());
                let said = |at| {
                    let row = rows.iter().find_map(|r| match r {
                        SidebarRow::Workspace(w) if w.workspace == at => place_lines(w).pop(),
                        _ => None,
                    });
                    row.expect("its row")
                };
                assert_eq!(said(fix), "fix-login-flash");
                assert_eq!(said(lone), "usage-chart");
                ws
            })
            .into()
        };
        let dims = size(px(600.0), px(580.0));
        let path = shoot("sidebar-worktrees", slug, &theme, dims, build);
        println!("ui-shots: {}", path.display());
    }
}
