//! The one reading of the process list that serves every agent tab's leftovers (M11bl): off the UI thread, each
//! `READ_EVERY` while a tab still wants it and the window is seen, and not at all otherwise. Must not: decide what a
//! leftover is (`AgentTab::note_processes` does), or keep a tab alive.

use std::time::Duration;

use fuxx_term::procs;
use fuxx_ui::platform::reduce_motion::WindowVisible;
use gpui::{App, AsyncApp, Global, Task, WeakEntity};

use super::super::AgentTab;

/// How often the list is read while a tab wants it.
pub(crate) const READ_EVERY: Duration = Duration::from_secs(5);

/// The tabs that want the next read, and the loop that makes it.
#[derive(Default)]
struct Watching {
    tabs: Vec<WeakEntity<AgentTab>>,
    reading: Option<Task<()>>,
}

impl Global for Watching {}

/// `tab` wants to hear what runs, from the next read until it says it needs no more.
pub(crate) fn watch(tab: WeakEntity<AgentTab>, cx: &mut App) {
    let watching = cx.default_global::<Watching>();
    if !watching.tabs.contains(&tab) {
        watching.tabs.push(tab);
    }
    if watching.reading.is_none() {
        let reading = cx.spawn(async move |cx| read(cx).await);
        cx.global_mut::<Watching>().reading = Some(reading);
    }
}

/// Reads until no tab is left.
async fn read(cx: &mut AsyncApp) {
    loop {
        let seen = cx.update(|cx| cx.try_global::<WindowVisible>().is_none_or(|w| w.visible));
        if seen {
            let run = async { (procs::ps_table(), procs::ages()) };
            let (table, ages) = cx.background_executor().spawn(run).await;
            let more = cx.update(|cx| {
                let tabs = std::mem::take(&mut cx.global_mut::<Watching>().tabs);
                let ages = ages.unwrap_or_default();
                for tab in tabs {
                    // An unread list tells nothing: ask again.
                    let again = table.as_deref().is_none_or(|table| {
                        tab.update(cx, |tab, cx| tab.note_processes(table, &ages, cx))
                            .unwrap_or(false)
                    });
                    if again && tab.upgrade().is_some() {
                        watch(tab, cx);
                    }
                }
                let watching = cx.global_mut::<Watching>();
                if watching.tabs.is_empty() {
                    watching.reading = None;
                }
                !watching.tabs.is_empty()
            });
            if !more {
                return;
            }
        }
        cx.background_executor().timer(READ_EVERY).await;
    }
}
