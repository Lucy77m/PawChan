# PawChan 魔改架构：基于 Kokoro-Engine 的精准改造图

> 基线版本：`chyinan/Kokoro-Engine` v0.5.1（commit `0a56d6d`，MIT，Tauri 2 + Rust + React 19 + Tailwind）

## 1. 核心原则：最小侵入、模块隔离、易同步上游

为了让 PawChan 既能白捡 `Kokoro-Engine` 的绝大部分重型底座，又能在未来轻松合并上游的 Live2D/VRM/Tauri 修复，所有 PawChan 新增逻辑严格遵循 **“独立目录挂载 + 最小接缝注入”**：

- Rust 新增域放在独立模块：`src-tauri/src/harness/`（多 Harness 桥接与审批）、`src-tauri/src/acp/`（Meuxe 式 ACP 客户端）、`src-tauri/src/markdown_memory/`（人类可读 Markdown 记忆双向镜像）；
- 新增独立 CLI 二进制：`src-tauri/src/bin/pawchan-hook.rs`（共用 `harness` 类型，编译出 `<5ms` 冷启动钩子二进制）；
- 前端新增域放在独立目录：`src/features/harness/`（Harness 状态、审批卡、额度环、一键安装器）、`src/features/langcore/`（纯净室 MIT LangCore 2D 渲染器）、`src/features/notebook/`（可读小本子与 `soul.md` 编辑）；
- 现有 `PetWindow.tsx`、`BubbleWindow.tsx`、`src/lib/kokoro-bridge.ts` 仅做增量扩展，不推倒重写。

---

## 2. Kokoro-Engine 现有模块处置总表（Keep / Extend / Add / Trim）

### A. 直接复用（KEEP —— 白捡 70% 底座）

| 上游模块路径 | 已有能力 | 在 PawChan 中的角色 |
|---|---|---|
| `src/features/live2d/` & `src-tauri/src/live2d/` | PixiJS + Cubism 渲染、hit-test、口型同步（`headaudio`）、Cue 建议 | Live2D 舞台核心（双首发之一） |
| `src/features/vrm/` & `src-tauri/src/vrm/` | Three-VRM 3D 渲染与 VRM 角色包（PR #121 刚合入） | VRM 舞台核心（双首发之一） |
| `src-tauri/src/mcp/` | 官方 Rust `rmcp 3.11` 客户端（支持子进程 + Streamable HTTP） | **Phase 2 重 B 操机底座**：零造轮子直接挂载 `agent-desktop` 等 MCP Server |
| `src-tauri/src/vision/` | 桌面截图、视觉上下文与定时看屏 watcher | **Phase 2 重 B 看屏底座**（默认关闭，用户按需开启） |
| `src-tauri/src/registry/` & `license_acceptance.rs` | 官方源/社区源信任隔离、ZIP 路径防穿越、许可确认弹窗 | **社区 AI 娘安全导入基础设施**（天然防版权与安全雷） |
| `src-tauri/src/tts/` & `stt/` & `llm/` | `edge-tts-rust`、多模型 LLM、本地嵌入 `fastembed` + SQLite `sqlx` | 独立对话大脑与语音输出底座 |
| `src/windows/PetWindow.tsx` & `BubbleWindow.tsx` | Tauri 2 独立透明桌宠窗 + 独立气泡浮窗 | 舞台窗与伴生浮窗载体 |
| `tauri-specta` + `src/lib/kokoro-bridge.ts` | Rust → TypeScript 自动强类型 IPC 契约 | 跨端通信唯一总线（强制过 `npm run check:ipc`） |

### B. 增量扩展（EXTEND —— 接缝改造）

| 目标路径 | 改造点 |
|---|---|
| `src/features/avatar/` | 统一抽象 `IAvatarStageController`，让 Live2D、VRM 和新增 LangCore 2D 都能响应同一套 `HarnessPetState`（`thinking/coding/waiting_approval/done/error` 等） |
| `src/windows/PetWindow.tsx` | 增加：空闲动态降帧（15–20 FPS 省电）、像素级 Alpha 穿透复核、根据活跃 Harness/模型自动切换或锁定角色、悬停显示轻量额度环 |
| `src/windows/BubbleWindow.tsx` | 扩展支持 **Allow / Deny 悬浮审批卡片**（带超时倒计时与“跳转回宿主窗口”按钮） |
| `src-tauri/src/characters/` | 在角色元数据中增加 `harness_matchers`（如 `["deepseek*"]`、`["gpt*", "codex*"]`）与 Meuxe 式可读 `soul.md / style.md / rules.md` 同步钩子 |
| `src/features/onboarding/` | 升级为 30 秒极简引导：① 自动扫描本机已装 Harness 一键接入；② 社区 AI 娘导入向导（本地拖入或从原作者 GitHub 拉取） |

