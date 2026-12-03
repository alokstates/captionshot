//! The controller (port of Controller, captionshot.py 4142-4324): tray, hotkey, capture, the kept
//! set (bulk/collage), toasts, the hold and bulk bars, the Composer and Settings windows.
use crate::composer::{self, CMsg, Composer};
use crate::hindi::Lexicon;
use crate::overlay::{self, Msg, Next, Out, Overlay, Shot};
use crate::settings::{self, Settings, MAX_W, MIN_W, TOOL_KINDS};
use crate::ui::{self, Th, BTN, GLASS_PAD};
use crate::win::{self, Monitor};
use iced::futures::channel::mpsc;
use iced::futures::StreamExt;
use iced::keyboard::{Key, Modifiers};
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, toggler, Space};
use iced::{alignment, window, Element, Length, Size, Subscription, Task, Theme};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const APP_NAME: &str = "CaptionShot";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

static TX: Mutex<Option<mpsc::UnboundedSender<Message>>> = Mutex::new(None);
static RX: Mutex<Option<mpsc::UnboundedReceiver<Message>>> = Mutex::new(None);

/// Debug builds trace to %TEMP%\captionshot_debug.log.
pub fn log(line: &str) {
    if cfg!(debug_assertions) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("captionshot_debug.log")) {
            let _ = writeln!(f, "{} {line}", chrono::Local::now().format("%H:%M:%S%.3f"));
        }
    }
}

/// Post a message to the app from any thread (hotkey, tray, network, timers).
pub fn send(m: Message) {
    log(&format!("send {m:?}").chars().take(120).collect::<String>());
    if let Some(tx) = TX.lock().unwrap().as_ref() {
        let _ = tx.unbounded_send(m);
    }
}

/// Deliver `m` after `ms` milliseconds.
pub fn after(ms: u64, m: Message) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        send(m);
    });
}

#[derive(Debug, Clone)]
pub enum Message {
    Hotkey,
    HotkeyFailed,
    CaptureNow,
    TrayCapture,
    TraySettings,
    TrayQuit,
    Opened(window::Id, u64),
    CloseReq(window::Id),
    Closed(window::Id),
    OvFor(window::Id, Msg),
    Key(window::Id, Key, Modifiers),
    HindiAnswer(Option<window::Id>, String, Vec<String>),
    ToastEnd(window::Id),
    DragWin(window::Id),
    Resume,
    DiscardHold,
    CopyCollection,
    OpenComposer,
    DiscardCollection,
    FinishCollection,
    EditShot(usize),
    Comp(CMsg),
    Set(SetMsg),
    KeyPicked(u32, u32),
    /// Every key press (and the Print Screen release) while Settings is choosing a hotkey.
    RawKey(Key, iced::keyboard::key::Physical, Modifiers),
}

#[derive(Debug, Clone)]
pub enum SetMsg {
    ChangeKey,
    CancelKey,
    ChangeDir,
    Stamp(bool),
    Autostart(bool),
    FreeKey,
    CapPx(i32),
    Autofit(bool),
    Size(&'static str, i32),
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Overlay,
    /// Text and how long it stays (ms, counted from when it is shown).
    Toast(String, u64),
    Hold,
    Collect,
    Composer,
    Settings,
}

struct W {
    kind: Kind,
    hwnd: isize,
    /// Where it goes once its HWND is known: physical (x, y, w, h).
    rect: Option<(i32, i32, i32, i32)>,
}

pub struct App {
    pub s: Settings,
    pub lex: Lexicon,
    wins: HashMap<window::Id, W>,
    ov: Option<Overlay>,
    pub session: Vec<Shot>,
    bulk: bool,
    pub composer: Option<Composer>,
    /// The "caption for all" lives here, so closing the Composer keeps it (bug 4).
    pub overall: iced::widget::text_editor::Content,
    toasts: Vec<window::Id>,
    hidden_settings: bool,
    picking_key: bool,
    _tray: Option<tray_icon::TrayIcon>,
    t: Th,
}


fn floating(size: Size) -> window::Settings {
    window::Settings {
        size,
        visible: false,
        decorations: false,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, ..Default::default() },
        ..Default::default()
    }
}

fn app_icon() -> Option<window::Icon> {
    let px = ui::app_icon_rgba(64);
    window::icon::from_rgba(px, 64, 64).ok()
}

pub fn boot() -> (App, Task<Message>) {
    log("boot start");
    let s = settings::load();
    settings::save(&s); // rewrite once: repaired values, unknown keys kept
    let tray = make_tray(&s);
    let mut app = App {
        s,
        lex: Lexicon::load(),
        wins: HashMap::new(),
        ov: None,
        session: Vec::new(),
        bulk: false,
        composer: None,
        overall: iced::widget::text_editor::Content::new(),
        toasts: Vec::new(),
        hidden_settings: false,
        picking_key: false,
        _tray: tray,
        t: ui::theme(),
    };
    app.register_hotkey();
    let key = app.s.key_name.clone();
    log("boot: tray + hotkey done");
    let t = app.notify(&format!("Running in the tray. Press {key} to capture."));
    log("boot end");
    // --capture: open the overlay straight away (testing, and a hook for shortcuts).
    let cap = if std::env::args().any(|a| a == "--capture") { Task::done(Message::CaptureNow) } else { Task::none() };
    (app, Task::batch([t, cap]))
}

