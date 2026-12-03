//! ACP's drafts on the wire: a question form (`elicitation/create`) read as questions and answered, a subagent's
//! state (`subagent_update`) and a message between sessions (`session_message`). Owns: those shapes; the form's
//! JSON Schema stays here. Must not: keep state (the session does).

use super::Payload;
use crate::event::{FormAnswer, FormOption, FormQuestion};
use crate::ids::{SessionId, ToolCallId};
use crate::wire::updates::ContentBlock;
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// `elicitation/create`'s params.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ElicitationCreate {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    tool_call_id: Option<String>,
    #[serde(default)]
    pub(crate) message: String,
    #[serde(default)]
    requested_schema: Option<Value>,
}

/// One field of a form, as fuxx can draw it.
enum Field {
    Choice {
        options: Vec<FormOption>,
        multi: bool,
    },
    Text,
}

impl ElicitationCreate {
    pub(crate) fn call(&self) -> Option<ToolCallId> {
        self.tool_call_id.clone().map(ToolCallId)
    }

    /// The form as questions: each choice field one question, a text field the "other" words of the choice it is
    /// named after (`<key>_…`) or a question of its own. None when fuxx can't draw it (not a form, no fields, or a
    /// field that is neither a choice nor text).
    pub(crate) fn questions(&self) -> Option<Vec<FormQuestion>> {
        if self.mode.as_deref().is_some_and(|m| m != "form") {
            return None;
        }
        let properties = self
            .requested_schema
            .as_ref()?
            .get("properties")?
            .as_object()?;
        let mut questions: Vec<FormQuestion> = Vec::new();
        let mut texts = Vec::new();
        for (key, prop) in properties {
            match field(prop)? {
                Field::Choice { options, multi } => {
                    questions.push(question(key, prop, options, multi))
                }
                Field::Text => texts.push((key, prop)),
            }
        }
        for (key, prop) in texts {
            let owner = questions.iter_mut().find(|q| {
                q.other_key.is_none()
                    && !q.options.is_empty()
                    && key.starts_with(&format!("{}_", q.key))
            });
            match owner {
                Some(q) => q.other_key = Some(key.clone()),
                None => {
                    let mut q = question(key, prop, Vec::new(), false);
                    q.other_key = Some(key.clone());
                    questions.push(q);
                }
            }
        }
        (!questions.is_empty()).then_some(questions)
    }
}

fn question(key: &str, prop: &Value, options: Vec<FormOption>, multi: bool) -> FormQuestion {
    FormQuestion {
        key: key.to_string(),
        title: prop["title"].as_str().unwrap_or_default().to_string(),
        description: prop["description"].as_str().map(String::from),
        options,
        multi,
        other_key: None,
    }
}

fn field(prop: &Value) -> Option<Field> {
    match prop["type"].as_str() {
        Some("string") => Some(match options(prop) {
            Some(options) => Field::Choice {
                options,
                multi: false,
            },
            None => Field::Text,
        }),
        Some("array") => options(&prop["items"]).map(|options| Field::Choice {
            options,
            multi: true,
        }),
        _ => None,
    }
}

/// A field's options: `oneOf` / `anyOf` (`const`, `title`, `description`), else `enum`.
fn options(prop: &Value) -> Option<Vec<FormOption>> {
    if let Some(list) = prop["oneOf"]
        .as_array()
        .or_else(|| prop["anyOf"].as_array())
    {
        return Some(
            list.iter()
                .filter_map(|o| {
                    let value = o["const"].as_str()?.to_string();
                    let label = o["title"]
                        .as_str()
                        .map_or_else(|| value.clone(), String::from);
                    Some(FormOption {
                        value,
                        label,
                        description: o["description"].as_str().map(String::from),
                    })
                })
                .collect(),
        );
    }
    let list = prop["enum"].as_array()?;
    Some(
        list.iter()
            .filter_map(Value::as_str)
            .map(|v| FormOption {
                value: v.to_string(),
                label: v.to_string(),
                description: None,
            })
            .collect(),
    )
}

/// The answer to a form: each question's pick(s) and its own words.
pub(crate) fn accept(questions: &[FormQuestion], answers: &[FormAnswer]) -> Payload {
    let mut content = Map::new();
    for answer in answers {
        let Some(q) = questions.iter().find(|q| q.key == answer.key) else {
            continue;
        };
        if q.multi {
            content.insert(q.key.clone(), json!(answer.picked));
        } else if let (false, Some(pick)) = (q.options.is_empty(), answer.picked.first()) {
            content.insert(q.key.clone(), json!(pick));
        }
        if let (Some(key), Some(words)) = (
            &q.other_key,
            answer.other.as_deref().filter(|w| !w.trim().is_empty()),
        ) {
            content.insert(key.clone(), json!(words));
        }
    }
    Payload(json!({"action": "accept", "content": content}))
}

/// Not answered: the agent goes on without.
pub(crate) fn decline() -> Payload {
    Payload(json!({"action": "decline"}))
}

/// Withdrawn: the turn is being stopped.
pub(crate) fn cancel() -> Payload {
    Payload(json!({"action": "cancel"}))
}

/// `subagent_update`: a child session's state.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireSubagent {
    pub(crate) session_id: SessionId,
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) description: Option<String>,
    #[serde(default)]
    capabilities: Option<Map<String, Value>>,
    #[serde(default)]
    pub(crate) state: Option<WireSubState>,
}

impl WireSubagent {
    pub(crate) fn can_cancel(&self) -> bool {
        self.capabilities
            .as_ref()
            .is_some_and(|c| c.contains_key("cancel"))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireSubState {
    pub(crate) state: String,
    #[serde(default)]
    pub(crate) stop_reason: Option<String>,
}

/// `session_message`: a message from one session to another (main ↔ subagent).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireSessionMessage {
    pub(crate) sender_session_id: SessionId,
    pub(crate) recipient_session_id: SessionId,
    #[serde(default)]
    pub(crate) message_id: Option<String>,
    #[serde(default)]
    content: Vec<ContentBlock>,
}

impl WireSessionMessage {
    pub(crate) fn text(&self) -> String {
        self.content.iter().filter_map(ContentBlock::text).collect()
    }
}
