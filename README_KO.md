<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>AI 코딩 도구로 일하는 동안 곁을 지키는 데스크톱 친구.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan은 [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine)(MIT)을 바탕으로 한 독립 프로젝트입니다. 문제가 발생하면 [PawChan 이슈](https://github.com/Lucy77m/PawChan/issues)에 알려 주세요.

## PawChan으로 할 수 있는 일

- **함께 코딩하기**: Claude Code, Codex, Antigravity, DeepSeek Harness의 진행 상황에 따라 펫의 표정과 상태가 바뀝니다. Harness 설정 페이지에서 설치하거나 되돌릴 수 있고, 변경 전에 백업합니다.
- **데스크톱에서 승인하기**: Claude Code가 권한을 요청하면 펫 옆 카드에서 허용이나 거부를 선택하세요. PawChan이 꺼져 있거나 시간이 초과되어도 원래 도구는 그대로 동작합니다.
- **대화 엔진 고르기**: 로컬 모델, 클라우드 서비스 또는 컴퓨터에 설치된 ACP Agent와 글이나 음성으로 대화하세요.
- **우리의 노트**: 원하면 기억과 매일의 일을 읽기 쉬운 Markdown으로 남길 수 있습니다. 파일에서 고친 내용은 확인한 뒤에만 반영됩니다.
- **마음에 드는 캐릭터 고르기**: 내장 VRM·LangCore 2D 캐릭터(Cubism Core가 포함된 빌드에서는 Live2D 캐릭터 제공)를 쓰거나, 저작자 표시와 라이선스를 확인하고 캐릭터 카드와 커뮤니티 캐릭터를 가져오세요.

## 🚀 빠른 시작

PawChan v0.1.0이 공개되었습니다. [Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0)에서 Windows 설치 파일을 내려받을 수 있습니다. 소스에서 실행하려면 Node 24+와 Rust stable을 준비한 뒤 다음을 실행하세요:

```bash
npm install
npm run tauri:dev
```

Live2D Cubism Core는 직접 라이선스를 받아 넣어야 합니다. [빌드 안내](docs/desktop-build.md)를 참고하세요.

아직 개발 중이며 주로 Windows에서 확인했습니다. Codex, Antigravity, DeepSeek Harness, ACP Agent는 모의 프로그램으로만 테스트했고 macOS와 Linux는 테스트하지 않았습니다.

## 📚 문서

[소스 빌드](docs/desktop-build.md) · [VRM 및 립싱크](docs/vrm.md) · [모드 제작](docs/creating-mod-packages.md) · [문제 해결](docs/troubleshooting.md) · [PawChan 설계 문서(중국어)](docs/pawchan/README.md)

일부 문서는 Kokoro Engine(MIT) 업스트림 기준에서 가져왔으며, 문서 속 Kokoro Engine은 PawChan의 기반을 뜻합니다. PawChan 고유 설명은 [PawChan 설계 문서](docs/pawchan/README.md)와 릴리스 노트를 참고하세요.

## 🎉 감사의 말

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine): 기반 코드, MIT. chyinan과 [모든 기여자](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)에게 감사드립니다
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet): 로컬 서비스, 여러 도구 연결, 안전한 백업의 디자인 참고, MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe): ACP 대화, Markdown 기억, 이유 있는 감정, 화면 스타일의 디자인 참고, MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet): DeepSeek Harness 플러그인과 모델별 캐릭터 전환 참고. 코드는 MIT이며 캐릭터 소재는 사용하지 않음
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE): PawChan의 이전 프로젝트, MIT

전체 저작자 표시는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)를 참고하세요.

## 📄 라이선스

**Tsumugi** (VRM) · [AvatarSample_A — VRoid Project, pixiv Inc.](src-tauri/resources/vrm/NOTICE.md) · [모델 라이선스](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)

핵심 코드는 **MIT License**를 따릅니다.

원본 코드의 저작권은 chyinan에게 있습니다. [LICENSE](LICENSE)를 참고하세요.

### 포함된 DeepSeek娘(LangCore 2D)

포함된 DeepSeek娘(`characters/deepseek/`)은 커뮤니티 2차 창작물이며 **CC BY-NC-SA 4.0** 라이선스로 배포됩니다. **상업적 이용은 금지**되며 프로젝트의 MIT 라이선스에 포함되지 않습니다. 원작자와 일러스트 크레딧, 출처 링크, 라이선스 원문은 [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md)를 참고하세요.

### ⚠️ Live2D Cubism SDK 고지

본 프로젝트는 **Live2D Cubism SDK**를 사용하며 관련 부분은 Live2D Inc.에 귀속됩니다. 컴파일, 배포, 수정 시 아래 라이선스를 준수해야 합니다.

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

> 연 매출 1,000만 엔을 초과하는 중대형 기업은 Live2D Inc.와 별도 상용 라이선스 계약이 필요할 수 있습니다.

### ⚠️ 포함된 Live2D 샘플 모델 고지

기본 모델로 포함된 **Hiyori Momose - PRO**는 Live2D 공식 샘플 데이터입니다. 이 샘플 모델의 사용은 Live2D Free Material License Agreement 및 샘플 데이터 약관을 따릅니다.

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)

크레딧: Illustration: Kani Biimu / Modeling: Live2D. Hiyori Momose의 캐릭터 디자인을 수정하지 마세요. 일반 사용자 또는 소규모 사업자가 아닌 사용자는 Live2D Inc.의 추가 허가가 필요한지 확인해야 합니다.

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
