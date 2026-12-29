# 冻结规范与禁忌（SPEC）

> 本文件只写极少变动的核心边界；方案确认后保持精简，不写入阶段性流水账。

## 目标与受众水准

- **项目名称**：**PawChan**（前身项目 [FEIXUE](https://github.com/Lucy77m/FEIXUE) 归档并致谢）。
- **给谁看 / 给谁用**：
  1. 日常同时使用多个 AI Harness（DeepSeek Harness `dsh`、Claude Code、Codex、Antigravity、OpenClaw、Hermes 等）的全球开发者；
  2. 喜欢 AI 娘二创（大肥鱼、GPT 龙娘、Gemini 猫猫、Claude 娘等）并希望用统一角色包、Live2D/VRM/LangCore 2D 进行桌面陪伴与社区二创的创作者和玩家。
- **产品定位**：基于 **Rust + Tauri 2 + React 19 + Tailwind** 的极轻跨平台 AI 桌宠舞台与多 Harness 伴侣引擎——**统一皮套舞台 × 全 Harness 双向桥接 × 人类可读记忆 × 模块化可选操机**。
- **开源协议**：**MIT + No Capture License (`MITNC-1.1`)**（Source-Available）。

## 唯一黄金样板（Phase 1 最小垂直切片）

- **已验收样板路径**：`TBD - 需先完成以下最小垂直切片并经人工实机验收`
- **黄金样板定义**：
  1. Tauri 2 透明无边框置顶舞台窗在 Windows 上正常启动，支持像素级 Alpha 鼠标穿透与拖拽移动，空闲自动降帧；
  2. 至少 1 套 **VRM** 或 **Live2D** 模型在舞台窗中丝滑渲染并响应统一 `PetState`（`idle / thinking / coding / waiting_approval / done / error`）；
  3. `pawchan-bridge` Rust 本地服务 + `pawchan-hook` Rust CLI 成功接收至少 1 个真实 Harness（如 Claude Code / Codex / DSH）的事件，触发桌宠状态切换与悬浮审批/提醒气泡。

## 硬禁忌与反例清单（Negative Examples）

- **禁止 1（协议污染）**：严禁直接引入或打包 `AGPL-3.0` / `GPL-3.0` 代码依赖（如 `banana-live2d-player`）进入主仓库；LangCore 2D 兼容必须走纯净室自研 WebGL2 渲染器读取公开 JSON schema。
- **禁止 2（素材侵权）**：严禁将社区 `CC BY-NC-SA` 或禁止再分发的 AI 娘模型文件提交进本仓库；仓库本体只保留原创/自由许可占位角色，社区模型一律通过导入规范与原始源拉取。
- **禁止 3（重蹈单体臃肿覆辙）**：严禁在主程序内硬编码自研 OCR、内嵌 Python 运行时或数千行 Win32 操机脚本；Phase 2 重 B 能力（操机/看屏/投喂）必须通过可选模块或外部 MCP（如 `agent-desktop`）按需加载。
- **禁止 4（全屏透明单体窗）**：严禁把舞台、审批卡、设置页全塞进一个全屏透明 WebView；必须采用 Tauri 2 多窗体解耦（紧凑舞台窗 + 按需浮窗 + 可关闭控制台窗）。
- **禁止 5（跳过样板铺大摊子）**：在黄金垂直切片跑通验收前，禁止提前编写 Phase 2 代码（工坊书架、记忆天气、梦境碎片、多宠同屏）。

## 验收底线

- **算通过**：
  - Rust workspace（`crates/*` + `src-tauri`）与前端工程编译/类型检查通过、核心协议与记忆单测通过；
  - 黄金样板在 Windows 桌面实机演示透明穿透、至少一种 2D/3D 角色渲染、至少一条真实 Harness 事件链路和可读 Markdown 记忆读写；
  - 安装包保持轻量，且无未授权第三方素材或协议冲突依赖。
- **绝不算通过**：
  - 仅有静态页面或 Mock 状态机、无法接入真实本地 Harness；
  - 舞台透明区域吞掉桌面鼠标点击，或空闲状态下持续高 GPU 占用；
  - 引入与 `MITNC-1.1` 冲突的强传染开源代码或擅自打包画师禁转模型。
