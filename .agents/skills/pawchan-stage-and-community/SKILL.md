---
name: pawchan-stage-and-community
description: >-
  Work on PawChan's avatar rendering stage (Three.js VRM, Pixi Live2D, future
  clean-room MIT LangCore 2D), PetWindow/BubbleWindow power-saving loops,
  community AI companion import wizard, character registry/manifests, and
  6-locale UI copy parity. Use when touching src/features/{avatar,vrm,live2d,pet,community}/,
  src/windows/{PetWindow,BubbleWindow}.tsx, src/ui/locales/,
  src-tauri/src/{vrm,live2d,pet_power.rs,community_import.rs,registry,license_acceptance.rs}.
  Do not use for backend Harness protocol or chat LLM logic.
---

# PawChan Stage, Power Saving, Community Import & Locales

Adapted from community Three.js / WebGL and frontend asset-pipeline skills,
de-conflicted for PawChan's vanilla Three.js + Pixi v6 + Tauri 2 three-window
architecture and strict MIT/asset-compliance rules.

## Anti-Patterns to Reject (Conflicts with Generic WebGL / React Skills)

- **Do NOT add React Three Fiber (`@react-three/fiber` / `drei`)**: VRM runs on
  vanilla `three` + `@pixiv/three-vrm` in `src/features/vrm/`; Live2D runs on
  Pixi v6 (`pixi-live2d-display`) in `src/features/live2d/`.
- **Do NOT install AGPL/GPL renderers**: specifically never add
  `banana-live2d-player`. Future M4 LangCore 2D (`src/features/langcore/`) must
  be a clean-room MIT TypeScript + WebGL2 implementation.
- **Do NOT commit proprietary or non-commercial assets**: never commit
  `public/live2dcubismcore.min.js` or community `CC BY-NC-SA` / no-redistribution
  AI-girl models into this repository.
- **Do NOT hardcode UI strings in TSX**: all user-facing copy belongs in all 6
  locale files (`src/ui/locales/{en,zh,zh-TW,ja,ko,ru}.json`).

## Stage & Adaptive Power-Saving Rules

1. **Three-window separation**:
   - `MainWindow` (console/settings), `PetWindow` (transparent always-on-top
     avatar + status pill + quota ring), `BubbleWindow` (status/approval cards).
   - Keep heavy animation/render loops out of React render cycles; dispose WebGL
     geometries, textures, materials, tickers, and listeners cleanly on model
     switch or unmount.
2. **Adaptive power saving (`src-tauri/src/pet_power.rs` + `PetWindow`)**:
   - Pure state machine in `pet_power.rs` + minimal OS probe (`GetSystemPowerStatus`
     / `SHQueryUserNotificationState` on Windows, safe fallback on macOS/Linux).
   - Idle FPS throttling, battery mode, and fullscreen `PauseAndHide` must never
     corrupt `PetConfig.enabled` and must restore smooth responsiveness immediately
     on user interaction or active Harness events.

## Community Import & Registry Security Rules

When touching `src-tauri/src/community_import.rs`, `src-tauri/src/registry/`,
`src-tauri/src/license_acceptance.rs`, or `src/features/community/`:

1. **Two-phase staged import**:
   - Phase 1 (preview/stage): validate format (`.vrm` / `.zip`), enforce byte
     limits (`MAX_MODEL_BYTES`, `MAX_CHARACTER_ARCHIVE_BYTES`), verify archive
     containment and reject path traversal / symlinks / reparse points, extract
     author/license/redistribution metadata and `terms_sha256`.
   - Write **nothing** to the VRM library or character catalog before explicit
     user acceptance of the previewed terms.
   - Phase 2 (confirm): verify `staged_token` + `terms_sha256`, record receipt
     in `community-license-receipts.json`, persist attribution permanently on the
     character card.
2. **Official vs community isolation & data lifecycle**:
   - Keep official and community sources strictly separated.
   - Preserve `harness_matchers` in character manifest → `runtime_profile_json`
     and across 3-way template merges (`characters/merge.rs`).
   - Uninstalling a content package preserves user character instances, chats,
     memories, and settings.
   - Deleting a character instance requires explicit UI confirmation and cascades
     cleanly across owned tables (`CHARACTER_OWNED_TABLES`).

## 6-Locale Parity Rules

Whenever adding or editing any string in `src/ui/locales/`:
- Update all 6 files: `en.json`, `zh.json`, `zh-TW.json`, `ja.json`, `ko.json`, `ru.json`.
- Keep the publisher's prescribed Live2D application credit text intact (enforced
  by `src/ui/locales/locale-key-parity.test.ts`).

## Verification Checklist

```powershell
npx vitest run src/ui/locales/locale-key-parity.test.ts
npx vitest run src/features/community/ src/features/pet/ src/features/vrm/ src/features/live2d/
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --lib community_import
cargo test --manifest-path src-tauri/Cargo.toml --lib pet_power
npm run check:ipc
```
