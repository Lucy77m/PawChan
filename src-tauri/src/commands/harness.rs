// pattern: Imperative Shell
//! IPC commands for inspecting and resolving harness state and installing
//! per-harness integrations.
use crate::error::KokoroError;
use crate::harness::antigravity::{self, AntigravityApprovalPolicy};
use crate::harness::installer::{
    self, HarnessIntegrationOutcome, HarnessIntegrationStatus, InstallerPaths,
};
use crate::harness::persona::{HarnessPersonaPolicy, HarnessPersonaRuntime};
use crate::harness::protocol::{ApprovalDecision, HarnessKind, HarnessStateSnapshot, PendingApproval};
use crate::harness::quota::HarnessQuotaSnapshot;
use crate::harness::HarnessBridge;
use crate::utils::paths::try_app_data_dir;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn get_harness_state(
    bridge: State<'_, HarnessBridge>,
) -> Result<HarnessStateSnapshot, KokoroError> {
    Ok(bridge.snapshot())
}

#[tauri::command]
#[specta::specta]
pub async fn get_pending_harness_approvals(
    bridge: State<'_, HarnessBridge>,
) -> Result<Vec<PendingApproval>, KokoroError> {
    Ok(bridge.pending_approvals())
}

#[tauri::command]
#[specta::specta]
pub async fn resolve_harness_approval(
    bridge: State<'_, HarnessBridge>,
    approval_id: String,
    allow: bool,
    reason: Option<String>,
) -> Result<bool, KokoroError> {
    let decision = if allow {
        ApprovalDecision::Allow
    } else {
        ApprovalDecision::Deny
    };
    Ok(bridge.resolve_approval(&approval_id, decision, reason).is_some())
}

#[tauri::command]
#[specta::specta]
pub async fn get_harness_quota(
    bridge: State<'_, HarnessBridge>,
) -> Result<Vec<HarnessQuotaSnapshot>, KokoroError> {
    Ok(bridge.quota_snapshot())
}

#[tauri::command]
#[specta::specta]
pub async fn get_harness_persona_policy(
    persona: State<'_, HarnessPersonaRuntime>,
) -> Result<HarnessPersonaPolicy, KokoroError> {
    Ok(persona.policy())
}

#[tauri::command]
#[specta::specta]
pub async fn set_harness_persona_lock(
    character_id: Option<String>,
    persona: State<'_, HarnessPersonaRuntime>,
    bridge: State<'_, HarnessBridge>,
) -> Result<HarnessPersonaPolicy, KokoroError> {
    let policy = persona.set_lock(character_id)?;
    persona.refresh_from_snapshot(&bridge.snapshot());
    Ok(policy)
}

#[tauri::command]
#[specta::specta]
pub async fn set_harness_auto_switch(
    enabled: bool,
    persona: State<'_, HarnessPersonaRuntime>,
    bridge: State<'_, HarnessBridge>,
) -> Result<HarnessPersonaPolicy, KokoroError> {
    let policy = persona.set_auto_switch(enabled)?;
    persona.refresh_from_snapshot(&bridge.snapshot());
    Ok(policy)
}

fn home_dir() -> Result<PathBuf, KokoroError> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| KokoroError::Config("cannot resolve the home directory".into()))
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn resolve_paths() -> Result<InstallerPaths, KokoroError> {
    let home = home_dir()?;
    let app_data = try_app_data_dir()?;
    let mut paths = InstallerPaths::for_home(&home, app_data.join(installer::BACKUP_DIR_NAME));
    paths.antigravity_policy = app_data.join("harness").join("antigravity.json");
    if let Some(path) = env_path("PAWCHAN_CLAUDE_SETTINGS") {
        paths.claude_settings = path;
    }
    if let Some(path) = env_path("PAWCHAN_CODEX_HOOKS") {
        // Keep the Codex warning check anchored next to the overridden hooks file.
        if let Some(parent) = path.parent() {
            paths.codex_config = parent.join("config.toml");
        }
        paths.codex_hooks = path;
    }
    if let Some(path) = env_path("PAWCHAN_CODEX_CONFIG") {
        paths.codex_config = path;
    }
    if let Some(path) = env_path("PAWCHAN_ANTIGRAVITY_HOOKS") {
        paths.antigravity_hooks = path;
    }
    if let Some(path) = env_path("PAWCHAN_DSH_PLUGIN_DIR") {
        paths.dsh_plugin_dir = path;
    }
    if let Some(path) = env_path("PAWCHAN_BACKUP_DIR") {
        paths.backup_dir = path;
    }
    Ok(paths)
}

