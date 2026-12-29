// pattern: Functional Core
use crate::harness::mood::CompanionMood;
use crate::harness::persona::HarnessPersonaPolicy;
use crate::harness::protocol::{ApprovalResolution, HarnessStateSnapshot, PendingApproval};
use crate::harness::quota::HarnessQuotaSnapshot;
use serde::Serialize;
use specta::Type;
use tauri_specta::Event;

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "harness-state-updated")]
pub(crate) struct HarnessStateUpdated(pub(crate) HarnessStateSnapshot);

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "harness-approval-requested")]
pub(crate) struct HarnessApprovalRequested(pub(crate) PendingApproval);

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "harness-approval-resolved")]
pub(crate) struct HarnessApprovalResolved(pub(crate) ApprovalResolution);

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "harness-quota-updated")]
pub(crate) struct HarnessQuotaUpdated(pub(crate) Vec<HarnessQuotaSnapshot>);

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "harness-persona-updated")]
pub(crate) struct HarnessPersonaUpdated(pub(crate) HarnessPersonaPolicy);

#[derive(Clone, Serialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "companion-mood-updated")]
pub(crate) struct CompanionMoodUpdated(pub(crate) Option<CompanionMood>);
