// pattern: Imperative Shell
use crate::harness::protocol::{
    ApprovalDecision, ApprovalResolution, HarnessApprovalRequest, HarnessEvent, HarnessKind,
    HarnessState, HarnessStateSnapshot, PendingApproval,
};
use crate::harness::quota::{HarnessQuotaReport, HarnessQuotaSnapshot, QuotaKind};
use crate::harness::runtime::runtime_file_path;
use crate::harness::server::{start, HarnessBridge, HarnessEventSink};
use crate::lifecycle::{AppLifecycle, TaskScope, TaskStage};
use futures::StreamExt;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;

#[derive(Default)]
struct RecordingSink {
    states: Mutex<Vec<HarnessStateSnapshot>>,
    approvals: Mutex<Vec<PendingApproval>>,
    resolutions: Mutex<Vec<ApprovalResolution>>,
    quotas: Mutex<Vec<Vec<HarnessQuotaSnapshot>>>,
}

impl HarnessEventSink for RecordingSink {
    fn emit_state(&self, snapshot: &HarnessStateSnapshot) {
        self.states.lock().unwrap().push(snapshot.clone());
    }

    fn emit_approval_requested(&self, approval: &PendingApproval) {
        self.approvals.lock().unwrap().push(approval.clone());
    }

    fn emit_approval_resolved(&self, resolution: &ApprovalResolution) {
        self.resolutions.lock().unwrap().push(resolution.clone());
    }

    fn emit_quota(&self, quotas: &[HarnessQuotaSnapshot]) {
        self.quotas.lock().unwrap().push(quotas.to_vec());
    }
}

struct TestBridge {
    _directory: TempDir,
    _lifecycle: AppLifecycle,
    bridge: HarnessBridge,
    sink: Arc<RecordingSink>,
    info: crate::harness::protocol::HarnessRuntimeInfo,
}

impl TestBridge {
    fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let lifecycle = AppLifecycle::new();
        let scope: TaskScope = lifecycle.scope(TaskStage::Service, "harness-test");
        let sink = Arc::new(RecordingSink::default());
        let bridge = start(directory.path(), &scope, sink.clone()).unwrap();
        let info = serde_json::from_str(
            &std::fs::read_to_string(runtime_file_path(directory.path())).unwrap(),
        )
        .unwrap();
        Self {
            _directory: directory,
            _lifecycle: lifecycle,
            bridge,
            sink,
            info,
        }
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.bridge.port())
    }
}

fn sample_event(state: HarnessState) -> HarnessEvent {
    HarnessEvent {
        harness: HarnessKind::ClaudeCode,
        session_id: "sess-1".into(),
        model_name: Some("deepseek-v4-pro".into()),
        state,
        summary: "Running cargo test".into(),
        active_subagents: 0,
        timestamp: String::new(),
    }
}

