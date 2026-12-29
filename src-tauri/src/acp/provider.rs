// pattern: Imperative Shell
//! `LlmProvider` on top of an ACP agent. Every request runs in its own
//! session, so nothing leaks between characters or background jobs.
use crate::acp::agents::AcpLaunch;
use crate::acp::client::{describe_error, AcpClient};
use crate::acp::protocol::{
    build_prompt, check_stop_reason, model_setting, new_session_params, prompt_params,
    safe_mode_setting, session_models, PromptInput, RpcError, SessionEvent,
};
use crate::lifecycle::{AppLifecycle, TaskScope, TaskStage};
use crate::llm::provider::{LlmChatMessage, LlmParams, LlmProvider, LlmStreamEvent};
use async_openai::types::chat::ChatCompletionRequestMessage;
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use serde_json::Value;
use std::pin::Pin;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio_util::sync::{CancellationToken, DropGuard};

const FIRST_OUTPUT_TIMEOUT: Duration = Duration::from_secs(300);
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
const TOTAL_TURN_TIMEOUT: Duration = Duration::from_secs(900);
/// How long a cancelled turn may take to wind down before the agent is stopped.
const CANCEL_GRACE: Duration = Duration::from_secs(3);

type EventStream = Pin<Box<dyn Stream<Item = Result<LlmStreamEvent, String>> + Send>>;

pub struct AcpProvider {
    id: String,
    work: TaskScope,
    host: Arc<AgentHost>,
}

/// Keeps one agent process and replaces it when it has exited.
struct AgentHost {
    launch: AcpLaunch,
    model: Option<String>,
    service: TaskScope,
    client: Mutex<Option<Arc<AcpClient>>>,
    /// Lets the synchronous `Drop` reach the process.
    current: StdMutex<Option<Arc<AcpClient>>>,
}

struct OpenTurn {
    client: Arc<AcpClient>,
    session_id: String,
    events: mpsc::UnboundedReceiver<SessionEvent>,
}

enum TurnEnd {
    Finished,
    /// The agent still works on the prompt and has to be told to stop.
    Abandoned,
}

impl AcpProvider {
    pub(crate) fn new(
        id: String,
        launch: AcpLaunch,
        model: Option<String>,
        lifecycle: &AppLifecycle,
    ) -> Self {
        Self {
            id,
            work: lifecycle.scope(TaskStage::Work, "acp agent"),
            host: Arc::new(AgentHost {
                launch,
                model: model
                    .map(|model| model.trim().to_string())
                    .filter(|model| !model.is_empty()),
                service: lifecycle.scope(TaskStage::Service, "acp agent"),
                client: Mutex::new(None),
                current: StdMutex::new(None),
            }),
        }
    }

    /// Ask the agent which models it offers, then stop it again.
    pub async fn list_models(&self) -> Result<Vec<String>, String> {
        let _admitted = self
            .work
            .lease("model list")
            .map_err(|error| error.to_string())?;
        let client = self.host.client().await?;
        let result = client
            .call(
                "session/new",
                new_session_params(client.agent, &client.cwd, &client.capabilities, ""),
            )
            .await
            .map(|session| session_models(&session))
            .map_err(|error| describe_error(client.agent, &error));
        client.shutdown().await;
        result
    }

