// pattern: Imperative Shell
//! One-click harness integrations: lossless config merge, timestamped backups,
//! and clean uninstall for the four core harnesses (Claude Code, Codex,
//! Antigravity, DeepSeek Harness).
//!
//! Hook-based harnesses (Claude Code / Codex / Antigravity) receive a merged
//! `hooks` document that invokes `pawchan-hook`. DeepSeek Harness receives a
//! thin plugin folder instead. Every write is atomic and every mutation keeps
//! a backup of the previous file or folder.
use crate::harness::antigravity::{self, AntigravityApprovalPolicy};
use crate::harness::claude_code as cli_hooks;
use crate::harness::protocol::HarnessKind;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use crate::harness::antigravity::ANTIGRAVITY_EVENTS;

pub const BACKUP_DIR_NAME: &str = "backups";
pub const DSH_PLUGIN_DIR_NAME: &str = "pawchan";
pub const DSH_PLUGIN_MARKER: &str = "pawchan-dsh-plugin";
pub const DSH_PLUGIN_VERSION: &str = "0.1.0";

pub const CODEX_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "Stop",
];

const DSH_PACKAGE_JSON: &str = include_str!("../../../integrations/dsh-plugin-pawchan/package.json");
const DSH_INDEX_JS: &str = include_str!("../../../integrations/dsh-plugin-pawchan/index.js");
const DSH_README_MD: &str = include_str!("../../../integrations/dsh-plugin-pawchan/README.md");

/// Which integrations are part of the M2 core set.
pub const CORE_HARNESSES: [HarnessKind; 4] = [
    HarnessKind::ClaudeCode,
    HarnessKind::Codex,
    HarnessKind::Antigravity,
    HarnessKind::DeepseekHarness,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMode {
    Hooks,
    Plugin,
}

impl IntegrationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hooks => "hooks",
            Self::Plugin => "plugin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct HarnessIntegrationStatus {
    pub harness: HarnessKind,
    pub installed: bool,
    pub mode: IntegrationMode,
    pub config_path: String,
    pub config_exists: bool,
    pub events: Vec<String>,
    pub backup_count: u32,
    pub latest_backup: Option<String>,
    /// Gentle, read-only observation about the host config (for example Codex
    /// explicitly disabling hooks). PawChan never edits the host config to
    /// resolve it.
    pub warning: Option<String>,
    /// Antigravity-only optional approval guard policy (persisted in
    /// `harness/antigravity.json`), exposed so the settings UI can toggle it.
    pub antigravity_approval: Option<AntigravityApprovalPolicy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct HarnessIntegrationOutcome {
    pub harness: HarnessKind,
    pub installed: bool,
    pub config_path: String,
    pub backup_path: Option<String>,
}

/// Config locations for every supported harness. Built from the user's home
/// directory (with optional per-harness environment overrides) so the desktop
/// app and tests can point at isolated directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerPaths {
    pub claude_settings: PathBuf,
    pub codex_hooks: PathBuf,
    pub codex_config: PathBuf,
    pub antigravity_hooks: PathBuf,
    pub antigravity_policy: PathBuf,
    pub dsh_plugin_dir: PathBuf,
    pub backup_dir: PathBuf,
}

impl InstallerPaths {
    pub fn for_home(home: &Path, backup_dir: PathBuf) -> Self {
        let antigravity_policy = backup_dir
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(|parent| parent.join("harness").join("antigravity.json"))
            .unwrap_or_else(|| home.join(".pawchan").join("harness").join("antigravity.json"));
        Self {
            claude_settings: home.join(".claude").join("settings.json"),
            codex_hooks: home.join(".codex").join("hooks.json"),
            codex_config: home.join(".codex").join("config.toml"),
            // Antigravity reads named hook blocks from ~/.gemini/config/hooks.json.
            antigravity_hooks: home.join(".gemini").join("config").join("hooks.json"),
            antigravity_policy,
            dsh_plugin_dir: home
                .join(".dsh")
                .join("plugins")
                .join(DSH_PLUGIN_DIR_NAME),
            backup_dir,
        }
    }

