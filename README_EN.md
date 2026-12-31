<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>A desktop companion that keeps you company while you work with AI coding tools.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan is an independent project based on [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine) (MIT). If you run into issues, please report them in the [PawChan issue tracker](https://github.com/Lucy77m/PawChan/issues).

## What you can do with PawChan

- **Code together:** the pet's expression and status follow Claude Code, Codex, Antigravity and DeepSeek Harness. Install or restore each connection from the Harness settings page; existing settings are backed up first.
- **Approve from the desktop:** when Claude Code asks for permission, choose Allow or Deny on a card beside the pet. If PawChan is closed or times out, the tool carries on as usual.
- **Pick the brain:** chat by text or voice with a local model, a cloud provider, or an ACP agent installed on your computer.
- **Our notebook:** optionally keep memories and daily moments as readable Markdown. Your edits are written back only after you confirm them.
- **Choose your character:** use the bundled VRM and LangCore 2D characters (Live2D characters are available in builds that include Cubism Core), or import character cards and community characters after reviewing their credits and license.

## 🚀 Quick start

PawChan v0.1.0 is released; download the Windows installer from [Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0). You can also run from source: install Node 24+ and stable Rust, then run:

```bash
npm install
npm run tauri:dev
```

You need to obtain Live2D Cubism Core under its own license. See the [build guide](docs/desktop-build.md).

PawChan is still in development and has mainly been checked on Windows. Codex, Antigravity, DeepSeek Harness and ACP agents have only been tested with simulated programs; macOS and Linux have not been tested.

## 📚 Documentation

[Build from source](docs/desktop-build.md) · [VRM and lip sync](docs/vrm.md) · [Create a MOD](docs/creating-mod-packages.md) · [Troubleshooting](docs/troubleshooting.md) · [PawChan design docs (Chinese)](docs/pawchan/README.md)

Some of these documents come from the upstream Kokoro Engine (MIT) baseline; Kokoro Engine in those documents means the base PawChan is built on. PawChan-specific documentation lives in the [PawChan design docs](docs/pawchan/README.md) and release notes.

## 🎉 Credits

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine) — Code base, MIT. Thanks to chyinan and [all contributors](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet) — Design reference for the local service, multi-tool connections and safe backups, MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe) — Design reference for ACP chat, Markdown memory, moods with a cause and the interface style, MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet) — Reference for the DeepSeek Harness plugin and switching characters by model; MIT code only, none of its character art
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE) — PawChan's predecessor, MIT

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for full attribution.

## 📄 License

**Tsumugi** (VRM) · [AvatarSample_A — VRoid Project, pixiv Inc.](src-tauri/resources/vrm/NOTICE.md) · [Model license](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)

Core project code is licensed under **MIT License**.

Upstream code is copyright chyinan; see [LICENSE](LICENSE).

### Bundled DeepSeek-chan (LangCore 2D)

The bundled DeepSeek-chan (`characters/deepseek/`) is a community fan work distributed under **CC BY-NC-SA 4.0**. It is **not for commercial use** and is not covered by the project's MIT license. See [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md) for the original credits, source links and license text.

### ⚠️ Live2D Cubism SDK notice

This project uses **Live2D Cubism SDK**, and related parts are owned by Live2D Inc. If you compile, distribute, or modify this project, you must comply with Live2D license terms:

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

> Organizations with annual revenue above JPY 10 million may need a separate commercial license agreement with Live2D Inc.

### ⚠️ Bundled Live2D sample model notice

The bundled default model **Hiyori Momose - PRO** is official Live2D sample data. Use of this sample model is governed by the Live2D Free Material License Agreement and sample data terms:

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)

Credits: Illustration: Kani Biimu / Modeling: Live2D. Do not modify Hiyori Momose's character design. Parties other than General Users or Small-Scale Enterprise Users should confirm whether additional permission from Live2D Inc. is required.

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
