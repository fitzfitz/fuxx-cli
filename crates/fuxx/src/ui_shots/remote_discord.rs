//! M11bi's scenes: Settings → Remote with Discord chosen, in each state you meet it in — a token but not paired, a
//! pair code up, paired with your server, and stopped (why, in Discord's words) — in both themes
//! (`remote-discord-<state>-<theme>`). Each checks the page shows that state for Discord before it shoots.

use super::overlays::open_preferences_on;
use super::*;
use crate::flying_fuxx::PairingState;
use fuxx_remote::{ChatKind, PairCode, RemoteError};

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "remote-discord",
    run: remote_discord,
    themes: Themes::Both,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/flying_fuxx/page.rs",
        "crates/fuxx/src/flying_fuxx/page_app.rs",
        "crates/fuxx/src/flying_fuxx/host.rs",
        "crates/fuxx-remote/src/error_words.rs",
    ],
}];

/// The four states, by name.
fn states() -> Vec<(&'static str, PairingState)> {
    let bot = || "fuxx-bot".to_string();
    vec![
        ("unpaired", PairingState::Unpaired { bot: bot() }),
        (
            "pairing",
            PairingState::Pairing {
                bot: bot(),
                code: PairCode::new([0x01, 0xa5], 1_800_000_000),
                problem: None,
            },
        ),
        (
            "paired",
            PairingState::Paired {
                bot: bot(),
                group: "fuxx".into(),
            },
        ),
        (
            "stopped",
            PairingState::Trouble {
                bot: bot(),
                why: RemoteError::OtherServers(vec!["Gaming".into()]).words(ChatKind::Discord),
            },
        ),
    ]
}

fn remote_discord() {
    use crate::preferences::Section;
    use std::cell::RefCell;
    use std::rc::Rc;
    let dims = size(px(1400.0), px(900.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        for (state_name, state) in states() {
            let slot: Slot = Rc::new(RefCell::new(None));
            let build = palette_build(theme, slot.clone());
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                cx.update(|cx| crate::flying_fuxx::shown_as(state.clone(), ChatKind::Discord, cx));
                open_preferences_on(cx, window, &ws, Section::Remote, true);
                let shown = cx.update(crate::flying_fuxx::shown_state);
                assert_eq!(
                    shown,
                    (state, ChatKind::Discord),
                    "remote-discord-{state_name}: the page's state"
                );
                slot.borrow_mut().take();
            };
            let path = shoot_with(
                "remote-discord",
                &format!("{state_name}-{slug}"),
                &theme,
                dims,
                build,
                act,
            );
            println!("ui-shots: {}", path.display());
        }
    }
}
