# Third-Party Notices & Attributions

PawChan is built upon and inspired by the following open-source projects. All original copyrights and licenses remain intact.

## Upstream Codebase

- **[Kokoro Engine](https://github.com/chyinan/Kokoro-Engine)** — Copyright (c) 2026 chyinan, licensed under the **MIT License** (see root [LICENSE](LICENSE)).

## Predecessor Project

- **[FEIXUE (绯雪)](https://github.com/Lucy77m/FEIXUE)** — Copyright (c) 2026 Lucy77m, licensed under the **MIT License** (archived Python/PySide6 predecessor). The workshop shelf, revisit scheduling, memory weather and dream fragments in `src-tauri/src/workshop/` and `src/features/workshop/` are adapted from it.

## Architectural & Design References (MIT)

Any code adapted from the following MIT-licensed repositories retains its full original notices here and in file headers:

- **[ChanceYu/CoPet](https://github.com/ChanceYu/CoPet)** — MIT License (inspiration for Rust local runtime server, multi-harness hook adapters, and safe hook backup/rollback).
- **[meet447/Meuxe](https://github.com/meet447/Meuxe)** — MIT License (inspiration for ACP CLI agent client, layered Markdown persona/memory files, cause-based emotions, and calm companion UI design language).
- **[lokicorvus/crosspet](https://github.com/lokicorvus/crosspet)** — Code under MIT License (reference for DeepSeek Harness Cordis plugin patterns and model-name routing; third-party `CC BY-NC-SA 4.0` character art is **not** included).

## Bundled Character Assets

- **DeepSeek娘** (`characters/deepseek/`) — community fan character based on the DeepSeek design by **上善无形 / 上善** and **ZipZipPipe**; layered LangCore adaptation from `Misakago/langcore-live2d-studio` (`cab0c98`). Artwork, layered PNG parts, portrait and rig data are licensed under **CC BY-NC-SA 4.0** and excluded from the repository's MIT license. See `characters/deepseek/LICENSE.md` for full attribution and terms.

## Interoperability (no code or assets included)

- **LangCore 2D packs** — `src/features/langcore/` is an independent MIT implementation that reads the public `rig.json` + `parts/` data layout. It contains no code from `langcore-live2d-studio` (AGPL-3.0) and ships none of its artwork.
- **[agent-desktop](https://github.com/vercel-labs/agent-desktop)** (Apache-2.0) — optional external MCP server that the user installs separately; PawChan only writes its launch configuration on request.
