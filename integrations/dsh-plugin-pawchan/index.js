"use strict";

// PawChan DeepSeek Harness thin plugin (MIT).
// Subscribes to @deepseek-ai/cordis session, agent and tool events and
// forwards Pet Protocol v1 events to the local PawChan loopback bridge.
// Fail-open: never throws into the host.

const PAWCHAN_DSH_PLUGIN_MARKER = "pawchan-dsh-plugin";
const HARNESS = "deepseek-harness";

const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");

function dataRoot() {
  if (process.platform === "win32") return process.env.APPDATA || "";
  if (process.platform === "darwin") return path.join(os.homedir(), "Library", "Application Support");
  return process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
}

function runtimeFile() {
  if (process.env.PAWCHAN_RUNTIME_FILE) return process.env.PAWCHAN_RUNTIME_FILE;
  return path.join(dataRoot(), "io.github.lucy77m.pawchan", "harness", "runtime.json");
}

function loadRuntime() {
  try {
    const info = JSON.parse(fs.readFileSync(runtimeFile(), "utf8"));
    if (!info || !info.port || !info.token) return null;
    return info;
  } catch {
    return null;
  }
}

function postJson(runtime, pathname, payload, timeoutMs) {
  return new Promise((resolve) => {
    try {
      const body = JSON.stringify(payload);
      const request = http.request(
        {
          host: "127.0.0.1",
          port: runtime.port,
          path: pathname,
          method: "POST",
          timeout: timeoutMs || 800,
          headers: {
            "content-type": "application/json",
            "content-length": Buffer.byteLength(body),
            authorization: `Bearer ${runtime.token}`,
          },
        },
        (response) => {
          response.resume();
          response.on("end", resolve);
        },
      );
      request.on("timeout", () => request.destroy());
      request.on("error", () => resolve());
      request.end(body);
    } catch {
      resolve();
    }
  });
}

function normalizeState(state) {
  const value = String(state || "").trim().toLowerCase().replace(/-/g, "_");
  const allowed = new Set([
    "idle", "thinking", "reading", "coding", "running_tool",
    "subagent_juggle", "compacting", "waiting_approval", "done", "error",
  ]);
  return allowed.has(value) ? value : "thinking";
}

function asObject(value) {
  return value && typeof value === "object" && !Array.isArray(value) ? value : {};
}

function text(value) {
  if (typeof value === "string") return value.trim();
  if (typeof value === "number" && Number.isFinite(value)) return String(value);
  return "";
}

function firstText(...values) {
  for (const value of values) {
    const resolved = text(value);
    if (resolved) return resolved;
  }
  return "";
}

function firstObject(...values) {
  for (const value of values) {
    if (value && typeof value === "object" && !Array.isArray(value)) return value;
  }
  return {};
}

function sessionIdOf(input) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  const session = asObject(source.session);
  const payloadSession = asObject(payload.session);
  return firstText(
    source.sessionId,
    source.session_id,
    source.conversationId,
    source.conversation_id,
    session.id,
    session.sessionId,
    payload.sessionId,
    payload.session_id,
    payload.conversationId,
    payloadSession.id,
  );
}

function modelNameOf(input) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  const session = asObject(source.session);
  return firstText(
    source.modelName,
    source.model_name,
    source.model,
    session.modelName,
    session.model_name,
    session.model,
    payload.modelName,
    payload.model_name,
    payload.model,
  );
}

function toolNameOf(input) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  const call = firstObject(
    source.toolCall,
    source.tool_call,
    source.call,
    source.tool,
    payload.toolCall,
    payload.tool_call,
    payload.tool,
  );
  return firstText(
    source.name,
    source.toolName,
    source.tool_name,
    typeof source.tool === "string" ? source.tool : "",
    call.name,
    call.toolName,
    call.tool_name,
    payload.name,
    payload.toolName,
    payload.tool_name,
  );
}

