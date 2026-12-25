//! Festive snow's scenes (a chore after M11ba, note 100): in season, snow behind a Claude tab's chat with the drift
//! along the pane's bottom; and Festive turned off while it shows, the snow gone and the tab's page back.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{BorrowAppContext, Entity, px, size};

use super::agent::agent_workspace;
use super::agent_box::turn_done;
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, shoot_with, shot_theme, shot_themes};
use fuxx_agent::providers::Event;
use fuxx_ui::components::festive::ShotsDate;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx-ui/src/components/festive/mod.rs",
    "crates/fuxx-ui/src/components/festive/snow.rs",
    "crates/fuxx-ui/src/components/festive/snow_view.rs",
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/workspace.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-festive-snow",
        run: agent_festive_snow,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "agent-festive-off",
        run: agent_festive_off,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
];

/// Christmas Eve: a Claude tab beside a terminal, one exchange, the snow 30 seconds in.
fn shoot(
    n: &str,
    slug: &str,
    theme_name: &str,
    after: impl Fn(
        &mut gpui::VisualTestAppContext,
        Entity<crate::agent_tab::AgentTab>,
        gpui::AnyWindowHandle,
    ) + 'static,
) {
    let theme = shot_theme(theme_name);
    let slot: Rc<RefCell<Option<Entity<crate::workspace::Workspace>>>> = Rc::default();
    let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
        cx.set_global(ShotsDate((12, 24)));
        let web = std::path::Path::new("/Users/me/code/web");
        ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
        let web = ws.sessions.position(|s| s.label() == "web").expect("web");
        let id = ws.sessions.items()[web].id;
        ws.agent_beside(id, "claude", window, cx);
    });
    let n = n.to_string();
    shoot_with(
        &n.clone(),
        slug,
        &theme,
        size(px(960.0), px(600.0)),
        build,
        move |cx, window| {
            let ws = slot.borrow_mut().take().expect("the workspace");
            settle_frames(cx, window);
            let view = cx.read(|cx| {
                let ws = ws.read(cx);
                let (_, slot) = ws.agents.iter().next().expect("web's Claude tab");
                slot.view.clone()
            });
            cx.update(|cx| {
                view.update(cx, |t, cx| {
                    t.send("Make the snow fall behind the chat".into(), cx);
                    t.shot_feed(
                        vec![
                            Event::MessageDone {
                                message: "m-1".into(),
                                text: "Done: it falls behind the messages and piles up along the bottom."
                                    .into(),
                                parent: None,
                            },
                            turn_done(),
                        ],
                        cx,
                    );
                    t.snow().update(cx, |s, _| s.shot_at(30.0));
                })
            });
            settle_frames(cx, window);
            after(cx, view, window);
        },
    );
}

fn agent_festive_snow() {
    for &(slug, theme_name) in shot_themes() {
        shoot("agent-festive-snow", slug, theme_name, |cx, view, _| {
            cx.read(|cx| {
                assert!(
                    fuxx_ui::components::festive::showing(cx),
                    "in season, Festive on"
                );
                assert!(
                    view.read(cx).snow().read(cx).shot_take_drawn(),
                    "the snow was drawn"
                );
            });
        });
    }
}

fn agent_festive_off() {
    let &(slug, theme_name) = shot_themes().first().expect("a theme");
    shoot("agent-festive-off", slug, theme_name, |cx, view, window| {
        cx.read(|cx| {
            assert!(
                view.read(cx).snow().read(cx).shot_take_drawn(),
                "drawn while on"
            )
        });
        cx.update(|cx| {
            let theme = *fuxx_ui::theme::ActiveTheme::theme(cx);
            fuxx_ui::settings::KitPrefs {
                festive: fuxx_ui::components::festive::Festive(false),
                ..fuxx_ui::settings::KitPrefs::new(theme)
            }
            .install(cx)
        });
        settle_frames(cx, window);
        cx.read(|cx| {
            assert!(!fuxx_ui::components::festive::showing(cx), "Festive off");
            assert!(
                !view.read(cx).snow().read(cx).shot_take_drawn(),
                "no snow drawn once off"
            );
        });
    });
}
