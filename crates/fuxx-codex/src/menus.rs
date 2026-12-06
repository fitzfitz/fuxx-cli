//! Codex's menus in fuxx's terms: the modes (fuxx's names for Codex's approval presets, and its plan collaboration
//! mode), the model and effort options from `model/list`, and its usage windows. Owns: `Preset`, `PRESETS`, the
//! catalog and rate-window readers. Must not: hold session state.

use fuxx_acp::{Catalog, Choice, CommandInfo, ConfigOption, LimitStatus, ModeInfo, RateWindow};
use serde_json::{Value, json};

/// The option ids fuxx sets (`AcpAction::SetConfig`), and their categories in the catalog.
pub(crate) const MODEL: &str = "model";
pub(crate) const EFFORT: &str = "effort";
const MODEL_CATEGORY: &str = "model";
const EFFORT_CATEGORY: &str = "thought_level";

/// One mode: how Codex asks and what it may touch.
pub(crate) struct Preset {
    pub(crate) id: &'static str,
    name: &'static str,
    about: &'static str,
    /// `approvalPolicy` (on thread/start and every turn).
    pub(crate) approval: &'static str,
    /// `sandbox` on thread/start; its turn form is `sandbox_policy`.
    pub(crate) sandbox: &'static str,
    /// Codex's plan collaboration mode (it asks questions, changes nothing).
    pub(crate) plan: bool,
}

impl Preset {
    /// The turn's `sandboxPolicy`.
    pub(crate) fn sandbox_policy(&self) -> Value {
        let kind = match self.sandbox {
            "read-only" => "readOnly",
            "danger-full-access" => "dangerFullAccess",
            _ => "workspaceWrite",
        };
        json!({"type": kind})
    }
}

/// The modes, in menu order; `auto` is where a session starts.
pub(crate) const PRESETS: [Preset; 4] = [
    Preset {
        id: "read-only",
        name: "Read only",
        about: "Ask before every command and edit",
        approval: "untrusted",
        sandbox: "read-only",
        plan: false,
    },
    Preset {
        id: "auto",
        name: "Auto",
        about: "Edit and run commands in the workspace; ask before anything outside it",
        approval: "on-request",
        sandbox: "workspace-write",
        plan: false,
    },
    Preset {
        id: "full-access",
        name: "Full access",
        about: "Never ask; full disk and network access",
        approval: "never",
        sandbox: "danger-full-access",
        plan: false,
    },
    Preset {
        id: "plan",
        name: "Plan",
        about: "Plan first and ask questions; change nothing",
        approval: "on-request",
        sandbox: "workspace-write",
        plan: true,
    },
];

pub(crate) const START_MODE: &str = "auto";

/// The preset named `id`.
pub(crate) fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// One model of `model/list`, as fuxx needs it.
#[derive(Clone, Debug)]
pub(crate) struct Model {
    pub(crate) id: String,
    name: String,
    about: Option<String>,
    pub(crate) default: bool,
    pub(crate) efforts: Vec<String>,
    pub(crate) default_effort: Option<String>,
}

/// The models in a `model/list` answer (`data`); entries without an id are skipped.
pub(crate) fn models(result: &Value) -> Vec<Model> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    result
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = text(m, "id")?;
            Some(Model {
                name: text(m, "displayName").unwrap_or_else(|| id.clone()),
                about: text(m, "description"),
                default: m.get("isDefault").and_then(Value::as_bool).unwrap_or(false),
                efforts: m
                    .get("supportedReasoningEfforts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|e| text(e, "reasoningEffort"))
                    .collect(),
                default_effort: text(m, "defaultReasoningEffort"),
                id,
            })
        })
        .collect()
}

/// Codex's own commands fuxx runs as its requests (M11ay Task 0): name and what the `/` list says.
pub(crate) const OWN_COMMANDS: [(&str, &str); 2] = [
    ("review", "Review the uncommitted changes"),
    ("goal", "Set or show the goal"),
];