    pub fn config_path(&self, harness: HarnessKind) -> PathBuf {
        match harness {
            HarnessKind::ClaudeCode => self.claude_settings.clone(),
            HarnessKind::Codex => self.codex_hooks.clone(),
            HarnessKind::Antigravity => self.antigravity_hooks.clone(),
            HarnessKind::DeepseekHarness => self.dsh_plugin_dir.clone(),
            _ => self.dsh_plugin_dir.clone(),
        }
    }

    pub fn backup_prefix(harness: HarnessKind) -> &'static str {
        match harness {
            HarnessKind::ClaudeCode => "claude",
            HarnessKind::Codex => "codex",
            HarnessKind::Antigravity => "antigravity",
            HarnessKind::DeepseekHarness => "deepseek-harness",
            _ => "harness",
        }
    }

    fn backup_matches(&self, harness: HarnessKind, file_name: &str) -> bool {
        let prefix = format!("{}-", Self::backup_prefix(harness));
        file_name.starts_with(&prefix)
    }

    fn backups_for(&self, harness: HarnessKind) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.backup_dir) else {
            return Vec::new();
        };
        let mut backups: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| self.backup_matches(harness, name))
            })
            .collect();
        backups.sort();
        backups
    }

    /// All backups for a harness, oldest first.
    pub fn backups(&self, harness: HarnessKind) -> Vec<PathBuf> {
        self.backups_for(harness)
    }

    pub fn latest_backup(&self, harness: HarnessKind) -> Option<PathBuf> {
        self.backups_for(harness).pop()
    }
}

/// The hook binary command templates for every harness.
pub fn hook_command(harness: HarnessKind, hook_exe: &Path) -> String {
    let path = hook_exe.to_string_lossy().replace('\\', "/");
    match harness {
        HarnessKind::ClaudeCode => format!("\"{path}\" claude"),
        HarnessKind::Codex => format!("\"{path}\" hook --harness codex"),
        HarnessKind::Antigravity => format!("\"{path}\" hook --harness antigravity"),
        _ => format!("\"{path}\" hook --harness {}", harness.as_str()),
    }
}

pub fn events_for(harness: HarnessKind) -> &'static [&'static str] {
    match harness {
        HarnessKind::ClaudeCode => cli_hooks::CLAUDE_EVENTS,
        HarnessKind::Codex => CODEX_EVENTS,
        HarnessKind::Antigravity => ANTIGRAVITY_EVENTS,
        _ => &[],
    }
}

pub fn mode_for(harness: HarnessKind) -> IntegrationMode {
    match harness {
        HarnessKind::ClaudeCode | HarnessKind::Codex | HarnessKind::Antigravity => {
            IntegrationMode::Hooks
        }
        _ => IntegrationMode::Plugin,
    }
}

pub fn status(paths: &InstallerPaths, harness: HarnessKind) -> HarnessIntegrationStatus {
    let config_path = paths.config_path(harness);
    let config_exists = config_path.exists();
    let installed = if harness == HarnessKind::Antigravity {
        read_json_value(&config_path).is_some_and(|doc| antigravity::document_installed(&doc))
    } else {
        match mode_for(harness) {
            IntegrationMode::Hooks => config_exists
                && path_contains_marker(&config_path, cli_hooks::HOOK_COMMAND_MARKER),
            IntegrationMode::Plugin => config_path.join("index.js").is_file()
                && path_contains_marker(&config_path.join("index.js"), DSH_PLUGIN_MARKER),
        }
    };
    let warning = match harness {
        HarnessKind::Codex => codex_hooks_disabled_warning(&paths.codex_config),
        _ => None,
    };
    let antigravity_approval = (harness == HarnessKind::Antigravity)
        .then(|| antigravity::load_policy(&paths.antigravity_policy));
    let backups = paths.backups_for(harness);
    HarnessIntegrationStatus {
        harness,
        installed,
        mode: mode_for(harness),
        config_path: config_path.to_string_lossy().into_owned(),
        config_exists,
        events: events_for(harness)
            .iter()
            .map(|event| (*event).to_string())
            .collect(),
        backup_count: backups.len() as u32,
        latest_backup: backups
            .last()
            .map(|path| path.to_string_lossy().into_owned()),
        warning,
        antigravity_approval,
    }
}

