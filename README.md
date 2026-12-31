<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>看着你和 AI 编程工具一起干活的桌面伙伴。</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan 是基于 [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine)（MIT）改造的独立项目。使用中遇到问题，请到 [PawChan Issues](https://github.com/Lucy77m/PawChan/issues) 反馈。

## 你可以用 PawChan 做什么

- **陪你写代码**：桌宠会跟着 Claude Code、Codex、Antigravity 和 DeepSeek Harness 的进度换表情和状态。在「Harness 接入」设置页一键安装或还原，改动前会先备份。
- **在桌面上审批**：Claude Code 请求权限时，直接在桌宠旁的卡片上点允许或拒绝。PawChan 没开或超时，原工具照常工作。
- **换个大脑聊天**：用本地模型、云端服务，或本机已装的 ACP Agent 对话，支持文字和语音。
- **我们的小本子**：可选开启，把记忆和每天的互动存成看得懂的 Markdown；你在文件里改的内容，确认后才会写回。
- **选自己喜欢的角色**：内置 VRM 与 LangCore 2D 角色（Live2D 角色在含 Cubism Core 的构建中提供），也可以导入角色卡或社区角色，导入前会确认署名和许可。

## 🚀 快速开始

PawChan v0.1.0 已发布，可从 [Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0) 下载 Windows 安装包。也可以从源码运行：先准备 Node 24+ 和 Rust stable，再执行：

```bash
npm install
npm run tauri:dev
```

Live2D Cubism Core 需要自行取得授权后放入，步骤见[源码构建说明](docs/desktop-build.md)。

项目仍在开发中，主要在 Windows 上验证过。Codex、Antigravity、DeepSeek Harness 和 ACP Agent 目前只用模拟程序测试过；macOS 和 Linux 尚未实测。

## 📚 文档

[源码构建](docs/desktop-build.md) · [VRM 与口型同步](docs/vrm.md) · [模组制作](docs/creating-mod-packages.md) · [故障排查](docs/troubleshooting.md) · [PawChan 设计文档](docs/pawchan/README.md)

上面部分文档沿用自 Kokoro Engine（MIT）上游基线，文中的 Kokoro Engine 即 PawChan 的底座；PawChan 专有说明见 [PawChan 设计文档](docs/pawchan/README.md) 与发布说明。

## 🎉 致谢

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine) — 代码底座，MIT。感谢 chyinan 和[所有贡献者](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet) — 本地服务、多工具接入与安全备份的设计参考，MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe) — ACP 对话、Markdown 记忆、有因情绪与界面风格的设计参考，MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet) — DeepSeek Harness 插件与按模型换角色的参考，代码 MIT，未使用其角色素材
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE) — PawChan 的前身项目，MIT

完整署名见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 📄 许可协议

本项目核心代码遵循 **MIT License**。

上游代码的版权归 chyinan 所有，见 [LICENSE](LICENSE)。

### 内置 DeepSeek 娘（LangCore 2D）

内置的 DeepSeek 娘（`characters/deepseek/`）是社区二创作品，按 **CC BY-NC-SA 4.0** 许可分发，**不可商用**，不属于本项目的 MIT 授权。原角色与立绘署名、来源链接及条款原文见 [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md)。

### 内置 VRM 模型

**Tsumugi** 基于 VRoid Project（pixiv Inc.）的 [AvatarSample_A](https://hub.vroid.com/en/characters/2843975675147313744/models/5644550979324015604) 精修。该模型及其中的原始素材单独适用 [VRoid 样本模型使用条件](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)，不属于项目的 MIT 授权，也不是 CC0 素材。改作范围与分发注意事项见[模型说明](src-tauri/resources/vrm/NOTICE.md)。

### ⚠️ Live2D Cubism SDK 声明

本项目使用 **Live2D Cubism SDK**，相关部分归 Live2D Inc. 所有。使用本项目（包括编译、分发、修改）时，请遵守 Live2D 许可协议：

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

发行前请按 [SDK 发行许可](https://www.live2d.com/en/sdk/license/) 核对应用类别和发行主体。支持导入任意模型、组合素材或提供多项作品入口的应用需要重点核对[可扩展应用条款](https://www.live2d.com/en/sdk/license/expandable/)。一旦归入该类，个人和小规模企业也需要事先获批并签订专门的发行协议。两个渠道应分别核对。

### ⚠️ 内置 Live2D 样本模型声明

本项目内置的默认模型 **Hiyori Momose - PRO** 来自 Live2D 官方样本数据。该样本模型的使用受 Live2D Free Material License Agreement 与样本数据条款约束：

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)
- [Live2D Free Material License Agreement](https://www.live2d.com/eula/live2d-free-material-license-agreement_en.html)

版权信息：Illustration: Kani Biimu / Modeling: Live2D。请勿修改 Hiyori Momose 的角色设计。非一般用户或小规模企业用户使用时，请自行确认是否需要 Live2D Inc. 的额外许可。

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
