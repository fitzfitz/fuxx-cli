//! What the window keeps of the background service (Arch 3d): whether it is asked for, its connection, and what is said
//! about it. Must not: connect or send (`workspace_daemon` does).

use gpui::SharedString;

use crate::workspace_daemon::Service;

pub(crate) struct ServiceState {
    /// Asked for at startup (`persistent-sessions = on`).
    persistent: bool,
    link: Service,
    /// A line at the foot of the sidebar.
    notice: Option<SharedString>,
    /// How many sessions the Quit item last said keep running.
    quit_count: usize,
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

    pub(crate) fn persistent(&self) -> bool {
        self.persistent
    }

    pub(crate) fn link(&self) -> &Service {
        &self.link
    }

    /// The one it replaces.
    pub(crate) fn set_link(&mut self, link: Service) -> Service {
        std::mem::replace(&mut self.link, link)
    }

    pub(crate) fn notice(&self) -> Option<&SharedString> {
        self.notice.as_ref()
    }

    /// Says `notice` at the foot of the sidebar; none takes the last one away.
    pub(crate) fn say(&mut self, notice: Option<String>) {
        self.notice = notice.map(SharedString::from);
    }

    /// The Quit item is to say `count` sessions keep running: whether it says another number now.
    pub(crate) fn quit_count_moved(&mut self, count: usize) -> bool {
        std::mem::replace(&mut self.quit_count, count) != count
    }
}
