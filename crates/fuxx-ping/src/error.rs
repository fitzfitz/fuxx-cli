//! What can go wrong with the usage ping, in words for its one log line.

/// A usage ping's failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PingError {
    #[error("not a machine id (32 lowercase hex characters)")]
    BadId,
    #[error("not a day (YYYY-MM-DD): {0}")]
    BadDay(String),
    #[error("the state file can't be read: {0}")]
    BadState(String),
    #[error("the state file is version {0}, from another fuxx")]
    OtherVersion(u32),
    #[error("the state file can't be saved: {0}")]
    CantSave(String),
    #[error("the system's random source can't be read")]
    NoRandom,
    #[error("offline or unreachable")]
    Offline,
    #[error("the server answered {0}")]
    Server(u16),
    #[error("the server's answer isn't the usage ping's")]
    BadReply,
}
