// pattern: Functional Core
//! Shared Pet Protocol v1 wire types. This file is compiled into both the
//! desktop crate and the standalone `pawchan-hook` binary, so it must stay
//! free of Tauri, filesystem, and clock dependencies.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 1;
pub const RUNTIME_DIR_NAME: &str = "harness";
pub const RUNTIME_FILE_NAME: &str = "runtime.json";
pub const DEFAULT_APPROVAL_TIMEOUT_SECS: u64 = 120;
pub const MAX_APPROVAL_TIMEOUT_SECS: u64 = 600;
pub const MAX_SUMMARY_CHARS: usize = 240;
pub const MAX_DETAIL_CHARS: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessKind {
    ClaudeCode,
    Codex,
    Antigravity,
    DeepseekHarness,
    Openclaw,
    Hermes,
    Cursor,
    Opencode,
}

impl HarnessKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::DeepseekHarness => "deepseek-harness",
            Self::Openclaw => "openclaw",
            Self::Hermes => "hermes",
            Self::Cursor => "cursor",
            Self::Opencode => "opencode",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "claude" | "claude-code" => Some(Self::ClaudeCode),
            "codex" => Some(Self::Codex),
            "antigravity" | "agy" => Some(Self::Antigravity),
            "deepseek" | "deepseek-harness" | "dsh" => Some(Self::DeepseekHarness),
            "openclaw" | "claw" => Some(Self::Openclaw),
            "hermes" => Some(Self::Hermes),
            "cursor" => Some(Self::Cursor),
            "opencode" => Some(Self::Opencode),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum HarnessState {
    Idle,
    Thinking,
    Reading,
    Coding,
    RunningTool,
    SubagentJuggle,
    Compacting,
    WaitingApproval,
    Done,
    Error,
}

