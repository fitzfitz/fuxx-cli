//! The status bar's fit rule as it was before Arch 3c, kept while the milestone lasts: the items' forms under the one rule
//! (`fuxx_workspace::status::fit`) give way exactly as it did.

use fuxx_workspace::status::{Form, Side, fit};
use proptest::prelude::*;

use super::ITEM_GAP;
use super::resources_item::{RESOURCE_GAP, RESOURCE_ICON, ResourcesShown};
use super::{ports_item, resources_item, update_item, usage_item};

/// How wide each piece is drawn (0: it isn't there), measured as the bar draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    /// The resources' total (`1.8 GB · 12%`), and the memory alone (the gauge itself is always
    /// `RESOURCE_ICON`; 0: nothing read yet).
    pub resources_full: f32,
    pub resources_memory: f32,
    /// The ports chip (`:3000`, `3 ports`), and the chip with its count alone (`3`).
    pub ports: f32,
    pub ports_count: f32,
    /// The update pill with its version, and without.
    pub update_wide: f32,
    pub update_narrow: f32,
    /// The usage strip (M11ap): every agent with its reset, without, and the tightest alone.
    pub usage_full: f32,
    pub usage_short: f32,
    pub usage_one: f32,
    /// The ports popover is open: its chip (what it hangs from) stays, down to its count.
    pub ports_pinned: bool,
}

/// The usage strip as shown (M11ap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageShown {
    Full,
    /// No resets.
    Short,
    /// The tightest agent alone, its percent only.
    One,
    Hidden,
}

/// The ports chip as shown (M11bc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortsShown {
    /// Its icon and `:3000` / `3 ports`.
    Full,
    /// Its icon and the count alone.
    Count,
    None,
}

/// What the bar shows, fitted to its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub update_wide: bool,
    pub ports: PortsShown,
    pub resources: ResourcesShown,
    pub usage: UsageShown,
}

/// Everything shown, nothing cut.
const ALL: Shown = Shown {
    update_wide: true,
    ports: PortsShown::Full,
    resources: ResourcesShown::Full,
    usage: UsageShown::Full,
};

/// How wide the bar's content is with `shown` (its end padding not included): the gauge and
/// its total (`RESOURCE_GAP` before it), then the right side's pieces there with `ITEM_GAP`
/// between them, at least `ITEM_GAP` between the left side and the right.
pub fn needed(m: &Measured, shown: &Shown) -> f32 {
    // Pieces not there (0 wide) take no gap either.
    let after = |gap: f32, width: f32| if width > 0.0 { gap + width } else { 0.0 };
    let total = match shown.resources {
        ResourcesShown::Full => m.resources_full,
        ResourcesShown::MemoryOnly => m.resources_memory,
        ResourcesShown::IconOnly => 0.0,
    };
    let left = RESOURCE_ICON + after(RESOURCE_GAP, total);
    let ports = match shown.ports {
        PortsShown::Full => m.ports,
        PortsShown::Count => m.ports_count,
        PortsShown::None => 0.0,
    };
    let update = if shown.update_wide {
        m.update_wide
    } else {
        m.update_narrow
    };
    let usage = match shown.usage {
        UsageShown::Full => m.usage_full,
        UsageShown::Short => m.usage_short,
        UsageShown::One => m.usage_one,
        UsageShown::Hidden => 0.0,
    };
    // The right side's pieces there, `ITEM_GAP` apart: the usage strip, the ports, the update.
    let parts = [usage, ports, update];
    let there = parts.iter().filter(|w| **w > 0.0).count();
    let right = parts.iter().sum::<f32>() + ITEM_GAP * there.saturating_sub(1) as f32;
    left + after(ITEM_GAP, right)
}

