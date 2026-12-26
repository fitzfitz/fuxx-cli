//! Agent tabs calling each other (M11bf, design 2026-12-09). This crate decides; it does no I/O and reads no clock:
//! `names` gives every tab its handle, `calls` says who may ask whom and which ask goes next, `words` is every sentence
//! an agent or a chat shows, `transcript` is what reading a tab returns, `tools` is the three tools as an agent sees
//! them. The app feeds it what its tabs do and carries out what it returns. Must not: depend on GPUI or the app, or
//! know an agent by name.

pub mod calls;
pub mod handle;
pub mod names;
pub mod tools;
pub mod transcript;
pub mod words;
