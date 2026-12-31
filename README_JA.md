<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>AI コーディングツールでの作業に寄り添うデスクトップの相棒。</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan は [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine)（MIT）をもとにした独立プロジェクトです。問題が発生した場合は [PawChan の Issue](https://github.com/Lucy77m/PawChan/issues) までご報告ください。

## PawChan でできること

- **一緒にコーディング**：Claude Code、Codex、Antigravity、DeepSeek Harness の進み具合に合わせて表情と状態が変わります。Harness 設定ページから導入と復元ができ、変更前にバックアップします。
- **デスクトップで承認**：Claude Code が許可を求めたら、ペットの横のカードで許可か拒否を選べます。PawChan が起動していない場合や時間切れの場合も、元のツールはそのまま動きます。
- **会話エンジンを選ぶ**：ローカルモデル、クラウドサービス、またはパソコンに入っている ACP Agent と、文字や音声で話せます。
- **ふたりのノート**：希望すれば、記憶や毎日の出来事を読みやすい Markdown で残せます。ファイルの変更は確認後にだけ反映されます。
- **好きなキャラクターを選ぶ**：内蔵の VRM・LangCore 2D キャラクター（Live2D キャラクターは Cubism Core を含むビルドで利用可能）のほか、キャラクターカードやコミュニティのキャラクターも、クレジットとライセンスを確認して読み込めます。

## 🚀 クイックスタート

PawChan v0.1.0 を公開しました。[Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0) から Windows 用インストーラーをダウンロードできます。ソースから実行する場合は、Node 24+ と Rust stable を用意して次を実行してください：

```bash
npm install
npm run tauri:dev
```

Live2D Cubism Core は、ご自身でライセンスを得て配置する必要があります。手順は[ビルドガイド](docs/desktop-build.md)をご覧ください。

開発中のプロジェクトで、主に Windows で確認しています。Codex、Antigravity、DeepSeek Harness、ACP Agent は模擬プログラムでのみテスト済みです。macOS と Linux は未検証です。

## 📚 ドキュメント

[ソースからビルド](docs/desktop-build.md) · [VRM とリップシンク](docs/vrm.md) · [MOD の作成](docs/creating-mod-packages.md) · [トラブルシューティング](docs/troubleshooting.md) · [PawChan 設計資料（中国語）](docs/pawchan/README.md)

一部のドキュメントは Kokoro Engine（MIT）の上流ベースライン由来で、文中の Kokoro Engine は PawChan のベースを指します。PawChan 固有の説明は [PawChan 設計資料](docs/pawchan/README.md) とリリースノートを参照してください。

## 🎉 クレジット

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine) — ベースのコード、MIT。chyinan と[すべてのコントリビューター](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)に感謝します
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet) — ローカルサービス、複数ツールとの接続、安全なバックアップの設計の参考、MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe) — ACP 会話、Markdown の記憶、理由のある感情、画面デザインの参考、MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet) — DeepSeek Harness プラグインとモデル別のキャラクター切り替えの参考。コードは MIT、キャラクター素材は不使用
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE) — PawChan の前身プロジェクト、MIT

詳しい表記は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) をご覧ください。

## 📄 ライセンス

**Tsumugi** (VRM) · [AvatarSample_A — VRoid Project, pixiv Inc.](src-tauri/resources/vrm/NOTICE.md) · [モデルの利用条件](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)

コアコードは **MIT License** で公開されています。

上流コードの著作権は chyinan に帰属します。[LICENSE](LICENSE) をご覧ください。

### 同梱の DeepSeek 娘（LangCore 2D）

同梱されている DeepSeek 娘（`characters/deepseek/`）はコミュニティによる二次創作であり、**CC BY-NC-SA 4.0** で配布されています。**商用利用は禁止**されており、本プロジェクトの MIT ライセンスには含まれません。原作者・イラストのクレジット、出典リンク、ライセンス条文は [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md) をご覧ください。

### ⚠️ Live2D Cubism SDK に関する注意

本プロジェクトは **Live2D Cubism SDK** を使用しており、関連部分は Live2D Inc. に帰属します。コンパイル、配布、改変時は以下のライセンスを遵守してください。

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

> 年間売上高が 1,000 万円を超える中・大規模企業は、Live2D Inc. との別途商用ライセンス契約が必要になる場合があります。

### ⚠️ 同梱 Live2D サンプルモデルに関する注意

同梱の標準モデル **Hiyori Momose - PRO** は Live2D 公式サンプルデータです。このサンプルモデルの利用は Live2D Free Material License Agreement およびサンプルデータ利用条件に従います。

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)

クレジット: Illustration: Kani Biimu / Modeling: Live2D。Hiyori Momose のキャラクターデザインを改変しないでください。一般ユーザーまたは小規模事業者以外の利用者は、Live2D Inc. の追加許可が必要か確認してください。

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
