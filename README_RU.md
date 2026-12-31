<div align="center">
  <a href="README.md">简体中文</a> | <a href="README_ZH-TW.md">繁體中文</a> | <a href="README_EN.md">English</a> | <a href="README_JA.md">日本語</a> | <a href="README_KO.md">한국어</a> | <a href="README_RU.md">Русский</a>
</div>

<p align="center">
  <img src="logo.png" alt="PawChan" width="160" />
</p>

<h1 align="center">PawChan</h1>
<p align="center"><strong>Настольный компаньон, который рядом, пока вы работаете с AI-инструментами для кода.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-2EA44F" alt="MIT License" />
</p>

PawChan — независимый проект на основе [Kokoro Engine](https://github.com/chyinan/Kokoro-Engine) (MIT). О проблемах сообщайте в [трекер PawChan](https://github.com/Lucy77m/PawChan/issues).

## Что можно делать с PawChan

- **Писать код вместе:** выражение и статус питомца меняются вслед за работой Claude Code, Codex, Antigravity и DeepSeek Harness. Подключение и откат — на странице Harness в настройках; перед изменениями создаётся резервная копия.
- **Подтверждать действия с рабочего стола:** когда Claude Code просит разрешение, выберите «Разрешить» или «Отклонить» на карточке рядом с питомцем. Если PawChan закрыт или время вышло, инструмент работает как обычно.
- **Выбирать собеседника:** общайтесь текстом или голосом через локальную модель, облачный сервис или установленный на компьютере ACP Agent.
- **Вести общий дневник:** по желанию воспоминания и события дня сохраняются в понятном Markdown. Ваши правки применяются только после подтверждения.
- **Выбирать персонажа:** используйте встроенных VRM- и LangCore 2D-персонажей (персонажи Live2D доступны в сборках с Cubism Core) или импортируйте карточки и персонажей сообщества, проверив авторство и лицензию.

## 🚀 Быстрый старт

PawChan v0.1.0 уже выпущен: установщик для Windows можно скачать на странице [Releases](https://github.com/Lucy77m/PawChan/releases/tag/v0.1.0). Также можно запустить из исходников: установите Node 24+ и Rust stable, затем выполните:

```bash
npm install
npm run tauri:dev
```

Live2D Cubism Core нужно получить самостоятельно по его лицензии. См. [руководство по сборке](docs/desktop-build.md).

Проект в разработке и проверялся в основном на Windows. Codex, Antigravity, DeepSeek Harness и ACP Agent проверены только с имитацией программ; macOS и Linux не проверялись.

## 📚 Документация

[Сборка из исходников](docs/desktop-build.md) · [VRM и синхронизация губ](docs/vrm.md) · [Создание модов](docs/creating-mod-packages.md) · [Решение проблем](docs/troubleshooting.md) · [Проектные документы PawChan (на китайском)](docs/pawchan/README.md)

Часть документов взята из исходной базы Kokoro Engine (MIT); Kokoro Engine в них — основа PawChan. Документация PawChan находится в [проектных документах PawChan](docs/pawchan/README.md) и примечаниях к релизам.

## 🎉 Благодарности

- [**chyinan/Kokoro-Engine**](https://github.com/chyinan/Kokoro-Engine) — Основа кода, MIT. Спасибо chyinan и [всем участникам](https://github.com/chyinan/Kokoro-Engine/graphs/contributors)
- [**ChanceYu/CoPet**](https://github.com/ChanceYu/CoPet) — Идеи локального сервиса, подключения инструментов и безопасных резервных копий, MIT
- [**meet447/Meuxe**](https://github.com/meet447/Meuxe) — Идеи ACP-диалога, памяти в Markdown, эмоций с причиной и стиля интерфейса, MIT
- [**lokicorvus/crosspet**](https://github.com/lokicorvus/crosspet) — Идеи плагина DeepSeek Harness и смены персонажа по модели; код MIT, графика персонажей не используется
- [**Lucy77m/FEIXUE**](https://github.com/Lucy77m/FEIXUE) — Предшественник PawChan, MIT

Полный список — в [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## 📄 Лицензия

**Tsumugi** (VRM) · [AvatarSample_A — VRoid Project, pixiv Inc.](src-tauri/resources/vrm/NOTICE.md) · [Лицензия модели](https://vroid.pixiv.help/hc/ja/articles/4402394424089-AvatarSample-A-Z)

Основной код проекта распространяется по **MIT License**.

Авторские права на исходный код базового проекта принадлежат chyinan, см. [LICENSE](LICENSE).

### Встроенная DeepSeek-тян (LangCore 2D)

Встроенная DeepSeek-тян (`characters/deepseek/`) — фанатская работа сообщества, распространяемая по **CC BY-NC-SA 4.0**. **Коммерческое использование запрещено**, и она не входит в лицензию MIT проекта. Авторы, ссылки на источники и текст лицензии — в [characters/deepseek/LICENSE.md](characters/deepseek/LICENSE.md).

### ⚠️ Уведомление о Live2D Cubism SDK

Проект использует **Live2D Cubism SDK**, а связанные части принадлежат Live2D Inc. При компиляции, распространении и модификации проекта необходимо соблюдать лицензии Live2D:

- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)

> Для компаний с годовой выручкой выше 10 млн иен может потребоваться отдельное коммерческое лицензионное соглашение с Live2D Inc.

### ⚠️ Уведомление о встроенной примерной модели Live2D

Встроенная модель по умолчанию **Hiyori Momose - PRO** является официальным примером данных Live2D. Использование этой модели регулируется Live2D Free Material License Agreement и условиями использования sample data.

- [Live2D Sample Data](https://www.live2d.com/en/learn/sample/)
- [Live2D Sample Model Terms](https://www.live2d.com/en/learn/sample/model-terms/)

Кредиты: Illustration: Kani Biimu / Modeling: Live2D. Не изменяйте дизайн персонажа Hiyori Momose. Пользователям, не относящимся к General Users или Small-Scale Enterprise Users, следует проверить, требуется ли дополнительное разрешение Live2D Inc.

---

**PawChan** is an open-source project.
Live2D is a registered trademark of Live2D Inc.
