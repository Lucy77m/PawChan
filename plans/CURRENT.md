# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-30

## 当前阶段目标

- **M4：LangCore 2D + 可选操机 + FEIXUE 灵魂层**（用户于 2026-12-30 确认开始）。上一阶段记录见 `plans/archive/`（M1–M3 已收口）。
  - M4.1 `src/features/langcore/` + `src-tauri/src/langcore/`：纯净室 MIT WebGL2 分层渲染器、本地模型库与带署名确认的导入。
  - M4.2 `src-tauri/src/desktop_control/`：agent-desktop 一键预设（默认 `--read-only`）、会改动系统的操作一律弹确认卡、拖拽投喂分流。
  - M4.3 `src-tauri/src/workshop/` + `src/features/workshop/`：书架与信物、梦境、旧书回访、记忆天气、可选多宠同屏（代码 MIT 移植自 `Lucy77m/FEIXUE`）。

## 范围约定

- LangCore 只读社区公开的**数据文件**格式（`rig.json` + `parts/*.png`），不打开、不借鉴任何 AGPL 渲染器源码。
- 角色素材多为 CC BY-NC-ND 4.0：仓库不提交任何社区素材，只支持用户本地导入并确认署名与许可。
- 不下载社区模型，不安装 `agent-desktop`（预设只在用户点击时写 MCP 配置）。
- 投喂**不删除**用户文件（不移植 FEIXUE 的回收站投喂）。
- 书架默认只记工具名、时间、时长与次数，不存提示词、命令或文件内容（投喂文档仅记文件名与用户确认）。

## 进度勾选（Progress）

- [x] M4.1 LangCore 模型库、导入、渲染与桌宠接入（自制测试包 + 社区包 `ai-deepseek` 实测；其余社区包未实测）
- [x] M4.2 agent-desktop 预设、确认卡、拖拽投喂（模拟 MCP 服务与脚本模型；真实 agent-desktop 未实测）
- [x] M4.3 书架、梦境、回访、记忆天气、多宠（梦境仅单元测试）

## 验证记录（2026-12-30）

- 自动化：`cargo test`（lib 1378 通过、4 忽略，其余目标 27 通过）、`cargo clippy --lib --bin pawchan-hook -- -D warnings`、`npm run check:ipc`、`npm test`（1849 通过、7 跳过）、`npm run build`、DSH 插件测试 6/6。
- 隔离实机（私有桌面，`--mode steam` 无 Live2D，脚本模拟模型与 MCP 服务，自制 CC0 测试角色）：角色包导入与署名确认、LangCore 渲染与动画、缩放模式下画布跟随、预设接入（只读 / 允许操作）、确认卡允许 / 拒绝 / 只读免确认、文本与图片投喂、不支持与 `.env` 拒收、书架（含模拟 Harness 任务成书）、旧书回访气泡、记忆天气开关、第二只桌宠邀请与离开。
- 社区包实机（用户同意下载，`Misakago/langcore-live2d-studio@cab0c98` 的 `public/characters/ai-deepseek`，42 文件 / 4.5 MB，逐文件校验 git blob 哈希，只放临时目录、不进仓库；该包为 CC BY-NC-SA 4.0）：文件夹拖放、导入确认、渲染与动画；固定姿态下眨眼、张嘴、嘟嘴、视线、左右转头、摆动。发现并修复三处：星星眼图层常显、转头时颈部未遮挡部分外露、只写在 `LICENSE.md` 里的署名显示为 Unknown。修复后复测通过。
- 启动与打包修复（2026-12-30）：`src-tauri/Cargo.toml` 补上 `default-run`。隔离实机：`npm run tauri:dev`（以 `--config` 跳过 Cubism Core 检查，steam 模式前端）能打开主窗口；调试版 NSIS 安装包的主程序与快捷方式指向桌宠，`pawchan-hook.exe` 在同一目录；解包后直接运行能打开主窗口、加载内置角色，并把 Claude Code 接入写到隔离配置。
- hook 耗时（同日，调试版，各 100 次，退出码均为 0 且无输出）：无 `runtime.json` 时 p95 10ms；连接被拒时 p95 116ms、最大 123ms。
- 合入上游 `8419ae9`（2026-12-30，cherry-pick，无冲突）：lib 1378、hook 14、`npm test` 1852（7 跳过）、DSH 6、clippy、`check:ipc`、类型检查与前端构建通过。隔离实机（内置 VRM，用 CDP 触发崩溃）：GPU 进程崩溃后主窗口与桌宠都恢复渲染，主窗口输入草稿保留；主窗口渲染进程崩溃后自动重新加载。桌宠当时不能从渲染进程崩溃中恢复，见下一条。
- 全部窗口的崩溃恢复（2026-12-30）：`webview_recovery::watch` 接到桌宠、气泡与客串桌宠；`LangcoreViewer` 在 WebGL 上下文丢失后重建。隔离实机（自制 CC0 LangCore 角色、内置 VRM、`pawchan-hook` 模拟审批，用 CDP 触发崩溃）：GPU 进程崩溃后桌宠（LangCore）与客串桌宠（VRM）恢复渲染，旧版 LangCore 对照为空白；三类窗口的渲染进程分别崩溃后都自动重新加载，待审批卡片仍在，点允许后 hook 收到 `allow`。
- 发布前整理（2026-12-30，`fa0154e`）：数据目录改为 `io.github.lucy77m.pawchan`，产品版本改为 0.1.0，内容兼容版本固定 0.5.1（`commands/registry.rs` 的 `engine_version()`）；删除手册发布工作流，三平台构建改为仅手动触发；反馈入口与更新检查改指 `Lucy77m/PawChan`。自动化：`cargo test`（lib 1378 通过、4 忽略，其余目标 27 通过）、clippy、`check:ipc`、`npm test`（1855 通过、7 跳过）、类型检查、前端构建、DSH 6/6。隔离实机（私有桌面，按安装后的目录结构放置调试版）：版本显示 0.1.0，Kokoro / Tsumugi 装上，新数据目录生成，`pawchan-hook` 按默认路径把事件送达应用。
- 从源码运行时内置角色装不上（2026-12-30，已修）：`install_bundled` 先把来源目录转为绝对路径。新增回归测试修复前报 `os error 3`、修复后通过；`cargo test`（lib 1379 通过、4 忽略）与 clippy 通过。隔离实机用真正的 `tauri dev`（跳过缓存清理，steam 模式前端）：Kokoro / Tsumugi 装上。

