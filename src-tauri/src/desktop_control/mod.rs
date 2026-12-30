// pattern: Mixed (pure policy plus a small in-memory list of waiting cards)
//! Guard rails for desktop-control MCP servers such as `agent-desktop`: every tool that can change
//! the machine waits for a person's click, and the card they click shows what will be done.

use crate::actions::registry::{ActionInfo, ActionSource};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// The preset's server name. Every tool of a server with this name counts as desktop control.
const SERVER_NAME: &str = "agent-desktop";
const TOOL_PREFIX: &str = "desktop_";

/// Commands that only look. Anything else, including commands added later, needs a click.
const READ_ONLY: &[&str] = &[
    "find",
    "get",
    "is",
    "list_apps",
    "list_displays",
    "list_surfaces",
    "list_windows",
    "observe",
    "screenshot",
    "snapshot",
    "status",
    "version",
    "wait",
];

const MAX_ARGUMENT_CHARS: usize = 600;

/// True when the tool may change the machine and therefore must not run unasked.
pub fn requires_confirmation(action: &ActionInfo) -> bool {
    if action.source != ActionSource::Mcp {
        return false;
    }
    let name = action.name.to_ascii_lowercase().replace('-', "_");
    let prefixed = name.strip_prefix(TOOL_PREFIX);
    if prefixed.is_none() && action.server_name.as_deref() != Some(SERVER_NAME) {
        return false;
    }
    !READ_ONLY.contains(&prefixed.unwrap_or(&name))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DesktopConfirmation {
    pub approval_request_id: String,
    pub tool: String,
    pub server_name: String,
    /// One `name: value` pair per line, shortened so the card stays readable.
    pub arguments: String,
}

static WAITING: Mutex<Vec<DesktopConfirmation>> = Mutex::new(Vec::new());

fn waiting_list() -> std::sync::MutexGuard<'static, Vec<DesktopConfirmation>> {
    WAITING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Takes the card down when dropped, so a cancelled turn cannot leave one behind.
pub struct WaitingCard(String);

impl Drop for WaitingCard {
    fn drop(&mut self) {
        waiting_list().retain(|card| card.approval_request_id != self.0);
    }
}

fn describe_arguments(args: &HashMap<String, String>) -> String {
    let text = args
        .iter()
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect::<Vec<_>>()
        .join("\n");
    match text.char_indices().nth(MAX_ARGUMENT_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// Lists a card for a tool that is about to wait for approval. Other tools get none.
pub fn hold(
    action: Option<&ActionInfo>,
    args: &HashMap<String, String>,
    approval_request_id: &str,
) -> Option<WaitingCard> {
    let action = action.filter(|action| requires_confirmation(action))?;
    waiting_list().push(DesktopConfirmation {
        approval_request_id: approval_request_id.to_string(),
        tool: action.name.clone(),
        server_name: action.server_name.clone().unwrap_or_default(),
        arguments: describe_arguments(args),
    });
    Some(WaitingCard(approval_request_id.to_string()))
}

pub fn waiting() -> Vec<DesktopConfirmation> {
    waiting_list().clone()
}

/// True for the chat tool event that announces a waiting card, so its window can be shown.
pub fn announces_card(payload: &Value) -> bool {
    if payload.get("approval_status").and_then(Value::as_str) != Some("requested") {
        return false;
    }
    let Some(id) = payload.get("approval_request_id").and_then(Value::as_str) else {
        return false;
    };
    waiting_list()
        .iter()
        .any(|card| card.approval_request_id == id)
}

#[cfg(test)]
mod tests;
