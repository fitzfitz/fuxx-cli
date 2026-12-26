//! M11bf's scenes of the handles: shown in the bar, changed in the rename box and by `/rename`.

use std::time::Duration;

use gpui::Focusable as _;

use super::agent_box::{box_text, feed, notices, press, said};
use super::tab_calls::{Stage, stage};
use super::{Kind, Scene, Themes};
use crate::agent_tab::tab_item::AgentData;
use crate::rename_box::RenameBox;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/tab_calls/naming.rs",
    "crates/fuxx/src/rename_box.rs",
    "crates/fuxx/src/tab_bar.rs",
    "crates/fuxx/src/agent_tab/shared/mod.rs",
    "crates/fuxx-ui/src/components/name_input/",
];

const fn scene(name: &'static str, run: fn(), kind: Kind) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind,
        sources: SOURCES,
    }
}

pub(super) const SCENES: &[Scene] = &[
    scene("tab-handles", tab_handles, Kind::Visual),
    scene("tab-rename", tab_rename, Kind::State),
];

impl Stage<'_> {
    /// What the bar shows of its tabs, in order.
    fn bar(&self) -> Vec<String> {
        self.cx.read(|cx| {
            let ws = self.ws.read(cx);
            let pane = ws.model.focused_pane().and_then(|p| ws.model.pane(p));
            let tabs = ws.pane_bar_tabs(pane.expect("a pane"), std::time::Instant::now());
            tabs.iter().map(|t| t.label().to_string()).collect()
        })
    }

    /// The rename box's text, and why it was refused; none: no box.
    fn rename_box(&self) -> Option<(String, Option<String>)> {
        self.cx.read(|cx| {
            let input = self.ws.read(cx).overlay.get::<RenameBox>()?.input.read(cx);
            let why = input.refused().map(|why| why.to_string());
            Some((input.text().to_string(), why))
        })
    }

    fn open_rename(&mut self, i: usize) {
        let (ws, tab) = (self.ws.clone(), self.tabs[i].0);
        (self.cx)
            .update_window(self.window, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.start_agent_rename(tab, window, cx))
            })
            .expect("the window");
        self.cx.run_until_parked();
    }

    fn types(&mut self, text: &str) {
        self.cx.simulate_input(self.window, text);
        self.cx.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        press(self.cx, self.window, keys);
    }

    /// The keyboard in tab `i`'s box, as a click in it.
    fn focus(&mut self, i: usize) {
        let view = self.view(i);
        (self.cx)
            .update_window(self.window, |_, window, cx| {
                view.read(cx).focus_handle(cx).focus(window, cx)
            })
            .expect("the window");
        self.cx.run_until_parked();
    }

    fn saved_names(&self, i: usize) -> (Option<String>, Option<String>) {
        self.cx.read(|cx| {
            let ws = self.ws.read(cx);
            let data = ws.model.data_of::<AgentData>(self.tabs[i].0);
            let data = data.expect("its data");
            (data.handle.clone(), data.renamed.clone())
        })
    }
}

/// The bar with the handles before the titles, the last tab's rename box open on a name another tab has.
fn tab_handles() {
    stage("tab-handles", &["codex", "claude"], true, |s| {
        s.cx.update(|cx| cx.bind_keys(crate::key_bindings()));
        let first = s.view(0);
        feed(s.cx, &first, |t, cx| {
            t.send("can you fix the retry logic in the api client".into(), cx)
        });
        assert_eq!(
            s.bar()[1..],
            [
                "fix-retry-logic \u{b7} can you fix the retry logic in the api c\u{2026}",
                "claude-1 \u{b7} Claude"
            ]
        );
        s.open_rename(1);
        assert_eq!(s.rename_box(), Some(("claude-1".into(), None)));
        s.types("Fix Retry_LOGIC!");
        s.press("enter");
        let why = "`fix-retry-logic` is taken by another tab";
        assert_eq!(
            s.rename_box(),
            Some(("fix-retry-logic".into(), Some(why.into())))
        );
        s.cx.advance_clock(Duration::from_millis(400));
    });
}

/// Renaming, from the box and from `/rename`: what is typed becomes a handle, a taken one is refused where it was
/// typed, nothing goes to the agent, and an empty name gives the automatic one back.
fn tab_rename() {
    stage("tab-rename", &["codex", "claude"], true, |s| {
        s.cx.update(|cx| cx.bind_keys(crate::key_bindings()));
        let (first, second) = (s.view(0), s.view(1));
        feed(s.cx, &first, |t, cx| t.send("write the docs".into(), cx));

        // The box: refused on a taken name, open until another one is typed.
        s.open_rename(1);
        s.types("My Tab");
        assert_eq!(s.rename_box(), Some(("my-tab".into(), None)));
        s.press("cmd-a");
        s.types("write docs");
        s.press("enter");
        assert!(s.rename_box().is_some_and(|(_, why)| why.is_some()));
        assert_eq!(s.handle(1), "claude-1");
        s.types("-2");
        assert_eq!(s.rename_box(), Some(("write-docs-2".into(), None)));
        s.press("enter");
        assert_eq!(
            (s.rename_box(), s.handle(1).as_str()),
            (None, "write-docs-2")
        );
        assert_eq!(s.saved_names(1), (None, Some("write-docs-2".into())));
        assert_eq!(s.bar()[2], "write-docs-2 \u{b7} Claude");
        // Enter on what it opened with changes nothing.
        s.open_rename(0);
        s.press("enter");
        assert_eq!(s.saved_names(0), (Some("write-docs".into()), None));

        // `/rename`, in the tab's own box.
        s.focus(1);
        s.types("/rename codex-api");
        s.press("enter");
        assert_eq!(s.handle(1), "codex-api");
        assert_eq!(box_text(s.cx, &second), "");
        s.types("/rename Write Docs");
        s.press("enter");
        assert_eq!(s.handle(1), "codex-api");
        assert_eq!(box_text(s.cx, &second), "/rename Write Docs", "kept");
        let why = "`write-docs` is taken by another tab";
        assert_eq!(notices(s.cx, &second).last().map(String::as_str), Some(why));
        assert!(said(s.cx, &second).is_empty(), "nothing is sent");
        // Bare: its box, on the name it has.
        feed(s.cx, &second, |t, cx| t.clear_box(cx));
        s.types("/rename");
        s.press("enter");
        assert_eq!(s.rename_box(), Some(("codex-api".into(), None)));
        s.press("backspace enter");
        assert_eq!(s.handle(1), "claude-1", "the automatic one again");
        assert_eq!(s.saved_names(1), (None, None));
        // Another word is a message, and names the tab.
        s.focus(1);
        s.types("renamed files break the build");
        s.press("enter");
        assert_eq!(said(s.cx, &second), ["renamed files break the build"]);
        assert_eq!(s.handle(1), "renamed-files-break");

        // A call waiting elsewhere shows its caller's new name.
        let _asked = s.ask(1, "write-docs", "are you done?");
        s.open_rename(1);
        s.types("builder");
        s.press("enter");
        let from =
            s.cx.read(|cx| first.read(cx).waiting_calls()[0].from.clone());
        assert_eq!(from, "builder");
    });
}
