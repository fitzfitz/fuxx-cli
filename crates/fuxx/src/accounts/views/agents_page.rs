//! Settings → Agents (M11aw, note 97): each agent's accounts — System first — with their status, the active one
//! marked; Use, Log in, Rename and Remove (which asks first); and Add account, one button per way the agent signs in.
//! A sign-in is asked of the Workspace (`SignInAsk`), which opens it in a terminal tab.

use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::accounts::{self, AccountId, AccountRow, RemoveAsk, Shown, SignInAsk, Store};
use crate::appearance::Appearance;
use crate::name_input::{NameInput, NameInputEvent};
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;

/// What Remove says it does before you say yes.
const REMOVE_SAYS: &str = "Signs it out and deletes its folder.";
/// Under an agent that keeps one login (agy, note 97).
const ONE_LOGIN: &str = "It keeps one login: your own, as in a terminal.";

type OnAsk = Rc<dyn Fn(SignInAsk, &mut Window, &mut App)>;

/// The account being renamed: its field and what saves it.
struct Renaming {
    agent: String,
    id: AccountId,
    input: Entity<NameInput>,
    _save: Subscription,
}

pub(crate) struct AgentsPage {
    on_ask: OnAsk,
    asking: RemoveAsk,
    renaming: Option<Renaming>,
    _store: Option<Subscription>,
}

impl AgentsPage {
    /// The page; `on_ask` opens a sign-in (the Workspace's).
    pub(crate) fn new(
        on_ask: impl Fn(SignInAsk, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = cx.try_global::<Store>().is_some().then(|| {
            cx.observe_global::<Store>(|_, cx| {
                check(false, cx);
                cx.notify();
            })
        });
        // Opened: every status read again (a login may have changed in a terminal since).
        check(true, cx);
        AgentsPage {
            on_ask: Rc::new(on_ask),
            asking: RemoveAsk::default(),
            renaming: None,
            _store: store,
        }
    }

    /// For the UI screenshots: Remove's question open on `agent`'s account `id`.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_ask_remove(&mut self, agent: &str, id: &AccountId) {
        self.asking.ask(agent, id);
    }