const TARGET_KEYS = [
  "target",
  "command",
  "CommandLine",
  "commandLine",
  "cmd",
  "file_path",
  "FilePath",
  "TargetFile",
  "AbsolutePath",
  "Path",
  "path",
  "pattern",
  "query",
  "Query",
  "url",
  "description",
  "prompt",
];

function toolTargetOf(input, name) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  const call = firstObject(
    source.toolCall,
    source.tool_call,
    source.call,
    source.tool,
    payload.toolCall,
    payload.tool_call,
    payload.tool,
  );
  const args = firstObject(
    source.args,
    source.arguments,
    source.input,
    call.args,
    call.arguments,
    call.input,
    payload.args,
    payload.arguments,
    payload.input,
  );
  for (const candidate of [source, call, args, payload]) {
    for (const key of TARGET_KEYS) {
      const value = text(candidate[key]);
      if (value) return name ? `${name}: ${value.slice(0, 120)}` : value.slice(0, 120);
    }
  }
  const rawArguments = typeof source.arguments === "string" ? source.arguments : "";
  const firstLine = rawArguments
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find(Boolean);
  if (firstLine) return name ? `${name}: ${firstLine.slice(0, 120)}` : firstLine.slice(0, 120);
  return name;
}

const READING_TOOLS = new Set([
  "read", "glob", "grep", "ls", "webfetch", "websearch",
  "read_file", "view_file", "find_by_name", "grep_search", "search_web", "list_dir",
]);
const CODING_TOOLS = new Set([
  "edit", "write", "multiedit", "notebookedit", "apply_patch",
  "edit_file", "write_file", "replace_file_content", "multi_replace_file_content",
]);
const SUBAGENT_TOOLS = new Set(["task", "agent", "invoke_subagent"]);

function toolState(name) {
  const value = String(name || "").trim().toLowerCase();
  if (READING_TOOLS.has(value)) return "reading";
  if (CODING_TOOLS.has(value)) return "coding";
  if (SUBAGENT_TOOLS.has(value)) return "subagent_juggle";
  return "running_tool";
}

function errorMessageOf(input) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  for (const raw of [source.error, payload.error, source.message, payload.message]) {
    if (typeof raw === "string" && raw.trim()) return raw.trim().slice(0, 120);
    const nested = firstText(
      asObject(raw).message,
      asObject(raw).error,
      asObject(raw).detail,
      asObject(raw).description,
    );
    if (nested) return nested.slice(0, 120);
  }
  return "";
}

function promptOf(input) {
  const source = asObject(input);
  const payload = asObject(source.payload);
  return firstText(
    source.prompt,
    source.lastUserInput,
    source.last_user_input,
    source.userInput,
    source.text,
    source.input,
    payload.prompt,
    payload.lastUserInput,
    payload.userInput,
  );
}

