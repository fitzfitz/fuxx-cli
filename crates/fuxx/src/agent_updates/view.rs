//! Settings → Agents → Updates: a row per installed agent, and Check now. Draws the global; a press asks it.

use super::{AgentRow, AgentUpdates, By, Doing, Why, check, update};
use crate::accounts::{quiet, row_box};
use crate::preferences_plugins::action;
use fuxx_agent::updates::Done;
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use gpui::prelude::FluentBuilder;
use gpui::{
    ClickEvent, Context, Div, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Subscription, Window, div, px,
};

pub(crate) struct UpdatesGroup {
    _updates: Option<Subscription>,
}

impl UpdatesGroup {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let known = cx.try_global::<AgentUpdates>().is_some();
        UpdatesGroup {
            _updates: known.then(|| cx.observe_global::<AgentUpdates>(|_, cx| cx.notify())),
        }
    }

    fn row(&self, row: &AgentRow, ui: UiColors) -> Div {
        let failed = matches!(
            row.doing,
            Doing::Ended(Done::Failed(_) | Done::PutBack { .. })
        );
        let words = div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(14.0)).child(row.updates.label))
            .child(quiet(row.words(), ui).when(failed, |d| d.text_color(hsla(ui.ring_waiting))));
        let button = row.button().map(|word| {
            let id = format!("update-{}", row.agent);
            let agent = row.agent;
            action(word.into(), true, id.into(), ui)
                .on_click(move |_: &ClickEvent, _, cx| update(agent, By::You, cx))
        });
        row_box(words, div().flex_none().children(button))
    }
}

impl Render for UpdatesGroup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let updates = cx.try_global::<AgentUpdates>();
        let rows = updates.map(AgentUpdates::rows).unwrap_or_default();
        let checking = rows.iter().any(|r| r.doing == Doing::Checking);
        let looking = checking || updates.is_some_and(AgentUpdates::first_look);
        let none = rows.is_empty().then(|| {
            let said = if looking {
                "Checking\u{2026}"
            } else {
                "None of the agents fuxx updates is installed."
            };
            quiet(said, ui).px(px(16.0)).py(px(8.0))
        });
        let check_now = action("Check now".into(), !looking, "check-agents".into(), ui)
            .when(!looking, |b| {
                b.on_click(|_: &ClickEvent, _, cx| check(Why::Asked, cx))
            });
        div()
            .flex()
            .flex_col()
            .py(px(4.0))
            .children(none)
            .children(rows.iter().map(|row| self.row(row, ui)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .px(px(16.0))
                    .py(px(8.0))
                    .child(check_now),
            )
    }
}
