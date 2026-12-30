# Сборка для Windows x64

Для обычной установки используйте [готовый ZIP](https://github.com/Sixth49/streamtube-vot/releases/latest/download/Install-StreamTube-VOT-Windows-x64.zip). Команды ниже предназначены для разработчиков. Выполняйте их в PowerShell из корня этого репозитория.

## Подготовка

Понадобятся Git, Python 3.10 или новее, Node.js с npm, Rust 1.92 или новее с целью `x86_64-pc-windows-msvc`, Visual Studio Build Tools с C++ и Windows SDK. Для упаковки используется `csc.exe` из .NET Framework 4 и Windows Forms. Для сборки JavaScript удобно использовать ту же версию Node.js, что и в установщике.

В качестве основы взят [Stream Tube Desktop v1.2.5](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/tree/7659f82c0049508d3b0b163b58c862e2bb99acc2). Скрипт проверяет коммит и чистоту рабочей копии, применяет [патч](../streamtube-1.2.5.patch) и добавляет [новые файлы](../streamtube) в соответствующие папки. Подготовку выполняют один раз для свежего клона.

```powershell
git -c core.autocrlf=false clone --depth 1 --branch v1.2.5 https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop.git upstream
python installer/build.py prepare
```

## Сборка плеера

```powershell
Push-Location upstream
try {
    npm.cmd --prefix tools/vot ci
    if ($LASTEXITCODE) { throw 'npm ci failed' }
    npm.cmd --prefix tools/vot run build
    if ($LASTEXITCODE) { throw 'VOT bundle failed' }
    node tools/vot/languages.test.mjs
    if ($LASTEXITCODE) { throw 'Language tests failed' }
    node tools/vot/upload.test.mjs
    if ($LASTEXITCODE) { throw 'Audio upload tests failed' }
    $env:STREAMTUBE_EMBED_VOT = '1'
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    cargo build --locked
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    cargo test --locked vot
} finally {
    Remove-Item Env:STREAMTUBE_EMBED_VOT, Env:CARGO_PROFILE_DEV_DEBUG -ErrorAction SilentlyContinue
    Pop-Location
}
```

В установщике v1.2.1 использован профиль Cargo `dev`. Параметр `STREAMTUBE_EMBED_VOT` встраивает файл `tools/vot/dist/streamtube-vot.mjs` в плеер и включает графическую подсистему Windows. Для оптимизированной сборки добавьте `--release` в команду сборки и передайте `--app upstream/target/release/streamtube.exe` обоим скриптам из следующего раздела.

## Упаковка и тест

В папку `downloads` положите два официальных архива, сохранив их имена. Скрипт проверит SHA-256 перед чтением файлов.

| Архив | SHA-256 |
| --- | --- |
| [StreamTube-1.2.5-windows-x64.zip](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/releases/download/v1.2.5/StreamTube-1.2.5-windows-x64.zip) | `a0736e01e74e984ce26e22fe26421f07408b7829316b5f17a1a9cdc8699f7e10` |
| [node-v24.24.0-win-x64.zip](https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip) | `97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc` |

```powershell
python installer/build.py package
python installer/test_setup.py
Get-FileHash dist/Install-StreamTube-VOT-Windows-x64.zip -Algorithm SHA256
```

Упаковщик проверяет наличие встроенного JavaScript и графической подсистемы Windows, добавляет [значок](../assets/streamtube-vot.ico), плеер, переносимый Node.js и уведомления о лицензиях. DLL плеера остаются в папке исходной установки. Тест запускает собранный установщик только во временной копии, проверяет выбор папки, резервную копию, повторную установку, обработку конфликтов, значок и запуск Node.js с пустым `PATH`.

Для проверки обновления с версии 1.0.0, 1.1.0 или 1.2.0 передайте тесту аргумент `--previous` с путём к плееру из этого релиза. Тест использует временную копию. Тесты JavaScript имитируют сервис, проверяют языки, авторизацию, отключение отправки, готовый перевод, обработку плейлистов и загрузку по частям.

Сетевой тест `english_with_upload` по умолчанию пропущен. Для него в каталоге `upstream` с теми же переменными сборки задайте `VOT_TEST_PUBLIC_VIDEO` с идентификатором разрешённого к отправке публичного ролика YouTube и выполните `cargo test --locked english_with_upload -- --ignored --nocapture`. Этот тест разрешает передачу аудио Яндексу независимо от настроек плеера. Для сохранения перевода укажите путь к новому файлу в `VOT_TEST_OUTPUT`.

Проверить реальную озвучку можно вручную на коротком англоязычном видео. Включите VOT, измените обе громкости, перемотайте ролик, выключите перевод и убедитесь, что звук оригинала восстановился. Проверьте смену языка во время перевода. Для живых голосов выберите перевод на русский и войдите в Яндекс. Проверьте два видео с разными исходными языками.

## Что входит в исходники

- [vot.rs](../streamtube/src/player/vot.rs) управляет временными файлами, дочерним процессом Node.js и смешиванием звука в libmpv.
- [vot_login.rs](../streamtube/src/player/vot_login.rs) реализует OAuth с PKCE и хранение токена через Windows DPAPI. Использован публичный идентификатор клиента из [модуля авторизации VOT](https://github.com/ilyhalight/voice-over-translation/blob/0e708e8b4e6777041f97542516d23a35c5d291fe/src/modules/auth/yandex.ts). Для публичного распространения стоит согласовать использование этого клиента с авторами VOT.
- [bridge.mjs](../streamtube/tools/vot/bridge.mjs) вызывает [vot.js](https://github.com/FOSWLY/vot.js) и получает озвучку. При включённых живых голосах токен передаётся дочернему процессу через стандартный ввод.
- [upload.mjs](../streamtube/tools/vot/upload.mjs) получает отдельную звуковую дорожку через локальный прокси плеера и отправляет её через vot.js при статусе `AUDIO_REQUESTED` и включённой настройке.
- [VotSetup.cs](../installer/VotSetup.cs) проверяет файлы и устанавливает VOT. Стандартную папку задаёт [установщик Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/blob/v1.2.5/installer/streamtube.iss). Обе версии получают один исполняемый файл при [сборке для Windows](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/blob/v1.2.5/.github/workflows/windows.yml).
- [make-icon.ps1](../installer/make-icon.ps1) упаковывает PNG в многоразмерный ICO. Готовый ICO уже в репозитории. [Описание значка](icon.md).
