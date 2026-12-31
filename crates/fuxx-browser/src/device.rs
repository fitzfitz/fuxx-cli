//! The size of a screen a page is shown as on (Browser 3): a phone's, a tablet's, or any.
//! Must not: know how a page is told.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// In CSS pixels.
    pub width: u32,
    pub height: u32,
    /// How many of the screen's pixels one of those is.
    pub scale: f64,
    pub touch: bool,
}

const PHONE: Device = Device {
    width: 390,
    height: 844,
    scale: 3.0,
    touch: true,
};
const TABLET: Device = Device {
    width: 820,
    height: 1180,
    scale: 2.0,
    touch: true,
};
/// A window's side.
const SIDES: std::ops::RangeInclusive<u32> = 50..=5000;

impl FromStr for Device {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "phone" => return Ok(PHONE),
            "tablet" => return Ok(TABLET),
            _ => {}
        }
        let side = |s: &str| s.parse().ok().filter(|n| SIDES.contains(n));
        let sides = text.split_once(['x', 'X']);
        sides
            .and_then(|(width, height)| {
                Some(Device {
                    width: side(width)?,
                    height: side(height)?,
                    // As a Mac's own screen.
                    scale: 2.0,
                    touch: false,
                })
            })
            .ok_or_else(|| {
                "a device is phone, tablet, a size such as 1280x720 (50 to 5000 each), or off"
                    .to_string()
            })
    }
}

#[cfg(test)]
#[path = "device_tests.rs"]
mod tests;
