// pattern: Imperative Shell
//! One running ACP agent: process ownership and JSON-RPC over stdio.
use crate::acp::agents::{self, AcpAgentKind, AcpLaunch};
use crate::acp::protocol::{
    declined_permission, initialize_params, notification, parse_initialize, parse_update, request,
    AgentCapabilities, RpcError, SessionEvent,
};
use crate::lifecycle::TaskScope;
use process_wrap::tokio::{CommandWrap, KillOnDrop};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio_util::sync::CancellationToken;

/// The first start can be slow: the adapter launches the real agent.
const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(60);
const RPC_TIMEOUT: Duration = Duration::from_secs(60);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
const VERSION_TIMEOUT: Duration = Duration::from_secs(10);
const STDIN_CLOSE_GRACE: Duration = Duration::from_millis(500);

pub(super) type SessionSender = mpsc::UnboundedSender<SessionEvent>;

enum Waiter {
    Call(oneshot::Sender<Result<Value, RpcError>>),
    /// A prompt answers through its session so it stays behind its updates.
    Prompt(SessionSender),
}

#[derive(Default)]
struct Routes {
    closed: Option<String>,
    waiting: HashMap<u64, Waiter>,
    sessions: HashMap<String, SessionSender>,
}

pub(super) struct AcpClient {
    pub(super) agent: AcpAgentKind,
    pub(super) capabilities: AgentCapabilities,
    pub(super) cwd: String,
    connection: Arc<Connection>,
}

struct Connection {
    stdin: Mutex<Option<ChildStdin>>,
    next_id: AtomicU64,
    routes: StdMutex<Routes>,
    stop: CancellationToken,
    closed: CancellationToken,
}

/// Stops an agent whose startup was abandoned half way.
struct StartGuard(Option<Arc<Connection>>);

impl Drop for StartGuard {
    fn drop(&mut self) {
        if let Some(connection) = &self.0 {
            connection.stop.cancel();
        }
    }
}

impl AcpClient {
    pub(super) async fn start(
        launch: &AcpLaunch,
        service: &TaskScope,
    ) -> Result<Arc<Self>, String> {
        let name = launch.agent.display_name();
        let lookup = launch.command.clone();
        let mut search = service
            .spawn_blocking("agent lookup", move || agents::find_executable(&lookup))
            .map_err(|error| error.to_string())?;
        let executable = search
            .join()
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| missing_message(launch))?;
        let version = if launch.agent == AcpAgentKind::OpenCode {
            agent_version(&executable).await
        } else {
            None
        };

        let mut command = Command::new(&executable);
        command
            .args(&launch.args)
            .env("PATH", agents::search_path())
            // Claude Code refuses to start inside another Claude Code session.
            .env_remove("CLAUDECODE")
            .env_remove("CLAUDE_CODE_ENTRYPOINT")
            .envs(agents::child_environment(
                launch.agent,
                version.as_deref(),
                |key| std::env::var(key).ok(),
            ));

        let (ready, started) = oneshot::channel();
        let shutdown = service.token();
        service
            .spawn_durable("agent process", own_process(command, shutdown, ready))
            .map_err(|error| error.to_string())?;
        let (connection, cwd) = started
            .await
            .map_err(|_| format!("{name} stopped while starting"))?
            .map_err(|error| format!("could not start {name}: {error}"))?;
        let mut guard = StartGuard(Some(connection.clone()));

