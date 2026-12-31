//! A `browser.*` request read into a command, and what one is refused or named with: a click's error, a screenshot's file.
//! Must not: reach a page (`browser_host` runs a command on the tab's page), or word an answer (`crate::answer`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use fuxx_wire::params::required_str;
use fuxx_wire::scripting::ApiError;

use fuxx_base::text::one_line;

use crate::device::Device;
use crate::dialog::Reply;
use crate::drive::{Act, Find, Ref};
use crate::pick::redact;
use params::*;

mod params;

/// A `browser.*` request: what it asks for, where the page must be for it, and why the agent does it, in its words.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: BrowserCommand,
    pub expect_url: Option<String>,
    pub why: Option<String>,
}

impl Step {
    pub fn parse(method: &str, p: &Value) -> Result<Self, ApiError> {
        let command = BrowserCommand::parse(method, p)?;
        let step = Self {
            expect_url: given(p, "expect_url")?,
            why: given(p, "why")?,
            command,
        };
        if step.expect_url.is_some() && !step.command.acts() {
            return Err(ApiError::bad_request(
                "expect_url is for what acts on a page",
            ));
        }
        Ok(step)
    }

    /// Whether the page at `url` is where this step means to act; what to say when it isn't.
    pub fn expects(&self, url: &str) -> Result<(), String> {
        match &self.expect_url {
            Some(expected) if !url.contains(expected.as_str()) => Err(format!(
                "the page is at {}, not {expected}: nothing was done",
                redact::address(&one_line(url))
            )),
            _ => Ok(()),
        }
    }
}

/// A command, its parameters checked.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserCommand {
    Open {
        url: String,
    },
    Snapshot,
    Act(Act),
    /// The file at `path` for the field `ref`.
    Upload {
        r#ref: Ref,
        path: PathBuf,
    },
    Find(Find),
    /// Shown to the person, and nothing done to it.
    Highlight(Ref),
    Read,
    Eval {
        js: String,
    },
    /// Until the page shows `text` and has an element matching `selector` (at least one is
    /// given), for at most `limit`.
    Wait {
        text: Option<String>,
        selector: Option<String>,
        limit: Duration,
    },
    /// To `path`, or a new file in the temp folder.
    Screenshot {
        path: Option<PathBuf>,
    },
    /// What the page's console said, or its scripts asked for, since the last look.
    Console,
    /// Or the request `n` in full (Chromium).
    Network {
        n: Option<u64>,
    },
    /// The page as on that screen; none: as large as its tab (Chromium).
    Device(Option<Device>),
    /// Where another program can speak to the page's browser (Chromium).
    Cdp,
    Url,
    /// The workspace's browser tabs; the `n`th from 1, to be used from now on; another one, blank without an address.
    Tabs,
    Tab {
        n: usize,
    },
    NewTab {
        url: Option<String>,
    },
    /// The answer to what the page asks.
    Dialog(Reply),
    Back,
    Reload,
    Close,
    /// The comments of the page shown, after `resolve` is taken away.
    Comments {
        resolve: Option<u32>,
    },
}

impl BrowserCommand {
    /// The command `method` asks for, with its parameters from `p`.
    pub fn parse(method: &str, p: &Value) -> Result<Self, ApiError> {
        let text = |key: &str| required_str(p, key).map(str::to_string);
        let on = |key: &str| reference(p, key);
        Ok(match method {
            "browser.open" => Self::Open { url: text("url")? },
            "browser.snapshot" => Self::Snapshot,
            "browser.click" => Self::Act(Act::Click(on("ref")?)),
            "browser.fill" => Self::Act(Act::Fill(on("ref")?, text("text")?)),
            "browser.press" => Self::Act(Act::Press(text("key")?)),
            "browser.hover" => Self::Act(Act::Hover(on("ref")?)),
            "browser.scroll" => Self::Act(Act::Scroll(scroll_params(p)?)),
            "browser.select" => Self::Act(Act::Select(on("ref")?, text("text")?)),
            "browser.check" => Self::Act(Act::Check(on("ref")?, true)),
            "browser.uncheck" => Self::Act(Act::Check(on("ref")?, false)),
            "browser.upload" => Self::Upload {
                r#ref: on("ref")?,
                path: full_path(required_str(p, "path")?)?,
            },
            "browser.drag" => Self::Act(Act::Drag {
                from: on("ref")?,
                to: on("to")?,
            }),
            "browser.find" => Self::Find(find_params(p)?),
            "browser.highlight" => Self::Highlight(on("ref")?),
            "browser.console" => Self::Console,
            "browser.network" => Self::Network {
                n: request_number(p)?,
            },
            "browser.device" => Self::Device(device(p)?),
            "browser.cdp" => Self::Cdp,
            "browser.tabs" => Self::Tabs,
            "browser.tab" => Self::Tab { n: tab_number(p)? },
            "browser.new_tab" => Self::NewTab {
                url: given(p, "url")?,
            },
            "browser.read" => Self::Read,
            "browser.eval" => Self::Eval { js: text("js")? },
            "browser.wait" => wait_params(p)?,
            "browser.screenshot" => Self::Screenshot {
                path: screenshot_path(p)?,
            },
            "browser.url" => Self::Url,
            "browser.dialog" => Self::Dialog(dialog_reply(p)?),
            "browser.back" => Self::Back,
            "browser.reload" => Self::Reload,
            "browser.close" => Self::Close,
            "browser.comments" => Self::Comments {
                resolve: comment_number(p)?,
            },
            other => {
                return Err(ApiError::unknown_method(format!(
                    "unknown method \"{other}\" (see system.version)"
                )));
            }
        })
    }

    /// Whether it can be done while the page stands still for an answer.
    pub fn goes_on_while_asked(&self) -> bool {
        matches!(
            self,
            Self::Dialog(_)
                | Self::Url
                | Self::Tabs
                | Self::Tab { .. }
                | Self::NewTab { .. }
                | Self::Close
                | Self::Cdp
                | Self::Comments { .. }
        )
    }

    /// Whether it uses the page, and so waits while the person has it: what acts on it, takes it elsewhere, or moves the
    /// agent's cursor.
    pub fn uses(&self) -> bool {
        self.acts() || matches!(self, Self::Open { .. } | Self::Highlight(_))
    }

    /// Whether it does something to a page that is there, and not only looks.
    pub fn acts(&self) -> bool {
        matches!(
            self,
            Self::Act(_)
                | Self::Upload { .. }
                | Self::Eval { .. }
                | Self::Dialog(_)
                | Self::Back
                | Self::Reload
                | Self::Close
                | Self::Device(_)
        )
    }
}

/// What a click, fill or press script answered: `{ok: true}`, or its error as it is, but an
/// unknown ref says to take a new snapshot.
pub fn action_answer(answer: &Value) -> Result<(), String> {
    match answer.get("error") {
        Some(error) => {
            let error = error
                .as_str()
                .map_or_else(|| error.to_string(), str::to_string);
            if error.starts_with("unknown ref ") {
                Err(format!("{error} (take a new snapshot)"))
            } else {
                Err(error)
            }
        }
        None if answer.get("ok") == Some(&Value::Bool(true)) => Ok(()),
        None => Err(format!("the page's answer isn't ok or an error: {answer}")),
    }
}

/// A screenshot's file when none is named: `fuxx-browser-<who>-<unix ms>.png` in `dir`, `who` as in `s4`.
pub fn screenshot_file(dir: &Path, who: &str, ms: u64) -> PathBuf {
    dir.join(format!("fuxx-browser-{who}-{ms}.png"))
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