### C. 全新核心模块（ADD —— PawChan 的灵魂增量）

| 新增路径 | 语言 | 职责 |
|---|---|---|
| `src-tauri/src/harness/` | **Rust** | 本地 HTTP/WS `runtime_server`（`127.0.0.1` + Bearer Token）、阻塞审批 `oneshot` broker、多 Harness 自动探测/备份/安装/卸载器、额度读取器 |
| `src-tauri/src/bin/pawchan-hook.rs` | **Rust** | 独立超轻 CLI（`<5ms` 启动、零运行环境依赖），供 Claude Code / Codex / Antigravity `hooks.json` 直接调用，fail-open 永不阻塞宿主 |
| `integrations/dsh-plugin-pawchan/` | TS (Cordis) | DeepSeek Harness 薄插件，一行命令挂进 DSH 推送会话状态与余额 |
| `src-tauri/src/acp/` | **Rust** | 借鉴 Meuxe：Agent Client Protocol (ACP) 客户端，把用户已装的 Claude Code / Codex / OpenCode 直接当桌宠对话大脑 |
| `src-tauri/src/markdown_memory/` | **Rust** | 借鉴 Meuxe & Coopanion：把核心记忆与每日互动镜像为人类可读、可 Git 管理的 `PARTNER.md` + `notebook/YYYY-MM-DD.md` |
| `src/features/langcore/` | **TS / WebGL2** | 纯净室 MIT LangCore 2D 渲染器（直接读取公开的 `rig.json` + `parts/` 分层贴图，`pack.json` / `langcore.json` 只取名称与署名，零 AGPL 依赖） |

### D. 可选裁剪 / 默认折叠（未采用 —— 保持桌面体验聚焦）

- `src-tauri/src/qqbot/`、`telegram/`、`bot/`、`integrations/astrbot-kokoro/`、`imagegen/`：
  - **现状（2026-12-31 核实）**：`src-tauri/Cargo.toml` 的 features 仅有 `stress` 与 `steam`，没有可直接关闭社交 Bot 的编译开关，这些模块保留原样、不在此阶段裁剪。如后续确需裁剪，再单独设计可控 feature 开关并在 UI 中默认隐藏。

---

## 3. 整体数据流图（魔改后）

```mermaid
flowchart LR
  subgraph Harnesses["外部 AI Harnesses"]
    DSH["DeepSeek Harness (Cordis 插件)"]
    CC["Claude Code (hooks + PermissionRequest)"]
    CX["Codex / Antigravity / Cursor / OpenClaw"]
  end

  HookCLI["pawchan-hook (Rust <5ms CLI)"]

  subgraph RustCore["src-tauri (Rust · Kokoro Base + PawChan Extensions)"]
    Bridge["harness/runtime_server (127.0.0.1 HTTP+WS)"]
    Approval["Approval Broker (oneshot + timeout)"]
    ACP["acp/ (Meuxe 式 ACP Client)"]
    Brain["llm/ + mcp/ (rmcp) + vision/"]
    Mem["SQLite + markdown_memory/ (PARTNER.md / soul.md)"]
    Reg["registry/ + license_acceptance.rs"]
  end

  subgraph Frontend["src/ (React 19 + Tailwind)"]
    Pet["PetWindow (Live2D / VRM / LangCore 2D + 额度环)"]
    Bubble["BubbleWindow (Allow/Deny 审批卡 + 对话气泡)"]
    Console["Main Window (Meuxe 克制风格控制台 + 小本子)"]
  end

  CC --> HookCLI
  CX --> HookCLI
  HookCLI --> Bridge
  DSH --> Bridge
  Bridge --> Approval
  Approval <--> Bubble
  Bridge --> Pet
  Console <--> ACP
  Console <--> Brain
  ACP <--> Mem
  Brain <--> Mem
  Reg --> Pet
```
