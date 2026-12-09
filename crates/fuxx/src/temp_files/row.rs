//! The "Temp files" row's control in Settings → General (the temp-files chore): the folders' size, Open folder, and
//! Clean (closed tabs' folders only). Measuring and cleaning run off the UI thread.

use gpui::{ClickEvent, Context, Window, div, prelude::*, px};

use crate::appearance::Appearance;
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;

/// The row's state: the size once measured, and whether a Clean is running.
pub(crate) struct TempFilesRow {
    size: Option<u64>,
    cleaning: bool,
}

impl TempFilesRow {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let mut row = TempFilesRow {
            size: None,
            cleaning: false,
        };
        row.measure(cx);
        row
    }

    /// Measures the folders: at once in the screenshots (a scene's small folder), else off the UI thread.
    fn measure(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "ui-shots") {
            self.size = Some(super::size());
            return;
        }
        self.size = None;
        cx.spawn(async move |this, cx| {
            let size = cx.background_spawn(async { super::size() }).await;
            let _ = this.update(cx, |row, cx| {
                row.size = Some(size);
                cx.notify();
            });
        })
        .detach();
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        if self.cleaning {
            return;
        }
        self.cleaning = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async { super::clean() }).await;
            let _ = this.update(cx, |row, cx| {
                row.cleaning = false;
                row.measure(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

/// Opens the root in Finder (made first, so there is something to open).
fn open_folder(cx: &mut Context<TempFilesRow>) {
    let Some(root) = super::root() else {
        return;
    };
    if cfg!(feature = "ui-shots") {
        return;
    }
    cx.background_spawn(async move {
        let _ = std::fs::create_dir_all(&root);
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(&root)
            .status();
    })
    .detach();
}

impl Render for TempFilesRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.global::<Appearance>().theme.ui();
        let size = self.size.map_or("…".to_string(), super::size_label);
        let clean_label = if self.cleaning {
            "Cleaning…"
        } else {
            "Clean"
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(hsla(ui.text_faint))
                    .child(size),
            )
            .child(
                action("Open folder".into(), true, "temp-files-open".into(), ui)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| open_folder(cx))),
            )
            .child(
                action(
                    clean_label.into(),
                    !self.cleaning,
                    "temp-files-clean".into(),
                    ui,
                )
                .on_click(cx.listener(|row, _: &ClickEvent, _, cx| row.clean(cx))),
            )
    }
}

/// Settings' "Delete closed tabs' files after" choice (`temp-files-keep`).
pub(crate) fn keep_switch(
    ui: crate::theme::UiColors,
    cx: &Context<crate::preferences::PreferencesView>,
) -> gpui::Div {
    use super::Keep;
    let read = |a: &Appearance| a.temp_files_keep;
    let values = crate::prefs::temp_files_keep_values;
    crate::preferences::choice_switch(
        "temp-files-keep",
        &Keep::ALL,
        Keep::label,
        read,
        values,
        ui,
        cx,
    )
}