function createBridge(config) {
  const options = config || {};
  const send = (event) => {
    const runtime = loadRuntime();
    if (!runtime) return Promise.resolve();
    return postJson(runtime, "/v1/harness/events", {
      harness: HARNESS,
      session_id: String(event.session_id || options.sessionId || "deepseek-harness"),
      model_name: event.model_name || options.modelName || null,
      state: normalizeState(event.state),
      summary: String(event.summary || "").slice(0, 240),
      active_subagents: Number(event.active_subagents || 0) || 0,
      timestamp: "",
    });
  };
  const reportQuota = (entry) => {
    const input = entry || {};
    const runtime = loadRuntime();
    if (!runtime) return Promise.resolve();
    const kind = input.kind === "quota" ? "quota" : "balance";
    const remaining = Number(input.remaining ?? input.balance ?? input.value);
    if (!Number.isFinite(remaining)) return Promise.resolve();
    const limit = input.limit === undefined || input.limit === null ? null : Number(input.limit);
    return postJson(runtime, "/v1/harness/quota", {
      harness: HARNESS,
      provider: String(input.provider || options.provider || "deepseek").slice(0, 64),
      model_name: input.model_name || input.model || options.modelName || null,
      kind,
      remaining,
      limit: Number.isFinite(limit) && limit > 0 ? limit : null,
      unit: String(input.unit || input.currency || (kind === "balance" ? "CNY" : "quota")).slice(0, 24),
      resets_at: input.resets_at || input.reset_at || null,
      label: input.label || (kind === "balance" ? "DeepSeek" : null),
      updated_at: input.updated_at || null,
    }, 800);
  };
  const emit = (input, state, summary, extra) => send({
    session_id: sessionIdOf(input),
    model_name: modelNameOf(input),
    state,
    summary,
    active_subagents: extra && extra.active_subagents,
  });
  const toolCall = (input) => {
    const name = toolNameOf(input) || "tool";
    return emit(input, toolState(name), toolTargetOf(input, name) || name, {
      active_subagents: SUBAGENT_TOOLS.has(name.toLowerCase()) ? 1 : 0,
    });
  };
  const toolResult = (input) => {
    const name = toolNameOf(input) || "tool";
    return emit(input, "thinking", `Finished ${name}`);
  };

  const sessionStart = (session) => emit(session, "idle", "Session started");
  const promptSubmit = (input) => emit(input, "thinking", (promptOf(input) || "New prompt").slice(0, 120));
  const toolStart = (tool) => toolCall(tool);
  const toolEnd = (tool) => toolResult(tool);
  const sessionStop = (session) => emit(session, "done", "Task completed");
  const sessionError = (session) => emit(session, "error", (errorMessageOf(session) || "Session error").slice(0, 120));

  // Real @deepseek-ai/cordis `session/event` payloads come either as
  // `{ type: "turn/start", ... }` or wrapped as `{ event: { type, ... }, ... }`.
  const handleSessionEvent = (first, second) => {
    const source = asObject(first);
    const extra = asObject(second);
    const nested = firstObject(source.event, source.payload, extra.event, extra.payload);
    const kind = firstText(
      nested.type,
      nested.kind,
      nested.eventType,
      source.type,
      source.kind,
      source.eventType,
      extra.type,
      extra.kind,
      extra.eventType,
      typeof first === "string" ? first : "",
    ).toLowerCase();
    const context = {
      ...nested,
      sessionId: sessionIdOf(source) || sessionIdOf(extra) || sessionIdOf(nested),
      modelName: modelNameOf(source) || modelNameOf(extra) || modelNameOf(nested),
      payload: nested,
      tool: nested.tool || nested.toolCall || source.tool || source.toolCall || extra.tool || extra.toolCall,
      toolCall: nested.toolCall || source.toolCall || extra.toolCall,
      name: nested.name || nested.toolName || source.name || source.toolName || extra.name,
      prompt: promptOf(source) || promptOf(nested) || promptOf(extra),
      error: nested.error || source.error || extra.error,
    };
    if (!kind) return Promise.resolve();
    if (kind === "turn/start" || kind === "turn/begin" || kind === "turn/started") {
      return emit(context, "thinking", (context.prompt || "Turn started").slice(0, 120));
    }
    if (kind === "turn/end" || kind === "turn/finish" || kind === "turn/complete" || kind === "turn/completed") {
      const error = errorMessageOf(context);
      if (error) return emit(context, "error", error);
      return emit(context, "done", "Turn completed");
    }
    if (kind === "step/start" || kind === "step/begin" || kind === "step/started") {
      return emit(context, "thinking", firstText(context.stepName, context.step, "Step started").slice(0, 120));
    }
    if (kind === "step/end" || kind === "step/finish" || kind === "step/complete" || kind === "step/completed") {
      return emit(context, "thinking", firstText(context.stepName, context.step, "Step finished").slice(0, 120));
    }
    if (kind === "tool/call" || kind === "tool/start" || kind === "tool/before") {
      return toolCall(context);
    }
    if (kind === "tool/result" || kind === "tools/result" || kind === "tool/end" || kind === "tool/after") {
      return toolResult(context);
    }
    if (kind === "compaction/start" || kind === "compaction/begin" || kind === "compaction/started" || kind === "compaction") {
      return emit(context, "compacting", "Compacting conversation");
    }
    if (kind === "compaction/end" || kind === "compaction/finish" || kind === "compaction/complete" || kind === "compaction/completed") {
      return emit(context, "thinking", "Compaction finished");
    }
    if (kind === "error" || kind === "session/error" || kind.endsWith("/error")) {
      return emit(context, "error", (errorMessageOf(context) || "Session error").slice(0, 120));
    }
    if (kind.startsWith("turn/")) {
      return emit(context, "thinking", (context.prompt || "Turn updated").slice(0, 120));
    }
    if (kind.startsWith("step/")) {
      return emit(context, "thinking", firstText(context.stepName, context.step, "Step updated").slice(0, 120));
    }
    if (kind.startsWith("tool/") || kind.startsWith("tools/")) {
      return kind.includes("result") || kind.includes("after") ? toolResult(context) : toolCall(context);
    }
    if (kind.startsWith("compaction/")) {
      return emit(context, "compacting", "Compacting conversation");
    }
    return Promise.resolve();
  };

  const handlePreStep = (input) => emit(input, "thinking", (promptOf(input) || "Planning next step").slice(0, 120));
  const handleRequestError = (input) => emit(input, "error", (errorMessageOf(input) || "Request failed").slice(0, 120));

  return {
    send,
    reportQuota,
    sessionStart,
    promptSubmit,
    toolStart,
    toolEnd,
    sessionStop,
    sessionError,
    handleSessionEvent,
    handlePreStep,
    handleRequestError,
  };
}

