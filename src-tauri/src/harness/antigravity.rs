// pattern: Imperative Shell
//! Antigravity hooks adapter.
//!
//! Antigravity reads *named* hook blocks from `~/.gemini/config/hooks.json`:
//! the top-level key is the hook block name and every other block belongs to
//! another tool or the user. PawChan owns the `"pawchan"` block exclusively.
//! `SessionStart`, `PreInvocation`, `PostInvocation` and `Stop` take a flat
//! handler array, while `PreToolUse` and `PostToolUse` use the grouped
//! `[{ "matcher": "*", "hooks": [...] }]` shape.
//!
//! This module also persists the optional dangerous-tool approval policy
//! (`harness/antigravity.json`, disabled by default). When enabled, the
//! installed hook command carries `--approve-tools <list>` so only matching
//! `PreToolUse` calls block on `/v1/harness/approvals`.
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use specta::Type;
use std::fs;
use std::path::Path;

pub const HOOK_BLOCK_NAME: &str = "pawchan";
pub const HOOK_COMMAND_MARKER: &str = "pawchan-hook";
pub const DEFAULT_APPROVAL_TOOL: &str = "run_command";
pub const MAX_APPROVAL_TOOLS: usize = 32;
pub const MAX_TOOL_NAME_CHARS: usize = 80;

pub const ANTIGRAVITY_EVENTS: &[&str] = &[
    "SessionStart",
    "PreInvocation",
    "PreToolUse",
    "PostToolUse",
    "PostInvocation",
    "Stop",
];

/// `PreToolUse` / `PostToolUse` expect grouped matcher entries; the other
/// events take a flat handler array.
pub fn is_grouped_event(event: &str) -> bool {
    matches!(event, "PreToolUse" | "PostToolUse")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AntigravityApprovalPolicy {
    #[serde(default)]
    pub approval_guard_enabled: bool,
    #[serde(default = "default_approval_tools")]
    pub approval_tools: Vec<String>,
}

fn default_approval_tools() -> Vec<String> {
    vec![DEFAULT_APPROVAL_TOOL.to_string()]
}

impl Default for AntigravityApprovalPolicy {
    fn default() -> Self {
        Self {
            approval_guard_enabled: false,
            approval_tools: default_approval_tools(),
        }
    }
}

impl AntigravityApprovalPolicy {
    /// Normalize user input: trims, validates characters, removes duplicates
    /// case-insensitively and falls back to the default tool list when empty.
    pub fn normalized(enabled: bool, tools: Vec<String>) -> Self {
        Self {
            approval_guard_enabled: enabled,
            approval_tools: sanitize_tools(tools),
        }
    }

    /// True when the guard is switched on and at least one tool is listed.
    pub fn guard_active(&self) -> bool {
        self.approval_guard_enabled && !self.approval_tools.is_empty()
    }
}

pub fn sanitize_tools(tools: Vec<String>) -> Vec<String> {
    let mut sanitized: Vec<String> = Vec::new();
    for tool in tools {
        let trimmed = tool.trim();
        if trimmed.is_empty() {
            continue;
        }
        let valid: String = trimmed
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':' | '*'))
            .take(MAX_TOOL_NAME_CHARS)
            .collect();
        if valid.is_empty() {
            continue;
        }
        if sanitized
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&valid))
        {
            continue;
        }
        sanitized.push(valid);
        if sanitized.len() >= MAX_APPROVAL_TOOLS {
            break;
        }
    }
    if sanitized.is_empty() {
        default_approval_tools()
    } else {
        sanitized
    }
}

/// Read the persisted policy. A missing or broken file always falls back to
/// the safe default (guard disabled, `run_command` pre-listed).
pub fn load_policy(path: &Path) -> AntigravityApprovalPolicy {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<AntigravityApprovalPolicy>(&raw).ok())
        .map(|policy| AntigravityApprovalPolicy::normalized(
            policy.approval_guard_enabled,
            policy.approval_tools,
        ))
        .unwrap_or_default()
}

pub fn save_policy(path: &Path, policy: &AntigravityApprovalPolicy) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(policy)
        .map_err(|error| format!("failed to serialize Antigravity approval policy: {error}"))?;
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, text)
        .map_err(|error| format!("failed to write {}: {error}", temp.display()))?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("failed to write {}: {error}", path.display()));
    }
    Ok(())
}

/// Build the hook command installed into Antigravity's `hooks.json`. The
/// `--approve-tools` flag is only appended while the guard is active so a
/// disabled guard keeps `PreToolUse` strictly non-blocking.
pub fn hook_command(hook_exe: &Path, policy: &AntigravityApprovalPolicy) -> String {
    let path = hook_exe.to_string_lossy().replace('\\', "/");
    let base = format!("\"{path}\" hook --harness antigravity");
    if policy.guard_active() {
        format!("{base} --approve-tools {}", policy.approval_tools.join(","))
    } else {
        base
    }
}

fn handler(command: &str) -> Value {
    json!({ "type": "command", "command": command })
}

