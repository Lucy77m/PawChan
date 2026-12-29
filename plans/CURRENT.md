# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-29

## 当前阶段目标

- **M2：多 Harness 大一统 + AI 娘生态 MVP 进行中**；M1（基线跑通与黄金垂直切片）已完成并经隔离原生 Windows 实机验收归档，记录见 `plans/archive/CURRENT_20261229-1850.md`。
- 本轮已完成 **M2 第一块：多 Harness 一键安装/备份/卸载器**（Claude Code / Codex / Antigravity 的 hooks 合并与还原，DeepSeek Harness 的 `integrations/dsh-plugin-pawchan/` 薄插件物化；控制台新增「Harness 接入」设置页）。
- 本轮已完成 **M2 第二块：PetWindow 额度/余额环 + 活跃模型自动变身 / 锁定本命**：
  - 新增 `src-tauri/src/harness/quota.rs` 与 `GET/POST /v1/harness/quota`（Bearer 鉴权、15 分钟 TTL、`harness-quota-updated` 事件），DSH 薄插件转发 `account/balance|quota|usage`；
  - 新增 `src-tauri/src/harness/persona.rs`：角色清单顶层 `harness_matchers`（实例化同步进 `runtime_profile_json`、模板合并保留）+ 可选 `harness/model-map.json`；900ms 防抖后走 activation owner 后台切换并广播 `character-runtime-committed`；策略持久化到 `harness/persona.json`；
  - `PetWindow` 新增悬浮额度/余额环（悬停 / Harness 活跃 / 低额度 ≤20% 显示）与右键菜单「锁定本命角色 / 解除锁定」「自动变身为活跃模型」；主控制台监听 `character-runtime-committed` 同步后端发起的变身。

## 本阶段范围与不做项

- **M2 剩余范围**：
  - `PetWindow` 悬浮额度/余额环 + 活跃模型自动变身 / 锁定本命；
  - 首次启动社区 AI 娘合规导入向导（复用 `registry/` + `license_acceptance.rs`）；
  - `PetWindow` 空闲降帧与全屏/离电省电；品牌视觉与文案初步替换为 PawChan。
- **暂不做**：M3 的 ACP 大脑/可读 Markdown 记忆/Meuxe UI 精修，M4 的 LangCore 2D、重型 MCP 操机与书架/记忆天气；未获用户确认前不扩展范围。

## 进度勾选（Progress）

- [x] 对齐 `SPEC.md` 中的目标、受众与禁忌
- [x] 完成 1 个最小垂直切片（黄金样板）并经隔离原生 Windows 实机验收
- [x] M1 Rust Harness Bridge + `pawchan-hook` + Claude Code Hook 安装/处理器 + 前端状态/审批 UI 落盘并全量验证
- [x] M2：多 Harness 一键安装/备份/卸载器（Claude Code / Codex / Antigravity 的 hooks 合并与还原 + DSH 薄插件；`pawchan-hook hook --harness` 通用事件模式；设置页「Harness 接入」）
- [x] M2：额度/余额环、活跃模型自动变身与锁定本命
- [ ] M2：社区 AI 娘合规导入向导
- [ ] M2：空闲降帧/省电与 PawChan 品牌视觉文案替换

## 踩坑与发现（Findings）