// Cordis plugin entry. Hosts that expose `ctx.on` receive lifecycle hooks;
// hosts without the events simply keep the bridge available on `ctx.pawchan`.
function apply(ctx, config) {
  const bridge = createBridge(config);
  if (ctx && typeof ctx === "object") ctx.pawchan = bridge;
  if (!ctx || typeof ctx.on !== "function") return;
  const listen = (name, handler) => {
    try {
      ctx.on(name, (...args) => {
        // Fail-open: a bridge failure must never break the host agent loop.
        try {
          const result = handler(...args);
          if (result && typeof result.catch === "function") result.catch(() => {});
          return result;
        } catch {
          return undefined;
        }
      });
    } catch { /* optional host event */ }
  };
  // Native @deepseek-ai/cordis events.
  listen("session/event", (event, extra) => bridge.handleSessionEvent(event, extra));
  listen("agent/pre-step", (input) => bridge.handlePreStep(input));
  listen("agent/request-error", (input) => bridge.handleRequestError(input));
  listen("tool/call", (tool) => bridge.toolStart(tool));
  listen("tools/result", (tool) => bridge.toolEnd(tool));
  listen("tool/result", (tool) => bridge.toolEnd(tool));
  // Backward-compatible listeners kept from the first thin plugin version.
  listen("session/start", (session) => bridge.sessionStart(session));
  listen("user/prompt", (input) => bridge.promptSubmit(input));
  listen("tool/before", (tool) => bridge.toolStart(tool));
  listen("tool/after", (tool) => bridge.toolEnd(tool));
  listen("session/stop", (session) => bridge.sessionStop(session));
  listen("session/error", (session) => bridge.sessionError(session));
  listen("account/balance", (balance) => bridge.reportQuota({ ...balance, kind: "balance" }));
  listen("account/quota", (quota) => bridge.reportQuota({ ...quota, kind: "quota" }));
  listen("account/usage", (usage) => bridge.reportQuota({ ...usage, kind: usage && usage.kind === "balance" ? "balance" : "quota" }));
}

module.exports = {
  name: "pawchan",
  PAWCHAN_DSH_PLUGIN_MARKER,
  createBridge,
  apply,
  toolState,
};
