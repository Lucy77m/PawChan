//! End-to-end tests against a small scripted ACP agent.
use super::*;
use crate::acp::agents::{find_executable, AcpAgentKind};
use crate::llm::messages::{system_message, user_text_message};

/// The scenario is the first argument. Every incoming message is appended to
/// `log`, so tests can check what the agent really received.
const AGENT: &str = r#"
const fs = require("node:fs");
const [scenario, log] = process.argv.slice(2);
const send = (m) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", ...m }) + "\n");
const update = (sessionId, u) => send({ method: "session/update", params: { sessionId, update: u } });
const say = (s, text) => update(s, { sessionUpdate: "agent_message_chunk", content: { type: "text", text } });
fs.appendFileSync(log, JSON.stringify({ start: process.env.PAWCHAN_HOOK_DISABLED, cwd: process.cwd() }) + "\n");
console.log("a banner that is not JSON");
let sessions = 0, promptId = null;
require("node:readline").createInterface({ input: process.stdin }).on("line", (line) => {
  fs.appendFileSync(log, line + "\n");
  const { id, method, params, result } = JSON.parse(line);
  if (method === "initialize") {
    send({ id, result: { protocolVersion: scenario === "v2" ? 2 : 1, agentCapabilities: {
      sessionCapabilities: { close: {}, systemPrompt: { mode: { override: {} } } } } } });
  } else if (method === "session/new") {
    if (scenario === "auth") return send({ id, error: { code: -32000, message: "Authentication required" } });
    send({ id, result: { sessionId: "s" + ++sessions, configOptions: [{ id: "model", category: "model",
      currentValue: "small", options: [{ value: "small" }, { value: "big" }] }] } });
  } else if (method === "session/set_config_option") {
    send({ id, result: { configOptions: [] } });
  } else if (method === "session/prompt") {
    const s = params.sessionId;
    if (scenario === "hang") { promptId = id; return say(s, "wait"); }
    if (scenario === "tool") { promptId = id; return update(s, { sessionUpdate: "tool_call", kind: "execute" }); }
    if (scenario === "permission") {
      promptId = id;
      return send({ id: 900, method: "session/request_permission", params: { sessionId: s, options: [
        { optionId: "yes", kind: "allow_once" }, { optionId: "no", kind: "reject_once" }] } });
    }
    update("someone-else", { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "LEAK" } });
    update(s, { sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "hmm" } });
    say(s, "Hel"); say(s, "lo 你好");
    send({ id, result: { stopReason: "end_turn" } });
    if (scenario === "exit-after") setTimeout(() => process.exit(0), 20);
  } else if (method === "session/cancel") {
    send({ id: promptId, result: { stopReason: "cancelled" } });
  } else if (method === "session/close") {
    send({ id, result: {} });
  } else if (id === 900) {
    say("s1", "answer:" + result.outcome.optionId);
    send({ id: promptId, result: { stopReason: "end_turn" } });
  }
});
"#;

struct Fixture {
    provider: AcpProvider,
    directory: tempfile::TempDir,
}

fn fixture(scenario: &str, model: Option<&str>) -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("agent.cjs");
    std::fs::write(&script, AGENT).unwrap();
    let node = find_executable("node").expect("Node.js is required to develop PawChan");
    let launch = AcpLaunch {
        agent: AcpAgentKind::Custom,
        command: node.to_string_lossy().into_owned(),
        args: vec![
            script.to_string_lossy().into_owned(),
            scenario.into(),
            directory.path().join("log").to_string_lossy().into_owned(),
        ],
    };
    Fixture {
        provider: AcpProvider::new(
            "acp".into(),
            launch,
            model.map(str::to_string),
            &AppLifecycle::new(),
        ),
        directory,
    }
}

