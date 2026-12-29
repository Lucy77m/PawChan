// pattern: Imperative Shell
//! In-memory approval broker with oneshot channels for blocking hooks.
use crate::harness::protocol::{
    truncate_chars, ApprovalDecision, ApprovalResolution, HarnessApprovalRequest, PendingApproval,
    DEFAULT_APPROVAL_TIMEOUT_SECS, MAX_APPROVAL_TIMEOUT_SECS,
};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::oneshot;

struct PendingEntry {
    approval: PendingApproval,
    sender: Option<oneshot::Sender<ApprovalResolution>>,
}

#[derive(Default)]
struct BrokerInner {
    entries: HashMap<String, PendingEntry>,
    order: Vec<String>,
}

pub struct ApprovalBroker {
    inner: Mutex<BrokerInner>,
}

impl Default for ApprovalBroker {
    fn default() -> Self {
        Self::new()
    }
}

impl ApprovalBroker {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BrokerInner::default()),
        }
    }

    pub fn register(
        &self,
        request: HarnessApprovalRequest,
    ) -> (PendingApproval, oneshot::Receiver<ApprovalResolution>) {
        let tool_name = {
            let trimmed = truncate_chars(&request.tool_name, 80);
            if trimmed.is_empty() {
                "Tool".to_string()
            } else {
                trimmed
            }
        };
        let session_id = {
            let trimmed = truncate_chars(&request.session_id, 96);
            if trimmed.is_empty() {
                request.harness.as_str().to_string()
            } else {
                trimmed
            }
        };
        let timeout_secs = request
            .timeout_secs
            .unwrap_or(DEFAULT_APPROVAL_TIMEOUT_SECS)
            .clamp(1, MAX_APPROVAL_TIMEOUT_SECS);
        let approval = PendingApproval {
            id: uuid::Uuid::new_v4().to_string(),
            harness: request.harness,
            session_id,
            tool_name,
            summary: truncate_chars(&request.summary, 200),
            detail: truncate_chars(&request.detail, 400),
            timeout_secs,
            created_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        };
        let (sender, receiver) = oneshot::channel();
        {
            let mut inner = self.inner.lock().unwrap();
            inner.order.push(approval.id.clone());
            inner.entries.insert(
                approval.id.clone(),
                PendingEntry {
                    approval: approval.clone(),
                    sender: Some(sender),
                },
            );
        }
        (approval, receiver)
    }

    pub fn resolve(
        &self,
        id: &str,
        decision: ApprovalDecision,
        reason: Option<String>,
    ) -> Option<ApprovalResolution> {
        let entry = {
            let mut inner = self.inner.lock().unwrap();
            let entry = inner.entries.remove(id)?;
            inner.order.retain(|candidate| candidate != id);
            entry
        };
        let reason = reason
            .map(|value| truncate_chars(&value, 200))
            .filter(|value| !value.is_empty());
        let resolution = ApprovalResolution {
            id: id.to_string(),
            decision,
            reason,
        };
        if let Some(sender) = entry.sender {
            let _ = sender.send(resolution.clone());
        }
        Some(resolution)
    }

    pub fn pending(&self) -> Vec<PendingApproval> {
        let inner = self.inner.lock().unwrap();
        inner
            .order
            .iter()
            .filter_map(|id| inner.entries.get(id).map(|entry| entry.approval.clone()))
            .collect()
    }

    pub fn clear(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let removed = inner.entries.len();
        inner.entries.clear();
        inner.order.clear();
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::protocol::HarnessKind;

    fn request(timeout_secs: Option<u64>) -> HarnessApprovalRequest {
        HarnessApprovalRequest {
            harness: HarnessKind::ClaudeCode,
            session_id: String::new(),
            tool_name: " Bash ".into(),
            summary: "Bash: cargo test".into(),
            detail: "{\"command\":\"cargo test\"}".into(),
            timeout_secs,
        }
    }

    #[tokio::test]
    async fn register_and_resolve_delivers_decision() {
        let broker = ApprovalBroker::new();
        let (pending, receiver) = broker.register(request(None));
        assert_eq!(pending.harness, HarnessKind::ClaudeCode);
        assert_eq!(pending.session_id, "claude-code");
        assert_eq!(pending.tool_name, "Bash");
        assert_eq!(pending.timeout_secs, DEFAULT_APPROVAL_TIMEOUT_SECS);
        assert_eq!(broker.pending().len(), 1);

        let resolution = broker
            .resolve(&pending.id, ApprovalDecision::Deny, Some("too risky".into()))
            .unwrap();
        assert_eq!(resolution.decision, ApprovalDecision::Deny);
        assert_eq!(resolution.reason.as_deref(), Some("too risky"));
        assert_eq!(receiver.await.unwrap(), resolution);
        assert!(broker.pending().is_empty());
        assert!(broker
            .resolve(&pending.id, ApprovalDecision::Allow, None)
            .is_none());
    }

    #[test]
    fn timeout_is_clamped_and_ids_are_unique() {
        let broker = ApprovalBroker::new();
        let (first, _rx1) = broker.register(request(Some(0)));
        let (second, _rx2) = broker.register(request(Some(99_999)));
        assert_eq!(first.timeout_secs, 1);
        assert_eq!(second.timeout_secs, MAX_APPROVAL_TIMEOUT_SECS);
        assert_ne!(first.id, second.id);
        assert_eq!(broker.pending().len(), 2);
        assert_eq!(broker.clear(), 2);
        assert!(broker.pending().is_empty());
    }

    #[test]
    fn blank_tool_name_falls_back_and_long_fields_are_truncated() {
        let broker = ApprovalBroker::new();
        let (pending, _rx) = broker.register(HarnessApprovalRequest {
            harness: HarnessKind::Codex,
            session_id: "  ".into(),
            tool_name: "   ".into(),
            summary: "s".repeat(500),
            detail: "d".repeat(900),
            timeout_secs: Some(30),
        });
        assert_eq!(pending.tool_name, "Tool");
        assert_eq!(pending.session_id, "codex");
        assert!(pending.summary.chars().count() <= 201);
        assert!(pending.detail.chars().count() <= 401);
    }
}
