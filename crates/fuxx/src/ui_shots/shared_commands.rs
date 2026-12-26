//! M11ay's scenes: fuxx's own `/` commands, the same in every agent tab (the fuxx section first, each agent offered
//! what it can do, the agent's clashing commands hidden), filtered, in a lane's box; and a Codex skill picked from `@`.

use gpui::{Entity, VisualTestAppContext};

use super::agent_box::{
    box_scene, box_text, example_start, feed, open_at_list, press, slash_catalog, slash_rows_of,
    type_in_box,
};
use super::{Kind, Scene, Themes, frame_fresh};
use crate::agent_box::{AtRow, SlashRow};
use crate::agent_catalog::Lookup;
use crate::agent_tab::AgentTab;
use fuxx_agent::agent_lanes::View;
use fuxx_agent::providers::agy::AGY;
use fuxx_agent::providers::claude::CLAUDE;
use fuxx_agent::providers::{
    AgentCommand, Catalog, CommandKind, Event, LaneControls, Provider, by_name,
};

pub(super) const FILE: &str = file!();

/// The `/` list's files (as `agent_box`'s `SLASH`), the shared layer's, and the Native agents'.
const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/agent_tab/shared/mod.rs",
    "crates/fuxx-agent/src/agent_lanes.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-text/src/fuzzy.rs",
    "crates/fuxx/src/shared_commands/mod.rs",
    "crates/fuxx/src/shared_commands/menu.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
    "crates/fuxx-agent/src/providers/acp/provider.rs",
];

macro_rules! scene {
    ($name:literal, $run:ident) => {
        Scene {
            name: $name,
            run: $run,
            themes: Themes::One,
            serial: false,
            kind: Kind::Visual,
            sources: SOURCES,
        }
    };
}

pub(super) const SCENES: &[Scene] = &[
    scene!("agent-slash-shared-claude", agent_slash_shared_claude),
    scene!("agent-slash-shared-agy", agent_slash_shared_agy),
    scene!(
        "agent-slash-shared-claude-native",
        agent_slash_shared_claude_native
    ),
    scene!("agent-slash-shared-codex", agent_slash_shared_codex),
    scene!("agent-slash-shared-opencode", agent_slash_shared_opencode),
    scene!("agent-slash-shared-gemini", agent_slash_shared_gemini),
    scene!("agent-slash-shared-filter", agent_slash_shared_filter),
    scene!("agent-slash-lane", agent_slash_lane),
    scene!("agent-at-skills-codex", agent_at_skills_codex),
];

/// The made-up list without its own `compact` (an agent that has none).
fn no_compact() -> Catalog {
    let mut catalog = slash_catalog();
    catalog.commands.retain(|c| c.name != "compact");
    catalog
}

/// The `/` list's rows as `fuxx`/`Commands`/… headings and `/name`, in order.
pub(super) fn names(
    cx: &VisualTestAppContext,
    tab: &Entity<AgentTab>,
    commands: &[AgentCommand],
) -> Vec<String> {
    slash_rows_of(cx, tab)
        .iter()
        .map(|row| match row {
            SlashRow::Heading(section) => section.heading().to_string(),
            SlashRow::Shared { which, .. } => format!("/{}", which.name()),
            SlashRow::Item { ix, .. } => format!("/{}", commands[*ix].name),
        })
        .collect()
}

pub(super) fn is_fuxx_heading(row: &SlashRow) -> bool {
    matches!(row, SlashRow::Heading(section) if section.heading() == "fuxx")
}

/// The fuxx section's names (between the `fuxx` heading and the next).
pub(super) fn fuxx_section(rows: &[SlashRow]) -> Vec<String> {
    rows.iter()
        .skip_while(|r| !is_fuxx_heading(r))
        .skip(1)
        .take_while(|r| matches!(r, SlashRow::Shared { .. }))
        .map(|r| match r {
            SlashRow::Shared { which, .. } => format!("/{}", which.name()),
            _ => unreachable!(),
        })
        .collect()
}

/// `/` in `provider`'s box with `catalog` read: the fuxx section first, holding `expect`; none of the agent's own
/// commands named like one of them shows under Commands.
fn shared_scene(
    name: &'static str,
    provider: &'static dyn Provider,
    catalog: Catalog,
    expect: &'static [&'static str],
) {
    let commands = catalog.commands.clone();
    box_scene(
        name,
        provider,
        example_start(),
        Lookup::Ready(catalog),
        move |n, cx, window, tab| {
            type_in_box(cx, window, "/");
            let rows = slash_rows_of(cx, tab);
            assert!(rows.first().is_some_and(is_fuxx_heading), "{n}: fuxx first");
            let shared = fuxx_section(&rows);
            assert_eq!(shared, expect, "{n}: {:?}", names(cx, tab, &commands));
            let hidden = rows.iter().any(|r| match r {
                SlashRow::Item { ix, .. } => {
                    let c = &commands[*ix];
                    c.kind == CommandKind::Command && shared.contains(&format!("/{}", c.name))
                }
                _ => false,
            });
            assert!(
                !hidden,
                "{n}: a clashing command shows: {:?}",
                names(cx, tab, &commands)
            );
            let _ = frame_fresh(cx, window);
        },
    );
}

fn native(name: &str) -> &'static dyn Provider {
    by_name(name).unwrap_or_else(|| panic!("{name} is a provider"))
}

pub(super) fn agent_slash_shared_claude() {
    let expect = &[
        "/model",
        "/effort",
        "/usage",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/compact",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene(
        "agent-slash-shared-claude",
        &CLAUDE,
        slash_catalog(),
        expect,
    );
}

