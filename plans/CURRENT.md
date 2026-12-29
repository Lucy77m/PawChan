# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-30

## 当前阶段目标

- **M3：Meuxe 精华融合，四块代码已完成**（用户于 2026-12-29 确认开始）；真实 ACP Agent 按用户决定不测，标「未实测」：
  - `src-tauri/src/acp/`：把本机 Claude Code / Codex / OpenCode（或自定义 ACP Agent）作为可选对话引擎，入口在「模型与 API → 新增服务商 → 本机 Agent（ACP）」；
  - `src-tauri/src/markdown_memory/` + `src/features/notebook/`：`PARTNER.md` / `soul.md` / 每日页面双向镜像与「我们的小本子」页面；
  - `src/features/pet/pet-surface.css`：气泡、审批卡、胶囊输入框、状态胶囊、右键菜单统一样式，跟随系统浅色/深色；
  - `src-tauri/src/harness/{mood,presence,companion}.rs`：有因情绪与离开归来问候。
- **M2：多 Harness 大一统 + AI 娘生态 MVP，功能与隔离验收已完成**（未实测项见「M2 收尾验收」）；M1（基线跑通与黄金垂直切片）已完成并经隔离原生 Windows 实机验收归档，记录见 `plans/archive/CURRENT_20261229-1850.md`。
- 本轮已完成 **M2 第一块：多 Harness 一键安装/备份/卸载器**（Claude Code / Codex / Antigravity 的 hooks 合并与还原，DeepSeek Harness 的 `integrations/dsh-plugin-pawchan/` 薄插件物化；控制台新增「Harness 接入」设置页）。
- 本轮已完成 **M2 第二块：PetWindow 额度/余额环 + 活跃模型自动变身 / 锁定本命**：
  - 新增 `src-tauri/src/harness/quota.rs` 与 `GET/POST /v1/harness/quota`（Bearer 鉴权、15 分钟 TTL、`harness-quota-updated` 事件），DSH 薄插件转发 `account/balance|quota|usage`；
  - 新增 `src-tauri/src/harness/persona.rs`：角色清单顶层 `harness_matchers`（实例化同步进 `runtime_profile_json`、模板合并保留）+ 可选 `harness/model-map.json`；900ms 防抖后走 activation owner 后台切换并广播 `character-runtime-committed`；策略持久化到 `harness/persona.json`；
  - `PetWindow` 新增悬浮额度/余额环（悬停 / Harness 活跃 / 低额度 ≤20% 显示）与右键菜单「锁定本命角色 / 解除锁定」「自动变身为活跃模型」；主控制台监听 `character-runtime-committed` 同步后端发起的变身。

## 本阶段范围与不做项

- **M2 剩余范围**：无；只剩下面列出的未实测项。
- **暂不做**：M4 的 LangCore 2D、重型 MCP 操机与书架/记忆天气；未获用户确认前不扩展范围。

## 进度勾选（Progress）

- [x] 对齐 `SPEC.md` 中的目标、受众与禁忌
- [x] 完成 1 个最小垂直切片（黄金样板）并经隔离原生 Windows 实机验收
- [x] M1 Rust Harness Bridge + `pawchan-hook` + Claude Code Hook 安装/处理器 + 前端状态/审批 UI 落盘并全量验证
- [x] M2：多 Harness 一键安装/备份/卸载器（Claude Code / Codex / Antigravity 的 hooks 合并与还原 + DSH 薄插件；`pawchan-hook hook --harness` 通用事件模式；设置页「Harness 接入」）
- [x] M2：额度/余额环、活跃模型自动变身与锁定本命
- [x] M2.3：社区 AI 娘合规导入向导（`be671b8`）
- [x] M2.4A：空闲降帧、离电与全屏省电（`b012831`）
- [x] M2.4B：PawChan 品牌视觉文案替换
- [x] M2：额度环、自动变身、社区导入与省电的隔离实机验收
- [x] M3.1：ACP 对话引擎与设置页（脚本化 Agent 已在真实窗口走通；真实 Agent 未实测）
- [x] M3.2：Markdown 记忆镜像与小本子
- [x] M3.3：有因情绪与归来问候
- [x] M3.4：气泡、审批卡、胶囊输入框与悬停交互精修

## 踩坑与发现（Findings）

