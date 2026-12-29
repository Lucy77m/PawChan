# PawChan (Kokoro-Engine Fork) — Agent Instructions

> 本仓库以 **[chyinan/Kokoro-Engine](https://github.com/chyinan/Kokoro-Engine)**（MIT，Tauri 2 + Rust + React 19 + Tailwind）为底座进行魔改开发，吸收 **[ChanceYu/CoPet](https://github.com/ChanceYu/CoPet)**（MIT）与 **[meet447/Meuxe](https://github.com/meet447/Meuxe)**（MIT）的核心设计，延续 MIT 开源协议。

## 1. 冷启动最小读入

新窗口接手本项目时，**只先读以下 3 个文件**：
1. 本文件（`AGENTS.md`）
2. `plans/SPEC.md`（冻结层目标、黄金样板与硬禁忌）
3. `plans/CURRENT.md`（当前阶段任务与续接状态）

## 2. 目录与上下文边界

- `plans/` 根目录只允许存在 `SPEC.md` 与 `CURRENT.md`；`plans/archive/` 为历史归档，**默认不读取**。
- `docs/pawchan/`（PawChan 魔改架构、Meuxe/CoPet 借鉴蓝图、Harness 桥接与 LangCore 2D 规范、分阶段路线图）与上游 `docs/` 仅按任务需要定向翻查，**禁止开局全量读入**。
- 未通过 1 个最小垂直切片（黄金样板）验收前，禁止铺写远期 Phase 2 扩展（工坊书架、记忆天气、多宠同屏）。

## 3. 上游底座结构与核心契约（保留自 Kokoro-Engine）

- **前端（`src/`）**：`src/features/{avatar,live2d,vrm,pet,characters,onboarding}`、`src/windows/{PetWindow.tsx,BubbleWindow.tsx}`、`src/lib/kokoro-bridge.ts`、`src/ui/{widgets,locales,theme}`。
- **Rust 后端（`src-tauri/src/`）**：`commands/`、`ipc/`、`hooks/`、`mcp/`（`rmcp`）、`vision/`、`live2d/`、`vrm/`、`characters/`、`llm/`、`tts/`、`stt/`、`registry/`、`license_acceptance.rs`。
- **必须遵守的跨端契约**：
  - `src/lib/kokoro-bridge.ts` 是前后端强类型 IPC 边界，修改 Rust 命令注册须同步更新并运行 `npm run check:ipc`；
  - 角色激活必须走后端串行化 activation owner（prepare/apply/commit），不绕过后端直接写状态；
  - Registry 信任边界严格区分官方源与社区源（社区 URL 导入强制展示原作者署名与许可确认）；
  - 严禁提交任何密钥、本地 SQLite 数据库、Live2D Cubism 专有核心或未经授权的社区非商二创模型；
  - **MIT 协议洁癖**：严禁引入 `AGPL-3.0` / `GPL-3.0` 代码依赖（如 `banana-live2d-player`）；LangCore 2D 兼容走纯净室 MIT WebGL2 渲染器；保留上游 `LICENSE`（MIT）与原作者版权声明。

## 4. 常用命令与验收方式

> 前置环境：Node 24+（沿用上游 `npm` + `package-lock.json`）、Rust toolchain（`rustup` / `cargo` stable，含 Windows WebView2 构建环境）。

- 前端安装与检查：`npm install`、`npm run build`、`npm test`、`npm run check:ipc`
- Rust 检查与测试：`cargo test --manifest-path src-tauri/Cargo.toml`、`cargo clippy --manifest-path src-tauri/Cargo.toml --lib -- -D warnings`
- 桌面联调与构建：`npm run tauri dev`、`npm run tauri build`

## 5. 阶段收口自动归档

阶段完成或方案被替换时，主动核实本项目根目录和待归档对象，在授权范围内运行总工作台归档脚本并刷新 `plans/CURRENT.md`：

```powershell
pwsh.exe -NoProfile -File D:\agent-workbench\scripts\archive-plan.ps1 -ProjectPath "D:\PawChan" -ResetCurrent
```
