use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
static HOOK_LOCK: Mutex<()> = Mutex::new(());

struct CapturedRequest {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl CapturedRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

fn hook_exe() -> &'static str {
    env!("CARGO_BIN_EXE_pawchan-hook")
}

fn write_runtime(directory: &Path, port: u16, token: &str) -> PathBuf {
    let path = directory.join("runtime.json");
    let info = json!({
        "protocol_version": 1,
        "port": port,
        "token": token,
        "pid": std::process::id()
    });
    std::fs::write(&path, info.to_string()).unwrap();
    path
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn read_request(stream: &mut std::net::TcpStream) -> CapturedRequest {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).unwrap();
        assert!(read > 0, "connection closed before headers");
        raw.extend_from_slice(&chunk[..read]);
        if let Some(position) = find_subslice(&raw, b"\r\n\r\n") {
            break position + 4;
        }
    };
    let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap().to_string();
    let path = parts.next().unwrap().to_string();
    let mut headers = Vec::new();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_string();
            let value = value.trim().to_string();
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.parse().unwrap();
            }
            headers.push((name, value));
        }
    }
    while raw.len() < header_end + content_length {
        let read = stream.read(&mut chunk).unwrap();
        assert!(read > 0, "connection closed before body");
        raw.extend_from_slice(&chunk[..read]);
    }
    let body = String::from_utf8_lossy(&raw[header_end..header_end + content_length]).to_string();
    CapturedRequest {
        method,
        path,
        headers,
        body,
    }
}

fn start_fake_server(response_body: Value) -> (u16, Receiver<CapturedRequest>, JoinHandle<()>) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sender, receiver) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        sender.send(request).ok();
        let body = response_body.to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).ok();
        stream.flush().ok();
    });
    (port, receiver, handle)
}

