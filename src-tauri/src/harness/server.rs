// pattern: Imperative Shell
//! Loopback HTTP/WebSocket bridge for multi-harness events and approvals.
use crate::harness::approval::ApprovalBroker;
use crate::harness::companion::CompanionRuntime;
use crate::harness::events::{
    HarnessApprovalRequested, HarnessApprovalResolved, HarnessQuotaUpdated, HarnessStateUpdated,
};
use crate::harness::persona::HarnessPersonaRuntime;
use crate::harness::protocol::{
    normalize_event, ApprovalDecision, ApprovalResolution, HarnessApprovalRequest, HarnessEvent,
    HarnessState, HarnessStateSnapshot, PendingApproval, PROTOCOL_VERSION,
};
use crate::harness::quota::{HarnessQuotaReport, HarnessQuotaSnapshot, QuotaStore};
use crate::harness::runtime::{
    build_runtime_info, generate_token, remove_runtime_info, runtime_file_path, write_runtime_info,
};
use crate::harness::state::HarnessStateStore;
use crate::lifecycle::TaskScope;
use futures::{SinkExt, StreamExt};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;
use std::sync::RwLock;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use warp::reply::Reply;
use warp::Filter;

const MAX_BODY_BYTES: u64 = 64 * 1024;
const IDLE_TICK: Duration = Duration::from_secs(5);

/// Bridge output boundary. The desktop implementation forwards Tauri events and
/// surfaces the bubble window; tests record emissions in memory.
pub trait HarnessEventSink: Send + Sync {
    fn emit_state(&self, snapshot: &HarnessStateSnapshot);
    fn emit_approval_requested(&self, approval: &PendingApproval);
    fn emit_approval_resolved(&self, resolution: &ApprovalResolution);
    fn emit_quota(&self, _quotas: &[HarnessQuotaSnapshot]) {}
    /// Every reported event, also when it does not change the shown state.
    fn observe_event(&self, _event: &HarnessEvent) {}
}

pub(crate) struct TauriHarnessSink {
    app: tauri::AppHandle,
    persona: HarnessPersonaRuntime,
    companion: Option<CompanionRuntime>,
}

impl TauriHarnessSink {
    pub(crate) fn new(
        app: tauri::AppHandle,
        persona: HarnessPersonaRuntime,
        companion: Option<CompanionRuntime>,
    ) -> Self {
        Self {
            app,
            persona,
            companion,
        }
    }
}

impl HarnessEventSink for TauriHarnessSink {
    fn observe_event(&self, event: &HarnessEvent) {
        if let Some(companion) = &self.companion {
            companion.observe(event);
        }
    }

    fn emit_state(&self, snapshot: &HarnessStateSnapshot) {
        self.persona.observe(snapshot);
        if snapshot.state != HarnessState::Idle {
            if let Err(error) = crate::commands::pet::ensure_bubble_window(&self.app) {
                tracing::debug!(target: "harness", %error, "bubble window was not shown for harness state");
            }
        }
        if let Err(error) =
            crate::ipc::wire::emit(&self.app, HarnessStateUpdated(snapshot.clone()))
        {
            tracing::debug!(target: "harness", %error, "failed to emit harness state event");
        }
    }

    fn emit_approval_requested(&self, approval: &PendingApproval) {
        if let Err(error) = crate::commands::pet::ensure_bubble_window(&self.app) {
            tracing::debug!(target: "harness", %error, "bubble window was not shown for approval");
        }
        if let Err(error) =
            crate::ipc::wire::emit(&self.app, HarnessApprovalRequested(approval.clone()))
        {
            tracing::debug!(target: "harness", %error, "failed to emit approval request event");
        }
    }

    fn emit_approval_resolved(&self, resolution: &ApprovalResolution) {
        if let Err(error) =
            crate::ipc::wire::emit(&self.app, HarnessApprovalResolved(resolution.clone()))
        {
            tracing::debug!(target: "harness", %error, "failed to emit approval resolution event");
        }
    }