fn make_tray(s: &Settings) -> Option<tray_icon::TrayIcon> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    let menu = Menu::new();
    let cap = MenuItem::with_id("capture", format!("Capture\t{}", s.key_name), true, None);
    let set = MenuItem::with_id("settings", "Settings…", true, None);
    let quit = MenuItem::with_id("quit", format!("Quit {APP_NAME}"), true, None);
    menu.append_items(&[&cap, &set, &PredefinedMenuItem::separator(), &quit]).ok()?;
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| match e.id.0.as_str() {
        "capture" => after(250, Message::TrayCapture), // let the menu fade out first
        "settings" => send(Message::TraySettings),
        "quit" => send(Message::TrayQuit),
        _ => {}
    })));
    tray_icon::TrayIconEvent::set_event_handler(Some(|e| {
        if let tray_icon::TrayIconEvent::Click { button: tray_icon::MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
            after(150, Message::TrayCapture);
        }
    }));
    let icon = tray_icon::Icon::from_rgba(ui::app_icon_rgba(32), 32, 32).ok()?;
    tray_icon::TrayIconBuilder::new()
        .with_tooltip(format!("{APP_NAME}  ·  {} to capture", s.key_name))
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()
}

impl App {
    fn register_hotkey(&mut self) {
        let (vk, mods) = (self.s.vk, self.s.mods);
        win::start_hotkey(vk, mods, |ok| send(if ok { Message::Hotkey } else { Message::HotkeyFailed }));
        if let Some(t) = &self._tray {
            let _ = t.set_tooltip(Some(format!("{APP_NAME}  ·  {} to capture", self.s.key_name)));
        }
    }

    fn open(&mut self, kind: Kind, settings: window::Settings, rect: Option<(i32, i32, i32, i32)>) -> (window::Id, Task<Message>) {
        let (id, open) = window::open(window::Settings { icon: app_icon(), ..settings });
        self.wins.insert(id, W { kind, hwnd: 0, rect });
        (id, open.then(move |id| window::raw_id::<Message>(id).map(move |raw| Message::Opened(id, raw))))
    }

    fn close_win(&mut self, id: window::Id) -> Task<Message> {
        if let Some(w) = self.wins.remove(&id) {
            if w.hwnd != 0 {
                win::hide(w.hwnd); // gone at once, even before iced tears it down
            }
            return window::close(id);
        }
        Task::none()
    }

    fn find(&self, kind: &Kind) -> Option<window::Id> {
        self.wins.iter().find(|(_, w)| &w.kind == kind).map(|(id, _)| *id)
    }

    // ------------------------------------------------------------ toasts (stacked: bug 6)
    pub fn toast(&mut self, text: &str) -> Task<Message> {
        self.toast_for(text, 1600)
    }

    fn notify(&mut self, text: &str) -> Task<Message> {
        self.toast_for(text, 4500)
    }

    fn toast_for(&mut self, text: &str, ms: u64) -> Task<Message> {
        let mon = self.ov.as_ref().map(|o| o.mon).unwrap_or_else(win::monitor_at_cursor);
        let (tw, th) = crate::render::measure(text, crate::render::Family::UiBold, 14.0, Some(460.0));
        let size = Size::new((tw + 44.0).ceil(), (th + 26.0).ceil());
        let (id, task) = self.open(Kind::Toast(text.to_string(), ms), floating(size), None);
        self.toasts.push(id);
        if let Some(w) = self.wins.get_mut(&id) {
            w.rect = Some((mon.x, mon.y, (size.width * mon.scale).round() as i32, (size.height * mon.scale).round() as i32));
        }
        self.stack_toasts_later(mon);
        task
    }

    /// Newest toast at the bottom of the work area; older ones move up, never overlap.
    fn stack_toasts_later(&mut self, mon: Monitor) {
        let (wx, wy, ww, wh) = mon.work;
        let mut bottom = wy + wh - (90.0 * mon.scale) as i32;
        for id in self.toasts.iter().rev() {
            if let Some(w) = self.wins.get_mut(id) {
                if let Some((_, _, rw, rh)) = w.rect {
                    let r = (wx + ww / 2 - rw / 2, bottom - rh, rw, rh);
                    w.rect = Some(r);
                    if w.hwnd != 0 {
                        win::move_window(w.hwnd, r.0, r.1, r.2, r.3);
                    }
                    bottom -= rh + (8.0 * mon.scale) as i32;
                }
            }
        }
    }

    fn end_toast(&mut self, id: window::Id) -> Task<Message> {
        self.toasts.retain(|t| *t != id);
        let t = self.close_win(id);
        let mon = self.ov.as_ref().map(|o| o.mon).unwrap_or_else(win::monitor_at_cursor);
        self.stack_toasts_later(mon);
        t
    }

    // ------------------------------------------------------------ capture
    fn capture(&mut self) -> Task<Message> {
        if let Some(ov) = &mut self.ov {
            if ov.on_hold {
                return self.resume();
            }
            win::force_foreground(ov.hwnd);
            return window::gain_focus(ov.id);
        }
        // Bug 1: never capture our own windows. Toasts, bars, Composer and Settings go first.
        let mut hid = false;
        let mut tasks = Vec::new();
        for id in std::mem::take(&mut self.toasts) {
            tasks.push(self.close_win(id));
            hid = true;
        }
        for (_, w) in self.wins.iter() {
            if matches!(w.kind, Kind::Collect | Kind::Composer | Kind::Settings) && w.hwnd != 0 && win::is_visible(w.hwnd) {
                win::hide(w.hwnd);
                hid = true;
                if w.kind == Kind::Settings {
                    self.hidden_settings = true;
                }
            }
        }
        if hid {
            after(250, Message::CaptureNow); // let the screen repaint without them
        } else {
            tasks.push(self.capture_now());
        }
        Task::batch(tasks)
    }

