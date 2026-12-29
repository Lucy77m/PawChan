# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-29

## 当前阶段目标

- **M1（基线跑通与黄金垂直切片）已完成、已通过隔离原生 Windows 实机验收并归档**；当前处于 M1→M2 之间，等待确认后启动 **M2：多 Harness 大一统 + AI 娘生态 MVP**。M1 完整记录见 `plans/archive/CURRENT_20261229-1850.md`。

## 本阶段范围与不做项

- **下一阶段（M2）候选范围**：
  - 补齐 DeepSeek Harness (`dsh`)、Claude Code、Codex、Antigravity 的一键安装/备份/卸载器；
  - `PetWindow` 悬浮额度/余额环 + 活跃模型自动变身 / 锁定本命；
  - 首次启动社区 AI 娘合规导入向导（复用 `registry/` + `license_acceptance.rs`）；
  - `PetWindow` 空闲降帧与全屏/离电省电；品牌视觉与文案初步替换为 PawChan。
- **暂不做**：M3 的 ACP 大脑/可读 Markdown 记忆/Meuxe UI 精修，M4 的 LangCore 2D、重型 MCP 操机与书架/记忆天气；未获用户确认前不扩展范围。

## 进度勾选（Progress）

- [x] 对齐 `SPEC.md` 中的目标、受众与禁忌
- [x] 完成 1 个最小垂直切片（黄金样板）并经隔离原生 Windows 实机验收
- [x] M1 Rust Harness Bridge + `pawchan-hook` + Claude Code Hook 安装/处理器 + 前端状态/审批 UI 落盘并全量验证
- [ ] M2：多 Harness 一键安装/备份/卸载器（DSH / Claude Code / Codex / Antigravity）
- [ ] M2：额度/余额环、活跃模型自动变身与锁定本命
- [ ] M2：社区 AI 娘合规导入向导
- [ ] M2：空闲降帧/省电与 PawChan 品牌视觉文案替换

## 踩坑与发现（Findings）

- **本机环境**：Rust 已存在于 `D:/Tools/Rust/cargo/bin`（1.101.0）；Node v24.22.3 / npm 11.19.1；Rust `cargo test` 含 lib 1264 passed、`pawchan-hook` bin 8 passed、集成测试 7 passed，clippy `--lib`/`--bin pawchan-hook` 均通过。
- **Cubism Core 限制**：`scripts/prepare-cubism-core.mjs` 要求自备授权 Live2D Cubism Core 5.1.0，未下载/伪造；需要真实 Live2D 渲染或打包时按 `docs/desktop-build.md` 本地提供被 gitignore 的 Core。隔离验收可用 `--mode steam` + `KOKORO_STEAM_NO_LIVE2D=1` 走内置 VRM。
- **隔离原生验收方法**：`KOKORO_TEST_DATA_ROOT` + 临时 WebView2 profile + WebView2 CDP；EULA 同意 fixture 照搬 `scripts/run-chat-lifecycle-native.ps1`；不读写用户真实 `%APPDATA%/com.chyin.kokoro`。
- **Claude Code 配置零触达原则**：验证真实 Claude Code 时仅使用临时 `--settings` 文件并设置 `CLAUDE_CONFIG_DIR` 到临时目录，不修改用户 `~/.claude`；验收脚本对比了 `~/.claude` 快照前后一致。
- **`.gitignore`**：上游 `bin/` 规则会误忽略 `src-tauri/src/bin/pawchan-hook.rs`，已添加 `!src-tauri/src/bin/` 例外。
- **Windows fail-open 计时**：`pawchan-hook` 事件连接预算 80ms、总预算 150ms，被拒绝连接约 90–115ms 退出 0；集成测试用互斥锁串行启动子进程避免抖动。
- **上游小日志问题**：隔离 debug 启动时 `bundled character catalog` 因相对 `characters` 路径 fallback 记录 `os error 3`，不影响内置 VRM 默认模型与 Harness 验收，留待后续修复。

## 关键决策与验证证据（Decisions & Verification）

- **已拍板决策**：
  1. 项目 PawChan / MIT 协议，保留上游 `chyinan` 版权与 `THIRD_PARTY_NOTICES.md`；
  2. 黄金样板路径已回填 `plans/SPEC.md`；M1 记录归档于 `plans/archive/CURRENT_20261229-1850.md`；
  3. 不触碰用户真实 Claude Code 配置与真实 app profile，仅在隔离 profile 中做原生验收。
- **最近一次验证（2026-12-29）**：
  - 前端：`npm install`、`npm run check:ipc`、`npm test`（159 文件 / 1767 passed / 7 skipped）、`npm run build` 全通过；
  - Rust：`cargo test` 全绿（1264 lib + 8 hook bin + 7 integration）、`cargo clippy --lib -- -D warnings` 与 `--bin pawchan-hook -- -D warnings` 通过；
  - 隔离原生 GUI：真实 Tauri 窗口 + Tsumugi VRM（420×560 canvas）渲染，真实 Claude Code 2.1.358 Hook 触发 `PetWindow` 状态胶囊与 `BubbleWindow` 状态卡；Codex coding 事件显示子代理；`PermissionRequest` 审批卡 GUI 点击 `Allow`/`Deny` 回写 Hook stdout；idle 清空浮层；产物 `%USERPROFILE%\AppData\Local\Temp\pawchan-m1-e2e-out-20261229094843\report.json` 全部通过，`userClaudeHomeUnchanged=true`。

## 下个窗口续接一句话（Next Handoff）

- 如果现在开新窗口，第一步直接：确认启动 M2（优先多 Harness 安装/备份/卸载器，复用已落地的 `src-tauri/src/harness/` 与 `pawchan-hook` 协议），继续遵守 MIT 依赖、隔离验收与不修改用户真实 `~/.claude` / Codex 配置的约束；如需 Live2D 实机或打包，先自备授权 Cubism Core。