impl HarnessState {
    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace('-', "_");
        match normalized.as_str() {
            "idle" => Some(Self::Idle),
            "thinking" => Some(Self::Thinking),
            "reading" => Some(Self::Reading),
            "coding" => Some(Self::Coding),
            "running_tool" => Some(Self::RunningTool),
            "subagent_juggle" => Some(Self::SubagentJuggle),
            "compacting" => Some(Self::Compacting),
            "waiting_approval" => Some(Self::WaitingApproval),
            "done" => Some(Self::Done),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    /// Higher values win when several sessions report at the same time.
    pub fn priority(self) -> u8 {
        match self {
            Self::WaitingApproval => 9,
            Self::Error => 8,
            Self::RunningTool => 7,
            Self::SubagentJuggle => 6,
            Self::Coding => 5,
            Self::Reading => 4,
            Self::Thinking => 3,
            Self::Compacting => 2,
            Self::Done => 1,
            Self::Idle => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HarnessEvent {
    pub harness: HarnessKind,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub model_name: Option<String>,
    pub state: HarnessState,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub active_subagents: u32,
    #[serde(default)]
    pub timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HarnessStateSnapshot {
    pub harness: Option<HarnessKind>,
    pub session_id: Option<String>,
    pub model_name: Option<String>,
    pub state: HarnessState,
    pub summary: String,
    pub active_subagents: u32,
    pub timestamp: String,
    pub active_sessions: u32,
}

impl HarnessStateSnapshot {
    pub fn idle() -> Self {
        Self {
            harness: None,
            session_id: None,
            model_name: None,
            state: HarnessState::Idle,
            summary: String::new(),
            active_subagents: 0,
            timestamp: String::new(),
            active_sessions: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessApprovalRequest {
    pub harness: HarnessKind,
    #[serde(default)]
    pub session_id: String,
    pub tool_name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PendingApproval {
    pub id: String,
    pub harness: HarnessKind,
    pub session_id: String,
    pub tool_name: String,
    pub summary: String,
    pub detail: String,
    pub timeout_secs: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Allow,
    Deny,
    Timeout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ApprovalResolution {
    pub id: String,
    pub decision: ApprovalDecision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl ApprovalResolution {
    pub fn timeout(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            decision: ApprovalDecision::Timeout,
            reason: Some("approval request timed out".to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessRuntimeInfo {
    pub protocol_version: u32,
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

pub fn truncate_chars(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    let mut chars = trimmed.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

pub fn normalize_event(mut event: HarnessEvent) -> HarnessEvent {
    let session = truncate_chars(&event.session_id, 96);
    event.session_id = if session.is_empty() {
        event.harness.as_str().to_string()
    } else {
        session
    };
    event.model_name = event
        .model_name
        .map(|value| truncate_chars(&value, 96))
        .filter(|value| !value.is_empty());
    event.summary = truncate_chars(&event.summary, MAX_SUMMARY_CHARS);
    event.timestamp = event.timestamp.trim().to_string();
    event
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeHookAction {
    Event(HarnessEvent),
    Approval(HarnessApprovalRequest),
    Ignore,
}

fn string_field(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
}

fn compact_json(value: &Value, max_chars: usize) -> String {
    match value {
        Value::Null => String::new(),
        Value::Object(map) if map.is_empty() => String::new(),
        _ => serde_json::to_string(value)
            .map(|text| truncate_chars(&text, max_chars))
            .unwrap_or_default(),
    }
}

fn tool_target(tool: &str, input: &Value) -> Option<String> {
    if let Some(text) = input.as_str() {
        let first = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())?;
        return Some(truncate_chars(&format!("{tool}: {first}"), 140));
    }
    let object = input.as_object()?;
    for key in [
        "command",
        "CommandLine",
        "commandLine",
        "file_path",
        "FilePath",
        "TargetFile",
        "target_file",
        "AbsolutePath",
        "Path",
        "path",
        "notebook_path",
        "pattern",
        "Pattern",
        "url",
        "Url",
        "query",
        "Query",
        "description",
        "prompt",
    ] {
        if let Some(Value::String(value)) = object.get(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(truncate_chars(&format!("{tool}: {trimmed}"), 140));
            }
        }
    }
    None
}

fn pre_tool_state(tool: &str) -> (HarnessState, u32) {
    match tool.trim().to_ascii_lowercase().as_str() {
        // Claude Code and shared tool names.
        "read" | "glob" | "grep" | "ls" | "webfetch" | "websearch" => (HarnessState::Reading, 0),
        "edit" | "multiedit" | "write" | "notebookedit" => (HarnessState::Coding, 0),
        "task" | "agent" => (HarnessState::SubagentJuggle, 1),
        // Antigravity tool names.
        "read_file" | "view_file" | "find_by_name" | "grep_search" | "search_web" | "list_dir" => {
            (HarnessState::Reading, 0)
        }
        "edit_file" | "write_file" | "replace_file_content" | "multi_replace_file_content" => {
            (HarnessState::Coding, 0)
        }
        "invoke_subagent" => (HarnessState::SubagentJuggle, 1),
        "run_command" => (HarnessState::RunningTool, 0),
        // Codex tool names.
        "apply_patch" => (HarnessState::Coding, 0),
        "shell" | "exec_command" | "write_stdin" => (HarnessState::RunningTool, 0),
        _ => (HarnessState::RunningTool, 0),
    }
}

/// Translate a Claude Code hook payload into the unified Pet Protocol action.
pub fn map_claude_hook(payload: &Value) -> ClaudeHookAction {
    let Some(event_name) = payload.get("hook_event_name").and_then(Value::as_str) else {
        return ClaudeHookAction::Ignore;
    };
    let session_id =
        string_field(payload, "session_id").unwrap_or_else(|| "claude-code".to_string());
    let model_name = string_field(payload, "model").or_else(|| string_field(payload, "model_name"));
    let tool_name = string_field(payload, "tool_name");
    let tool_input = payload.get("tool_input").unwrap_or(&Value::Null);

    let make_event = |state: HarnessState, summary: String, active_subagents: u32| {
        ClaudeHookAction::Event(HarnessEvent {
            harness: HarnessKind::ClaudeCode,
            session_id: session_id.clone(),
            model_name: model_name.clone(),
            state,
            summary,
            active_subagents,
            timestamp: String::new(),
        })
    };

    match event_name {
        "SessionStart" => make_event(HarnessState::Idle, "Session started".into(), 0),
        "SessionEnd" => make_event(HarnessState::Idle, "Session ended".into(), 0),
        "UserPromptSubmit" => {
            let prompt = string_field(payload, "prompt").unwrap_or_default();
            let summary = if prompt.is_empty() {
                "New prompt".to_string()
            } else {
                truncate_chars(&prompt, 120)
            };
            make_event(HarnessState::Thinking, summary, 0)
        }
        "PreToolUse" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            let summary = tool_target(&tool, tool_input).unwrap_or_else(|| tool.clone());
            let (state, active_subagents) = pre_tool_state(&tool);
            make_event(state, summary, active_subagents)
        }
        "PostToolUse" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            make_event(HarnessState::Thinking, format!("Finished {tool}"), 0)
        }
        // Cancelling a tool is the user's choice, not a failure.
        "PostToolUseFailure"
            if payload.get("is_interrupt").and_then(Value::as_bool) == Some(true) =>
        {
            make_event(HarnessState::Thinking, "Interrupted".into(), 0)
        }
        "PostToolUseFailure" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            make_event(HarnessState::Error, format!("{tool} failed"), 0)
        }
        "PermissionRequest" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            let summary = tool_target(&tool, tool_input)
                .unwrap_or_else(|| format!("{tool} requires approval"));
            ClaudeHookAction::Approval(HarnessApprovalRequest {
                harness: HarnessKind::ClaudeCode,
                session_id,
                tool_name: tool,
                summary,
                detail: compact_json(tool_input, MAX_DETAIL_CHARS),
                timeout_secs: None,
            })
        }
        "SubagentStart" => make_event(HarnessState::SubagentJuggle, "Subagent started".into(), 1),
        "SubagentStop" => make_event(HarnessState::Thinking, "Subagent finished".into(), 0),
        "PreCompact" => make_event(HarnessState::Compacting, "Compacting conversation".into(), 0),
        "Stop" => make_event(HarnessState::Done, "Task completed".into(), 0),
        "StopFailure" => make_event(HarnessState::Error, "Claude Code stopped early".into(), 0),
        "Notification" => {
            let message = string_field(payload, "message").unwrap_or_default();
            let lowered = message.to_ascii_lowercase();
            if lowered.contains("permission")
                || lowered.contains("approval")
                || lowered.contains("waiting")
            {
                make_event(
                    HarnessState::WaitingApproval,
                    if message.is_empty() {
                        "Waiting for approval".to_string()
                    } else {
                        truncate_chars(&message, 120)
                    },
                    0,
                )
            } else {
                make_event(
                    HarnessState::Thinking,
                    if message.is_empty() {
                        "Notification".to_string()
                    } else {
                        truncate_chars(&message, 120)
                    },
                    0,
                )
            }
        }
        _ => ClaudeHookAction::Ignore,
    }
}

fn payload_string(payload: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| string_field(payload, key))
}

fn payload_event_name(payload: &Value) -> Option<String> {
    payload_string(
        payload,
        &["hook_event_name", "hookEventName", "event", "event_name", "type"],
    )
}

fn normalize_event_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

const SESSION_ID_KEYS: &[&str] = &[
    "session_id",
    "sessionId",
    "conversation_id",
    "conversationId",
    "thread_id",
    "threadId",
];
const MODEL_NAME_KEYS: &[&str] = &["model", "model_name", "modelName"];
const PROMPT_KEYS: &[&str] = &[
    "prompt",
    "user_prompt",
    "userPrompt",
    "lastUserInput",
    "last_user_input",
    "message",
];

/// Resolve a tool name and its arguments from either the flat hook shape
/// (`tool_name` / `tool_input`) or Antigravity's nested `toolCall` object
/// (`{ "name": "run_command", "args": { "CommandLine": "..." } }`).
fn tool_call_fields(payload: &Value) -> (Option<String>, Value) {
    let nested = payload
        .get("toolCall")
        .or_else(|| payload.get("tool_call"));
    let name = payload_string(payload, &["tool_name", "toolName", "tool"]).or_else(|| {
        nested
            .and_then(|call| call.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string)
    });
    let raw_input = payload
        .get("tool_input")
        .or_else(|| payload.get("toolInput"))
        .or_else(|| payload.get("input"))
        .or_else(|| payload.get("arguments"))
        .or_else(|| payload.get("args"))
        .or_else(|| {
            nested.and_then(|call| {
                call.get("args")
                    .or_else(|| call.get("arguments"))
                    .or_else(|| call.get("input"))
            })
        });
    let input = match raw_input {
        // Some harnesses pass the arguments as a JSON string.
        Some(Value::String(text)) => {
            serde_json::from_str::<Value>(text).unwrap_or_else(|_| Value::String(text.clone()))
        }
        Some(value) => value.clone(),
        None => Value::Null,
    };
    (name, input)
}

/// Extract a human-readable error summary from `error` (string or object).
fn payload_error_summary(payload: &Value) -> Option<String> {
    let error = payload.get("error")?;
    match error {
        Value::Null => None,
        Value::Bool(false) => None,
        Value::String(text) => {
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| truncate_chars(trimmed, 120))
        }
        Value::Object(map) => {
            for key in ["message", "error", "detail", "description"] {
                if let Some(text) = map.get(key).and_then(Value::as_str) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        return Some(truncate_chars(trimmed, 120));
                    }
                }
            }
            let compact = compact_json(error, 120);
            (!compact.is_empty()).then_some(compact)
        }
        other => {
            let text = other.to_string();
            (!text.is_empty()).then(|| truncate_chars(&text, 120))
        }
    }
}

fn payload_has_error(payload: &Value) -> bool {
    payload_error_summary(payload).is_some()
}

/// Translate a hook payload that follows the shared hook JSON shape into a
/// Pet Protocol action, tagging events with the given harness. Claude Code
/// keeps its dedicated mapping; Codex, Antigravity and future hook-based
/// harnesses use this flexible field lookup (including Antigravity's
/// camelCase payload with `toolCall.name` / `toolCall.args`).
pub fn map_generic_hook(harness: HarnessKind, payload: &Value) -> ClaudeHookAction {
    if harness == HarnessKind::ClaudeCode {
        return map_claude_hook(payload);
    }
    let Some(event_name) = payload_event_name(payload) else {
        return ClaudeHookAction::Ignore;
    };
    let session_id = payload_string(payload, SESSION_ID_KEYS)
        .unwrap_or_else(|| harness.as_str().to_string());
    let model_name = payload_string(payload, MODEL_NAME_KEYS);
    let (tool_name, tool_input) = tool_call_fields(payload);
    let prompt = payload_string(payload, PROMPT_KEYS).unwrap_or_default();

    let make_event = |state: HarnessState, summary: String, active_subagents: u32| {
        ClaudeHookAction::Event(HarnessEvent {
            harness,
            session_id: session_id.clone(),
            model_name: model_name.clone(),
            state,
            summary,
            active_subagents,
            timestamp: String::new(),
        })
    };

    match normalize_event_name(&event_name).as_str() {
        "sessionstart" => make_event(HarnessState::Idle, "Session started".into(), 0),
        "sessionend" | "sessionstop" => make_event(HarnessState::Idle, "Session ended".into(), 0),
        "userpromptsubmit" | "userprompt" | "promptsubmit" => {
            let summary = if prompt.is_empty() {
                "New prompt".to_string()
            } else {
                truncate_chars(&prompt, 120)
            };
            make_event(HarnessState::Thinking, summary, 0)
        }
        "preinvocation" | "invocationstart" | "requeststart" => {
            let summary = if prompt.is_empty() {
                "Invocation started".to_string()
            } else {
                truncate_chars(&prompt, 120)
            };
            make_event(HarnessState::Thinking, summary, 0)
        }
        "pretooluse" | "pretool" | "toolbefore" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            let summary = tool_target(&tool, &tool_input).unwrap_or_else(|| tool.clone());
            let (state, active_subagents) = pre_tool_state(&tool);
            make_event(state, summary, active_subagents)
        }
        "posttooluse" | "posttool" | "toolafter" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            make_event(HarnessState::Thinking, format!("Finished {tool}"), 0)
        }
        "permissionrequest" | "permission" | "approvalrequest" => {
            let tool = tool_name.unwrap_or_else(|| "Tool".to_string());
            let summary = tool_target(&tool, &tool_input)
                .unwrap_or_else(|| format!("{tool} requires approval"));
            ClaudeHookAction::Approval(HarnessApprovalRequest {
                harness,
                session_id,
                tool_name: tool,
                summary,
                detail: compact_json(&tool_input, MAX_DETAIL_CHARS),
                timeout_secs: None,
            })
        }
        "subagentstart" | "subagentbefore" => {
            make_event(HarnessState::SubagentJuggle, "Subagent started".into(), 1)
        }
        "subagentstop" | "subagentafter" => {
            make_event(HarnessState::Thinking, "Subagent finished".into(), 0)
        }
        "precompact" | "compactstart" => {
            make_event(HarnessState::Compacting, "Compacting conversation".into(), 0)
        }
        "stop" | "postinvocation" | "invocationend" => {
            // Antigravity reports failures through `terminationReason: "ERROR"`
            // (or an `error` field) on Stop instead of a dedicated event.
            let termination_error = payload_string(
                payload,
                &["terminationReason", "termination_reason"],
            )
            .is_some_and(|reason| reason.eq_ignore_ascii_case("error"));
            if termination_error || payload_has_error(payload) {
                let summary = payload_error_summary(payload)
                    .unwrap_or_else(|| "Task ended with an error".to_string());
                make_event(HarnessState::Error, summary, 0)
            } else {
                make_event(HarnessState::Done, "Task completed".into(), 0)
            }
        }
        "error" | "sessionerror" => {
            let summary = payload_error_summary(payload).unwrap_or_else(|| {
                if prompt.is_empty() {
                    "Session error".to_string()
                } else {
                    truncate_chars(&prompt, 120)
                }
            });
            make_event(HarnessState::Error, summary, 0)
        }
        "notification" | "notice" => {
            let lowered = prompt.to_ascii_lowercase();
            if lowered.contains("permission")
                || lowered.contains("approval")
                || lowered.contains("waiting")
            {
                make_event(
                    HarnessState::WaitingApproval,
                    if prompt.is_empty() {
                        "Waiting for approval".to_string()
                    } else {
                        truncate_chars(&prompt, 120)
                    },
                    0,
                )
            } else {
                make_event(
                    HarnessState::Thinking,
                    if prompt.is_empty() {
                        "Notification".to_string()
                    } else {
                        truncate_chars(&prompt, 120)
                    },
                    0,
                )
            }
        }
        _ => ClaudeHookAction::Ignore,
    }
}

/// Parse the `--approve-tools` CLI flag (comma or semicolon separated).
pub fn parse_approve_tools(raw: &str) -> Vec<String> {
    let mut tools: Vec<String> = Vec::new();
    for part in raw.split([',', ';']) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if tools.iter().any(|existing| existing.eq_ignore_ascii_case(trimmed)) {
            continue;
        }
        tools.push(trimmed.to_string());
    }
    tools
}

/// Build a blocking approval request when Antigravity reports a `PreToolUse`
/// for a tool listed in the optional approval guard. Returns `None` for every
/// other event or tool so the hook stays strictly non-blocking by default.
pub fn antigravity_approval_request(
    payload: &Value,
    approve_tools: &[String],
) -> Option<HarnessApprovalRequest> {
    if approve_tools.is_empty() {
        return None;
    }
    let event_name = normalize_event_name(&payload_event_name(payload)?);
    if event_name != "pretooluse" && event_name != "pretool" {
        return None;
    }
    let (tool, tool_input) = tool_call_fields(payload);
    let tool = tool?;
    let guarded = approve_tools.iter().any(|entry| {
        let entry = entry.trim();
        entry == "*" || entry.eq_ignore_ascii_case(&tool)
    });
    if !guarded {
        return None;
    }
    let session_id = payload_string(payload, SESSION_ID_KEYS)
        .unwrap_or_else(|| HarnessKind::Antigravity.as_str().to_string());
    let summary =
        tool_target(&tool, &tool_input).unwrap_or_else(|| format!("{tool} requires approval"));
    let mut detail = compact_json(&tool_input, MAX_DETAIL_CHARS);
    if detail.is_empty() {
        if let Some(call) = payload.get("toolCall").or_else(|| payload.get("tool_call")) {
            detail = compact_json(call, MAX_DETAIL_CHARS);
        }
    }
    Some(HarnessApprovalRequest {
        harness: HarnessKind::Antigravity,
        session_id,
        tool_name: tool,
        summary,
        detail,
        timeout_secs: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pet_protocol_v1_roundtrips_with_expected_names() {
        let event: HarnessEvent = serde_json::from_value(json!({
            "harness": "claude-code",
            "session_id": "sess_123",
            "model_name": "deepseek-v4-pro",
            "state": "running_tool",
            "summary": "Running cargo test --workspace",
            "active_subagents": 2,
            "timestamp": "2026-12-29T09:00:00Z"
        }))
        .unwrap();
        assert_eq!(event.harness, HarnessKind::ClaudeCode);
        assert_eq!(event.state, HarnessState::RunningTool);
        assert_eq!(event.active_subagents, 2);

        let wire = serde_json::to_value(&event).unwrap();
        assert_eq!(wire["harness"], "claude-code");
        assert_eq!(wire["state"], "running_tool");

        assert_eq!(HarnessKind::parse("DSH"), Some(HarnessKind::DeepseekHarness));
        assert_eq!(HarnessKind::parse("claude_code"), Some(HarnessKind::ClaudeCode));
        assert_eq!(HarnessState::parse("waiting-approval"), Some(HarnessState::WaitingApproval));
        assert_eq!(HarnessState::parse("unknown"), None);
    }

    #[test]
    fn normalize_event_fills_session_and_truncates_summary() {
        let event = normalize_event(HarnessEvent {
            harness: HarnessKind::Codex,
            session_id: "   ".into(),
            model_name: Some("  ".into()),
            state: HarnessState::Thinking,
            summary: "x".repeat(MAX_SUMMARY_CHARS + 10),
            active_subagents: 0,
            timestamp: " 2026-12-29T09:00:00Z ".into(),
        });
        assert_eq!(event.session_id, "codex");
        assert_eq!(event.model_name, None);
        assert!(event.summary.ends_with('…'));
        assert_eq!(event.summary.chars().count(), MAX_SUMMARY_CHARS + 1);
        assert_eq!(event.timestamp, "2026-12-29T09:00:00Z");
    }

    #[test]
    fn claude_hook_events_map_to_pet_states() {
        let prompt = map_claude_hook(&json!({
            "session_id": "abc",
            "hook_event_name": "UserPromptSubmit",
            "prompt": "Please refactor the harness bridge"
        }));
        match prompt {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.harness, HarnessKind::ClaudeCode);
                assert_eq!(event.session_id, "abc");
                assert_eq!(event.state, HarnessState::Thinking);
                assert!(event.summary.contains("refactor"));
            }
            other => panic!("unexpected action: {other:?}"),
        }

        let cases = [
            ("Read", json!({"file_path": "src/main.rs"}), HarnessState::Reading),
            ("Edit", json!({"file_path": "src/main.rs"}), HarnessState::Coding),
            ("Bash", json!({"command": "cargo test"}), HarnessState::RunningTool),
            ("Task", json!({"description": "explore"}), HarnessState::SubagentJuggle),
        ];
        for (tool, input, expected) in cases {
            match map_claude_hook(&json!({
                "hook_event_name": "PreToolUse",
                "session_id": "abc",
                "tool_name": tool,
                "tool_input": input
            })) {
                ClaudeHookAction::Event(event) => assert_eq!(event.state, expected, "tool={tool}"),
                other => panic!("unexpected action: {other:?}"),
            }
        }

        match map_claude_hook(&json!({
            "hook_event_name": "Stop",
            "session_id": "abc"
        })) {
            ClaudeHookAction::Event(event) => assert_eq!(event.state, HarnessState::Done),
            other => panic!("unexpected action: {other:?}"),
        }
        assert_eq!(map_claude_hook(&json!({"hook_event_name": "Unknown"})), ClaudeHookAction::Ignore);
    }

    #[test]
    fn claude_failures_map_to_errors_but_interrupts_do_not() {
        let state = |payload: Value| match map_claude_hook(&payload) {
            ClaudeHookAction::Event(event) => event.state,
            other => panic!("expected an event, got {other:?}"),
        };
        let failure = json!({"hook_event_name": "PostToolUseFailure", "tool_name": "Bash", "error": "exit 1"});
        assert_eq!(state(failure.clone()), HarnessState::Error);
        let mut interrupted = failure;
        interrupted["is_interrupt"] = json!(true);
        assert_eq!(state(interrupted), HarnessState::Thinking);
        assert_eq!(
            state(json!({"hook_event_name": "StopFailure", "error": "rate_limit"})),
            HarnessState::Error
        );
    }

    #[test]
    fn generic_hooks_map_codex_and_antigravity_payloads() {
        match map_generic_hook(
            HarnessKind::Codex,
            &json!({
                "type": "PreToolUse",
                "thread_id": "thread-1",
                "model": "gpt-5-codex",
                "tool": "Edit",
                "arguments": {"file_path": "src/lib.rs"}
            }),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.harness, HarnessKind::Codex);
                assert_eq!(event.session_id, "thread-1");
                assert_eq!(event.model_name.as_deref(), Some("gpt-5-codex"));
                assert_eq!(event.state, HarnessState::Coding);
                assert_eq!(event.summary, "Edit: src/lib.rs");
            }
            other => panic!("unexpected action: {other:?}"),
        }

        match map_generic_hook(
            HarnessKind::Antigravity,
            &json!({
                "event": "PreInvocation",
                "sessionId": "agy-1",
                "message": "Plan the refactor"
            }),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.harness, HarnessKind::Antigravity);
                assert_eq!(event.state, HarnessState::Thinking);
                assert_eq!(event.summary, "Plan the refactor");
            }
            other => panic!("unexpected action: {other:?}"),
        }

        match map_generic_hook(HarnessKind::Codex, &json!({"event": "Stop", "sessionId": "s"})) {
            ClaudeHookAction::Event(event) => assert_eq!(event.state, HarnessState::Done),
            other => panic!("unexpected action: {other:?}"),
        }

        // Claude Code keeps its dedicated mapping.
        match map_generic_hook(
            HarnessKind::ClaudeCode,
            &json!({"hook_event_name": "PreCompact", "session_id": "c"}),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.harness, HarnessKind::ClaudeCode);
                assert_eq!(event.state, HarnessState::Compacting);
            }
            other => panic!("unexpected action: {other:?}"),
        }
        assert_eq!(
            map_generic_hook(HarnessKind::Codex, &json!({"nothing": true})),
            ClaudeHookAction::Ignore
        );
    }

    #[test]
    fn claude_permission_request_maps_to_approval_request() {
        let action = map_claude_hook(&json!({
            "hook_event_name": "PermissionRequest",
            "session_id": "sess-9",
            "tool_name": "Bash",
            "tool_input": {"command": "rm -rf build", "description": "Clean build dir"}
        }));
        match action {
            ClaudeHookAction::Approval(request) => {
                assert_eq!(request.harness, HarnessKind::ClaudeCode);
                assert_eq!(request.session_id, "sess-9");
                assert_eq!(request.tool_name, "Bash");
                assert_eq!(request.summary, "Bash: rm -rf build");
                assert!(request.detail.contains("rm -rf build"));
                assert_eq!(request.timeout_secs, None);
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn antigravity_camel_case_payloads_map_to_pet_states() {
        // PreInvocation with lastUserInput + conversationId + modelName.
        match map_generic_hook(
            HarnessKind::Antigravity,
            &json!({
                "hookEventName": "PreInvocation",
                "conversationId": "agy-conv-1",
                "modelName": "gemini-3-pro",
                "lastUserInput": "Plan the refactor"
            }),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.harness, HarnessKind::Antigravity);
                assert_eq!(event.session_id, "agy-conv-1");
                assert_eq!(event.model_name.as_deref(), Some("gemini-3-pro"));
                assert_eq!(event.state, HarnessState::Thinking);
                assert_eq!(event.summary, "Plan the refactor");
            }
            other => panic!("unexpected action: {other:?}"),
        }

        let tool_cases = [
            ("read_file", json!({"Path": "src/main.rs"}), HarnessState::Reading, "read_file: src/main.rs"),
            ("view_file", json!({"TargetFile": "README.md"}), HarnessState::Reading, "view_file: README.md"),
            ("find_by_name", json!({"query": "*.rs"}), HarnessState::Reading, "find_by_name: *.rs"),
            ("grep_search", json!({"query": "pawchan"}), HarnessState::Reading, "grep_search: pawchan"),
            ("search_web", json!({"query": "tauri"}), HarnessState::Reading, "search_web: tauri"),
            ("list_dir", json!({"Path": "src"}), HarnessState::Reading, "list_dir: src"),
            ("edit_file", json!({"Path": "src/lib.rs"}), HarnessState::Coding, "edit_file: src/lib.rs"),
            ("write_file", json!({"TargetFile": "src/new.rs"}), HarnessState::Coding, "write_file: src/new.rs"),
            ("replace_file_content", json!({"TargetFile": "src/lib.rs"}), HarnessState::Coding, "replace_file_content: src/lib.rs"),
            ("multi_replace_file_content", json!({"Path": "src/lib.rs"}), HarnessState::Coding, "multi_replace_file_content: src/lib.rs"),
            ("invoke_subagent", json!({"query": "explore"}), HarnessState::SubagentJuggle, "invoke_subagent: explore"),
            ("run_command", json!({"CommandLine": "npm test"}), HarnessState::RunningTool, "run_command: npm test"),
        ];
        for (tool, args, expected_state, expected_summary) in tool_cases {
            match map_generic_hook(
                HarnessKind::Antigravity,
                &json!({
                    "hookEventName": "PreToolUse",
                    "conversationId": "agy-conv-2",
                    "toolCall": { "name": tool, "args": args }
                }),
            ) {
                ClaudeHookAction::Event(event) => {
                    assert_eq!(event.state, expected_state, "tool={tool}");
                    assert_eq!(event.summary, expected_summary, "tool={tool}");
                    assert_eq!(event.session_id, "agy-conv-2");
                }
                other => panic!("unexpected action for {tool}: {other:?}"),
            }
        }

        // Stop with ERROR terminationReason maps to Error.
        match map_generic_hook(
            HarnessKind::Antigravity,
            &json!({
                "hookEventName": "Stop",
                "conversationId": "agy-conv-3",
                "terminationReason": "ERROR",
                "error": {"message": "model quota exhausted"}
            }),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.state, HarnessState::Error);
                assert_eq!(event.summary, "model quota exhausted");
            }
            other => panic!("unexpected action: {other:?}"),
        }
        // Stop with a plain string error field still maps to Error.
        match map_generic_hook(
            HarnessKind::Antigravity,
            &json!({"hookEventName": "Stop", "error": "cancelled upstream"}),
        ) {
            ClaudeHookAction::Event(event) => {
                assert_eq!(event.state, HarnessState::Error);
                assert_eq!(event.summary, "cancelled upstream");
            }
            other => panic!("unexpected action: {other:?}"),
        }
        // Normal completion stays Done.
        match map_generic_hook(
            HarnessKind::Antigravity,
            &json!({"hookEventName": "Stop", "terminationReason": "COMPLETED"}),
        ) {
            ClaudeHookAction::Event(event) => assert_eq!(event.state, HarnessState::Done),
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn codex_tool_names_map_to_expected_states() {
        let cases = [
            ("apply_patch", json!("*** Begin Patch\n*** End Patch"), HarnessState::Coding),
            ("shell", json!({"command": "npm test"}), HarnessState::RunningTool),
            ("exec_command", json!({"cmd": "ls"}), HarnessState::RunningTool),
            ("write_stdin", json!({"session_id": 1}), HarnessState::RunningTool),
        ];
        for (tool, args, expected) in cases {
            match map_generic_hook(
                HarnessKind::Codex,
                &json!({"type": "PreToolUse", "thread_id": "t-1", "tool": tool, "arguments": args}),
            ) {
                ClaudeHookAction::Event(event) => {
                    assert_eq!(event.state, expected, "tool={tool}");
                    if tool == "apply_patch" {
                        assert!(event.summary.starts_with("apply_patch:"));
                    }
                }
                other => panic!("unexpected action for {tool}: {other:?}"),
            }
        }
    }

    #[test]
    fn antigravity_approval_guard_only_matches_listed_tools() {
        let run_command = json!({
            "hookEventName": "PreToolUse",
            "conversationId": "agy-approval",
            "toolCall": { "name": "run_command", "args": { "CommandLine": "rm -rf build" } }
        });
        let guard = parse_approve_tools("run_command, write_file");
        assert_eq!(guard, vec!["run_command".to_string(), "write_file".to_string()]);

        let request = antigravity_approval_request(&run_command, &guard).expect("guarded tool");
        assert_eq!(request.harness, HarnessKind::Antigravity);
        assert_eq!(request.session_id, "agy-approval");
        assert_eq!(request.tool_name, "run_command");
        assert_eq!(request.summary, "run_command: rm -rf build");
        assert!(request.detail.contains("rm -rf build"));
        assert_eq!(request.timeout_secs, None);

        // Disabled guard (empty list) never asks for approval.
        assert!(antigravity_approval_request(&run_command, &[]).is_none());
        // Unlisted tools stay non-blocking.
        assert!(antigravity_approval_request(&run_command, &["write_file".into()]).is_none());
        // Non-PreToolUse events never block even for listed tools.
        let stop = json!({
            "hookEventName": "Stop",
            "toolCall": { "name": "run_command", "args": {} }
        });
        assert!(antigravity_approval_request(&stop, &guard).is_none());
        // Wildcard guard matches everything under PreToolUse.
        assert!(antigravity_approval_request(&run_command, &["*".into()]).is_some());
        assert_eq!(parse_approve_tools(" "), Vec::<String>::new());
        assert_eq!(
            parse_approve_tools("run_command;run_command,RUN_COMMAND,read_file"),
            vec!["run_command".to_string(), "read_file".to_string()]
        );
    }
}
