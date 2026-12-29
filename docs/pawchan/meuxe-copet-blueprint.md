# 三家取经蓝图：CoPet × Meuxe × CrossPet 吸收清单

> **MIT 开源合规声明**：本项目以 `chyinan/Kokoro-Engine`（MIT）为基础，定向借鉴 `ChanceYu/CoPet`（MIT）、`meet447/Meuxe`（MIT）和 `lokicorvus/crosspet`（代码 MIT）的架构与交互设计。凡直接复用或改写上述项目代码片段，均须在 `THIRD_PARTY_NOTICES.md` 中完整保留原作者版权与 MIT 许可声明；绝不引入任何 `CC BY-NC-SA` 美术素材或 `AGPL-3.0` 代码。

---

## 一、向 `ChanceYu/CoPet`（MIT · Tauri 2 + Rust + React）借鉴什么？

`CoPet` 是目前 GitHub 上与我们技术栈最贴合的多 Harness 桌宠实现，重点吸收它 **Rust 后端 `src-tauri/src/` 的 4 个工程范式**：

| CoPet 模块 | 核心亮点 | PawChan 如何吸收落地 |
|---|---|---|
| `runtime_server.rs` & `runtime_state.rs` | 本地轻量 HTTP 状态服务 + 多会话活跃状态聚合 + 超时自动回落 `idle` | 落入 `src-tauri/src/harness/server.rs`，并升级增加 WebSocket 实时广播和 `ApprovalBroker` 阻塞审批通道 |
| `agents/adapters/` & `hook_runner.rs` | 针对 Claude Code / Codex / Antigravity / Cursor / OpenCode / Copilot / Grok Build 分别封装适配器；写入 `hooks.json` 前自动备份、原子写、支持一键卸载还原 | 落入 `src-tauri/src/harness/adapters/`，并把脚本钩子升级为 Rust 编译的 `<5ms` `pawchan-hook` 二进制 |
| `window_placement.rs` & 交互手感 | 贴边定位、跨屏记忆位置、点击 / 双击 / 连续摸头 / 长按 / 拖拽反馈 | 融合进 `PetWindow.tsx` 与 `src-tauri/src/harness/window_helpers.rs` |
| `sound_pack.rs` | 全局 + 分角色轻音效包（完成叮咚、等待审批轻敲、摸头反馈） | 复用 Kokoro 已有 `audio-player.ts`，支持每个 AI 娘角色包自带轻提示音 |

---

## 二、向 `meet447/Meuxe`（MIT · Tauri 2 + Rust + React）借鉴什么？

`Meuxe` 在**产品审美、Agent 接入范式和人格记忆设计**上极其克制高级，刚好能补齐 `Kokoro-Engine` 偏“功能堆砌”的短板：

| Meuxe 设计来源 | 核心亮点 | PawChan 如何吸收落地 |
|---|---|---|
| **ACP Client**（`docs/acp-agents.md`） | 不强迫用户再买一份 LLM API Key；直接通过 [Agent Client Protocol](https://agentclientprotocol.com) 把本机已装的 `claude-agent-acp` / `codex-acp` / `opencode acp` 当成桌宠对话大脑 | 新增 `src-tauri/src/acp/` 作为**可选聊天后端**（与 Kokoro 现有 OpenAI/本地 LLM 并列），且把 `companion-home/` 作为工作目录注入记忆 |
| **可读文件化人格与记忆**（`soul.md` / `style.md` / `rules.md`） | 角色人格和长期记忆不是黑盒，而是放在本地文件夹里人类可直接用编辑器/Obsidian 修改的 Markdown + YAML 文件 | 新增 `src-tauri/src/markdown_memory/`，在 Kokoro 的 SQLite 检索之上做**双向可读镜像**（`PARTNER.md` + `soul.md` + 每日小本子） |
| **有因情绪 & 离开感知** | 情绪有具体原因（例如刚修完一个难 Bug、或者连续报错三次）并持续存在；用户离开一段时间回来会自然打招呼 | 将 Harness 近期事件摘要喂给情绪状态机，做到“不是盲目卖萌，而是懂你刚经历了什么” |
| **克制精致的 UI 设计语言**（`docs/DESIGN.md`） | 中性低对比表面（`surface` / `well`）、大圆角柔和几何（12–24px）、1px 细线替代廉价重阴影、胶囊输入框、Mini 模式平时零杂项 chrome 仅悬停浮现 | 作为 PawChan 改版 `BubbleWindow`、悬浮审批卡与控制台的视觉基线，彻底摆脱传统二次元桌宠的“土味设置框” |

---

## 三、向 `lokicorvus/crosspet`（代码 MIT）借鉴什么？

只借鉴**纯代码侧的 Harness 适配与产品微交互**（**严禁**搬运其 `characters/` 下 `CC BY-NC-SA` 立绘）：

1. **DeepSeek Harness 插件桥接模式**（`integrations/deepseek/dsh-plugin-crosspet`）：用极薄的 Cordis bundle patch 订阅 DSH 会话状态与账户余额，直接产出我们的 `integrations/dsh-plugin-pawchan/`。
2. **跨模型名自动变身路由**（`model-map.json`）：不光看你在用哪个工具，还看实际调用的模型名（比如在 Claude Code 里切了 DeepSeek / GLM 接口，桌宠自动认出模型名并切到对应 AI 娘）。
3. **「我们的小本子」情感留存**：记录你们一起干了多少轮活、最忙的一天、摸头/戳戳次数、达成的里程碑，全部沉淀为本地 Markdown 可读记录。

---

## 四、差异化汇总：PawChan 为什么能比单一家更强？

- 比 `Kokoro-Engine` 多出：**全 Harness 实时联动（DSH/Claude/Codex/AGY）+ 悬浮审批 + 额度环 + ACP 直连 + LangCore 2D + 克制现代 UI**；
- 比 `CoPet` 多出：**Live2D + VRM + LangCore 2D 顶级舞台 + 独立对话大脑 + 记忆小本子 + 可选 MCP 操机与看屏**；
- 比 `Meuxe` 多出：**原生 Windows 一等公民支持 + 被动多 Harness 监控/审批/额度 + DSH 生态 + AI 娘社区角色包导入向导**。