    fn capture_now(&mut self) -> Task<Message> {
        if self.ov.is_some() {
            return Task::none();
        }
        let title = win::foreground_title();
        let mon = win::monitor_at_cursor();
        let Some(pix) = win::capture(&mon) else {
            return self.notify("Could not capture the screen. Try again.");
        };
        let mut stamp = String::new();
        if self.s.stamp {
            stamp = chrono::Local::now().format("%d %b %Y, %H:%M").to_string();
            if !title.is_empty() {
                stamp += &format!("  ·  {title}");
            }
        }
        self.open_overlay(mon, Arc::new(pix), &stamp, None)
    }

    fn open_overlay(&mut self, mon: Monitor, pix: Arc<image::RgbaImage>, stamp: &str, edit: Option<usize>) -> Task<Message> {
        let size = Size::new(pix.width() as f32 / mon.scale, pix.height() as f32 / mon.scale);
        let settings = window::Settings {
            size,
            visible: false,
            decorations: false,
            resizable: false,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, ..Default::default() },
            ..Default::default()
        };
        let rect = (mon.x, mon.y, pix.width() as i32, pix.height() as i32);
        let (id, task) = self.open(Kind::Overlay, settings, Some(rect));
        let session_len = self.session.len();
        let mut ov = Overlay::new(id, mon, pix, stamp, &self.s, edit, session_len, self.bulk);
        if let Some(i) = edit {
            let shot = self.session[i].clone();
            ov.restore(&shot, &self.s);
        }
        self.ov = Some(ov);
        task
    }

    /// Bug 2: a kept shot re-opens with its own geometry (pixels and scale), on its own monitor
    /// when that monitor is still there, so it is never stretched to another screen's size.
    fn edit_shot(&mut self, i: usize) -> Task<Message> {
        if i >= self.session.len() || self.ov.is_some() {
            return Task::none();
        }
        let shot = self.session[i].clone();
        let mut mon = shot.mon;
        if !win::monitors().iter().any(|m| m.x == mon.x && m.y == mon.y) {
            let cur = win::monitor_at_cursor();
            mon.x = cur.x;
            mon.y = cur.y;
            mon.work = cur.work;
        }
        self.open_overlay(mon, shot.pix.clone(), &shot.stamp, Some(i))
    }

    fn close_overlay(&mut self) -> Task<Message> {
        let Some(ov) = self.ov.take() else { return Task::none() };
        let mut tasks = vec![self.close_win(ov.id)];
        if let Some(h) = self.find(&Kind::Hold) {
            tasks.push(self.close_win(h));
        }
        if self.hidden_settings {
            self.hidden_settings = false;
            if let Some(id) = self.find(&Kind::Settings) {
                if let Some(w) = self.wins.get(&id) {
                    win::show(w.hwnd);
                }
            }
        }
        if !ov.handing_off && !self.session.is_empty() {
            tasks.push(if ov.edit_index.is_some() { self.open_composer() } else { self.pause_collection() });
        }
        Task::batch(tasks)
    }

    fn resume(&mut self) -> Task<Message> {
        let mut t = Task::none();
        if let Some(h) = self.find(&Kind::Hold) {
            t = self.close_win(h);
        }
        if let Some(ov) = &mut self.ov {
            ov.on_hold = false;
            win::show(ov.hwnd);
            win::force_foreground(ov.hwnd);
            let id = ov.id;
            return Task::batch([t, window::gain_focus(id), iced::widget::operation::focus(overlay::CAPTION_ID)]);
        }
        t
    }

    fn hold(&mut self) -> Task<Message> {
        let Some(ov) = &self.ov else { return Task::none() };
        win::hide(ov.hwnd);
        let mon = ov.mon;
        let msg = self.hold_text();
        let (tw, _) = crate::render::measure(&msg, crate::render::Family::UiBold, 13.0, None);
        let w = 16.0 + 10.0 + 8.0 + tw + 6.0 + 13.0 + Overlay::text_btn_w("Resume") + 2.0 + 13.0 + BTN + GLASS_PAD + 12.0;
        self.open_bar(Kind::Hold, mon, w)
    }

    fn hold_text(&self) -> String {
        format!("On hold — copy what you need, then press {} or Resume", self.s.key_name)
    }

    fn open_bar(&mut self, kind: Kind, mon: Monitor, w: f32) -> Task<Message> {
        let size = Size::new(w.ceil(), BTN + 2.0 * GLASS_PAD);
        let (wx, wy, ww, _) = mon.work;
        let pw = (size.width * mon.scale).round() as i32;
        let ph = (size.height * mon.scale).round() as i32;
        let rect = (wx + ww / 2 - pw / 2, wy + (16.0 * mon.scale) as i32, pw, ph);
        let (_, t) = self.open(kind, floating(size), Some(rect));
        t
    }

    // ------------------------------------------------------------ the kept set
    fn collect_text(&self) -> String {
        let n = self.session.len();
        format!("Bulk  ·  {n} shot{} kept  ·  go to any page or scroll, then press {}", if n == 1 { "" } else { "s" }, self.s.key_name)
    }

    fn pause_collection(&mut self) -> Task<Message> {
        if self.session.is_empty() {
            self.bulk = false;
            return self.hide_collect_bar();
        }
        let t = self.hide_collect_bar();
        let (tw, _) = crate::render::measure(&self.collect_text(), crate::render::Family::UiBold, 13.0, None);
        let w = 16.0 + 10.0 + 8.0 + tw + 6.0 + 13.0 + Overlay::text_btn_w("Copy") + 2.0 + Overlay::text_btn_w("Done")
            + 2.0 + 13.0 + BTN + GLASS_PAD + 16.0;
        let mon = win::monitor_at_cursor();
        Task::batch([t, self.open_bar(Kind::Collect, mon, w)])
    }

    fn hide_collect_bar(&mut self) -> Task<Message> {
        match self.find(&Kind::Collect) {
            Some(id) => self.close_win(id),
            None => Task::none(),
        }
    }

    pub fn collage(&self) -> Option<image::RgbaImage> {
        let parts = self.session.iter().map(|s| crate::render::Part {
            image: s.image(),
            caption: &s.caption,
            stamp: &s.stamp,
            dpr: s.mon.scale,
            cap_px: settings::caption_px(&self.s, s.sel.w),
        }).collect();
        let s = &self.s;
        crate::render::compose_collage(parts, &self.overall.text(), s.collage_layout == "grid", true, |w| settings::caption_px(s, w))
    }

    fn finish_collection(&mut self) -> Task<Message> {
        self.session.clear();
        self.bulk = false;
        self.overall = iced::widget::text_editor::Content::new();
        let mut t = vec![self.hide_collect_bar()];
        if let Some(c) = self.composer.take() {
            t.push(self.close_win(c.id));
        }
        Task::batch(t)
    }

    fn copy_collection(&mut self) -> Task<Message> {
        let Some(img) = self.collage() else { return Task::none() };
        let n = self.session.len();
        let mut t = vec![self.finish_collection()];
        t.push(if copy_image(&img) {
            self.toast(&format!("{n} shot{} copied as one image  ·  paste with Ctrl+V", if n == 1 { "" } else { "s" }))
        } else {
            self.notify("Couldn't copy to the clipboard. Try again.")
        });
        Task::batch(t)
    }

    fn discard_collection(&mut self) -> Task<Message> {
        let n = self.session.len();
        if n > 0 && !win::alert(&format!("Discard {n} shot{}?", if n > 1 { "s" } else { "" }), "They haven't been copied or saved.", true) {
            return Task::none();
        }
        self.finish_collection()
    }

    fn open_composer(&mut self) -> Task<Message> {
        let t = self.hide_collect_bar();
        if self.session.is_empty() {
            return t;
        }
        if let Some(c) = &mut self.composer {
            c.rebuild(&self.session);
            let id = c.id;
            if let Some(w) = self.wins.get(&id) {
                win::show(w.hwnd);
                win::force_foreground(w.hwnd);
            }
            return Task::batch([t, window::gain_focus(id), c.schedule_preview()]);
        }
        let (id, open) = self.open(Kind::Composer, window::Settings {
            size: Size::new(1100.0, 720.0),
            min_size: Some(Size::new(760.0, 520.0)),
            visible: true,
            exit_on_close_request: false,
            ..Default::default()
        }, None);
        let mut c = Composer::new(id, &self.session, &self.s);
        let p = c.schedule_preview();
        self.composer = Some(c);
        Task::batch([t, open, p])
    }

    fn open_settings(&mut self) -> Task<Message> {
        if let Some(id) = self.find(&Kind::Settings) {
            if let Some(w) = self.wins.get(&id) {
                win::show(w.hwnd);
                win::force_foreground(w.hwnd);
            }
            return window::gain_focus(id);
        }
        let (_, t) = self.open(Kind::Settings, window::Settings {
            size: Size::new(460.0, 760.0),
            min_size: Some(Size::new(420.0, 400.0)),
            visible: true,
            resizable: true,
            exit_on_close_request: false,
            ..Default::default()
        }, None);
        t
    }

    // ------------------------------------------------------------ overlay results
    fn drain_overlay(&mut self) -> Task<Message> {
        let Some(ov) = &mut self.ov else { return Task::none() };
        let outs = std::mem::take(&mut ov.out);
        let mut tasks = Vec::new();
        let mut close = false;
        for o in outs {
            match o {
                Out::Close => close = true,
                Out::Saved => {}
                Out::Toast(t) if t.is_empty() => {
                    let n = self.session.len();
                    let key = self.s.key_name.clone();
                    tasks.push(self.toast(&format!("Shot {n} kept  ·  browse, then press {key}")));
                }
                Out::Toast(t) => tasks.push(self.toast(&t)),
                Out::Copy(img) => {
                    tasks.push(if copy_image(&img) {
                        self.toast("Copied with caption  ·  paste with Ctrl+V")
                    } else {
                        self.notify("Couldn't copy to the clipboard. Try again.")
                    });
                }
                Out::Hold => tasks.push(self.hold()),
                Out::Keep(next) => {
                    let ov = self.ov.as_mut().unwrap();
                    if let Some(shot) = ov.to_shot() {
                        match ov.edit_index.filter(|i| *i < self.session.len()) {
                            Some(i) => self.session[i] = shot,
                            None => self.session.push(shot),
                        }
                    }
                    tasks.push(self.close_overlay());
                    tasks.push(match next {
                        Next::Pause => {
                            self.bulk = true;
                            self.pause_collection()
                        }
                        Next::Composer => self.open_composer(),
                        Next::CopyAll => self.copy_collection(),
                    });
                }
            }
        }
        if close && self.ov.is_some() {
            tasks.push(self.close_overlay());
        }
        Task::batch(tasks)
    }

    fn quit(&mut self) -> Task<Message> {
        win::stop_hotkey();
        self._tray = None;
        iced::exit()
    }
}