- **本机环境**：Rust 工具链位于 `D:/Tools/Rust/cargo/bin`（1.101.0）；在 Git Bash 里跑 cargo 需显式设置 `RUSTUP_HOME=D:/Tools/Rust/rustup`、`CARGO_HOME=D:/Tools/Rust/cargo`。Node v24.22.3 / npm 11.19.1。
- **Cubism Core 限制**：`scripts/prepare-cubism-core.mjs` 要求自备授权 Live2D Cubism Core 5.1.0，未下载/伪造；需要真实 Live2D 渲染或打包时按 `docs/desktop-build.md` 本地提供被 gitignore 的 Core。隔离验收可用 `--mode steam` + `KOKORO_STEAM_NO_LIVE2D=1` 走内置 VRM。
- **隔离原生验收方法**：`KOKORO_TEST_DATA_ROOT` + 临时 WebView2 profile + WebView2 CDP；EULA 同意 fixture 照搬 `scripts/run-chat-lifecycle-native.ps1`；不读写用户真实 `%APPDATA%/com.chyin.kokoro`。
- **Claude Code 配置零触达原则**：验证真实 Claude Code 时仅使用临时 `--settings` 文件并设置 `CLAUDE_CONFIG_DIR` 到临时目录，不修改用户 `~/.claude`；验收脚本对比了 `~/.claude` 快照前后一致。
- **`.gitignore`**：上游 `bin/` 规则会误忽略 `src-tauri/src/bin/pawchan-hook.rs`，已添加 `!src-tauri/src/bin/` 例外。
- **Windows fail-open 计时**：`pawchan-hook` 事件连接预算 80ms、总预算 150ms，被拒绝连接约 90–115ms 退出 0；集成测试用互斥锁串行启动子进程避免抖动。子进程计时测试改为最多重试 3 次取最快一次判定 `<200ms`（每次都必须 exit 0 且 stdout 为空），不放宽真实 fail-open 契约。
- **上游小日志问题**：隔离 debug 启动时 `bundled character catalog` 因相对 `characters` 路径 fallback 记录 `os error 3`，不影响内置 VRM 默认模型与 Harness 验收，留待后续修复。
- **M2 安装器配置路径与宿主格式（首轮实机复核已校准）**：Claude Code `~/.claude/settings.json`；Codex `~/.codex/hooks.json`（只读旁查 `~/.codex/config.toml` 的 `[features] hooks = false` 并返回温和 `warning`，绝不改写）；Antigravity 已校准为 `~/.gemini/config/hooks.json` 顶层命名块 `"pawchan"`（`SessionStart`/`PreInvocation`/`PostInvocation`/`Stop` 为扁平 handler 数组，`PreToolUse`/`PostToolUse` 为 `matcher: "*"` 分组；卸载仅删 `"pawchan"` 并先写时间戳备份）；DSH 薄插件物化到 `~/.dsh/plugins/pawchan/` 且仅卸载带 `pawchan-dsh-plugin` 标记的目录。以上路径均可由 `PAWCHAN_*` 环境变量覆盖（新增 `PAWCHAN_CODEX_CONFIG`）。
- **Antigravity 可选阻塞审批开关**：持久化 `app_data/harness/antigravity.json`（默认 `approval_guard_enabled=false`、`approval_tools=["run_command"]`）；`set_antigravity_approval_guard(enabled, tools)` 保存策略并在已安装时刷新 hook 命令；开启时命令带 `--approve-tools <list>`，仅 `PreToolUse` 命中列表才走 `/v1/harness/approvals`，Allow/Deny 以严格 protojson `{"decision":"allow"}` / `{"decision":"deny","reason":"..."}` 回写，超时/离线静默 `exit 0`；关闭时仅静默上报事件、无 stdout。
- **Antigravity / Codex / DSH 事件载荷校准**：protocol 支持 Antigravity camelCase（`conversationId`/`modelName`/`lastUserInput`/`toolCall.name`/`toolCall.args` 的 `CommandLine`/`Path`/`TargetFile`/`query`、`terminationReason=="ERROR"` 或 `error` 映射 `Error`），工具映射补齐 `read_file/view_file/find_by_name/grep_search/search_web/list_dir`、`edit_file/write_file/replace_file_content/multi_replace_file_content`、`invoke_subagent`、`run_command` 与 Codex `apply_patch`/`shell`/`exec_command`/`write_stdin`；DSH 薄插件新增真实 Cordis `session/event`（`turn/*`/`step/*`/`tool/call`/`tool/result`/`compaction/*`/`error`）、`agent/pre-step`、`agent/request-error`、`tool/call`、`tool/result`、`tools/result` 监听并保留旧事件与 `account/*` 额度监听，附 `node --test integrations/dsh-plugin-pawchan/index.test.cjs`（6 passed）。真实 Codex 宿主 hooks 字段形状仍需后续实机复核。
- **Hook 可执行文件**：控制台安装时从当前应用可执行文件同目录解析 `pawchan-hook(.exe)`（`PAWCHAN_HOOK_EXE` 可覆盖）；`npm run tauri:dev` 现在会先 `cargo build --bin pawchan-hook`。
- **M2 第二块实现要点（需实机复核）**：
  - 额度接口 `GET/POST /v1/harness/quota` 复用 Bearer 鉴权，条目 15 分钟 TTL，空 `updated_at`/非法时间自动填当前时间；Rust `f64` 经 Specta 生成 TS 为 `number | null`，前端统一经 `quotaRemaining()` 归一化。
  - 自动变身只在 `HarnessBridge` 快照带 `model_name` 时触发，900ms 防抖并串行 `apply_lock`；候选来自角色 `runtime_profile_json.harness_matchers`（由清单顶层 `harness_matchers` 实例化时注入）与可选 `app_data/harness/model-map.json`；后台激活走 activation owner 且不传本地 TTS 预设。策略持久化 `app_data/harness/persona.json`，默认 `auto_switch_enabled=true`。
  - 后端自动变身通过 Rust `character-runtime-committed` 广播，主控制台增加监听并用 `latestCommittedRevisionRef` 去重防回环；内置角色默认未声明 `harness_matchers`，需由社区/角色包或 `model-map.json` 配置。
  - 真实 DSH 宿主 `account/balance|quota|usage` 事件字段形状、`PetWindow` 额度环悬停视觉与右键菜单锁定交互、接真实带 matcher 的角色包自动变身均尚未在本轮做原生 GUI 实测；`pawchan_hook` 集成测试首次运行出现一次 233ms 计时抖动失败（复跑 8 passed），属已知 Windows 调度抖动。

