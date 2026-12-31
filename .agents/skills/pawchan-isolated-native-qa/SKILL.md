---
name: pawchan-isolated-native-qa
description: >-
  Run isolated native Windows Tauri GUI acceptance for PawChan with simulated
  Harness hosts and agents only, without touching real user app data, Harness
  configs or accounts.
  Use when verifying PetWindow, BubbleWindow, VRM rendering, Harness approval
  popups, quota ring, persona auto-switch, idle power saving, or community import
  in a real desktop window. Do not use for pure unit tests or web-only browser pages.
---

# PawChan Isolated Native GUI Verification (Simulated Hosts Only)

PawChan follows **Real-Device Evidence First**: unit tests and builds prove code
is *written* ("写完"), while isolated real-window verification proves window and
rendering behavior is *done* ("完成"). Harness hosts are always simulated, so
real-host behavior stays `未实测` (list each item with object, reason, and
substitute verification).

## Mandatory Isolation Guardrails

Before launching the desktop app for testing:

0. **Never test with the user's accounts** (`AGENTS.md` section 4, rule 9):
   - Do not use any account, login or quota of the user, **above all Claude and
     Antigravity**. Do not start a real Claude Code, Codex, Antigravity, OpenCode
     or DSH host or ACP agent, and never copy its credentials into an isolated
     directory.
   - Simulate instead: pipe constructed payloads into `pawchan-hook`, and use a
     scripted ACP agent (see `AGENT` in `src-tauri/src/acp/provider/tests.rs`).
   - Do not propose a real-account run. List what this cannot cover under `未实测`
     with the object, reason, and substitute verification performed.
1. **Never touch real user directories**:
   - `%APPDATA%/io.github.lucy77m.pawchan` → isolate with `KOKORO_TEST_DATA_ROOT=<temp-dir>`.
   - Real Edge/WebView2 profile → isolate with `WEBVIEW2_USER_DATA_FOLDER=<temp-dir>`.
   - Real `~/.claude`, `~/.codex`, `~/.gemini/config/hooks.json`, `~/.dsh` →
     isolate with `CLAUDE_CONFIG_DIR=<temp-dir>` and `PAWCHAN_*` overrides.
   - Set `KOKORO_TEST_DATA_ROOT` for `cargo test` too: upstream tests write to the
     real profile without it.
2. **Pre/post snapshot check**:
   - Record file hashes or existence snapshots of the user's real host config paths
     before and after the run and assert they are unchanged.
3. **Cubism Core rule**:
   - Do **not** download or fabricate `public/live2dcubismcore.min.js`.
   - When no licensed Cubism Core is present locally, launch with `--mode steam`
     and `KOKORO_STEAM_NO_LIVE2D=1` to verify with the built-in MIT VRM model
     (Tsumugi).

## Standard Windows Isolated Launch Recipe

Follow the proven pattern from `scripts/run-chat-lifecycle-native.ps1`:

1. **Prepare isolated directories** under a timestamped temp folder (or
   gitignored `output/playwright/...`):
   - `KOKORO_TEST_DATA_ROOT = <run-dir>/data`
   - `WEBVIEW2_USER_DATA_FOLDER = $env:TEMP/pawchan-qa-<timestamp>`
   - `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=19333"`
2. **Seed EULA acceptance** (only when testing post-onboarding startup; test EULA
   consent/refusal separately when verifying onboarding):
   - Read `src-tauri/resources/EULA.txt`, normalize `\r\n` to `\n`, compute
     lowercase SHA-256, and write `<data>/io.github.lucy77m.pawchan/license-acceptance.json`:
     `{"sha256":"<digest>","accepted_at":1,"app_version":"fixture"}`.
3. **Build binaries cleanly**:
   - Build both `pawchan-hook` and the desktop app (`npm run build:hook` and
     `cargo build --manifest-path src-tauri/Cargo.toml`, or use existing runner
     scripts).
   - Point `PAWCHAN_HOOK_EXE` to the freshly built `pawchan-hook.exe`, and set
     `PAWCHAN_RUNTIME_FILE=<data>/io.github.lucy77m.pawchan/harness/runtime.json` when piping
     simulated hook payloads into it.
4. **Drive and inspect via WebView2 CDP**:
   - Connect to `http://127.0.0.1:19333` (Playwright `connectOverCDP` or CDP
     inspector) to inspect `main`, `pet`, and `bubble` window targets, capture
     screenshots, verify canvas dimensions/rendering, trigger UI clicks (e.g.,
     Allow/Deny approval buttons, right-click menu lock toggle), and check console
     errors.
5. **Clean up reliably**:
   - Only terminate PIDs explicitly recorded by your run (never kill arbitrary
     processes by name alone).
   - Confirm no stray listeners remain on ports `1420` or `19333`.

## Existing Native Scripts

- Chat lifecycle & persistence native suite (reference fixture):
  `scripts/run-chat-lifecycle-native.ps1` (run via `pwsh.exe -NoProfile -File ...`).
- Windows PowerShell note: for multi-line logic, quotes, or UTF-8 Chinese text,
  write a `.ps1` file under a scratch/temp path and run via
  `pwsh.exe -NoProfile -File <script.ps1>`.

## Evidence & Reporting Standard

When summarizing QA results, always separate:

1. **Automated checks**: exact commands run + pass/fail counts.
2. **Real native window evidence (simulated hosts)**: target binary/commit, isolated
   data root used, observed window behavior, artifact/report path, and confirmation
   that real user configs were untouched.
3. **Unverified items (`未实测`)**: always list real hosts and agents (Claude Code,
   Codex, Antigravity, DSH, OpenCode), plus macOS/Linux, Live2D with Core, and any
   GUI path not exercised in this run; for each item give the object, reason, and
   substitute verification performed. Never present a simulated host as real-host
   proof.