    async fn open_stream(&self, messages: Vec<LlmChatMessage>) -> Result<EventStream, String> {
        let input = build_prompt(&messages)?;
        let lease = self
            .work
            .lease("agent turn")
            .map_err(|error| error.to_string())?;
        let (events, receiver) = mpsc::unbounded_channel();
        let (opened, ready) = oneshot::channel();
        let cancel = CancellationToken::new();
        // Dropping this future or the returned stream cancels the turn.
        let guard = cancel.clone().drop_guard();
        let host = self.host.clone();
        let shutdown = self.work.token();
        lease
            .spawn_finalizer("agent turn events", async move {
                // Opening is never dropped half way: a cancelled write would
                // corrupt the message stream that other turns share.
                let turn = tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => {
                        host.terminate();
                        return;
                    }
                    turn = host.open(&input) => turn,
                };
                let mut turn = match turn {
                    Ok(turn) => turn,
                    Err(error) => {
                        let _ = opened.send(Err(error));
                        return;
                    }
                };
                let _ = opened.send(Ok(()));
                let end = tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => {
                        let _ = events.send(Err("the reply was stopped".into()));
                        TurnEnd::Abandoned
                    }
                    _ = cancel.cancelled() => TurnEnd::Abandoned,
                    end = relay(&mut turn, &events) => end,
                };
                drop(events);
                turn.finish(end).await;
            })
            .map_err(|error| error.to_string())?;
        ready
            .await
            .map_err(|_| "the reply was stopped".to_string())??;
        Ok(Box::pin(TurnStream {
            receiver,
            _guard: guard,
        }))
    }
}

impl AgentHost {
    async fn client(&self) -> Result<Arc<AcpClient>, String> {
        let mut slot = self.client.lock().await;
        if let Some(client) = slot.as_ref() {
            if !client.is_closed() {
                return Ok(client.clone());
            }
        }
        *slot = None;
        let client = AcpClient::start(&self.launch, &self.service).await?;
        *slot = Some(client.clone());
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = Some(client.clone());
        Ok(client)
    }

    /// Open a session and send the prompt. An agent that exited since the last
    /// turn is started again once.
    async fn open(&self, input: &PromptInput) -> Result<OpenTurn, String> {
        let client = self.client().await?;
        match self.open_on(client.clone(), input).await {
            Err(_) if client.is_closed() => {
                let client = self.client().await?;
                self.open_on(client, input).await
            }
            result => result,
        }
    }

    async fn open_on(
        &self,
        client: Arc<AcpClient>,
        input: &PromptInput,
    ) -> Result<OpenTurn, String> {
        let agent = client.agent;
        let describe = |error: RpcError| describe_error(agent, &error);
        let session = client
            .call(
                "session/new",
                new_session_params(agent, &client.cwd, &client.capabilities, &input.system),
            )
            .await
            .map_err(describe)?;
        let session_id = session
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("{} returned no session", agent.display_name()))?
            .to_string();

        let prepared = async {
            let mode = safe_mode_setting(agent, &session, &session_id);
            let model = match &self.model {
                Some(model) => model_setting(&session, &session_id, model),
                None => Ok(None),
            };
            for setting in [mode?, model?].into_iter().flatten() {
                client
                    .call(setting.method, setting.params)
                    .await
                    .map_err(describe)?;
            }
            let (sender, events) = mpsc::unbounded_channel();
            client
                .prompt(
                    &session_id,
                    prompt_params(&session_id, input, &client.capabilities),
                    sender,
                )
                .await
                .map_err(describe)?;
            Ok::<_, String>(events)
        }
        .await;
        match prepared {
            Ok(events) => Ok(OpenTurn {
                client,
                session_id,
                events,
            }),
            Err(error) => {
                client.finish_session(&session_id, CANCEL_GRACE).await;
                Err(error)
            }
        }
    }
}

impl AgentHost {
    fn terminate(&self) {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = current.as_ref() {
            client.terminate();
        }
    }
}

impl Drop for AgentHost {
    fn drop(&mut self) {
        self.terminate();
    }
}

impl OpenTurn {
    async fn finish(mut self, end: TurnEnd) {
        if matches!(end, TurnEnd::Abandoned) {
            self.client.cancel(&self.session_id).await;
            let acknowledged = tokio::time::timeout(CANCEL_GRACE, async {
                while let Some(event) = self.events.recv().await {
                    if matches!(event, SessionEvent::Finished(_)) {
                        return;
                    }
                }
            })
            .await;
            if acknowledged.is_err() {
                self.client.terminate();
            }
        }
        self.client
            .finish_session(&self.session_id, CANCEL_GRACE)
            .await;
    }
}

