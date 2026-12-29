# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-29

## 当前阶段目标

- **Phase 0（已完成立项与骨架初始化）→ 准备进入 Phase 1（MVP 黄金垂直切片）**：完成 `D:\PawChan` 标准项目骨架、Rust 6-crate 工作区脚手架、React 19 + Tailwind 前端骨架、Harness 适配器模板与 v1 规划文档，待本地安装 Rust 工具链后启动垂直切片编码与联调。

## 本阶段范围与不做项

- **本阶段（Phase 0 / Phase 1 MVP）要做**：
  - Rust 核心引擎工作区：`pawchan-protocol`、`pawchan-bridge`、`pawchan-hooks`（含 `<5ms` `pawchan-hook` CLI）、`pawchan-memory`、`pawchan-pack`、`src-tauri`；
  - React 19 + Tailwind v4 桌面端三窗体架构（舞台窗 / 伴生浮窗 / 控制台窗）；
  - 双首发渲染器 **Live2D Cubism + VRM 3D** + 纯净室 **LangCore 2D** 兼容层（统一 `IAvatarRenderer`）；
  - 多 Harness 适配器一键接入（DSH Cordis 插件、Claude Code / Codex / Antigravity Hooks）、悬浮审批卡与额度环；
  - 轻量多模型对话 + 人类可读 Markdown 记忆（`PARTNER.md` + 小本子）；
  - 单宠模式（支持按当前活跃 Harness 自动切换 AI 娘，或锁定本命）。
- **本阶段明确不做（留待 Phase 2）**：
  - 可选重 B 模块（MCP / `agent-desktop` 操机、主动看屏、文件投喂路由）；
  - 原 FEIXUE 灵魂层移植（桌边工坊实体书架、全屏记忆天气粒子、梦境碎片）；
  - 多宠同屏舞台与实时语音对话（Live Audio）。

## 进度勾选（Progress）

- [x] 完成老项目 FEIXUE 体检与 2026 社区爆款/AI 娘资产/Harness 生态调研
- [x] 敲定项目名 `PawChan`、协议 `MITNC-1.1`、技术栈（Rust + Tauri 2 + React 19 + Tailwind）与分期边界
- [x] 通过 `agent-workbench` 标准脚手架建立 `D:\PawChan` 仓库与 Rust/pnpm 骨架及 v1 文档体系
- [ ] 安装本机 Rust 工具链（`rustup` / `cargo`）并完成 `pnpm install` + `cargo check --workspace` 基线验证
- [ ] 完成 Phase 1 黄金垂直切片（透明穿透舞台窗 + VRM/Live2D 渲染 + `pawchan-bridge` 接通真实 Harness 事件与审批气泡）
- [ ] 补齐 LangCore 2D 纯净室渲染器、四大 Harness 一键安装器、额度环与 `PARTNER.md` 小本子

## 踩坑与发现（Findings）

- **协议关键发现**：`MITNC-1.1`（`the-shop/mitnc`，MIT + No Capture，Source-Available）并非“非商用（Non-Commercial）”协议，而是排除存在不对称研究限制/VIP 门控的 AI 控制集团；但因其附加了 Excluded Party 限制，**与 `AGPL-3.0-only`（如 `banana-live2d-player`）法律不兼容**，因此 LangCore 2D 必须纯净室自研 WebGL2 渲染器读取公开 `pack.json + rig.json` schema，不得直接引入 `banana-live2d-player`。
- **社区素材版权**：主流 AI 娘（大肥鱼、GPT 龙娘、Gemini 猫猫、Claude 娘等）二创资产多为 `CC BY-NC-SA 4.0` 或禁止再分发，必须通过 `pet-pack.json` 规范 + 用户侧本地/原仓 URL 导入实现彻底解耦。
- **本机环境现状（2026-12-29 实测）**：已安装 `git 2.56.1`、`node v24.22.3`、`pnpm 11.2.2`；**尚未安装 `rustc` / `cargo`**，因此在 Rust 工具链安装前，本次仅完成骨架与文档落盘，未执行 `cargo check` / `tauri build`。

## 关键决策与验证证据（Decisions & Verification）

- **已拍板决策**：
  1. 命名：`PawChan`（原 `FEIXUE` 归档致谢）；
  2. 协议：`MITNC-1.1`（`LicenseRef-MITNC-1.1`）；
  3. 技术栈：Rust Workspace + Tauri 2 + React 19 + TypeScript + Tailwind v4；
  4. 首发形态：Live2D + VRM 双首发 + 纯净室 LangCore 2D 兼容，Phase 1 单宠自动切换/锁定，Phase 2 叠加重 B（MCP/`agent-desktop`）与工坊/记忆天气。
- **最近一次验证**：2026-12-29 完成 `new-project.ps1` 初始化、目录骨架落盘与结构校验（`cargo check` / `pnpm install` 待装 Rust 后执行）。

## 下个窗口续接一句话（Next Handoff）

- 如果现在开新窗口，第一步直接：安装本机 Rust 工具链（`rustup`），执行 `cargo check --workspace` 与 `pnpm install`，然后按 `plans/SPEC.md` 的黄金样板先跑通 Tauri 2 透明舞台窗 + VRM 渲染 + `pawchan-bridge` 接收一条真实 Harness 事件。
