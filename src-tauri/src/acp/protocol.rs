// pattern: Functional Core
//! Pure ACP v1 message construction and parsing.
use crate::acp::agents::AcpAgentKind;
use crate::llm::messages::extract_message_text;
use crate::llm::provider::{LlmChatMessage, LlmStreamEvent};
use async_openai::types::chat::ChatCompletionRequestMessage;
use serde_json::{json, Value};

pub const PROTOCOL_VERSION: u64 = 1;
pub const AUTH_REQUIRED: i64 = -32000;

const CHAT_ONLY_NOTE: &str = "Host note: this is a chat with a desktop companion, not a coding \
task. Reply with the companion's words only. Built-in agent tools, files and the shell are not \
available; the only actions are text tags described above, if any.";

/// What the connected agent said it can do. An omitted or null capability
/// means it is unsupported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentCapabilities {
    pub images: bool,
    pub close_session: bool,
    pub system_prompt: Option<SystemPromptMode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemPromptMode {
    Append,
    Override,
}

impl SystemPromptMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Override => "override",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcError {
    pub code: Option<i64>,
    pub message: String,
}

impl RpcError {
    pub fn local(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
        }
    }

    pub fn from_value(error: &Value) -> Self {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the agent returned an error");
        // Adapters often put the useful part in `data`.
        let detail = error.get("data").and_then(|data| {
            data.as_str().map(str::to_string).or_else(|| {
                ["message", "details", "detail"]
                    .iter()
                    .find_map(|key| data.get(key).and_then(Value::as_str))
                    .map(str::to_string)
            })
        });
        let message = match detail.filter(|detail| !detail.is_empty() && detail != message) {
            Some(detail) => format!("{message}: {}", truncate(&detail, 300)),
            None => message.to_string(),
        };
        Self {
            code: error.get("code").and_then(Value::as_i64),
            message,
        }
    }

    pub fn is_auth_required(&self) -> bool {
        self.code == Some(AUTH_REQUIRED)
    }
}

#[derive(Clone, Debug)]
pub enum SessionEvent {
    Stream(LlmStreamEvent),
    /// The agent works on something that is not chat text.
    Activity,
    /// The agent reached for a tool that could change the user's machine.
    ForbiddenTool(String),
    Finished(Result<Value, RpcError>),
}

pub fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

pub fn notification(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "method": method, "params": params })
}

pub fn initialize_params() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
        },
        "clientInfo": {
            "name": "pawchan",
            "title": "PawChan",
            "version": env!("CARGO_PKG_VERSION"),
        },
    })
}

pub fn parse_initialize(result: &Value) -> Result<AgentCapabilities, String> {
    let version = result.get("protocolVersion").and_then(Value::as_u64);
    if version != Some(PROTOCOL_VERSION) {
        return Err(format!(
            "the agent does not speak ACP v{PROTOCOL_VERSION} (it answered {})",
            version.map_or_else(|| "without a version".to_string(), |v| format!("v{v}"))
        ));
    }
    let supported = |pointer: &str| {
        result
            .pointer(pointer)
            .is_some_and(|value| !value.is_null() && value != &Value::Bool(false))
    };
    let session = "/agentCapabilities/sessionCapabilities";
    let system_prompt = supported(&format!("{session}/systemPrompt")).then(|| {
        if supported(&format!("{session}/systemPrompt/mode/override")) {
            SystemPromptMode::Override
        } else {
            SystemPromptMode::Append
        }
    });
    Ok(AgentCapabilities {
        images: result
            .pointer("/agentCapabilities/promptCapabilities/image")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        close_session: supported(&format!("{session}/close")),
        system_prompt,
    })
}

