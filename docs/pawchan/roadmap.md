# PawChan 分阶段魔改路线图（M1 → M4）与开源出圈策略

## M1 · 基线跑通与黄金垂直切片
**目标**：证明“Kokoro 底座在 Windows 可跑 + Rust Harness Bridge 真实接通”，绝不提前铺大摊子。
- [x] 安装本机 Rust 工具链（`rustup`），跑绿 `npm install`、`npm run check:ipc`、`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml` 与 `npm run tauri dev`；
- [x] 核实默认 Cargo feature 精简：`src-tauri/Cargo.toml` 的 features 仅有 `stress` 与 `steam`，没有可折叠的 QQBot/Telegram 可选特性（2026-12-31 核实）；
- [x] 新增 `src-tauri/src/harness/`（最小本地 HTTP/WS 服务）+ `src-tauri/src/bin/pawchan-hook.rs`；
- [x] 接通 1 条真实本地 Harness（优先 Claude Code 或 Codex）事件，驱动 `PetWindow` 现有 VRM/Live2D 角色做状态反应，并在 `BubbleWindow` 弹出状态/审批卡片；
- [x] 人工实机验收通过后，更新 `plans/SPEC.md` 黄金样板路径。

## M2 · 多 Harness 大一统 + AI 娘生态 MVP（对外可发 v0.1 预览版）
**目标**：做出让人一眼想 Star 的核心差异化 MVP。
- [x] 补齐四大核心 Harness 一键安装/备份/卸载器：**DeepSeek Harness (`dsh-plugin-pawchan`)**、**Claude Code（含阻塞式 Allow/Deny 审批卡）**、**Codex**、**Antigravity**（控制台「Harness 接入」设置页；以模拟宿主与构造载荷验证）；
- [ ] 真实宿主验证：Codex、Antigravity、DeepSeek Harness（受账号限制尚未实测，见 `plans/CURRENT.md`）；
- [x] 落地 `PetWindow` 悬浮额度/余额环 + 活跃模型自动变身 / 锁定本命切换（`harness_matchers` / `model-map.json` + `persona.json` 策略 + `POST /v1/harness/quota` + 右键菜单锁定/自动变身开关，DSH 薄插件已上报余额）；视觉已在隔离环境验收，额度事件以构造载荷验证；
- [ ] 真实宿主余额事件形状复核；
- [x] 落地「首次启动社区 AI 娘导入向导」（复用 `registry/` + `license_acceptance.rs`，支持本地拖入与 GitHub 原仓拉取，强制署名确认）；
- [x] 落地 `PetWindow` 空闲降帧（15–20 FPS）与全屏游戏/离电自动省电；
- [x] 品牌视觉与文案初步替换为 **PawChan**（在 README 与关于页明确致谢上游 `Kokoro-Engine`、参考项目 `CoPet`/`Meuxe`/`CrossPet` 以及前身 `FEIXUE`）。

## M3 · Meuxe 精华融合（ACP 大脑 + 可读记忆小本子 + 克制 UI 精修）
**目标**：把“工具监控桌宠”升级成“真正懂你、好看又顺手的 AI 桌面伙伴”。
- [x] 新增 `src-tauri/src/acp/`：接入 **ACP（Agent Client Protocol）**，允许用户直接用本机已装的 Claude Code / Codex / OpenCode 当桌宠对话引擎（脚本化 Agent 验证）；
- [ ] 真实 Agent 适配器联调；
- [x] 新增 `src-tauri/src/markdown_memory/`：将核心记忆与每日互动同步为可读、可 Git 追踪的 `PARTNER.md` + `soul.md` + 「我们的小本子」UI；
- [x] 按 Meuxe 设计语言精修 `BubbleWindow`、审批卡、胶囊输入框与 Mini 悬停交互；
- [x] 接入 Harness 事件驱动的“有因情绪”与离开归来问候。

## M4 · 纯净室 LangCore 2D + 重 B 可选操机 + 原 FEIXUE 灵魂层
**目标**：形成完整护城河与社区二创飞轮。
- [x] 交付**纯净室 MIT LangCore 2D WebGL2 渲染器**（`src/features/langcore/`，零 AGPL 依赖）；社区 LangCore AI 娘角色包仅实测 `ai-deepseek`；
- [ ] 其余社区 LangCore 角色包验证；
- [x] **重 B 可选模块（MCP-First）**：基于 Kokoro 现有 `src-tauri/src/mcp/`（`rmcp`）提供一键接入 `vercel-labs/agent-desktop`（Apache-2.0 跨平台无障碍树操机）预设 + 不可逆操作悬浮确认卡 + 文件拖拽投喂路由（模拟 MCP 服务与脚本模型验证）；
- [ ] 真实 `agent-desktop` 联调；
- [x] **移植老 FEIXUE 独门灵魂**：桌边工坊实体书架（Harness 产出与投喂文档变书和信物）、记忆天气轻量粒子层、梦境碎片与旧书回访 + 可选多宠同屏。

---

## GitHub 开源出圈与社区二创打法

1. **第一眼 15 秒实机 Demo GIF**：README 首屏展示 Windows/macOS 桌面上大肥鱼/龙娘/猫猫（VRM/Live2D）实时响应 Codex / Claude Code / DSH、自动变身、弹出高颜值 Allow/Deny 审批卡、顺手打开 Markdown 小本子。
2. **MIT 纯净协议 + 创作者友好生态**：代码 100% MIT，零侵权囤图；同步建一个独立轻量索引仓（`awesome-pawchan-packs`）让画师与建模师提 PR 挂原仓链接，形成二创飞轮。
3. **跨平台一键体验**：GitHub Actions 自动产出 Win/macOS/Linux 安装包，30 秒完成本机 Harness 扫描接入。