/// Image to the clipboard (CF_DIB via arboard). Returns false when the clipboard is busy.
pub fn copy_image(img: &image::RgbaImage) -> bool {
    let data = arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: img.as_raw().into() };
    for _ in 0..3 {
        if let Ok(mut c) = arboard::Clipboard::new() {
            if c.set_image(data.clone()).is_ok() {
                return true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    false
}

pub fn update(app: &mut App, m: Message) -> Task<Message> {
    if !matches!(m, Message::OvFor(_, Msg::Moved(..))) {
        log(&format!("{m:?}").chars().take(160).collect::<String>());
    }
    match m {
        Message::Hotkey | Message::TrayCapture => {
            if app.picking_key {
                return Task::none();
            }
            app.capture()
        }
        Message::CaptureNow => app.capture_now(),
        Message::HotkeyFailed => {
            let key = app.s.key_name.clone();
            app.notify(&format!("{key} is taken by another app. Pick another hotkey in Settings."))
        }
        Message::TraySettings => app.open_settings(),
        Message::TrayQuit => app.quit(),
        Message::Opened(id, raw) => {
            let h = raw as isize;
            let Some(w) = app.wins.get_mut(&id) else { return Task::none() };
            w.hwnd = h;
            match w.kind.clone() {
                Kind::Overlay => {
                    if let Some(ov) = &mut app.ov {
                        ov.hwnd = h;
                    }
                    let (x, y, ww, hh) = w.rect.unwrap();
                    win::make_overlay(h);
                    win::place_topmost(h, x, y, ww, hh);
                    win::place_topmost(h, x, y, ww, hh); // again, after any DPI change on the move
                    win::show(h);
                    win::force_foreground(h);
                    window::gain_focus(id)
                }
                Kind::Toast(..) | Kind::Hold | Kind::Collect => {
                    let click_through = matches!(w.kind, Kind::Toast(..));
                    if let Kind::Toast(_, ms) = w.kind {
                        after(ms, Message::ToastEnd(id)); // counted from now: it is on screen
                    }
                    win::make_floating(h, click_through);
                    win::round_corners(h);
                    if let Some((x, y, ww, hh)) = w.rect {
                        win::place_topmost(h, x, y, ww, hh);
                        win::place_topmost(h, x, y, ww, hh);
                    }
                    win::show_no_activate(h);
                    Task::none()
                }
                Kind::Composer | Kind::Settings => {
                    win::force_foreground(h);
                    if let (Kind::Composer, Some(c)) = (&w.kind, &mut app.composer) {
                        c.hwnd = h;
                    }
                    window::gain_focus(id)
                }
            }
        }
        Message::CloseReq(id) => {
            let kind = app.wins.get(&id).map(|w| w.kind.clone());
            match kind {
                Some(Kind::Composer) => {
                    // Closed without Copy/Save/Discard: keep the set and the caption for all.
                    app.composer = None;
                    let t = app.close_win(id);
                    Task::batch([t, app.pause_collection()])
                }
                Some(Kind::Settings) => {
                    if app.picking_key {
                        app.picking_key = false;
                        app.register_hotkey();
                    }
                    app.close_win(id)
                }
                Some(Kind::Overlay) => {
                    let t = app.close_overlay();
                    t
                }
                Some(_) => app.close_win(id),
                None => Task::none(),
            }
        }
        Message::Closed(id) => {
            app.wins.remove(&id);
            Task::none()
        }
        Message::OvFor(id, msg) => {
            let Some(ov) = app.ov.as_mut().filter(|o| o.id == id) else { return Task::none() };
            let t = ov.update(msg, &mut app.s, &mut app.lex);
            Task::batch([t, app.drain_overlay()])
        }
        Message::Key(id, key, mods) => {
            if let Some(ov) = app.ov.as_mut().filter(|o| o.id == id) {
                let t = ov.key(&key, mods, &mut app.s, &mut app.lex);
                return Task::batch([t, app.drain_overlay()]);
            }
            if app.composer.as_ref().map(|c| c.id) == Some(id) {
                if let Some(m) = composer::key(&key, mods) {
                    return update(app, Message::Comp(m));
                }
            }
            if app.picking_key && matches!(key, Key::Named(iced::keyboard::key::Named::Escape)) {
                return update(app, Message::Set(SetMsg::CancelKey));
            }
            Task::none()
        }
        Message::HindiAnswer(target, word, cands) => {
            app.lex.pending.remove(&word);
            if !cands.is_empty() {
                app.lex.cache.insert(word.clone(), cands);
            }
            match target {
                Some(id) => {
                    if let Some(ov) = app.ov.as_mut().filter(|o| o.id == id) {
                        ov.hindi_answer(&mut app.lex, &word);
                        ov.relayout(&app.s);
                    }
                }
                None => {
                    if let Some(c) = &mut app.composer {
                        c.hindi_answer(&mut app.lex, &mut app.overall, &word);
                    }
                }
            }
            Task::none()
        }
        Message::ToastEnd(id) => app.end_toast(id),
        Message::DragWin(id) => window::drag(id),
        Message::Resume => app.resume(),
        Message::DiscardHold => app.close_overlay(),
        Message::CopyCollection => app.copy_collection(),
        Message::OpenComposer => app.open_composer(),
        Message::DiscardCollection => app.discard_collection(),
        Message::FinishCollection => app.finish_collection(),
        Message::EditShot(i) => app.edit_shot(i),
        Message::Comp(m) => composer::update(app, m),
        Message::Set(m) => settings_update(app, m),
        Message::RawKey(key, physical, mods) => {
            if !app.picking_key {
                return Task::none();
            }
            if matches!(key, Key::Named(iced::keyboard::key::Named::Escape)) && mods.is_empty() {
                return update(app, Message::Set(SetMsg::CancelKey));
            }
            match vk_of(physical) {
                Some(vk) => {
                    let mut m = 0;
                    if mods.control() { m |= win::MOD_CONTROL_; }
                    if mods.shift() { m |= win::MOD_SHIFT_; }
                    if mods.alt() { m |= win::MOD_ALT_; }
                    if mods.logo() { m |= win::MOD_WIN_; }
                    update(app, Message::KeyPicked(vk, m))
                }
                None => Task::none(), // a modifier alone, or a key that can't be a hotkey
            }
        }
        Message::KeyPicked(vk, mods) => {
            if !app.picking_key {
                return Task::none();
            }
            app.picking_key = false;
            app.s.vk = vk;
            app.s.mods = mods;
            app.s.key_name = win::key_name(vk, mods);
            settings::save(&app.s);
            app.register_hotkey();
            check_prtsc(app)
        }
    }
}

fn check_prtsc(app: &mut App) -> Task<Message> {
    if app.s.vk == 0x2C && app.s.mods == 0 && win::prtsc_owned_by_snipping() {
        return app.notify("Windows still sends Print Screen to Snipping Tool. Open Settings and click Free.");
    }
    Task::none()
}

fn settings_update(app: &mut App, m: SetMsg) -> Task<Message> {
    let s = &mut app.s;
    match m {
        SetMsg::ChangeKey => {
            app.picking_key = true;
            win::stop_hotkey(); // the current hotkey must not fire while choosing
            return Task::none();
        }
        SetMsg::CancelKey => {
            app.picking_key = false;
            app.register_hotkey();
            return Task::none();
        }
        SetMsg::ChangeDir => {
            let parent = app.find(&Kind::Settings).and_then(|id| app.wins.get(&id)).map(|w| w.hwnd).unwrap_or(0);
            let mut d = rfd::FileDialog::new().set_title("Default folder for screenshots").set_directory(&app.s.save_dir);
            if parent != 0 {
                d = d.set_parent(&win::Parent(parent));
            }
            if let Some(p) = d.pick_folder() {
                app.s.save_dir = p.display().to_string();
                settings::save(&app.s);
            }
            return Task::none();
        }
        SetMsg::Stamp(on) => s.stamp = on,
        SetMsg::Autostart(on) => {
            if let Err(e) = win::set_autostart(on) {
                win::alert("Couldn't change the start-up setting", &e, false);
            }
            return Task::none();
        }
        SetMsg::FreeKey => {
            match win::free_prtsc() {
                Ok(()) => {
                    app.register_hotkey();
                    win::alert("Print Screen is free", "If it still opens Snipping Tool, sign out and sign in again.", false);
                }
                Err(e) => {
                    win::alert("Couldn't change the setting", &e, false);
                }
            }
            return Task::none();
        }
        SetMsg::CapPx(v) => s.caption_px = v.clamp(12, 64),
        SetMsg::Autofit(on) => s.caption_autofit = on,
        SetMsg::Size(k, v) => {
            s.sizes.insert(k.to_string(), v.clamp(MIN_W, MAX_W));
        }
    }
    settings::save(&app.s);
    Task::none()
}

// ---------------------------------------------------------------- views
pub fn view(app: &App, id: window::Id) -> Element<'_, Message> {
    let Some(w) = app.wins.get(&id) else { return Space::new().into() };
    match &w.kind {
        Kind::Overlay => match &app.ov {
            Some(ov) if ov.id == id => ov.view(&app.s, &app.lex),
            _ => Space::new().into(),
        },
        Kind::Toast(t, _) => toast_view(app.t, t),
        Kind::Hold => bar_view(app.t, id, ui::hex("#FF3B30"), app.hold_text(), vec![
            overlay::text_button(app.t, "Resume", "play", true, Message::Resume),
            ui::sep(app.t, false),
            close_btn(app.t, Message::DiscardHold),
        ]),
        Kind::Collect => {
            let lead_done = app.session.len() >= 2;
            bar_view(app.t, id, app.t.accent, app.collect_text(), vec![
                overlay::text_button(app.t, "Copy", "copy", !lead_done, Message::CopyCollection),
                overlay::text_button(app.t, "Done", "grid", lead_done, Message::OpenComposer),
                ui::sep(app.t, false),
                close_btn(app.t, Message::DiscardCollection),
            ])
        }
        Kind::Composer => match &app.composer {
            Some(c) => c.view(app),
            None => Space::new().into(),
        },
        Kind::Settings => settings_view(app),
    }
}

fn close_btn<'a>(t: Th, m: Message) -> Element<'a, Message> {
    button(container(ui::icon("close", t.label, 18.0)).center(BTN)).width(BTN).height(BTN).padding(0)
        .style(ui::tool_btn(t, false, BTN / 2.0)).on_press(m).into()
}

fn toast_view<'a>(t: Th, msg: &str) -> Element<'a, Message> {
    container(text(msg.to_string()).size(14).font(overlay::ui_font_medium()).color(t.label).align_x(alignment::Horizontal::Center))
        .center(Length::Fill)
        .padding([0, 22])
        .style(move |_| container::Style { background: Some(solid(t.glass).into()), ..Default::default() })
        .into()
}

fn solid(c: iced::Color) -> iced::Color {
    iced::Color { a: 1.0, ..c }
}

/// Floating bar: coloured dot, message, actions. Drag it by its background.
fn bar_view<'a>(t: Th, id: window::Id, dot: iced::Color, msg: String, actions: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut r = row![
        text("●").size(13).color(dot),
        Space::new().width(8),
        container(text(msg).size(13).font(overlay::ui_font(false)).color(t.label)).padding(iced::Padding { right: 6.0, ..Default::default() }),
        ui::sep(t, false),
    ].align_y(alignment::Vertical::Center).spacing(2);
    for a in actions {
        r = r.push(a);
    }
    let body = container(r).padding(iced::Padding { top: GLASS_PAD, right: GLASS_PAD, bottom: GLASS_PAD, left: 16.0 })
        .center_y(Length::Fill)
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(solid(t.glass).into()), ..Default::default() });
    mouse_area(body).on_press(Message::DragWin(id)).into()
}

