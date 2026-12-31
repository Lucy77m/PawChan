# PawChan — Agent Instructions

> 基于 **[chyinan/Kokoro-Engine](https://github.com/chyinan/Kokoro-Engine)**（MIT，Tauri 2 + Rust + React 19 + Tailwind v4）魔改的多 Harness AI 桌面伙伴，吸收 **[ChanceYu/CoPet](https://github.com/ChanceYu/CoPet)** 与 **[meet447/Meuxe](https://github.com/meet447/Meuxe)**（MIT）的核心设计，延续 MIT 开源协议。

## 1. 冷启动最小读入

新窗口接手本项目时，**只先读以下 3 个文件**：
1. 本文件（`AGENTS.md`）
2. `plans/SPEC.md`（冻结目标、硬禁忌、决策原则、成功指标与验收底线）
3. `plans/CURRENT.md`（当前阶段范围、进度、踩坑发现与续接点）

## 2. 目录隔离与按需文档路由

- `plans/` 顶层**仅允许存在 `SPEC.md` 与 `CURRENT.md`**；`plans/archive/` 为历史归档，**默认不读取**。
- `docs/` **禁止开局全量读入**，按任务定向翻查：
  - 魔改架构 / 蓝图 / Harness 规范 / 路线图 → `docs/pawchan/README.md` 导航下的对应文档；
  - 上游底座契约与构建细节 → `CONTEXT.md`、`docs/ipc-bindings.md`、`docs/backend-state-ownership.md`、`docs/desktop-build.md`。
- 严格按 `plans/CURRENT.md` 当前阶段范围推进；未获用户确认前，不提前铺写远期里程碑（如 ACP 大脑、Markdown 记忆、LangCore 2D、重型操机、书架/记忆天气/多宠同屏）。

## 3. 架构地图与模块落点

```text
桌面主链路: Frontend (React 19 + TS) ←→ src/lib/kokoro-bridge.ts (tauri-specta) ←→ Backend (Rust / Tauri 2)
Harness旁路: Claude Code / Codex / Antigravity / DSH → pawchan-hook (<5ms CLI) / dsh-plugin → src-tauri/src/harness/ (127.0.0.1 HTTP+WS)
```

- **PawChan 独立增量模块（优先把新功能放这里，保持上游易合并）**：
  - Rust：`src-tauri/src/harness/`、`src-tauri/src/bin/pawchan-hook.rs`（远期沿用 `acp/`、`markdown_memory/`）
  - 前端与插件：`src/features/{harness,community}/`、`integrations/dsh-plugin-pawchan/`（远期沿用 `langcore/`、`notebook/`）
- **上游底座模块（尽量复用，只在必要接缝处小改）**：
  - 前端：`src/features/{avatar,live2d,vrm,pet,characters,onboarding}`、`src/windows/{PetWindow.tsx,BubbleWindow.tsx}`、`src/ui/{widgets,locales,theme}`
  - 后端：`src-tauri/src/{commands,ipc,hooks,mcp,vision,live2d,vrm,characters,chat,llm,tts,stt,registry,license_acceptance.rs}`

## 4. 项目硬红线与跨端契约（不可违背）

1. **宿主优先与零污染（Fail-Open + 隔离验收）**：`pawchan-hook` 在离线、IPC 异常或审批超时时必须在 `<200ms` 内静默 `exit 0`，绝不阻塞宿主；安装器只增删 PawChan 自身条目且改前备份，用户关闭的功能只提醒不代开。本地联调与实机验收一律用 `KOKORO_TEST_DATA_ROOT`、`PAWCHAN_*`、`CLAUDE_CONFIG_DIR` 与临时 WebView2 profile 隔离，**严禁改动用户真实 `~/.claude`、`~/.codex`、`~/.gemini/config/hooks.json`、`~/.dsh`、`%APPDATA%/io.github.lucy77m.pawchan` 或原版 Kokoro 的 `%APPDATA%/com.chyin.kokoro`**。
2. **MIT 协议洁癖与素材合规**：保留根目录 `LICENSE`（MIT，含上游 `chyinan` 版权）与 `THIRD_PARTY_NOTICES.md`；严禁引入 `AGPL-3.0` / `GPL-3.0` 依赖（如 `banana-live2d-player`）；LangCore 2D 必须走纯净室 MIT WebGL2 实现；严禁提交密钥、本地 SQLite 数据库、Live2D Cubism 专有 Core 或未授权社区非商二创模型。
3. **强类型 IPC 与后端状态归属**：`src/lib/kokoro-bridge.ts` 是前后端唯一 IPC 边界，Rust IPC 命令统一返回 `Result<T, String>`，增改命令必须同步更新绑定并通过 `npm run check:ipc`；角色激活与覆盖必须串行经由后端 activation owner（prepare/apply/commit），不绕过后端直接改状态；后端异步 I/O 走 tokio，复杂状态转移优先拆纯 reducer/parser 便于单测。
4. **Registry 信任与数据安全契约**：官方源与社区源严格隔离，社区 URL / 本地导入强制署名与许可确认（`license_acceptance.rs`）；Registry 与备份写入走 staging、规范路径 containment、大小上限与符号链接/重解析点校验；卸载内容包保留用户角色实例、对话、记忆与设置；删除角色实例须 UI 确认并级联清理归属表，孤儿记忆禁写并清理；语义嵌入不可用时平滑降级 BM25，不阻塞基础聊天。
5. **跨平台底线（Windows 开发必守）**：目标支持 Windows / macOS / Linux。严禁硬编码 `C:\...`、`/Users/...` 或 `\\` 分隔符，路径一律用 `std::path::PathBuf` 与 Tauri v2 `app.path()` API；平台差异走 `#[cfg(target_os = "...")]`；不假设 `HOME` / `USERPROFILE` 存在，不对 Windows 使用 Unix `chmod`。
6. **代码风格与多语约定**：前端使用严格 TS、React 函数组件、`@/*` 导入，单测就近 `*.test.ts(x)`；Rust 遵循 `rustfmt`；面向用户的文案统一入 `src/ui/locales/*.json`，不在组件里散落硬编码文本。
7. **Git 与发布护栏**：Commit 遵循英文 Conventional Commits（如 `feat(harness): ...`、`fix(pet): ...`）；**严禁未经用户明确授权执行 `git push`、打 tag、创建 GitHub Release、修改 `upstream` 远端或套用上游发布脚本**。
8. **真机证据优先**：单测与构建全绿只算“写完”，涉及窗口、渲染或 Harness 协议的改动须在隔离的真实窗口与模拟宿主环境验证才算“完成”；暂未实测项必须诚实标明「未实测」并列出对象、原因与替代验证，不以 Mock 替代实机证据，不再要求用真实账号启动宿主。
9. **禁止用用户的账号做测试**：不得用用户本人的任何账号、登录态或额度测试，**尤其是 Claude 与 Antigravity**（用户 2026-12-30 明确要求，避免账号风险）。包括启动已登录的 Claude Code / Codex / Antigravity / OpenCode 等宿主或 ACP Agent 发起真实请求，也包括复制其凭据到隔离目录。一律改用脚本模拟的宿主/Agent 与构造的 Hook 载荷，并在隔离窗口中完成验证；无法覆盖的项列入「未实测」清单（对象 + 原因 + 替代验证），不得以免测代替验证。

## 5. 高频命令与验收速查表

> 前置环境：Node 24+（沿用 `npm` + `package-lock.json`）、Rust stable（本机在 `D:/Tools/Rust/cargo/bin`，Git Bash 下需设置 `RUSTUP_HOME=D:/Tools/Rust/rustup`、`CARGO_HOME=D:/Tools/Rust/cargo`）。无授权 Live2D Cubism Core 时，隔离验收走 `--mode steam` + `KOKORO_STEAM_NO_LIVE2D=1`（内置 VRM）。

| 命令 | 用途 |
| :--- | :--- |
| `npm run check:ipc` | 校验 `tauri-specta` 绑定与前端 IPC 契约（改 Rust 命令必跑） |
| `npm run build` / `npm test` | TS 类型检查 + 前端构建 / Vitest 全量单测（单文件 `npx vitest run <path>`） |
| `npm run build:hook` / `npm run tauri:dev` | 编译 `pawchan-hook` / 先编 hook 再启动桌面联调 |
| `cargo test --manifest-path src-tauri/Cargo.toml --lib` | Rust 单元测试（定向可加模块过滤，如 `harness::`） |
| `cargo test --manifest-path src-tauri/Cargo.toml --test pawchan_hook` | `pawchan-hook` 集成与 `<200ms` fail-open 计时测试 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --lib --bin pawchan-hook -- -D warnings` | Rust lint（对照 CI 还可跑 `-- -D warnings -A clippy::double_must_use` 与 `cargo fmt -- --check`） |
| `node --test integrations/dsh-plugin-pawchan/index.test.cjs` | DeepSeek Harness 薄插件单测 |
| `npm run storage:doctor` / `npm run prune:target:dry` | 检查与预演清理 `src-tauri/target` 磁盘占用 |

## 6. 阶段收口自动归档

阶段完成或方案被替换时，主动核实本项目根目录与待归档对象，在授权范围内运行总工作台归档脚本并刷新 `plans/CURRENT.md`：

```powershell
pwsh.exe -NoProfile -File D:\agent-workbench\scripts\archive-plan.ps1 -ProjectPath "D:\PawChan" -ResetCurrent
```
