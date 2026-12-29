---
name: pawchan-tauri-ipc
description: >-
  Add, modify, or debug Tauri 2 Rust commands, typed events, tauri-specta bindings,
  window capabilities, and backend state ownership in PawChan. Use whenever touching
  src-tauri/src/ipc.rs, src-tauri/src/commands/, src-tauri/src/ipc/,
  src-tauri/capabilities/, src/lib/kokoro-bridge.ts, or Rust/React IPC boundaries.
  Do not use for standalone Harness HTTP/WS endpoints or generic React layout tweaks.
---

# PawChan Tauri 2 IPC & Backend State Ownership

Adapted from community Tauri v2 and async Rust patterns, rewritten to enforce
PawChan / Kokoro-Engine's strict `tauri-specta` contract, 53-bit wire guard,
and backend ownership model.

## Non-Negotiable Rules (Conflicts with Generic Tauri Guides)

1. **Never call raw Tauri transport directly in `src/`**:
   - Do **not** import `invoke` from `@tauri-apps/api/core` or `listen`/`emit` from
     `@tauri-apps/api/event` in non-test frontend files.
   - `scripts/check-ipc-contract.mjs` fails CI if any file outside
     `src/lib/generated/ipc.ts` bypasses generated bindings.
   - All frontend IPC calls must go through `src/lib/kokoro-bridge.ts` (wrapping
     `src/lib/generated/ipc.ts`).
2. **Preserve the 53-bit JS safe integer guard**:
   - `src-tauri/src/ipc/wire.rs` rejects integers outside `-(2^53 - 1) .. (2^53 - 1)`
     on both input validation and guarded `Response<T>` / `emit`.
   - For new full-range 64-bit identifiers, use a decimal `String` DTO instead of
     `i64`/`u64`.
   - Remember `f64` fields in Rust Specta types can surface as `number | null` in
     generated TS — normalize explicitly on the frontend.
3. **Respect backend state ownership & lock ordering**:
   - Never bypass `ActivationCoordinator` (`prepare`/`apply`/`commit`) to mutate
     active character state; deprecated partial setters (`set_persona`,
     `set_character_name`, `set_active_character_id`, `set_response_language`)
     exist only as error-returning compatibility stubs.
   - Lock order: `activation` → `desktop selection` → `SQL / memory_commit / TTS requests`.
   - **Never** hold `std::sync::Mutex` or activation/selection/SQL locks across
     `.await`, LLM calls, downloads, tools, or TTS synthesis.
   - Backend-initiated character switches broadcast `character-runtime-committed`;
     frontend listeners must deduplicate by revision to prevent feedback loops.
4. **Cross-platform Rust hygiene**:
   - Use `std::path::PathBuf` and Tauri v2 `app.path()`; never hardcode drive
     letters, `/Users/...`, or `\\` separators.
   - Isolate OS APIs (e.g., Win32 power/fullscreen probes) under
     `#[cfg(target_os = "...")]` with clean non-Windows fallbacks.
   - Do not assume `HOME` / `USERPROFILE` is set; never apply Unix `chmod` on Windows.

## Workflow: Adding or Updating a Command / Event

1. **Keep command modules thin**:
   - Put long-lived logic, state machines, and pure reducers/parsers in domain
     modules (e.g., `src-tauri/src/harness/`, `src-tauri/src/pet_power.rs`,
     `src-tauri/src/community_import.rs`); keep `src-tauri/src/commands/` as thin
     IPC adapters returning `Result<T, String>` or `KokoroResult<T>`.
2. **Register in the shared Specta builder**:
   - Commands: annotate with `#[tauri::command]` + `#[specta::specta]` and add to
     `collect_commands![...]` in `src-tauri/src/ipc.rs`.
   - Events: declare with `event!` / `signal!` in `src-tauri/src/ipc/events.rs`
     and register in `src-tauri/src/ipc.rs`.
   - Keep `tauri-specta = "=2.0.0-rc.29"`, `specta = "=2.0.0-rc.28"`, and
     `specta-typescript = "=0.0.15"` pinned — do not bump casually.
3. **Check three-window capabilities**:
   - Verify permissions in `src-tauri/capabilities/default.json` (main),
     `src-tauri/capabilities/pet.json` (`pet`), and
     `src-tauri/capabilities/bubble.json` (`bubble`) whenever adding window/event/plugin
     actions. Keep `pet` and `bubble` least-privileged.
4. **Regenerate bindings & wire `kokoro-bridge.ts`**:
   - Run `npm run generate:ipc` to update `src/lib/generated/ipc.ts`.
   - Expose typed wrapper functions/listeners in `src/lib/kokoro-bridge.ts`.
5. **Update tests**:
   - Add Rust unit tests (and `src-tauri/src/ipc/tests.rs` coverage for new wire
     edge cases such as `Option<Option<T>>` / absent vs `null`).
   - Add colocated frontend Vitest tests (`*.test.ts(x)`).

## Verification Checklist

Run in order (in Git Bash on Windows, set `RUSTUP_HOME=D:/Tools/Rust/rustup` and
`CARGO_HOME=D:/Tools/Rust/cargo` if needed; `pwsh.exe` is preferred):

```powershell
npm run check:ipc
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml --lib ipc::tests::
cargo clippy --manifest-path src-tauri/Cargo.toml --lib -- -D warnings -A clippy::double_must_use
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
```