pub(super) fn agent_slash_shared_agy() {
    let expect = &[
        "/model",
        "/effort",
        "/usage",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene("agent-slash-shared-agy", &AGY, no_compact(), expect);
}

pub(super) fn agent_slash_shared_claude_native() {
    // Its own `compact` is listed: `/compact` goes to it as text.
    let expect = &[
        "/model",
        "/effort",
        "/usage",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/compact",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene(
        "agent-slash-shared-claude-native",
        native("claude+acp"),
        slash_catalog(),
        expect,
    );
}

pub(super) fn agent_slash_shared_codex() {
    let expect = &[
        "/model",
        "/effort",
        "/usage",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/compact",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene(
        "agent-slash-shared-codex",
        native("codex"),
        no_compact(),
        expect,
    );
}

pub(super) fn agent_slash_shared_opencode() {
    let expect = &[
        "/model",
        "/effort",
        "/usage",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene(
        "agent-slash-shared-opencode",
        native("opencode"),
        no_compact(),
        expect,
    );
}

pub(super) fn agent_slash_shared_gemini() {
    let expect = &[
        "/model",
        "/effort",
        "/plan",
        "/mode",
        "/new",
        "/clear",
        "/rename",
        "/flying-fuxx",
    ];
    shared_scene(
        "agent-slash-shared-gemini",
        native("gemini"),
        no_compact(),
        expect,
    );
}

/// `/c`: the fuxx section keeps what matches (`/clear`, `/compact`), still first; Return on `/clear` alone runs it.
pub(super) fn agent_slash_shared_filter() {
    let commands = slash_catalog().commands;
    box_scene(
        "agent-slash-shared-filter",
        &CLAUDE,
        example_start(),
        Lookup::Ready(slash_catalog()),
        move |n, cx, window, tab| {
            type_in_box(cx, window, "/c");
            let rows = slash_rows_of(cx, tab);
            assert!(rows.first().is_some_and(is_fuxx_heading), "{n}: fuxx first");
            let mut shared = fuxx_section(&rows);
            shared.sort();
            assert_eq!(
                shared,
                ["/clear", "/compact"],
                "{n}: {:?}",
                names(cx, tab, &commands)
            );
            let _ = frame_fresh(cx, window);
        },
    );
}

/// A subagent's lane: its box offers only what acts on the tab (`/model`, `/effort`, `/usage`).
pub(super) fn agent_slash_lane() {
    let commands = slash_catalog().commands;
    box_scene(
        "agent-slash-lane",
        &CLAUDE,
        example_start(),
        Lookup::Ready(slash_catalog()),
        move |n, cx, window, tab| {
            feed(cx, tab, |t, cx| {
                t.send("Look it up with a subagent".into(), cx)
            });
            feed(cx, tab, |t, cx| t.shot_feed(lane_started(), cx));
            feed(cx, tab, |t, cx| t.show_view(View::Lane("lane".into()), cx));
            let _ = frame_fresh(cx, window);
            type_in_box(cx, window, "/");
            let shared = fuxx_section(&slash_rows_of(cx, tab));
            assert_eq!(
                shared,
                ["/model", "/effort", "/usage", "/rename"],
                "{n}: {:?}",
                names(cx, tab, &commands)
            );
            let _ = frame_fresh(cx, window);
        },
    );
}

/// A running subagent, `lane`.
fn lane_started() -> Vec<Event> {
    vec![
        Event::ToolStarted {
            id: "lane".into(),
            name: "Agent".into(),
            summary: "Explore".into(),
            parent: None,
            detail: None,
            writes: Vec::new(),
            texts: Vec::new(),
        },
        Event::SubagentStarted {
            id: "lane".into(),
            parent: None,
            label: "Explore".into(),
            kind: "general-purpose".into(),
            task: "Look it up, then report".into(),
            model: None,
            controls: LaneControls {
                stop: true,
                message: true,
                woken_by_steps: false,
                without_call: false,
            },
        },
    ]
}

/// Codex with its skills listed: `@tidy` shows the skill under Skills; picking it writes Codex's form, `$tidy `.
pub(super) fn agent_at_skills_codex() {
    let item = |name: &str, about: &str, kind| AgentCommand {
        name: name.into(),
        about: about.into(),
        kind,
        aliases: Vec::new(),
    };
    let catalog = Catalog {
        commands: vec![
            item(
                "review",
                "Review the uncommitted changes",
                CommandKind::Command,
            ),
            item("goal", "Set or show the goal", CommandKind::Command),
            item("tidy", "Tidy the code", CommandKind::Skill),
        ],
        ..slash_catalog()
    };
    box_scene(
        "agent-at-skills-codex",
        native("codex"),
        example_start(),
        Lookup::Ready(catalog),
        |n, cx, window, tab| {
            open_at_list(n, cx, window, tab, &["notes/tidy.md"], "tidy");
            let rows = super::agent_box::at_rows_of(cx, tab);
            let skill = rows
                .iter()
                .filter(|r| !matches!(r, AtRow::Heading(_)))
                .position(|r| matches!(r, AtRow::Named { ix: 2, .. }))
                .unwrap_or_else(|| panic!("{n}: the skill is listed: {rows:?}"));
            let _ = frame_fresh(cx, window);
            for _ in 0..skill {
                press(cx, window, "down");
            }
            press(cx, window, "enter");
            assert_eq!(box_text(cx, tab), "$tidy ", "{n}: Codex's form");
        },
    );
}
