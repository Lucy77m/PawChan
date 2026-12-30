---
name: pawchan-upstream-and-compliance
description: >-
  Audit MIT license and asset compliance, evaluate or cherry-pick upstream
  chyinan/Kokoro-Engine changes, verify PawChan module isolation, check git/CI
  hygiene, manage target disk usage, or close out a milestone plan. Use before
  adding dependencies, syncing from upstream, preparing commits/PRs, or archiving
  plans/CURRENT.md. Never use to run unauthorized git push, tags, or releases.
---

# PawChan Upstream Sync, MIT Compliance & Milestone Hygiene

Keeps PawChan 100% MIT-clean, easy to rebase/cherry-pick from `upstream`
(`chyinan/Kokoro-Engine`), and aligned with CI and repo guardrails.

## 1. MIT License & Asset Compliance Audit

Run this checklist whenever adding dependencies, borrowing code/patterns, or
preparing a milestone commit:

- **Root notices intact**:
  - `LICENSE` retains MIT license and upstream `chyinan` copyright.
  - `THIRD_PARTY_NOTICES.md` attributes any borrowed MIT designs/code (e.g.,
    `ChanceYu/CoPet`, `meet447/Meuxe`, `lokicorvus/crosspet`).
- **Zero copyleft contamination**:
  - Inspect `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, and
    `src-tauri/Cargo.lock` for `AGPL` / `GPL` licenses (never allow
    `banana-live2d-player` or similar).
- **Zero prohibited files staged**:
  - No `public/live2dcubismcore.min.js` or Cubism Core binaries.
  - No community `CC BY-NC-SA` / no-redistribution character models.
  - No `.db` / `.db-wal` / `.db-shm`, `.env`, API keys, tokens, or personal
    paths/screenshots from user profiles.

## 2. Upstream Mergeability (`upstream` = `chyinan/Kokoro-Engine`)

- **Isolation rule**: Keep PawChan features in dedicated modules
  (`src-tauri/src/harness/`, `src-tauri/src/bin/pawchan-hook.rs`,
  `src/features/{harness,community}/`, `integrations/dsh-plugin-pawchan/`,
  `.agents/skills/`, `docs/pawchan/`, `plans/`). Touch upstream files only at
  minimal seams (registration, entrypoints, branding).
- **Safe upstream inspection & cherry-pick workflow**:
  1. Never modify or overwrite the `upstream` remote URL.
  2. Read-only inspection first:
     ```powershell
     git fetch upstream
     git log --oneline HEAD..upstream/main
     ```
  3. Cherry-pick targeted upstream fixes onto a clean working tree, resolving
     conflicts in favor of PawChan's seams and contracts (`src-tauri/src/ipc.rs`,
     `src/lib/kokoro-bridge.ts`, `plans/SPEC.md`).
  4. Re-run `npm run check:ipc`, `npm test`, `npm run build`, and Rust tests/clippy
     after any upstream sync.
- PawChan's own version (`Cargo.toml`, `package.json`, `tauri.conf.json`) is
  independent of upstream. Content compatibility uses `engine_version()` in
  `src-tauri/src/commands/registry.rs`; raise it when a sync moves to a newer
  upstream engine, and keep PawChan's version when upstream bumps its own.

## 3. Git, CI & Milestone Closeout Guardrails

- **Hard stop on remote writes**: **Never** run `git push`, `git tag`, create a
  GitHub Release, or run upstream `/tauri-release` scripts unless the user
  explicitly authorizes that exact action.
- **Commit format**: English Conventional Commits (`feat(harness): ...`,
  `fix(pet): ...`, `chore(skills): ...`).
- **CI sentinel hook parity**: Never strip executable mode (`100755`) from
  `.githooks/post-checkout` or `.githooks/post-merge` (verified in
  `.github/workflows/ci.yml`).
- **Storage hygiene**: If `src-tauri/target` grows large, inspect safely first:
  ```powershell
  npm run storage:doctor
  npm run prune:target:dry
  ```
- **Plans directory rule**:
  - `plans/` top level may contain **only** `SPEC.md` and `CURRENT.md`.
  - When a milestone closes or a plan is replaced, archive via the workbench
    script (with user authorization if replacing active work):
    ```powershell
    pwsh.exe -NoProfile -File D:\agent-workbench\scripts\archive-plan.ps1 -ProjectPath "D:\PawChan" -ResetCurrent
    ```

## Pre-Commit Verification Suite

```powershell
git diff --check
git status --short
npm run check:ipc
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo test --manifest-path src-tauri/Cargo.toml --test pawchan_hook
cargo clippy --manifest-path src-tauri/Cargo.toml --lib --bin pawchan-hook -- -D warnings -A clippy::double_must_use
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
```
