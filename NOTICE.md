# Copyright and third-party notices

CaptionShot is Copyright (c) 2026 alokstates and is released under the [MIT License](LICENSE).

The MIT License covers CaptionShot's own code. The app is built from open-source libraries, which stay under their
own licences:

| Component | Used for | Licence |
|---|---|---|
| [iced](https://github.com/iced-rs/iced) | Windows and drawing on screen | MIT |
| [wgpu](https://github.com/gfx-rs/wgpu) and [tiny-skia](https://github.com/linebender/tiny-skia) | Graphics | wgpu: MIT or Apache-2.0; tiny-skia: BSD-3-Clause |
| [cosmic-text](https://github.com/pop-os/cosmic-text) | Text layout, including Hindi | MIT or Apache-2.0 |
| [tray-icon](https://github.com/tauri-apps/tray-icon), [arboard](https://github.com/1Password/arboard), [rfd](https://github.com/PolyMeilex/rfd) | Tray icon, clipboard, save dialogs | tray-icon and arboard: MIT or Apache-2.0; rfd: MIT |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls) and [ring](https://github.com/briansmith/ring) | Secure connection for Hindi suggestions | ureq: MIT or Apache-2.0; rustls: Apache-2.0, ISC or MIT; ring: Apache-2.0 and ISC |
| [Mukta fonts](https://github.com/EkType/Mukta) | Hindi text | SIL Open Font License 1.1 |

The full list of 294 libraries, with versions and licences, is in
[`licenses/RUST-LIBRARIES.md`](licenses/RUST-LIBRARIES.md), and their licence texts are in
[`licenses/THIRD-PARTY-LICENSES.txt`](licenses/THIRD-PARTY-LICENSES.txt). The Mukta licence is at
[`fonts/OFL.txt`](fonts/OFL.txt). These files are also installed with the app.

## Trademarks

Windows, Google and other product names belong to their owners. CaptionShot is an independent project and is not
affiliated with or endorsed by them.
