# Клиентский мод на Fabric 26.3

Эта папка — место для исходного кода клиентского мода под Fabric 26.3. Поддерживаются два сценария.

## Вариант 1: исходники мода

Положите сюда проект мода со стандартной структурой Fabric:

```
client-mod/
├── build.gradle
├── gradle.properties
└── src/
    └── main/
        ├── java/            Код мода
        └── resources/
            └── fabric.mod.json
```

Опорные координаты для `build.gradle` (loom):

- `minecraft "com.mojang:minecraft:26.3"`
- mappings: актуальные Yarn-маппинги для 26.3 — посмотрите точный build на `https://meta.fabricmc.net/v2/versions/yarn/26.3`
- `modImplementation "net.fabricmc:fabric-loader:0.20.1"` (или новее — актуальный стабильный возвращается `https://meta.fabricmc.net/v2/versions/loader`)
- `modImplementation "net.fabricmc.fabric-api:fabric-api:..."` — версия Fabric API под 26.3 берётся с `https://modrinth.com/mod/fabric-api`

Сборка: `./gradlew build`, готовый jar появится в `build/libs/`.

## Вариант 2: ссылка на сборку или релиз

Готовый `.jar` можно подключить без исходников:

- через вкладку **Моды → Добавить файл** (выбор jar на диске);
- через вкладку **Моды → Добавить по ссылке** — прямая ссылка на jar, например релиз в GitHub Releases.

## Требования

Мод должен содержать `fabric.mod.json` с полями `id`, `version` и секцией `depends`. Лаунчер показывает совместимость по `minecraft`, `fabricloader` и `java`; для большинства модов требуется Fabric API — его наличие проверяется на вкладке «Моды».

## Исключение из индекса Git

Если исходники мода здесь не нужны в репозитории, добавьте содержимое папки в `.gitignore` — сама папка с этим README останется как точка входа для разработчика.
