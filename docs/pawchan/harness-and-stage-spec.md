# 多 Harness 桥接协议 & 统一舞台（含纯净室 LangCore 2D）规范

## 1. Rust 多 Harness 桥接层（`src-tauri/src/harness/`）

### 1.1 安全与可靠性底线
- **仅监听本机回环**：`127.0.0.1:<port>`，启动时原子写入 `runtime.json`（含端口、随机 32 字节 Bearer Token、PID）。
- **Fail-Open 铁律**：`pawchan-hook`（Rust 原生二进制）在读不到 `runtime.json`、连接被拒或等待超过 `150ms` 时立即静默退出码 `0`，整体须在 `<200ms` 内退出，绝不卡死宿主 Agent（2026-12-31 安装版实测 5 次：首次冷启动约 238ms，其后热跑 7–11ms；冷启动达标仍待优化）。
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
- **非阻塞提醒（不支持阻塞回传的平台）**：不参与 Allow/Deny 审批，只显示「提醒气泡 + 一键聚焦回对应终端/应用窗口」，用户需回到宿主自行处理权限。

### 1.4 首批 4 大核心 Harness 适配计划
1. **DeepSeek Harness (`dsh`)**：独立薄 Cordis 插件 `integrations/dsh-plugin-pawchan/`，订阅会话状态 + 账户余额/额度事件（`account/balance`、`account/quota`、`account/usage`）并上报到额度接口，支持 `dsh plugin add` 或控制台一键挂载。
2. **Claude Code**：向 `~/.claude/settings.json` 合并 `PreToolUse` / `PostToolUse` / `PermissionRequest` / `Stop` Hooks，调用 `pawchan-hook`。
3. **Codex**：向 `~/.codex/hooks.json` 合并全生命周期 Hooks（含 `SubagentStart/Stop`、`PreCompact`）+ 本地会话事件读取。
4. **Antigravity**：合并 `PreInvocation` / `PostToolUse` / `Stop` Hooks + 状态监控。

### 1.5 额度 / 余额上报接口（`GET/POST /v1/harness/quota`）

- 鉴权与事件接口一致（Bearer Token）；`POST` 接收 `HarnessQuotaReport`：

```json
{
  "harness": "deepseek-harness",
  "provider": "deepseek",
  "model_name": "deepseek-v4-pro",
  "kind": "balance",
  "remaining": 42.5,
  "limit": null,
  "unit": "CNY",
  "resets_at": null,
  "label": "DeepSeek 余额"
}
```

- `kind = "quota"` 搭配 `limit` 时按 `remaining / limit` 绘制百分比环，`kind = "balance"` 无 `limit` 时显示余额数值环；同 `(harness, provider)` 覆盖更新，默认 15 分钟过期；更新通过 `harness-quota-updated` 事件广播给 `PetWindow`。

---

## 2. 统一舞台与 AI 娘角色包（含纯净室 MIT LangCore 2D）

### 2.1 三格式统一舞台（`src/features/avatar/`）
在 `Kokoro-Engine` 现有 `features/live2d/` 与 `features/vrm/` 之上抽象统一控制接口 `StageController`，M1–M4 逐步实现三引擎全兼容：

| 格式 | 渲染位置 | 协议合规要点 |
|---|---|---|
| **Live2D Cubism** | `src/features/live2d/`（底座已有） | 严禁把专有 `live2dcubismcore.min.js` 提交进 Git；沿用上游按条款本地加载机制 |
| **3D VRM** | `src/features/vrm/`（底座已有） | Three.js + `@pixiv/three-vrm`（纯 MIT），原生支持 VRM 0.x / 1.0 表情、口型与程序化呼吸 |
| **LangCore 2D** | `src/features/langcore/`（**纯净室自研**） | **严禁引入 AGPL 的 `banana-live2d-player`**；自行用 TypeScript + WebGL2 读取社区公开的 `rig.json`（画布尺寸、枢轴与 `parts[]`）+ `parts/` 分层贴图，`pack.json` / `langcore.json` 只取名称与署名，角色目录内的 `LICENSE.md` 原文在导入确认页展示并随模型保存；表情、眼动、转头与物理摆动由部件命名和枢轴推导，100% 纯 MIT |

### 2.2 AI 娘自动变身 & 锁定本命（Phase 1 单宠模式）
- **匹配来源（二选一或叠加）**：
  1. 角色包清单 `character.json` 顶层新增可选 `harness_matchers`（实例化时同步写入角色 `runtime_profile_json`，并在模板升级三方合并中保留）：大小写不敏感 glob（`*`、`?`），支持 `harness:<kind>` 按 Harness 类型匹配，例如 `["deepseek*"]`、`["gpt*", "codex*"]`、`["gemini-*"]`、`["claude-*"]`；精确模型名优先，其次字面量更长者，同分按角色 id 字典序稳定决胜。
  2. 可选本地映射 `app_data/harness/model-map.json`（`{"deepseek*": "dafeiyu"}`），仅对已存在角色生效。
- **自动变身（默认开启）**：`HarnessBridge` 收到带 `model_name` 的快照后经 900ms 防抖调用后端串行化 activation owner（`ActivationCoordinator` prepare/commit，后台切换不弹本地 TTS 确认、不传本地预设），提交成功后广播 `character-runtime-committed`，`PetWindow` 与主控制台同步切换到新角色；同一模型只评估一次，用户手动换角色不会被同一模型反复覆盖。
- **锁定本命**：`PetWindow` 右键菜单提供「锁定本命角色 / 解除本命锁定」与「自动变身为活跃模型」开关；策略持久化于 `app_data/harness/persona.json`（`auto_switch_enabled` 默认 `true`，`locked_character_id` 默认为空）；锁定期间自动变身暂停，解除后按当前快照立即重新评估。
- **额度/余额环**：`PetWindow` 右下角在悬停、Harness 活跃或额度偏低（≤20%）时淡入显示环形额度/余额与详情胶囊；`PetWindow` 右键菜单与主控制台状态随自动变身实时刷新。

### 2.3 社区 AI 娘合规导入向导（复用 Kokoro `registry/` + `license_acceptance.rs`）
- 主仓库**零非商二创素材**；
- 首次启动和角色市场提供「社区角色导入向导」：
  - 支持直接拖拽本地 `.vrm` / Live2D 目录 / LangCore 角色包；
  - 支持粘贴社区开源仓库链接（例如大肥鱼 VRM、LangCore AI 娘美/中模型库等），由用户本地直接拉取；
  - 复用 `license_acceptance.rs`，在导入前**强制展示原画/建模师署名与原始许可协议**（如 `CC BY-NC-SA 4.0` 或禁止二次分发提示），并在角色卡页面永久保留致谢。
