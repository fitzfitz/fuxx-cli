//! Any agent you add by its command (M11ax: a `custom-agent = <name>: <command …>` line): its command as given, no
//! extras. Owns: `Generic`. The app makes one per added agent when settings load and leaks it to `'static`, as it
//! does with every provider.

use super::AcpProfile;

pub struct Generic {
    command: Vec<String>,
    /// The command's first word, kept for as long as the profile (it lives as long as the program).
    program: &'static str,
}

impl Generic {
    /// A profile running `command` (program first; an empty command runs nothing and fails to start).
    pub fn new(command: Vec<String>) -> Self {
        let first = command.first().cloned().unwrap_or_default();
        Generic {
            command,
            program: Box::leak(first.into_boxed_str()),
        }
    }
}

impl AcpProfile for Generic {
    fn command(&self) -> Vec<String> {
        self.command.clone()
    }

    fn program(&self) -> &'static str {
        self.program
    }
}