        let result = connection
            .call("initialize", initialize_params(), INITIALIZE_TIMEOUT)
            .await
            .map_err(|error| describe_error(launch.agent, &error))?;
        let capabilities = parse_initialize(&result).map_err(|error| format!("{name}: {error}"))?;
        guard.0 = None;
        Ok(Arc::new(Self {
            agent: launch.agent,
            capabilities,
            cwd,
            connection,
        }))
    }

    pub(super) fn is_closed(&self) -> bool {
        self.connection.stop.is_cancelled() || self.connection.routes().closed.is_some()
    }

    pub(super) async fn call(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        self.connection.call(method, params, RPC_TIMEOUT).await
    }

    /// Send a prompt. Its updates and its result arrive on `events`.
    pub(super) async fn prompt(
        &self,
        session_id: &str,
        params: Value,
        events: SessionSender,
    ) -> Result<(), RpcError> {
        let id = self.connection.next_id.fetch_add(1, Ordering::Relaxed);
        {
            let mut routes = self.connection.routes();
            if let Some(reason) = &routes.closed {
                return Err(RpcError::local(reason.clone()));
            }
            routes.sessions.insert(session_id.into(), events.clone());
            routes.waiting.insert(id, Waiter::Prompt(events));
        }
        let sent = self
            .connection
            .write(&request(id, "session/prompt", params))
            .await;
        if sent.is_err() {
            let mut routes = self.connection.routes();
            routes.waiting.remove(&id);
            routes.sessions.remove(session_id);
        }
        sent
    }

    /// `session/cancel` is a notification: the prompt itself still answers.
    pub(super) async fn cancel(&self, session_id: &str) {
        let message = notification("session/cancel", json!({ "sessionId": session_id }));
        let _ = self.connection.write(&message).await;
    }

    /// Forget a session and release it in the agent when it supports that.
    pub(super) async fn finish_session(&self, session_id: &str, timeout: Duration) {
        self.connection.routes().sessions.remove(session_id);
        if self.capabilities.close_session && !self.is_closed() {
            let _ = self
                .connection
                .call("session/close", json!({ "sessionId": session_id }), timeout)
                .await;
        }
    }

    pub(super) fn terminate(&self) {
        self.connection.stop.cancel();
    }

    pub(super) async fn shutdown(&self) {
        self.terminate();
        self.connection.closed.cancelled().await;
    }
}

pub(super) fn describe_error(agent: AcpAgentKind, error: &RpcError) -> String {
    let name = agent.display_name();
    if error.is_auth_required() {
        format!("{name} is not signed in. {}", agent.sign_in_hint())
    } else {
        format!("{name}: {}", error.message)
    }
}

fn missing_message(launch: &AcpLaunch) -> String {
    let install = launch.agent.install_command();
    if install.is_empty() {
        format!("the command '{}' was not found", launch.command)
    } else {
        format!(
            "'{}' was not found. Install it with `{install}`, then try again.",
            launch.command
        )
    }
}

async fn agent_version(executable: &std::path::Path) -> Option<String> {
    let mut command = Command::new(executable);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let output = tokio::time::timeout(VERSION_TIMEOUT, command.output())
        .await
        .ok()?
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

type Started = Result<(Arc<Connection>, String), String>;

/// Owns the child from spawn to reap, whatever happens to the requests.
async fn own_process(
    mut command: Command,
    shutdown: CancellationToken,
    ready: oneshot::Sender<Started>,
) {
    // An empty private folder: agents read project files from their cwd.
    let directory = match tempfile::Builder::new().prefix("pawchan-acp-").tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            let _ = ready.send(Err(format!("no private working folder: {error}")));
            return;
        }
    };
    command
        .current_dir(directory.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut command = CommandWrap::from(command);
    command.wrap(KillOnDrop);
    #[cfg(windows)]
    {
        let mut flags = process_wrap::tokio::CreationFlags(Default::default());
        flags.0 .0 = 0x08000000; // CREATE_NO_WINDOW
        command.wrap(flags).wrap(process_wrap::tokio::JobObject);
    }
    #[cfg(unix)]
    command.wrap(process_wrap::tokio::ProcessGroup::leader());

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = ready.send(Err(error.to_string()));
            return;
        }
    };
    let (Some(stdin), Some(stdout)) = (child.stdin().take(), child.stdout().take()) else {
        let _ = Box::into_pin(child.kill()).await;
        let _ = ready.send(Err("the agent exposes no stdin or stdout".into()));
        return;
    };
    let stderr = child.stderr().take();
    let connection = Arc::new(Connection {
        stdin: Mutex::new(Some(stdin)),
        next_id: AtomicU64::new(1),
        routes: StdMutex::default(),
        stop: CancellationToken::new(),
        closed: CancellationToken::new(),
    });
    let cwd = directory.path().to_string_lossy().into_owned();
    if ready.send(Ok((connection.clone(), cwd))).is_err() {
        connection.stop.cancel();
    }

    let reason = tokio::select! {
        biased;
        _ = shutdown.cancelled() => "the agent stopped with the application",
        _ = connection.stop.cancelled() => "the agent was stopped",
        reason = connection.read(stdout) => reason,
        _ = child.wait() => "the agent exited",
        _ = async {
            if let Some(mut stderr) = stderr {
                // Agents may log credentials: drain without keeping anything.
                let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            }
            std::future::pending::<()>().await;
        } => unreachable!("stderr drains until the process owner exits"),
    };
    connection.close(reason);
    // Closing stdin is how a client says goodbye; then make sure it is gone.
    if let Ok(mut stdin) = connection.stdin.try_lock() {
        stdin.take();
    }
    if tokio::time::timeout(STDIN_CLOSE_GRACE, child.wait())
        .await
        .is_err()
    {
        if let Err(error) = Box::into_pin(child.kill()).await {
            tracing::warn!(target: "acp", "failed to stop the agent: {error}");
        }
    }
    drop(child);
    drop(directory);
    connection.closed.cancel();
}

