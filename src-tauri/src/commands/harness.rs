// pattern: Imperative Shell
//! IPC commands for inspecting and resolving harness state.
use crate::error::KokoroError;
use crate::harness::protocol::{ApprovalDecision, HarnessStateSnapshot, PendingApproval};
use crate::harness::HarnessBridge;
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
