use super::super::{Breakdown, Cost};
use super::*;

const GB: u64 = 1024 * 1024 * 1024;

fn read(ticks: [u32; 4]) -> MacRead {
    MacRead {
        cores: 10,
        ticks,
        memory_used: 17 * GB,
        memory_total: 24 * GB,
    }
}

#[test]
fn use_is_what_was_not_idle() {
    let now = mac_use(&read([500, 220, 280, 0]), &read([0, 0, 0, 0]));
    assert!((now.cpu - 720.0).abs() < 0.01, "{}", now.cpu);
    assert_eq!((now.cores, now.memory_used), (10, 17 * GB));
    let nothing = mac_use(&read([5, 5, 5, 5]), &read([5, 5, 5, 5]));
    assert_eq!(nothing.cpu, 0.0, "no time between them");
}

#[test]
fn ticks_wrap() {
    let before = read([u32::MAX - 99, 0, 0, 0]);
    let now = mac_use(&read([400, 0, 500, 0]), &before);
    assert!((now.cpu - 500.0).abs() < 0.01, "{}", now.cpu);
}

fn breakdown(cpu: f32, footprint: u64, mac: Option<MacUse>) -> Breakdown<u8> {
    Breakdown {
        total: Cost { footprint, cpu },
        owners: Vec::new(),
        mac,
    }
}

#[test]
fn other_apps_is_never_negative() {
    let mac = MacUse {
        cores: 10,
        cpu: 300.0,
        memory_used: 17 * GB,
        memory_total: 24 * GB,
    };
    let other = breakdown(100.0, 12 * GB, Some(mac)).other_apps();
    assert_eq!(
        other,
        Some(Cost {
            footprint: 5 * GB,
            cpu: 200.0
        })
    );
    let other = breakdown(310.0, 20 * GB, Some(mac)).other_apps();
    assert_eq!(other, Some(Cost::default()));
    assert_eq!(breakdown(1.0, 1, None).other_apps(), None, "not known");
}

#[test]
fn this_mac_is_read() {
    let mac = read_mac().expect("the Mac's own numbers");
    let cores = std::thread::available_parallelism().unwrap().get() as u32;
    assert_eq!(mac.cores, cores);
    assert!(mac.ticks.iter().any(|t| *t > 0));
    assert!(mac.memory_used > 0 && mac.memory_used <= mac.memory_total);
    assert!(mac.memory_total >= 4 * GB);
}

#[test]
fn cpu_reads_as_a_part_of_the_mac() {
    let said = [720.0, 9.96, 9.0, 4.0, 0.01, 0.0].map(|cpu| cpu_text(cpu, 10));
    assert_eq!(said, ["72%", "1%", "<1%", "<1%", "<1%", "0%"]);
    assert_eq!(cpu_text(1000.0, 10), "100%");
}
