//! What the app keeps between launches: the machine's id, the days waiting to be sent, and whether you've been told.

use crate::wire::StateFile;
use crate::{MachineId, PingBody, PingError, UtcDay};

/// The most days waiting to be sent (the newest kept); also the window a day must fall in to be sent.
pub const KEEP_DAYS: usize = 30;

/// The usage ping's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PingState {
    pub id: MachineId,
    /// Sorted, each once.
    pub days: Vec<UtcDay>,
    /// You've seen the notice: until then nothing is sent.
    pub notice_shown: bool,
}

impl PingState {
    pub fn new(id: MachineId) -> Self {
        Self {
            id,
            days: Vec::new(),
            notice_shown: false,
        }
    }

    /// fuxx was open `today`: it waits to be sent (once, at most `KEEP_DAYS` days, the newest kept).
    pub fn record(&mut self, today: UtcDay) {
        if let Err(at) = self.days.binary_search(&today) {
            self.days.insert(at, today);
        }
        let over = self.days.len().saturating_sub(KEEP_DAYS);
        self.days.drain(..over);
    }

    /// Only days in `today − 29 ..= today` are kept (a clock that was wrong left the rest).
    pub fn prune(&mut self, today: UtcDay) {
        let oldest = today.plus(1 - KEEP_DAYS as i64);
        self.days.retain(|d| (oldest..=today).contains(d));
    }

    /// Whether a ping goes: the switch on, the notice shown, a day waiting.
    pub fn due(&self, switch_on: bool) -> bool {
        switch_on && self.notice_shown && !self.days.is_empty()
    }

    /// The next ping's body.
    pub fn body(&self, app: &str, macos: &str) -> PingBody {
        PingBody {
            id: self.id.to_string(),
            app: app.to_string(),
            macos: macos.to_string(),
            days: self.days.iter().map(UtcDay::to_string).collect(),
        }
    }

    /// The server saved `saved`: those stop waiting (a day recorded since stays).
    pub fn acknowledge(&mut self, saved: &[UtcDay]) {
        self.days.retain(|d| !saved.contains(d));
    }

    /// The switch went off: nothing waits any more (the id stays).
    pub fn forget_days(&mut self) {
        self.days.clear();
    }

    pub fn to_json(&self) -> String {
        let file = StateFile {
            version: 1,
            id: self.id.to_string(),
            days: self.days.iter().map(UtcDay::to_string).collect(),
            notice_shown: self.notice_shown,
        };
        serde_json::to_string(&file).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, PingError> {
        let bad = |why: String| PingError::BadState(why);
        let file: StateFile = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        if file.version != 1 {
            return Err(bad(format!("version {}", file.version)));
        }
        let id = file.id.parse().map_err(|e: PingError| bad(e.to_string()))?;
        let mut days: Vec<UtcDay> = file
            .days
            .iter()
            .map(|d| d.parse())
            .collect::<Result<_, PingError>>()
            .map_err(|e| bad(e.to_string()))?;
        days.sort();
        days.dedup();
        Ok(Self {
            id,
            days,
            notice_shown: file.notice_shown,
        })
    }
}