fn settings_view(app: &App) -> Element<'_, Message> {
    let t = app.t;
    let s = &app.s;
    let label = |x: String| text(x).size(13).font(overlay::ui_font(false)).color(t.label);
    let small = |x: String| text(x).size(12).font(overlay::ui_font(false)).color(t.label2);
    let push_btn = |l: &str, m: SetMsg| -> Element<'_, Message> {
        button(text(l.to_string()).size(13).font(overlay::ui_font(false))).padding([5, 14])
            .style(ui::secondary_btn(t, 7.0)).on_press(Message::Set(m)).into()
    };
    let row_of = |left: Element<'static, Message>, right: Element<'static, Message>| -> Element<'static, Message> {
        row![container(left).width(Length::Fill), right].align_y(alignment::Vertical::Center).padding([7, 0]).into()
    };
    let switch = |on: bool, f: fn(bool) -> SetMsg| -> Element<'static, Message> {
        toggler(on).on_toggle(move |v| Message::Set(f(v))).size(22).into()
    };
    let stepper = |v: i32, lo: i32, hi: i32, suffix: &'static str, f: Box<dyn Fn(i32) -> SetMsg>| -> Element<'static, Message> {
        let minus = button(text("−").size(14)).padding([2, 10]).style(ui::secondary_btn(t, 6.0));
        let plus = button(text("+").size(14)).padding([2, 10]).style(ui::secondary_btn(t, 6.0));
        let minus = if v > lo { minus.on_press(Message::Set(f(v - 1))) } else { minus };
        let plus = if v < hi { plus.on_press(Message::Set(f(v + 1))) } else { plus };
        row![minus, container(text(format!("{v}{suffix}")).size(13).color(t.label)).center_x(56), plus]
            .align_y(alignment::Vertical::Center).spacing(4).into()
    };
    let section = |title: &str, rows: Vec<Element<'static, Message>>| -> Element<'static, Message> {
        let mut c = column![].spacing(0);
        for (i, r) in rows.into_iter().enumerate() {
            if i > 0 {
                c = c.push(container(Space::new()).height(1).width(Length::Fill)
                    .style(move |_| container::Style { background: Some(t.sep.into()), ..Default::default() }));
            }
            c = c.push(r);
        }
        column![
            container(text(title.to_string()).size(12).font(overlay::ui_font(true)).color(t.label2)).padding(iced::Padding { left: 11.0, top: 18.0, bottom: 6.0, ..Default::default() }),
            container(c).padding([4, 14]).style(move |_| container::Style { background: Some(t.card.into()), border: iced::border::rounded(10), ..Default::default() }),
        ].into()
    };
    let key_left: Element<'static, Message> = column![label("Hotkey".into()), small(if app.picking_key { "Press the new key…  (Esc cancels)".into() } else { s.key_name.clone() })].into();
    let key_right = if app.picking_key { push_btn("Cancel", SetMsg::CancelKey) } else { push_btn("Change…", SetMsg::ChangeKey) };
    let general = section("General", vec![
        row_of(key_left, key_right),
        row_of(column![label("Save folder".into()), small(s.save_dir.clone())].into(), push_btn("Change…", SetMsg::ChangeDir)),
        row_of(label("Proof stamp (date, time, window)".into()).into(), switch(s.stamp, SetMsg::Stamp)),
        row_of(label("Start with Windows".into()).into(), switch(win::autostart_enabled(), SetMsg::Autostart)),
        row_of(label("Print Screen key is used by Snipping Tool".into()).into(), push_btn("Free", SetMsg::FreeKey)),
    ]);
    let caption = section("Caption", vec![
        row_of(label("Text size".into()).into(), stepper(s.caption_px, 12, 64, " px", Box::new(SetMsg::CapPx))),
        row_of(label("Grow with wide screenshots (readable on phones)".into()).into(), switch(s.caption_autofit, SetMsg::Autofit)),
    ]);
    let names = [("pen", "Pen"), ("line", "Line"), ("arrow", "Arrow"), ("rect", "Rectangle"), ("oval", "Ellipse"), ("marker", "Highlighter"), ("text", "Text")];
    let sizes = section("Default tool sizes", TOOL_KINDS.iter().map(|k| {
        let name = names.iter().find(|n| n.0 == *k).map(|n| n.1).unwrap_or(k);
        let key: &'static str = k;
        row_of(label(name.to_string()).into(), stepper(s.size(k), MIN_W, MAX_W, "", Box::new(move |v| SetMsg::Size(key, v))))
    }).collect());
    let foot = container(small("Ctrl + scroll changes the size for one capture.".into())).padding(iced::Padding { left: 14.0, top: 8.0, ..Default::default() });
    let body = column![general, caption, sizes, foot].padding(iced::Padding { left: 20.0, right: 20.0, top: 0.0, bottom: 20.0 });
    container(scrollable(body)).width(Length::Fill).height(Length::Fill).style(ui::window_bg(t)).into()
}