- **禁止用用户的账号做测试**：不得用用户本人的任何账号、登录态或额度测试，**尤其是 Claude 与 Antigravity**（用户 2026-12-30 明确要求，避免账号风险）。包括启动已登录的 Claude Code / Codex / Antigravity / OpenCode 等宿主或 ACP Agent 发起真实请求，也包括复制其凭据到隔离目录。改用脚本模拟，测不到的标「未实测」。
- **跑 `cargo test` 必须先设 `KOKORO_TEST_DATA_ROOT`**：上游单测不设它时会写入真实 `%APPDATA%/com.chyin.kokoro`（`active_character_id.json`、`current_conversation_id.json`、`failure_events.jsonl`）。2026-12-29 已发生过，目录内目前只见测试值，未删除，待用户决定。
- **品牌替换边界（M2.4B）**：
  - 只换用户看得到的名称、标志与图标；标志源文件是 `src-tauri/icons/icon.svg`（自制，MIT），改后用 `npx tauri icon src-tauri/icons/icon.svg -o src-tauri/icons` 重新生成，`logo.png` 是它的 1024px 版本。
  - 刻意保留：identifier `com.chyin.kokoro` 与数据目录、`KokoroDB`、`kokoro_*` 存储键、`.kokoro` 备份扩展名、`KOKORO_*` 环境变量、MOD 全局 `Kokoro`、官方内容库来源、角色 Kokoro 本身、模型署名与 EULA 正文（改正文会让用户重新同意）。因此 PawChan 与上游 Kokoro Engine 装在同一台机器上会共用数据，且不能同时运行。
  - PawChan 还没有公开仓库和发布版：关于页不查更新（有仓库后给 `AboutTab` 传 `releaseRepo`），隐私页去掉了指向上游 issue 的按钮。MOD 接口 `check_latest_release` 仍查询上游版本，发布前要改。
  - 未动：`website/`、`.github/` 模板、`SPONSOR.md`、`flake.nix` 与上游 `docs/`，它们仍是上游内容。
- **省电测试入口**：调试构建设置 `KOKORO_TEST_POWER_FILE` 后，从该文件读离电/全屏状态（写 `battery`、`fullscreen`），不必真的拔电源或占满屏幕；正式构建不含这个入口。
- **拖放只能用 Tauri 事件**：Tauri 默认接管文件拖放，网页的 `drop` 事件和 `file.path` 都拿不到路径，要用 `getCurrentWebview().onDragDropEvent`。
- **M3 实现要点**：
  - ACP Agent 在空临时目录运行，PawChan 拒绝其工具与文件请求，并设 `PAWCHAN_HOOK_DISABLED=1`，避免桌宠对自己的大脑作出反应。Claude Code / Codex 需另装适配器 `claude-agent-acp` / `codex-acp`。
  - Markdown 镜像默认关闭；文件里的改动只在用户确认后写回，「还原文件」会留下带日期的副本。新增记忆需要已下载嵌入模型，否则报错并保留改动。
  - 小本子只存次数与时长，不存提示词、命令或文件名；情绪注入提示词时也只给次数。
  - Claude Code 新增 `PostToolUseFailure`、`StopFailure` 钩子，**已安装用户需在「Harness 接入」重装一次**才会触发报错类情绪。2 秒内的重复报错算一次。
  - 问候要求开启主动消息；启动后 20 秒内不问候，否则会早于桌宠窗口出现。空闲检测目前只有 Windows 实现，macOS/Linux 未实测。
- **实机检查别打扰用户**：测试窗口会弹到桌面，用户会顺手关掉。把窗口移到屏幕外不可靠（会漏掉主窗口和系统对话框），改为用 `CreateDesktop` 建一个私有桌面，再在里面启动应用和 Vite。点「选择文件」或外链前，先确认已经拦截住 `plugin:dialog|open` 和 `plugin:opener|*`，否则会弹到用户桌面。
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
- **M2 第二块实现要点**：
  - 额度接口 `GET/POST /v1/harness/quota` 复用 Bearer 鉴权，条目 15 分钟 TTL，空 `updated_at`/非法时间自动填当前时间；Rust `f64` 经 Specta 生成 TS 为 `number | null`，前端统一经 `quotaRemaining()` 归一化。
  - 自动变身只在 `HarnessBridge` 快照带 `model_name` 时触发，900ms 防抖并串行 `apply_lock`；候选来自角色 `runtime_profile_json.harness_matchers`（由清单顶层 `harness_matchers` 实例化时注入）与可选 `app_data/harness/model-map.json`；后台激活走 activation owner 且不传本地 TTS 预设。策略持久化 `app_data/harness/persona.json`，默认 `auto_switch_enabled=true`。
  - 后端自动变身通过 Rust `character-runtime-committed` 广播，主控制台增加监听并用 `latestCommittedRevisionRef` 去重防回环；内置角色默认未声明 `harness_matchers`，需由社区/角色包或 `model-map.json` 配置。
  - 真实 DSH 宿主 `account/balance|quota|usage` 事件字段形状未实测；`pawchan_hook` 集成测试首次运行出现一次 233ms 计时抖动失败（复跑 8 passed），属已知 Windows 调度抖动。

## 关键决策与验证证据（Decisions & Verification）

- **已拍板决策**：
  1. 项目 PawChan / MIT 协议，保留上游 `chyinan` 版权与 `THIRD_PARTY_NOTICES.md`；
  2. 黄金样板路径已回填 `plans/SPEC.md`；M1 记录归档于 `plans/archive/CURRENT_20261229-1850.md`；
  3. 不触碰用户真实 Claude Code 配置与真实 app profile，仅在隔离 profile 中做原生验收。
