// pattern: Imperative Shell
//! Minimal lossless Claude Code hook installer with backups.
use serde_json::{json, Map, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const HOOK_COMMAND_MARKER: &str = "pawchan-hook";

pub const CLAUDE_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

fn is_pawchan_command(command: &str) -> bool {
    command.contains(HOOK_COMMAND_MARKER)
}

fn is_pawchan_entry(entry: &Value) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hooks| {
            hooks.iter().any(|hook| {
                hook.get("command")
                    .and_then(Value::as_str)
                    .is_some_and(is_pawchan_command)
            })
        })
}

fn hook_entry(event: &str, command: &str) -> Value {
    let handler = if event == "PermissionRequest" {
        json!({ "type": "command", "command": command, "timeout": 150 })
    } else {
        json!({ "type": "command", "command": command })
    };
    match event {
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionRequest" => json!({
            "matcher": "*",
            "hooks": [handler]
        }),
        _ => json!({
            "hooks": [handler]
        }),
    }
}

fn ensure_object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    value.as_object_mut().expect("value is an object")
}

/// Merge PawChan hook entries into an existing hooks document.
/// Unrelated settings and hook entries are preserved; existing PawChan entries
/// are replaced so the installer stays idempotent. Shared by every hook-based
/// harness adapter.
pub fn merge_hooks_with_events(existing: &Value, events: &[&str], command: &str) -> Value {
    let mut settings = existing.clone();
    let root = ensure_object(&mut settings);
    let hooks_value = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks = ensure_object(hooks_value);
    for event in events {
        let mut entries = hooks
            .get(*event)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        entries.retain(|entry| !is_pawchan_entry(entry));
        entries.push(hook_entry(event, command));
        hooks.insert((*event).to_string(), Value::Array(entries));
    }
    settings
}

/// Merge PawChan hook entries into an existing Claude settings document.
/// Unrelated settings and hook entries are preserved; existing PawChan entries
/// are replaced so the installer stays idempotent.
pub fn merge_settings(existing: &Value, command: &str) -> Value {
    merge_hooks_with_events(existing, CLAUDE_EVENTS, command)
}

/// Remove PawChan hook entries while preserving every other setting.
pub fn remove_hooks_with_marker(existing: &Value, marker: &str) -> Value {
    let mut settings = existing.clone();
    let Some(root) = settings.as_object_mut() else {
        return settings;
    };
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        let keys: Vec<String> = hooks.keys().cloned().collect();
        for event in keys {
            let Some(entries) = hooks.get_mut(&event).and_then(Value::as_array_mut) else {
                continue;
            };
            entries.retain(|entry| {
                let mentions_marker = entry
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_some_and(|items| {
                        items.iter().any(|item| {
                            item.get("command")
                                .and_then(Value::as_str)
                                .is_some_and(|value| value.contains(marker))
                        })
                    });
                !mentions_marker
            });
            if entries.is_empty() {
                hooks.remove(&event);
            }
        }
    }
    if root
        .get("hooks")
        .and_then(Value::as_object)
        .is_some_and(Map::is_empty)
    {
        root.remove("hooks");
    }
    settings
}

/// Remove PawChan hook entries while preserving every other setting.
pub fn remove_settings(existing: &Value, marker: &str) -> Value {
    remove_hooks_with_marker(existing, marker)
}

fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, contents)?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}

fn read_settings(path: &Path) -> Result<(Option<Vec<u8>>, Value), String> {
    match fs::read(path) {
        Ok(bytes) => {
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|error| format!("failed to parse {}: {error}", path.display()))?;
            Ok((Some(bytes), value))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Ok((None, Value::Object(Map::new())))
        }
        Err(error) => Err(format!("failed to read {}: {error}", path.display())),
    }
}

fn backup_if_present(
    backup_dir: &Path,
    original: Option<&[u8]>,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let Some(original) = original else {
        return Ok(None);
    };
    fs::create_dir_all(backup_dir)
        .map_err(|error| format!("failed to create {}: {error}", backup_dir.display()))?;
    let backup_path = backup_dir.join(format!("claude-{timestamp_secs}.json"));
    fs::write(&backup_path, original)
        .map_err(|error| format!("failed to write {}: {error}", backup_path.display()))?;
    Ok(Some(backup_path))
}