## 未实测（不作通过声明）

- 崩溃恢复：Live2D 角色，以及 30 秒内连续崩溃（按设计不再重载，需重启应用）。
- 安装包的实际安装、升级与卸载，release 版构建，含 Live2D 的构建。
- `ai-deepseek` 以外的社区角色包（未下载）。渲染器按公开数据格式编写，部件命名差异可能导致个别部位不动或错位。
- `rig.json` 里的 `physics` 链、`grip`、`bust`、`jawMesh` 字段未使用，摆动由部件类型推导。
- 真实 `vercel-labs/agent-desktop`（未安装）。
- 操作系统真实拖放（实机用 Tauri 同名事件模拟）、缩放模式下拖拽窗口边缘（用原生改尺寸代替）。
- 梦境（需离开 15 分钟，仅单元测试）、LangCore 口型随语音、macOS / Linux。

## 踩坑与发现（Findings）

- **新增 Rust 可执行文件时要保留 `default-run`**：缺了它，`tauri dev` 会因分不清主程序直接退出，打包会把 `pawchan-hook` 当成主程序。M1 起的实机验收都是直接运行编译好的 exe，所以没发现。
- **新建窗口后要调用 `webview_recovery::watch`**（仅 Windows），否则渲染进程崩溃后窗口一直无响应，隐藏再显示也无效。
- **待修：客串桌宠窗口背景不透明**：`index.css` 的深色 `body` 背景盖过 `pet.html` 的透明设置，`PetWindow` 自己注入了透明样式，`GuestPet` 没有。
- **待修：气泡重载后审批倒计时重新计满**：`HarnessApprovalCard` 从挂载时刻起算，显示时间比实际剩余长，不影响真实超时。
- **私有桌面会被判为全屏**，桌宠因此暂停且无画面；实机检查要设 `KOKORO_TEST_POWER_FILE` 指向内容为 `normal` 的文件。
- **`frontendDist` 只能写相对路径**：`C:/...` 会被 Tauri 当成网址，窗口只显示文件列表。
- **Steam 打包清单不含 `pawchan-hook`**（`scripts/package-steam-windows.mjs`），用该渠道发布前要补。
- **禁止用用户的账号做测试**（见 `AGENTS.md` 第 4 节第 9 条）。
- **跑 `cargo test` 必须先设 `KOKORO_TEST_DATA_ROOT`**，否则写入真实 `%APPDATA%/io.github.lucy77m.pawchan`。
- **实机检查别打扰用户**：用 `CreateDesktop` 私有桌面启动应用和 Vite；点文件选择或外链前先拦截 `plugin:dialog|open` 与 `plugin:opener|*`。
- **拖放只能用 Tauri 事件**（`getCurrentWebview().onDragDropEvent`）。
- **本机环境**：cargo 在 `D:/Tools/Rust/cargo/bin`，Git Bash 需设 `RUSTUP_HOME=D:/Tools/Rust/rustup`、`CARGO_HOME=D:/Tools/Rust/cargo`。无 Cubism Core 时用 `--mode steam` + `KOKORO_STEAM_NO_LIVE2D=1`。
- **LangCore 实际数据格式**（2026-12-30 查公开仓库）：没有规划文档所写的 `pack.json` 表情参数、`eyeGaze` 或 `rig.json` `head9Axis`。`rig.json` 只有画布尺寸、各枢轴点与 `parts[]`（`id/group/zIndex/pivot/bounds/clipBy/visible/opacity/role/src`）。两种写法：模板包枢轴为 0–1 归一值且 `src` 为 `parts/x.png`；`schema: 2` 包为像素值且 `src` 带 `./characters/<id>/` 前缀。部分包另有 `physics` 等字段。
- **agent-desktop**（Apache-2.0）：`agent-desktop mcp` 启动 stdio MCP，`--read-only` 只提供不改动系统的命令；工具名 `desktop_<命令>`。
- **MCP 工具默认放行**：上游把 MCP 工具标为 Elevated，但默认 `max_permission_level` 也是 Elevated，会直接执行，因此操机工具必须单独要求确认。