/// One skill of `skills/list`: picked as `$name`, sent as a `skill` input with its path.
#[derive(Clone, Debug)]
pub(crate) struct Skill {
    pub(crate) name: String,
    description: String,
    pub(crate) path: String,
}

/// The enabled skills in a `skills/list` answer (`data[].skills[]`); entries without a name or path are skipped.
pub(crate) fn skills(result: &Value) -> Vec<Skill> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    result["data"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|folder| folder["skills"].as_array().into_iter().flatten())
        .filter(|s| s["enabled"] != false)
        .filter_map(|s| {
            Some(Skill {
                name: text(s, "name")?,
                description: text(s, "description").unwrap_or_default(),
                path: text(s, "path")?,
            })
        })
        .collect()
}

/// The session's menus: the modes, the models, the chosen model's efforts, and the `/` list (its own commands, then
/// its skills).
pub(crate) fn catalog(
    mode: &str,
    models: &[Model],
    model: Option<&str>,
    effort: Option<&str>,
    skills: &[Skill],
) -> Catalog {
    let mut options = Vec::new();
    if let Some(current) = model {
        options.push(ConfigOption {
            id: MODEL.into(),
            name: "Model".into(),
            category: Some(MODEL_CATEGORY.into()),
            current: current.into(),
            choices: models
                .iter()
                .map(|m| Choice {
                    value: m.id.clone(),
                    name: m.name.clone(),
                    description: m.about.clone(),
                })
                .collect(),
        });
    }
    let chosen = models.iter().find(|m| Some(m.id.as_str()) == model);
    if let (Some(m), Some(current)) = (chosen, effort) {
        options.push(ConfigOption {
            id: EFFORT.into(),
            name: "Reasoning effort".into(),
            category: Some(EFFORT_CATEGORY.into()),
            current: current.into(),
            choices: m
                .efforts
                .iter()
                .map(|e| Choice {
                    value: e.clone(),
                    name: e.clone(),
                    description: None,
                })
                .collect(),
        });
    }
    Catalog {
        modes: PRESETS
            .iter()
            .map(|p| ModeInfo {
                id: p.id.into(),
                name: p.name.into(),
                description: Some(p.about.into()),
            })
            .collect(),
        current_mode: Some(mode.into()),
        options,
        commands: OWN_COMMANDS
            .iter()
            .map(|(name, about)| CommandInfo {
                name: (*name).into(),
                description: (*about).into(),
            })
            .chain(skills.iter().map(|s| CommandInfo {
                name: s.name.clone(),
                description: s.description.clone(),
            }))
            .collect(),
    }
}

/// The usage windows of an `account/rateLimits/updated` (`primary`, `secondary`).
pub(crate) fn rate_windows(params: &Value) -> Vec<RateWindow> {
    let limits = &params["rateLimits"];
    ["primary", "secondary"]
        .iter()
        .filter_map(|k| window(limits.get(k)?))
        .collect()
}

fn window(w: &Value) -> Option<RateWindow> {
    let used = w.get("usedPercent")?.as_f64()?;
    let minutes = w.get("windowDurationMins").and_then(Value::as_u64);
    let state = match used {
        u if u >= 100.0 => LimitStatus::Reached,
        u if u >= 80.0 => LimitStatus::Close,
        _ => LimitStatus::Fine,
    };
    Some(RateWindow {
        limit: window_name(minutes),
        state,
        resets_at: w.get("resetsAt").and_then(Value::as_i64),
        used_pct: Some(used.clamp(0.0, 100.0).round() as u8),
    })
}

/// A window's name from its length: "5-hour limit", "Weekly limit", "Monthly limit".
fn window_name(minutes: Option<u64>) -> String {
    match minutes {
        Some(m) if m < 24 * 60 => format!("{}-hour limit", m.div_ceil(60)),
        Some(m) if m == 7 * 24 * 60 => "Weekly limit".into(),
        Some(m) if m >= 28 * 24 * 60 => "Monthly limit".into(),
        Some(m) => format!("{}-day limit", m.div_ceil(24 * 60)),
        None => "Usage limit".into(),
    }
}