pub fn new_session_params(
    agent: AcpAgentKind,
    cwd: &str,
    capabilities: &AgentCapabilities,
    system_prompt: &str,
) -> Value {
    let mut params = json!({ "cwd": cwd, "mcpServers": [] });
    if let Some(mode) = capabilities.system_prompt {
        if !system_prompt.is_empty() {
            params["systemPrompt"] = json!({
                "mode": mode.as_str(),
                "content": [{ "type": "text", "text": system_prompt }],
            });
        }
    }
    if agent == AcpAgentKind::Claude {
        // The adapter hands these to the Claude Agent SDK. User settings stay
        // loaded because they can hold the sign-in helper or a custom endpoint.
        params["_meta"] = json!({
            "claudeCode": {
                "options": {
                    "tools": [],
                    "strictMcpConfig": true,
                    "settingSources": ["user"],
                    "settings": { "disableAllHooks": true },
                    "persistSession": false,
                    "allowDangerouslySkipPermissions": false,
                }
            }
        });
    }
    params
}

/// The follow-up request that applies one session setting.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionSetting {
    pub method: &'static str,
    pub params: Value,
}

fn setting_via_config_option(
    session: &Value,
    session_id: &str,
    category: &str,
    value: &str,
) -> Option<Result<Option<SessionSetting>, Vec<String>>> {
    let option = config_option(session, category)?;
    if option.get("currentValue").and_then(Value::as_str) == Some(value) {
        return Some(Ok(None));
    }
    let values = option_values(option);
    if !values.iter().any(|candidate| candidate == value) {
        return Some(Err(values));
    }
    let id = option.get("id").and_then(Value::as_str)?;
    Some(Ok(Some(SessionSetting {
        method: "session/set_config_option",
        params: json!({ "sessionId": session_id, "configId": id, "value": value }),
    })))
}

fn config_option<'a>(session: &'a Value, category: &str) -> Option<&'a Value> {
    session
        .get("configOptions")?
        .as_array()?
        .iter()
        .find(|option| {
            option.get("category").and_then(Value::as_str) == Some(category)
                || option.get("id").and_then(Value::as_str) == Some(category)
        })
}

/// Select options may be flat or grouped.
fn option_values(option: &Value) -> Vec<String> {
    let mut values = Vec::new();
    let mut pending: Vec<&Value> = option
        .get("options")
        .and_then(Value::as_array)
        .map(|items| items.iter().rev().collect())
        .unwrap_or_default();
    while let Some(item) = pending.pop() {
        if let Some(value) = item.get("value").and_then(Value::as_str) {
            if !values.iter().any(|known| known == value) {
                values.push(value.to_string());
            }
        } else if let Some(group) = item.get("options").and_then(Value::as_array) {
            pending.extend(group.iter().rev());
        }
    }
    values
}

pub fn session_models(session: &Value) -> Vec<String> {
    config_option(session, "model")
        .map(option_values)
        .unwrap_or_default()
}

/// `Ok(None)` means nothing has to change.
pub fn model_setting(
    session: &Value,
    session_id: &str,
    model: &str,
) -> Result<Option<SessionSetting>, String> {
    match setting_via_config_option(session, session_id, "model", model) {
        Some(Ok(setting)) => Ok(setting),
        Some(Err(values)) => Err(format!(
            "the agent does not offer the model '{model}'. Available: {}",
            values.join(", ")
        )),
        None => Err(format!(
            "the agent does not let PawChan choose a model ('{model}')"
        )),
    }
}