pub fn event_entries(event: &str, command: &str) -> Value {
    if is_grouped_event(event) {
        json!([{ "matcher": "*", "hooks": [handler(command)] }])
    } else {
        json!([handler(command)])
    }
}

/// Replace PawChan's named hook block while preserving every other top-level
/// block (other tools, user settings). Idempotent.
pub fn merge_document(existing: &Value, command: &str) -> Value {
    let mut document = existing.as_object().cloned().unwrap_or_default();
    let mut block = Map::new();
    for event in ANTIGRAVITY_EVENTS {
        block.insert((*event).to_string(), event_entries(event, command));
    }
    document.insert(HOOK_BLOCK_NAME.to_string(), Value::Object(block));
    Value::Object(document)
}

/// Remove only PawChan's named hook block.
pub fn remove_document(existing: &Value) -> Value {
    let mut document = existing.as_object().cloned().unwrap_or_default();
    document.remove(HOOK_BLOCK_NAME);
    Value::Object(document)
}

pub fn document_installed(existing: &Value) -> bool {
    existing
        .get(HOOK_BLOCK_NAME)
        .and_then(|block| serde_json::to_string(block).ok())
        .is_some_and(|text| text.contains(HOOK_COMMAND_MARKER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_is_disabled_with_run_command() {
        let policy = AntigravityApprovalPolicy::default();
        assert!(!policy.approval_guard_enabled);
        assert_eq!(policy.approval_tools, vec!["run_command".to_string()]);
        assert!(!policy.guard_active());
        assert!(!load_policy(Path::new("definitely/not/here.json")).guard_active());
    }

    #[test]
    fn normalized_sanitizes_and_deduplicates_tools() {
        let policy = AntigravityApprovalPolicy::normalized(
            true,
            vec![
                " run_command ".into(),
                "RUN_COMMAND".into(),
                "".into(),
                "rm -rf /".into(),
                "bad\nname".into(),
            ],
        );
        assert!(policy.guard_active());
        assert_eq!(
            policy.approval_tools,
            vec![
                "run_command".to_string(),
                "rm-rf".to_string(),
                "badname".to_string()
            ]
        );
        // Empty list falls back to the default tool so enabling the guard is never a no-op.
        assert_eq!(
            AntigravityApprovalPolicy::normalized(true, Vec::new()).approval_tools,
            vec!["run_command".to_string()]
        );
    }

    #[test]
    fn policy_roundtrips_through_disk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("harness").join("antigravity.json");
        let policy = AntigravityApprovalPolicy::normalized(true, vec!["run_command".into(), "write_file".into()]);
        save_policy(&path, &policy).unwrap();
        let loaded = load_policy(&path);
        assert_eq!(loaded, policy);
        assert!(fs::read_to_string(&path).unwrap().contains("approval_guard_enabled"));
    }

    #[test]
    fn command_carries_approve_tools_only_when_guard_is_active() {
        let exe = Path::new("C:/PawChan/pawchan-hook.exe");
        let disabled = hook_command(exe, &AntigravityApprovalPolicy::default());
        assert!(disabled.ends_with("hook --harness antigravity"));
        assert!(!disabled.contains("--approve-tools"));

        let enabled = hook_command(
            exe,
            &AntigravityApprovalPolicy::normalized(true, vec!["run_command".into(), "write_file".into()]),
        );
        assert!(enabled.ends_with("hook --harness antigravity --approve-tools run_command,write_file"));
    }

    #[test]
    fn document_uses_named_block_flat_and_grouped_shapes() {
        let existing = json!({
            "other-tool": { "Stop": [{ "type": "command", "command": "other" }] },
            "pawchan": { "Stop": [] }
        });
        let merged = merge_document(&existing, "\"C:/PawChan/pawchan-hook.exe\" hook --harness antigravity");
        assert!(merged.get("other-tool").is_some());
        let block = merged.get(HOOK_BLOCK_NAME).unwrap();
        for event in ANTIGRAVITY_EVENTS {
            assert!(block[event].is_array(), "missing {event}");
        }
        // Flat events.
        for event in ["SessionStart", "PreInvocation", "PostInvocation", "Stop"] {
            let entries = block[event].as_array().unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0]["type"], "command");
            assert!(entries[0]["command"].as_str().unwrap().contains("pawchan-hook"));
            assert!(entries[0].get("hooks").is_none(), "{event} must stay flat");
        }
        // Grouped events.
        for event in ["PreToolUse", "PostToolUse"] {
            let entries = block[event].as_array().unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0]["matcher"], "*");
            assert_eq!(entries[0]["hooks"][0]["type"], "command");
            assert!(entries[0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("pawchan-hook"));
        }
        assert!(document_installed(&merged));

        let cleaned = remove_document(&merged);
        assert!(cleaned.get(HOOK_BLOCK_NAME).is_none());
        assert!(cleaned.get("other-tool").is_some());
        assert!(!document_installed(&cleaned));
    }
}
