//! The agent box with long typing (your report, 2026-12-07: "the chat box pushed to bottom"): lines you broke
//! yourself and a long run with no spaces, in a tab with a chat. The box stays inside the window, its Send button
//! with it.

use super::agent::{decode, feed};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::window_settings::WindowSettings;
use fuxx_agent::providers::Event;

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "agent-box-tall",
    run: agent_box_tall,
    themes: Themes::Both,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/agent_box/mod.rs",
        "crates/fuxx/src/composer.rs",
        "crates/fuxx/src/agent_tab/mod.rs",
    ],
}];

/// The text: three lines of your own, then a run with no spaces that wraps by the letter.
fn typing() -> String {
    let run = "dfgsdfgjdshfghdsgfhdsgfhjgsdhfgshdgfhsdgfjhsdgfhjsdgfhjdsg".repeat(4);
    format!(
        "start over from the beginning, remove the branch and the pull request from the sample repo\n\
         do it one at a time: after one task is done the prototype shows up, then start the next\n\
         pick three or four tasks that touch the same baseline\n{run}"
    )
}

fn agent_box_tall() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let n = "agent-box-tall";
    let (w, h) = (1500.0_f32, 900.0_f32);
    for &(slug, theme_name) in super::shot_themes() {
        let theme = super::shot_theme(theme_name);
        let slot: Rc<RefCell<Option<gpui::Entity<crate::workspace::Workspace>>>> = Rc::default();
        let build = super::agent::agent_workspace(theme, slot.clone(), |ws, window, cx| {
            // Your window (2026-12-07): the status bar off.
            cx.global_mut::<WindowSettings>().status_bar = false;
            let my_app = std::path::Path::new("/Users/me/code/my-app");
            ws.open_unnamed_shot_session(Some(my_app), super::SHELL_TEXT, window, cx);
            // One wide pane, as in your window: the agent tab beside the shell in its bar.
            let pane = ws.model.focused_pane().expect("a pane");
            ws.new_agent_tab(pane, "claude", window, cx);
        });
        let path = super::shoot_with(
            n,
            slug,
            &theme,
            gpui::size(gpui::px(w), gpui::px(h)),
            build,
            move |cx, window| {
                let ws = slot.borrow_mut().take().expect("the workspace");
                super::settle_frames(cx, window);
                let (_, view) = cx
                    .read(|cx| ws.read(cx).focused_agent_tab())
                    .expect("the agent tab");
                let events: Vec<Event> = decode(include_str!(
                    "../../../fuxx-agent/src/providers/fixtures/claude-text.jsonl"
                ));
                feed(cx, &view, |t, cx| {
                    t.send("Say hello in one word".into(), cx)
                });
                feed(cx, &view, |t, cx| t.shot_feed(events, cx));
                let composer = cx.read(|cx| view.read(cx).shot_composer());
                cx.update(|cx| composer.update(cx, |c, cx| c.set_text(typing(), cx)));
                super::settle_frames(cx, window);
                let _ = frame_fresh(cx, window);
                let (area, outer) = cx.read(|cx| {
                    (
                        ws.read(cx).pane_area_rect(),
                        view.read(cx).shot_part("outer"),
                    )
                });
                let (area, outer) = (
                    area.expect("the pane area"),
                    outer.expect("the box is drawn"),
                );
                println!("ui-shots: {n}-{slug}: pane {area:?} box {outer:?}");
                // The box and its bottom margin fit in the pane: it's laid out at the height of
                // the rows it draws (your report: it was one row short, its Send cut off).
                let room = area.y + area.h - crate::agent_box::AREA_BOTTOM;
                assert!(
                    f32::from(outer.bottom()) <= room + 0.5,
                    "{n}-{slug}: the box's bottom {:?} is past the pane's room {room}",
                    outer.bottom()
                );
            },
        );
        println!("ui-shots: {}", path.display());
    }
}