    fn emit_quota(&self, quotas: &[HarnessQuotaSnapshot]) {
        if let Err(error) =
            crate::ipc::wire::emit(&self.app, HarnessQuotaUpdated(quotas.to_vec()))
        {
            tracing::debug!(target: "harness", %error, "failed to emit harness quota event");
        }
    }
}

struct BridgeInner {
    token: String,
    store: RwLock<HarnessStateStore>,
    broker: ApprovalBroker,
    sink: Arc<dyn HarnessEventSink>,
    last_snapshot: RwLock<HarnessStateSnapshot>,
    quotas: RwLock<QuotaStore>,
    last_quotas: RwLock<Vec<HarnessQuotaSnapshot>>,
    port: AtomicU16,
    broadcast: broadcast::Sender<String>,
}

#[derive(Clone)]
pub struct HarnessBridge {
    inner: Arc<BridgeInner>,
}

impl HarnessBridge {
    fn new(token: String, sink: Arc<dyn HarnessEventSink>) -> Self {
        let (broadcast, _receiver) = broadcast::channel(64);
        Self {
            inner: Arc::new(BridgeInner {
                token,
                store: RwLock::new(HarnessStateStore::new()),
                broker: ApprovalBroker::new(),
                sink,
                last_snapshot: RwLock::new(HarnessStateSnapshot::idle()),
                quotas: RwLock::new(QuotaStore::new()),
                last_quotas: RwLock::new(Vec::new()),
                port: AtomicU16::new(0),
                broadcast,
            }),
        }
    }

    fn token(&self) -> String {
        self.inner.token.clone()
    }

    pub fn port(&self) -> u16 {
        self.inner.port.load(Ordering::SeqCst)
    }

    fn set_port(&self, port: u16) {
        self.inner.port.store(port, Ordering::SeqCst);
    }

    pub fn snapshot(&self) -> HarnessStateSnapshot {
        let mut store = self.inner.store.write().unwrap();
        store.snapshot(Instant::now())
    }

    pub fn pending_approvals(&self) -> Vec<PendingApproval> {
        self.inner.broker.pending()
    }

    pub fn quota_snapshot(&self) -> Vec<HarnessQuotaSnapshot> {
        self.inner.quotas.write().unwrap().list(Instant::now())
    }

    pub fn report_quota(
        &self,
        report: HarnessQuotaReport,
    ) -> Result<Vec<HarnessQuotaSnapshot>, String> {
        let now = Instant::now();
        let list = {
            let mut quotas = self.inner.quotas.write().unwrap();
            quotas.record(report, now)?;
            quotas.list(now)
        };
        self.publish_quotas(list.clone());
        Ok(list)
    }

    pub fn publish_event(&self, event: HarnessEvent) -> HarnessStateSnapshot {
        let mut event = normalize_event(event);
        if event.timestamp.is_empty() {
            event.timestamp =
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        }
        self.inner.sink.observe_event(&event);
        let snapshot = {
            let mut store = self.inner.store.write().unwrap();
            store.record(event, Instant::now())
        };
        self.publish_snapshot(snapshot.clone());
        snapshot
    }

    pub fn resolve_approval(
        &self,
        id: &str,
        decision: ApprovalDecision,
        reason: Option<String>,
    ) -> Option<ApprovalResolution> {
        let resolution = self.inner.broker.resolve(id, decision, reason)?;
        self.emit_resolution(&resolution);
        Some(resolution)
    }

    fn publish_snapshot(&self, snapshot: HarnessStateSnapshot) {
        *self.inner.last_snapshot.write().unwrap() = snapshot.clone();
        self.inner.sink.emit_state(&snapshot);
        self.broadcast("state", &snapshot);
    }

    fn publish_quotas(&self, quotas: Vec<HarnessQuotaSnapshot>) {
        *self.inner.last_quotas.write().unwrap() = quotas.clone();
        self.inner.sink.emit_quota(&quotas);
        self.broadcast("quota", &quotas);
    }

