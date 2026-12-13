use super::*;

#[test]
fn a_right_or_control_click_opens_the_menu_unless_the_program_takes_the_mouse() {
    let none = TermMode::empty();
    assert!(opens_menu(Button::Right, false, false, none));
    assert!(opens_menu(Button::Left, true, false, none));
    assert!(!opens_menu(Button::Left, false, false, none));
    assert!(!opens_menu(Button::Middle, true, false, none));
    // Mouse reporting on: the right press is the program's, ⇧ brings the menu back; ⌃-click
    // is the program's even with ⇧.
    assert!(!opens_menu(Button::Right, false, false, SGR));
    assert!(opens_menu(Button::Right, false, true, SGR));
    assert!(!opens_menu(Button::Left, true, false, SGR));
    assert!(!opens_menu(Button::Left, true, true, SGR));
}

const D: TermDims = TermDims { cols: 80, rows: 24 };
const SGR: TermMode = TermMode::MOUSE_REPORT_CLICK.union(TermMode::SGR_MOUSE);

#[test]
fn grid_point_clamps_and_picks_side() {
    assert_eq!(
        grid_point(25.0, 45.0, 10.0, 20.0, D, 0),
        (Point::new(Line(2), Column(2)), Side::Left)
    );
    assert_eq!(
        grid_point(29.0, 45.0, 10.0, 20.0, D, 0),
        (Point::new(Line(2), Column(2)), Side::Right)
    );
    assert_eq!(
        grid_point(5000.0, 9000.0, 10.0, 20.0, D, 0),
        (Point::new(Line(23), Column(79)), Side::Right)
    );
}

#[test]
fn grid_point_accounts_for_scrollback() {
    assert_eq!(
        grid_point(0.0, 45.0, 10.0, 20.0, D, 3).0,
        Point::new(Line(-1), Column(0))
    );
}

#[test]
fn scroll_accumulator_keeps_fractions() {
    let mut acc = ScrollAccumulator::default();
    assert_eq!(
        [
            acc.push(10.0, 20.0),
            acc.push(15.0, 20.0),
            acc.push(-30.0, 20.0)
        ],
        [0, 1, -1]
    );
}

#[test]
fn sgr_press_release_drag_and_wheel() {
    let m = Mods::default();
    assert_eq!(
        report(Button::Left, MouseAction::Press, m, 0, 0, SGR).unwrap(),
        b"\x1b[<0;1;1M"
    );
    assert_eq!(
        report(Button::Left, MouseAction::Release, m, 0, 0, SGR).unwrap(),
        b"\x1b[<0;1;1m"
    );
    let drag = SGR.union(TermMode::MOUSE_DRAG);
    assert_eq!(
        report(Button::Left, MouseAction::Drag, m, 4, 2, drag).unwrap(),
        b"\x1b[<32;5;3M"
    );
    assert_eq!(
        report(Button::WheelUp, MouseAction::Press, m, 0, 0, SGR).unwrap(),
        b"\x1b[<64;1;1M"
    );
}

#[test]
fn modifiers_add_bits() {
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    assert_eq!(
        report(Button::Right, MouseAction::Press, ctrl, 0, 0, SGR).unwrap(),
        b"\x1b[<18;1;1M"
    );
}

#[test]
fn normal_encoding_and_limit() {
    let normal = TermMode::MOUSE_REPORT_CLICK;
    let m = Mods::default();
    assert_eq!(
        report(Button::Left, MouseAction::Press, m, 0, 0, normal).unwrap(),
        vec![0x1b, b'[', b'M', 32, 33, 33]
    );
    assert_eq!(
        report(Button::Left, MouseAction::Release, m, 1, 2, normal).unwrap(),
        vec![0x1b, b'[', b'M', 35, 34, 35]
    );
    assert_eq!(
        report(Button::Left, MouseAction::Press, m, 223, 0, normal),
        None
    );
    let utf8 = normal.union(TermMode::UTF8_MOUSE);
    assert_eq!(
        report(Button::Left, MouseAction::Press, m, 223, 0, utf8).unwrap(),
        [b"\x1b[M ".as_slice(), "\u{100}".as_bytes(), b"!"].concat()
    );
}

#[test]
fn no_report_without_mouse_mode_and_drag_rules() {
    let m = Mods::default();
    assert_eq!(
        report(Button::Left, MouseAction::Press, m, 0, 0, TermMode::empty()),
        None
    );
    assert_eq!(report(Button::Left, MouseAction::Drag, m, 0, 0, SGR), None); // click-only mode
    assert_eq!(
        report(Button::WheelUp, MouseAction::Release, m, 0, 0, SGR),
        None
    );
    assert!(wants_mouse(SGR, false) && !wants_mouse(SGR, true));
}

#[test]
fn alt_scroll_sends_ss3_arrows() {
    assert_eq!(alt_scroll(2), b"\x1bOA\x1bOA".to_vec());
    assert_eq!(alt_scroll(-1), b"\x1bOB".to_vec());
}
