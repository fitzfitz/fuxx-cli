//! A machine's id: 16 random bytes the app makes once (never from the hardware), written as 32 lowercase hex
//! characters.

use std::fmt;
use std::str::FromStr;

use crate::PingError;

/// This Mac's random id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MachineId([u8; 16]);

impl MachineId {
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for MachineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl FromStr for MachineId {
    type Err = PingError;

    fn from_str(s: &str) -> Result<Self, PingError> {
        let lower_hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        if s.len() != 32 || !s.chars().all(lower_hex) {
            return Err(PingError::BadId);
        }
        let mut bytes = [0u8; 16];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| PingError::BadId)?;
        }
        Ok(Self(bytes))
    }
}