    fn publish_approval_requested(&self, pending: &PendingApproval) {
        self.inner.sink.emit_approval_requested(pending);
        self.broadcast("approval_requested", pending);
    }

    fn emit_resolution(&self, resolution: &ApprovalResolution) {
        self.inner.sink.emit_approval_resolved(resolution);
        self.broadcast("approval_resolved", resolution);
    }

    fn broadcast<T: Serialize>(&self, kind: &str, payload: &T) {
        #[derive(Serialize)]
        struct Envelope<'a, T: Serialize> {
            r#type: &'a str,
            payload: &'a T,
        }
        if let Ok(text) = serde_json::to_string(&Envelope {
            r#type: kind,
            payload,
        }) {
            let _ = self.inner.broadcast.send(text);
        }
    }

    fn tick(&self) {
        let snapshot = self.snapshot();
        let changed = *self.inner.last_snapshot.read().unwrap() != snapshot;
        if changed {
            self.publish_snapshot(snapshot);
        }
        let quotas = self.quota_snapshot();
        let quotas_changed = *self.inner.last_quotas.read().unwrap() != quotas;
        if quotas_changed {
            self.publish_quotas(quotas);
        }
    }

    fn cancel_pending(&self) {
        let _ = self.inner.broker.clear();
    }
}

#[derive(Debug)]
struct Unauthorized;

impl warp::reject::Reject for Unauthorized {}

fn token_matches(actual: &str, expected: &str) -> bool {
    let actual = actual.as_bytes();
    let expected = expected.as_bytes();
    if actual.len() != expected.len() {
        return false;
    }
    actual
        .iter()
        .zip(expected)
        .fold(0u8, |acc, (left, right)| acc | (left ^ right))
        == 0
}

fn with_bearer_auth(
    bridge: HarnessBridge,
) -> impl Filter<Extract = (HarnessBridge,), Error = warp::Rejection> + Clone {
    warp::header::optional::<String>("authorization").and_then(move |header: Option<String>| {
        let bridge = bridge.clone();
        async move {
            let expected = format!("Bearer {}", bridge.token());
            match header {
                Some(value) if token_matches(&value, &expected) => Ok(bridge),
                _ => Err(warp::reject::custom(Unauthorized)),
            }
        }
    })
}

fn with_query_auth(
    bridge: HarnessBridge,
) -> impl Filter<Extract = (HarnessBridge,), Error = warp::Rejection> + Clone {
    warp::query::<HashMap<String, String>>().and_then(move |params: HashMap<String, String>| {
        let bridge = bridge.clone();
        async move {
            let provided = params.get("token").map(String::as_str).unwrap_or_default();
            let expected = bridge.token();
            if token_matches(provided, &expected) {
                Ok(bridge)
            } else {
                Err(warp::reject::custom(Unauthorized))
            }
        }
    })
}

