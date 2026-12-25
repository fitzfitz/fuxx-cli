//! Festive snow (a chore after M11ba, 2026-12-08; design `docs/superpowers/specs/2026-12-08-festive-snow-design.md`):
//! from Dec 1 to Jan 6, snow falls behind every agent tab's chat and settles in a drift at the pane's bottom. This
//! file is the door. Must not: draw over messages or the agent box, redraw the chat, or run where it can't be seen.

/// The one line that takes festive snow out: `false` turns every entry point off.
pub const ON: bool = true;

pub mod snow;
pub mod snow_view;

pub use snow_view::{SnowColors, SnowView};

use gpui::{AnyElement, App, Entity, Global, IntoElement, ParentElement, Styled, div};

/// The Festive switch (`festive = on|off`, on by default): the app sets it with its settings
/// (`KitPrefs`), the snow reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Festive(pub bool);

impl Default for Festive {
    fn default() -> Self {
        Self(true)
    }
}

impl Global for Festive {}

impl Festive {
    /// The switch as set (on until the app sets it).
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    /// The `festive` lines (on by default; see `switch_from_entries`).
    pub fn from_entries(entries: &[fuxx_base::config::Entry]) -> (Self, Vec<String>) {
        let (on, warnings) = fuxx_base::config::switch_from_entries(entries, "festive", true);
        (Self(on), warnings)
    }
}

/// The screenshots' date while a scene sets one (`snow::date_for_shots`); without it no scene shows snow.
#[cfg(feature = "ui-shots")]
pub struct ShotsDate(pub (u32, u32));

#[cfg(feature = "ui-shots")]
impl gpui::Global for ShotsDate {}

/// The agent tab's pane with its snow under it while snow shows (`showing`); else the tab alone. The Workspace calls this for
/// every agent tab it embeds; the snow is a sibling of the cached tab, so a snow frame never redraws the chat.
pub fn behind_snow(snow: Option<Entity<SnowView>>, view: AnyElement, showing: bool) -> AnyElement {
    let Some(snow) = snow.filter(|_| showing) else {
        return view;
    };
    div()
        .relative()
        .size_full()
        .child(snow)
        .child(view)
        .into_any_element()
}

/// When snow first showed this run (`snow::DriftStart`), one for the app.
#[derive(Default)]
struct DriftStart(snow::DriftStart);

impl gpui::Global for DriftStart {}

/// The drift's height now: one level under every tab (chore 2026-12-08), from when snow first showed.
pub fn drift_height(cx: &mut App) -> f32 {
    let secs = cx
        .default_global::<DriftStart>()
        .0
        .secs(std::time::Instant::now());
    snow::drift_height(secs)
}

/// Whether snow shows now: built in (`ON`), the Festive switch on, and in season.
pub fn showing(cx: &App) -> bool {
    #[cfg(feature = "ui-shots")]
    let (month, day) = snow::date_for_shots(cx.try_global::<ShotsDate>().map(|d| d.0));
    #[cfg(not(feature = "ui-shots"))]
    let (month, day) = snow::today();
    ON && Festive::get(cx).0 && snow::in_season(month, day)
}
