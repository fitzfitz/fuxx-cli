//! What typing in the + menu or the New Tab page lists: an address or a web search, agents, new tabs, open tabs, the
//! browser's history and the files row, under their headings. Pure over its sources. Must not: read them itself.

use fuxx_browser_ui::history;
use fuxx_text::fuzzy::fuzzy;
use fuxx_ui::icons::Icon;
use fuxx_workspace::model::TabId;

use super::last::{LastRow, LastThing};
use super::model::{AgentRow, Choice, NOT_INSTALLED, NewKind};
use crate::tab_bar::TabIcon;

/// At most this many tab rows and history rows while typing.
const TAB_RESULTS: usize = 5;
pub(super) const HISTORY_RESULTS: usize = 5;

/// A tab as the typed results list it (a snapshot taken at open).
#[derive(Clone, Debug, PartialEq)]
pub struct TabEntry {
    pub tab: TabId,
    pub title: String,
    pub workspace: String,
    pub icon: TabIcon,
}

/// What a typed result row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    New(NewKind),
    /// A preset, by its place.
    Agent(usize),
    /// A Native-only preset (Codex, Gemini…), by its place, run in a terminal instead.
    AgentInTerminal(usize),
    /// Open this address (a typed one, a web search, a history page) in a new browser tab.
    Url(String),
    /// Going on with something you did last: what that does, so a list made again finds the same one.
    Last(Choice),
    Tab(TabId),
    /// ⌘K on Files with the query.
    Files,
}

/// A typed row's icon: one of the set, a preset's logo or badge, or a tab's icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowIcon {
    Icon(Icon),
    Agent(usize),
    /// A provider's logo, by its name.
    Provider(&'static str),
    Tab(TabIcon),
}

/// A typed result row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub item: Item,
    pub icon: RowIcon,
    pub label: String,
    /// The matched chars of `label`.
    pub positions: Vec<usize>,
    pub meta: Option<String>,
    pub enabled: bool,
}

/// A line of the typed results: a heading or a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Heading(&'static str),
    Row(Row),
}

/// What the typed results are made from.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub agents: &'a [AgentRow],
    pub tabs: &'a [TabEntry],
    /// The history's suggestions for the query (address, title), best first.
    pub history: &'a [(String, String)],
    /// The workspace is on this Mac: its files can be searched.
    pub files: bool,
    /// What you did last (none in the + menu).
    pub last: &'a [LastRow],
    pub order: Order,
}

/// Whose headings come in what order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The + menu: an address or the web search first.
    Menu,
    /// The New Tab page: only an address comes first, the web search near the end, so `co` and Enter is codex.
    Page,
}