pub fn statuses(paths: &InstallerPaths) -> Vec<HarnessIntegrationStatus> {
    CORE_HARNESSES
        .iter()
        .map(|harness| status(paths, *harness))
        .collect()
}

pub fn install(
    paths: &InstallerPaths,
    harness: HarnessKind,
    hook_exe: &Path,
    timestamp_secs: u64,
) -> Result<HarnessIntegrationOutcome, String> {
    match mode_for(harness) {
        IntegrationMode::Hooks => {
            let config_path = paths.config_path(harness);
            let backup = if harness == HarnessKind::Antigravity {
                let policy = antigravity::load_policy(&paths.antigravity_policy);
                let command = antigravity::hook_command(hook_exe, &policy);
                install_antigravity_hooks(
                    &config_path,
                    &paths.backup_dir,
                    &command,
                    timestamp_secs,
                )?
            } else {
                let command = hook_command(harness, hook_exe);
                install_hooks(
                    &config_path,
                    &paths.backup_dir,
                    InstallerPaths::backup_prefix(harness),
                    events_for(harness),
                    &command,
                    timestamp_secs,
                )?
            };
            Ok(HarnessIntegrationOutcome {
                harness,
                installed: true,
                config_path: config_path.to_string_lossy().into_owned(),
                backup_path: backup.map(|path| path.to_string_lossy().into_owned()),
            })
        }
        IntegrationMode::Plugin => {
            let plugin_dir = paths.config_path(harness);
            let backup = install_dsh_plugin(&plugin_dir, &paths.backup_dir, timestamp_secs)?;
            Ok(HarnessIntegrationOutcome {
                harness,
                installed: true,
                config_path: plugin_dir.to_string_lossy().into_owned(),
                backup_path: backup.map(|path| path.to_string_lossy().into_owned()),
            })
        }
    }
}

pub fn uninstall(
    paths: &InstallerPaths,
    harness: HarnessKind,
    timestamp_secs: u64,
) -> Result<HarnessIntegrationOutcome, String> {
    match mode_for(harness) {
        IntegrationMode::Hooks => {
            let config_path = paths.config_path(harness);
            let backup = if harness == HarnessKind::Antigravity {
                uninstall_antigravity_hooks(&config_path, &paths.backup_dir, timestamp_secs)?
            } else {
                uninstall_hooks(
                    &config_path,
                    &paths.backup_dir,
                    InstallerPaths::backup_prefix(harness),
                    timestamp_secs,
                )?
            };
            Ok(HarnessIntegrationOutcome {
                harness,
                installed: false,
                config_path: config_path.to_string_lossy().into_owned(),
                backup_path: backup.map(|path| path.to_string_lossy().into_owned()),
            })
        }
        IntegrationMode::Plugin => {
            let plugin_dir = paths.config_path(harness);
            let backup = uninstall_dsh_plugin(&plugin_dir, &paths.backup_dir, timestamp_secs)?;
            Ok(HarnessIntegrationOutcome {
                harness,
                installed: false,
                config_path: plugin_dir.to_string_lossy().into_owned(),
                backup_path: backup.map(|path| path.to_string_lossy().into_owned()),
            })
        }
    }
}

fn path_contains_marker(path: &Path, marker: &str) -> bool {
    fs::read_to_string(path)
        .map(|text| text.contains(marker))
        .unwrap_or(false)
}

fn read_json_value(path: &Path) -> Option<serde_json::Value> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Read-only check for Codex's `config.toml`. PawChan never rewrites it; when
/// `[features] hooks = false` is present we only surface a gentle warning so
/// the user knows why events may not arrive.
pub fn codex_hooks_disabled_warning(config_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(config_path).ok()?;
    if !codex_config_disables_hooks(&raw) {
        return None;
    }
    Some(format!(
        "Codex config {} sets `[features] hooks = false`. PawChan never edits your config.toml — change it to true (or remove the line) and restart Codex to receive hook events.",
        config_path.display()
    ))
}

