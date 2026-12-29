//! What the + menu and the New Tab page choose from: what ⌘T makes (`plan_like`), the kinds, the agents, and the one
//! thing lit, moved by the keys and the pointer. Must not: draw, or open anything.

use std::path::PathBuf;

use fuxx_ui::components::list::{self, Ends, FromNone, StepRule};
use fuxx_ui::icons::Icon;
use fuxx_workspace::model::TabId;
use fuxx_workspace::tab::TabData;

use super::last::LastRow;
use super::results::{Item, Line};
use crate::agent_detect::Found;

/// What ⌘T makes, from the focused pane's active tab (`plan_like`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewTabPlan {
    /// A terminal, as the bar's new-terminal button makes one (SSH: another session to the host).
    Terminal,
    /// A blank browser tab, its address field ready.
    Browser,
    /// An agent tab of this provider in `cwd`, with this model and effort (its mode the
    /// provider's default).
    Agent {
        provider: &'static str,
        cwd: PathBuf,
        model: Option<String>,
        effort: Option<String>,
    },
}

/// ⌘T "based on the last tab" (your words, 2026-11-23): after a terminal, a terminal; after a
/// browser tab, a browser tab; after an agent tab of a provider fuxx has, in a workspace on this
/// Mac (`local`), the same agent in that tab's folder with its model and effort; after anything
/// else (a file, an agent fuxx doesn't know, no tab), a terminal.
pub fn plan_like(shown: Option<&dyn TabData>, local: bool) -> NewTabPlan {
    let agent = shown.and_then(crate::agent_tab::tab_item::agent_of);
    match (shown, agent) {
        (Some(data), _) if fuxx_browser_ui::tab::is_browser(data) => NewTabPlan::Browser,
        (_, Some(a)) if local => {
            let (provider, cwd, model, effort) = (&a.provider, &a.cwd, &a.model, &a.effort);
            match fuxx_agent::providers::by_name(provider) {
                Some(p) => NewTabPlan::Agent {
                    provider: p.info().name,
                    cwd: cwd.clone(),
                    model: model.clone(),
                    effort: effort.clone(),
                },
                None => NewTabPlan::Terminal,
            }
        }
        _ => NewTabPlan::Terminal,
    }
}

/// The slot's words on a preset whose command isn't on your PATH.
pub const NOT_INSTALLED: &str = "Not installed";

/// The icon row's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewKind {
    Terminal,
    Browser,
    File,
}

impl NewKind {
    pub const ALL: [NewKind; 3] = [NewKind::Terminal, NewKind::Browser, NewKind::File];

    /// Its name (the icon row's words, a "New" result's label).
    pub fn name(self) -> &'static str {
        match self {
            NewKind::Terminal => "Terminal",
            NewKind::Browser => "Browser",
            NewKind::File => "File",
        }
    }

    /// Its tooltip (without the ⌘T mark: `MenuModel::tooltip`).
    pub fn tooltip(self) -> &'static str {
        match self {
            NewKind::Terminal => "New terminal tab",
            NewKind::Browser => "New browser tab",
            NewKind::File => "Open a file in a tab…",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            NewKind::Terminal => Icon::Terminal,
            NewKind::Browser => Icon::Globe,
            NewKind::File => Icon::File,
        }
    }
}

/// One agent preset's row: its place in the presets, its name, the provider that runs it as an
/// agent tab (none: it runs in a terminal), and whether its command is on your PATH.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentRow {
    pub preset: usize,
    pub name: String,
    pub provider: Option<&'static str>,
    pub found: Found,
}

impl AgentRow {
    /// It can be chosen: only "not found" can't (checking and unknown read as installed, so
    /// nothing flickers).
    pub fn enabled(&self) -> bool {
        self.found != Found::No
    }
}

/// What is lit: an icon row button, an agent row (by its preset), or a typed line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Icon(NewKind),
    Agent(usize),
    /// Something you did last, by its place in the row.
    Last(usize),
    Line(usize),
}

