---
name: pawchan-harness-adapter
description: >-
  Develop, calibrate, or troubleshoot PawChan's multi-harness bridge, native
  pawchan-hook CLI, host installers, approval broker, quota telemetry, persona
  auto-switch, or DSH thin plugin. Use when touching src-tauri/src/harness/,
  src-tauri/src/bin/pawchan-hook.rs, integrations/dsh-plugin-pawchan/, or
  src/features/harness/. Do not use for unrelated chat LLM providers or UI-only styling.
---

# PawChan Multi-Harness Bridge & Hook Adapter

Runbook for extending and calibrating PawChan's local Harness bridge without ever
blocking a host AI tool or polluting real user configurations.

## Architecture Map

- **Loopback HTTP/WS server**: `src-tauri/src/harness/server.rs`, `runtime.rs`
  (`127.0.0.1:<port>`, atomic `runtime.json` with port, 32-byte Bearer token, PID).
- **Protocol & state**: `protocol.rs`, `state.rs`, `events.rs`, `approval.rs`,
  `quota.rs`, `persona.rs`.
- **Host installers & configs**: `installer.rs`, `claude_code.rs`, `antigravity.rs`.
- **Native CLI**: `src-tauri/src/bin/pawchan-hook.rs` (`claude`, `hook --harness`,
  `event`, `approval`, `install-claude`, `uninstall-claude`).
- **DeepSeek Harness thin plugin**: `integrations/dsh-plugin-pawchan/` (embedded
  via `include_str!` in `installer.rs`, tested with `node --test`).
- **Frontend UI & state**: `src/features/harness/` (`harness-state.ts`,
  `quota.ts`, `HarnessStatusPill.tsx`, `HarnessBubbleCards.tsx`,
  `HarnessQuotaRing.tsx`).

## Hard Invariants (Never Violate)

1. **Host Priority / Fail-Open Iron Law**:
   - `pawchan-hook` must exit `0` with **empty stdout** within `<200ms` whenever
     PawChan is offline, `runtime.json` is missing/corrupt, connection is refused,
     or a non-blocking request errors.
   - Keep `CONNECT_BUDGET <= 80ms` and `EVENT_BUDGET <= 150ms` in
     `pawchan-hook.rs`; wrap `run()` in `catch_unwind` returning `0`.
   - On approval timeout or disconnect, **never** emit a synthetic allow/deny —
     exit `0` silently so the host falls back to its native permission prompt.
2. **Zero-Pollution Config Merging & Rollback**:
   - Every installer mutation must write a timestamped backup under
     `PawChan/backups/` and write atomically.
   - Only add/remove PawChan-owned entries:
     - Claude Code: `~/.claude/settings.json` (merge/strip only PawChan hook entries).
     - Codex: `~/.codex/hooks.json`; inspect `~/.codex/config.toml` **read-only**
       and surface a gentle warning if `[features] hooks = false` — never rewrite it.
     - Antigravity: `~/.gemini/config/hooks.json` under top-level `"pawchan"` block
       only (`SessionStart`/`PreInvocation`/`PostInvocation`/`Stop` flat arrays;
       `PreToolUse`/`PostToolUse` `matcher: "*"` groups); optional approval guard
       persisted in `app_data/harness/antigravity.json` (default `false`), emitting
       strict protojson `{"decision":"allow"}` or `{"decision":"deny","reason":"..."}`.
     - DSH: `~/.dsh/plugins/pawchan/` with marker `pawchan-dsh-plugin`; uninstall
       refuses directories missing the marker.
3. **Never Touch Real User Configs During Development or Tests**:
   - Always override paths via `PAWCHAN_*` env vars (`PAWCHAN_HOOK_EXE`,
     `PAWCHAN_CODEX_CONFIG`, etc.) or temporary directories, and set
     `CLAUDE_CONFIG_DIR` to one as well.
   - Test with simulated hosts and constructed hook payloads only. Never use the
     user's accounts, logins or quota, above all Claude and Antigravity
     (`AGENTS.md` section 4, rule 9).
4. **Persona Auto-Switch vs User Lock**:
   - User lock (`harness/persona.json` → `locked_character_id`) always beats auto
     switching; same `model_name` must not repeatedly override a manual switch.
   - Auto-switch debounces (`900ms`), serializes via `apply_lock`, and switches
     through the backend activation owner (never mutating frontend-only state).
5. **Quota Telemetry**:
   - `GET/POST /v1/harness/quota` requires Bearer auth, keys by `(harness, provider)`,
     expires after 15 minutes TTL, and defaults invalid/empty `updated_at` to `Utc::now()`.

## Workflow: Adding or Calibrating a Harness Adapter

1. **Check protocol mapping first**:
   - Update `HarnessKind`, payload normalization, and tool-to-state mapping in
     `src-tauri/src/harness/protocol.rs` (keep parsers pure for unit testing).
   - Map real host field names carefully (camelCase vs snake_case, nested `toolCall`,
     error termination reasons). Mark unverified real-host schemas explicitly as
     "未实测" with the reason and the constructed-payload check performed; do not
     start a logged-in host to check them.
2. **Keep `pawchan-hook` fast and minimal**:
   - Do not pull heavy crates or async runtimes into `pawchan-hook.rs` (it uses
     std `TcpStream` intentionally for `<5ms` cold start).
   - Remember `npm run tauri:dev` runs `cargo build --bin pawchan-hook` first.
3. **Update installer + uninstall symmetry**:
   - Every install path must have a verified round-trip uninstall test proving
     pre-existing user entries remain intact and zero PawChan entries remain.
4. **Sync frontend & locales**:
   - If adding user-visible labels/warnings/controls in `src/features/harness/`,
     update all 6 locale catalogs in `src/ui/locales/` (`en`, `zh`, `zh-TW`, `ja`,
     `ko`, `ru`).

## Verification Checklist

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib harness::
cargo test --manifest-path src-tauri/Cargo.toml --test pawchan_hook
cargo clippy --manifest-path src-tauri/Cargo.toml --lib --bin pawchan-hook -- -D warnings
node --test integrations/dsh-plugin-pawchan/index.test.cjs
npx vitest run src/features/harness/
npm run check:ipc
```

Note: on Windows, `pawchan_hook` timing tests serialize subprocesses and retry up to
3 times for OS scheduling jitter while strictly requiring exit `0` + empty stdout
every run. Real hosts are never run with the user's accounts, so list each host
payload that remains `未实测` in the report, with the reason and the
constructed-payload check performed.