    fn start_rename(
        &mut self,
        agent: &str,
        row: &AccountRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| NameInput::new(row.label.clone(), window, cx));
        input.update(cx, |i, _| i.select_all());
        let (who, id) = (agent.to_string(), row.id.clone());
        let save = cx.subscribe(&input, move |this, _, event: &NameInputEvent, cx| {
            if let NameInputEvent::Confirm(text) = event
                && !text.is_empty()
                && cx.try_global::<Store>().is_some()
            {
                let renamed = cx
                    .global_mut::<Store>()
                    .change(|a| a.rename(&who, &id, text));
                if let Err(e) = renamed {
                    eprintln!("fuxx: accounts: {e}");
                }
            }
            this.renaming = None;
            cx.notify();
        });
        gpui::Focusable::focus_handle(input.read(cx), cx).focus(window, cx);
        self.renaming = Some(Renaming {
            agent: agent.to_string(),
            id: row.id.clone(),
            input,
            _save: save,
        });
        cx.notify();
    }

    /// One account's row: its name (or its rename field) and status, then its buttons — or Remove's question.
    fn row(&self, agent: &'static str, row: AccountRow, ui: UiColors, cx: &Context<Self>) -> Div {
        let key = format!("{agent}-{}", row.id.as_str());
        let renaming = self
            .renaming
            .as_ref()
            .filter(|r| r.agent == agent && r.id == row.id);
        let name = match renaming {
            Some(r) => div().w(px(200.0)).child(r.input.clone()),
            None => div().text_size(px(14.0)).child(row.label.clone()),
        };
        let words = div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(name)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_dim))
                    .child(row.status.clone()),
            );
        let id = row.id.clone();
        let mut buttons = div().flex().flex_wrap().items_center().gap(px(6.0));
        if self.asking.is_asking(agent, &id) {
            let yes = id.clone();
            buttons = buttons
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(hsla(ui.text_dim))
                        .child(REMOVE_SAYS),
                )
                .child(
                    action(
                        "Remove".into(),
                        true,
                        format!("remove-yes-{key}").into(),
                        ui,
                    )
                    .text_color(hsla(ui.ring_waiting))
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if this.asking.confirm(agent, &yes) {
                                accounts::remove(agent, &yes, cx);
                            }
                            cx.notify();
                        },
                    )),
                )
                .child(
                    action("Cancel".into(), true, format!("remove-no-{key}").into(), ui).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.asking.cancel();
                            cx.notify();
                        }),
                    ),
                );
            return row_box(words, buttons);
        }
        if row.active {
            buttons = buttons.child(
                div()
                    .px(px(8.0))
                    .text_size(px(12.0))
                    .text_color(hsla(ui.accent))
                    .child("Active"),
            );
        } else {
            let to = id.clone();
            buttons = buttons.child(
                action("Use".into(), true, format!("use-{key}").into(), ui).on_click(
                    move |_: &ClickEvent, _, cx: &mut App| accounts::switch(agent, &to, cx),
                ),
            );
        }
        if row.logged_out && !accounts::sign_ins(agent).is_empty() {
            let (on_ask, account) = (self.on_ask.clone(), id.clone());
            buttons = buttons.child(
                action("Log in".into(), true, format!("log-in-{key}").into(), ui).on_click(
                    move |_: &ClickEvent, window, cx: &mut App| {
                        on_ask(
                            SignInAsk::LogIn {
                                agent: agent.to_string(),
                                account: account.clone(),
                                way: 0,
                            },
                            window,
                            cx,
                        )
                    },
                ),
            );
        }
        if !id.is_system() {
            let shown = row.clone();
            buttons = buttons
                .child(
                    action("Rename".into(), true, format!("rename-{key}").into(), ui).on_click(
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.start_rename(agent, &shown, window, cx)
                        }),
                    ),
                )
                .child(
                    action("Remove".into(), true, format!("remove-{key}").into(), ui).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.asking.ask(agent, &id);
                            cx.notify();
                        }),
                    ),
                );
        }
        row_box(words, buttons)
    }

    /// One agent's block: its name, its accounts, and Add account (one button per way it signs in) or why it keeps one.
    fn agent_block(
        &self,
        agent: &'static str,
        label: &'static str,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let list = cx
            .try_global::<Store>()
            .map(|store| accounts::rows(store.accounts(), agent, |id| store.shown(agent, id)))
            .unwrap_or_else(|| accounts::rows(&Default::default(), agent, |_| Shown::NotChecked));
        let mut add = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .px(px(16.0))
            .py(px(10.0));
        if accounts::can_add(agent) {
            for (way, sign_in) in accounts::sign_ins(agent).iter().enumerate() {
                let on_ask = self.on_ask.clone();
                add = add.child(
                    action(
                        format!("Add account: {}", sign_in.label),
                        true,
                        format!("add-{agent}-{way}").into(),
                        ui,
                    )
                    .on_click(move |_: &ClickEvent, window, cx: &mut App| {
                        on_ask(
                            SignInAsk::Add {
                                agent: agent.to_string(),
                                way,
                            },
                            window,
                            cx,
                        )
                    }),
                );
            }
        } else {
            add = add.child(quiet(ONE_LOGIN, ui));
        }
        let note = accounts::account_note(agent)
            .filter(|_| accounts::can_add(agent))
            .map(|note| div().px(px(16.0)).pb(px(10.0)).child(quiet(note, ui)));
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(16.0))
                    .pt(px(12.0))
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_faint))
                    .child(label.to_uppercase()),
            )
            .children(list.into_iter().map(|row| self.row(agent, row, ui, cx)))
            .child(add)
            .children(note)
    }
}

impl Render for AgentsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.global::<Appearance>().theme.ui();
        // What last went wrong (a failed Remove, Rename, sign-in folder; a file fuxx can't read).
        let problem = cx.try_global::<Store>().and_then(Store::problem).map(|p| {
            div()
                .px(px(16.0))
                .py(px(10.0))
                .text_size(px(12.0))
                .text_color(hsla(ui.ring_waiting))
                .child(p.to_string())
        });
        div().flex().flex_col().children(problem).children(
            fuxx_agent::providers::acp::account_agents()
                .into_iter()
                .enumerate()
                .map(|(i, (agent, label))| {
                    self.agent_block(agent, label, ui, cx)
                        .when(i > 0, |b| b.border_t_1().border_color(hsla(ui.divider)))
                }),
        )
    }
}

/// A row: the words at the left, the buttons at the right (under them when narrow). Settings → Agents' sessions rows
/// too (M11az).
pub(crate) fn row_box(words: Div, buttons: Div) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .px(px(16.0))
        .py(px(8.0))
        .child(words)
        .child(buttons)
}

/// A quiet line under an agent's accounts (and in its sessions' rows).
pub(crate) fn quiet(text: impl Into<gpui::SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(12.0))
        .text_color(hsla(ui.text_dim))
        .child(text.into())
}

/// Reads the status of each account again (`all`: the page opened), else of each not checked yet (a new account).
fn check(all: bool, cx: &mut App) {
    let Some(store) = cx.try_global::<Store>() else {
        return;
    };
    let unread: Vec<(&'static str, AccountId)> = fuxx_agent::providers::acp::account_agents()
        .into_iter()
        .flat_map(|(agent, _)| {
            std::iter::once(AccountId::system())
                .chain(store.accounts().of(agent).map(|a| a.id.clone()))
                .filter(|id| all || store.shown(agent, id) == Shown::NotChecked)
                .map(move |id| (agent, id))
                .collect::<Vec<_>>()
        })
        .collect();
    for (agent, id) in unread {
        accounts::refresh(agent, &id, cx);
    }
}
