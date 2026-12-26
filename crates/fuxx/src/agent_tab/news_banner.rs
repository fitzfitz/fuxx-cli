//! The banner over the box while the tab's own list has a model that is news (M11bk): one is picked from it (Use it), more
//! are shown in the model menu (See models). What is news is `agent_updates`'; Use it, See models and × clear it in every
//! tab.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use super::card_parts::slim_button;
use super::rows::centred;
use super::{AgentTab, Colors};
use crate::agent_box::{AREA_X, BoxMenu};
use crate::agent_catalog::{Catalogs, Lookup};
use crate::agent_updates::news;
use fuxx_agent::providers::Catalog;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;

impl AgentTab {
    /// The list its model menu has, once read.
    fn own_list<'a>(&self, cx: &'a App) -> Option<&'a Catalog> {
        let provider = self.provider?;
        let lists = cx.try_global::<Catalogs>()?;
        match lists.catalog(&provider.catalog_key(), &self.start.cwd)? {
            Lookup::Ready(list) => Some(list),
            _ => None,
        }
    }

    /// The ids of the models its menu marks "New".
    pub(crate) fn new_models(&self, cx: &App) -> Vec<String> {
        let fresh = self
            .provider
            .zip(self.own_list(cx))
            .map(|(provider, list)| news::fresh(provider, list, cx));
        let ids = fresh.into_iter().flatten().map(|m| m.id.clone());
        ids.chain(self.news_marks.iter().cloned()).collect()
    }

    /// The model at `ix` in its list (none: every one that is new there) isn't news any more, in any tab.
    pub(crate) fn not_new_any_more(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        let Some((provider, list)) = self.provider.zip(self.own_list(cx)) else {
            return;
        };
        let models: Vec<_> = match ix {
            Some(ix) => list.models.get(ix).into_iter().cloned().collect(),
            None => news::fresh(provider, list, cx)
                .into_iter()
                .cloned()
                .collect(),
        };
        news::clear(provider, &models, cx);
    }

    /// The banner; none while nothing in its own list is new.
    pub(super) fn news_banner(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (provider, list) = self.provider.zip(self.own_list(cx))?;
        let banner = news::banner(self.label(), &news::fresh(provider, list, cx), list)?;
        let one = banner.one;
        let words = if one.is_some() {
            "Use it"
        } else {
            "See models"
        };
        let act = slim_button("news-act", words, true, c).on_click(cx.listener(
            move |this, _, window, cx| match one {
                Some(ix) => this.pick_model(ix, window, cx),
                None => this.see_new_models(cx),
            },
        ));
        let (ink, hover) = (c.text, c.panel_hover);
        let close = div()
            .id("news-close")
            .flex_none()
            .size(px(24.))
            .rounded(px(crate::agent_chat::chat::R_CHIP))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(14.))
            .text_color(hsla(c.dim))
            .hover(move |s| s.bg(hsla(hover)).text_color(hsla(ink)))
            .on_click(cx.listener(|this, _, _, cx| this.not_new_any_more(None, cx)))
            .child("\u{d7}");
        let row = div()
            .w_full()
            .pl(px(12.))
            .pr(px(6.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(crate::agent_chat::chat::R_BUBBLE))
            .border_1()
            .border_color(hsla(c.panel_border))
            .bg(hsla(c.panel))
            .text_size(px(text::META))
            .text_color(hsla(c.panel_text))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(banner.words)),
            )
            .child(self.marked("news-act", act))
            .child(self.marked("news-close", close));
        Some(
            centred(row)
                .flex_none()
                .px(px(AREA_X))
                .pb(px(8.))
                .into_any_element(),
        )
    }

    /// See models: the model menu opens with them marked; they aren't news any more.
    pub(crate) fn see_new_models(&mut self, cx: &mut Context<Self>) {
        self.news_marks = self.new_models(cx);
        self.not_new_any_more(None, cx);
        self.open_menu(BoxMenu::Model { efforts_of: None }, cx);
    }
}
