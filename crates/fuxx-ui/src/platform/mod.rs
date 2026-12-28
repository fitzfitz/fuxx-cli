//! The kit's macOS pieces (Arch 3a): banners through UserNotifications, the app icon, dragging a
//! link out to another app, Reduce motion and the window's visibility, key sounds, PNGs, waiting for a web view's
//! answer. GPUI-free platform code lives in `fuxx_base::platform` instead. Must
//! not: know which feature calls them.

pub mod app_icon;
pub mod drag_out;
pub mod native_notify;
pub mod png;
pub mod reduce_motion;
pub mod sounds;
pub mod web_answer;