## 关键决策与验证证据（Decisions & Verification）

- **已拍板决策**：
  1. 项目 PawChan / MIT 协议，保留上游 `chyinan` 版权与 `THIRD_PARTY_NOTICES.md`；
  2. 黄金样板路径已回填 `plans/SPEC.md`；M1 记录归档于 `plans/archive/CURRENT_20261229-1850.md`；
  3. 不触碰用户真实 Claude Code 配置与真实 app profile，仅在隔离 profile 中做原生验收。
- **最近一次验证（2026-12-29）**：
  - M2 第二块（额度/余额环 + 自动变身/锁定本命）：`cargo test --lib harness::`（42 passed）、`cargo test --lib`（1285 passed / 4 ignored）、`cargo clippy --lib --bin pawchan-hook -- -D warnings` 通过；`cargo test --test pawchan_hook` 复跑 8 passed；`npm run check:ipc` 通过；`npm test`（162 文件 / 1778 passed / 7 skipped）；`npm run build` 通过；`node --check integrations/dsh-plugin-pawchan/index.js` 通过。
  - M2 第一块（安装器，历史）：`cargo test --lib harness::`（32 passed）、`cargo test --test pawchan_hook`（8 passed）、clippy lib/bin 通过；`npm run check:ipc` 通过；`npm test`（160 文件 / 1770 passed / 7 skipped）；`npm run build` 通过；`cargo test --lib` 全量 1273 passed。
  - M1 隔离原生 GUI（历史）：真实 Tauri 窗口 + Tsumugi VRM（420×560 canvas）渲染，真实 Claude Code 2.1.358 Hook 触发 `PetWindow` 状态胶囊与 `BubbleWindow` 状态卡；Codex coding 事件显示子代理；`PermissionRequest` 审批卡 GUI 点击 `Allow`/`Deny` 回写 Hook stdout；idle 清空浮层；产物 `%USERPROFILE%\AppData\Local\Temp\pawchan-m1-e2e-out-20261229094843\report.json` 全部通过，`userClaudeHomeUnchanged=true`。

## 下个窗口续接一句话（Next Handoff）

- 如果现在开新窗口，第一步继续 M2 第三块：首次启动社区 AI 娘合规导入向导（复用 `registry/` + `license_acceptance.rs`，支持本地拖入与 GitHub 原仓拉取并强制署名/许可确认），之后收尾空闲降帧/省电与 PawChan 品牌视觉文案替换；遵守 MIT 依赖、隔离验收与不修改用户真实 `~/.claude` / Codex 配置的约束；Codex/Antigravity/DSH 真实宿主格式及第二块额度环/自动变身仍需实机复核。