/// Pick the most restrictive mode an agent offers. For Codex a read-only
/// sandbox is required, because its tools cannot be switched off.
pub fn safe_mode_setting(
    agent: AcpAgentKind,
    session: &Value,
    session_id: &str,
) -> Result<Option<SessionSetting>, String> {
    let (preferred, required): (&[&str], bool) = match agent {
        AcpAgentKind::Claude => (&["dontAsk", "default"], false),
        AcpAgentKind::Codex => (&["read-only"], true),
        AcpAgentKind::OpenCode | AcpAgentKind::Custom => return Ok(None),
    };
    let modes = session.get("modes").filter(|modes| !modes.is_null());
    for mode in preferred {
        if let Some(modes) = modes {
            if modes.get("currentModeId").and_then(Value::as_str) == Some(mode) {
                return Ok(None);
            }
            let offered = modes
                .get("availableModes")
                .and_then(Value::as_array)
                .is_some_and(|items| {
                    items
                        .iter()
                        .any(|item| item.get("id").and_then(Value::as_str) == Some(mode))
                });
            if offered {
                return Ok(Some(SessionSetting {
                    method: "session/set_mode",
                    params: json!({ "sessionId": session_id, "modeId": mode }),
                }));
            }
        }
        if let Some(Ok(setting)) = setting_via_config_option(session, session_id, "mode", mode) {
            return Ok(setting);
        }
    }
    if required {
        return Err("the agent did not offer a read-only mode, so PawChan did not use it".into());
    }
    Ok(None)
}

/// Decline without cancelling the turn when the agent offers that choice.
pub fn declined_permission(params: &Value) -> Value {
    let option = |kind: &str| {
        params
            .get("options")
            .and_then(Value::as_array)
            .and_then(|options| {
                options
                    .iter()
                    .find(|option| option.get("kind").and_then(Value::as_str) == Some(kind))
            })
            .and_then(|option| option.get("optionId"))
            .and_then(Value::as_str)
    };
    match option("reject_once") {
        Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
        None => json!({ "outcome": { "outcome": "cancelled" } }),
    }
}

/// Map one `session/update` payload. `None` means it is irrelevant for chat.
pub fn parse_update(update: &Value) -> Option<SessionEvent> {
    let text = || {
        update
            .pointer("/content/text")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    match update.get("sessionUpdate").and_then(Value::as_str)? {
        "agent_message_chunk" => {
            text().map(|text| SessionEvent::Stream(LlmStreamEvent::Text(text)))
        }
        "agent_thought_chunk" => {
            text().map(|text| SessionEvent::Stream(LlmStreamEvent::ReasoningContent(text)))
        }
        "tool_call" | "tool_call_update" => {
            let kind = update
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("other");
            if matches!(kind, "edit" | "delete" | "move" | "execute") {
                Some(SessionEvent::ForbiddenTool(kind.to_string()))
            } else {
                Some(SessionEvent::Activity)
            }
        }
        "plan" => Some(SessionEvent::Activity),
        _ => None,
    }
}

/// `Ok` for a usable reply, `Err` with a readable reason otherwise.
pub fn check_stop_reason(result: &Value, emitted_text: bool) -> Result<(), String> {
    match result.get("stopReason").and_then(Value::as_str) {
        // A truncated reply is still worth showing.
        Some("end_turn" | "max_tokens" | "max_turn_requests") if emitted_text => Ok(()),
        Some("end_turn") => Ok(()),
        Some("refusal") if emitted_text => Ok(()),
        Some("refusal") => Err("the agent declined to answer".into()),
        Some("cancelled") => Err("the reply was cancelled".into()),
        Some(reason) => Err(format!("the agent stopped without an answer ({reason})")),
        None => Err("the agent ended the turn without a reason".into()),
    }
}

/// A complete, self-contained prompt. Every request opens a new session, so
/// the conversation so far travels inside the prompt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PromptInput {
    pub system: String,
    pub text: String,
    /// `(mime type, base64 data)`
    pub images: Vec<(String, String)>,
}