async fn wait_for_pending(bridge: &HarnessBridge) -> PendingApproval {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(pending) = bridge.pending_approvals().into_iter().next() {
            return pending;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "approval was not registered"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_file_exposes_health_and_requires_auth() {
    let test = TestBridge::start();
    assert_eq!(test.info.port, test.bridge.port());
    assert_eq!(test.info.token.len(), 64);
    assert_eq!(test.info.pid, std::process::id());

    let client = reqwest::Client::new();
    let response = client
        .get(format!("{}/v1/harness/health", test.base_url()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);

    let response = client
        .get(format!("{}/v1/harness/health", test.base_url()))
        .bearer_auth(&test.info.token)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["ok"], true);
    assert_eq!(body["protocol_version"], 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_require_auth_and_update_snapshot() {
    let test = TestBridge::start();
    let client = reqwest::Client::new();
    let event = sample_event(HarnessState::RunningTool);

    let unauthorized = client
        .post(format!("{}/v1/harness/events", test.base_url()))
        .json(&event)
        .send()
        .await
        .unwrap();
    assert_eq!(unauthorized.status(), 401);

    let response = client
        .post(format!("{}/v1/harness/events", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&event)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let snapshot: HarnessStateSnapshot = response.json().await.unwrap();
    assert_eq!(snapshot.state, HarnessState::RunningTool);
    assert_eq!(snapshot.harness, Some(HarnessKind::ClaudeCode));
    assert_eq!(snapshot.session_id.as_deref(), Some("sess-1"));
    assert_eq!(snapshot.model_name.as_deref(), Some("deepseek-v4-pro"));
    assert!(!snapshot.timestamp.is_empty());

    let stored = test.bridge.snapshot();
    assert_eq!(stored, snapshot);
    assert_eq!(test.sink.states.lock().unwrap().len(), 1);

    let bad = client
        .post(format!("{}/v1/harness/events", test.base_url()))
        .bearer_auth(&test.info.token)
        .body("{\"state\": 1}")
        .header("content-type", "application/json")
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approval_blocks_until_resolved_and_emits_resolution() {
    let test = TestBridge::start();
    let client = reqwest::Client::new();
    let request = HarnessApprovalRequest {
        harness: HarnessKind::ClaudeCode,
        session_id: "sess-1".into(),
        tool_name: "Bash".into(),
        summary: "Bash: cargo test".into(),
        detail: "{\"command\":\"cargo test\"}".into(),
        timeout_secs: Some(30),
    };
    let approval_request = tokio::spawn({
        let client = client.clone();
        let url = format!("{}/v1/harness/approvals", test.base_url());
        let token = test.info.token.clone();
        async move {
            client
                .post(url)
                .bearer_auth(token)
                .json(&request)
                .send()
                .await
                .unwrap()
                .json::<ApprovalResolution>()
                .await
                .unwrap()
        }
    });

    let pending = wait_for_pending(&test.bridge).await;
    assert_eq!(pending.tool_name, "Bash");
    assert_eq!(pending.timeout_secs, 30);
    assert_eq!(test.bridge.snapshot().state, HarnessState::WaitingApproval);
    assert_eq!(test.sink.approvals.lock().unwrap().len(), 1);

    let resolved = test
        .bridge
        .resolve_approval(&pending.id, ApprovalDecision::Allow, None)
        .unwrap();
    assert_eq!(resolved.decision, ApprovalDecision::Allow);
    let response = tokio::time::timeout(Duration::from_secs(3), approval_request)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(response.decision, ApprovalDecision::Allow);
    assert_eq!(
        test.sink.resolutions.lock().unwrap().first().unwrap().decision,
        ApprovalDecision::Allow
    );
    assert_eq!(test.bridge.snapshot().state, HarnessState::RunningTool);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approval_times_out_and_resets_state() {
    let test = TestBridge::start();
    let client = reqwest::Client::new();
    let request = HarnessApprovalRequest {
        harness: HarnessKind::Codex,
        session_id: "sess-2".into(),
        tool_name: "Edit".into(),
        summary: "Edit src/main.rs".into(),
        detail: String::new(),
        timeout_secs: Some(1),
    };
    let response = client
        .post(format!("{}/v1/harness/approvals", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&request)
        .send()
        .await
        .unwrap()
        .json::<ApprovalResolution>()
        .await
        .unwrap();
    assert_eq!(response.decision, ApprovalDecision::Timeout);
    assert_eq!(
        test.sink.resolutions.lock().unwrap().first().unwrap().decision,
        ApprovalDecision::Timeout
    );
    assert_eq!(test.bridge.snapshot().state, HarnessState::Idle);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quota_reports_require_auth_and_emit_snapshots() {
    let test = TestBridge::start();
    let client = reqwest::Client::new();
    let report = HarnessQuotaReport {
        harness: HarnessKind::DeepseekHarness,
        provider: "deepseek".into(),
        model_name: Some("deepseek-v4-pro".into()),
        kind: QuotaKind::Balance,
        remaining: 42.5,
        limit: None,
        unit: "CNY".into(),
        resets_at: None,
        label: Some("DeepSeek".into()),
        updated_at: None,
    };

    let unauthorized = client
        .post(format!("{}/v1/harness/quota", test.base_url()))
        .json(&report)
        .send()
        .await
        .unwrap();
    assert_eq!(unauthorized.status(), 401);

    let response = client
        .post(format!("{}/v1/harness/quota", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&report)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let _: Vec<HarnessQuotaSnapshot> = response.json().await.unwrap();
    let emitted = test.sink.quotas.lock().unwrap();
    assert_eq!(emitted.len(), 1);
    assert_eq!(emitted[0].len(), 1);
    assert_eq!(emitted[0][0].remaining, 42.5);
    assert_eq!(emitted[0][0].unit, "CNY");
    drop(emitted);

    let listed = client
        .get(format!("{}/v1/harness/quota", test.base_url()))
        .bearer_auth(&test.info.token)
        .send()
        .await
        .unwrap();
    assert_eq!(listed.status(), 200);
    let listed: Vec<HarnessQuotaSnapshot> = listed.json().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].provider, "deepseek");

    let invalid = client
        .post(format!("{}/v1/harness/quota", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&HarnessQuotaReport {
            remaining: -1.0,
            ..report
        })
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 400);

    let malformed = client
        .post(format!("{}/v1/harness/quota", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&serde_json::json!({ "remaining": "not a number" }))
        .send()
        .await
        .unwrap();
    assert_eq!(malformed.status(), 400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn websocket_broadcasts_state_events() {
    let test = TestBridge::start();
    let url = format!(
        "ws://127.0.0.1:{}/v1/harness/ws?token={}",
        test.bridge.port(),
        test.info.token
    );
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let hello = socket.next().await.unwrap().unwrap();
    let hello: Value = serde_json::from_str(&hello.into_text().unwrap()).unwrap();
    assert_eq!(hello["type"], "state");
    assert_eq!(hello["payload"]["state"], "idle");

    let client = reqwest::Client::new();
    client
        .post(format!("{}/v1/harness/events", test.base_url()))
        .bearer_auth(&test.info.token)
        .json(&sample_event(HarnessState::Coding))
        .send()
        .await
        .unwrap();

    let pushed = tokio::time::timeout(Duration::from_secs(3), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let pushed: Value = serde_json::from_str(&pushed.into_text().unwrap()).unwrap();
    assert_eq!(pushed["type"], "state");
    assert_eq!(pushed["payload"]["state"], "coding");
}