/// Backup the current settings file and merge the PawChan Claude Code hooks.
pub fn install_claude_hooks(
    settings_path: &Path,
    backup_dir: &Path,
    command: &str,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let (original, existing) = read_settings(settings_path)?;
    let backup = backup_if_present(backup_dir, original.as_deref(), timestamp_secs)?;
    let merged = merge_settings(&existing, command);
    let text = serde_json::to_string_pretty(&merged)
        .map_err(|error| format!("failed to serialize settings: {error}"))?;
    write_atomic(settings_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", settings_path.display()))?;
    Ok(backup)
}

/// Backup the current settings file and remove the PawChan Claude Code hooks.
pub fn uninstall_claude_hooks(
    settings_path: &Path,
    backup_dir: &Path,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let (original, existing) = read_settings(settings_path)?;
    let backup = backup_if_present(backup_dir, original.as_deref(), timestamp_secs)?;
    let cleaned = remove_settings(&existing, HOOK_COMMAND_MARKER);
    let text = serde_json::to_string_pretty(&cleaned)
        .map_err(|error| format!("failed to serialize settings: {error}"))?;
    write_atomic(settings_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", settings_path.display()))?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merge_preserves_unrelated_settings_and_is_idempotent() {
        let existing = json!({
            "theme": "dark",
            "hooks": {
                "PreToolUse": [
                    { "matcher": "Bash", "hooks": [{ "type": "command", "command": "echo other" }] }
                ],
                "Stop": [
                    { "hooks": [{ "type": "command", "command": "echo done" }] }
                ]
            }
        });
        let command = "\"C:/PawChan/pawchan-hook.exe\" claude";
        let merged = merge_settings(&existing, command);
        assert_eq!(merged["theme"], "dark");
        let pre = merged["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["hooks"][0]["command"], "echo other");
        assert_eq!(pre[1]["hooks"][0]["command"], command);
        let stop = merged["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 2);
        assert!(merged["hooks"]["PermissionRequest"].is_array());

        let merged_again = merge_settings(&merged, command);
        assert_eq!(merged_again, merged);
    }

    #[test]
    fn remove_cleans_only_pawchan_hooks() {
        let command = "pawchan-hook claude";
        let existing = json!({
            "theme": "dark",
            "hooks": {
                "PreToolUse": [
                    { "matcher": "Bash", "hooks": [{ "type": "command", "command": "echo other" }] }
                ]
            }
        });
        let installed = merge_settings(&existing, command);
        let cleaned = remove_settings(&installed, HOOK_COMMAND_MARKER);
        assert_eq!(cleaned["theme"], "dark");
        assert_eq!(cleaned["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
        assert!(cleaned["hooks"].get("PermissionRequest").is_none());
        assert!(cleaned["hooks"].get("Stop").is_none());
    }

    #[test]
    fn install_backs_up_original_and_uninstall_restores_shape() {
        let directory = tempfile::tempdir().unwrap();
        let settings_path = directory.path().join("claude/settings.json");
        let backup_dir = directory.path().join("backups");
        fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
        fs::write(&settings_path, r#"{"theme":"dark"}"#).unwrap();

        let backup = install_claude_hooks(&settings_path, &backup_dir, "pawchan-hook claude", 100)
            .unwrap()
            .unwrap();
        assert_eq!(fs::read_to_string(&backup).unwrap(), r#"{"theme":"dark"}"#);
        let installed: Value =
            serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert!(installed["hooks"]["PermissionRequest"].is_array());

        let installed_raw = fs::read_to_string(&settings_path).unwrap();
        let uninstall_backup =
            uninstall_claude_hooks(&settings_path, &backup_dir, 101).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&uninstall_backup).unwrap(), installed_raw);
        let cleaned: Value =
            serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert_eq!(cleaned, json!({"theme": "dark"}));
    }

    #[test]
    fn invalid_existing_settings_are_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let settings_path = directory.path().join("settings.json");
        fs::write(&settings_path, "{not json").unwrap();
        let result = install_claude_hooks(
            &settings_path,
            &directory.path().join("backups"),
            "pawchan-hook claude",
            1,
        );
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), "{not json");
    }
}
