<p align="center"><a href="README.md">Русский</a> · <strong>English</strong></p>

<p align="center">
  <img src="assets/streamtube-vot.png" width="116" height="116" alt="Stream Tube + VOT">
</p>
<h1 align="center">Stream Tube + VOT</h1>
<p align="center">
  Russian, English and Kazakh voice-over translation for Stream Tube Desktop 1.2.5 on Windows x64
</p>
<p align="center">
  <strong><a href="https://github.com/Sixth49/streamtube-vot/releases/download/v1.2.1/Install-StreamTube-VOT-Windows-x64.zip">Download VOT 1.2.1 · ZIP · 51.9 MiB</a></strong>
  &nbsp; · &nbsp;
  <a href="https://github.com/Sixth49/streamtube-vot/releases/tag/v1.2.1">Release notes</a>
  &nbsp; · &nbsp;
  <a href="https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/releases/tag/v1.2.5">Get Stream Tube 1.2.5</a>
</p>

Open **⚙ → Voice-over (VOT)** in the player to choose a language and adjust the original audio and the translated voice separately. Standard voice-over works without signing in. For Russian translations, sign in to Yandex to use **Lively voices**.

## What's new in 1.2.1

- The VOT menu and messages appear in Russian when Stream Tube 1.2.5 uses Russian, Kazakh, Azerbaijani or Ukrainian. For other interface languages, VOT appears in English. You can choose the voice-over language separately.

Version 1.2.0 added audio uploads on request.

- Stream Tube can now send the original audio to Yandex when the translation service requests it. **Audio uploads are off by default.** [How to enable uploads](#when-yandex-requests-audio).
- Fixed an error that could prevent the player from retrieving the translation after an audio upload.
- Upgrading from 1.0.0 also adds source language selection, English and Kazakh voice-overs, and support for more source languages when using Lively voices in Russian.

## Install or update

1. Install [Stream Tube Desktop 1.2.5 for Windows x64](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/releases/tag/v1.2.5) or extract its official portable ZIP. Close the player if it is running.
2. Download and extract [Install-StreamTube-VOT-Windows-x64.zip](https://github.com/Sixth49/streamtube-vot/releases/download/v1.2.1/Install-StreamTube-VOT-Windows-x64.zip). Run **Install-StreamTube-VOT.exe**. You can upgrade directly from VOT 1.0.0, 1.1.0 or 1.2.0.
3. The installer prompts are in Russian. Check the proposed path and choose **Yes (Да)** to install or **No (Нет)** to browse. If a file picker opens, select `streamtube.exe` in your Stream Tube folder.
4. Open a video in Stream Tube. Go to **⚙ → Voice-over (VOT) → Voice-over language**. Choose a language, then turn on **Voice-over**.

The installer looks for the player next to the installer first, then in `%LOCALAPPDATA%\Programs\Stream Tube`. You can paste that path into File Explorer. For a portable installation, select the executable in your portable folder.

**You do not need to install Rust, Git or Node.js.** The installer backs up `streamtube.exe`, replaces it with the VOT build and places a portable `node.exe` next to it. The player and translation module run without a console window. Translation requires an internet connection.

<details>
<summary>Verify the SHA-256 checksum of the 1.2.1 ZIP</summary>

Open PowerShell in the folder containing the ZIP and run

```powershell
Get-FileHash .\Install-StreamTube-VOT-Windows-x64.zip -Algorithm SHA256
```

Compare the `Hash` value with `3FEBF01163CB59E5F302F42B3E3051A3274F1FC7B0556565125E0CEA3DA9544D`.
</details>

## Player settings

| Setting | What it does |
| --- | --- |
| Video language | Detects the language automatically or lets you choose it for the current video. |
| Voice-over language | Select Russian (default), English or Kazakh. The player remembers your choice. |
| Send audio to Yandex | Allows audio uploads only when the service requests them. This choice also applies to future videos. |
| Original audio volume | Defaults to 20%. Raise it to hear more of the original soundtrack. |
| Voice-over volume | Defaults to 100%. Lower it if the translation overpowers the original audio. |
| Lively voices | Available when translating from a supported foreign language into Russian. Requires a Yandex account. |

Supported video languages include Arabic, Chinese, English, French, German, Italian, Japanese, Korean, Russian and Spanish. The source language list excludes the selected voice-over language. Changing either language restarts an active translation. Each new video starts with automatic source language detection.

The **− / +** buttons adjust each track from 0% to 100% in steps of 10 percentage points. The player saves both levels.

### When Yandex requests audio

When you start a translation, Stream Tube sends Yandex the video URL, the selected languages and the duration if known. If that is enough, the player does not upload the original audio.

If the player asks you to allow an upload, open **⚙ → Voice-over (VOT)**, enable **Send audio to Yandex**, then start the voice-over again. When requested, the player sends the entire original audio track to Yandex, in parts if needed. It does not send video frames, record your microphone or capture audio from other apps.

Turn the setting off to stop an upload. This cannot recall data already sent. You can leave uploads off and still translate videos that only require a link.

### Enable Lively voices

1. Select Russian as the voice-over language. Choose **Sign in to Yandex** in the VOT menu and approve the sign-in in your browser.
2. Copy the full URL of the confirmation page. Return to the player and choose **Paste address and finish sign-in**.
3. Enable **Lively voices** and start the voice-over.

The confirmation URL contains a one-time code. Keep it private. Windows protects the saved token with DPAPI. Choose **Sign out of Yandex** to remove the token from the player.

## Compatibility and rollback

- The installer supports official **Stream Tube 1.2.5 for Windows x64** builds, upgrades from VOT 1.0.0, 1.1.0 and 1.2.0, and reinstalling this build. The player folder must contain `libmpv-2.dll`. The installer checks file hashes and refuses to replace an unknown `streamtube.exe` or `node.exe`.
- Translation availability varies by video. Live streams and videos longer than four hours are unsupported. Uploads require a separate YouTube audio track of up to 256 MiB.
- To roll back, close Stream Tube and rename the current `streamtube.exe` to `streamtube-vot.exe`. Find the backup you want to restore and rename it from `streamtube.exe.pre-vot-XXXXXXXX.bak` to `streamtube.exe`. If VOT added `node.exe`, you can remove it when returning to the original player.
- An official player update may overwrite the VOT build. A new player version will need a compatible integration.

## Original projects

This is an independent integration. Thanks to the maintainers of the projects below.

| Project | Contribution |
| --- | --- |
| [Stream Tube Desktop](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) · Avaneesh Inamdar | Player, menus and audio controls |
| [Voice Over Translation](https://github.com/ilyhalight/voice-over-translation) · ilyhalight | VOT project and Yandex sign-in flow |
| [vot.js](https://github.com/FOSWLY/vot.js) · FOSWLY | The `@vot.js/node` translation client |
| [mpv](https://github.com/mpv-player/mpv) | Audio mixing via libmpv |
| [Node.js](https://github.com/nodejs/node) | Portable runtime for the translation module |

[Build and test guide (Russian)](docs/build.md) · [Rust modules](streamtube/src/player) · [JavaScript module](streamtube/tools/vot/bridge.mjs) · [Player patch](streamtube-1.2.5.patch) · [Installer](installer/VotSetup.cs) · [Component licenses](licenses)
