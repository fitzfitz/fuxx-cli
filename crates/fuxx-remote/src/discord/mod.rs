//! The Discord adapter (M11bi): the Gateway (Discord's live connection, which alone brings button taps without a
//! server) as a sans-IO state machine (`gateway`) on a blocking WebSocket (`socket`, `tungstenite` on macOS's TLS),
//! and the few Discord JSON shapes fuxx reads (`wire`).

// Read by the Discord bot (Task 4); `expect` fails the build once it is, so this line goes then.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the Discord bot, M11bi Task 4")
)]

mod gateway;
mod socket;
mod wire;
