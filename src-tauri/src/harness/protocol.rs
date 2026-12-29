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
    let object = input.as_object()?;
    for key in [
        "command",
        "file_path",
        "notebook_path",
        "path",
        "pattern",
        "url",
        "query",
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
    match tool.to_ascii_lowercase().as_str() {
        "read" | "glob" | "grep" | "ls" | "webfetch" | "websearch" => (HarnessState::Reading, 0),
        "edit" | "multiedit" | "write" | "notebookedit" => (HarnessState::Coding, 0),
        "task" | "agent" => (HarnessState::SubagentJuggle, 1),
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
}
