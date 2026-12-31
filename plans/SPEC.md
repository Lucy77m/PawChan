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
  - **例外（用户 2026-12-31 明确放行）**：内置默认角色 `characters/deepseek/`（DeepSeek 娘，CC BY-NC-SA 4.0）随仓库分发，必须保留 `characters/deepseek/LICENSE.md` 的原作者署名与非商用条款；其余社区非商素材仍按下一条执行。
- **禁止 3（破坏上游可合并性）**：前期魔改尽量通过独立新增模块（`src-tauri/src/harness/`、`src-tauri/src/acp/`、`src/features/harness/`、`src/features/langcore/`）接入，避免无意义大面积重写 Kokoro 已有核心文件，便于后续 cherry-pick 上游修复。
- **禁止 4（跳过基线直接堆功能）**：在原生 Kokoro-Engine 本机跑通并完成黄金垂直切片验收前，禁止同步开发 Phase 2 模块（桌边工坊书架、记忆天气、梦境碎片、重型 `agent-desktop` 操机、多宠同屏）。
- **禁止 5（阻塞宿主 Harness）**：`pawchan-hook` 在 PawChan 未启动或 IPC 异常时必须在 `<200ms` 内 fail-open 返回退出码 `0`，绝不能卡死用户的 Claude Code / Codex / Antigravity / DSH。

## 决策原则（两难时选哪边）

> 与硬禁忌冲突时以硬禁忌为准。原则没覆盖、互相冲突，或涉及发布、删除、花钱、改验收标准时，先问用户。

1. **宿主优先于桌宠**：PawChan 未启动、出错或审批超时，一律放行：hook 静默退出，不替用户回复允许或拒绝，交回宿主自己的权限流程。代价：可能漏掉状态或审批提醒。例外：无，用户主动开启的 Antigravity 审批超时也放行。
2. **用户的配置优先于安装省事**：只增删自己的条目，改前备份；用户关掉的功能只提醒，不代为打开。代价：用户有时要多点一步。
3. **用户手动选的优先于自动切换**：锁定角色后不再自动变身，同一模型不反复覆盖手动选择。代价：角色有时和当前模型对不上。
4. **好合并上游优先于改得顺手**：新功能放独立模块。代价：多一些衔接代码。例外：入口、接口注册和品牌文案可以改上游文件，但只改必要的几行。
5. **真机证据优先于进度好看**：自动测试通过只算“写完”，在隔离的真实窗口里跑过才算“完成”；宿主一律用模拟的，不用用户账号（见 `AGENTS.md` 第 4 节第 9 条）。代价：进度会慢一些，真实宿主差异可能漏掉；确实无法在隔离环境覆盖的项须在 `plans/CURRENT.md` 的“未实测”清单逐条登记（对象、原因、替代验证），由用户决定是否接受，不得自行视为通过。

## 成功指标

> 现状为 2026-12-29 读数。标“暂定”的门槛在测出基线后由用户确认；没测过的写“未测”，不估数。

| 目标 | 怎么算达标 | 现状 | 不能变差的 |
| :--- | :--- | :--- | :--- |
| 整体：新用户能自己用起来 | 不靠帮助，接通一个工具并完成一次审批（暂定找 3 人试） | 未测 | 不损坏原有配置 |
| 不拖慢宿主 | PawChan 未启动时，机器空闲状态下连跑 100 次 hook，95% 在 200ms 内退出（暂定） | 连接被拒约 90–115ms，分布未测 | 每次都以退出码 0 结束 |
| 真的接通 | Claude Code / Codex / Antigravity / DSH 的模拟协议测试全部通过，支持审批的也要测审批；真实宿主标“未实测”，等用户自愿反馈 | 模拟 4/4；真实宿主仅 Claude Code 在 M1 跑通过，其余未实测 | 卸载后不留 PawChan 条目 |
| 空闲时省资源 | 同角色、同窗口大小，空闲时 GPU 占用比 `be671b8` 至少少 25%（暂定） | 未测 | 一互动就恢复流畅 |

## 验收底线

- **算通过**：
  - `npm run check:ipc`、`npm test`、`cargo test --manifest-path src-tauri/Cargo.toml`、`cargo clippy --manifest-path src-tauri/Cargo.toml --lib -- -D warnings` 全绿；
  - Windows 实机跑通 `PetWindow` + 至少 1 套 VRM/Live2D + 真实 Harness 事件驱动状态切换与 `BubbleWindow` 审批/提醒交互；
  - 全仓库 100% 符合 MIT 协议且无侵权素材。
- **绝不算通过**：
  - 未验证基线即大改代码导致 Tauri 编译失败或破坏 `tauri-specta` IPC 契约；
  - 仅用 Mock 按钮演示而未接通真实本地 Harness 进程事件；
  - 引入 AGPL/GPL 传染依赖或违规打包社区非商模型。
