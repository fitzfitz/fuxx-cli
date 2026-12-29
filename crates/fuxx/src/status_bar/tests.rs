use super::ports_item::forms as ports;
use super::resources_item::{RESOURCE_ICON, ResourcesShown, bar_text, forms as resources};
use super::update_item::{
    PILL, PILL_GAP, PILL_ICON, PILL_RADIUS, UPDATE_FILL, UPDATE_HOVER, UPDATE_TEXT,
    UPDATE_VERSION_ALPHA, forms as update,
};
use super::usage_item::forms as usage;
use super::*;
use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::resources::{Breakdown, Cost, MacUse};
use fuxx_workspace::status::Form;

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

/// M11bl: a finished agent tab with something still running says how many, with no age.
#[test]
fn the_bar_says_what_still_runs() {
    let prompt = ProgramState::Prompt;
    for status in [Status::Done, Status::Idle] {
        let word = agent_word(status, &prompt, 2);
        assert_eq!(word, StatusWord::StillRunning(2));
        assert!(!news(word));
        assert_eq!(word_text(word, None), "2 running");
    }
    assert_eq!(agent_word(Status::Done, &prompt, 0), StatusWord::Done);
    assert_eq!(agent_word(Status::Idle, &prompt, 0), StatusWord::Ready);
    let working = agent_word(Status::Working, &prompt, 0);
    assert_eq!(working, StatusWord::Working);
    let asking = agent_word(Status::Waiting, &prompt, 0);
    assert_eq!(asking, StatusWord::NeedsInput);
}

/// The bar the fit tests stand on: the resources' total (90 wide, 45 with the memory alone), the ports chip (160 wide, 50 as
/// its count alone; `pinned`: its popover open), an update with its version (170, 120 without); `strip`: the usage strip
/// (200, 120 without resets, 50 for one agent). The form each shows in `room`: resources, usage (3: none), ports, update.
fn fitted(strip: bool, pinned: bool, room: f32) -> [usize; 4] {
    let resources = resources(90.0, 45.0);
    let usage = usage(200.0, 120.0, 50.0);
    let ports = ports(160.0, 50.0, pinned);
    let update = update(170.0, 120.0);
    let none = [Form::gone()];
    let usage = if strip { usage.as_slice() } else { &none };
    let at = fit(
        &[
            (Side::Left, &resources),
            (Side::Right, usage),
            (Side::Right, &ports),
            (Side::Right, &update),
        ],
        ITEM_GAP,
        room,
    );
    [at[0], if strip { at[1] } else { 3 }, at[2], at[3]]
}

/// M11bc: the ports popover open, its chip (what it hangs from) stays, down to its count.
#[test]
fn ports_chip_stays_while_its_popover_is_open() {
    assert_eq!(fitted(false, false, 10.0)[2], 2, "gone");
    assert_eq!(fitted(false, true, 10.0)[2], 1, "its count");
}

/// 1.8 GB and 1.24 of 10 cores.
fn read() -> Breakdown<u8> {
    Breakdown {
        total: Cost {
            footprint: 1_932_735_283,
            cpu: 124.0,
        },
        owners: Vec::new(),
        mac: Some(MacUse {
            cores: 10,
            cpu: 300.0,
            memory_used: 1 << 34,
            memory_total: 24 << 30,
        }),
    }
}

#[test]
fn bar_text_full() {
    let read = Some(&read());
    assert_eq!(
        bar_text(read, ResourcesShown::Full).as_deref(),
        Some("1.8 GB \u{b7} 12%")
    );
}

#[test]
fn bar_text_memory_only() {
    let read = Some(&read());
    assert_eq!(
        bar_text(read, ResourcesShown::MemoryOnly).as_deref(),
        Some("1.8 GB")
    );
}

#[test]
fn bar_text_icon_only() {
    let read = Some(&read());
    assert_eq!(bar_text(read, ResourcesShown::IconOnly), None);
}

#[test]
fn no_read_yet_icon_only() {
    assert_eq!(bar_text(None::<&Breakdown<u8>>, ResourcesShown::Full), None);
    // Nothing measured: the icon's room alone on the left.
    for form in resources(0.0, 0.0) {
        assert_eq!(form.width, RESOURCE_ICON);
    }
}

/// M11ap: the usage strip gives way in the lead designer's order — its resets after the
/// ports collapse, one agent once the CPU has gone, gone just before the ports.
#[test]
fn the_usage_strip_gives_way_in_its_order() {
    let at = |room: f32| fitted(true, false, room);
    // Everything: the strip whole, before the ports (+ 14): 466 + 200 + 14.
    assert_eq!(at(680.0), [0, 0, 0, 0]);
    // Short of room: the version, the ports collapse, then the strip's resets; the total waits.
    assert_eq!(at(680.0 - 50.0 - 110.0 - 1.0), [0, 1, 1, 1]);
    // The CPU goes before the strip shows one agent, the memory after.
    assert_eq!(at(440.0 - 1.0), [1, 1, 1, 1]);
    assert_eq!(at(395.0 - 1.0), [1, 2, 1, 1]);
    assert_eq!(at(325.0 - 1.0), [2, 2, 1, 1]);
    // Gone before the ports.
    assert_eq!(at(274.0 - 1.0), [2, 3, 1, 1]);
    assert_eq!(at(10.0), [2, 3, 2, 1]);
}

#[test]
fn with_room_for_everything_everything_shows() {
    // icon 12 + 6 + total 90 = 108 on the left; ports 160 + 14 + update 170 = 344 on the
    // right; 14 between: 466.
    assert_eq!(fitted(false, false, 466.0), [0, 3, 0, 0]);
    assert_eq!(fitted(false, false, 5000.0), [0, 3, 0, 0]);
    assert_ne!(fitted(false, false, 465.0), [0, 3, 0, 0]);
}

#[test]
fn fit_drops_cpu_then_memory() {
    // Each step, and the width it needs: the one before less what it saves.
    let steps = [
        ([0, 3, 0, 1], 416.0), // the version: 170 → 120
        ([0, 3, 1, 1], 306.0), // the ports chip to its count: 160 → 50
        ([1, 3, 1, 1], 261.0), // the CPU: 90 → 45
        ([2, 3, 1, 1], 210.0), // the memory and its gap: 51
        ([2, 3, 2, 1], 146.0), // the ports chip and its gap: 64
    ];
    let mut above = 466.0;
    for (shown, width) in steps {
        for room in [above - 1.0, width] {
            assert_eq!(fitted(false, false, room), shown, "room {room}");
        }
        above = width;
    }
    // The icon and the short update pill always show, however little room there is.
    assert_eq!(fitted(false, false, 0.0), [2, 3, 2, 1]);
}
