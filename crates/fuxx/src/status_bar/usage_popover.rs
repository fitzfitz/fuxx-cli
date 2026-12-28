//! The usage popover (M11ap): the strip's list of agents, and the hovered agent's limits beside it. Must not: read usage
//! (`agent_catalog` keeps it), or decide when it opens (`usage_item`).

use fuxx_ui::components::popup::{self, Placement};
use gpui::{
    AnyElement, AnyView, ClickEvent, Context, FontWeight, MouseDownEvent, SharedString, div,
    prelude::*, px,
};

use crate::workspace::Workspace;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::ActiveTheme;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

impl Workspace {
    /// The usage popover (M11ap; Orca-style since 2026-11-22): above the strip, its right edge on
    /// the strip's. A short list — "Usage", when it was last read and a refresh (turning while a
    /// read runs), then a row per agent: its logo, name, a small bar and the tightest limit's
    /// percent and reset. Hovering a row shows that agent's limits beside the list, in the box
    /// panel's rows. It closes as the pointer leaves it and the strip, on Esc, or a press outside.
    pub(super) fn usage_popover(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        use crate::agent_catalog::{Catalogs, Lookup};
        use crate::usage_strip::StripValue;
        use crate::usage_view::UsageInk;
        use fuxx_ui::icons::{Icon, icon};
        use gpui::{Animation, AnimationExt, Transformation, percentage, point};
        let theme = *cx.theme();
        let ink = UsageInk::of(&theme);
        let catalogs = cx.try_global::<Catalogs>();
        let now_unix = fuxx_base::clock::now_unix() as i64;
        let offset = fuxx_base::clock::utc_offset(now_unix as u64 * 1000);
        let agents = crate::usage_strip::strip_agents(catalogs, now_unix);
        let reading = agents.iter().any(|a| {
            catalogs.is_some_and(|c| matches!(c.usage_last(a.name), Some(Lookup::Loading)))
        });
        let updated = agents
            .iter()
            .filter_map(|a| catalogs.and_then(|c| c.usage_ready_at(a.name)))
            .max()
            .map(|at| {
                let ago = std::time::Instant::now()
                    .saturating_duration_since(at)
                    .as_secs();
                if ago < 60 {
                    "Updated just now".to_string()
                } else {
                    format!("Updated {}m ago", ago / 60)
                }
            });
        let spin = icon(Icon::Reload, px(14.), hsla(ui.text_dim));
        let refresh_icon: AnyElement = if reading {
            spin.with_animation(
                "usage-refresh-spin",
                Animation::new(std::time::Duration::from_millis(800)).repeat(),
                |svg, t| svg.with_transformation(Transformation::rotate(percentage(t))),
            )
            .into_any_element()
        } else {
            spin.into_any_element()
        };
        // A light hover, as the menus' (the lead designer's review, 2026-11-22: `panel_hover`
        // was much heavier in Latte, against "one light").
        let hover = fuxx_ui::theme::mix(ui.panel, theme.foreground, 0.04);
        let header = div()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(hsla(ui.text))
                    .child("Usage"),
            )
            .children(updated.map(|u| {
                div()
                    .text_size(px(fuxx_ui::theme::tokens::text::META))
                    .text_color(hsla(ui.text_dim))
                    .child(u)
            }))
            .child(div().flex_1())
            .child(
                div()
                    .id("usage-refresh")
                    .size(px(22.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!reading, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hsla(hover)))
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                let home = fuxx_base::paths::home().unwrap_or_default();
                                for &p in fuxx_agent::providers::all() {
                                    crate::agent_catalog::load_usage(p, home.clone(), cx);
                                }
                            }))
                    })
                    .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip("Refresh usage".into())).into() })
                    .child(refresh_icon),
            );
        // A row per agent: the tightest limit at a glance; hovering it shows the detail.
        self.usage_item.rows_at.borrow_mut().clear();
        let rows: Vec<AnyElement> = agents
            .iter()
            .map(|agent| {
                let name = agent.name;
                let (pct, reset, used) = match agent.value {
                    StripValue::Used { used, reset_in } => (
                        format!("{used}%"),
                        reset_in.map(crate::usage_strip::short_reset),
                        Some(used),
                    ),
                    StripValue::Reading => ("\u{2026}".into(), None, None),
                };
                let (bar, pct_ink) = used.map_or((ink.bar_ok, ui.text_dim), |u| ink.band(u));
                let shown = self.usage_item.detail == Some(name);
                let at = self.usage_item.rows_at.clone();
                let measure = gpui::canvas(
                    move |b, _, _| at.borrow_mut().push((name, b)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full();
                div()
                    .id(SharedString::from(format!("usage-row-{name}")))
                    .relative()
                    .h(px(32.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .font_features(tabular())
                    .when(shown, |d| d.bg(hsla(hover)))
                    .hover(move |s| s.bg(hsla(hover)))
                    .child(measure)
                    .children(
                        agent
                            .logo
                            .and_then(|l| crate::logos::image(l, 14., cx))
                            .map(|img| gpui::img(img).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(hsla(ui.text))
                            .child(agent.label),
                    )
                    .children(reset.map(|r| {
                        div()
                            .text_size(px(fuxx_ui::theme::tokens::text::META))
                            .text_color(hsla(ui.text_dim))
                            .child(r)
                    }))
                    .children(used.map(|u| {
                        div()
                            .w(px(40.))
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(hsla(ink.track))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(f32::from(u.min(100)) / 100.))
                                    .rounded(px(2.))
                                    .bg(hsla(bar)),
                            )
                    }))
                    .child(
                        div()
                            .min_w(px(36.))
                            .flex()
                            .justify_end()
                            .text_color(hsla(pct_ink))
                            .child(pct),
                    )
                    .child(icon(Icon::ChevronRight, px(12.), hsla(ui.text_dim)))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered && this.usage_item.detail != Some(name) {
                            this.usage_item.detail = Some(name);
                            cx.notify();
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        let list = fuxx_ui::components::overlay_panel::shell(&ui, crate::agent_box::USAGE_WIDTH)
            .id("usage-popover")
            .p(px(4.))
            .gap(px(0.))
            .child(header)
            .children(rows);
        // The hovered agent's limits beside the list.
        let detail = self
            .usage_item
            .detail
            .and_then(|name| agents.iter().find(|a| a.name == name))
            .map(|agent| {
                let failed = catalogs
                    .is_some_and(|c| matches!(c.usage_last(agent.name), Some(Lookup::Failed(_))));
                let header = div()
                    .h(px(28.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        agent
                            .logo
                            .and_then(|l| crate::logos::image(l, 14., cx))
                            .map(|img| gpui::img(img).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(hsla(ui.text))
                            .child(agent.label),
                    )
                    .when(failed, |d| {
                        d.child(
                            div()
                                .text_size(px(fuxx_ui::theme::tokens::text::META))
                                .text_color(hsla(ui.text_dim))
                                .child("Couldn't refresh"),
                        )
                    })
                    .into_any_element();
                // Its accounts under its name, to switch the active one (M11aw).
                let header = div()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(crate::accounts::popover_row(agent.name, &ui, cx))
                    .into_any_element();
                // The agent box's usage panel, with the agent's name over it (one look: your
                // words, 2026-11-22, "why can't we just reuse it").
                let rows =
                    crate::usage_view::agent_rows(agent.name, None, catalogs, now_unix, offset);
                let items = crate::usage_view::limit_items(rows, &ui, &ink, |_, row| {
                    row.into_any_element()
                });
                crate::usage_view::limits_panel("usage-detail-body", Some(header), items, &ui)
                    .id("usage-detail")
            });
        // The panels' box blocks the mouse, not each panel: a panel that did would hide the
        // pointer from this box's hover, and the popover closed under a resting pointer (your
        // report, 2026-11-22).
        let panels = div()
            .id("usage-panels")
            .occlude()
            .flex()
            .items_end()
            .gap(px(6.))
            .children(detail)
            .child(list)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.usage_hovered(None, Some(*hovered), cx)
            }))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                // A press on the strip is its own, not "outside".
                if !popup::outside(event.position, &[this.usage_item.strip_at.get()]) {
                    return;
                }
                this.usage_item.hover.close();
                this.usage_item.detail = None;
                cx.notify();
            }));
        div()
            .absolute()
            .top_0()
            .right_0()
            .child(popup::placed(
                Placement::here()
                    .anchor(gpui::Anchor::BottomRight)
                    .offset(point(px(0.), px(-6.)))
                    .snap(px(8.))
                    .over(),
                panels,
            ))
            .into_any_element()
    }
}
