//! PawChan hook CLI: bridges host harness hooks to the local PawChan bridge.
//! Every hook invocation is fail-open and exits with code 0.
#[allow(dead_code)]
#[path = "../harness/protocol.rs"]
mod protocol;
#[path = "../harness/claude_code.rs"]
mod claude_code;

use protocol::{
    ApprovalDecision, ApprovalResolution, ClaudeHookAction, HarnessApprovalRequest, HarnessEvent,
    HarnessKind, HarnessRuntimeInfo, HarnessState, DEFAULT_APPROVAL_TIMEOUT_SECS,
    MAX_APPROVAL_TIMEOUT_SECS,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CONNECT_BUDGET: Duration = Duration::from_millis(80);
const EVENT_BUDGET: Duration = Duration::from_millis(150);
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

fn main() {
    let code = std::panic::catch_unwind(run).unwrap_or(0);
    std::process::exit(code);
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(mode) = args.first().map(String::as_str) else {
        return 0;
    };
    let flags = parse_flags(&args[1..]);
    // PawChan sets this for agents it starts as its own conversation brain, so
    // the companion does not react to itself.
    if matches!(mode, "claude" | "hook" | "event" | "approval")
        && env::var_os("PAWCHAN_HOOK_DISABLED").is_some_and(|value| !value.is_empty())
    {
        return 0;
    }
    match mode {
        "claude" | "hook" => {
            run_hook_mode(mode, &flags);
            0
        }
        "event" => {
            run_event_mode(&flags);
            0
        }
        "approval" => {
            run_approval_mode(&flags);
            0
        }
        "install-claude" => run_install_claude(&flags),
        "uninstall-claude" => run_uninstall_claude(&flags),
        "--version" | "-V" => {
            println!("pawchan-hook {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "--help" | "-h" => {
            print_help();
            0
        }
        _ => 0,
    }
}

fn print_help() {
    println!(
        "pawchan-hook {}\n\
         Usage:\n\
         \x20 pawchan-hook claude [--timeout SECS]\n\
         \x20 pawchan-hook hook --harness KIND [--timeout SECS] [--approve-tools LIST]\n\
         \x20 pawchan-hook event --harness KIND --state STATE [--summary TEXT] [--session ID] [--model NAME] [--subagents N]\n\
         \x20 pawchan-hook approval --harness KIND --tool NAME --summary TEXT [--detail TEXT] [--session ID] [--timeout SECS]\n\
         \x20 pawchan-hook install-claude [--settings PATH] [--backup-dir DIR]\n\
         \x20 pawchan-hook uninstall-claude [--settings PATH] [--backup-dir DIR]",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_flags(args: &[String]) -> HashMap<String, String> {
    let mut flags = HashMap::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if let Some(stripped) = arg.strip_prefix("--") {
            if let Some((key, value)) = stripped.split_once('=') {
                flags.insert(key.to_ascii_lowercase(), value.to_string());
            } else if let Some(next) = args.get(index + 1).filter(|next| !next.starts_with("--")) {
                flags.insert(stripped.to_ascii_lowercase(), next.clone());
                index += 1;
            } else {
                flags.insert(stripped.to_ascii_lowercase(), String::new());
            }
        }
        index += 1;
    }
    flags
}

fn read_stdin_if_available() -> Option<String> {
    if io::stdin().is_terminal() {
        return None;
    }
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw).ok()?;
    if raw.trim().is_empty() {
        None
    } else {
        Some(raw)
    }
}

fn run_hook_mode(mode: &str, flags: &HashMap<String, String>) {
    let harness = if mode == "claude" {
        HarnessKind::ClaudeCode
    } else {
        match flags.get("harness").and_then(|value| HarnessKind::parse(value)) {
            Some(harness) => harness,
            None => return,
        }
    };
    let Some(raw) = read_stdin_if_available() else {
        return;
    };
    let Ok(payload) = serde_json::from_str::<Value>(&raw) else {
        return;
    };
    let approve_tools = protocol::parse_approve_tools(
        flags
            .get("approve-tools")
            .map(String::as_str)
            .unwrap_or_default(),
    );
    match protocol::map_generic_hook(harness, &payload) {
        ClaudeHookAction::Event(event) => {
            // Antigravity optional blocking approval guard: only a `PreToolUse`
            // for a listed tool goes through `/v1/harness/approvals`; every
            // other event stays a fast, non-blocking status report with no stdout.
            if harness == HarnessKind::Antigravity {
                if let Some(mut request) =
                    protocol::antigravity_approval_request(&payload, &approve_tools)
                {
                    apply_timeout(&mut request, flags);
                    if let Some(response) = post_approval(&request) {
                        print_antigravity_decision(&response);
                    }
                    return;
                }
            }
            post_event(&event);
        }
        ClaudeHookAction::Approval(mut request) => {
            apply_timeout(&mut request, flags);
            if harness == HarnessKind::Antigravity {
                if let Some(response) = post_approval(&request) {
                    print_antigravity_decision(&response);
                }
                return;
            }
            if let Some(response) = post_approval(&request) {
                if harness == HarnessKind::ClaudeCode {
                    let output = match response.decision {
                        ApprovalDecision::Allow => Some(json!({
                            "hookSpecificOutput": {
                                "hookEventName": "PermissionRequest",
                                "decision": { "behavior": "allow" }
                            }
                        })),
                        ApprovalDecision::Deny => Some(json!({
                            "hookSpecificOutput": {
                                "hookEventName": "PermissionRequest",
                                "decision": {
                                    "behavior": "deny",
                                    "message": response.reason.clone().unwrap_or_else(|| "Denied in PawChan".to_string())
                                }
                            }
                        })),
                        ApprovalDecision::Timeout => None,
                    };
                    if let Some(output) = output {
                        let _ = writeln!(io::stdout(), "{output}");
                    }
                } else if let Ok(text) = serde_json::to_string(&response) {
                    let _ = writeln!(io::stdout(), "{text}");
                }
            }
        }
        ClaudeHookAction::Ignore => {}
    }
}

fn apply_timeout(request: &mut HarnessApprovalRequest, flags: &HashMap<String, String>) {
    if let Some(timeout) = flags.get("timeout").and_then(|value| value.parse::<u64>().ok()) {
        request.timeout_secs = Some(timeout);
    }
}

/// Antigravity expects strict protojson on stdout for blocking `PreToolUse`
/// decisions: `{"decision":"allow"}` or `{"decision":"deny","reason":"..."}`.
/// Timeouts stay silent so Antigravity falls back to its fail-open default.
fn print_antigravity_decision(response: &ApprovalResolution) {
    let output = match response.decision {
        ApprovalDecision::Allow => Some(json!({ "decision": "allow" })),
        ApprovalDecision::Deny => {
            let reason = response
                .reason
                .clone()
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| "Denied in PawChan".to_string());
            Some(json!({ "decision": "deny", "reason": reason }))
        }
        ApprovalDecision::Timeout => None,
    };
    if let Some(output) = output {
        let _ = writeln!(io::stdout(), "{output}");
    }
}

fn run_event_mode(flags: &HashMap<String, String>) {
    let parsed: Option<HarnessEvent> = read_stdin_if_available()
        .and_then(|raw| serde_json::from_str::<HarnessEvent>(&raw).ok());
    let harness = flags
        .get("harness")
        .and_then(|value| HarnessKind::parse(value))
        .or_else(|| parsed.as_ref().map(|event| event.harness));
    let state = flags
        .get("state")
        .and_then(|value| HarnessState::parse(value))
        .or_else(|| parsed.as_ref().map(|event| event.state));
    let (Some(harness), Some(state)) = (harness, state) else {
        return;
    };
    let mut event = parsed.unwrap_or(HarnessEvent {
        harness,
        session_id: String::new(),
        model_name: None,
        state,
        summary: String::new(),
        active_subagents: 0,
        timestamp: String::new(),
    });
    event.harness = harness;
    event.state = state;
    if let Some(value) = flags.get("summary") {
        event.summary = value.clone();
    }
    if let Some(value) = flags.get("session") {
        event.session_id = value.clone();
    }
    if let Some(value) = flags.get("model") {
        event.model_name = Some(value.clone());
    }
    if let Some(value) = flags.get("subagents").and_then(|value| value.parse::<u32>().ok()) {
        event.active_subagents = value;
    }
    post_event(&event);
}

fn run_approval_mode(flags: &HashMap<String, String>) {
    let Some(harness) = flags
        .get("harness")
        .and_then(|value| HarnessKind::parse(value))
    else {
        return;
    };
    let request = HarnessApprovalRequest {
        harness,
        session_id: flags.get("session").cloned().unwrap_or_default(),
        tool_name: flags
            .get("tool")
            .cloned()
            .unwrap_or_else(|| "Tool".to_string()),
        summary: flags.get("summary").cloned().unwrap_or_default(),
        detail: flags.get("detail").cloned().unwrap_or_default(),
        timeout_secs: flags
            .get("timeout")
            .and_then(|value| value.parse::<u64>().ok()),
    };
    if let Some(response) = post_approval(&request) {
        if let Ok(text) = serde_json::to_string(&response) {
            let _ = writeln!(io::stdout(), "{text}");
        }
    }
}

fn runtime_file() -> Option<PathBuf> {
    if let Some(path) = env::var_os("PAWCHAN_RUNTIME_FILE") {
        return Some(PathBuf::from(path));
    }
    data_root().map(|root| {
        root.join("io.github.lucy77m.pawchan")
            .join(protocol::RUNTIME_DIR_NAME)
            .join(protocol::RUNTIME_FILE_NAME)
    })
}

fn data_root() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
    }
}