- **M2 收尾验收（2026-12-30，隔离真实窗口，构造数据）**：
  - 通过：额度环（悬停显示、低额度常驻、错误令牌与非法数据被拒）；自动变身（两个角色按模型切换、未知模型不变、快速抖动只落一次、锁定、解锁、关闭与重开、`model-map.json`）；社区导入（.vrm、.zip、许可未勾选不能导入、收据、署名卡）；省电实测帧率：活动 60、空闲 18、离电 30/15、全屏降帧 5、隐藏时 0，退出全屏后恢复，手动隐藏的不会被重新打开。
  - 修复：社区导入「选择文件」会弹两次、拖放无效、弹窗透字、许可提示是英文且重复、放弃的预览文件不清理（现在启动时清）；额度环文字写死中文、低额度时显示的是别家额度、数字超出卡片、重置时间从不显示、格式错误的上报返回 405（应为 400）；全屏隐藏期间改过设置，退出全屏后桌宠一直空白。
  - 自动检查：`cargo test --lib`（1360 passed / 4 ignored）、`--test pawchan_hook`（14 passed）、clippy、`npm run check:ipc`、`tsc`、`vite build` 通过；`npm test`（170 文件 / 1823 passed / 7 skipped）；DSH 插件 6 passed。
  - 未实测：用鼠标真实拖放文件（只模拟了 Tauri 拖放事件）、从 GitHub 链接下载导入、真实社区模型、真实全屏程序与拔电源、真实 Harness 上报额度、额度 15 分钟过期的实际等待、macOS/Linux。
- **M2.4B 验证（2026-12-30）**：
  - 自动检查：`cargo test --lib`（1359 passed / 4 ignored）、`--test pawchan_hook`（14 passed）、clippy、`npm run check:ipc`、`tsc`、`vite build` 通过；`npm test`（170 文件 / 1820 passed / 7 skipped）。`cargo fmt -- --check` 有既有的格式差异，本次改动未新增。
  - 隔离真实窗口（Windows，中文界面）：启动屏、主窗口与桌宠窗口标题、设置页全部页签与关于页致谢已核对，无遗漏的旧名称。
  - 未实测：安装包与安装目录、任务栏/托盘图标观感、macOS/Linux、其余五种语言的界面排版。
- **M3 验证（2026-12-30）**：
  - 自动检查：`cargo test --lib`（1359 passed / 4 ignored）、`--test pawchan_hook`（14 passed）、clippy 与 `npm run check:ipc` 通过；`npm test`（170 文件 / 1819 passed / 7 skipped）；`tsc` 与 `vite build` 通过；DSH 插件 6 passed。
  - 隔离真实窗口（Windows，steam 模式 + 内置 VRM，窗口在屏幕外）：归来问候、脚本化 ACP Agent 对话、悬停胶囊、状态胶囊与状态卡、审批 Allow/Deny 回写、担心/松口气情绪、小本子、`soul.md` 改动应用与还原均通过。
  - 未实测：真实 Claude Code / Codex / OpenCode 的 ACP 对话、真实 Claude Code 宿主触发新增钩子、新增记忆写回（缺嵌入模型）、自豪/关心情绪的真实时长触发、Live2D、macOS/Linux。
- **M2 验证（2026-12-29）**：
  - M2 第二块（额度/余额环 + 自动变身/锁定本命）：`cargo test --lib harness::`（42 passed）、`cargo test --lib`（1285 passed / 4 ignored）、`cargo clippy --lib --bin pawchan-hook -- -D warnings` 通过；`cargo test --test pawchan_hook` 复跑 8 passed；`npm run check:ipc` 通过；`npm test`（162 文件 / 1778 passed / 7 skipped）；`npm run build` 通过；`node --check integrations/dsh-plugin-pawchan/index.js` 通过。
  - M2 第一块（安装器，历史）：`cargo test --lib harness::`（32 passed）、`cargo test --test pawchan_hook`（8 passed）、clippy lib/bin 通过；`npm run check:ipc` 通过；`npm test`（160 文件 / 1770 passed / 7 skipped）；`npm run build` 通过；`cargo test --lib` 全量 1273 passed。
  - M1 隔离原生 GUI（历史）：真实 Tauri 窗口 + Tsumugi VRM（420×560 canvas）渲染，真实 Claude Code 2.1.358 Hook 触发 `PetWindow` 状态胶囊与 `BubbleWindow` 状态卡；Codex coding 事件显示子代理；`PermissionRequest` 审批卡 GUI 点击 `Allow`/`Deny` 回写 Hook stdout；idle 清空浮层；产物 `%USERPROFILE%\AppData\Local\Temp\pawchan-m1-e2e-out-20261229094843\report.json` 全部通过，`userClaudeHomeUnchanged=true`。

## 下个窗口续接一句话（Next Handoff）

- 如果现在开新窗口：M2 与 M3 已收口，下一步（M4 或准备 v0.1 预览版）由用户决定，确认前不动工。继续遵守 MIT 依赖、隔离验收与不修改用户真实 `~/.claude` / Codex 配置的约束。