/// What a pick does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// What ⌘T does (`Workspace::new_tab_like`).
    Like,
    New(NewKind),
    /// A preset, by its place.
    Agent(usize),
    AgentInTerminal(usize),
    Url(String),
    /// An agent chat fuxx recorded, gone on with.
    Resume {
        agent: String,
        cwd: PathBuf,
        id: String,
    },
    Tab(TabId),
    /// ⌘K on Files with this query.
    Files(String),
}

/// The menu as a model: its agent rows, what ⌘T would make among them (`like`), the query and
/// its lines, and the one thing lit (the pointer and the keys light the same; one at a time).
#[derive(Clone, Debug)]
pub struct MenuModel {
    pub agents: Vec<AgentRow>,
    pub like: Option<Lit>,
    /// What you did last (the New Tab page's).
    pub last: Vec<LastRow>,
    pub query: String,
    pub lines: Vec<Line>,
    pub lit: Option<Lit>,
    /// The icon row's button ↑↓ come back to.
    icon_last: NewKind,
    /// The New Tab page's: ⌘T's agent not being installed lights Terminal, where the menu lights nothing.
    page: bool,
    /// What is lit with nothing typed.
    home: Option<Lit>,
}

impl MenuModel {
    /// Opened for `plan` (what ⌘T would make): lit on its button or its agent row.
    pub fn new(agents: Vec<AgentRow>, plan: &NewTabPlan) -> Self {
        let mut m = Self {
            agents,
            like: None,
            last: Vec::new(),
            query: String::new(),
            lines: Vec::new(),
            lit: None,
            icon_last: NewKind::Terminal,
            page: false,
            home: None,
        };
        m.like = m.like_for(plan);
        m.home = m.like.clone();
        m.lit = m.like.clone();
        if let Some(Lit::Icon(k)) = m.lit {
            m.icon_last = k;
        }
        m
    }

    /// The New Tab page's.
    pub fn on_page(agents: Vec<AgentRow>, plan: &NewTabPlan) -> Self {
        let mut m = Self::new(agents, plan);
        // Its agent has a row, so it isn't installed: a terminal. With no row, nothing is lit and Enter still makes it.
        if let (None, NewTabPlan::Agent { provider, .. }) = (&m.like, plan)
            && m.agents.iter().any(|a| a.provider == Some(*provider))
        {
            m.lit = Some(Lit::Icon(NewKind::Terminal));
        }
        m.page = true;
        m.home = m.lit.clone();
        m
    }

    /// ⌘T's button or agent row for `plan` (none: an agent with no row that can be chosen).
    fn like_for(&self, plan: &NewTabPlan) -> Option<Lit> {
        match plan {
            NewTabPlan::Terminal => Some(Lit::Icon(NewKind::Terminal)),
            NewTabPlan::Browser => Some(Lit::Icon(NewKind::Browser)),
            NewTabPlan::Agent { provider, .. } => self
                .agents
                .iter()
                .find(|a| a.provider == Some(*provider) && a.enabled())
                .map(|a| Lit::Agent(a.preset)),
        }
    }

    fn agent(&self, preset: usize) -> Option<&AgentRow> {
        self.agents.iter().find(|a| a.preset == preset)
    }

    /// Whether `lit` can be lit and chosen.
    pub fn can_light(&self, lit: &Lit) -> bool {
        match lit {
            Lit::Icon(_) => self.query.is_empty(),
            Lit::Agent(p) => self.query.is_empty() && self.agent(*p).is_some_and(AgentRow::enabled),
            Lit::Last(i) => self.query.is_empty() && *i < self.last.len(),
            Lit::Line(i) => matches!(self.lines.get(*i), Some(Line::Row(r)) if r.enabled),
        }
    }

    /// The PATH answers came (one per agent row, in order; answers for another list are
    /// dropped): a row lit that can't be chosen now gives the light back to ⌘T's.
    pub fn set_found(&mut self, found: &[Found]) {
        if found.len() != self.agents.len() {
            return;
        }
        for (a, f) in self.agents.iter_mut().zip(found) {
            a.found = *f;
        }
        if let Some(Lit::Agent(p)) = &self.like
            && !self.agent(*p).is_some_and(AgentRow::enabled)
        {
            self.like = None;
            self.home = self.page.then_some(Lit::Icon(NewKind::Terminal));
        }
        if self.lit.as_ref().is_some_and(|l| !self.can_light(l)) {
            self.lit = if self.query.is_empty() {
                self.home.clone()
            } else {
                self.first_row()
            };
        }
    }

