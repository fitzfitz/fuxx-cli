//! What joins the browser (`fuxx-browser-ui`) to the workspace, until the shell leaves the app too (Arch 4e) and this
//! folder is emptied into it and the browser's crate: `tab_item` (the browser tab on the registry), `pages` (the
//! workspace's browser tabs, popped-out windows and address box), `commands` (agents' `browser.*`), `links` (opening a
//! link), `ask` (a part of a page to an agent tab), `engine` (Chromium: offered, got and chosen), `guests` (a Playwright test's pages on it), `probe` (the pane's self-test, which presses the app's own keys; not in a released fuxx, 750 KB that nobody runs there).
//! Must not: hold what needs no app type; that belongs in the crate.

mod ask;
mod commands;
pub(crate) mod engine;
mod guests;
mod links;
mod pages;
#[cfg(debug_assertions)]
pub(crate) mod probe;
pub(crate) mod tab_item;

pub(crate) use commands::tools_in_agent_tabs;
pub(crate) use engine::engine_goes;

#[cfg(feature = "ui-shots")]
pub(crate) use commands::provider_agent;
