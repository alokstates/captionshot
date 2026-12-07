# Contributing to CaptionShot

Thanks for helping out. Bug reports, ideas and code are all welcome.

## Reporting a bug

[Open an issue](https://github.com/alokstates/captionshot/issues/new) and include:

- Your operating system and CaptionShot version
- What you did, what you expected, and what happened

Public issues can be seen by everyone, so check any screenshots for private information before attaching them.

## Changing the code

1. Fork the repo and create a branch.
2. Install Rust from [rustup.rs](https://rustup.rs), then run the app from source:

   ```powershell
   cargo run
   ```

   `cargo run -- --capture` opens the capture screen at once, and `cargo run -- --selftest` runs the built-in check.
3. Run `cargo test`. If your change affects how something looks, try it at 100% and 150% display scaling.
4. Run `build.bat` to build the installer and the release self-test.
5. Open a pull request saying what changed and why. GitHub builds and tests it on Windows.

The code is in `src/`: `app.rs` runs the tray app and its windows, `overlay.rs` is the capture screen,
`composer.rs` combines several shots, and `render.rs` draws the final image. Please keep changes focused, and open
an issue first for anything large.

## Licence

By submitting a contribution, you agree that it is released under the project's [MIT License](LICENSE), and that
you have the right to submit it.
