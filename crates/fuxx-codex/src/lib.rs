//! fuxx-codex — fuxx's client for Codex's `codex app-server` (M11ax).
//!
//! A GPUI-free, sans-IO state machine, the twin of `fuxx_acp::AcpClient`: Codex's stdout lines go in, your actions go
//! in; the same `fuxx_acp` events and the lines to write to Codex's stdin come out. The app owns the process and every
//! other I/O. This file is the crate's only public door (filled by Task 3).
//! Must not: spawn processes, touch the disk, or know GPUI.
