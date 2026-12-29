//! What a window keeps of its agent tabs (Arch 3d): each one's slot (its view and the chrome's mirror of it), which was
//! used last, what waits for a view not made yet, forks, and their classic views. Must not: name the shell, or know
//! which tabs are open (`keep` is told).
//!
//! Tabs leave two ways: `keep`, as the layout changes, and `clear`, when quitting ends everything.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use fuxx_workspace::model::{TabId, WorkspaceId};

use crate::accounts::SignInWaits;
use crate::agent_tab::{Attachment, ForkSeed, attachable};
use crate::workspace_agent::AgentSlot;

/// A slot says its `aN`.
pub(crate) trait Numbered {
    fn number(&self) -> u64;
}

pub(crate) struct AgentTabs<S = AgentSlot> {
    /// Made with the tab's view (`make_agent_tab`); dropping one ends its process.
    slots: HashMap<TabId, S>,
    /// Those on screen last frame.
    shown: HashSet<TabId>,
    /// The restored ones to rest once their view is made (`agent_tab::opening`).
    rest: HashSet<TabId>,
    /// The one that last had the focus in each workspace (M11ag: Ask goes there first); never saved.
    last: HashMap<WorkspaceId, TabId>,
    /// The provider of the one that last had it anywhere (the bar's name for an agent when a workspace has no agent
    /// tab); never saved.
    last_provider: Option<&'static str>,
    /// Code chips waiting for a new tab's view (made on the next frame).
    chips: HashMap<TabId, Vec<Attachment>>,
    /// A fork's seed waiting for its new tab's view, with its source's name (batch 3, chore 2).
    forks: HashMap<TabId, (ForkSeed, String)>,
    /// Each fork tab's source tab and its tooltip line; never saved.
    origins: HashMap<TabId, (TabId, String)>,
    /// The number the last one got (`aN`, from 1); never reused.
    last_number: u64,
    /// The `aN` gone since the waits were last checked.
    closed: Vec<u64>,
    /// The `aN` gone since the edit ledger was last told.
    ended: Vec<u64>,
    /// The terminal "Open in classic view" opened for a tab (`sN`), and when (R13).
    classics: HashMap<TabId, (u64, Instant)>,
    /// The tabs whose classic view is opening (from the pause until its terminal is noted, or it doesn't open): a send
    /// from one is held (R13).
    classics_starting: HashSet<TabId>,
    /// The terminals Open in Classic View opened from the Agents panel, by session (chore 2026-12-21).
    session_classics: HashMap<String, u64>,
    /// The sessions whose panel classic view is opening (its process check out): a second ask waits.
    session_classics_starting: HashSet<String>,
    /// The tabs whose send waits on its holder check (`ps`): another send from one (Enter pressed again) is ignored, so
    /// a message goes once.
    resume_checks: HashSet<TabId>,
    /// The sign-in terminals open now (M11aw): what each logs in, and the tab waiting on it.
    sign_ins: SignInWaits,
}

impl<S> Default for AgentTabs<S> {
    fn default() -> Self {
        Self {
            slots: HashMap::new(),
            shown: HashSet::new(),
            rest: HashSet::new(),
            last: HashMap::new(),
            last_provider: None,
            chips: HashMap::new(),
            forks: HashMap::new(),
            origins: HashMap::new(),
            last_number: 0,
            closed: Vec::new(),
            ended: Vec::new(),
            classics: HashMap::new(),
            classics_starting: HashSet::new(),
            session_classics: HashMap::new(),
            session_classics_starting: HashSet::new(),
            resume_checks: HashSet::new(),
            sign_ins: SignInWaits::default(),
        }
    }
}

/// The slots.
impl<S> AgentTabs<S> {
    /// None: not an agent tab, or its view isn't made yet.
    pub(crate) fn slot(&self, tab: TabId) -> Option<&S> {
        self.slots.get(&tab)
    }

    /// The slot of a tab known to have one.
    pub(crate) fn known(&self, tab: TabId) -> &S {
        self.slot(tab).expect("an agent tab")
    }

    pub(crate) fn slot_mut(&mut self, tab: TabId) -> Option<&mut S> {
        self.slots.get_mut(&tab)
    }

    pub(crate) fn has(&self, tab: TabId) -> bool {
        self.slots.contains_key(&tab)
    }

    /// In no order.
    pub(crate) fn slots(&self) -> impl Iterator<Item = (TabId, &S)> {
        self.slots.iter().map(|(&tab, slot)| (tab, slot))
    }