impl Fixture {
    fn log(&self) -> Vec<Value> {
        std::fs::read_to_string(self.directory.path().join("log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn received(&self, method: &str) -> Vec<Value> {
        self.log()
            .into_iter()
            .filter(|message| message["method"] == method)
            .collect()
    }

    async fn wait_for(&self, method: &str) {
        for _ in 0..200 {
            if !self.received(method).is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the agent never received {method}");
    }

    async fn stop(self) {
        let client = self.provider.host.client.lock().await.take();
        if let Some(client) = client {
            tokio::time::timeout(Duration::from_secs(10), client.shutdown())
                .await
                .expect("the agent process must be reaped");
        }
    }
}

fn hello() -> Vec<ChatCompletionRequestMessage> {
    vec![system_message("You are Paw."), user_text_message("hello")]
}

#[tokio::test]
async fn chat_streams_text_and_reuses_the_process_with_fresh_sessions() {
    let fixture = fixture("ok", Some("big"));
    let mut stream = fixture
        .provider
        .chat_stream_rich(hello().into_iter().map(Into::into).collect(), None)
        .await
        .unwrap();
    let (mut text, mut thought) = (String::new(), String::new());
    while let Some(event) = stream.next().await {
        match event.unwrap() {
            LlmStreamEvent::Text(part) => text.push_str(&part),
            LlmStreamEvent::ReasoningContent(part) => thought.push_str(&part),
            other => panic!("unexpected event {other:?}"),
        }
    }
    assert_eq!((text.as_str(), thought.as_str()), ("Hello 你好", "hmm"));
    assert_eq!(
        fixture.provider.chat(hello(), None).await.unwrap(),
        "Hello 你好"
    );

    let log = fixture.log();
    let starts: Vec<_> = log
        .iter()
        .filter(|line| line.get("cwd").is_some())
        .collect();
    assert_eq!(starts.len(), 1, "one process serves both turns");
    assert_eq!(starts[0]["start"], "1", "the PawChan hook must stay silent");
    assert!(starts[0]["cwd"].as_str().unwrap().contains("pawchan-acp-"));
    let prompts = fixture.received("session/prompt");
    assert_eq!(prompts[0]["params"]["sessionId"], "s1");
    assert_eq!(prompts[1]["params"]["sessionId"], "s2");
    assert_eq!(prompts[0]["params"]["prompt"][0]["text"], "hello");
    let new = &fixture.received("session/new")[0]["params"];
    assert_eq!(new["systemPrompt"]["mode"], "override");
    let option = &fixture.received("session/set_config_option")[0]["params"];
    assert_eq!(option["value"], "big");
    fixture.wait_for("session/close").await;
    fixture.stop().await;
}

#[tokio::test]
async fn permission_requests_are_declined() {
    let fixture = fixture("permission", None);
    assert_eq!(
        fixture.provider.chat(hello(), None).await.unwrap(),
        "answer:no"
    );
    fixture.stop().await;
}

#[tokio::test]
async fn a_tool_that_changes_things_cancels_the_turn() {
    let fixture = fixture("tool", None);
    let error = fixture.provider.chat(hello(), None).await.unwrap_err();
    assert!(error.contains("execute"), "{error}");
    fixture.wait_for("session/cancel").await;
    fixture.wait_for("session/close").await;
    fixture.stop().await;
}

#[tokio::test]
async fn dropping_the_stream_cancels_the_turn() {
    let fixture = fixture("hang", None);
    let mut stream = fixture.provider.chat_stream(hello(), None).await.unwrap();
    assert_eq!(stream.next().await.unwrap().unwrap(), "wait");
    drop(stream);
    fixture.wait_for("session/cancel").await;
    fixture.stop().await;
}

#[tokio::test]
async fn an_agent_that_exited_is_started_again() {
    let fixture = fixture("exit-after", None);
    assert!(fixture.provider.chat(hello(), None).await.is_ok());
    let client = fixture.provider.host.client.lock().await.clone().unwrap();
    for _ in 0..200 {
        if client.is_closed() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(client.is_closed());
    assert!(fixture.provider.chat(hello(), None).await.is_ok());
    fixture.stop().await;
}

#[tokio::test]
async fn failures_explain_what_to_do() {
    let signed_out = fixture("auth", None);
    let error = signed_out.provider.chat(hello(), None).await.unwrap_err();
    assert!(error.contains("not signed in"), "{error}");
    signed_out.stop().await;

    let newer = fixture("v2", None);
    let error = newer.provider.chat(hello(), None).await.unwrap_err();
    assert!(error.contains("ACP v1"), "{error}");

    let unknown_model = fixture("ok", Some("huge"));
    let error = unknown_model
        .provider
        .chat(hello(), None)
        .await
        .unwrap_err();
    assert!(error.contains("small, big"), "{error}");
    unknown_model.stop().await;

    let missing = AcpProvider::new(
        "acp".into(),
        AcpLaunch {
            command: "pawchan-definitely-missing-agent".into(),
            ..AcpLaunch::known(AcpAgentKind::Claude)
        },
        None,
        &AppLifecycle::new(),
    );
    let error = missing.chat(hello(), None).await.unwrap_err();
    assert!(error.contains("npm install -g"), "{error}");
}

#[tokio::test]
async fn model_listing_stops_the_agent_afterwards() {
    let fixture = fixture("ok", None);
    assert_eq!(
        fixture.provider.list_models().await.unwrap(),
        ["small", "big"]
    );
    let client = fixture.provider.host.client.lock().await.clone().unwrap();
    assert!(client.is_closed());
}
