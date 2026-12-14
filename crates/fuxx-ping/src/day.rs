//! A UTC calendar day (days since 1970-01-01), written `YYYY-MM-DD`.

use std::fmt;
use std::str::FromStr;

use fuxx_base::dates::civil_date;

use crate::PingError;

/// One UTC day fuxx was open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcDay(i64);

impl UtcDay {
    /// The UTC day `secs` (since 1970) falls on.
    pub fn from_unix_secs(secs: i64) -> Self {
        Self(secs.div_euclid(86_400))
    }

    pub fn days_since_1970(self) -> i64 {
        self.0
    }

    /// The day `n` days later (earlier for a negative `n`).
    pub(crate) fn plus(self, n: i64) -> Self {
        Self(self.0 + n)
    }
}

impl fmt::Display for UtcDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = civil_date(self.0);
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

impl FromStr for UtcDay {
    type Err = PingError;

    /// Exactly `YYYY-MM-DD`, and a real date (`2026-02-30` isn't).
    fn from_str(s: &str) -> Result<Self, PingError> {
        let bad = || PingError::BadDay(s.chars().take(16).collect());
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(bad());
        }
        let num = |r: std::ops::Range<usize>| -> Result<i64, PingError> {
            let part = &s[r];
            if !part.bytes().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return Err(bad());
        }
        let day = days_from_civil(y, m, d);
        if civil_date(day) != (y, m as u32, d as u32) {
            return Err(bad());
        }
        Ok(Self(day))
    }
}

/// Days since 1970-01-01 of year `y`, month `m` (1–12), day `d` (H. Hinnant's `days_from_civil`, the inverse of
/// `civil_date`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
