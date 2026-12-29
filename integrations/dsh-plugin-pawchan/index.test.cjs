"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const http = require("node:http");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const plugin = require("./index.js");

function startCapture() {
  const requests = [];
  const server = http.createServer((request, response) => {
    let raw = "";
    request.on("data", (chunk) => { raw += chunk; });
    request.on("end", () => {
      let body;
      try { body = JSON.parse(raw); } catch { body = raw; }
      requests.push({ path: request.url, headers: request.headers, body });
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify({ ok: true }));
    });
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      resolve({ server, requests, port });
    });
  });
}

function createHost() {
  const listeners = new Map();
  return {
    listeners,
    on(name, handler) {
      if (!listeners.has(name)) listeners.set(name, []);
      listeners.get(name).push(handler);
    },
    emit(name, ...args) {
      const handlers = listeners.get(name) || [];
      return Promise.all(handlers.map((handler) => handler(...args)));
    },
  };
}

async function waitForRequests(requests, count, timeoutMs = 2000) {
  const deadline = Date.now() + timeoutMs;
  while (requests.length < count) {
    if (Date.now() > deadline) {
      throw new Error(`expected ${count} request(s), saw ${requests.length}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
  return requests.slice();
}

let capture;
let directory;
let runtimeFile;
let previousRuntimeFile;

test.beforeEach(async () => {
  capture = await startCapture();
  directory = fs.mkdtempSync(path.join(os.tmpdir(), "pawchan-dsh-test-"));
  runtimeFile = path.join(directory, "runtime.json");
  fs.writeFileSync(runtimeFile, JSON.stringify({
    protocol_version: 1,
    port: capture.port,
    token: "test-token",
    pid: process.pid,
  }));
  previousRuntimeFile = process.env.PAWCHAN_RUNTIME_FILE;
  process.env.PAWCHAN_RUNTIME_FILE = runtimeFile;
});

test.afterEach(async () => {
  if (previousRuntimeFile === undefined) delete process.env.PAWCHAN_RUNTIME_FILE;
  else process.env.PAWCHAN_RUNTIME_FILE = previousRuntimeFile;
  await new Promise((resolve) => capture.server.close(resolve));
  fs.rmSync(directory, { recursive: true, force: true });
});

test("registers native cordis events and backward-compatible listeners", () => {
  const host = createHost();
  plugin.apply(host, {});
  for (const name of [
    "session/event",
    "agent/pre-step",
    "agent/request-error",
    "tool/call",
    "tool/result",
    "tools/result",
    "session/start",
    "user/prompt",
    "tool/before",
    "tool/after",
    "session/stop",
    "session/error",
    "account/balance",
    "account/quota",
    "account/usage",
  ]) {
    assert.ok(host.listeners.has(name), `missing listener for ${name}`);
  }
  assert.equal(host.pawchan && typeof host.pawchan.reportQuota, "function");
  assert.equal(host.pawchan && typeof host.pawchan.handleSessionEvent, "function");
});

test("session/event tool/call forwards camelCase payload and PascalCase args", async () => {
  const host = createHost();
  plugin.apply(host, {});
  await host.emit("session/event", {
    sessionId: "dsh-1",
    modelName: "deepseek-v4-pro",
    event: {
      type: "tool/call",
      toolCall: { name: "run_command", args: { CommandLine: "npm test" } },
    },
  });
  const requests = await waitForRequests(capture.requests, 1);
  assert.equal(requests[0].path, "/v1/harness/events");
  assert.equal(requests[0].headers.authorization, "Bearer test-token");
  assert.deepEqual(requests[0].body, {
    harness: "deepseek-harness",
    session_id: "dsh-1",
    model_name: "deepseek-v4-pro",
    state: "running_tool",
    summary: "run_command: npm test",
    active_subagents: 0,
    timestamp: "",
  });
});

test("session/event maps turn, step, tool, compaction and error kinds", async () => {
  const host = createHost();
  plugin.apply(host, {});
  const events = [
    [{ type: "turn/start", prompt: "Refactor the bridge" }, "thinking", "Refactor the bridge"],
    [{ type: "step/start", stepName: "Plan" }, "thinking", "Plan"],
    [{ type: "tool/call", name: "edit_file", args: { Path: "src/main.rs" } }, "coding", "edit_file: src/main.rs"],
    [{ type: "tool/call", name: "read_file", args: { TargetFile: "README.md" } }, "reading", "read_file: README.md"],
    [{ type: "tool/call", name: "invoke_subagent", args: { query: "explore" } }, "subagent_juggle", "invoke_subagent: explore"],
    [{ type: "tool/result", name: "edit_file" }, "thinking", "Finished edit_file"],
    [{ type: "compaction/start" }, "compacting", "Compacting conversation"],
    [{ type: "compaction/end" }, "thinking", "Compaction finished"],
    [{ type: "step/end" }, "thinking", "Step finished"],
    [{ type: "turn/end" }, "done", "Turn completed"],
    [{ type: "error", error: { message: "quota exhausted" } }, "error", "quota exhausted"],
  ];
  for (const [event] of events) {
    await host.emit("session/event", { sessionId: "dsh-2", event });
  }
  const requests = await waitForRequests(capture.requests, events.length);
  events.forEach(([, expectedState, expectedSummary], index) => {
    assert.equal(requests[index].body.state, expectedState, `event ${JSON.stringify(events[index][0])}`);
    assert.equal(requests[index].body.summary, expectedSummary, `event ${JSON.stringify(events[index][0])}`);
    assert.equal(requests[index].body.session_id, "dsh-2");
  });
});

test("agent and tool lifecycle listeners map to pet states", async () => {
  const host = createHost();
  plugin.apply(host, {});
  await host.emit("agent/pre-step", { sessionId: "dsh-3", lastUserInput: "Add tests" });
  await host.emit("tool/call", { sessionId: "dsh-3", name: "apply_patch", args: { Path: "src/lib.rs" } });
  await host.emit("tools/result", { sessionId: "dsh-3", name: "apply_patch" });
  await host.emit("tool/result", { sessionId: "dsh-3", tool: { name: "read_file" } });
  await host.emit("agent/request-error", { sessionId: "dsh-3", error: { message: "rate limited" } });
  const requests = await waitForRequests(capture.requests, 5);
  assert.deepEqual(requests.map((request) => request.body.state), [
    "thinking",
    "coding",
    "thinking",
    "thinking",
    "error",
  ]);
  assert.equal(requests[0].body.summary, "Add tests");
  assert.equal(requests[1].body.summary, "apply_patch: src/lib.rs");
  assert.equal(requests[2].body.summary, "Finished apply_patch");
  assert.equal(requests[3].body.summary, "Finished read_file");
  assert.equal(requests[4].body.summary, "rate limited");
});

test("backward-compatible listeners and quota reporting keep working", async () => {
  const host = createHost();
  plugin.apply(host, {});
  await host.emit("session/start", { id: "dsh-old", model: "deepseek-chat" });
  await host.emit("user/prompt", { sessionId: "dsh-old", prompt: "Hello" });
  await host.emit("tool/before", { sessionId: "dsh-old", name: "task", target: "explore" });
  await host.emit("tool/after", { sessionId: "dsh-old", name: "task" });
  await host.emit("session/stop", { id: "dsh-old" });
  await host.emit("session/error", { id: "dsh-old", message: "boom" });
  await host.emit("account/balance", { provider: "deepseek", remaining: 42.5, unit: "CNY" });
  const requests = await waitForRequests(capture.requests, 7);
  assert.deepEqual(
    requests.slice(0, 6).map((request) => request.body.state),
    ["idle", "thinking", "subagent_juggle", "thinking", "done", "error"],
  );
  assert.equal(requests[2].body.summary, "task: explore");
  assert.equal(requests[2].body.active_subagents, 1);
  assert.equal(requests[5].body.summary, "boom");
  const quota = requests[6];
  assert.equal(quota.path, "/v1/harness/quota");
  assert.equal(quota.body.harness, "deepseek-harness");
  assert.equal(quota.body.kind, "balance");
  assert.equal(quota.body.remaining, 42.5);
  assert.equal(quota.body.provider, "deepseek");
});

test("missing runtime or malformed payloads fail open without throwing", async () => {
  const host = createHost();
  plugin.apply(host, {});
  process.env.PAWCHAN_RUNTIME_FILE = path.join(directory, "missing.json");
  await host.emit("session/event", null);
  await host.emit("session/event", { event: { type: "tool/call" } });
  await host.emit("agent/request-error", undefined);
  await host.emit("user/prompt", "plain string");
  assert.equal(capture.requests.length, 0);
  // Hosts without ctx.on still receive the bridge object.
  const bare = {};
  plugin.apply(bare, {});
  assert.equal(typeof bare.pawchan.handleSessionEvent, "function");
});
