//! fuxx's terminal core (Arch 2b, design 2026-12-09, layer 1): one live terminal and everything
//! under it. The engine and its screen (`terminal`, `grid`, `colors`, `term_colors`, `term_dims`,
//! `vt_snapshot`), the child on a pseudo-terminal (`pty`, `procs`, `process_cwd`), what the output
//! says (`detector`, `shell_marks`, `shell_integration`, `blocks`, `command_name`, `status`,
//! `stall_watch`), input and links (`keys`, `mouse`, `links`), the background service and its
//! client (`daemon`, `daemon_session`, `frame_queue`, `daemon_client`, `session_name`), and SSH
//! (`ssh_target`, `ssh_hosts`, `ssh_control`, `ssh_session`, `login_env`). GPUI-free; banners and
//! sounds go through the app's `daemon::DaemonHost`. Must not: depend on GPUI or on the app.

pub mod blocks;
pub mod colors;
pub mod command_name;
pub mod daemon;
pub mod daemon_client;
pub mod daemon_session;
pub mod detector;
mod frame_queue;
pub mod grid;
pub mod keys;
pub mod links;
pub mod login_env;
pub mod mouse;
pub mod network;
pub mod process_cwd;
pub mod procs;
pub mod pty;
pub mod resources;
pub mod session_name;
pub mod shell_integration;
pub mod shell_marks;
pub mod ssh_control;
pub mod ssh_hosts;
pub mod ssh_session;
pub mod ssh_target;
pub mod stall_watch;
pub mod status;
pub mod term_colors;
pub mod term_dims;
pub mod terminal;
pub mod vt_snapshot;

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
