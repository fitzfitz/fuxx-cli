//! What the window keeps of the background service (Arch 3d): whether it is asked for, its connection, and what is said
//! about it. Must not: connect or send (`workspace_daemon` does).

use gpui::SharedString;

use crate::workspace_daemon::Service;

pub(crate) struct ServiceState {
    /// Asked for at startup (`persistent-sessions = on`).
    pub(crate) persistent: bool,
    pub(crate) link: Service,
    /// A line at the foot of the sidebar.
    pub(crate) notice: Option<SharedString>,
    /// How many sessions the Quit item last said keep running.
    pub(crate) quit_count: usize,
}

impl ServiceState {
    pub(crate) fn new(persistent: bool) -> Self {
        Self {
            persistent,
            link: if persistent {
                Service::Starting
            } else {
                Service::Off
            },
            notice: None,
            quit_count: 0,
        }
    }
}
