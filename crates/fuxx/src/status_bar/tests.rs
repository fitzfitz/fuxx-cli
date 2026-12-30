use super::left_end::LEFT_ICON;
use super::ports_item::forms as ports;
use super::resources_item::{ResourcesShown, bar_text, forms as resources};
use super::update_item::{
    PILL, PILL_GAP, PILL_ICON, PILL_RADIUS, UPDATE_FILL, UPDATE_HOVER, UPDATE_TEXT,
    UPDATE_VERSION_ALPHA, forms as update,
};
use super::usage_item::{forms as usage, ring_ink, ring_track};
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
        (20.0, 10.0, 12.0, 6.0)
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

/// The bar the fit tests stand on: the resources' total (90 wide, 45 with the memory alone), the ports (160 wide, 50 as their
/// count alone), an update with its version (170, 120 without, 28 as its icon); `strip`: the usage strip (120, 50 for one agent). The
/// form each shows in `room`: resources, ports, usage (2: gone, 3: no strip at all), update.
fn fitted(strip: bool, room: f32) -> [usize; 4] {
    let resources = resources(90.0, 45.0);
    let usage = usage(120.0, 50.0);
    let ports = ports(160.0, 50.0);
    let update = update(170.0, 120.0, 28.0);
    let none = [Form::gone()];
    let usage = if strip { usage.as_slice() } else { &none };
    let at = fit(
        &[
            (Side::Left, &resources),
            (Side::Left, &ports),
            (Side::Right, usage),
            (Side::Right, &update),
        ],
        ITEM_GAP,
        room,
    );
    [at[0], at[1], if strip { at[2] } else { 3 }, at[3]]
}

/// M11bo: the ports are always there, down to their icon and number.
#[test]
fn ports_never_leave_the_bar() {
    let icon_and_number = 50.0;
    for room in 0..700 {
        for strip in [false, true] {
            let form = fitted(strip, room as f32)[1];
            let width = ports(160.0, icon_and_number)[form].width;
            assert!(width >= icon_and_number, "{room} wide: {width}");
        }
    }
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
        assert_eq!(form.width, LEFT_ICON);
    }
}

/// M11ap, rings since 2026-12-30: the strip gives way to one agent's ring once the CPU has gone, and goes after the memory.
#[test]
fn the_usage_strip_gives_way_in_its_order() {
    let at = |room: f32| fitted(true, room);
    // Everything: the strip whole, before the update (+ 14): 466 + 120 + 14.
    assert_eq!(at(600.0), [0, 0, 0, 0]);
    // Short of room: the version, then the ports collapse.
    assert_eq!(at(600.0 - 50.0 - 1.0), [0, 1, 0, 1]);
    // The CPU goes before the strip shows one agent, the memory after.
    assert_eq!(at(440.0 - 1.0), [1, 1, 0, 1]);
    assert_eq!(at(395.0 - 1.0), [1, 1, 1, 1]);
    assert_eq!(at(325.0 - 1.0), [2, 1, 1, 1]);
    assert_eq!(at(274.0 - 1.0), [2, 1, 2, 1]);
}

#[test]
fn with_room_for_everything_everything_shows() {
    // icon 12 + 6 + total 90, 14, ports 160 = 282 on the left; the update's 170 on the right; 14 between: 466.
    assert_eq!(fitted(false, 466.0), [0, 0, 3, 0]);
    assert_eq!(fitted(false, 5000.0), [0, 0, 3, 0]);
    assert_ne!(fitted(false, 465.0), [0, 0, 3, 0]);
}

#[test]
fn fit_drops_cpu_then_memory() {
    // Each step, and the width it needs: the one before less what it saves.
    let steps = [
        ([0, 0, 3, 1], 416.0), // the version: 170 → 120
        ([0, 1, 3, 1], 306.0), // the ports to their count: 160 → 50
        ([1, 1, 3, 1], 261.0), // the CPU: 90 → 45
        ([2, 1, 3, 1], 210.0), // the memory and its gap: 51
    ];
    let mut above = 466.0;
    for (shown, width) in steps {
        for room in [above - 1.0, width] {
            assert_eq!(fitted(false, room), shown, "room {room}");
        }
        above = width;
    }
}

/// Chore 2026-12-30: the bar has the window's width less the sidebar's, so the pill can end as its icon, last of all.
#[test]
fn the_update_pill_ends_as_its_icon() {
    // The gauge 12, the ports' number 50 and the short pill 120, 14 between each: 210.
    assert_eq!(fitted(true, 210.0), [2, 1, 2, 1]);
    assert_eq!(fitted(true, 209.0), [2, 1, 2, 2]);
    // The gauge, the ports' number and the pill's icon always show, however little room there is.
    assert_eq!(fitted(true, 0.0), [2, 1, 2, 2]);
    assert_eq!(fitted(false, 0.0), [2, 1, 3, 2]);
}

/// Chore 2026-12-30: a ring is quiet until its agent nears a limit; in every theme it is seen on the row and on the grounds
/// under it.
#[test]
fn a_rings_colour_says_only_who_is_near_a_limit() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let ink = |used| ring_ink(used, &theme);
        let [quiet, caution, critical] = [0, 70, 90].map(ink);
        assert_eq!(quiet, ui.text_dim, "{name}");
        assert_eq!(ink(69), quiet, "{name}");
        assert_eq!(ink(89), caution, "{name}");
        assert_eq!(ink(100), critical, "{name}");
        assert_ne!(caution, quiet, "{name}");
        assert_ne!(critical, caution, "{name}");
        for ground in [ui.sidebar_background, ui.row_hover, ui.row_active] {
            for c in [caution, critical] {
                let ratio = fuxx_ui::theme::tokens::contrast(c, ground);
                assert!(ratio >= fuxx_ui::theme::tokens::MARK_MIN, "{name}: {ratio}");
            }
            // An empty ring (0 %, or still reading) shows on the strip's hovered and open ground too.
            let ratio = fuxx_ui::theme::tokens::contrast(ring_track(&theme), ground);
            assert!(
                ratio >= fuxx_ui::theme::tokens::QUIET_LINE_MIN,
                "{name}: the empty ring is {ratio:.2}"
            );
        }
    }
}

/// Chore 2026-12-30: the memory and the ports stand by the usage while the sidebar's buttons have the row's left end, and
/// take that end as the sidebar goes.
#[test]
fn the_left_items_move_over_as_the_sidebar_goes() {
    assert_eq!(parts(1.0), (1.0, 0.0));
    assert_eq!(parts(0.0), (0.0, 1.0));
    for shown in [0.0, 0.2, 0.5, 0.9, 1.0] {
        let (before, after) = parts(shown);
        assert_eq!(before, shown);
        assert!((before + after - 1.0).abs() < 1e-6, "{shown}: all the room");
    }
}

#[test]
fn the_status_has_the_room_beside_the_sidebar() {
    let ends = 2.0 * PAD + SLACK;
    assert_eq!(row_room(1000.0, 290.0, 1.0), 1000.0 - 290.0 - ends);
    assert_eq!(row_room(1000.0, 290.0, 0.5), 1000.0 - 145.0 - ends);
    assert_eq!(row_room(1000.0, 290.0, 0.0), 1000.0 - ends);
    // A window narrower than its sidebar.
    assert_eq!(row_room(300.0, 400.0, 1.0), 0.0);
}