fn resolve_hook_exe() -> Result<PathBuf, KokoroError> {
    if let Some(path) = env_path("PAWCHAN_HOOK_EXE") {
        return Ok(path);
    }
    let current = std::env::current_exe()
        .map_err(|error| KokoroError::Internal(format!("cannot resolve current executable: {error}")))?;
    let file_name = if cfg!(windows) {
        "pawchan-hook.exe"
    } else {
        "pawchan-hook"
    };
    let candidate = current
        .parent()
        .map(|parent| parent.join(file_name))
        .unwrap_or_else(|| PathBuf::from(file_name));
    if candidate.is_file() {
        Ok(candidate)
    } else {
        Err(KokoroError::NotFound(format!(
            "pawchan-hook was not found at {}. Build it with `cargo build --bin pawchan-hook` or set PAWCHAN_HOOK_EXE.",
            candidate.display()
        )))
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn map_install_error(error: String) -> KokoroError {
    KokoroError::Io(error)
}

fn ensure_core_harness(harness: HarnessKind) -> Result<(), KokoroError> {
    if installer::CORE_HARNESSES.contains(&harness) {
        Ok(())
    } else {
        Err(KokoroError::Validation(format!(
            "{} does not have an installer yet",
            harness.as_str()
        )))
    }
}

#[tauri::command]
#[specta::specta]
pub async fn get_harness_integrations() -> Result<Vec<HarnessIntegrationStatus>, KokoroError> {
    let paths = resolve_paths()?;
    Ok(installer::statuses(&paths))
}

#[tauri::command]
#[specta::specta]
pub async fn install_harness_integration(
    harness: HarnessKind,
) -> Result<HarnessIntegrationOutcome, KokoroError> {
    ensure_core_harness(harness)?;
    let paths = resolve_paths()?;
    let hook_exe = resolve_hook_exe()?;
    installer::install(&paths, harness, &hook_exe, now_secs()).map_err(map_install_error)
}

#[tauri::command]
#[specta::specta]
pub async fn uninstall_harness_integration(
    harness: HarnessKind,
) -> Result<HarnessIntegrationOutcome, KokoroError> {
    ensure_core_harness(harness)?;
    let paths = resolve_paths()?;
    installer::uninstall(&paths, harness, now_secs()).map_err(map_install_error)
}

/// Persist the optional Antigravity blocking approval policy
/// (`app_data/harness/antigravity.json`). When Antigravity is already
/// installed, the hook command is refreshed so `--approve-tools` reflects the
/// new policy immediately (the refresh itself is backed up like any install).
#[tauri::command]
#[specta::specta]
pub async fn set_antigravity_approval_guard(
    enabled: bool,
    tools: Vec<String>,
) -> Result<AntigravityApprovalPolicy, KokoroError> {
    let paths = resolve_paths()?;
    let policy = AntigravityApprovalPolicy::normalized(enabled, tools);
    antigravity::save_policy(&paths.antigravity_policy, &policy).map_err(KokoroError::Io)?;
    if installer::status(&paths, HarnessKind::Antigravity).installed {
        let hook_exe = resolve_hook_exe()?;
        installer::install(&paths, HarnessKind::Antigravity, &hook_exe, now_secs())
            .map_err(map_install_error)?;
    }
    Ok(policy)
}
