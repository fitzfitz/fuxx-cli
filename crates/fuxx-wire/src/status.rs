//! An agent session's state as the scripting socket names it (Arch 2a): idle, working, waiting or
//! done, with its wire name. The rules that decide it live with the terminal (`status` in the app).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing to report yet (fresh session, or only startup/echo output so far).
    Idle,
    /// Producing output.
    Working,
    /// Went quiet with a question on screen (or after a notification with a question).
    Waiting,
    /// Went quiet (or sent a notification) with no question on screen.
    Done,
}

impl Status {
    /// The lowercase name used on the scripting API.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Idle => "idle",
            Status::Working => "working",
            Status::Waiting => "waiting",
            Status::Done => "done",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        match s {
            "idle" => Some(Status::Idle),
            "working" => Some(Status::Working),
            "waiting" => Some(Status::Waiting),
            "done" => Some(Status::Done),
            _ => None,
        }
    }
}
