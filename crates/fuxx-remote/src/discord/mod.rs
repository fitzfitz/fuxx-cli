//! The Discord adapter (M11bi): the Gateway (Discord's live connection, which alone brings button taps without a
//! server) as a sans-IO state machine (`gateway`) on a blocking WebSocket (`socket`, `tungstenite` on macOS's TLS),
//! the Discord JSON fuxx reads (`wire`), what each dispatch means (`read`), REST on curl (`rest`), post bodies
//! (`post`), channel permissions (`perms`), the catch-up after a fresh session (`catch_up`), the Gateway loop
//! (`poll`), and the bot itself (`bot`, the host's `ChatApp`).

mod bot;
mod catch_up;
mod gateway;
mod perms;
mod poll;
mod post;
mod read;
mod rest;
mod socket;
mod wire;

pub use bot::DiscordBot;
pub use rest::{CurlRest, Rest};

#[cfg(test)]
#[path = "fake_tests.rs"]
mod fake;
