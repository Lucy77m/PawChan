# 多 Harness 桥接协议 & 统一舞台（含纯净室 LangCore 2D）规范

## 1. Rust 多 Harness 桥接层（`src-tauri/src/harness/`）

### 1.1 安全与可靠性底线
- **仅监听本机回环**：`127.0.0.1:<port>`，启动时原子写入 `runtime.json`（含端口、随机 32 字节 Bearer Token、PID）。
- **Fail-Open 铁律**：`pawchan-hook`（Rust 原生二进制，冷启动 `<5ms`）在读不到 `runtime.json`、连接被拒或超过 `150ms` 时立即静默退出码 `0`，绝不卡死宿主 Agent。
- **配置无损可回滚**：控制台一键开启某家 Harness 适配时，自动把原配置文件备份到 `PawChan/backups/<harness>-<timestamp>.json`，并支持一键干净卸载。

### 1.2 统一事件模型（Pet Protocol v1）
所有 Harness 适配器都上报统一 JSON 到 `POST /v1/harness/events`：

```json
{
  "harness": "claude-code | codex | antigravity | deepseek-harness | openclaw | hermes | cursor | opencode",
  "session_id": "sess_123",
  "model_name": "deepseek-v4-pro",
  "state": "idle | thinking | reading | coding | running_tool | subagent_juggle | compacting | waiting_approval | done | error",
  "summary": "Running cargo test --workspace",
  "active_subagents": 2,
  "timestamp": "2026-12-29T09:00:00Z"
}
```

### 1.3 双向审批（`POST /v1/harness/approvals`）
- **真·桌面一键审批**（支持阻塞 Hook 的平台，如 Claude Code `PermissionRequest`）：
  1. `pawchan-hook` 发起阻塞请求并等待结果（默认超时 120s）；
  2. Rust `ApprovalBroker` 在内存中登记 `oneshot` 通道，并通过 Tauri 事件驱动 `BubbleWindow.tsx` 弹出 Meuxe 风格悬浮审批卡（工具名 + 精简参数 + `Allow` / `Deny` 按钮 + 倒计时）；
  3. 用户点击后立即写回 JSON 给 `pawchan-hook` 的 stdout，宿主无感放行或拦截。
- **优雅降级**（暂不支持阻塞回传的平台）：直接显示「提醒气泡 + 一键聚焦回对应终端/应用窗口」。

### 1.4 首批 4 大核心 Harness 适配计划
1. **DeepSeek Harness (`dsh`)**：独立薄 Cordis 插件 `integrations/dsh-plugin-pawchan/`，订阅会话状态 + 余额接口，支持 `dsh plugin add` 或控制台一键挂载。
2. **Claude Code**：向 `~/.claude/settings.json` 合并 `PreToolUse` / `PostToolUse` / `PermissionRequest` / `Stop` Hooks，调用 `pawchan-hook`。
3. **Codex**：向 `~/.codex/hooks.json` 合并全生命周期 Hooks（含 `SubagentStart/Stop`、`PreCompact`）+ 本地会话/额度读取。
4. **Antigravity**：合并 `PreInvocation` / `PostToolUse` / `Stop` Hooks + 额度/状态监控。

---

## 2. 统一舞台与 AI 娘角色包（含纯净室 MIT LangCore 2D）

### 2.1 三格式统一舞台（`src/features/avatar/`）
在 `Kokoro-Engine` 现有 `features/live2d/` 与 `features/vrm/` 之上抽象统一控制接口 `StageController`，M1–M4 逐步实现三引擎全兼容：

| 格式 | 渲染位置 | 协议合规要点 |
|---|---|---|
| **Live2D Cubism** | `src/features/live2d/`（底座已有） | 严禁把专有 `live2dcubismcore.min.js` 提交进 Git；沿用上游按条款本地加载机制 |
| **3D VRM** | `src/features/vrm/`（底座已有） | Three.js + `@pixiv/three-vrm`（纯 MIT），原生支持 VRM 0.x / 1.0 表情、口型与程序化呼吸 |
| **LangCore 2D** | `src/features/langcore/`（**纯净室自研**） | **严禁引入 AGPL 的 `banana-live2d-player`**；自行用 TypeScript + WebGL2 读取社区公开的 `langcore.json` + `pack.json`（表情参数、眼动 `eyeGaze`）+ `rig.json`（`head9Axis` 九向形变）+ `parts/` 分层贴图，100% 纯 MIT |

### 2.2 AI 娘自动变身 & 锁定本命（Phase 1 单宠模式）
- 角色包清单扩展 `harness_matchers`（如 `deepseek*` → 大肥鱼、`gpt*`/`codex*` → GPT 龙娘、`gemini*` → Gemini 猫猫、`claude*` → Claude 娘）。
- 默认开启 **自动跟随活跃模型变身**（走 Kokoro 后端串行化的 activation owner 防止并发竞态）；用户可在托盘或右键菜单一键 **锁定本命角色**。

### 2.3 社区 AI 娘合规导入向导（复用 Kokoro `registry/` + `license_acceptance.rs`）
- 主仓库**零非商二创素材**；
- 首次启动和角色市场提供「社区角色导入向导」：
  - 支持直接拖拽本地 `.vrm` / Live2D 目录 / LangCore 角色包；
  - 支持粘贴社区开源仓库链接（例如大肥鱼 VRM、LangCore AI 娘美/中模型库等），由用户本地直接拉取；
  - 复用 `license_acceptance.rs`，在导入前**强制展示原画/建模师署名与原始许可协议**（如 `CC BY-NC-SA 4.0` 或禁止二次分发提示），并在角色卡页面永久保留致谢。
