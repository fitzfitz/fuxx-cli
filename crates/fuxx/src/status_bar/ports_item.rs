//! The ports chip in the status bar (M11bc): every TCP port listening under fuxx, `:3000` or `3 ports`; a click opens the
//! ports popover. Must not: look ports up (`ports_watch` does).

use gpui::{
    ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Window, div, prelude::*, px,
};

use super::ports_rows::chip_text;
use super::{CHIP, CHIP_PAD, CHIP_RADIUS, text_width};
use crate::workspace::Workspace;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::{ActiveTheme, hsla};
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

/// The ports chip's icon, and the space between it and the words (M11bc).
pub const PORT_ICON: f32 = 12.0;
pub const PORT_GAP: f32 = 4.0;

/// The chip whole (`full` wide), with its count alone (`count`), and gone; `pinned`: its popover hangs from it, so it stays.
pub(super) fn forms(full: f32, count: f32, pinned: bool) -> Vec<Form> {
    vec![
        Form::until(20, full),
        if pinned {
            Form::stays(count)
        } else {
            Form::until(80, count)
        },
        Form::gone(),
    ]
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
    let ports = &workspace.ports;
    let full = chip_text(ports.rows(), ports.open())?;
    let words = [full, ports.rows().len().to_string()];
    let chip = |words: &str| {
        let words = text_width(words, FontWeight::NORMAL, true, window);
        CHIP_PAD + PORT_ICON + PORT_GAP + words + CHIP_PAD
    };
    Some(StatusPiece {
        side: Side::Right,
        forms: forms(chip(&words[0]), chip(&words[1]), ports.open()),
        draw: Box::new(move |workspace, form, window, cx| {
            let words = words.get(form).cloned().unwrap_or_default();
            workspace
                .render_ports_chip(words, window, cx)
                .into_any_element()
        }),
    })
}

impl Workspace {
    fn render_ports_chip(
        &self,
        words: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ui = cx.theme().ui();
        div()
            .id("status-ports")
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(PORT_GAP))
            .h(px(CHIP))
            .px(px(CHIP_PAD))
            .rounded(px(CHIP_RADIUS))
            .bg(hsla(ui.row_hover))
            .font_features(tabular())
            .text_color(hsla(ui.text_dim))
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(ui.row_active)))
            .child(icon(Icon::EthernetPort, px(PORT_ICON), hsla(ui.text_dim)))
            // Where it is: a press on it isn't "outside" the popover.
            .child({
                let at = self.ports.chip_at.clone();
                gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .size_full()
            })
            .child(words)
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_ports(cx);
            }))
            .when(self.ports.open(), |d| {
                let window_h = f32::from(window.viewport_size().height);
                d.child(self.ports_popover(ui, window_h, cx))
            })
    }
}
