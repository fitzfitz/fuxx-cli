//! Two minutes of made-up traffic for the Network view's scenes (M11bo), over `status_spaces`' Mac. Must not: have scenes of
//! its own.

use super::status_spaces::Shown;
use crate::workspace::Workspace;
use fuxx_term::network::Flow;
use fuxx_term::resources::Owner;
use fuxx_workspace::model::TabId;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

/// The made-up hosts: Anthropic's by its own address, the rest named.
const HOSTS: [(&str, &str); 5] = [
    ("2607:6bc0::10", ""),
    ("192.0.2.10", "registry.npmjs.org"),
    ("192.0.2.20", "fonts.gstatic.com"),
    ("192.0.2.30", "github.com"),
    ("192.0.2.40", "index.crates.io"),
];
const ANTHROPIC: usize = 0;
const NPM: usize = 1;
const FONTS: usize = 2;
const GITHUB: usize = 3;
const CRATES: usize = 4;

/// Whose a line of traffic is: a tab by its workspace's place and its own, fuxx, or a tab that has closed.
#[derive(Clone, Copy)]
pub(super) enum Of {
    Tab(usize, usize),
    Fuxx,
    Closed,
}

/// Whose, the host, its connections now, the KB it has sent and received, and about how many of them a second now.
pub(super) type Moves = (Of, usize, u16, [u64; 2], [f64; 2]);

pub(super) const MOVES: &[Moves] = &[
    (
        Of::Tab(2, 0),
        ANTHROPIC,
        1,
        [325_800, 73_100],
        [510.0, 40.0],
    ),
    (Of::Tab(2, 0), FONTS, 1, [310, 98_400], [0.0, 80.0]),
    (Of::Tab(2, 0), NPM, 0, [14_300, 57_900], [0.0, 0.0]),
    (Of::Tab(3, 0), ANTHROPIC, 0, [281_100, 42_000], [0.0, 0.0]),
    (
        Of::Tab(0, 1),
        ANTHROPIC,
        2,
        [172_400, 50_100],
        [310.0, 60.0],
    ),
    (Of::Tab(0, 1), NPM, 1, [2_900, 74_400], [0.0, 150.0]),
    (Of::Tab(0, 0), NPM, 1, [9_400, 174_400], [14.0, 390.0]),
    (Of::Tab(0, 0), GITHUB, 0, [3_600, 7_300], [0.0, 0.0]),
    (Of::Tab(1, 1), ANTHROPIC, 1, [66_500, 12_100], [260.0, 25.0]),
    (Of::Tab(1, 1), CRATES, 1, [1_100, 3_700], [0.0, 15.0]),
    (Of::Tab(1, 2), ANTHROPIC, 0, [200, 510], [0.0, 0.0]),
    (Of::Tab(4, 0), GITHUB, 0, [1_500, 2_900], [0.0, 0.0]),
    (Of::Fuxx, GITHUB, 1, [76_200, 320_200], [8.0, 60.0]),
];
/// What the closed tab had moved.
pub(super) const CLOSED: Moves = (Of::Closed, ANTHROPIC, 1, [31_000, 4_100], [120.0, 20.0]);

/// How much of its usual a flow moves in read `i`: a slow swell and a burst now and then, the same on every run.
fn swell(seed: usize, i: usize) -> f64 {
    let wave = 0.55 + 0.45 * (i as f64 * 0.35 + seed as f64 * 1.7).sin();
    let noise = ((seed * 127 + (i / 3) * 311) % 97) as f64 / 97.0;
    wave * if noise > 0.72 { 1.9 } else { 1.0 }
}

/// Two minutes of `moves` read into `ws`'s Network view, `still` in the last of them; the closed tab closes in the end.
pub(super) fn read_into(ws: &mut Workspace, shown: &Shown, moves: &[Moves], still: bool) {
    const READS: usize = 24;
    let closed = TabId(9_999);
    let owner = |of: Of| match of {
        Of::Tab(space, tab) => Owner::Tab(shown.tabs[space][tab]),
        Of::Fuxx => Owner::Fuxx,
        Of::Closed => Owner::Tab(closed),
    };
    let ip = |host: usize| HOSTS[host].0.parse::<IpAddr>().expect("an address");
    let net = &mut ws.resources.network;
    let now = Instant::now();
    let ago = |reads: usize| {
        let ago = Duration::from_secs(5 * reads as u64);
        now.checked_sub(ago).unwrap_or(now)
    };
    let owner_of = |pid: u32| moves.get(pid as usize).map(|m| owner(m.0));
    let mut sent: Vec<[u64; 2]> = moves.iter().map(|m| m.3.map(|kb| kb * 1024)).collect();
    let flows = |sent: &[[u64; 2]], all: bool| -> Vec<Flow> {
        let each = moves.iter().zip(sent).enumerate();
        each.flat_map(|(i, (m, sent))| {
            // Its first connection carries everything; one that has closed was there only once.
            let count = if all { m.2.max(1) } else { m.2 };
            (0..count).map(move |c| Flow {
                pid: i as u32,
                local: format!("192.168.0.5:{}", 50_000 + i * 10 + c as usize)
                    .parse()
                    .expect("local"),
                remote: SocketAddr::new(ip(m.1), 443),
                sent: if c == 0 { sent[0] } else { 0 },
                received: if c == 0 { sent[1] } else { 0 },
            })
        })
        .collect()
    };
    let live = |_: &Owner<TabId>| true;
    // What was moved long ago, then a gap: the bars start after it.
    net.take(Some(Vec::new()), owner_of, live, ago(READS + 10));
    net.take(Some(flows(&sent, true)), owner_of, live, ago(READS + 9));
    for i in 0..=READS {
        if !still {
            for (seed, (sent, m)) in sent.iter_mut().zip(moves).enumerate() {
                for way in 0..2 {
                    sent[way] += (m.4[way] * 1024.0 * 5.0 * swell(seed * 2 + way, i)) as u64;
                }
            }
        }
        net.take(Some(flows(&sent, false)), owner_of, live, ago(READS - i));
    }
    let open = |o: &Owner<TabId>| *o != Owner::Tab(closed);
    net.take(None, owner_of, open, now);
    let named = HOSTS.iter().filter(|(_, name)| !name.is_empty());
    net.named(
        named
            .map(|(ip, name)| (ip.parse().expect("an address"), Some(Some((*name).into()))))
            .collect(),
    );
}
