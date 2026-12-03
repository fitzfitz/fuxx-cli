//! The session's menus as fuxx's catalog: the agent's model option's choices as models (each with the effort
//! option's levels), its `/` commands, its mode. Pure. Owns: the category names fuxx's menus read.

use crate::providers::{AgentCommand, Catalog, CommandKind, EffortChoice, ModelChoice};

/// The config option categories fuxx's model and effort menus map to.
pub(super) const MODEL: &str = "model";
pub(super) const EFFORT: &str = "thought_level";

pub(super) fn app_catalog(c: &fuxx_acp::Catalog) -> Catalog {
    let choices = |category: &str| {
        c.options
            .iter()
            .find(|o| o.category.as_deref() == Some(category))
            .map(|o| o.choices.clone())
    };
    let efforts: Vec<EffortChoice> = choices(EFFORT)
        .unwrap_or_default()
        .into_iter()
        .map(|choice| EffortChoice {
            level: choice.value,
            model_id: None,
        })
        .collect();
    Catalog {
        models: choices(MODEL)
            .unwrap_or_default()
            .into_iter()
            .map(|choice| ModelChoice {
                id: choice.value,
                label: choice.name,
                resolves_to: None,
                efforts: efforts.clone(),
            })
            .collect(),
        fallback_models: false,
        commands: c
            .commands
            .iter()
            .map(|cmd| AgentCommand {
                name: cmd.name.clone(),
                about: cmd.description.clone(),
                kind: CommandKind::Command,
                aliases: Vec::new(),
            })
            .collect(),
        // Each ACP tab pins its own mode (`Event::Mode`), so the store shared by a folder's tabs carries none (I3).
        mode: None,
    }
}