/// Minimal, dependency-free TOML scan: `true` only when `[features]` explicitly
/// assigns `hooks = false` (later assignments win).
pub fn codex_config_disables_hooks(raw: &str) -> bool {
    let mut section = String::new();
    let mut disabled = false;
    for line in raw.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line
                .trim_matches(|ch| ch == '[' || ch == ']')
                .trim()
                .to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"').trim_matches('\'');
        let value = value.trim().trim_matches('"').trim_matches('\'');
        let is_hooks_key = (section == "features" && key == "hooks")
            || (section.is_empty() && key == "features.hooks");
        if is_hooks_key {
            disabled = value.eq_ignore_ascii_case("false");
        }
    }
    disabled
}

fn read_json_document(path: &Path) -> Result<(Option<Vec<u8>>, serde_json::Value), String> {
    match fs::read(path) {
        Ok(bytes) => {
            let value: serde_json::Value = serde_json::from_slice(&bytes)
                .map_err(|error| format!("failed to parse {}: {error}", path.display()))?;
            Ok((Some(bytes), value))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Ok((None, serde_json::Value::Object(serde_json::Map::new())))
        }
        Err(error) => Err(format!("failed to read {}: {error}", path.display())),
    }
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

fn unique_backup_path(backup_dir: &Path, prefix: &str, timestamp_secs: u64) -> PathBuf {
    let mut candidate = backup_dir.join(format!("{prefix}-{timestamp_secs}.json"));
    let mut counter = 1u32;
    while candidate.exists() {
        candidate = backup_dir.join(format!("{prefix}-{timestamp_secs}-{counter}.json"));
        counter += 1;
    }
    candidate
}

fn backup_file(
    backup_dir: &Path,
    prefix: &str,
    timestamp_secs: u64,
    original: Option<&[u8]>,
) -> Result<Option<PathBuf>, String> {
    let Some(original) = original else {
        return Ok(None);
    };
    fs::create_dir_all(backup_dir)
        .map_err(|error| format!("failed to create {}: {error}", backup_dir.display()))?;
    let path = unique_backup_path(backup_dir, prefix, timestamp_secs);
    fs::write(&path, original)
        .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
    Ok(Some(path))
}

/// Merge PawChan hook entries into a JSON hooks document, preserving unrelated
/// keys and foreign hook entries. Idempotent: previous PawChan entries are
/// replaced.
pub fn merge_hooks_document(
    existing: &serde_json::Value,
    events: &[&str],
    command: &str,
) -> serde_json::Value {
    cli_hooks::merge_hooks_with_events(existing, events, command)
}

/// Remove PawChan hook entries while preserving the rest of the document.
pub fn remove_hooks_document(existing: &serde_json::Value) -> serde_json::Value {
    cli_hooks::remove_hooks_with_marker(existing, cli_hooks::HOOK_COMMAND_MARKER)
}

fn install_hooks(
    config_path: &Path,
    backup_dir: &Path,
    prefix: &str,
    events: &[&str],
    command: &str,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let (original, existing) = read_json_document(config_path)?;
    let backup = backup_file(backup_dir, prefix, timestamp_secs, original.as_deref())?;
    let merged = merge_hooks_document(&existing, events, command);
    let text = serde_json::to_string_pretty(&merged)
        .map_err(|error| format!("failed to serialize {}: {error}", config_path.display()))?;
    write_atomic(config_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", config_path.display()))?;
    Ok(backup)
}

fn uninstall_hooks(
    config_path: &Path,
    backup_dir: &Path,
    prefix: &str,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    if !config_path.exists() {
        return Ok(None);
    }
    let (original, existing) = read_json_document(config_path)?;
    let backup = backup_file(backup_dir, prefix, timestamp_secs, original.as_deref())?;
    let cleaned = remove_hooks_document(&existing);
    let text = serde_json::to_string_pretty(&cleaned)
        .map_err(|error| format!("failed to serialize {}: {error}", config_path.display()))?;
    write_atomic(config_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", config_path.display()))?;
    Ok(backup)
}

fn install_antigravity_hooks(
    config_path: &Path,
    backup_dir: &Path,
    command: &str,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let (original, existing) = read_json_document(config_path)?;
    let backup = backup_file(
        backup_dir,
        InstallerPaths::backup_prefix(HarnessKind::Antigravity),
        timestamp_secs,
        original.as_deref(),
    )?;
    let merged = antigravity::merge_document(&existing, command);
    let text = serde_json::to_string_pretty(&merged)
        .map_err(|error| format!("failed to serialize {}: {error}", config_path.display()))?;
    write_atomic(config_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", config_path.display()))?;
    Ok(backup)
}

fn uninstall_antigravity_hooks(
    config_path: &Path,
    backup_dir: &Path,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    if !config_path.exists() {
        return Ok(None);
    }
    let (original, existing) = read_json_document(config_path)?;
    let backup = backup_file(
        backup_dir,
        InstallerPaths::backup_prefix(HarnessKind::Antigravity),
        timestamp_secs,
        original.as_deref(),
    )?;
    let cleaned = antigravity::remove_document(&existing);
    let text = serde_json::to_string_pretty(&cleaned)
        .map_err(|error| format!("failed to serialize {}: {error}", config_path.display()))?;
    write_atomic(config_path, &text)
        .map_err(|error| format!("failed to write {}: {error}", config_path.display()))?;
    Ok(backup)
}

fn dsh_backup_dir(backup_dir: &Path, timestamp_secs: u64) -> PathBuf {
    let mut candidate = backup_dir.join(format!("deepseek-harness-{timestamp_secs}"));
    let mut counter = 1u32;
    while candidate.exists() {
        candidate = backup_dir.join(format!("deepseek-harness-{timestamp_secs}-{counter}"));
        counter += 1;
    }
    candidate
}

fn copy_dir_all(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Materialize the bundled DeepSeek Harness thin plugin. If a previous copy
/// exists it is moved to the backup directory first so uninstall stays clean.
pub fn install_dsh_plugin(
    plugin_dir: &Path,
    backup_dir: &Path,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    let backup = if plugin_dir.exists() {
        fs::create_dir_all(backup_dir)
            .map_err(|error| format!("failed to create {}: {error}", backup_dir.display()))?;
        let backup_path = dsh_backup_dir(backup_dir, timestamp_secs);
        copy_dir_all(plugin_dir, &backup_path).map_err(|error| {
            format!(
                "failed to back up {} to {}: {error}",
                plugin_dir.display(),
                backup_path.display()
            )
        })?;
        fs::remove_dir_all(plugin_dir).map_err(|error| {
            format!("failed to replace previous plugin at {}: {error}", plugin_dir.display())
        })?;
        Some(backup_path)
    } else {
        None
    };
    fs::create_dir_all(plugin_dir)
        .map_err(|error| format!("failed to create {}: {error}", plugin_dir.display()))?;
    for (name, contents) in [
        ("package.json", DSH_PACKAGE_JSON),
        ("index.js", DSH_INDEX_JS),
        ("README.md", DSH_README_MD),
    ] {
        write_atomic(&plugin_dir.join(name), contents)
            .map_err(|error| format!("failed to write plugin {name}: {error}"))?;
    }
    Ok(backup)
}

/// Remove only the PawChan-managed plugin folder (marker verified).
pub fn uninstall_dsh_plugin(
    plugin_dir: &Path,
    backup_dir: &Path,
    timestamp_secs: u64,
) -> Result<Option<PathBuf>, String> {
    if !plugin_dir.exists() {
        return Ok(None);
    }
    if !path_contains_marker(&plugin_dir.join("index.js"), DSH_PLUGIN_MARKER) {
        return Err(format!(
            "refusing to remove {}: PawChan plugin marker not found",
            plugin_dir.display()
        ));
    }
    fs::create_dir_all(backup_dir)
        .map_err(|error| format!("failed to create {}: {error}", backup_dir.display()))?;
    let backup_path = dsh_backup_dir(backup_dir, timestamp_secs);
    copy_dir_all(plugin_dir, &backup_path).map_err(|error| {
        format!(
            "failed to back up {} to {}: {error}",
            plugin_dir.display(),
            backup_path.display()
        )
    })?;
    fs::remove_dir_all(plugin_dir)
        .map_err(|error| format!("failed to remove {}: {error}", plugin_dir.display()))?;
    Ok(Some(backup_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn paths_for(directory: &tempfile::TempDir) -> InstallerPaths {
        let home = directory.path().join("home");
        let backup_dir = directory.path().join("backups");
        InstallerPaths::for_home(&home, backup_dir)
    }

    #[test]
    fn codex_install_merges_hooks_backs_up_and_uninstalls_cleanly() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        fs::create_dir_all(paths.codex_hooks.parent().unwrap()).unwrap();
        fs::write(
            &paths.codex_hooks,
            r#"{"model":"gpt-5","hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo done"}]}]}}"#,
        )
        .unwrap();

        let hook_exe = Path::new("C:/PawChan/pawchan-hook.exe");
        let outcome = install(&paths, HarnessKind::Codex, hook_exe, 100).unwrap();
        assert!(outcome.installed);
        let backup = outcome.backup_path.unwrap();
        assert!(fs::read_to_string(&backup).unwrap().contains("gpt-5"));

        let installed = status(&paths, HarnessKind::Codex);
        assert!(installed.installed);
        assert_eq!(installed.backup_count, 1);
        assert_eq!(installed.events, CODEX_EVENTS.iter().map(|e| e.to_string()).collect::<Vec<_>>());

        let document: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.codex_hooks).unwrap()).unwrap();
        assert_eq!(document["model"], "gpt-5");
        let stop = document["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 2);
        assert_eq!(stop[0]["hooks"][0]["command"], "echo done");
        assert!(stop[1]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .contains("hook --harness codex"));

        // Installing twice is idempotent and writes a second backup.
        install(&paths, HarnessKind::Codex, hook_exe, 101).unwrap();
        let again: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.codex_hooks).unwrap()).unwrap();
        assert_eq!(again["hooks"]["Stop"].as_array().unwrap().len(), 2);

        uninstall(&paths, HarnessKind::Codex, 102).unwrap();
        let cleaned: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.codex_hooks).unwrap()).unwrap();
        assert_eq!(cleaned["model"], "gpt-5");
        assert_eq!(cleaned["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert!(cleaned["hooks"].get("PreToolUse").is_none());
        assert!(!status(&paths, HarnessKind::Codex).installed);
    }

    #[test]
    fn antigravity_uses_gemini_config_path_and_named_hook_block() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        assert!(paths
            .antigravity_hooks
            .ends_with(Path::new(".gemini").join("config").join("hooks.json")));

        // Pre-existing foreign blocks and user content must survive untouched.
        fs::create_dir_all(paths.antigravity_hooks.parent().unwrap()).unwrap();
        fs::write(
            &paths.antigravity_hooks,
            r#"{"other-tool":{"Stop":[{"type":"command","command":"echo other"}]},"pawchan":{"Stop":[]}}"#,
        )
        .unwrap();

        let outcome = install(
            &paths,
            HarnessKind::Antigravity,
            Path::new("/opt/pawchan-hook"),
            7,
        )
        .unwrap();
        assert!(outcome.backup_path.is_some(), "existing file must be backed up");
        let document: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.antigravity_hooks).unwrap()).unwrap();
        assert!(document["other-tool"]["Stop"].is_array(), "foreign block kept");

        let block = &document["pawchan"];
        for event in ["SessionStart", "PreInvocation", "PostInvocation", "Stop"] {
            let entries = block[event].as_array().unwrap();
            assert_eq!(entries.len(), 1, "{event} must be a flat handler array");
            assert_eq!(entries[0]["type"], "command");
            assert!(entries[0]["command"]
                .as_str()
                .unwrap()
                .contains("hook --harness antigravity"));
            assert!(entries[0].get("hooks").is_none(), "{event} must stay flat");
        }
        for event in ["PreToolUse", "PostToolUse"] {
            let entries = block[event].as_array().unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0]["matcher"], "*");
            assert_eq!(entries[0]["hooks"][0]["type"], "command");
            assert!(entries[0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("hook --harness antigravity"));
        }

        let antigravity_status = status(&paths, HarnessKind::Antigravity);
        assert!(antigravity_status.installed);
        assert_eq!(antigravity_status.config_path, paths.antigravity_hooks.to_string_lossy());
        assert_eq!(antigravity_status.events, ANTIGRAVITY_EVENTS.iter().map(|e| e.to_string()).collect::<Vec<_>>());
        let approval = antigravity_status.antigravity_approval.expect("antigravity approval policy exposed");
        assert!(!approval.approval_guard_enabled);
        assert_eq!(approval.approval_tools, vec!["run_command".to_string()]);

        // Uninstall writes a timestamped backup first and only drops "pawchan".
        let installed_raw = fs::read_to_string(&paths.antigravity_hooks).unwrap();
        let removed = uninstall(&paths, HarnessKind::Antigravity, 8).unwrap();
        let backup = PathBuf::from(removed.backup_path.unwrap());
        assert!(backup.to_string_lossy().contains("antigravity-8"));
        assert_eq!(fs::read_to_string(&backup).unwrap(), installed_raw);
        let cleaned: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.antigravity_hooks).unwrap()).unwrap();
        assert!(cleaned.get("pawchan").is_none());
        assert_eq!(
            cleaned["other-tool"]["Stop"][0]["command"], "echo other",
            "foreign hook block must survive uninstall"
        );
        assert!(!status(&paths, HarnessKind::Antigravity).installed);
    }

    #[test]
    fn antigravity_install_appends_approve_tools_when_guard_is_enabled() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        let policy = AntigravityApprovalPolicy::normalized(
            true,
            vec!["run_command".into(), "write_file".into()],
        );
        antigravity::save_policy(&paths.antigravity_policy, &policy).unwrap();

        install(
            &paths,
            HarnessKind::Antigravity,
            Path::new("/opt/pawchan-hook"),
            9,
        )
        .unwrap();
        let document: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.antigravity_hooks).unwrap()).unwrap();
        let command = document["pawchan"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(command.ends_with("hook --harness antigravity --approve-tools run_command,write_file"));
        let refreshed = status(&paths, HarnessKind::Antigravity);
        assert!(refreshed.antigravity_approval.unwrap().approval_guard_enabled);

        // Disabling the guard drops the flag again on reinstall.
        antigravity::save_policy(&paths.antigravity_policy, &AntigravityApprovalPolicy::default())
            .unwrap();
        install(
            &paths,
            HarnessKind::Antigravity,
            Path::new("/opt/pawchan-hook"),
            10,
        )
        .unwrap();
        let document: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.antigravity_hooks).unwrap()).unwrap();
        let command = document["pawchan"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(!command.contains("--approve-tools"));
    }

    #[test]
    fn codex_status_warns_when_config_disables_hooks_without_rewriting_it() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        fs::create_dir_all(paths.codex_config.parent().unwrap()).unwrap();
        fs::write(&paths.codex_config, "[features]\nhooks = false\n").unwrap();

        let codex_status = status(&paths, HarnessKind::Codex);
        let warning = codex_status.warning.expect("warning surfaced");
        assert!(warning.contains("hooks = false"));
        assert!(warning.contains("config.toml"));
        // Read-only guarantee: the user's config.toml is byte-for-byte unchanged.
        assert_eq!(
            fs::read_to_string(&paths.codex_config).unwrap(),
            "[features]\nhooks = false\n"
        );
        // Other harnesses never inherit the codex warning.
        assert!(status(&paths, HarnessKind::ClaudeCode).warning.is_none());

        fs::write(&paths.codex_config, "[features]\nhooks = true\n").unwrap();
        assert!(status(&paths, HarnessKind::Codex).warning.is_none());
    }

    #[test]
    fn codex_config_scanner_only_flags_explicit_false_in_features() {
        assert!(codex_config_disables_hooks("[features]\nhooks = false\n"));
        assert!(codex_config_disables_hooks("[features]\n# comment\nhooks=false # off\n"));
        assert!(codex_config_disables_hooks("features.hooks = false\n"));
        assert!(!codex_config_disables_hooks("[features]\nhooks = true\n"));
        assert!(!codex_config_disables_hooks("[other]\nhooks = false\n"));
        assert!(!codex_config_disables_hooks("model = \"gpt-5\"\n"));
        assert!(!codex_config_disables_hooks(""));
    }

    #[test]
    fn claude_install_keeps_existing_settings_and_records_backups() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        fs::create_dir_all(paths.claude_settings.parent().unwrap()).unwrap();
        fs::write(&paths.claude_settings, r#"{"theme":"dark"}"#).unwrap();
        let outcome = install(
            &paths,
            HarnessKind::ClaudeCode,
            Path::new("/bin/pawchan-hook"),
            42,
        )
        .unwrap();
        assert!(outcome.backup_path.is_some());
        let claude_status = status(&paths, HarnessKind::ClaudeCode);
        assert!(claude_status.installed);
        assert_eq!(claude_status.mode, IntegrationMode::Hooks);
        assert_eq!(claude_status.backup_count, 1);
        assert!(paths.latest_backup(HarnessKind::ClaudeCode).is_some());

        let document: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&paths.claude_settings).unwrap()).unwrap();
        assert_eq!(document["theme"], "dark");
        assert!(document["hooks"]["PermissionRequest"].is_array());
    }

    #[test]
    fn invalid_hook_config_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        fs::create_dir_all(paths.codex_hooks.parent().unwrap()).unwrap();
        fs::write(&paths.codex_hooks, "{broken").unwrap();
        let error = install(&paths, HarnessKind::Codex, Path::new("hook"), 1).unwrap_err();
        assert!(error.contains("failed to parse"));
        assert_eq!(fs::read_to_string(&paths.codex_hooks).unwrap(), "{broken");
    }

    #[test]
    fn dsh_plugin_install_backup_and_uninstall_guard_marker() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        let outcome = install(&paths, HarnessKind::DeepseekHarness, Path::new("hook"), 200).unwrap();
        assert!(outcome.installed);
        let plugin_dir = PathBuf::from(&outcome.config_path);
        assert!(plugin_dir.join("index.js").is_file());
        assert!(fs::read_to_string(plugin_dir.join("index.js"))
            .unwrap()
            .contains(DSH_PLUGIN_MARKER));
        let dsh_status = status(&paths, HarnessKind::DeepseekHarness);
        assert!(dsh_status.installed);
        assert_eq!(dsh_status.mode, IntegrationMode::Plugin);
        assert!(dsh_status.events.is_empty());

        // Reinstall backs up the previous plugin folder.
        let second = install(&paths, HarnessKind::DeepseekHarness, Path::new("hook"), 201).unwrap();
        assert!(second.backup_path.is_some());

        uninstall(&paths, HarnessKind::DeepseekHarness, 202).unwrap();
        assert!(!plugin_dir.exists());
        assert!(!status(&paths, HarnessKind::DeepseekHarness).installed);
    }

    #[test]
    fn dsh_uninstall_refuses_foreign_folder() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        fs::create_dir_all(&paths.dsh_plugin_dir).unwrap();
        fs::write(paths.dsh_plugin_dir.join("index.js"), "// user plugin").unwrap();
        let error = uninstall(&paths, HarnessKind::DeepseekHarness, 1).unwrap_err();
        assert!(error.contains("marker not found"));
        assert!(paths.dsh_plugin_dir.join("index.js").exists());
    }

    #[test]
    fn statuses_cover_four_core_harnesses() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths_for(&directory);
        let list = statuses(&paths);
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|status| !status.installed));
        assert_eq!(list[0].harness, HarnessKind::ClaudeCode);
        assert_eq!(list[3].harness, HarnessKind::DeepseekHarness);
    }

    #[test]
    fn merged_hooks_keep_foreign_matchers() {
        let existing = json!({
            "hooks": {
                "PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "command", "command": "other"}]}
                ]
            }
        });
        let merged = merge_hooks_document(
            &existing,
            ANTIGRAVITY_EVENTS,
            "\"pawchan-hook\" hook --harness antigravity",
        );
        let pre = merged["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["matcher"], "Bash");
        assert_eq!(pre[1]["matcher"], "*");
        let cleaned = remove_hooks_document(&merged);
        assert_eq!(cleaned["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
        assert!(cleaned["hooks"].get("PreInvocation").is_none());
    }
}
