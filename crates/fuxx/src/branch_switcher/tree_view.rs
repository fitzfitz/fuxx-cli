//! The step that opens a branch in a worktree, as it is drawn: where it starts, its folder, and what opens in it.
//!
//! Must not: run git, or decide what an answer does.

use std::path::Path;

use fuxx_base::paths::{home, home_relative};
use fuxx_ui::components::panel_edge::washes;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{ClickEvent, Context, Div, IntoElement, div, prelude::*, px};

use super::BranchSwitcher;
use super::step_view::{CANCEL, Look, Yes, step, sub, title};
use super::subject::Subject;
use super::tree::Tree;

const LABEL: f32 = 86.0;

/// A field's words, and what it is.
fn field(label: &'static str, what: impl IntoElement, ui: &UiColors) -> Div {
    let label = div()
        .flex_none()
        .w(px(LABEL))
        .text_color(hsla(ui.text_dim))
        .child(label);
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(label)
        .child(div().flex_1().min_w(px(0.0)).child(what))
}

impl BranchSwitcher {
    /// The folder as it is told: from the project's own, else from your home.
    pub(super) fn folder_words(&self, at: &Path) -> String {
        let main = self.project().map(|(_, main)| main);
        let main = main.or_else(|| self.snapshot.as_ref().map(|s| s.root.clone()));
        let within = main.and_then(|main| at.strip_prefix(main).ok().map(Path::to_path_buf));
        match within {
            Some(within) if !within.as_os_str().is_empty() => within.display().to_string(),
            _ => home_relative(at, home().as_deref()),
        }
    }

    pub(super) fn tree_view(&self, tree: &Tree, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none() && self.opening.is_none();
        let now = self.rows.first().map(|row| row.label.clone());
        let own = format!(
            "Its own folder. This one stays on {}.",
            now.unwrap_or_default()
        );
        let from = match &tree.subject {
            Subject::New { from, .. } => Some(from.name().to_string()),
            Subject::There(_) => None,
        };
        let from = from.map(|from| field("Starts from", div().truncate().child(from), ui));
        let folder = div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_start()
            .child(self.folder_words(&tree.at));
        let w = washes(ui);
        let who = self
            .offers
            .all
            .iter()
            .enumerate()
            .map(|(i, (opens, name))| {
                let (opens, on) = (*opens, *opens == tree.opens);
                div()
                    .id(("branch-opens", i))
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(px(30.0))
                    .px(px(11.0))
                    .rounded(px(8.0))
                    .text_size(px(text::UI))
                    .text_color(hsla(if on { ui.text } else { ui.text_dim }))
                    .bg(if on {
                        hsla(ui.accent).opacity(0.17)
                    } else {
                        w.soft
                    })
                    .when(idle, |d| {
                        d.cursor_pointer().on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.open_it_with(opens, cx),
                        ))
                    })
                    .child(name.clone())
            });
        let who = div().flex().flex_wrap().gap(px(6.0)).children(who);
        let fields = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .mt(px(18.0))
            .children(from)
            .child(field("Folder", folder, ui))
            .child(field("Open with", who, ui));
        let yes = Yes {
            label: "Open",
            keys: "\u{21b5}",
            look: Look::Go,
            enabled: idle,
        };
        // The worktree goes on without the popup.
        let no = if self.opening.is_some() {
            "Close"
        } else {
            CANCEL
        };
        step()
            .child(title(format!("Open {} in a worktree", tree.subject.name())))
            .when(!tree.there, |d| d.child(sub(own, ui)))
            .child(fields)
            .children(self.step_note(ui))
            .child(self.answers(no, yes, ui, cx))
    }
}
