//! The ports in the status bar (M11bc; on the left and always there since M11bo): how many TCP ports listen under fuxx,
//! `3 ports`, 0 too; a click opens the ports popover. Must not: look ports up (`ports_watch` does).

use gpui::{ClickEvent, Context, FontWeight, Window, prelude::*};

use super::left_end::{left_item, left_width};
use super::ports_rows::chip_text;
use super::text_width;
use crate::workspace::Workspace;
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

/// The item whole (`full` wide), and with its number alone (`count`): that never leaves the bar.
pub(super) fn forms(full: f32, count: f32) -> Vec<Form> {
    vec![Form::until(20, full), Form::stays(count)]
}

pub(super) fn item() -> StatusItem<Workspace> {
    StatusItem {
        piece,
        popover: Some(Popover {
            is_open: |w| w.ports.open(),
            close: |w| w.ports.set_open(false),
        }),
    }
}

fn piece(
    workspace: &mut Workspace,
    window: &mut Window,
    _: &mut Context<Workspace>,
) -> Option<StatusPiece<Workspace>> {
    let count = workspace.ports.count();
    // Nothing read yet: its icon alone, since 0 isn't known.
    let words = [chip_text(count), count.map(|n| n.to_string())];
    let wide = |words: &Option<String>| {
        let words = words.as_deref().unwrap_or_default();
        left_width(text_width(words, FontWeight::NORMAL, true, window))
    };
    Some(StatusPiece {
        side: Side::Left,
        forms: forms(wide(&words[0]), wide(&words[1])),
        draw: Box::new(move |workspace, form, window, cx| {
            let words = words[form].clone();
            workspace
                .render_ports_item(words, window, cx)
                .into_any_element()
        }),
    })
}

impl Workspace {
    fn render_ports_item(
        &self,
        words: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ui = cx.theme().ui();
        let (open, at) = (self.ports.open(), self.ports.chip_at.clone());
        left_item("status-ports", Icon::EthernetPort, words, open, at, ui)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.toggle_ports(window, cx);
            }))
            .when(open, |d| {
                let window_h = f32::from(window.viewport_size().height);
                d.child(self.ports_popover(ui, window_h, cx))
            })
    }
}