fn run_hook(
    args: &[&str],
    stdin: Option<&str>,
    runtime_file: &Path,
) -> (Output, Duration) {
    let _guard = HOOK_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut command = Command::new(hook_exe());
    command
        .args(args)
        .env("PAWCHAN_RUNTIME_FILE", runtime_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    let started = Instant::now();
    let mut child = command.spawn().unwrap();
    if let Some(input) = stdin {
        let mut handle = child.stdin.take().unwrap();
        handle.write_all(input.as_bytes()).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    (output, started.elapsed())
}

#[test]
fn missing_runtime_file_fails_open_quickly() {
    let directory = tempfile::tempdir().unwrap();
    let runtime_file = directory.path().join("missing-runtime.json");
    let (output, elapsed) = run_hook(
        &["event", "--harness", "claude-code", "--state", "thinking"],
        None,
        &runtime_file,
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(elapsed < Duration::from_millis(200), "elapsed={elapsed:?}");
}

#[test]
fn refused_connection_fails_open_quickly() {
    let directory = tempfile::tempdir().unwrap();
    let port = {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    };
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let (output, elapsed) = run_hook(
        &["event", "--harness", "codex", "--state", "coding"],
        None,
        &runtime_file,
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(elapsed < Duration::from_millis(200), "elapsed={elapsed:?}");
}

#[test]
fn event_mode_posts_pet_protocol_payload() {
    let directory = tempfile::tempdir().unwrap();
    let (port, receiver, server) = start_fake_server(json!({"ok": true}));
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let (output, elapsed) = run_hook(
        &[
            "event",
            "--harness",
            "codex",
            "--state",
            "coding",
            "--summary",
            "Editing main.rs",
            "--session",
            "sess-7",
            "--model",
            "gpt-5",
            "--subagents",
            "2",
        ],
        None,
        &runtime_file,
    );
    assert!(output.status.success());
    let request = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    server.join().unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/v1/harness/events");
    assert_eq!(request.header("authorization"), Some(format!("Bearer {TOKEN}").as_str()));
    let body: Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["harness"], "codex");
    assert_eq!(body["state"], "coding");
    assert_eq!(body["summary"], "Editing main.rs");
    assert_eq!(body["session_id"], "sess-7");
    assert_eq!(body["model_name"], "gpt-5");
    assert_eq!(body["active_subagents"], 2);
    assert!(elapsed < Duration::from_millis(500));
}

#[test]
fn claude_mode_maps_real_hook_payloads_to_events() {
    let directory = tempfile::tempdir().unwrap();
    let (port, receiver, server) = start_fake_server(json!({"state": "thinking"}));
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let payload = json!({
        "session_id": "0646e48a-d291-4429-accc-68adaf1a7cab",
        "cwd": "C:\\workspace",
        "permission_mode": "default",
        "hook_event_name": "UserPromptSubmit",
        "prompt": "Refactor the harness bridge"
    });
    let (output, _) = run_hook(
        &["claude"],
        Some(&payload.to_string()),
        &runtime_file,
    );
    assert!(output.status.success());
    let request = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    server.join().unwrap();
    assert_eq!(request.path, "/v1/harness/events");
    let body: Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(body["harness"], "claude-code");
    assert_eq!(body["state"], "thinking");
    assert_eq!(body["session_id"], "0646e48a-d291-4429-accc-68adaf1a7cab");
    assert!(body["summary"].as_str().unwrap().contains("harness bridge"));
}

#[test]
fn claude_permission_request_prints_allow_and_deny_decisions() {
    let directory = tempfile::tempdir().unwrap();
    let permission_payload = json!({
        "session_id": "sess-approval",
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": "cargo test"}
    });

    let (port, receiver, server) = start_fake_server(json!({
        "id": "approval-1",
        "decision": "allow",
        "reason": null
    }));
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let (output, _) = run_hook(
        &["claude"],
        Some(&permission_payload.to_string()),
        &runtime_file,
    );
    assert!(output.status.success());
    let request = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    server.join().unwrap();
    assert_eq!(request.path, "/v1/harness/approvals");
    let sent: Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(sent["harness"], "claude-code");
    assert_eq!(sent["tool_name"], "Bash");
    assert_eq!(sent["summary"], "Bash: cargo test");
    let decision: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        decision["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );

    let (port, receiver, server) = start_fake_server(json!({
        "id": "approval-2",
        "decision": "deny",
        "reason": "too risky"
    }));
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let (output, _) = run_hook(
        &["claude"],
        Some(&permission_payload.to_string()),
        &runtime_file,
    );
    assert!(output.status.success());
    let _request = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    server.join().unwrap();
    let decision: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        decision["hookSpecificOutput"]["decision"]["behavior"],
        "deny"
    );
    assert_eq!(
        decision["hookSpecificOutput"]["decision"]["message"],
        "too risky"
    );
}

#[test]
fn claude_permission_request_timeout_stays_silent() {
    let directory = tempfile::tempdir().unwrap();
    let (port, receiver, server) = start_fake_server(json!({
        "id": "approval-3",
        "decision": "timeout"
    }));
    let runtime_file = write_runtime(directory.path(), port, TOKEN);
    let payload = json!({
        "session_id": "sess-timeout",
        "hook_event_name": "PermissionRequest",
        "tool_name": "Edit",
        "tool_input": {"file_path": "src/main.rs"}
    });
    let (output, _) = run_hook(&["claude"], Some(&payload.to_string()), &runtime_file);
    assert!(output.status.success());
    let _request = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    server.join().unwrap();
    assert!(output.stdout.is_empty());
}

#[test]
fn install_and_uninstall_claude_settings_with_backup() {
    let directory = tempfile::tempdir().unwrap();
    let settings = directory.path().join("claude").join("settings.json");
    let backup_dir = directory.path().join("backups");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, r#"{"theme":"dark"}"#).unwrap();
    let runtime_file = directory.path().join("unused-runtime.json");

    let (output, _) = run_hook(
        &[
            "install-claude",
            "--settings",
            settings.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
        ],
        None,
        &runtime_file,
    );
    assert!(output.status.success(), "stderr={}", String::from_utf8_lossy(&output.stderr));
    let installed: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(installed["theme"], "dark");
    let command = installed["hooks"]["PermissionRequest"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.contains("pawchan-hook"));
    assert!(command.contains(" claude"));
    assert!(std::fs::read_dir(&backup_dir).unwrap().next().is_some());

    let (output, _) = run_hook(
        &[
            "uninstall-claude",
            "--settings",
            settings.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
        ],
        None,
        &runtime_file,
    );
    assert!(output.status.success());
    let cleaned: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(cleaned, json!({"theme": "dark"}));
}
