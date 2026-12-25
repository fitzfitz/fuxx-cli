use super::*;

#[test]
fn the_update_pill_is_blue_rounded_and_readable() {
    let rgb = |r, g, b| Rgb { r, g, b };
    assert_eq!(UPDATE_FILL, rgb(0x1F, 0x6F, 0xEB));
    assert_eq!(UPDATE_HOVER, rgb(0x1A, 0x5F, 0xCC));
    assert_eq!(UPDATE_TEXT, rgb(0xFF, 0xFF, 0xFF));
    assert_eq!(UPDATE_VERSION_ALPHA, 0.75);
    assert_eq!(
        (PILL, PILL_RADIUS, PILL_ICON, PILL_GAP),
        (16.0, 8.0, 12.0, 6.0)
    );
    // White text meets the 4.5:1 floor on both fills, whatever the theme.
    for fill in [UPDATE_FILL, UPDATE_HOVER] {
        let ratio = fuxx_ui::theme::tokens::contrast(UPDATE_TEXT, fill);
        assert!(ratio >= 4.5, "white on {fill:?} is {ratio:.2}");
    }
}

#[test]
fn the_word_follows_the_status_and_when_idle_what_runs() {
    let running = ProgramState::Running("npm run dev".into());
    for program in [&running, &ProgramState::Prompt, &ProgramState::Unknown] {
        assert_eq!(status_word(Status::Working, program), StatusWord::Working);
        assert_eq!(
            status_word(Status::Waiting, program),
            StatusWord::NeedsInput
        );
        assert_eq!(status_word(Status::Done, program), StatusWord::Done);
    }
    assert_eq!(status_word(Status::Idle, &running), StatusWord::Running);
    assert_eq!(
        status_word(Status::Idle, &ProgramState::Prompt),
        StatusWord::Ready
    );
    assert_eq!(
        status_word(Status::Idle, &ProgramState::Unknown),
        StatusWord::Idle
    );
}

#[test]
fn the_words_say_how_long_only_while_there_is_news() {
    let min = |m: u64| Some(Duration::from_secs(m * 60));
    assert_eq!(
        word_text(StatusWord::Working, min(4)),
        "Cultivating \u{b7} 4m"
    );
    assert_eq!(
        word_text(StatusWord::NeedsInput, min(2)),
        "Needs input \u{b7} 2m"
    );
    assert_eq!(word_text(StatusWord::Done, min(1)), "Done \u{b7} 1m");
    assert_eq!(
        word_text(StatusWord::Working, Some(Duration::from_secs(12))),
        "Cultivating \u{b7} 12s"
    );
    assert_eq!(word_text(StatusWord::Working, None), "Cultivating");
    assert_eq!(word_text(StatusWord::Running, min(9)), "Running");
    assert_eq!(word_text(StatusWord::Ready, min(9)), "Ready");
    assert_eq!(word_text(StatusWord::Idle, None), "Idle");
}

/// The resources' total (90 wide, 45 with the memory alone), the ports chip (160 wide, 50 as
/// its count alone) and an update with its version.
const LONG: Measured = Measured {
    resources_full: 90.0,
    resources_memory: 45.0,
    ports: 160.0,
    ports_count: 50.0,
    update_wide: 170.0,
    update_narrow: 120.0,
    usage_full: 0.0,
    usage_short: 0.0,
    usage_one: 0.0,
    ports_pinned: false,
};

/// M11bc: the ports popover open, its chip (what it hangs from) stays, down to its count.
#[test]
fn ports_chip_stays_while_its_popover_is_open() {
    let at = |m: &Measured| fit_status_bar(m, 10.0).ports;
    assert_eq!(at(&LONG), PortsShown::None);
    let open = Measured {
        ports_pinned: true,
        ..LONG
    };
    assert_eq!(at(&open), PortsShown::Count);
}

#[test]
fn bar_text_full() {
    let total = Some(Cost {
        footprint: 1_932_735_283,
        cpu: 12.4,
    });
    assert_eq!(
        bar_text(total, ResourcesShown::Full).as_deref(),
        Some("1.8 GB \u{b7} 12%")
    );
}