    /// The slots alone, in no order.
    pub(crate) fn all(&self) -> impl Iterator<Item = &S> {
        self.slots.values()
    }

    /// The next one's `aN`.
    pub(crate) fn next_number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }

    pub(crate) fn add(&mut self, tab: TabId, slot: S) {
        self.slots.insert(tab, slot);
    }

    /// `now` are on screen: those that weren't last frame.
    pub(crate) fn newly_shown(&mut self, now: HashSet<TabId>) -> Vec<TabId> {
        let new = now.difference(&self.shown).copied().collect();
        self.shown = now;
        new
    }

    /// Whether `tab` was on screen last frame.
    pub(crate) fn is_shown(&self, tab: TabId) -> bool {
        self.shown.contains(&tab)
    }

    /// A restore's: `tabs` rest until they are opened.
    pub(crate) fn rest(&mut self, tabs: HashSet<TabId>) {
        self.rest = tabs;
    }

    /// Whether `tab`, whose view is made now, rests.
    pub(crate) fn take_rest(&mut self, tab: TabId) -> bool {
        self.rest.remove(&tab)
    }
}

impl<S: Numbered> AgentTabs<S> {
    /// The tab of `aN`.
    pub(crate) fn tab_of(&self, n: u64) -> Option<TabId> {
        let mut slots = self.slots();
        slots
            .find(|(_, slot)| slot.number() == n)
            .map(|(tab, _)| tab)
    }

    /// The layout changed: what is of a tab that `is_agent` no more goes. One with no slot yet stays: chips and forks
    /// wait for its view.
    pub(crate) fn keep(&mut self, is_agent: impl Fn(&TabId) -> bool) {
        // A slot that left by any road leaves nothing open in the edit ledger.
        self.slots.retain(|tab, slot| {
            let open = is_agent(tab);
            if !open {
                self.closed.push(slot.number());
                self.ended.push(slot.number());
            }
            open
        });
        self.classics.retain(|tab, _| is_agent(tab));
        self.classics_starting.retain(&is_agent);
        self.resume_checks.retain(&is_agent);
        self.rest.retain(&is_agent);
        self.chips.retain(|tab, _| is_agent(tab));
        self.forks.retain(|tab, _| is_agent(tab));
        self.origins.retain(|tab, _| is_agent(tab));
        self.last.retain(|_, tab| is_agent(tab));
    }
}

/// Quitting, and who hears of the closed ones.
impl<S> AgentTabs<S> {
    /// Quitting ended every session: nothing is told to scripts, which end with fuxx.
    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.classics.clear();
        self.classics_starting.clear();
        self.resume_checks.clear();
    }

    /// The `aN` gone since last asked, for the waits: their exit and change waits are met, the rest end.
    pub(crate) fn take_closed(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.closed)
    }

    /// The `aN` gone since last asked, for the edit ledger.
    pub(crate) fn take_ended(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.ended)
    }
}

/// The one used last, and what waits for a tab's view.
impl<S> AgentTabs<S> {
    pub(crate) fn last_in(&self, ws: WorkspaceId) -> Option<TabId> {
        self.last.get(&ws).copied()
    }

    pub(crate) fn last_provider(&self) -> Option<&'static str> {
        self.last_provider
    }

    /// `tab` in `ws` has the focus, or was asked. A `provider` fuxx doesn't know names no agent in the bar.
    pub(crate) fn used(&mut self, ws: WorkspaceId, tab: TabId, provider: Option<&'static str>) {
        self.last.insert(ws, tab);
        self.last_provider = provider.or(self.last_provider);
    }

    /// `chip` waits for `tab`'s view, once per place in the code.
    pub(crate) fn chip_waits(&mut self, tab: TabId, chip: Attachment) {
        let waiting = self.chips.entry(tab).or_default();
        if attachable(waiting, &chip) {
            waiting.push(chip);
        }
    }

    pub(crate) fn take_chips(&mut self, tab: TabId) -> Vec<Attachment> {
        self.chips.remove(&tab).unwrap_or_default()
    }

    /// `tab` is a fork of `source` (named `name`): its `seed` waits for its view; `tip`: its tooltip's line.
    pub(crate) fn forked(
        &mut self,
        tab: TabId,
        source: TabId,
        tip: String,
        seed: ForkSeed,
        name: String,
    ) {
        self.origins.insert(tab, (source, tip));
        self.forks.insert(tab, (seed, name));
    }

    /// The seed, and its source's name.
    pub(crate) fn take_fork(&mut self, tab: TabId) -> Option<(ForkSeed, String)> {
        self.forks.remove(&tab)
    }

    pub(crate) fn fork_source(&self, tab: TabId) -> Option<TabId> {
        self.origins.get(&tab).map(|(source, _)| *source)
    }

    pub(crate) fn fork_tip(&self, tab: TabId) -> Option<&str> {
        self.origins.get(&tab).map(|(_, tip)| tip.as_str())
    }

    pub(crate) fn forks_of(&self, source: TabId) -> Vec<TabId> {
        let forks = self.origins.iter().filter(|(_, (of, _))| *of == source);
        forks.map(|(tab, _)| *tab).collect()
    }
}

