# dsh-plugin-pawchan

PawChan 的 DeepSeek Harness（`dsh`）薄桥接插件（MIT）。

- 读取本机 PawChan 的 `harness/runtime.json`（可用 `PAWCHAN_RUNTIME_FILE` 覆盖），
  将 `dsh` 会话生命周期事件按 Pet Protocol v1 上报到 `POST /v1/harness/events`。
- 插件不可用、运行时文件缺失或连接失败时静默忽略，绝不阻塞 `dsh` 宿主。
- 由 PawChan 控制台「Harness 接入」一键安装到 `~/.dsh/plugins/pawchan/`，卸载时仅移除带
  `pawchan-dsh-plugin` 标记的目录，并把旧版本备份到应用数据目录的 `backups/` 下。

## 事件映射

### `@deepseek-ai/cordis` 原生事件

| Cordis 事件 | 负载范围 | Pet Protocol `state` |
|---|---|---|
| `session/event` | `turn/start` | `thinking`（摘要取 `prompt` / `lastUserInput`） |
| `session/event` | `turn/end`（带 `error` 时为 `error`） | `done` |
| `session/event` | `step/start` / `step/end` | `thinking` |
| `session/event` | `tool/call` | `reading` / `coding` / `running_tool` / `subagent_juggle` |
| `session/event` | `tool/result` | `thinking` |
| `session/event` | `compaction/start` / `compaction/end` | `compacting` / `thinking` |
| `session/event` | `error`（及任何 `*/error`） | `error`（摘要取 `error.message`） |
| `agent/pre-step` | 预规划步骤 | `thinking` |
| `agent/request-error` | 请求失败 | `error` |
| `tool/call` | 工具调用开始 | 按工具名映射 |
| `tool/result` / `tools/result` | 工具调用结束 | `thinking` |

`session/event` 同时兼容 `{ type: "turn/start", ... }` 与 `{ event: { type: "..." }, sessionId, ... }` 两种负载形状；
`tool/call` 支持 `toolCall: { name, args }`、`{ name, arguments }` 与 `args.CommandLine / args.Path / args.TargetFile / args.query` 等参数键。
未识别的 `turn/*` / `step/*` 事件映射为 `thinking`；`tool/*` / `tools/*` 事件在事件名含 `result` 或 `after` 时按工具结果处理，否则按工具调用处理；`compaction/*` 映射为 `compacting`；其他未识别事件静默忽略，不抛出异常。

### 向后兼容事件（早期宿主 / 手动调用）

| 事件 | Pet Protocol `state` |
|---|---|
| `session/start` | `idle` |
| `user/prompt` | `thinking` |
| `tool/before` | 按工具名映射（`reading` / `coding` / `running_tool` / `subagent_juggle`） |
| `tool/after` | `thinking` |
| `session/stop` | `done` |
| `session/error` | `error` |

## 额度 / 余额上报

插件会订阅宿主的 `account/balance`、`account/quota`、`account/usage` 事件，并转发到
`POST /v1/harness/quota`，供 `PetWindow` 悬浮额度/余额环显示。也可以直接调用
`ctx.pawchan.reportQuota(...)`：

```js
ctx.pawchan.reportQuota({
  kind: "balance", // 或 "quota"
  provider: "deepseek",
  remaining: 42.5,
  limit: null,          // quota 类型可传入总额以绘制百分比环
  unit: "CNY",
  model_name: "deepseek-v4-pro",
  label: "DeepSeek",
});
```

余额上报在桥接不可用或运行时文件缺失时同样静默忽略，不会影响宿主。

## 本地自测

```bash
node --check integrations/dsh-plugin-pawchan/index.js
node --test integrations/dsh-plugin-pawchan/index.test.cjs
```
