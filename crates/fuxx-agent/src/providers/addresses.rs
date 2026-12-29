//! Whose an address is, when its owner publishes its ranges (M11bo): the Network popover then says
//! `Anthropic` instead of digits that have no reverse name. Pure, and it knows no owner by name:
//! each provider's list is in its own folder.
//!
//! Must not: look anything up, or guess from a reverse name.

use std::net::IpAddr;

/// The addresses whose first `bits` bits are `base`'s.
pub struct AddressRange {
    pub base: IpAddr,
    pub bits: u8,
}

impl AddressRange {
    fn has(&self, ip: IpAddr) -> bool {
        let (a, b, width) = match (self.base, ip) {
            (IpAddr::V4(a), IpAddr::V4(b)) => (a.to_bits().into(), b.to_bits().into(), 32),
            (IpAddr::V6(a), IpAddr::V6(b)) => (a.to_bits(), b.to_bits(), 128),
            _ => return false,
        };
        let differ: u128 = a ^ b;
        // Every bit after the first `bits` may differ (all of them for a range of everything).
        let free = width - u32::from(self.bits);
        differ.checked_shr(free).unwrap_or(0) == 0
    }
}

/// Every provider's published ranges, each list under the name its addresses are shown by.
const LISTS: &[(&str, &[AddressRange])] = &[super::claude::addresses::LIST];

/// Whose `ip` is, by the published ranges; none when no list has it.
pub fn address_name(ip: IpAddr) -> Option<&'static str> {
    let ip = ip.to_canonical();
    (LISTS.iter())
        .find(|(_, ranges)| ranges.iter().any(|r| r.has(ip)))
        .map(|(name, _)| *name)
}

#[cfg(test)]
#[path = "addresses_tests.rs"]
mod tests;