- **数据目录一律走 `utils::paths`**：用 Tauri `app.path().app_data_dir()` 会绕过 `KOKORO_TEST_DATA_ROOT`（客串桌宠曾因此读不到绑定，单元测试与类型检查都发现不了，实机才暴露）。
- **上游缺陷（已修）**：`execute_single_tool_after_approval` 原先拒绝一切非 `Allow` 决定，导致“策略要求确认”的工具即使用户批准也执行失败。
- **角色包条款以 `LICENSE.md` 原文展示**，不从文字里猜作者或许可：`ai-deepseek` 的文件里先出现的是“不适用”的 AGPL 与 CC BY-NC-ND，自动提取会取错。原文随模型保存在 `langcore_models/<id>/`。
- **星星眼是替换表情层**（`eye_*_starry`），只在兴奋类表情时画。`neck_shadow` 要和裁剪它的 `body_inner` 一起随下巴弯动，只动一层会出现双轮廓线。
- **在运行中的应用里验证前端改动要先刷新窗口**：`import()` 原路径拿到的是热更新前的模块。
- **桌宠画布尺寸跟随保存的窗口大小**：只有“调整窗口大小”模式下的原生缩放会更新画布。
- **模拟 MCP 服务要对未知方法回 `-32601`**，否则客户端握手失败。
- **内容兼容版本与产品版本分开**：角色、模组和内容库用 `engine_version` 范围（`>=0.4.6, <0.6.0`）判断兼容，跟着产品版本降会全部装不上。上游同步到新引擎时改 `engine_version()`。
- **调试版的资源目录里没有 `characters`**（资源被复制到 `target/debug/build/`），从源码运行时走相对路径回退；传给角色目录的路径要先转绝对路径。
- **Rust 测试别和前端检查同时跑**：本机链接时会耗尽页面文件（`os error 1455`）。

## 实现边界

- 梦境用本地模板句子，不调用模型。
- 客串桌宠最多 2 只，仅限带 VRM / LangCore 模型的角色，只能看和拖动，不聊天。
- 旧书回访要求物品放置满 24 小时，每天最多 2 次、间隔 6 小时。

## 下个窗口续接一句话（Next Handoff）

- 私有仓库 `Lucy77m/PawChan` 已建（远端 `origin`），目标是把本地 `pawchan-dev` 推成它的 `main`。首次推送要求 gh 凭据带 `workflow` 权限（需用户本人授权）；本地分支跟踪 `origin/main` 即表示已推送。浅克隆已补全为完整历史。推送仍需用户授权。下一步：推送并看首次 CI（仍是 Node 20/22，项目要求 24+）。转公开前：修客串桌宠深色底和气泡倒计时；决定 `SPONSOR.md`（上游作者收款页）与角色 / 模组投稿模板是否删除；决定是否改写历史去掉归档记录里的本机用户目录路径；开启私密漏洞报告。首版是否带 Live2D 待用户决定。
