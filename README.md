# AstralLauncher

Компактный лаунчер на Rust для **Minecraft 26.3** и **Fabric 26.3** в тёмной «звёздной» стилистике: закруглённое окно поверх обоев с туманностью, крупный заголовок версии, синяя акцентная карточка памяти и большая кнопка запуска. Все иконки — векторные SVG (Lucide-стиль), эмодзи не используются.

## Возможности

- Три вкладки — **Игра**, **Моды**, **Настройки**; панель вкладок размещается слева или справа (переключатель в настройках, выбор сохраняется в конфиге).
- Установка Minecraft 26.3 и Fabric Loader: манифесты Mojang (`piston-meta`) и Fabric Meta, параллельное скачивание с ограничением конкурентности и проверкой целостности SHA-1.
- Автозагрузка Java: требуемая версия берётся из манифеста версии (для Minecraft 26.3 это Java 25), рантайм скачивается с Adoptium Temurin и распаковывается в папку установки; можно указать и свой путь к java.
- Офлайн-режим: вход по нику, UUID генерируется по алгоритму `OfflinePlayer`.
- Менеджер модов Fabric: включение/выключение (переименование в `.disabled`), добавление `.jar` файлов или прямой ссылки на сборку, удаление, проверка совместимости по `depends` (`minecraft`, `fabricloader`, `java`), индикатор наличия Fabric API.
- Настройки: RAM 2–32 GB, разрешение окна игры, параметры JVM, путь установки (по умолчанию `C:\AstralLauncher`), число параллельных загрузок, выбор обоев (3 встроенных или своё изображение), закрытие лаунчера после запуска игры.
- Прогресс установки в реальном времени: этапы, мегабайты, счётчик файлов, отмена операции.

## Производительность

- Ядро на Rust: асинхронная загрузка (`tokio` + `reqwest` с rustls), потоковая запись с SHA-1 на лету, до 3 повторов на файл, пропуск уже скачанных и проверенных файлов.
- tokio-рантайм с 2 воркерами; в простое интерфейс не опрашивается (перерисовка только по событиям или во время активной задачи).
- Продакшн-ветки без `unwrap()`: ошибки собираются через `anyhow`/`thiserror` и выводятся в журнал лаунчера.

## Сборка

```bash
cargo build --release
```

Готовый бинарник: `target/release/astral-launcher.exe` (Windows) или `target/release/astral-launcher` (Linux/macOS).

## GitHub Actions

- `.github/workflows/ci.yml` — на каждый пуш и PR: `cargo check`, `cargo test`, `cargo build --release` на Windows и Linux, загрузка артефактов.
- `.github/workflows/release.yml` — на тег `v*` (например `v1.0.0`): сборка Windows-релиза и публикация `AstralLauncher-windows-x64.zip` в GitHub Releases.

## Структура проекта

```
astral-launcher/
├── .github/workflows/        CI и релизные пайплайны
├── assets/
│   ├── fonts/                Шрифты с кириллицей (Liberation Sans, DejaVu Mono)
│   ├── icons/                SVG-иконки интерфейса и иконка приложения
│   └── wallpapers/           Обои: nebula, deep-space, midnight-grid
├── client-mod/               Место для исходников клиентского мода (см. README внутри)
├── src/
│   ├── main.rs               Точка входа, окно, иконка
│   ├── app.rs                Состояние приложения, обои, тайтл-бар, вкладки
│   ├── backend/
│   │   ├── config.rs         Конфигурация (JSON) и значения по умолчанию
│   │   ├── paths.rs          Структура папок установки
│   │   ├── manifest.rs       Типы и кэш манифестов Mojang и Fabric
│   │   ├── downloader.rs     Параллельная загрузка, SHA-1, прогресс, отмена
│   │   ├── java.rs           Автозагрузка Adoptium Temurin JRE
│   │   ├── install.rs        Сценарий установки: клиент, библиотеки, ресурсы, natives
│   │   ├── launch.rs         Сборка аргументов JVM/игры и запуск процесса
│   │   └── mods.rs           Сканер Fabric-модов и совместимость
│   └── ui/                   Тема, иконки, виджеты, вкладки
├── Cargo.toml
└── LICENSE
```

## Где что хранится

По умолчанию всё складывается в `C:\AstralLauncher` (на Linux/macOS — `~/.astral-launcher`, переопределяется переменной `ASTRAL_LAUNCHER_HOME` или в настройках):

| Папка | Содержимое |
| --- | --- |
| `launcher-config.json` | Конфигурация лаунчера |
| `cache/` | Кэш манифестов версий |
| `versions/` | JSON версий и клиентские jar |
| `libraries/` | Библиотеки Mojang и Fabric |
| `assets/` | Индексы и игровые ресурсы |
| `natives/` | Распакованные нативные библиотеки |
| `runtimes/` | Автозагруженные JRE |
| `mods/` | Моды Fabric 26.3 |
| `wallpapers/` | Пользовательские обои |
| `logs/` | Журнал запусков |

## Клиентский мод на Fabric 26.3

Папка `client-mod/` — место для исходников клиентского мода: положите туда проект (включая `src/` и `build.gradle`), соберите через Gradle и добавьте готовый `.jar` через вкладку «Моды» (файлом или прямой ссылкой на релиз). Подробности — в [client-mod/README.md](client-mod/README.md).

## Конфигурация

`launcher-config.json` создаётся при первом запуске и обновляется автоматически. Ключевые поля: `install_dir`, `tab_bar_side` (`left`/`right`), `profile` (`fabric`/`vanilla`), `game_version` (по умолчанию `26.3`), `username`, `ram_gb`, `window_width`/`window_height`, `jvm_args`, `java_path`, `java_feature`, `fabric_loader` (актуальный стабильный подставляется из Fabric Meta, резерв — `0.20.1`), `wallpaper` (`nebula`/`deep_space`/`midnight_grid`/`custom`), `custom_wallpaper`, `wallpaper_enabled`, `close_after_launch`, `download_concurrency`.

## Лицензия

MIT — см. [LICENSE](LICENSE).