    /// The page's agents are `agents` now: the light stays on the one it is on, by its name; gone, ⌘T's. What is typed is
    /// to be listed again (its rows name agents by their place).
    pub fn set_agents(&mut self, agents: Vec<AgentRow>, plan: &NewTabPlan) {
        if self.agents == agents {
            return;
        }
        let at_home = self.lit == self.home;
        let was = match self.lit {
            Some(Lit::Agent(p)) => self.agent(p).map(|a| a.name.clone()),
            _ => None,
        };
        let now = Self::on_page(agents, plan);
        (self.agents, self.like, self.home) = (now.agents, now.like, now.home);
        self.lines.clear();
        if at_home {
            self.lit = self.home.clone();
        } else if let Some(Lit::Agent(_)) = self.lit {
            let mut agents = self.agents.iter().filter(|a| a.enabled());
            let same = agents.find(|a| Some(&a.name) == was.as_ref());
            self.lit = same.map(|a| Lit::Agent(a.preset)).or(self.home.clone());
        }
    }

    /// The query changed: its `lines` (none for a blank query, which shows the icon row and
    /// the agents again, lit on ⌘T's); typed, the first row that can be chosen is lit.
    pub fn set_results(&mut self, query: &str, lines: Vec<Line>) {
        self.query = if query.trim().is_empty() {
            String::new()
        } else {
            query.to_string()
        };
        self.lines = lines;
        self.lit = if self.query.is_empty() {
            self.home.clone()
        } else {
            self.first_row()
        };
    }

    /// Its lines again for the same query (the history came, or a tab closed): what was chosen stays chosen, wherever it
    /// is now; gone, the first.
    pub fn set_late_results(&mut self, lines: Vec<Line>) {
        let item = |lines: &[Line], at: usize| match lines.get(at) {
            Some(Line::Row(row)) => Some(row.item.clone()),
            _ => None,
        };
        let was = match self.lit {
            Some(Lit::Line(at)) => item(&self.lines, at),
            _ => None,
        };
        self.lines = lines;
        let at = was.and_then(|was| {
            (0..self.lines.len()).find(|&at| item(&self.lines, at).as_ref() == Some(&was))
        });
        let same = at.map(Lit::Line).filter(|lit| self.can_light(lit));
        self.lit = same.or_else(|| self.first_row());
    }

    /// What there is to go on with now: the light stays on the one it is on, wherever that is now; gone, ⌘T's.
    pub fn set_last(&mut self, last: Vec<LastRow>) {
        if let Some(Lit::Last(at)) = self.lit {
            let was = self.last.get(at).map(|row| row.thing.choice());
            let now = last.iter().position(|row| Some(row.thing.choice()) == was);
            self.lit = now.map(Lit::Last).or_else(|| self.home.clone());
        }
        self.last = last;
    }

    fn first_row(&self) -> Option<Lit> {
        self.stops().into_iter().next()
    }

    /// What ↑↓ step over, in order: blank, the icon row (one stop, on its last button) and the
    /// agents that can be chosen; typed, the rows that can be chosen.
    fn stops(&self) -> Vec<Lit> {
        if self.query.is_empty() {
            let icon = match self.lit {
                Some(Lit::Icon(k)) => k,
                _ => self.icon_last,
            };
            std::iter::once(Lit::Icon(icon))
                .chain(
                    self.agents
                        .iter()
                        .filter(|a| a.enabled())
                        .map(|a| Lit::Agent(a.preset)),
                )
                .collect()
        } else {
            (0..self.lines.len())
                .map(Lit::Line)
                .filter(|l| self.can_light(l))
                .collect()
        }
    }

    /// ↑ (`delta` -1) or ↓ (1): the previous or next stop, wrapping.
    pub fn step(&mut self, delta: i32) {
        let stops = self.stops();
        if stops.is_empty() {
            return;
        }
        let lit = self
            .lit
            .as_ref()
            .and_then(|l| stops.iter().position(|s| s == l));
        let rule = StepRule {
            ends: Ends::Wrap,
            from_none: FromNone::ByDirection,
            selectable: None,
        };
        let Some(at) = list::step(lit, stops.len(), delta, &rule) else {
            return;
        };
        if let Some(Lit::Icon(k)) = self.lit {
            self.icon_last = k;
        }
        self.lit = Some(stops[at].clone());
    }