fn load_runtime() -> Option<HarnessRuntimeInfo> {
    let path = runtime_file()?;
    let raw = fs::read_to_string(path).ok()?;
    let info: HarnessRuntimeInfo = serde_json::from_str(&raw).ok()?;
    if info.port == 0 || info.token.is_empty() {
        return None;
    }
    Some(info)
}

struct HttpResponse {
    status: u16,
    body: String,
}

fn parse_http_response(raw: &[u8]) -> Option<HttpResponse> {
    let text = std::str::from_utf8(raw).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split_whitespace().nth(1)?.parse::<u16>().ok()?;
    let mut content_length: Option<usize> = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let body = if let Some(length) = content_length {
        if body.len() < length {
            return None;
        }
        body[..length].to_string()
    } else {
        body.to_string()
    };
    Some(HttpResponse { status, body })
}

fn post_json(
    port: u16,
    token: &str,
    path: &str,
    body: &str,
    total_budget: Duration,
    connect_budget: Duration,
) -> Option<HttpResponse> {
    let started = Instant::now();
    let deadline = started.checked_add(total_budget)?;
    let connect_timeout = connect_budget.min(deadline.saturating_duration_since(Instant::now()));
    if connect_timeout.is_zero() {
        return None;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, connect_timeout).ok()?;
    let write_budget = deadline.saturating_duration_since(Instant::now());
    if write_budget.is_zero() {
        return None;
    }
    let _ = stream.set_write_timeout(Some(write_budget));
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let _ = stream.flush();

    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let _ = stream.set_read_timeout(Some(remaining));
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                raw.extend_from_slice(&chunk[..read]);
                if raw.len() >= MAX_RESPONSE_BYTES {
                    break;
                }
                if let Some(response) = parse_http_response(&raw) {
                    return Some(response);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    parse_http_response(&raw)
}

fn post_event(event: &HarnessEvent) {
    let Some(runtime) = load_runtime() else {
        return;
    };
    let Ok(body) = serde_json::to_string(event) else {
        return;
    };
    let _ = post_json(
        runtime.port,
        &runtime.token,
        "/v1/harness/events",
        &body,
        EVENT_BUDGET,
        CONNECT_BUDGET,
    );
}

fn post_approval(request: &HarnessApprovalRequest) -> Option<ApprovalResolution> {
    let runtime = load_runtime()?;
    let body = serde_json::to_string(request).ok()?;
    let timeout_secs = request
        .timeout_secs
        .unwrap_or(DEFAULT_APPROVAL_TIMEOUT_SECS)
        .clamp(1, MAX_APPROVAL_TIMEOUT_SECS);
    let total_budget = Duration::from_secs(timeout_secs).saturating_add(Duration::from_secs(10));
    let response = post_json(
        runtime.port,
        &runtime.token,
        "/v1/harness/approvals",
        &body,
        total_budget,
        CONNECT_BUDGET,
    )?;
    if response.status != 200 {
        return None;
    }
    serde_json::from_str::<ApprovalResolution>(&response.body).ok()
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
}

fn default_claude_settings() -> Option<PathBuf> {
    if let Some(path) = env::var_os("PAWCHAN_CLAUDE_SETTINGS") {
        return Some(PathBuf::from(path));
    }
    home_dir().map(|home| home.join(".claude").join("settings.json"))
}

fn default_backup_dir() -> Option<PathBuf> {
    if let Some(path) = env::var_os("PAWCHAN_BACKUP_DIR") {
        return Some(PathBuf::from(path));
    }
    data_root().map(|root| root.join("io.github.lucy77m.pawchan").join("backups"))
}

fn hook_command() -> Option<String> {
    let exe = env::current_exe().ok()?;
    let path = exe.to_string_lossy().replace('\\', "/");
    Some(format!("\"{path}\" claude"))
}

fn timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn run_install_claude(flags: &HashMap<String, String>) -> i32 {
    let settings = flags
        .get("settings")
        .map(PathBuf::from)
        .or_else(default_claude_settings);
    let backup_dir = flags
        .get("backup-dir")
        .map(PathBuf::from)
        .or_else(default_backup_dir);
    let (Some(settings), Some(backup_dir), Some(command)) =
        (settings, backup_dir, hook_command())
    else {
        eprintln!("pawchan-hook: could not resolve Claude settings, backup directory, or executable path");
        return 1;
    };
    match claude_code::install_claude_hooks(&settings, &backup_dir, &command, timestamp_secs()) {
        Ok(backup) => {
            let suffix = backup
                .map(|path| format!("; backup: {}", path.display()))
                .unwrap_or_default();
            println!(
                "Claude Code hooks installed into {}{}",
                settings.display(),
                suffix
            );
            0
        }
        Err(error) => {
            eprintln!("pawchan-hook: {error}");
            1
        }
    }
}

fn run_uninstall_claude(flags: &HashMap<String, String>) -> i32 {
    let settings = flags
        .get("settings")
        .map(PathBuf::from)
        .or_else(default_claude_settings);
    let backup_dir = flags
        .get("backup-dir")
        .map(PathBuf::from)
        .or_else(default_backup_dir);
    let (Some(settings), Some(backup_dir)) = (settings, backup_dir) else {
        eprintln!("pawchan-hook: could not resolve Claude settings or backup directory");
        return 1;
    };
    match claude_code::uninstall_claude_hooks(&settings, &backup_dir, timestamp_secs()) {
        Ok(backup) => {
            let suffix = backup
                .map(|path| format!("; backup: {}", path.display()))
                .unwrap_or_default();
            println!(
                "Claude Code hooks removed from {}{}",
                settings.display(),
                suffix
            );
            0
        }
        Err(error) => {
            eprintln!("pawchan-hook: {error}");
            1
        }
    }
}
