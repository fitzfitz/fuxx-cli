//! Agent profiles: what one agent needs beyond plain ACP (how to start it, how to install it, later its extras).
//! Owns: the `AcpProfile` trait. Must not: hold session state. Agent names appear only in this folder.

/// One ACP agent's own details.
pub trait AcpProfile: Sync {
    /// The command line that starts it in ACP mode, program first, `extra` (the preset's own words) after.
    fn command(&self, extra: &[String]) -> Vec<String>;
    /// The program, as looked up on `PATH`.
    fn program(&self) -> &'static str;
    /// The command that installs it, for the "isn't installed" message.
    fn install_command(&self) -> &'static str;
}
