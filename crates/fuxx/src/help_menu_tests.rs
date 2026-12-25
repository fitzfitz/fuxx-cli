use super::{
    ISSUE_URL_BASE, NOTIFICATION_SETTINGS_URL, help_target, issue_body, issue_url, status_message,
};
use fuxx_ui::platform::native_notify::Permission;

#[test]
fn help_goes_to_the_key_window_if_it_is_a_main_one() {
    // Preferences (or a popped-out page) is key: the main window behind it.
    assert_eq!(help_target(&[(false, true), (true, false)]), Some(1));
    // Two main windows: the key one.
    assert_eq!(help_target(&[(true, false), (true, true)]), Some(1));
    // No main window: nowhere.
    assert_eq!(help_target(&[(false, true)]), None);
    assert_eq!(help_target(&[]), None);
}

const SETTINGS_FIRST: &[&str] = &["Open System Settings", "OK"];

#[test]
fn allowed_says_fuxx_sends_its_own() {
    let m = status_message(true, Some(Permission::Allowed));
    assert_eq!(m.title, "fuxx sends its own notifications");
    assert_eq!(
        m.detail,
        "Banners come from fuxx, and clicking one shows the terminal that raised it."
    );
    assert_eq!(m.buttons, ["OK", "Open System Settings"]);
    assert_eq!(m.settings_button, Some(1));
}

#[test]
fn denied_says_they_are_off() {
    let m = status_message(true, Some(Permission::Denied));
    assert_eq!(m.title, "fuxx's own notifications are off");
    assert_eq!(
        m.detail,
        "macOS doesn't allow fuxx's banners, so fuxx sends Script Editor banners instead, \
             without click-through. Turn fuxx on in System Settings \u{2192} Notifications."
    );
    assert_eq!(m.buttons, SETTINGS_FIRST);
    assert_eq!(m.settings_button, Some(0));
}

#[test]
fn not_answered_says_so() {
    let m = status_message(true, Some(Permission::NotDetermined));
    assert_eq!(m.title, "Notifications not answered yet");
    assert_eq!(
        m.detail,
        "Until you allow fuxx, it sends Script Editor banners instead."
    );
    assert_eq!(m.buttons, SETTINGS_FIRST);
    assert_eq!(m.settings_button, Some(0));
}

#[test]
fn outside_the_app_there_is_only_ok() {
    let m = status_message(false, None);
    assert_eq!(m.title, "Not running as fuxx.app");
    assert_eq!(
        m.detail,
        "This fuxx was started outside its app, so macOS can't give it notifications of its \
             own. It sends Script Editor banners instead."
    );
    assert_eq!(m.buttons, ["OK"]);
    assert_eq!(m.settings_button, None);
    // Whatever the permission says, unbundled is that message.
    for permission in [
        Some(Permission::Allowed),
        Some(Permission::Denied),
        Some(Permission::NotDetermined),
    ] {
        assert_eq!(status_message(false, permission), m, "{permission:?}");
    }
}

#[test]
fn no_answer_in_time_says_it_couldnt_read_it() {
    let m = status_message(true, None);
    assert_eq!(m.title, "Couldn't read the notification setting");
    assert_eq!(
        m.detail,
        "macOS didn't answer in time. Try again, or look in System Settings \u{2192} \
             Notifications \u{2192} fuxx."
    );
    assert_eq!(m.buttons, SETTINGS_FIRST);
    assert_eq!(m.settings_button, Some(0));
}

#[test]
fn the_settings_button_opens_fuxxs_page() {
    assert_eq!(
        NOTIFICATION_SETTINGS_URL,
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=io.github.fitzfitz.fuxx"
    );
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn the_issue_body_ends_with_the_versions() {
    assert!(issue_body("0.4.0", Some("26.5")).ends_with("---\nfuxx 0.4.0 \u{b7} macOS 26.5"));
    assert!(issue_body("0.4.0", None).ends_with("---\nfuxx 0.4.0 \u{b7} macOS unknown"));
    assert!(issue_body("0.4.0", None).starts_with("**What happened**\n\n\n**What you expected**"));
}

#[test]
fn the_issue_url_is_encoded_and_decodes_back() {
    let url = issue_url("0.4.0", Some("26.5"));
    assert!(url.starts_with(ISSUE_URL_BASE));
    let encoded = &url[ISSUE_URL_BASE.len()..];
    for c in [' ', '\n', '&', '#', '\u{b7}'] {
        assert!(!encoded.contains(c), "raw {c:?}");
    }
    assert_eq!(percent_decode(encoded), issue_body("0.4.0", Some("26.5")));
}