/// The rows for `query` (not blank), under their headings, in this order: Open URL (the address,
/// or a web search for the words), Agents, New, Continue, Tabs (at most 5), History (at most 5), Files. On the page a web search
/// comes after History instead (`Order`).
pub fn results(query: &str, s: &Sources) -> Vec<Line> {
    let q = query.trim();
    let mut sections: Vec<(&'static str, Vec<Row>)> = Vec::new();
    let mut section = |heading, rows| sections.push((heading, rows));
    let address = history::looks_like_address(q);
    let url = history::enter_target(q).ok().map(|url| {
        let label = if address {
            format!("Open {q}")
        } else {
            history::search_label(q)
        };
        plain(Item::Url(url), Icon::Globe, label)
    });
    let url: Vec<Row> = url.into_iter().collect();
    // On the page only an address is first: a web search for `co` would take Enter from codex.
    let (first, web) = match s.order {
        Order::Page if !address => (Vec::new(), url),
        _ => (url, Vec::new()),
    };
    section("Open URL", first);
    let agents = best(q, s.agents, |a| &a.name, usize::MAX)
        .into_iter()
        .flat_map(|(a, positions)| {
            let row = |item, label| Row {
                item,
                icon: RowIcon::Agent(a.preset),
                label,
                positions: positions.clone(),
                meta: (!a.enabled()).then(|| NOT_INSTALLED.to_string()),
                enabled: a.enabled(),
            };
            let terminal = fuxx_agent::providers::acp::runs_in_terminal(&a.name).then(|| {
                row(
                    Item::AgentInTerminal(a.preset),
                    format!("{} in a terminal", a.name),
                )
            });
            [Some(row(Item::Agent(a.preset), a.name.clone())), terminal]
        })
        .flatten()
        .collect();
    section("Agents", agents);
    let new = [NewKind::Terminal, NewKind::Browser]
        .into_iter()
        .filter_map(|k| {
            let m = fuzzy(q, k.name())?;
            Some(Row {
                positions: m.positions,
                ..plain(Item::New(k), k.icon(), k.name().into())
            })
        })
        .collect();
    section("New", new);
    let last = best(q, s.last, |l| l.thing.title(), usize::MAX)
        .into_iter()
        .map(|(l, positions)| Row {
            item: Item::Last(l.thing.choice()),
            icon: match &l.thing {
                LastThing::Chat { agent, .. } => fuxx_agent::providers::by_name(agent)
                    .map_or(RowIcon::Icon(Icon::Terminal), |p| {
                        RowIcon::Provider(p.info().name)
                    }),
                LastThing::Page { .. } => RowIcon::Icon(Icon::Globe),
            },
            label: l.thing.title().to_string(),
            positions,
            meta: Some(l.when.clone()),
            enabled: true,
        })
        .collect();
    section("Continue", last);
    let tabs = best(q, s.tabs, |t| &t.title, TAB_RESULTS)
        .into_iter()
        .map(|(t, positions)| Row {
            item: Item::Tab(t.tab),
            icon: RowIcon::Tab(t.icon),
            label: t.title.clone(),
            positions,
            meta: Some(t.workspace.clone()),
            enabled: true,
        })
        .collect();
    section("Tabs", tabs);
    let history = s
        .history
        .iter()
        .take(HISTORY_RESULTS)
        .map(|(url, title)| {
            let label = if title.trim().is_empty() { url } else { title };
            Row {
                positions: fuzzy(q, label).map(|m| m.positions).unwrap_or_default(),
                meta: Some(url.clone()),
                ..plain(Item::Url(url.clone()), Icon::Globe, label.clone())
            }
        })
        .collect();
    section("History", history);
    section("Web", web);
    let files = s.files.then(|| {
        plain(
            Item::Files,
            Icon::Search,
            format!("Search files for \u{201c}{q}\u{201d}"),
        )
    });
    section("Files", files.into_iter().collect());
    let filled = sections.into_iter().filter(|(_, rows)| !rows.is_empty());
    filled
        .flat_map(|(heading, rows)| {
            std::iter::once(Line::Heading(heading)).chain(rows.into_iter().map(Line::Row))
        })
        .collect()
}

/// A row with no matched letters and no meta.
fn plain(item: Item, icon: Icon, label: String) -> Row {
    Row {
        item,
        icon: RowIcon::Icon(icon),
        label,
        positions: Vec::new(),
        meta: None,
        enabled: true,
    }
}

/// The items whose `text` matches `query`, best first (ties keep their order), at most `max`,
/// each with its matched chars.
fn best<'a, T>(
    query: &str,
    items: &'a [T],
    text: impl Fn(&T) -> &str,
    max: usize,
) -> Vec<(&'a T, Vec<usize>)> {
    let mut hits: Vec<(i32, &'a T, Vec<usize>)> = items
        .iter()
        .filter_map(|item| {
            let m = fuzzy(query, text(item))?;
            Some((m.score, item, m.positions))
        })
        .collect();
    hits.sort_by_key(|(score, _, _)| std::cmp::Reverse(*score));
    hits.into_iter().take(max).map(|(_, i, p)| (i, p)).collect()
}

#[cfg(test)]
#[path = "results_tests.rs"]
mod tests;
