// The Help menu (M11d): its items, its marking as the app's Help menu (so macOS adds its search
// box), which window a Help item acts on, and what Notifications Status… says.

use gpui::{Menu, MenuItem};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

use crate::{
    ReportIssue, ShowCommands, ShowLogs, ShowNotificationStatus, ShowShortcuts, ShowWelcome,
    ShowWelcomeTips,
};
use fuxx_ui::platform::native_notify::Permission;

/// The Help menu: the Welcome card, the two panels (Keyboard Shortcuts shows ⌘/, its binding),
/// the notification status and the tips card, then reporting an issue and the logs.
pub fn menu() -> Menu {
    Menu::new("Help").items([
        MenuItem::action("Welcome to fuxx", ShowWelcome),
        MenuItem::separator(),
        MenuItem::action("Keyboard Shortcuts", ShowShortcuts),
        MenuItem::action("fuxx Command Reference", ShowCommands),
        MenuItem::separator(),
        MenuItem::action("Notifications Status\u{2026}", ShowNotificationStatus),
        MenuItem::action("Show Tips Card", ShowWelcomeTips),
        MenuItem::separator(),
        MenuItem::action("Report an Issue\u{2026}", ReportIssue),
        MenuItem::action("Show Logs", ShowLogs),
    ])
}

/// Mark the menu bar's Help menu as the app's (`NSApplication.helpMenu`), so macOS puts its
/// search box at the top. GPUI marks only the Window menu, and rebuilds the whole bar on every
/// `set_menus`, so call this right after each one (GPUI sets the bar at once). Nothing off the
/// main thread or with no Help menu in the bar.
pub fn mark_help_menu() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let help = app
        .mainMenu()
        .and_then(|bar| bar.itemWithTitle(&NSString::from_str("Help")))
        .and_then(|item| item.submenu());
    if let Some(help) = help {
        app.setHelpMenu(Some(&help));
    }
}

/// Which window a Help item that needs one goes to, from each open window's facts: whether it
/// is a main fuxx window (its root is a `Workspace`) and whether it is the key window. The key
/// window if it is a main one; else the first main one (with a popped-out browser window or
/// Preferences in front); else none.
pub fn help_target(windows: &[(bool, bool)]) -> Option<usize> {
    windows
        .iter()
        .position(|&(main, key)| main && key)
        .or_else(|| windows.iter().position(|&(main, _)| main))
}

/// fuxx's own page in System Settings → Notifications (macOS may open only the list).
pub const NOTIFICATION_SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=io.github.fitzfitz.fuxx";

/// What Notifications Status… says: the sheet's title, its text, its buttons in order, and
/// which of them is Open System Settings (none when there is no such button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusMessage {
    pub title: &'static str,
    pub detail: &'static str,
    pub buttons: &'static [&'static str],
    pub settings_button: Option<usize>,
}

/// Open System Settings first, the button for when something is off.
const SETTINGS_FIRST: &[&str] = &["Open System Settings", "OK"];

/// Notifications Status…'s sheet for what macOS said (note 56's table): `bundled` (running as
/// fuxx.app) and the banner permission (`None`: no answer in time). Unbundled is always "Not
/// running as fuxx.app", whatever the permission.
pub fn status_message(bundled: bool, permission: Option<Permission>) -> StatusMessage {
    if !bundled {
        return StatusMessage {
            title: "Not running as fuxx.app",
            detail: "This fuxx was started outside its app, so macOS can't give it notifications \
                     of its own. It sends Script Editor banners instead.",
            buttons: &["OK"],
            settings_button: None,
        };
    }
    match permission {
        Some(Permission::Allowed) => StatusMessage {
            title: "fuxx sends its own notifications",
            detail: "Banners come from fuxx, and clicking one shows the terminal that raised it.",
            buttons: &["OK", "Open System Settings"],
            settings_button: Some(1),
        },
        Some(Permission::Denied) => StatusMessage {
            title: "fuxx's own notifications are off",
            detail: "macOS doesn't allow fuxx's banners, so fuxx sends Script Editor banners \
                     instead, without click-through. Turn fuxx on in System Settings \u{2192} \
                     Notifications.",
            buttons: SETTINGS_FIRST,
            settings_button: Some(0),
        },
        Some(Permission::NotDetermined) => StatusMessage {
            title: "Notifications not answered yet",
            detail: "Until you allow fuxx, it sends Script Editor banners instead.",
            buttons: SETTINGS_FIRST,
            settings_button: Some(0),
        },
        None => StatusMessage {
            title: "Couldn't read the notification setting",
            detail: "macOS didn't answer in time. Try again, or look in System Settings \u{2192} \
                     Notifications \u{2192} fuxx.",
            buttons: SETTINGS_FIRST,
            settings_button: Some(0),
        },
    }
}

/// The new-issue page for fuxx's public repo; the issue text follows `body=`.
const ISSUE_URL_BASE: &str = "https://github.com/fitzfitz/fuxx-cli/issues/new?body=";

/// The issue text filled in in advance. `os` is `sw_vers -productVersion`, or `None` if it failed.
pub fn issue_body(version: &str, os: Option<&str>) -> String {
    format!(
        "**What happened**\n\n\n**What you expected**\n\n\n---\nfuxx {version} \u{b7} macOS {}",
        os.unwrap_or("unknown")
    )
}

/// `issue_body` after `ISSUE_URL_BASE`, everything but `A-Z a-z 0-9 - . _ ~` as UTF-8 `%XX`.
pub fn issue_url(version: &str, os: Option<&str>) -> String {
    let mut url = String::from(ISSUE_URL_BASE);
    for byte in issue_body(version, os).bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

#[cfg(test)]
#[path = "help_menu_tests.rs"]
mod tests;
