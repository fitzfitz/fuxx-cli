//! fuxx's wire protocols (Arch 2a, design 2026-12-09, layer 1): the scripting socket's requests,
//! replies, events and waits (`scripting`, `events`), the background daemon's frames and versions
//! (`daemon`), the rules for fuxx's private Unix sockets (`private_socket`), a request's
//! text fields (`params`), and an agent session's
//! state as the socket names it (`status`). Pure apart from the socket rules; GPUI-free.
//! Must not: depend on GPUI or on the app.

pub mod daemon;
pub mod events;
pub mod params;
pub mod private_socket;
pub mod scripting;
pub mod status;
