//! M11bk's new-model scenes: the banner over a Codex tab's box, the model menu See models opens with its "New" marks, and
//! (State) Use it, × and a model picked from the menu: each clears the news once and for every tab.

use gpui::{AnyWindowHandle, Entity, Modifiers, VisualTestAppContext};

use super::agent_box::{box_scene, feed, model_rows_of, part, start};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_box::{BoxMenu, ModelRow};
use crate::agent_catalog::{Lookup, tell_lists};
use crate::agent_tab::AgentTab;
use crate::agent_updates::{AgentUpdates, news};
use fuxx_agent::providers::{Catalog, ModelChoice, Provider, by_name};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/news_banner.rs",
    "crates/fuxx/src/agent_updates/news.rs",
    "crates/fuxx/src/agent_box/menus.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-new-model",
        run: agent_new_model,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "agent-new-models",
        run: agent_new_models,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "agent-new-model-use",
        run: agent_new_model_use,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

fn codex() -> &'static dyn Provider {
    by_name("codex+native").expect("Native Codex")
}

/// A made-up list of the models `labels`.
fn list(labels: &[&str]) -> Lookup<Catalog> {
    let model = |label: &&str| ModelChoice {
        id: label.to_lowercase().replace(' ', "-"),
        label: label.to_string(),
        resolves_to: None,
        efforts: Vec::new(),
    };
    Lookup::Ready(Catalog {
        models: labels.iter().map(model).collect(),
        ..Catalog::default()
    })
}

/// The tab's agent lists `old`, then `new`.
fn lists(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, old: &[&str], new: &[&str]) {
    cx.update(|cx| {
        cx.set_global(AgentUpdates::fixed(Vec::new()));
        tell_lists(news::heard, cx);
    });
    for labels in [old, new] {
        feed(cx, tab, |t, cx| t.shot_catalog(list(labels), cx));
    }
}

/// The labels its menu marks "New".
fn marked(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    let rows = model_rows_of(cx, tab).into_iter();
    rows.filter_map(|r| match r {
        ModelRow::Model {
            label, new: true, ..
        } => Some(label),
        _ => None,
    })
    .collect()
}

fn click(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    what: &str,
) {
    let _ = frame_fresh(cx, window);
    let at = part(cx, tab, n, what).center();
    cx.simulate_click(window, at, Modifiers::none());
    cx.run_until_parked();
}

const OLD: &[&str] = &["Example 6", "Example 5"];

fn agent_new_model() {
    let new = &["Example 6 Coder", "Example 6", "Example 5"];
    box_scene(
        "agent-new-model",
        codex(),
        start(None, Some("example-6")),
        list(OLD),
        move |n, cx, _, tab| {
            lists(cx, tab, OLD, new);
            assert_eq!(marked(cx, tab), ["Example 6 Coder"], "{n}");
        },
    );
}

fn agent_new_models() {
    let new = &["Example 7", "Example 7 Mini", "Example 6", "Example 5"];
    box_scene(
        "agent-new-models",
        codex(),
        start(None, Some("example-6")),
        list(OLD),
        move |n, cx, window, tab| {
            lists(cx, tab, OLD, new);
            click(n, cx, window, tab, "news-act");
            let open = Some(BoxMenu::Model { efforts_of: None });
            assert_eq!(cx.read(|cx| tab.read(cx).shot_menu()), open, "{n}");
            assert_eq!(marked(cx, tab), ["Example 7", "Example 7 Mini"], "{n}");
        },
    );
}

/// One way out of the news: Use it, ×, or the model picked in the menu.
fn agent_new_model_use() {
    let new = &["Example 6 Coder", "Example 6", "Example 5"];
    box_scene(
        "agent-new-model-use",
        codex(),
        start(None, Some("example-6")),
        list(OLD),
        move |n, cx, window, tab| {
            // Use it: the model is the tab's, as from the menu.
            lists(cx, tab, OLD, new);
            click(n, cx, window, tab, "news-act");
            let model = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_box(cx).model);
            assert_eq!(model(cx), "Example 6 Coder", "{n}: picked");
            assert!(marked(cx, tab).is_empty(), "{n}: no news any more");
            // The same list again (another tab, a restart) says nothing.
            feed(cx, tab, |t, cx| t.shot_catalog(list(new), cx));
            assert!(marked(cx, tab).is_empty(), "{n}: once");

            // ×: gone, the model stays.
            lists(cx, tab, OLD, &["Example 7", "Example 6 Coder", "Example 6"]);
            assert_eq!(marked(cx, tab), ["Example 7", "Example 6 Coder"], "{n}");
            click(n, cx, window, tab, "news-close");
            assert!(marked(cx, tab).is_empty(), "{n}: closed");
            assert_eq!(model(cx), "Example 6 Coder", "{n}");

            // Picked from the menu: only that one is known now.
            lists(cx, tab, OLD, &["Example 7", "Example 8", "Example 6"]);
            feed(cx, tab, |t, cx| t.not_new_any_more(Some(1), cx));
            assert_eq!(marked(cx, tab), ["Example 7"], "{n}");
            // The marks See models leaves go with its menu.
            click(n, cx, window, tab, "news-act");
            assert_eq!(model(cx), "Example 7", "{n}: the one left is used");
            println!("ui-shots: {n}: Use it, \u{d7} and the menu each clear it");
        },
    );
}