pub fn title(app: &App, id: window::Id) -> String {
    match app.wins.get(&id).map(|w| &w.kind) {
        Some(Kind::Composer) => format!("{APP_NAME} — Collage"),
        Some(Kind::Settings) => format!("{APP_NAME} settings"),
        _ => APP_NAME.to_string(),
    }
}

pub fn theme(app: &App, _id: window::Id) -> Theme {
    if app.t.dark { Theme::Dark } else { Theme::Light }
}

pub fn subscription(_: &App) -> Subscription<Message> {
    let inbox = Subscription::run(|| {
        let rx = RX.lock().unwrap().take();
        iced::futures::stream::unfold(rx, |rx| async move {
            let mut rx = rx?;
            let m = rx.next().await?;
            Some((m, Some(rx)))
        })
    });
    let keys = iced::event::listen_with(|e, status, id| match (e, status) {
        (iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }), iced::event::Status::Ignored) => {
            Some(Message::Key(id, key, modifiers))
        }
        _ => None,
    });
    let picker = iced::event::listen_with(|e, _, _| match e {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, physical_key, modifiers, .. }) => {
            Some(Message::RawKey(key, physical_key, modifiers))
        }
        // Windows sends Print Screen only as a key release
        iced::Event::Keyboard(iced::keyboard::Event::KeyReleased { key: key @ Key::Named(iced::keyboard::key::Named::PrintScreen), physical_key, modifiers, .. }) => {
            Some(Message::RawKey(key, physical_key, modifiers))
        }
        _ => None,
    });
    Subscription::batch([inbox, keys, picker, window::close_requests().map(Message::CloseReq), window::close_events().map(Message::Closed)])
}