pub fn build_prompt(messages: &[LlmChatMessage]) -> Result<PromptInput, String> {
    let mut system = Vec::new();
    let mut turns: Vec<(&'static str, String)> = Vec::new();
    let mut images = Vec::new();
    let last_user = messages
        .iter()
        .rposition(|message| matches!(message.message, ChatCompletionRequestMessage::User(_)));
    for (index, message) in messages.iter().enumerate() {
        let mut text = extract_message_text(&message.message).trim().to_string();
        let speaker = match &message.message {
            ChatCompletionRequestMessage::System(_)
            | ChatCompletionRequestMessage::Developer(_) => {
                if !text.is_empty() {
                    system.push(text);
                }
                continue;
            }
            ChatCompletionRequestMessage::User(_) => {
                let attached = inline_images(&message.message);
                if Some(index) == last_user {
                    images = attached;
                } else if !attached.is_empty() {
                    text = format!("[image] {text}").trim().to_string();
                }
                if text.is_empty() && Some(index) == last_user && !images.is_empty() {
                    text = "(The user sent the attached image.)".into();
                }
                "User"
            }
            ChatCompletionRequestMessage::Assistant(_) => "You",
            ChatCompletionRequestMessage::Tool(_) | ChatCompletionRequestMessage::Function(_) => {
                "Action result"
            }
        };
        if !text.is_empty() {
            turns.push((speaker, text));
        }
    }
    if turns.is_empty() {
        // Background jobs may send instructions only.
        if system.is_empty() {
            return Err("there is no message to send to the agent".into());
        }
        turns.push(("User", system.join("\n\n")));
        system.clear();
    }
    system.push(CHAT_ONLY_NOTE.to_string());

    let latest = match turns.last() {
        Some(("User", _)) => turns.pop().map(|(_, text)| text),
        _ => None,
    };
    let mut text = String::new();
    if !turns.is_empty() {
        text.push_str("<conversation_so_far>\n");
        for (speaker, line) in &turns {
            text.push_str(speaker);
            text.push_str(": ");
            text.push_str(line);
            text.push('\n');
        }
        text.push_str("</conversation_so_far>\n\n");
    }
    match latest {
        Some(latest) => text.push_str(&latest),
        None => text.push_str("Continue your reply from where the conversation stopped."),
    }
    Ok(PromptInput {
        system: system.join("\n\n"),
        text,
        images,
    })
}

fn inline_images(message: &ChatCompletionRequestMessage) -> Vec<(String, String)> {
    let Ok(value) = serde_json::to_value(message) else {
        return Vec::new();
    };
    value
        .get("content")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|part| part.pointer("/image_url/url").and_then(Value::as_str))
                .filter_map(|url| {
                    let (mime, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
                    Some((mime.to_string(), data.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn prompt_params(
    session_id: &str,
    input: &PromptInput,
    capabilities: &AgentCapabilities,
) -> Value {
    let mut text = String::new();
    if capabilities.system_prompt.is_none() && !input.system.is_empty() {
        text.push_str("<instructions>\n");
        text.push_str(&input.system);
        text.push_str("\n</instructions>\n\n");
    }
    text.push_str(&input.text);
    if !capabilities.images && !input.images.is_empty() {
        text.push_str("\n\n(An image was attached, but this agent cannot view images.)");
    }
    let mut blocks = vec![json!({ "type": "text", "text": text })];
    if capabilities.images {
        blocks.extend(
            input
                .images
                .iter()
                .map(|(mime, data)| json!({ "type": "image", "mimeType": mime, "data": data })),
        );
    }
    json!({ "sessionId": session_id, "prompt": blocks })
}

pub fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::messages::{
        assistant_text_message, system_message, user_message_with_images, user_text_message,
    };

    fn rich(messages: Vec<ChatCompletionRequestMessage>) -> Vec<LlmChatMessage> {
        messages.into_iter().map(LlmChatMessage::from).collect()
    }

    #[test]
    fn initialize_reads_capabilities_and_rejects_other_versions() {
        let parsed = parse_initialize(&json!({
            "protocolVersion": 1,
            "agentCapabilities": {
                "promptCapabilities": { "image": true },
                "sessionCapabilities": { "close": {}, "systemPrompt": { "mode": { "override": {} } } }
            }
        }))
        .unwrap();
        assert_eq!(
            parsed,
            AgentCapabilities {
                images: true,
                close_session: true,
                system_prompt: Some(SystemPromptMode::Override),
            }
        );
        let bare = parse_initialize(&json!({
            "protocolVersion": 1,
            "agentCapabilities": { "sessionCapabilities": { "close": null } }
        }))
        .unwrap();
        assert_eq!(bare, AgentCapabilities::default());
        assert!(parse_initialize(&json!({ "protocolVersion": 2 })).is_err());
        assert!(parse_initialize(&json!({})).is_err());
    }

    #[test]
    fn claude_sessions_disable_tools_hooks_and_transcripts() {
        let params = new_session_params(
            AcpAgentKind::Claude,
            "/tmp/x",
            &AgentCapabilities::default(),
            "persona",
        );
        let options = &params["_meta"]["claudeCode"]["options"];
        assert_eq!(options["tools"], json!([]));
        assert_eq!(options["strictMcpConfig"], true);
        assert_eq!(options["settings"]["disableAllHooks"], true);
        assert_eq!(options["persistSession"], false);
        assert!(params.get("systemPrompt").is_none());
        let other = new_session_params(
            AcpAgentKind::OpenCode,
            "/tmp/x",
            &AgentCapabilities {
                system_prompt: Some(SystemPromptMode::Append),
                ..Default::default()
            },
            "persona",
        );
        assert!(other.get("_meta").is_none());
        assert_eq!(other["systemPrompt"]["mode"], "append");
    }

    #[test]
    fn codex_must_offer_a_read_only_mode() {
        let session = json!({
            "modes": {
                "currentModeId": "agent",
                "availableModes": [{ "id": "read-only" }, { "id": "agent" }]
            }
        });
        let setting = safe_mode_setting(AcpAgentKind::Codex, &session, "s")
            .unwrap()
            .unwrap();
        assert_eq!(setting.method, "session/set_mode");
        assert_eq!(setting.params["modeId"], "read-only");
        assert!(safe_mode_setting(AcpAgentKind::Codex, &json!({}), "s").is_err());
        let active = json!({ "modes": { "currentModeId": "read-only", "availableModes": [] } });
        assert_eq!(
            safe_mode_setting(AcpAgentKind::Codex, &active, "s").unwrap(),
            None
        );
        let option = json!({ "configOptions": [{
            "id": "mode", "category": "mode", "currentValue": "agent",
            "options": [{ "value": "read-only" }, { "value": "agent" }]
        }] });
        assert_eq!(
            safe_mode_setting(AcpAgentKind::Codex, &option, "s")
                .unwrap()
                .unwrap()
                .method,
            "session/set_config_option"
        );
        assert_eq!(
            safe_mode_setting(AcpAgentKind::Claude, &json!({}), "s").unwrap(),
            None
        );
    }

    #[test]
    fn models_come_from_flat_or_grouped_options() {
        let session = json!({ "configOptions": [{
            "id": "m", "category": "model", "currentValue": "a",
            "options": [
                { "value": "a", "name": "A" },
                { "name": "group", "options": [{ "value": "b" }, { "value": "c" }] }
            ]
        }] });
        assert_eq!(session_models(&session), ["a", "b", "c"]);
        assert_eq!(model_setting(&session, "s", "a").unwrap(), None);
        assert_eq!(
            model_setting(&session, "s", "c").unwrap().unwrap().params,
            json!({ "sessionId": "s", "configId": "m", "value": "c" })
        );
        assert!(model_setting(&session, "s", "zzz")
            .unwrap_err()
            .contains("a, b, c"));
        assert!(model_setting(&json!({}), "s", "a").is_err());
    }

    #[test]
    fn permissions_are_never_granted() {
        let declined = declined_permission(&json!({ "options": [
            { "optionId": "yes", "kind": "allow_once" },
            { "optionId": "no", "kind": "reject_once" }
        ] }));
        assert_eq!(declined["outcome"]["optionId"], "no");
        let cancelled = declined_permission(&json!({ "options": [
            { "optionId": "yes", "kind": "allow_always" }
        ] }));
        assert_eq!(cancelled["outcome"]["outcome"], "cancelled");
    }

    #[test]
    fn updates_map_to_chat_events() {
        let text = parse_update(&json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "hi" }
        }));
        assert!(matches!(
            text,
            Some(SessionEvent::Stream(LlmStreamEvent::Text(text))) if text == "hi"
        ));
        assert!(matches!(
            parse_update(&json!({ "sessionUpdate": "tool_call", "kind": "execute" })),
            Some(SessionEvent::ForbiddenTool(_))
        ));
        assert!(matches!(
            parse_update(&json!({ "sessionUpdate": "tool_call", "kind": "read" })),
            Some(SessionEvent::Activity)
        ));
        assert!(parse_update(&json!({ "sessionUpdate": "usage_update" })).is_none());
    }

    #[test]
    fn stop_reasons_are_checked() {
        assert!(check_stop_reason(&json!({ "stopReason": "end_turn" }), true).is_ok());
        assert!(check_stop_reason(&json!({ "stopReason": "max_tokens" }), true).is_ok());
        assert!(check_stop_reason(&json!({ "stopReason": "max_tokens" }), false).is_err());
        assert!(check_stop_reason(&json!({ "stopReason": "refusal" }), false).is_err());
        assert!(check_stop_reason(&json!({ "stopReason": "cancelled" }), true).is_err());
        assert!(check_stop_reason(&json!({}), true).is_err());
    }

    #[test]
    fn prompt_keeps_history_apart_from_the_latest_message() {
        let input = build_prompt(&rich(vec![
            system_message("You are Paw."),
            user_text_message("hello"),
            assistant_text_message("hi!"),
            user_text_message("how are you?"),
        ]))
        .unwrap();
        assert!(input.system.starts_with("You are Paw."));
        assert!(input.system.contains("Host note"));
        assert!(input.text.contains("User: hello\nYou: hi!\n"));
        assert!(input.text.ends_with("\n\nhow are you?"));

        let inline = prompt_params("s", &input, &AgentCapabilities::default());
        let text = inline["prompt"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("<instructions>\nYou are Paw."));
        let separate = prompt_params(
            "s",
            &input,
            &AgentCapabilities {
                system_prompt: Some(SystemPromptMode::Override),
                ..Default::default()
            },
        );
        assert!(!separate["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("You are Paw."));
    }

    #[test]
    fn prompt_supports_continuations_instructions_only_and_images() {
        let continued = build_prompt(&rich(vec![
            user_text_message("draw"),
            assistant_text_message("working"),
        ]))
        .unwrap();
        assert!(continued.text.contains("Continue your reply"));

        let only_system = build_prompt(&rich(vec![system_message("Summarize this")])).unwrap();
        assert_eq!(only_system.text, "Summarize this");
        assert!(build_prompt(&[]).is_err());

        let image = build_prompt(&rich(vec![user_message_with_images(
            "look".to_string(),
            vec!["data:image/png;base64,QUJD".to_string()],
        )]))
        .unwrap();
        assert_eq!(
            image.images,
            [("image/png".to_string(), "QUJD".to_string())]
        );
        let seen = prompt_params(
            "s",
            &image,
            &AgentCapabilities {
                images: true,
                ..Default::default()
            },
        );
        assert_eq!(seen["prompt"][1]["mimeType"], "image/png");
        let blind = prompt_params("s", &image, &AgentCapabilities::default());
        assert_eq!(blind["prompt"].as_array().unwrap().len(), 1);
        assert!(blind["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("cannot view images"));
    }

    #[test]
    fn rpc_errors_keep_the_useful_detail() {
        let error = RpcError::from_value(&json!({
            "code": -32603, "message": "Internal error", "data": { "details": "no quota" }
        }));
        assert_eq!(error.message, "Internal error: no quota");
        assert!(!error.is_auth_required());
        assert!(RpcError::from_value(&json!({ "code": -32000 })).is_auth_required());
    }
}
