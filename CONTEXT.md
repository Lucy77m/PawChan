# PawChan Context (Kokoro Engine Base)

PawChan is a Tauri v2 desktop AI companion and multi-harness visual bridge forked from Kokoro Engine (MIT).

## Domain Terms

### Upstream Kokoro Base
- Character: The active virtual persona, including name, persona prompt, Live2D/VRM model, cue mapping, memory, and conversation history.
- Chat Turn: One assistant response lifecycle from `chat-turn-start` through deltas, tool traces, text completion, translation, and `chat-turn-finish`.
- Turn Event: A Tauri event emitted by the backend during a Chat Turn.
- Tool Trace: User-visible metadata for a tool call, approval request, approval resolution, result, or error.
- MOD Action: A host action requested by a MOD UI through the `kokoro:mod-action` browser event.
- Runtime Setting: A frontend setting currently persisted through localStorage and sometimes mirrored to backend config.
- Provider Config: A backend persisted configuration for LLM, TTS, STT, Vision, ImageGen, Bot, Telegram, or tools.
- Memory: Character-scoped facts stored in SQLite with embedding, keyword retrieval, observability, and dreaming support.
- Dreaming: Background memory consolidation and proposal generation.
- Cue: A semantic Live2D/VRM action or expression that can be triggered by chat, tools, MODs, Harness events, or interaction events.

### PawChan Extensions
- Harness: An external AI coding tool or agent runtime (Claude Code, Codex, Antigravity, DeepSeek Harness `dsh`, etc.) that reports live session/tool activity and optional quota updates to PawChan's local `src-tauri/src/harness/` HTTP/WS bridge (`127.0.0.1` + Bearer token).
- Hook (`pawchan-hook`): The standalone native Rust CLI (`src-tauri/src/bin/pawchan-hook.rs`) invoked by host harness hook configs (plus `integrations/dsh-plugin-pawchan/` for DSH). Must fail-open silently with exit code `0` within `<200ms` when PawChan is offline, errors, or times out, never blocking the host tool.
- Approval: A blocking permission request forwarded from a supported host harness (e.g., Claude Code `PermissionRequest`, or opt-in Antigravity `PreToolUse` guard) through PawChan's oneshot approval broker to `BubbleWindow` for user Allow/Deny resolution; timeout or disconnect always fails open to the host's native prompt.
- Persona (Auto-Switch / Lock): Model-to-character routing (`harness/persona.rs`) using character manifest `harness_matchers` and optional `harness/model-map.json` with debounce and serialized activation owner switching (`character-runtime-committed`), governed by `harness/persona.json` so user manual lock always overrides automatic switching.
- Quota: Optional per-harness balance or usage telemetry ingested via `GET/POST /v1/harness/quota` (Bearer-authenticated, 15-minute TTL) and displayed on `PetWindow`'s hover/low-quota ring.

## Architecture Priorities

- Keep PawChan extensions in isolated modules (`src-tauri/src/harness/`, `src/features/{harness,community}/`, `integrations/dsh-plugin-pawchan/`) with minimal seams into upstream files so upstream fixes stay easy to merge.
- Keep host harnesses unblocked and untouched during development: enforce fail-open `<200ms` exit `0` in `pawchan-hook` and isolate local/E2E runs via `KOKORO_TEST_DATA_ROOT`, `PAWCHAN_*`, and `CLAUDE_CONFIG_DIR`.
- Keep frontend UI modules thin by moving event sequencing and persistence rules into deeper modules.
- Keep `kokoro-bridge.ts` as a typed IPC seam, but protect it with contract checks (`npm run check:ipc`).
- Keep backend command modules as IPC adapters. Long-lived behavior should live in domain modules behind smaller interfaces.
- Prefer pure reducer or parser modules for complex state transitions, because they are cheaper to test than Tauri or React integration.
