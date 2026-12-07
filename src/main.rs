//! CaptionShot: tray screenshot tool with annotations and a caption bar (Windows).
#![windows_subsystem = "windows"]
mod app;
mod arrow;
mod composer;
mod hindi;
mod layout;
mod names;
mod overlay;
mod render;
mod selftest;
mod settings;
mod shapes;
mod typer;
mod ui;
mod win;
#[cfg(test)]
mod golden_test;
#[cfg(test)]
mod header_shots;

fn main() {
    if std::env::args().any(|a| a == "--selftest") {
        std::process::exit(selftest::run());
    }
    if !win::single_instance() {
        win::alert(&format!("{} is already running", app::APP_NAME), "Find it in the tray, or press its hotkey.", false);
        return;
    }
    if let Err(e) = app::run() {
        win::alert(&format!("{} couldn't start", app::APP_NAME), &e.to_string(), false);
    }
}
