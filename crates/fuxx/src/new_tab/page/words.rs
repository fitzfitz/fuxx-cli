//! What Enter does on the New Tab page, in words. Must not: draw, or open anything.

use std::path::PathBuf;

use super::tab_item::Origin;
use crate::new_tab::last::LastThing;
use crate::new_tab::model::{Lit, MenuModel, NewKind, NewTabPlan};

/// The line under the icons for `lit`: its parts, and whether each is bold.
pub fn words(lit: Option<&Lit>, model: &MenuModel, origin: &Origin) -> Vec<(String, bool)> {
    let new = |what: &str, rest: String| {
        vec![
            ("New ".to_string(), false),
            (what.to_string(), true),
            (rest, false),
        ]
    };
    match lit {
        Some(Lit::Icon(NewKind::Terminal)) => match &origin.ssh {
            Some(host) => new("terminal", format!(" on {}", host.host)),
            None => new("terminal", in_folder(start(origin))),
        },
        Some(Lit::Icon(NewKind::Browser)) => new("browser", " tab".into()),
        Some(Lit::Icon(NewKind::File)) => vec![
            ("Open a ".into(), false),
            ("file".into(), true),
            (" in a tab".into(), false),
        ],
        Some(Lit::Agent(preset)) => {
            let agent = model.agents.iter().find(|a| a.preset == *preset);
            let Some(agent) = agent else {
                return Vec::new();
            };
            // ⌘T's: in its own folder, with the model and effort it carries over.
            let rest = if lit == model.like.as_ref() {
                like(origin)
            } else {
                in_folder(start(origin))
            };
            new(&agent.name, format!(" chat{rest}"))
        }
        // An agent with no preset to light: Enter still makes it.
        None => match &origin.plan {
            NewTabPlan::Agent { provider, .. } => new(provider, format!(" chat{}", like(origin))),
            _ => Vec::new(),
        },
        Some(Lit::Last(at)) => match model.last.get(*at).map(|row| &row.thing) {
            Some(LastThing::Chat { agent, title, .. }) => vec![
                ("Continue ".into(), false),
                (title.clone(), true),
                (format!(" with {agent}"), false),
            ],
            Some(LastThing::Page { title, .. }) => vec![
                ("Open ".into(), false),
                (title.clone(), true),
                (" again".into(), false),
            ],
            None => Vec::new(),
        },
        Some(Lit::Line(_)) => Vec::new(),
    }
}

/// The folder a new tab starts in, if one is known.
fn start(origin: &Origin) -> Option<&PathBuf> {
    origin.folder.as_ref().or(origin.project.as_ref())
}

/// " in fuxx-cli" (none known: nothing).
fn in_folder(folder: Option<&PathBuf>) -> String {
    let name = folder.and_then(|f| f.file_name());
    name.map(|n| format!(" in {}", n.to_string_lossy()))
        .unwrap_or_default()
}

/// " in fuxx-cli, Opus at high effort": where the agent you came from is, and what it is set to.
fn like(origin: &Origin) -> String {
    let NewTabPlan::Agent {
        provider,
        cwd,
        model,
        effort,
    } = &origin.plan
    else {
        return String::new();
    };
    let provider = fuxx_agent::providers::by_name(provider);
    let model = model.as_ref().map(|m| match provider {
        Some(p) => capital(&p.model_label(m)),
        None => capital(m),
    });
    let set = match (model, effort) {
        (Some(model), Some(effort)) => format!(", {model} at {effort} effort"),
        (Some(model), None) => format!(", {model}"),
        (None, Some(effort)) => format!(", {effort} effort"),
        (None, None) => String::new(),
    };
    in_folder(Some(cwd)) + &set
}

/// `text` with its first letter a capital.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