/// What fits in `room` (the bar's width less its end padding): everything if it can; else
/// pieces go in this order until the rest fits: the update pill's version, the ports chip down
/// to its count, the usage strip's resets (M11ap), the CPU, the usage strip down to its
/// tightest agent, the memory, the usage strip, and last the ports chip (not while its popover is
/// open). The gauge and the update pill (its short form) always show.
pub fn fit_status_bar(m: &Measured, room: f32) -> Shown {
    let mut shown = ALL;
    let steps: [fn(&mut Shown); 8] = [
        |s| s.update_wide = false,
        |s| s.ports = PortsShown::Count,
        |s| s.usage = UsageShown::Short,
        |s| s.resources = ResourcesShown::MemoryOnly,
        |s| s.usage = UsageShown::One,
        |s| s.resources = ResourcesShown::IconOnly,
        |s| s.usage = UsageShown::Hidden,
        |s| s.ports = PortsShown::None,
    ];
    // With no usage strip (nothing read), its steps change nothing: skipped.
    let usage_steps = [2, 4, 6];
    for (i, step) in steps.into_iter().enumerate() {
        if needed(m, &shown) <= room {
            break;
        }
        if m.usage_full == 0.0 && usage_steps.contains(&i) {
            continue;
        }
        if m.ports_pinned && i == steps.len() - 1 {
            continue;
        }
        step(&mut shown);
    }
    shown
}

/// The same bar under the new rule.
fn new_rule(m: &Measured, room: f32) -> Shown {
    let forms = [
        resources_item::forms(m.resources_full, m.resources_memory),
        usage_item::forms(m.usage_full, m.usage_short, m.usage_one),
        ports_item::forms(m.ports, m.ports_count, m.ports_pinned),
        update_item::forms(m.update_wide, m.update_narrow),
    ];
    // An item with nothing to show makes no piece.
    let there = [true, m.usage_full > 0.0, m.ports > 0.0, m.update_wide > 0.0];
    let sides = [Side::Left, Side::Right, Side::Right, Side::Right];
    let kept: Vec<usize> = (0..4).filter(|i| there[*i]).collect();
    let pieces: Vec<(Side, &[Form])> = kept
        .iter()
        .map(|&i| (sides[i], forms[i].as_slice()))
        .collect();
    let mut at = [0; 4];
    for (&i, form) in kept.iter().zip(fit(&pieces, ITEM_GAP, room)) {
        at[i] = form;
    }
    Shown {
        resources: [
            ResourcesShown::Full,
            ResourcesShown::MemoryOnly,
            ResourcesShown::IconOnly,
        ][at[0]],
        usage: [
            UsageShown::Full,
            UsageShown::Short,
            UsageShown::One,
            UsageShown::Hidden,
        ][at[1]],
        ports: [PortsShown::Full, PortsShown::Count, PortsShown::None][at[2]],
        update_wide: at[3] == 0,
    }
}

/// `shown` with what isn't there left out: the old rule went through the steps of an item 0 wide, which changed nothing.
fn seen(m: &Measured, mut shown: Shown) -> Shown {
    if m.ports == 0.0 {
        shown.ports = PortsShown::None;
    }
    if m.usage_full == 0.0 {
        shown.usage = UsageShown::Hidden;
    }
    shown.update_wide |= m.update_wide == 0.0;
    shown
}

/// Widths in whole points, each form no wider than the one before; `there`: none of them 0.
fn widths<const N: usize>() -> impl Strategy<Value = [f32; N]> {
    prop::array::uniform::<_, N>(1u16..=400).prop_map(|mut w| {
        w.sort_unstable_by(|a, b| b.cmp(a));
        w.map(f32::from)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]
    #[test]
    fn fit_gives_way_as_the_old_rule(
        resources in prop::option::of(widths::<2>()),
        ports in prop::option::of(widths::<2>()),
        update in prop::option::of(widths::<2>()),
        usage in prop::option::of(widths::<3>()),
        ports_pinned: bool,
        room in 0u16..=1600,
    ) {
        let [resources_full, resources_memory] = resources.unwrap_or_default();
        let [ports, ports_count] = ports.unwrap_or_default();
        let [update_wide, update_narrow] = update.unwrap_or_default();
        let [usage_full, usage_short, usage_one] = usage.unwrap_or_default();
        let m = Measured {
            resources_full,
            resources_memory,
            ports,
            ports_count,
            update_wide,
            update_narrow,
            usage_full,
            usage_short,
            usage_one,
            ports_pinned,
        };
        let room = f32::from(room);
        prop_assert_eq!(seen(&m, new_rule(&m, room)), seen(&m, fit_status_bar(&m, room)));
    }
}