/// Classic views (R13), the holder checks beside them, and sign-ins.
impl<S> AgentTabs<S> {
    pub(crate) fn classic_terminal(&self, tab: TabId) -> Option<(u64, Instant)> {
        self.classics.get(&tab).copied()
    }

    /// Terminal `session`, opened `at`, is `tab`'s classic view.
    pub(crate) fn note_classic(&mut self, tab: TabId, session: u64, at: Instant) {
        self.classics.insert(tab, (session, at));
    }

    /// `note_classic` from the saved tab: one noted this run stays.
    pub(crate) fn restore_classic(&mut self, tab: TabId, session: u64, at: Instant) {
        self.classics.entry(tab).or_insert((session, at));
    }

    /// Every tab's classic terminal.
    pub(crate) fn classic_terminals(&self) -> HashSet<u64> {
        self.classics
            .values()
            .map(|&(session, _)| session)
            .collect()
    }

    /// Terminal `session` closed: no tab's classic view any more.
    pub(crate) fn forget_classics_in(&mut self, session: u64) {
        self.classics.retain(|_, (s, _)| *s != session);
    }

    pub(crate) fn classic_starting(&self, tab: TabId) -> bool {
        self.classics_starting.contains(&tab)
    }

    /// False: it is opening already.
    pub(crate) fn start_classic(&mut self, tab: TabId) -> bool {
        self.classics_starting.insert(tab)
    }

    /// It opened, or won't.
    pub(crate) fn classic_started(&mut self, tab: TabId) {
        self.classics_starting.remove(&tab);
    }

    /// The sessions with a classic view from the Agents panel, each with its terminal (which may have gone).
    pub(crate) fn session_classics(&self) -> impl Iterator<Item = (&String, u64)> {
        self.session_classics.iter().map(|(id, &sid)| (id, sid))
    }

    pub(crate) fn note_session_classic(&mut self, id: String, terminal: u64) {
        self.session_classics.insert(id, terminal);
    }

    pub(crate) fn forget_session_classics_in(&mut self, terminal: u64) {
        self.session_classics.retain(|_, sid| *sid != terminal);
    }

    /// False: it is opening already.
    pub(crate) fn start_session_classic(&mut self, id: &str) -> bool {
        self.session_classics_starting.insert(id.to_string())
    }

    /// It opened, or won't.
    pub(crate) fn session_classic_started(&mut self, id: &str) {
        self.session_classics_starting.remove(id);
    }

    pub(crate) fn resume_checking(&self, tab: TabId) -> bool {
        self.resume_checks.contains(&tab)
    }

    /// False: a check runs already.
    pub(crate) fn start_resume_check(&mut self, tab: TabId) -> bool {
        self.resume_checks.insert(tab)
    }

    pub(crate) fn resume_checked(&mut self, tab: TabId) {
        self.resume_checks.remove(&tab);
    }

    pub(crate) fn sign_ins(&mut self) -> &mut SignInWaits {
        &mut self.sign_ins
    }
}

/// What the scenes set by hand.
#[cfg(feature = "ui-shots")]
impl<S> AgentTabs<S> {
    pub(crate) fn slots_mut(&mut self) -> impl Iterator<Item = &mut S> {
        self.slots.values_mut()
    }

    pub(crate) fn chips_waiting(&self) -> impl Iterator<Item = (TabId, usize)> {
        self.chips.iter().map(|(&tab, chips)| (tab, chips.len()))
    }

    pub(crate) fn forget_classic(&mut self, tab: TabId) {
        self.classics.remove(&tab);
    }
}

#[cfg(test)]
#[path = "agent_tabs_tests.rs"]
mod tests;
