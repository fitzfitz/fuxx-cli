//! M11bf's scenes of the handles: shown in the bar, changed in the rename box and by `/rename`, named in another tab's
//! box with `@tab:`.

use std::time::Duration;

use super::agent_box::{box_text, feed, notices, press, said, written};
use super::chrome::settle_frames;
use super::tab_calls::{Stage, stage};
use super::{Kind, Scene, Themes};
use crate::agent_box::AtRow;
use crate::agent_tab::tab_item::AgentData;
use crate::rename_box::RenameBox;
use crate::tab_calls::open_tabs::OpenTabs;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/tab_calls/naming.rs",
    "crates/fuxx/src/tab_calls/open_tabs.rs",
    "crates/fuxx/src/agent_tab/tab_pills.rs",
    "crates/fuxx/src/agent_box/tab_rows.rs",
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
    scene("tab-picker", tab_picker, Kind::Visual),
    scene("tab-pill", tab_pill, Kind::Visual),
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

    /// Tab `i` shown, the keyboard in its box, as a click on it.
    pub(super) fn focus(&mut self, i: usize) {
        let (ws, tab) = (self.ws.clone(), self.tabs[i].0);
        (self.cx)
            .update_window(self.window, |_, window, cx| {
                ws.update(cx, |ws, cx| ws.select_tab(tab, window, cx))
            })
            .expect("the window");
        settle_frames(self.cx, self.window);
    }

    /// The handles tab `i`'s open `@tab:` list shows.
    fn listed(&self, i: usize) -> Vec<String> {
        self.cx.read(|cx| {
            let rows = self.tabs[i].1.read(cx).shot_at_rows(cx);
            rows.iter()
                .map(|row| match row {
                    AtRow::Tab { ix, .. } => OpenTabs::of(cx)[*ix].handle.clone(),
                    other => format!("{other:?}"),
                })
                .collect()
        })
    }

    fn note(&self, i: usize) -> Option<&'static str> {
        self.cx.read(|cx| self.tabs[i].1.read(cx).tab_note("", cx))
    }

    /// Four tabs: one asks; the others fix, write docs and have said nothing yet.
    fn at_work(&mut self) {
        self.cx.update(|cx| cx.bind_keys(crate::key_bindings()));
        for (i, text) in [
            (1, "can you fix the retry logic"),
            (2, "write docs for the exporter"),
        ] {
            let view = self.view(i);
            feed(self.cx, &view, |t, cx| t.send(text.into(), cx));
        }
        self.answers(2, "Written.");
        self.focus(0);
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

const FOUR: &[&str] = &["claude", "codex", "codex", "gemini"];

/// `@tab:` lists the other tabs with what they are and do, and follows them while it is open.
fn tab_picker() {
    stage("tab-picker", FOUR, true, |s| {
        s.at_work();
        s.types("@");
        assert!(s.listed(0).contains(&format!("{:?}", AtRow::Tabs)));
        s.types("tab:retry");
        assert_eq!(s.listed(0), ["fix-retry-logic"]);
        s.press("backspace backspace backspace backspace backspace");
        let all = ["fix-retry-logic", "write-docs-exporter", "gemini-1"];
        assert_eq!(s.listed(0), all);
        // One of them is renamed, and another's turn ends, with the list open.
        let docs = s.tabs[2].0;
        let ws = s.ws.clone();
        s.cx.update(|cx| ws.update(cx, |ws, cx| ws.rename_handle(docs, "docs", cx)))
            .expect("a free name");
        s.answers(1, "Fixed.");
        assert_eq!(s.listed(0), ["fix-retry-logic", "docs", "gemini-1"]);
        assert_eq!(s.note(0), None);
        s.press("down");
    });
}

/// A picked tab is a pill that means that tab: it follows a rename, and the agent is told what it is; once the tab is
/// closed it is only text.
fn tab_pill() {
    stage("tab-pill", FOUR, true, |s| {
        s.at_work();
        let asker = s.view(0);
        s.types("look at @tab:fix");
        s.press("enter");
        assert_eq!(box_text(s.cx, &asker), "look at @tab:fix-retry-logic ");
        s.types("and @");
        // The "Tabs" row leads to the same list.
        let lead = s.cx.read(|cx| {
            let rows = asker.read(cx).shot_at_rows(cx);
            let picks = rows.iter().filter(|r| !matches!(r, AtRow::Heading(_)));
            picks.clone().position(|r| *r == AtRow::Tabs)
        });
        feed(s.cx, &asker, |t, cx| t.pick_at(lead, cx));
        assert_eq!(s.listed(0).len(), 3);
        s.types("gem");
        s.press("enter");
        s.types("then stop");
        let boxed = "look at @tab:fix-retry-logic and @tab:gemini-1 then stop";
        assert_eq!(box_text(s.cx, &asker), boxed);

        s.open_rename(1);
        s.types("codex api");
        s.press("enter");
        let renamed = "look at @tab:codex-api and @tab:gemini-1 then stop";
        assert_eq!(box_text(s.cx, &asker), renamed);
        s.focus(0);
        s.types("!");
        assert_eq!(
            box_text(s.cx, &asker),
            format!("{renamed}!"),
            "the caret stays"
        );
        super::tab_calls::close(s, 3);
        s.focus(0);
        s.press("enter");
        assert_eq!(said(s.cx, &asker), [format!("{renamed}!")]);
        let wire = written(s.cx, &asker).last().expect("sent").to_string();
        assert!(
            wire.contains("@tab:codex-api is another agent tab open in fuxx: Codex in ~/code/web")
        );
        assert_eq!(wire.matches("is another agent tab").count(), 1, "{wire}");

        // Left in the box for the picture.
        s.types("ask @tab:codex");
        s.press("enter");
        s.types("if the tests pass");
    });
}
