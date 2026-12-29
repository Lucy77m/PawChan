# PawChan 冻结规范与禁忌（SPEC）

> 本文件只写极少变动的核心边界；方案确认后保持精简，不写入阶段性流水账。

## 目标与受众水准

- **项目名称**：**PawChan**（基于 **[chyinan/Kokoro-Engine](https://github.com/chyinan/Kokoro-Engine)** 深度魔改；前身独立项目 [FEIXUE](https://github.com/Lucy77m/FEIXUE) 归档并致谢）。
- **开源协议**：顺应上游延续 **MIT License**（完整保留 `LICENSE` 中上游 `chyinan` 版权，借鉴 `ChanceYu/CoPet`、`meet447/Meuxe` 等 MIT 项目时在 `THIRD_PARTY_NOTICES.md` 规范署名）。
- **给谁用**：
  1. 同时使用多个 AI Harness（DeepSeek Harness `dsh`、Claude Code、Codex、Antigravity、OpenClaw、Hermes、Cursor、OpenCode）的全球开发者；
  2. 喜欢 AI 娘二创（大肥鱼、GPT 龙娘、Gemini 猫猫、Claude 娘等）并希望用统一 Live2D / VRM / LangCore 2D 舞台陪伴开发、审批任务、对话与记录记忆的创作者与玩家。
- **核心定位（三合一魔改目标）**：
  - **底座（Kokoro-Engine）**：现成 Live2D + VRM + 口型 + `rmcp` MCP 客户端 + 看屏 `vision` + TTS/STT + 角色/模组市场 + Tauri 2 三窗体；
  - **借鉴 CoPet（MIT）**：Rust 本地 `runtime_server` + `<5ms` 原生 `pawchan-hook` CLI + 多 Harness 自动探测与安全备份安装器 + 悬浮审批与额度环 + AI 娘自动变身；
  - **借鉴 Meuxe（MIT）**：ACP（Agent Client Protocol）直连本地 Coding Agent 当大脑 + 可读 Markdown 人格/记忆（`soul.md` / `PARTNER.md` 同步）+ 克制精致的桌宠 UI 设计语言与有因情绪。

## 唯一黄金样板（M1 最小垂直切片）

- **已验收样板路径**：`2026-12-29 隔离原生 Windows 实机验收通过：src-tauri/src/harness/ + src-tauri/src/bin/pawchan-hook.rs + src/features/harness/ 驱动 PetWindow（内置 VRM Tsumugi）与 BubbleWindow，接收真实 Claude Code 2.1.358 Hook 事件并完成 Allow/Deny 浮窗审批回写`
- **黄金样板定义**：
  1. 本机装齐 Rust 后，未魔改前的 `Kokoro-Engine` 底座在 Windows 上跑绿 `npm run check:ipc`、`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml` 与 `npm run tauri dev`，确认 `PetWindow` 透明置顶与 VRM/Live2D 渲染基线可用；
  2. 在 `src-tauri/src/` 新增最小 `harness` 本地 HTTP/WS 服务 + `pawchan-hook` Rust 二进制，成功接收至少 1 条真实 Harness（如 Claude Code / Codex / DSH）事件，驱动 `PetWindow` 角色切换状态并在 `BubbleWindow` 弹出状态/审批卡片。

## 硬禁忌与反例清单（Negative Examples）

- **禁止 1（破坏上游协议与版权）**：严禁删除或篡改 `LICENSE` 中 `chyinan` 的 MIT 版权声明；严禁直接引入 `AGPL-3.0` / `GPL-3.0` 代码依赖（特别是不得安装 `banana-live2d-player`）；LangCore 2D 兼容必须走纯净室 MIT WebGL2 实现。
- **禁止 2（提交未授权二创素材）**：严禁将社区 `CC BY-NC-SA` 或禁止再分发的 AI 娘模型文件提交进本仓库；一律通过 Kokoro 现成的 `registry/` + `license_acceptance.rs` 走用户侧本地/原仓 URL 导入与强制署名确认。
- **禁止 3（破坏上游可合并性）**：前期魔改尽量通过独立新增模块（`src-tauri/src/harness/`、`src-tauri/src/acp/`、`src/features/harness/`、`src/features/langcore/`）接入，避免无意义大面积重写 Kokoro 已有核心文件，便于后续 cherry-pick 上游修复。
- **禁止 4（跳过基线直接堆功能）**：在原生 Kokoro-Engine 本机跑通并完成黄金垂直切片验收前，禁止同步开发 Phase 2 模块（桌边工坊书架、记忆天气、梦境碎片、重型 `agent-desktop` 操机、多宠同屏）。
- **禁止 5（阻塞宿主 Harness）**：`pawchan-hook` 在 PawChan 未启动或 IPC 异常时必须在 `<200ms` 内 fail-open 返回退出码 `0`，绝不能卡死用户的 Claude Code / Codex / Antigravity / DSH。

## 验收底线

- **算通过**：
  - `npm run check:ipc`、`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml`、`cargo clippy --manifest-path src-tauri/Cargo.toml --lib -- -D warnings` 全绿；
  - Windows 实机跑通 `PetWindow` + 至少 1 套 VRM/Live2D + 真实 Harness 事件驱动状态切换与 `BubbleWindow` 审批/提醒交互；
  - 全仓库 100% 符合 MIT 协议且无侵权素材。
- **绝不算通过**：
  - 未验证基线即大改代码导致 Tauri 编译失败或破坏 `tauri-specta` IPC 契约；
  - 仅用 Mock 按钮演示而未接通真实本地 Harness 进程事件；
  - 引入 AGPL/GPL 传染依赖或违规打包社区非商模型。
