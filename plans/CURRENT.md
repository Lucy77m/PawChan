# 当前阶段计划与状态（CURRENT）

> 更新日期：2026-12-31

## 当前阶段目标

- **M4：LangCore 2D + 可选操机 + FEIXUE 灵魂层**（用户于 2026-12-30 确认开始）。上一阶段记录见 `plans/archive/`（M1–M3 已收口）。
  - M4.1 `src/features/langcore/` + `src-tauri/src/langcore/`：纯净室 MIT WebGL2 分层渲染器、本地模型库与带署名确认的导入。
  - M4.2 `src-tauri/src/desktop_control/`：agent-desktop 一键预设（默认 `--read-only`）、会改动系统的操作一律弹确认卡、拖拽投喂分流。
  - M4.3 `src-tauri/src/workshop/` + `src/features/workshop/`：书架与信物、梦境、旧书回访、记忆天气、可选多宠同屏（代码 MIT 移植自 `Lucy77m/FEIXUE`）。

## 范围约定

- LangCore 只读社区公开的**数据文件**格式（`rig.json` + `parts/*.png`），不打开、不借鉴任何 AGPL 渲染器源码。
- 角色素材多为 CC BY-NC-ND 4.0：仓库不提交任何社区素材，只支持用户本地导入并确认署名与许可（例外：内置默认角色 `characters/deepseek/`，CC BY-NC-SA 4.0，见 `SPEC.md`）。
- 不下载社区模型，不安装 `agent-desktop`（预设只在用户点击时写 MCP 配置）。
- 投喂**不删除**用户文件（不移植 FEIXUE 的回收站投喂）。
- 书架默认只记工具名、时间、时长与次数，不存提示词、命令或文件内容（投喂文档仅记文件名与用户确认）。

## 进度勾选（Progress）

- [x] M4.1 LangCore 模型库、导入、渲染与桌宠接入（自制测试包 + 社区包 `ai-deepseek` 实测；其余社区包未实测）
- [x] M4.2 agent-desktop 预设、确认卡、拖拽投喂（模拟 MCP 服务与脚本模型；真实 agent-desktop 未实测）
- [x] M4.3 书架、梦境、回访、记忆天气、多宠（梦境仅单元测试）

## 首版发布准备（2026-12-31，用户已确认）

- [x] 首版不内置 Live2D：`vite.config.ts` 新增 `--mode nolive2d`，`src-tauri/tauri.nolive2d.conf.json` 去掉 Live2D 资源，三平台构建工作流不再依赖 Cubism Core Secret。
- [x] 补 `release-notes/v0.1.0.md`；Steam 打包清单补 `pawchan-hook.exe`。
- [x] 修客串桌宠透明背景（`pet.html` 透明声明加 `!important`）与审批卡倒计时（按 `created_at` 计算）。
- [x] 删除社区投稿模板与 `website/` 文档站；README 补内置 DeepSeek 娘 CC BY-NC-SA 不可商用声明。
- [x] 历史改写去除 `plans/CURRENT.md` 与 `plans/archive/` 中的本机用户目录路径（备份 bundle：`D:/PawChan-pre-rewrite-20261231.bundle`）。
- [x] 治理：`.gitignore` 加 `.workbuddy/` 并移除 `CLAUDE.md` 冲突项；删除本地已合并的 `pawchan-dev`；`gh repo set-default` 指向 `Lucy77m/PawChan`；CI 补 DSH 插件测试；`runtime.json` 在 Unix 上改为 0600。
- [x] 已推送到 `origin/main`（改写后的历史 + 2026-12-31 全部提交，HEAD `ba53227`）；多语 README 已同步 DeepSeek 许可段。
- [x] 新提交 CI 与三平台构建工作流通过（2026-12-31，`af0d108`）：Build Windows `52957920711`、Build Linux `52957925026`、Build macOS `52957929628` 均成功，产物已上传为 Actions artifacts（保留 30 天）。
- [x] 打 `v0.1.0` 附注标签（指向 `77b6cc9`）并发布 GitHub Release（2026-12-31，用户授权）：在标签上重跑三平台工作流，Release 已附 5 个产物。
- [x] 仓库转为公开（2026-12-31，用户授权）：`v0.1.0` Release 页面与安装包可匿名访问，私密漏洞报告已开启（`GET .../private-vulnerability-reporting` 返回 `enabled: true`）。
- [x] 实测首个无 Live2D 的 Windows 安装包（2026-12-31）：安装、首次启动、同版本覆盖安装与卸载；Linux deb/rpm 与 macOS dmg 未实测。

