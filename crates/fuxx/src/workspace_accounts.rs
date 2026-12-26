//! Signing in from fuxx's screens (M11aw, note 97): the Agents page's Add account and Log in, the Welcome card's Log
//! in and an agent tab's Log in each open a terminal tab running the agent's own sign-in; when it ends, the account's
//! status is read again, and a tab that waited on it sends its message again.

use crate::agent_tab::layout::AgentLayout;
use crate::preferences_overlay::PreferencesOverlay;
use gpui::{Context, Window};

use crate::accounts::{self, AccountId, Store};
use crate::workspace::{At, Workspace};
use fuxx_workspace::model::TabId;

/// A tab's Log in when its account was removed (Settings → Agents) while it ran.
const REMOVED: &str = "This tab's account was removed in Settings \u{2192} Agents: open a new tab to use another one.";

/// `agent`'s name on screen (`Claude`), else its own.
fn agent_label(agent: &str) -> &str {
    fuxx_agent::providers::acp::account_agents()
        .into_iter()
        .find(|(name, _)| *name == agent)
        .map_or(agent, |(_, label)| label)
}

impl Workspace {
    /// Opens a terminal tab in the focused pane running `command` (the agent's sign-in, program first) for `agent`'s
    /// account `account`, pointed at its folder (made now, `0700`); `tab`: the agent tab whose Log in it is.
    pub(crate) fn open_sign_in(
        &mut self,
        agent: &str,
        account: AccountId,
        command: Vec<String>,
        tab: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = cx.try_global::<Store>() else {
            return;
        };
        if !accounts::can_sign_in(store.accounts(), agent, &account) {
            if let Some(slot) = tab.and_then(|t| self.agents.slot(t)) {
                let notice = REMOVED.to_string();
                slot.view.update(cx, |view, cx| view.notice(notice, cx));
            }
            return;
        }
        let folder = if account.is_system() {
            None
        } else {
            match accounts::prepare_folder(store.root(), agent, &account) {
                Ok(folder) => Some(folder),
                Err(e) => {
                    let what = format!("Couldn't make the account's folder: {e}");
                    cx.global_mut::<Store>().report(what);
                    return;
                }
            }
        };
        let label = store
            .accounts()
            .get(agent, &account)
            .map_or(accounts::SYSTEM, |a| a.label.as_str());
        let title = format!("{} \u{2014} {label}", agent_label(agent));
        let home = fuxx_base::paths::home().unwrap_or_default();
        let launch = accounts::sign_in_launch(agent, &command, folder.as_deref(), &title, &home);
        let at = self.model.focused_pane().map_or(At::New, At::Tab);
        let wait = accounts::Wait {
            agent: agent.to_string(),
            account,
            tab,
        };
        let opened: crate::workspace::Opened = Box::new(move |this, opened, _, _| {
            if let Some(session) = opened {
                this.agents.sign_ins().opened(session, wait);
            }
        });
        self.open_session_then(launch, at, Some(opened), window, cx);
    }

    /// The Agents page's Add account: a new account of `agent` (named `Account N`, rename it after), and its sign-in
    /// the agent's way `way`.
    pub(crate) fn add_account(
        &mut self,
        agent: &str,
        way: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sign_in) = accounts::sign_ins(agent).get(way) else {
            return;
        };
        let command = sign_in.command.iter().map(|w| w.to_string()).collect();
        if cx.try_global::<Store>().is_none() {
            return;
        }
        let added = cx.global_mut::<Store>().change(|list| {
            let label = accounts::next_label(list, agent);
            list.add(agent, &label)
        });
        match added {
            Ok(account) => self.open_sign_in(agent, account.id, command, None, window, cx),
            Err(e) => eprintln!("fuxx: accounts: {e}"),
        }
    }

    /// Log in (the Agents page's logged-out row, `way` of the agent's sign-ins; the Welcome card's, its usual one) on
    /// `agent`'s account `account`.
    pub(crate) fn log_in_account(
        &mut self,
        agent: &str,
        account: AccountId,
        way: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(sign_in) = accounts::sign_ins(agent).get(way) {
            let command = sign_in.command.iter().map(|w| w.to_string()).collect();
            self.open_sign_in(agent, account, command, None, window, cx);
        }
    }

    /// The Welcome card's Log in: `agent`'s active account, its usual sign-in.
    pub(crate) fn log_in_active(
        &mut self,
        agent: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = cx.try_global::<Store>() else {
            return;
        };
        let account = store.accounts().active_for(agent);
        self.log_in_account(agent, account, 0, window, cx);
    }

    /// A screen's sign-in (the Agents page's Add account and Log in).
    pub(crate) fn sign_in_asked(
        &mut self,
        ask: accounts::SignInAsk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The terminal tab opens behind the panel: it goes, so you see the sign-in.
        if self.overlay.take::<PreferencesOverlay>().is_some() {
            cx.notify();
        }
        match ask {
            accounts::SignInAsk::Add { agent, way } => self.add_account(&agent, way, window, cx),
            accounts::SignInAsk::LogIn {
                agent,
                account,
                way,
            } => self.log_in_account(&agent, account, way, window, cx),
        }
    }

    /// Agent tab `tab`'s Log in: the login the agent `offered` (else its own) on the tab's account; the tab sends its
    /// message again once that reads logged in.
    pub(crate) fn log_in_tab(
        &mut self,
        tab: TabId,
        offered: &[Vec<String>],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let agent = (self
            .model
            .data_of::<crate::agent_tab::tab_item::AgentData>(tab))
        .and_then(|a| fuxx_agent::providers::by_name(&a.provider))
        .map(|p| p.info().name);
        let Some(agent) = agent else {
            return;
        };
        let account = self
            .model
            .agent_account(tab)
            .unwrap_or_else(AccountId::system);
        if let Some(command) = accounts::login_command(agent, offered) {
            self.open_sign_in(agent, account, command, Some(tab), window, cx);
        }
    }

    /// Session `session` goes without having ended by itself (closed by hand): a sign-in it ran is no longer waited on,
    /// and its account's status is read again; nothing is sent again (the sign-in may not have finished).
    pub(crate) fn sign_in_closed(&mut self, session: u64, cx: &mut Context<Self>) {
        if let Some(wait) = self.agents.sign_ins().ended(session) {
            accounts::refresh(&wait.agent, &wait.account, cx);
        }
    }

    /// Terminal session `session` ended: if it was a sign-in, its account's status is read again, and the agent tab
    /// that waited on it sends its message again unless the account still reads logged out.
    pub(crate) fn sign_in_ended(&mut self, session: u64, cx: &mut Context<Self>) {
        let Some(wait) = self.agents.sign_ins().ended(session) else {
            return;
        };
        let status = accounts::probe(&wait.agent, &wait.account, cx);
        cx.spawn(async move |this, cx| {
            let status = status.await;
            let Some(tab) = accounts::retry_tab(&wait, &status) else {
                return;
            };
            this.update(cx, |workspace, cx| {
                if let Some(slot) = workspace.agents.slot(tab) {
                    slot.view.update(cx, |t, cx| t.retry_after_login(cx));
                }
            })
            .ok();
        })
        .detach();
    }
}