#[test]
fn bar_text_memory_only() {
    let total = Some(Cost {
        footprint: 1_932_735_283,
        cpu: 12.4,
    });
    assert_eq!(
        bar_text(total, ResourcesShown::MemoryOnly).as_deref(),
        Some("1.8 GB")
    );
}

#[test]
fn bar_text_icon_only() {
    let total = Some(Cost {
        footprint: 1_932_735_283,
        cpu: 12.4,
    });
    assert_eq!(bar_text(total, ResourcesShown::IconOnly), None);
}

#[test]
fn no_read_yet_icon_only() {
    assert_eq!(bar_text(None, ResourcesShown::Full), None);
    // Nothing measured: the icon's room alone on the left.
    let m = Measured {
        update_wide: 170.0,
        update_narrow: 120.0,
        ..Measured::default()
    };
    assert_eq!(needed(&m, &ALL), RESOURCE_ICON + ITEM_GAP + 170.0);
}

/// M11ap: the usage strip gives way in the lead designer's order — its resets after the
/// ports collapse, one agent once the CPU has gone, gone just before the ports.
#[test]
fn the_usage_strip_gives_way_in_its_order() {
    let m = Measured {
        usage_full: 200.0,
        usage_short: 120.0,
        usage_one: 50.0,
        ..LONG
    };
    let at = |room: f32| fit_status_bar(&m, room);
    // Everything: the strip whole, before the ports (+ 14).
    assert_eq!(needed(&m, &ALL), 466.0 + 200.0 + 14.0);
    assert_eq!(at(680.0).usage, UsageShown::Full);
    // Short of room: the version, the ports collapse, then the strip's resets.
    let s = at(680.0 - 50.0 - 110.0 - 1.0);
    assert_eq!(
        (s.update_wide, s.ports, s.usage),
        (false, PortsShown::Count, UsageShown::Short)
    );
    assert_eq!(s.resources, ResourcesShown::Full, "the total waits");
    // Least of all: gone before the ports.
    let least = at(10.0);
    assert_eq!(
        (least.usage, least.ports),
        (UsageShown::Hidden, PortsShown::None)
    );
}

#[test]
fn with_room_for_everything_everything_shows() {
    // icon 12 + 6 + total 90 = 108 on the left; ports 160 + 14 + update 170 = 344 on the
    // right; 14 between: 466.
    assert_eq!(needed(&LONG, &ALL), 466.0);
    assert_eq!(fit_status_bar(&LONG, 466.0), ALL);
    assert_eq!(fit_status_bar(&LONG, 5000.0), ALL);
}

#[test]
fn fit_drops_cpu_then_memory() {
    let narrow = Shown {
        update_wide: false,
        ..ALL
    };
    let collapsed = Shown {
        ports: PortsShown::Count,
        ..narrow
    };
    let memory_only = Shown {
        resources: ResourcesShown::MemoryOnly,
        ..collapsed
    };
    let icon_only = Shown {
        resources: ResourcesShown::IconOnly,
        ..memory_only
    };
    let no_ports = Shown {
        ports: PortsShown::None,
        ..icon_only
    };
    // Each step's width: the one before less what it saves.
    let steps = [
        (narrow, 416.0),      // the version: 170 → 120
        (collapsed, 306.0),   // the ports chip to its count: 160 → 50
        (memory_only, 261.0), // the CPU: 90 → 45
        (icon_only, 210.0),   // the memory and its gap: 51
        (no_ports, 146.0),    // the ports chip and its gap: 64
    ];
    let mut above = 466.0;
    for (shown, width) in steps {
        assert_eq!(needed(&LONG, &shown), width, "{shown:?}");
        assert_eq!(
            fit_status_bar(&LONG, above - 1.0),
            shown,
            "room {}",
            above - 1.0
        );
        assert_eq!(fit_status_bar(&LONG, width), shown, "room {width}");
        above = width;
    }
    // The icon and the short update pill always show, however little room there is.
    assert_eq!(
        needed(&LONG, &no_ports),
        RESOURCE_ICON + ITEM_GAP + LONG.update_narrow
    );
    assert_eq!(fit_status_bar(&LONG, 0.0), no_ports);
}
