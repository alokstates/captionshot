<p align="center">
  <img src="assets/header.png" alt="CaptionShot: a laptop showing a website in development being captured, and the finished screenshot with the layout bugs boxed, circled and arrowed in red, above a Hindi caption bar that says what to fix." width="100%">
</p>

<p align="center">
  <a href="https://github.com/alokstates/captionshot/releases/latest"><img src="https://img.shields.io/github/v/release/alokstates/captionshot?label=release&color=007AFF" alt="Latest release"></a>
  <a href="https://github.com/alokstates/captionshot/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/alokstates/captionshot/build.yml?branch=main&label=build" alt="Build status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-007AFF" alt="Platform: Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/alokstates/captionshot?color=007AFF" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#run-or-build-from-source">Build</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

CaptionShot is a free, open-source screenshot tool that lives in your Windows system tray. Press the hotkey, mark up the screen, add a caption, then save or copy the result.

## Install

Open a terminal and paste one line. You don't need Python. Run the same line again to update.

```powershell
irm https://raw.githubusercontent.com/alokstates/captionshot/main/install.ps1 | iex
```

| | |
|---|---|
| **Hotkey** | Print Screen |
| **Installs to** | `%LocalAppData%\Programs\CaptionShot` |
| **Settings** | `%APPDATA%\CaptionShot` |
| **Admin rights** | Not needed |

<details>
<summary><b>What to expect on Windows</b></summary>

The install command sets CaptionShot to start when you sign in, and makes the Print Screen key open it instead of Snipping Tool. To give the key back, turn on *Use the Print Screen key to open screen capture* in Windows Settings > Accessibility > Keyboard.

The app isn't code-signed, so a setup file downloaded through a browser may show "Windows protected your PC". Choose More info > Run anyway.
</details>

## Features

- **Mark up:** pen, line, rectangle, oval, marker and text, each with its own size
- **Curved arrows:** drag along any path and the arrow follows it as a smooth curve, or stays straight if you drag straight
- **Caption bar:** add a caption below the screenshot, with an optional date and window-title stamp
- **Hindi typing:** type in Hinglish and get Hindi, with suggestions that learn the words you pick
- **Several shots at once:** collect screenshots and combine them into one image
- **Your way:** choose your own hotkey and save folder, and copy or save with one key

## Privacy

CaptionShot has no accounts, analytics or ads, and your screenshots aren't uploaded. There are two things to know:

- **Hindi typing** is off until you turn it on. While it's on, each word you type in a caption is sent to Google's Input Tools service for suggestions.
- **The caption stamp** is on by default and adds the active window's title to the image. Check it before sharing, or turn it off in settings.

Read the full [Privacy Policy](PRIVACY.md).

## Uninstall

Settings > Apps > CaptionShot > Uninstall.

Your settings stay in place, so a reinstall keeps them. To remove them too, delete the settings folder listed above.

## Run or build from source

You need Python 3.10 to 3.15.

```bash
python -m pip install -r packaging/requirements-build.txt
python captionshot.py
```

To build the installer, run `build.bat`. It builds in a private `.venv-build` folder, runs the bug-fix tests (`tests/test_fixes.py`) and the packaged app's self-test, and writes `dist\CaptionShot-Setup-<version>.exe`.

<details>
<summary><b>Publishing a new version</b></summary>

1. Change the version in `captionshot.py` (`APP_VERSION`), `packaging/CaptionShot.iss`, `packaging/version_info.txt` and `build.bat`.
2. Commit, then tag and push:

   ```bash
   git tag v1.2.3
   git push origin main --tags
   ```

GitHub Actions builds and tests it, publishes the release, then tests the install command on a clean Windows machine.
</details>

## Contributing

CaptionShot is built in public, and bug reports, ideas and pull requests are all welcome. Start with the [contributing guide](CONTRIBUTING.md). To report a security problem, see [SECURITY.md](SECURITY.md).

## Legal

Copyright © 2026 alokstates. Released under the [MIT License](LICENSE).

[Privacy Policy](PRIVACY.md) · [Terms of Use](TERMS.md) · [Third-party notices](NOTICE.md)