## 验证记录（2026-12-30 至 2026-12-31）

- 自动化：`cargo test`（lib 1378 通过、4 忽略，其余目标 27 通过）、`cargo clippy --lib --bin pawchan-hook -- -D warnings`、`npm run check:ipc`、`npm test`（1849 通过、7 跳过）、`npm run build`、DSH 插件测试 6/6。
- 隔离实机（私有桌面，`--mode steam` 无 Live2D，脚本模拟模型与 MCP 服务，自制 CC0 测试角色）：角色包导入与署名确认、LangCore 渲染与动画、缩放模式下画布跟随、预设接入（只读 / 允许操作）、确认卡允许 / 拒绝 / 只读免确认、文本与图片投喂、不支持与 `.env` 拒收、书架（含模拟 Harness 任务成书）、旧书回访气泡、记忆天气开关、第二只桌宠邀请与离开。
- 社区包实机（用户同意下载，`Misakago/langcore-live2d-studio@cab0c98` 的 `public/characters/ai-deepseek`，42 文件 / 4.5 MB，逐文件校验 git blob 哈希，只放临时目录、不进仓库；该包为 CC BY-NC-SA 4.0）：文件夹拖放、导入确认、渲染与动画；固定姿态下眨眼、张嘴、嘟嘴、视线、左右转头、摆动。发现并修复三处：星星眼图层常显、转头时颈部未遮挡部分外露、只写在 `LICENSE.md` 里的署名显示为 Unknown。修复后复测通过。
- 启动与打包修复（2026-12-30）：`src-tauri/Cargo.toml` 补上 `default-run`。隔离实机：`npm run tauri:dev`（以 `--config` 跳过 Cubism Core 检查，steam 模式前端）能打开主窗口；调试版 NSIS 安装包的主程序与快捷方式指向桌宠，`pawchan-hook.exe` 在同一目录；解包后直接运行能打开主窗口、加载内置角色，并把 Claude Code 接入写到隔离配置。
- hook 耗时（同日，调试版，各 100 次，退出码均为 0 且无输出）：无 `runtime.json` 时 p95 10ms；连接被拒时 p95 116ms、最大 123ms。
- 合入上游 `8419ae9`（2026-12-30，cherry-pick，无冲突）：lib 1378、hook 14、`npm test` 1852（7 跳过）、DSH 6、clippy、`check:ipc`、类型检查与前端构建通过。隔离实机（内置 VRM，用 CDP 触发崩溃）：GPU 进程崩溃后主窗口与桌宠都恢复渲染，主窗口输入草稿保留；主窗口渲染进程崩溃后自动重新加载。桌宠当时不能从渲染进程崩溃中恢复，见下一条。
- 全部窗口的崩溃恢复（2026-12-30）：`webview_recovery::watch` 接到桌宠、气泡与客串桌宠；`LangcoreViewer` 在 WebGL 上下文丢失后重建。隔离实机（自制 CC0 LangCore 角色、内置 VRM、`pawchan-hook` 模拟审批，用 CDP 触发崩溃）：GPU 进程崩溃后桌宠（LangCore）与客串桌宠（VRM）恢复渲染，旧版 LangCore 对照为空白；三类窗口的渲染进程分别崩溃后都自动重新加载，待审批卡片仍在，点允许后 hook 收到 `allow`。
- 发布前整理（2026-12-30，改写后哈希 `6c25311`）：数据目录改为 `io.github.lucy77m.pawchan`，产品版本改为 0.1.0，内容兼容版本固定 0.5.1（`commands/registry.rs` 的 `engine_version()`）；删除手册发布工作流，三平台构建改为仅手动触发；反馈入口与更新检查改指 `Lucy77m/PawChan`。自动化：`cargo test`（lib 1378 通过、4 忽略，其余目标 27 通过）、clippy、`check:ipc`、`npm test`（1855 通过、7 跳过）、类型检查、前端构建、DSH 6/6。隔离实机（私有桌面，按安装后的目录结构放置调试版）：版本显示 0.1.0，Kokoro / Tsumugi 装上，新数据目录生成，`pawchan-hook` 按默认路径把事件送达应用。
- 从源码运行时内置角色装不上（2026-12-30，已修）：`install_bundled` 先把来源目录转为绝对路径。新增回归测试修复前报 `os error 3`、修复后通过；`cargo test`（lib 1379 通过、4 忽略）与 clippy 通过。隔离实机用真正的 `tauri dev`（跳过缓存清理，steam 模式前端）：Kokoro / Tsumugi 装上。
- 首版发布准备（2026-12-31）：目标为不带 Live2D 的 v0.1.0；`release-notes/v0.1.0.md` 已补；`scripts/package-steam-windows.test.mjs` 覆盖 `pawchan-hook.exe`；新增 `scripts/no-live2d-release.test.mjs`。
- 自动化（2026-12-31 本机，Node 22.23）：`HarnessBubbleCards.test.tsx` 与 `pet-surface.test.ts` 6 通过；`no-live2d-release.test.mjs`、`package-steam-windows.test.mjs` 12 通过；DSH 插件 6/6；全量 `npm test` 177 文件、1862 通过 / 7 跳过；`cargo test --lib harness::` 63 通过（Windows；Unix 0600 用例待 Linux CI）；`npm run build -- --mode nolive2d` 通过（`dist/` 无 `live2d/`、无 `live2dcubismcore` 引用、无 hiyori 预览），默认 `npm run build` 通过；多语 README 已同步 DeepSeek 许可段；2026-12-31 提交已推送 `origin/main`（`ba53227`）。
- 2026-12-30 推送后 CI（`63b5887`，与改写后 `ee8a98a` 同树）：Frontend（Node 24）、macOS、Linux 构建、Backend Tests 与 AstrBot 通过；Windows 构建检查当次未出结果，后续运行已通过。
- 2026-12-31 推送后 CI：`af0d108` 的运行 `52957793204` 通过（`d097205`、`ba53227` 的运行结果未再逐一确认）。Frontend Tests 首次因 `CharacterCatalog.test.ts` 的「closes the catalog dropdown when clicking outside」失败，重跑后通过；同代码 `d097205`、`ba53227` 的前端任务也通过，判定为偶发。
- 三平台手动构建（2026-12-31，`af0d108`，均成功）：PawChan-windows-nsis（约 58 MB）、PawChan-linux-deb / rpm（各约 78 MB）、PawChan-macos-intel-dmg / app 与 PawChan-macos-apple-silicon-dmg / app（约 73–77 MB）。
- v0.1.0 标签与 Release（2026-12-31，用户授权）：`v0.1.0` 附注标签指向 `77b6cc9`；Release 正文取自 `release-notes/v0.1.0.md`。在标签上手动触发三平台工作流（Build Windows `52965744173`、Build Linux `52965750203`、Build macOS `52965754395`）均成功，Release 已上传 5 个产物：`PawChan_0.1.0_x64-setup-windows.exe`（55 MB）、`PawChan_0.1.0_amd64-linux.deb` 与 `PawChan-0.1.0-1.x86_64-linux.rpm`（各约 75.8 MB）、`PawChan_0.1.0_aarch64-macos-apple-silicon.dmg`（70.3 MB）、`PawChan_0.1.0_x64-macos-intel.dmg`（73.2 MB）。Release 已发布（非草稿、非预发布，未勾预发布因工作流也不设）。main 上 `77b6cc9` 的 CI `52963545660` 通过。
- 实机验收 Windows 安装包（2026-12-31，私有桌面；隔离方式：先把已有 `%APPDATA%` / `%LOCALAPPDATA%` 下 `io.github.lucy77m.pawchan` 改名备份，测试后移走新生成目录并还原原目录）：从公开 Release 下载 `PawChan_0.1.0_x64-setup-windows.exe`（57,716,780 字节，sha256 `297d43c7ba035a076fa0c8039f9c4bf925e71d2a97797ce6169ece8b574cf6d0`，未签名 NotSigned，版本 0.1.0）。NSIS 向导走 Welcome → Choose Install Location → Installing → Installation Complete → Completing（Finish 页默认勾选 `Run PawChan` 与 `Create desktop shortcut`）；安装到 `%LOCALAPPDATA%\PawChan`（184.6 MB：`tauri-appkokoro-engine.exe`、`pawchan-hook.exe`、`uninstall.exe`、`onnxruntime.dll`、`characters/{deepseek,kokoro,tsumugi}`、`licenses/`、`EULA.txt`、`LICENSE`；无 `live2d/` 与 cubism 文件）；开始菜单与桌面快捷方式均指向主程序；HKCU 卸载项 `PawChan 0.1.0`（Publisher 显示 `github`，InstallLocation 为 `%LOCALAPPDATA%\PawChan`，UninstallString 正常）。首次启动出现 `PawChan · License / 使用许可`，同意后生成 `license-acceptance.json`，主窗口 `PawChan`（1295×889）可见并显示首启引导与 DeepSeek 娘渲染；新数据目录生成 `characters/kokoro`、`characters/tsumugi`（各 3 文件）、`langcore_models/`（42 文件的 DeepSeek 娘）、`langcore/selection.json`、`kokoro.db` 等，`active_character_id.json` 为 `deepseek`。安装目录 `pawchan-hook.exe` 无 `runtime.json` 连跑 5 次均退出码 0：首次 238ms（冷启动），其后 7–11ms。同安装包 `/S` 覆盖安装 7.1s 退出码 0，许可接受记录、数据与快捷方式保留（无旧版本，真升级未测）。`uninstall.exe /S` 后数秒内安装目录、开始菜单与桌面快捷方式、HKCU 卸载项全部移除，无残留进程；`%APPDATA%` 与 `%LOCALAPPDATA%` 的应用数据目录按设计保留（`license-acceptance.json` 仍在）。验收脚本、截图与日志在 `D:/PawChan-acceptance-v0.1.0/`（仓库外）。