pub fn run() -> iced::Result {
    log("run");
    let (tx, rx) = mpsc::unbounded();
    *TX.lock().unwrap() = Some(tx);
    *RX.lock().unwrap() = Some(rx);
    iced::daemon(boot, update, view)
        .title(title)
        .theme(theme)
        .subscription(subscription)
        .font(crate::render::MUKTA_REGULAR)
        .font(crate::render::MUKTA_BOLD)
        .run()
}

/// Windows virtual-key code for a physical key, for the hotkey picker. None = not usable alone.
fn vk_of(p: iced::keyboard::key::Physical) -> Option<u32> {
    let iced::keyboard::key::Physical::Code(code) = p else { return None };
    let name = format!("{code:?}");
    let num = |s: &str| s.parse::<u32>().ok();
    if let Some(l) = name.strip_prefix("Key").filter(|l| l.len() == 1) {
        return Some(l.as_bytes()[0] as u32);
    }
    if let Some(d) = name.strip_prefix("Digit").and_then(num) {
        return Some(0x30 + d);
    }
    if let Some(d) = name.strip_prefix("Numpad").and_then(num) {
        return Some(0x60 + d);
    }
    if let Some(f) = name.strip_prefix('F').and_then(num).filter(|f| (1..=24).contains(f)) {
        return Some(0x6F + f);
    }
    Some(match name.as_str() {
        "PrintScreen" => 0x2C,
        "Pause" => 0x13,
        "ScrollLock" => 0x91,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Space" => 0x20,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "Backspace" => 0x08,
        "Backquote" => 0xC0,
        "Minus" => 0xBD,
        "Equal" => 0xBB,
        "BracketLeft" => 0xDB,
        "BracketRight" => 0xDD,
        "Backslash" => 0xDC,
        "Semicolon" => 0xBA,
        "Quote" => 0xDE,
        "Comma" => 0xBC,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::{Code, Physical};

    #[test]
    fn picker_maps_keys_to_windows_codes() {
        assert_eq!(super::vk_of(Physical::Code(Code::KeyS)), Some(0x53));
        assert_eq!(super::vk_of(Physical::Code(Code::Digit9)), Some(0x39));
        assert_eq!(super::vk_of(Physical::Code(Code::F7)), Some(0x76));
        assert_eq!(super::vk_of(Physical::Code(Code::PrintScreen)), Some(0x2C));
        assert_eq!(super::vk_of(Physical::Code(Code::Backquote)), Some(0xC0));
        assert_eq!(super::vk_of(Physical::Code(Code::ControlLeft)), None);
    }
}