    /// ← (-1) or → (1) on the icon row: the button beside (not past the row's ends). Whether
    /// it moved; off the icon row they're the caret's.
    pub fn side(&mut self, delta: i32) -> bool {
        let Some(Lit::Icon(k)) = self.lit else {
            return false;
        };
        let at = NewKind::ALL.iter().position(|x| *x == k).unwrap_or(0) as i64 + i64::from(delta);
        let Some(&next) = usize::try_from(at).ok().and_then(|i| NewKind::ALL.get(i)) else {
            return false;
        };
        self.lit = Some(Lit::Icon(next));
        self.icon_last = next;
        true
    }

    /// The pointer moved onto `lit`: it's lit if it can be chosen. Whether that changed.
    pub fn hover(&mut self, lit: Lit) -> bool {
        if self.lit.as_ref() == Some(&lit) || !self.can_light(&lit) {
            return false;
        }
        if let Lit::Icon(k) = lit {
            self.icon_last = k;
        }
        self.lit = Some(lit);
        true
    }

    /// What Enter (or a click, once lit) does: blank, the lit button or agent row, the one ⌘T
    /// would make (or nothing lit) being ⌘T itself; typed, the lit row's.
    pub fn chosen(&self) -> Option<Choice> {
        match &self.lit {
            Some(lit) => self.choice_of(lit),
            None => self.query.is_empty().then_some(Choice::Like),
        }
    }

    /// What picking `lit` does.
    pub fn choice_of(&self, lit: &Lit) -> Option<Choice> {
        if self.query.is_empty() {
            if self.like.as_ref() == Some(lit) {
                return Some(Choice::Like);
            }
            return match lit {
                Lit::Icon(k) => Some(Choice::New(*k)),
                Lit::Agent(p) => self
                    .agent(*p)
                    .filter(|a| a.enabled())
                    .map(|_| Choice::Agent(*p)),
                Lit::Last(i) => self.last.get(*i).map(|row| row.thing.choice()),
                Lit::Line(_) => None,
            };
        }
        let Lit::Line(i) = lit else {
            return None;
        };
        let Some(Line::Row(row)) = self.lines.get(*i).filter(|_| self.can_light(lit)) else {
            return None;
        };
        Some(match &row.item {
            Item::New(k) => Choice::New(*k),
            Item::Agent(p) => Choice::Agent(*p),
            Item::AgentInTerminal(p) => Choice::AgentInTerminal(*p),
            Item::Url(url) => Choice::Url(url.clone()),
            Item::Last(choice) => choice.clone(),
            Item::Tab(t) => Choice::Tab(*t),
            Item::Files => Choice::Files(self.query.trim().to_string()),
        })
    }

    /// Button `k`'s tooltip, " (⌘T)" on the one ⌘T would make.
    pub fn tooltip(&self, k: NewKind) -> String {
        if self.like == Some(Lit::Icon(k)) {
            format!("{} (⌘T)", k.tooltip())
        } else {
            k.tooltip().to_string()
        }
    }

    /// The words in agent row `a`'s slot: "⌘T" on the row ⌘T would open, "Not installed" on
    /// one whose command isn't on your PATH; else none.
    pub fn agent_slot(&self, a: &AgentRow) -> Option<&'static str> {
        if !a.enabled() {
            Some(NOT_INSTALLED)
        } else if self.like == Some(Lit::Agent(a.preset)) {
            Some("⌘T")
        } else {
            None
        }
    }

    /// The icon row's words at its right: the lit button's name and (on ⌘T's) its key.
    pub fn icon_meta(&self) -> Option<(&'static str, Option<&'static str>)> {
        match self.lit {
            Some(Lit::Icon(k)) => {
                Some((k.name(), (self.like == Some(Lit::Icon(k))).then_some("⌘T")))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
pub(crate) mod tests;
