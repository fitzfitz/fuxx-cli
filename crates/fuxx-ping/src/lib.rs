//! fuxx's usage ping (M11bg, design 2026-12-10, layer 1): what decides, with no I/O. A machine's random id
//! (`MachineId`), the UTC days fuxx was open (`UtcDay`, at most `KEEP_DAYS` waiting), the state kept between
//! launches (`PingState`), the ping's four fields (`PingBody`) and the server's reply (`read_reply`). The app reads
//! and writes the state file, makes the id's random bytes and runs curl. Must not: send or store anything but the
//! four fields; depend on GPUI or the app.

mod day;
mod error;
mod id;
mod state;
mod wire;

pub use day::UtcDay;
pub use error::PingError;
pub use id::MachineId;
pub use state::{KEEP_DAYS, PingState};
pub use wire::{PingBody, read_reply};

#[cfg(test)]
mod tests;
