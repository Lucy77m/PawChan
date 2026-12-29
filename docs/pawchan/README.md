# PawChan 魔改规划文档索引

本目录存放 **PawChan** 基于 [chyinan/Kokoro-Engine](https://github.com/chyinan/Kokoro-Engine)（MIT）进行深度魔改的完整设计文档，避免污染上游 `docs/` 目录，方便后续同步上游更新。

## 文档导航

1. **[modding-architecture.md](modding-architecture.md)** — **核心底座解剖图**：逐模块盘点 `Kokoro-Engine` 现有代码（保留 / 扩展 / 新增 / 可选裁剪）以及 Rust vs React 职责边界。
2. **[meuxe-copet-blueprint.md](meuxe-copet-blueprint.md)** — **三家取经蓝图**：精确拆解从 [ChanceYu/CoPet](https://github.com/ChanceYu/CoPet)（MIT）、[meet447/Meuxe](https://github.com/meet447/Meuxe)（MIT）与 [lokicorvus/crosspet](https://github.com/lokicorvus/crosspet)（代码 MIT）分别吸收哪些设计、如何落地到 PawChan 及 MIT 署名规范。
3. **[harness-and-stage-spec.md](harness-and-stage-spec.md)** — **两大核心增量规范**：
   - Rust 多 Harness 桥接引擎（DSH Cordis 插件、Claude Code 阻塞审批、Codex、Antigravity、`<5ms` `pawchan-hook` CLI、额度环）；
   - 开放 AI 娘角色包、自动变身路由与纯净室 MIT **LangCore 2D** 渲染器设计。
4. **[roadmap.md](roadmap.md)** — **分阶段里程碑（M1 → M4）与 GitHub 开源出圈策略**（含 Phase 2 重 B `agent-desktop` MCP 预设与原 FEIXUE 工坊/记忆天气移植路线）。

## 上游与前身关系

- **代码底座**：`chyinan/Kokoro-Engine`（MIT，远端 `upstream`）
- **精神前身**：`Lucy77m/FEIXUE`（MIT，已归档，提供桌边工坊、记忆天气、梦境碎片等情绪设计灵感）