## 未实测（不作通过声明）

- 崩溃恢复：Live2D 角色，以及 30 秒内连续崩溃（已知限制：30 秒内连续崩溃不自动重载，避免崩溃循环，需手动重启）。
- 非 Windows 安装包（Linux deb/rpm、macOS dmg）的实际安装、升级与卸载，真实旧版本升级，安装包签名与公证（当前 NotSigned，SmartScreen 会提示），含 Live2D 的构建。
- `ai-deepseek` 以外的社区角色包（未下载）。渲染器按公开数据格式编写，部件命名差异可能导致个别部位不动或错位。
- `rig.json` 里的 `physics` 链、`grip`、`bust`、`jawMesh` 字段未使用，摆动由部件类型推导。
- 真实 `vercel-labs/agent-desktop`（未安装）。
- 操作系统真实拖放（实机用 Tauri 同名事件模拟）、缩放模式下拖拽窗口边缘（用原生改尺寸代替）。
- 梦境（需离开 15 分钟，仅单元测试）、LangCore 口型随语音、macOS / Linux。

## 踩坑与发现（Findings）

- **新增 Rust 可执行文件时要保留 `default-run`**：缺了它，`tauri dev` 会因分不清主程序直接退出，打包会把 `pawchan-hook` 当成主程序。M1 起的实机验收都是直接运行编译好的 exe，所以没发现。
- **新建窗口后要调用 `webview_recovery::watch`**（仅 Windows），否则渲染进程崩溃后窗口一直无响应，隐藏再显示也无效。
- **已修：客串桌宠窗口背景不透明**（2026-12-31）：`pet.html` 的透明背景声明加 `!important` 盖过 `index.css` 的深色 `body` 背景，`GuestPet` 无需自己注入样式；回归用例 `src/windows/pet-surface.test.ts`。
- **已修：气泡重载后审批倒计时重新计满**（2026-12-31）：`HarnessApprovalCard` 改为按 `approval.created_at + timeout_secs` 计算；`created_at` 无法解析或晚于挂载时刻时以挂载时刻起算。
- **私有桌面会被判为全屏**，桌宠因此暂停且无画面；实机检查要设 `KOKORO_TEST_POWER_FILE` 指向内容为 `normal` 的文件。
- **`frontendDist` 只能写相对路径**：`C:/...` 会被 Tauri 当成网址，窗口只显示文件列表。
- **已修：Steam 打包清单不含 `pawchan-hook`**（2026-12-31）：`scripts/package-steam-windows.mjs` 已补 `pawchan-hook.exe`，测试同步更新。
- **禁止用用户的账号做测试**（见 `AGENTS.md` 第 4 节第 9 条）。
- **跑 `cargo test` 必须先设 `KOKORO_TEST_DATA_ROOT`**，否则写入真实 `%APPDATA%/io.github.lucy77m.pawchan`。
- **实机检查别打扰用户**：用 `CreateDesktop` 私有桌面启动应用和 Vite；点文件选择或外链前先拦截 `plugin:dialog|open` 与 `plugin:opener|*`。
- **拖放只能用 Tauri 事件**（`getCurrentWebview().onDragDropEvent`）。
- **本机环境**：cargo 在 `D:/Tools/Rust/cargo/bin`，Git Bash 需设 `RUSTUP_HOME=D:/Tools/Rust/rustup`、`CARGO_HOME=D:/Tools/Rust/cargo`。无 Cubism Core 时用 `--mode steam` + `KOKORO_STEAM_NO_LIVE2D=1`；首版发布构建用 `--mode nolive2d` + `--config src-tauri/tauri.nolive2d.conf.json`。
- **LangCore 实际数据格式**（2026-12-30 查公开仓库）：没有规划文档所写的 `pack.json` 表情参数、`eyeGaze` 或 `rig.json` `head9Axis`。`rig.json` 只有画布尺寸、各枢轴点与 `parts[]`（`id/group/zIndex/pivot/bounds/clipBy/visible/opacity/role/src`）。两种写法：模板包枢轴为 0–1 归一值且 `src` 为 `parts/x.png`；`schema: 2` 包为像素值且 `src` 带 `./characters/<id>/` 前缀。部分包另有 `physics` 等字段。
- **agent-desktop**（Apache-2.0）：`agent-desktop mcp` 启动 stdio MCP，`--read-only` 只提供不改动系统的命令；工具名 `desktop_<命令>`。
- **MCP 工具默认放行**：底座默认把 MCP 工具标为 Elevated，且默认 `max_permission_level` 也是 Elevated，会直接执行，因此操机工具必须单独要求确认。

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
- **无 Live2D 模式**（`vite.config.ts`）：`--mode nolive2d` 关闭 `KOKORO_HAS_HIYORI`、用空组件替换 `Live2DViewerLoader`、过滤 `live2dcubismcore.min.js` 与 `hiyori-*` 预览；`tauri.nolive2d.conf.json` 把 `../public/live2d` 资源置 `null` 并保留 hiyori `NOTICE.md`。
- **Windows 安装包未签名**（2026-12-31 实测）：`PawChan_0.1.0_x64-setup-windows.exe` 为 NotSigned，SmartScreen 会提示；卸载项 Publisher 显示为 `github`，`DisplayIcon` 指向 `tauri-appkokoro-engine.exe`。要提升信任度可考虑代码签名与自定义 publisher。
- **私有仓库无法开启私密漏洞报告**：`PUT /repos/.../private-vulnerability-reporting` 对私有仓库返回 404；2026-12-31 转公开后已开启（`.github/ISSUE_TEMPLATE/config.yml` 指向该链接）。
- **git 历史已改写去本机路径**（2026-12-31）：2026-12-29 起的本地提交哈希全部变化（如旧 `fa0154e` → `6c25311`），树内容仅 `plans/CURRENT.md` 与 `plans/archive/` 中的 `C:\Users\<用户名>` 被替换为 `%USERPROFILE%`；备份 `D:/PawChan-pre-rewrite-20261231.bundle`（162 MB）。远端 `origin/main` 仍是旧历史，强推前本地分叉属预期；旧对象在 GitHub 上可能仍可按旧 SHA 访问。

## 实现边界

- 梦境用本地模板句子，不调用模型。
- 客串桌宠最多 2 只，仅限带 VRM / LangCore 模型的角色，只能看和拖动，不聊天。
- 旧书回访要求物品放置满 24 小时，每天最多 2 次、间隔 6 小时。

## 下个窗口续接一句话（Next Handoff）

- 公开仓库 `Lucy77m/PawChan`（`origin`，`gh repo set-default` 已指向它）。首版 `v0.1.0`（无 Live2D）已打标签并发 GitHub Release（标签 `v0.1.0` → `77b6cc9`，正文 `release-notes/v0.1.0.md`，5 个产物可匿名下载）；仓库已公开，私密漏洞报告已开启。Windows 安装包已在隔离环境实机通过安装、首次启动、覆盖安装与卸载（见验证记录）。历史已改写去掉本机路径（旧对象在 GitHub 上可能仍可按旧 SHA 访问）。下一步待定：可做安装包签名/公证、清理卸载项 Publisher，或按用户试用反馈规划下一阶段；Linux / macOS 安装包待实机。备份 bundle：`D:/PawChan-pre-rewrite-20261231.bundle`。
