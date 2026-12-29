use super::*;

#[test]
fn the_badge_has_the_designs_measures() {
    assert_eq!((BADGE, BADGE_RING, BADGE_OUT), (10.0, 2.5, 3.0));
}

/// Part 10 of the chores after M11q (your words: "the dot (on left) is too big and no gap
/// just like in right"): an idle dot is the small dot in a disc of the row's own colour (the
/// gap), as before M11al; working keeps its halo, Done its check on the row's colour.
#[test]
fn an_idle_badge_is_a_small_dot_in_the_rows_colour() {
    let (row, grey, green) = (
        Rgb {
            r: 20,
            g: 20,
            b: 30,
        },
        Rgb {
            r: 150,
            g: 150,
            b: 150,
        },
        Rgb {
            r: 80,
            g: 200,
            b: 90,
        },
    );
    let idle = BadgeLook::Dot {
        color: grey,
        halo: false,
    };
    assert_eq!(badge_fill(idle, row), (row, true), "the disc is the row's");
    let working = BadgeLook::Dot {
        color: green,
        halo: true,
    };
    assert_eq!(
        badge_fill(working, row),
        (crate::theme::mix(row, green, 0.35), false)
    );
    assert_eq!(badge_fill(BadgeLook::Check(grey), row), (row, true));
}

/// Chore (2026-11-17, "nothings running but sidebar is clored like somehting is actively
/// running"): colour means activity. Only Working keeps a bright dot (with its halo) and
/// Waiting its own colour; Done is a muted ✓, never a green dot; Idle is unchanged.
#[test]
fn a_badge_is_bright_only_while_something_happens() {
    let ui = crate::theme::Theme::default().ui();
    assert_eq!(
        badge_look(Status::Working, true, &ui),
        BadgeLook::Dot {
            color: ui.ring_working,
            halo: true
        }
    );
    assert_eq!(
        badge_look(Status::Waiting, true, &ui),
        BadgeLook::Dot {
            color: ui.ring_waiting,
            halo: false
        }
    );
    for running in [true, false] {
        assert_eq!(
            badge_look(Status::Done, running, &ui),
            BadgeLook::Check(ui.text_dim)
        );
    }
    assert_eq!(
        badge_look(Status::Idle, true, &ui),
        BadgeLook::Dot {
            color: ui.text_dim,
            halo: false
        }
    );
    assert_eq!(
        badge_look(Status::Idle, false, &ui),
        BadgeLook::Dot {
            color: ui.text_faint,
            halo: false
        }
    );
}
