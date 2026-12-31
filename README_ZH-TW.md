<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>看著你和 AI 程式工具一起工作的桌面夥伴。</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan 是基於 [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine)（MIT）改造的獨立專案。使用中遇到問題，請到 [PawChan Issues](https://github.com/Lucy77m/PawChan/issues) 回報。

## 你可以用 PawChan 做什麼

- **陪你寫程式**：桌寵會跟著 Claude Code、Codex、Antigravity 和 DeepSeek Harness 的進度變換表情和狀態。在 Harness 設定頁一鍵安裝或還原，改動前會先備份。
- **在桌面上審批**：Claude Code 請求權限時，直接在桌寵旁的卡片上點允許或拒絕。PawChan 沒開或逾時，原工具照常運作。
- **換個大腦聊天**：用本機模型、雲端服務，或本機已安裝的 ACP Agent 對話，支援文字和語音。
- **我們的小本子**：可選擇開啟，把記憶和每天的互動存成看得懂的 Markdown；你在檔案裡改的內容，確認後才會寫回。
- **選自己喜歡的角色**：內建 VRM 與 LangCore 2D 角色（Live2D 角色在含 Cubism Core 的建置中提供），也可以匯入角色卡或社群角色，匯入前會確認署名和授權。

## 🚀 快速開始

PawChan v0.1.0 已發布：可從 [Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0) 下載 Windows 安裝檔。也可以從原始碼執行：先準備 Node 24+ 和 Rust stable，再執行：

```bash
npm install
npm run tauri:dev
```

Live2D Cubism Core 需要自行取得授權後放入，步驟見[原始碼建置說明](docs/desktop-build.md)。

專案仍在開發中，主要在 Windows 上驗證過。Codex、Antigravity、DeepSeek Harness 和 ACP Agent 目前只用模擬程式測試過；macOS 和 Linux 尚未實測。

## 📚 文件

[原始碼建置](docs/desktop-build.md) · [VRM 與嘴型同步](docs/vrm.md) · [製作模組](docs/creating-mod-packages.md) · [故障排查](docs/troubleshooting.md) · [PawChan 設計文件](docs/pawchan/README.md)

上面部分文件沿用自 Kokoro Engine（MIT）上游基線，文中的 Kokoro Engine 即 PawChan 的底座；PawChan 專有說明見 [PawChan 設計文件](docs/pawchan/README.md) 與發行說明。

## 🎉 致謝

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine) — 程式碼底座，MIT。感謝 chyinan 和[所有貢獻者](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet) — 本機服務、多工具接入與安全備份的設計參考，MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe) — ACP 對話、Markdown 記憶、有因情緒與介面風格的設計參考，MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet) — DeepSeek Harness 外掛與依模型換角色的參考，程式碼 MIT，未使用其角色素材
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE) — PawChan 的前身專案，MIT

完整署名見 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 📄 授權協議

**Tsumugi** (VRM) · [AvatarSample_A — VRoid Project, pixiv Inc.](src-tauri/resources/vrm/NOTICE.md) · [模型授權](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)

本專案核心程式碼遵循 **MIT License**。

上游程式碼的版權歸 chyinan 所有，見 [LICENSE](LICENSE)。

### 內建 DeepSeek 娘（LangCore 2D）

內建的 DeepSeek 娘（`characters/deepseek/`）為社群二創作品，依 **CC BY-NC-SA 4.0** 授權散布，**不可商用**，不屬於本專案的 MIT 授權。原角色與立繪署名、來源連結與條款原文見 [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md)。

### ⚠️ Live2D Cubism SDK 聲明

本專案使用 **Live2D Cubism SDK**，相關部分歸 Live2D Inc. 所有。使用本專案（包括編譯、散布、修改）時，請遵守 Live2D 授權協議：

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

> 若您屬於年營業額超過 1000 萬日圓的中大型企業，可能需要與 Live2D Inc. 簽署單獨商業授權協議。

### ⚠️ 內建 Live2D 範例模型聲明

本專案內建的預設模型 **Hiyori Momose - PRO** 來自 Live2D 官方範例資料。該範例模型的使用受 Live2D Free Material License Agreement 與範例資料條款約束：

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)

版權資訊：Illustration: Kani Biimu / Modeling: Live2D。請勿修改 Hiyori Momose 的角色設計。非一般使用者或小規模企業使用者使用時，請自行確認是否需要 Live2D Inc. 的額外授權。

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