impl Connection {
    fn routes(&self) -> MutexGuard<'_, Routes> {
        self.routes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn call(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        {
            let mut routes = self.routes();
            if let Some(reason) = &routes.closed {
                return Err(RpcError::local(reason.clone()));
            }
            routes.waiting.insert(id, Waiter::Call(sender));
        }
        let result = match self.write(&request(id, method, params)).await {
            Ok(()) => tokio::time::timeout(timeout, receiver)
                .await
                .map(|answer| {
                    answer.unwrap_or_else(|_| Err(RpcError::local("the agent stopped answering")))
                })
                .unwrap_or_else(|_| {
                    Err(RpcError::local(format!(
                        "no answer to {method} within {} seconds",
                        timeout.as_secs()
                    )))
                }),
            Err(error) => Err(error),
        };
        self.routes().waiting.remove(&id);
        result
    }

    async fn write(&self, message: &Value) -> Result<(), RpcError> {
        let mut line =
            serde_json::to_vec(message).map_err(|error| RpcError::local(error.to_string()))?;
        line.push(b'\n');
        let mut stdin = self.stdin.lock().await;
        let stdin = stdin
            .as_mut()
            .ok_or_else(|| RpcError::local("the agent has stopped"))?;
        let written = async {
            stdin.write_all(&line).await?;
            stdin.flush().await
        };
        match tokio::time::timeout(WRITE_TIMEOUT, written).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(RpcError::local(format!(
                "could not write to the agent: {error}"
            ))),
            Err(_) => {
                // Half a message is on the wire, so this agent is unusable.
                self.stop.cancel();
                Err(RpcError::local("the agent stopped reading its input"))
            }
        }
    }

    async fn read(&self, stdout: ChildStdout) -> &'static str {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            let line = match lines.next_line().await {
                Ok(Some(line)) => line,
                Ok(None) => return "the agent closed its output",
                Err(_) => return "the agent's output could not be read",
            };
            // Some shims print a banner before the protocol starts.
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            self.dispatch(message).await;
        }
    }

    async fn dispatch(&self, mut message: Value) {
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_string);
        let id = message.get("id").filter(|id| !id.is_null()).cloned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match (method, id) {
            (Some(method), Some(id)) => {
                let answer = if method == "session/request_permission" {
                    json!({ "jsonrpc": "2.0", "id": id, "result": declined_permission(&params) })
                } else {
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32601, "message": "PawChan does not offer this method" }
                    })
                };
                let _ = self.write(&answer).await;
            }
            (Some(method), None) if method == "session/update" => {
                let session = params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .and_then(|id| self.routes().sessions.get(id).cloned());
                let event = params.get("update").and_then(parse_update);
                if let (Some(session), Some(event)) = (session, event) {
                    let _ = session.send(event);
                }
            }
            (None, Some(id)) => {
                let waiter = id.as_u64().and_then(|id| self.routes().waiting.remove(&id));
                let result = match message.get("error") {
                    Some(error) => Err(RpcError::from_value(error)),
                    None => Ok(message
                        .get_mut("result")
                        .map(Value::take)
                        .unwrap_or(Value::Null)),
                };
                match waiter {
                    Some(Waiter::Call(sender)) => {
                        let _ = sender.send(result);
                    }
                    Some(Waiter::Prompt(sender)) => {
                        let _ = sender.send(SessionEvent::Finished(result));
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn close(&self, reason: &str) {
        let waiting = {
            let mut routes = self.routes();
            if routes.closed.is_some() {
                return;
            }
            routes.closed = Some(reason.to_string());
            routes.sessions.clear();
            std::mem::take(&mut routes.waiting)
        };
        for waiter in waiting.into_values() {
            let error = Err(RpcError::local(reason));
            match waiter {
                Waiter::Call(sender) => {
                    let _ = sender.send(error);
                }
                Waiter::Prompt(sender) => {
                    let _ = sender.send(SessionEvent::Finished(error));
                }
            }
        }
    }
}
