//! The addresses Anthropic publishes as its own (M11bo): its API's,
//! from platform.claude.com/docs/en/api/ip-addresses, "Inbound IP addresses" (read 2026-12-29).
//! None of them has a reverse name.
//!
//! Must not: hold anyone else's.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::providers::addresses::AddressRange;

const fn v4(a: u8, b: u8, c: u8, d: u8, bits: u8) -> AddressRange {
    AddressRange {
        base: IpAddr::V4(Ipv4Addr::new(a, b, c, d)),
        bits,
    }
}

pub(in crate::providers) const LIST: (&str, &[AddressRange]) = (
    "Anthropic",
    &[
        v4(160, 79, 104, 0, 23),
        v4(153, 61, 224, 0, 22),
        AddressRange {
            base: IpAddr::V6(Ipv6Addr::new(0x2607, 0x6bc0, 0, 0, 0, 0, 0, 0)),
            bits: 48,
        },
    ],
);
