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
  <a href="#captionshot-vs-snipping-tool">Vs Snipping Tool</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#run-or-build-from-source">Build</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

# CaptionShot: a free Snipping Tool alternative with captions

CaptionShot is a free, open-source screenshot tool for Windows 10 and 11. Press Print Screen, circle the problem with a curved arrow, and type one line under the shot, in English or Hindi. Then copy it and paste it into any chat, ticket or email.

**[Download for Windows](https://github.com/alokstates/captionshot/releases/latest/download/CaptionShot-Setup-windows-x64.exe)** · 29 MB · no account · no admin rights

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

- **Pick a window with one click:** press the hotkey, then press it again. The window under the pointer lights up; click to take it, or click the desktop or taskbar for the whole screen. In Chrome, Edge and similar browsers, point at the page to take only the page, or at the tabs and toolbar to take the whole window
- **Mark up:** pen, line, rectangle, oval, marker and text, each with its own size
- **Curved arrows:** drag along any path and the arrow follows it as a smooth curve, or stays straight if you drag straight
- **Caption bar:** add a caption below the screenshot, with an optional date and window-title stamp
- **Hindi typing:** type in Hinglish and get Hindi, with suggestions that learn the words you pick
- **Several shots at once:** collect screenshots and combine them into one image
- **Your way:** choose your own hotkey and save folder, and copy or save with one key

## CaptionShot vs Snipping Tool

Snipping Tool is good at grabbing the screen. CaptionShot is for explaining what's on it.

| | CaptionShot | Snipping Tool |
|---|---|---|
| A caption bar under the screenshot | Yes | Not offered |
| Date and window-title stamp | Yes | Not offered |
| Arrows that curve along your drag | Yes | Straight arrows |
| Type text right on the shot | Yes | Opens Paint for text |
| Hindi typing from Hinglish | Yes, optional | Not offered |
| Several shots combined into one image | Yes, Bulk mode | Not offered |
| Choose your own capture hotkey | Yes | Fixed shortcuts |
| Open source | Yes, MIT | No |

**Where Snipping Tool is still better:** copying text out of a screenshot, screen recording and GIF export, and a 1 to 5 second capture delay. Copying text is on our roadmap. Both tools can live on one PC.

Snipping Tool features were checked on 9 Dec 2026 against Microsoft's [support article](https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b) and the [Windows Insider blog](https://blogs.windows.com/windows-insider/?s=snipping+tool). "Not offered" means Microsoft doesn't document it. If something is out of date, [open an issue](https://github.com/alokstates/captionshot/issues).

## Roadmap

CaptionShot is built in public: every change is a commit here. [Suggest or vote on what comes next](https://github.com/alokstates/captionshot/issues).

**Shipped**
- 2.3.1: in Chrome and Edge, point at the page to take only the page
- 2.3.0: press the hotkey twice to pick a window with one click
- 2.2.3: no stray white mark in the corner when you press the key
- 2.2.2: a thinner frame round the shot
- 2.2.1: captions fit on full-screen shots
- 2.2.0: update from Settings with one click

**In progress**
- CaptionShot for Chrome, free on the Chrome Web Store

**Planned**
- Check for updates by itself, once a day
- A signed installer, so Windows stops showing "Windows protected your PC"
- A blur tool to hide names and passwords before sharing
- Copy text out of a screenshot, read on your PC
- Scrolling capture for long pages
- Captions in Marathi, Bengali and Tamil
- Install with `winget`
- Later: a version for Mac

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

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Only the installer built by this repository's GitHub Actions workflow from a version tag is signed, and each signing request is approved by hand.
- Committers and reviewers: [alokstates](https://github.com/alokstates)
- Approvers: [alokstates](https://github.com/alokstates)

Privacy: CaptionShot sends nothing over the network unless you ask it to. The two exceptions are both switched on by you: Hindi typing sends each word to Google Input Tools, and Check for updates contacts GitHub. See the [privacy policy](PRIVACY.md).

## Contributing

CaptionShot is built in public, and bug reports, ideas and pull requests are all welcome. Start with the [contributing guide](CONTRIBUTING.md). To report a security problem, see [SECURITY.md](SECURITY.md).

## Legal

Copyright © 2026 alokstates. Released under the [MIT License](LICENSE).

[Privacy Policy](PRIVACY.md) · [Terms of Use](TERMS.md) · [Third-party notices](NOTICE.md)