async fn relay(
    turn: &mut OpenTurn,
    events: &mpsc::UnboundedSender<Result<LlmStreamEvent, String>>,
) -> TurnEnd {
    let name = turn.client.agent.display_name();
    let started = Instant::now();
    let mut last_activity: Option<Instant> = None;
    let mut emitted_text = false;
    loop {
        let phase = match last_activity {
            Some(last) => STREAM_IDLE_TIMEOUT.saturating_sub(last.elapsed()),
            None => FIRST_OUTPUT_TIMEOUT.saturating_sub(started.elapsed()),
        };
        let wait = phase.min(TOTAL_TURN_TIMEOUT.saturating_sub(started.elapsed()));
        let event = match tokio::time::timeout(wait, turn.events.recv()).await {
            Ok(Some(event)) => event,
            Ok(None) => {
                let _ = events.send(Err(format!("{name} stopped unexpectedly")));
                return TurnEnd::Finished;
            }
            Err(_) => {
                let _ = events.send(Err(format!("{name} took too long to answer")));
                return TurnEnd::Abandoned;
            }
        };
        last_activity = Some(Instant::now());
        match event {
            SessionEvent::Stream(event) => {
                emitted_text |= matches!(event, LlmStreamEvent::Text(_));
                if events.send(Ok(event)).is_err() {
                    return TurnEnd::Abandoned;
                }
            }
            SessionEvent::Activity => {}
            SessionEvent::ForbiddenTool(kind) => {
                let _ = events.send(Err(format!(
                    "{name} tried to use a tool ({kind}) in a chat, so PawChan stopped the reply"
                )));
                return TurnEnd::Abandoned;
            }
            SessionEvent::Finished(result) => {
                let checked = result
                    .map_err(|error| describe_error(turn.client.agent, &error))
                    .and_then(|result| {
                        check_stop_reason(&result, emitted_text)
                            .map_err(|error| format!("{name}: {error}"))
                    });
                if let Err(error) = checked {
                    let _ = events.send(Err(error));
                }
                return TurnEnd::Finished;
            }
        }
    }
}

struct TurnStream {
    receiver: mpsc::UnboundedReceiver<Result<LlmStreamEvent, String>>,
    _guard: DropGuard,
}

impl Stream for TurnStream {
    type Item = Result<LlmStreamEvent, String>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.receiver.poll_recv(cx)
    }
}

#[async_trait]
impl LlmProvider for AcpProvider {
    async fn chat(
        &self,
        messages: Vec<ChatCompletionRequestMessage>,
        options: Option<LlmParams>,
    ) -> Result<String, String> {
        let messages = messages.into_iter().map(LlmChatMessage::from).collect();
        self.chat_rich(messages, options).await
    }

    async fn chat_stream(
        &self,
        messages: Vec<ChatCompletionRequestMessage>,
        _options: Option<LlmParams>,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>, String> {
        let messages = messages.into_iter().map(LlmChatMessage::from).collect();
        let stream = self.open_stream(messages).await?;
        Ok(Box::pin(stream.filter_map(|event| async move {
            match event {
                Ok(LlmStreamEvent::Text(text)) => Some(Ok(text)),
                Ok(_) => None,
                Err(error) => Some(Err(error)),
            }
        })))
    }

    async fn chat_rich(
        &self,
        messages: Vec<LlmChatMessage>,
        _options: Option<LlmParams>,
    ) -> Result<String, String> {
        let mut stream = self.open_stream(messages).await?;
        let mut reply = String::new();
        while let Some(event) = stream.next().await {
            if let LlmStreamEvent::Text(text) = event? {
                reply.push_str(&text);
            }
        }
        Ok(reply)
    }

    async fn chat_stream_rich(
        &self,
        messages: Vec<LlmChatMessage>,
        _options: Option<LlmParams>,
    ) -> Result<EventStream, String> {
        self.open_stream(messages).await
    }

    fn id(&self) -> &str {
        &self.id
    }
}

#[cfg(test)]
mod tests;