fn routes(
    bridge: HarnessBridge,
) -> impl Filter<Extract = (warp::reply::Response,), Error = warp::Rejection> + Clone {
    let health = warp::path!("v1" / "harness" / "health")
        .and(warp::get())
        .and(with_bearer_auth(bridge.clone()))
        .map(|bridge: HarnessBridge| {
            warp::reply::json(&serde_json::json!({
                "ok": true,
                "protocol_version": PROTOCOL_VERSION,
                "port": bridge.port(),
            }))
            .into_response()
        });

    let events = warp::path!("v1" / "harness" / "events")
        .and(warp::post())
        .and(with_bearer_auth(bridge.clone()))
        .and(warp::body::content_length_limit(MAX_BODY_BYTES))
        .and(warp::body::json::<HarnessEvent>())
        .and_then(|bridge: HarnessBridge, event: HarnessEvent| async move {
            let snapshot = bridge.publish_event(event);
            Ok::<_, warp::Rejection>(warp::reply::json(&snapshot).into_response())
        });

    let approvals = warp::path!("v1" / "harness" / "approvals")
        .and(warp::post())
        .and(with_bearer_auth(bridge.clone()))
        .and(warp::body::content_length_limit(MAX_BODY_BYTES))
        .and(warp::body::json::<HarnessApprovalRequest>())
        .and_then(handle_approval_request);

    let quota_get = warp::path!("v1" / "harness" / "quota")
        .and(warp::get())
        .and(with_bearer_auth(bridge.clone()))
        .map(|bridge: HarnessBridge| warp::reply::json(&bridge.quota_snapshot()).into_response());

    let quota_post = warp::path!("v1" / "harness" / "quota")
        .and(warp::post())
        .and(with_bearer_auth(bridge.clone()))
        .and(warp::body::content_length_limit(MAX_BODY_BYTES))
        .and(warp::body::json::<HarnessQuotaReport>())
        .and_then(handle_quota_report);

    let websocket = warp::path!("v1" / "harness" / "ws")
        .and(warp::ws())
        .and(with_query_auth(bridge))
        .map(|ws: warp::ws::Ws, bridge: HarnessBridge| {
            ws.on_upgrade(move |socket| handle_websocket(socket, bridge))
                .into_response()
        });

    health
        .or(events)
        .unify()
        .or(approvals)
        .unify()
        .or(quota_get)
        .unify()
        .or(quota_post)
        .unify()
        .or(websocket)
        .unify()
        .recover(handle_rejection)
        .unify()
}

async fn handle_quota_report(
    bridge: HarnessBridge,
    report: HarnessQuotaReport,
) -> Result<warp::reply::Response, warp::Rejection> {
    match bridge.report_quota(report) {
        Ok(list) => Ok(warp::reply::json(&list).into_response()),
        Err(message) => Ok(warp::reply::with_status(
            warp::reply::json(&serde_json::json!({ "error": message })),
            warp::http::StatusCode::BAD_REQUEST,
        )
        .into_response()),
    }
}

async fn handle_approval_request(
    bridge: HarnessBridge,
    request: HarnessApprovalRequest,
) -> Result<warp::reply::Response, warp::Rejection> {
    let (pending, mut receiver) = bridge.inner.broker.register(request);
    let summary = if pending.summary.is_empty() {
        pending.tool_name.clone()
    } else {
        pending.summary.clone()
    };
    bridge.publish_event(HarnessEvent {
        harness: pending.harness,
        session_id: pending.session_id.clone(),
        model_name: None,
        state: HarnessState::WaitingApproval,
        summary,
        active_subagents: 0,
        timestamp: String::new(),
    });
    bridge.publish_approval_requested(&pending);

    let resolution = match tokio::time::timeout(
        Duration::from_secs(pending.timeout_secs),
        &mut receiver,
    )
    .await
    {
        Ok(Ok(resolution)) => resolution,
        Ok(Err(_)) => ApprovalResolution::timeout(pending.id.clone()),
        Err(_) => match bridge.resolve_approval(&pending.id, ApprovalDecision::Timeout, None) {
            Some(resolution) => resolution,
            None => receiver
                .try_recv()
                .unwrap_or_else(|_| ApprovalResolution::timeout(pending.id.clone())),
        },
    };
    let (state, summary) = match resolution.decision {
        ApprovalDecision::Allow => (HarnessState::RunningTool, pending.tool_name.clone()),
        ApprovalDecision::Deny => (
            HarnessState::Thinking,
            format!("Denied {}", pending.tool_name),
        ),
        ApprovalDecision::Timeout => (HarnessState::Idle, "Approval timed out".to_string()),
    };
    bridge.publish_event(HarnessEvent {
        harness: pending.harness,
        session_id: pending.session_id,
        model_name: None,
        state,
        summary,
        active_subagents: 0,
        timestamp: String::new(),
    });
    Ok(warp::reply::json(&resolution).into_response())
}

