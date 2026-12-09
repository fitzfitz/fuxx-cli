//! The accounts screens (Task 4): Settings → Agents, the usage popover's account row, and the Welcome card's login
//! lines. Must not: start a sign-in itself (the Workspace opens its terminal tab).

mod agents_page;
mod popover_row;
mod welcome_rows;

pub(crate) use agents_page::{AgentsPage, quiet, row_box};
pub(crate) use popover_row::popover_row;
pub(crate) use welcome_rows::{active_status, check_found, login_beside};
