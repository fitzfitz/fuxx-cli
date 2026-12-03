//! Agent profiles: what one agent needs beyond plain ACP (how to start it; from Tasks 5–6, its extras).
//! Owns: the `AcpProfile` trait and one profile per agent. Must not: hold session state. Agent names appear only in
//! this folder.

pub mod agy;
pub mod claude;

/// One ACP agent's own details.
pub trait AcpProfile: Sync {
    /// The command line that starts it in ACP mode, program first. (A preset's extra words are the stream CLI's
    /// flags; they don't apply here.)
    fn command(&self) -> Vec<String>;
    /// The program, as looked up on `PATH`.
    fn program(&self) -> &'static str;
}