async fn handle_websocket(socket: warp::ws::WebSocket, bridge: HarnessBridge) {
    let mut pushed = bridge.inner.broadcast.subscribe();
    let (mut sender, mut receiver) = socket.split();
    let hello = match serde_json::to_string(&serde_json::json!({
        "type": "state",
        "payload": bridge.snapshot(),
    })) {
        Ok(message) => message,
        Err(_) => return,
    };
    if sender
        .send(warp::ws::Message::text(hello))
        .await
        .is_err()
    {
        return;
    }
    loop {
        tokio::select! {
            message = pushed.recv() => {
                match message {
                    Ok(text) => {
                        if sender.send(warp::ws::Message::text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(message)) if message.is_close() => break,
                    Some(Ok(_)) => {}
                    _ => break,
                }
            }
        }
    }
}

async fn handle_rejection(
    rejection: warp::Rejection,
) -> Result<warp::reply::Response, warp::Rejection> {
    let (status, message) = if rejection.is_not_found() {
        (warp::http::StatusCode::NOT_FOUND, "not found")
    } else if rejection.find::<Unauthorized>().is_some() {
        (warp::http::StatusCode::UNAUTHORIZED, "unauthorized")
    } else if rejection.find::<warp::body::BodyDeserializeError>().is_some() {
        // Checked before the method: sibling routes on the same path always add a 405.
        (warp::http::StatusCode::BAD_REQUEST, "bad request")
    } else if rejection
        .find::<warp::reject::MethodNotAllowed>()
        .is_some()
    {
        (warp::http::StatusCode::METHOD_NOT_ALLOWED, "method not allowed")
    } else {
        (warp::http::StatusCode::BAD_REQUEST, "bad request")
    };
    Ok(warp::reply::with_status(
        warp::reply::json(&serde_json::json!({ "error": message })),
        status,
    )
    .into_response())
}

pub(crate) fn start(
    app_data_dir: &Path,
    scope: &TaskScope,
    sink: Arc<dyn HarnessEventSink>,
) -> Result<HarnessBridge, String> {
    let token = generate_token();
    let bridge = HarnessBridge::new(token.clone(), sink);
    let stop = scope.token().child_token();
    let stop_for_server = stop.clone();
    let filter = routes(bridge.clone());
    let (addr, listener) = warp::serve(filter)
        .try_bind_with_graceful_shutdown(([127, 0, 0, 1], 0), async move {
            stop_for_server.cancelled().await;
        })
        .map_err(|error| format!("failed to bind harness bridge: {error}"))?;
    bridge.set_port(addr.port());

    let runtime_path = runtime_file_path(app_data_dir);
    let runtime_info = build_runtime_info(addr.port(), token);
    if let Err(error) = write_runtime_info(&runtime_path, &runtime_info) {
        stop.cancel();
        return Err(format!("failed to write harness runtime file: {error}"));
    }
    if let Err(error) = scope.spawn_durable("http-listener", listener) {
        remove_runtime_info(&runtime_path);
        stop.cancel();
        return Err(error.to_string());
    }

    let cleanup_stop = stop.clone();
    let cleanup_path = runtime_path;
    let cleanup_bridge = bridge.clone();
    if let Err(error) = scope.spawn_durable("runtime-file-cleanup", async move {
        cleanup_stop.cancelled().await;
        cleanup_bridge.cancel_pending();
        remove_runtime_info(&cleanup_path);
    }) {
        tracing::warn!(target: "harness", %error, "failed to register runtime file cleanup");
    }

    let ticker_stop = stop.clone();
    let ticker_bridge = bridge.clone();
    if let Err(error) = scope.spawn_durable("idle-timeout", async move {
        loop {
            tokio::select! {
                biased;
                _ = ticker_stop.cancelled() => return,
                _ = tokio::time::sleep(IDLE_TICK) => ticker_bridge.tick(),
            }
        }
    }) {
        tracing::warn!(target: "harness", %error, "failed to register idle timeout task");
    }

    tracing::info!(target: "harness", port = addr.port(), "harness bridge listening on loopback");
    Ok(bridge)
}
