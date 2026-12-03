// SPIKE: proves iced 0.14 + Win32 glue can do the hard parts. Replaced by the real app.
#![windows_subsystem = "windows"]
mod win;
mod arrow;
mod hindi;
mod names;
mod settings;
mod shapes;
mod render;
mod layout;
#[cfg(test)]
mod golden_test;

use iced::futures::channel::mpsc;
use iced::futures::StreamExt;
use iced::widget::{column, container, image, stack, text, text_editor};
use iced::{window, Element, Font, Length, Size, Subscription, Task};
use std::sync::Mutex;

static TX: Mutex<Option<mpsc::UnboundedSender<Msg>>> = Mutex::new(None);
static RX: Mutex<Option<mpsc::UnboundedReceiver<Msg>>> = Mutex::new(None);

fn send(m: Msg) {
    if let Some(tx) = TX.lock().unwrap().as_ref() {
        let _ = tx.unbounded_send(m);
    }
}

#[derive(Debug, Clone)]
enum Msg {
    Hotkey,
    Opened(window::Id, u64),
    Edit(text_editor::Action),
    Shot(window::Screenshot),
    Quit,
}

struct App {
    overlay: Option<window::Id>,
    shot: Option<image::Handle>,
    mon: Option<win::Monitor>,
    content: text_editor::Content,
    _tray: Option<tray_icon::TrayIcon>,
}

const MUKTA: Font = Font::with_name("Mukta");

fn boot() -> (App, Task<Msg>) {
    let icon = tray_icon::Icon::from_rgba(vec![0, 122, 255, 255].repeat(32 * 32), 32, 32).unwrap();
    let tray = tray_icon::TrayIconBuilder::new().with_tooltip("spike").with_icon(icon).build().ok();
    tray_icon::TrayIconEvent::set_event_handler(Some(|e| {
        if let tray_icon::TrayIconEvent::Click { button: tray_icon::MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
            send(Msg::Hotkey)
        }
    }));
    win::start_hotkey(0x39, win::MOD_CONTROL_ | win::MOD_SHIFT_, |ok| if ok { send(Msg::Hotkey) });
    let app = App { overlay: None, shot: None, mon: None, content: text_editor::Content::with_text("भुगतान सफल रहा · payment done क्षत्रिय"), _tray: tray };
    let t = if std::env::args().any(|a| a == "--auto") { Task::done(Msg::Hotkey) } else { Task::none() };
    (app, t)
}

fn update(app: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Hotkey => {
            if app.overlay.is_some() {
                return Task::none();
            }
            let mon = win::monitor_at_cursor();
            let img = win::capture(&mon).unwrap();
            app.shot = Some(image::Handle::from_rgba(img.width(), img.height(), img.into_raw()));
            app.mon = Some(mon);
            let (id, open) = window::open(window::Settings {
                size: Size::new(mon.w as f32 / mon.scale, mon.h as f32 / mon.scale),
                visible: false,
                decorations: false,
                resizable: false,
                level: window::Level::AlwaysOnTop,
                platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, ..Default::default() },
                ..Default::default()
            });
            app.overlay = Some(id);
            open.then(move |id| window::raw_id::<Msg>(id).map(move |raw| Msg::Opened(id, raw)))
        }
        Msg::Opened(id, raw) => {
            let mon = app.mon.unwrap();
            let h = raw as isize;
            win::make_overlay(h);
            win::place_topmost(h, mon.x, mon.y, mon.w, mon.h);
            win::place_topmost(h, mon.x, mon.y, mon.w, mon.h); // again, after any DPI change
            win::show(h);
            win::force_foreground(h);
            let r = win::window_rect(h);
            std::fs::write(std::env::temp_dir().join("spike_rect.txt"), format!("{r:?} mon {mon:?}")).ok();
            if std::env::args().any(|a| a == "--auto") {
                return Task::future(async { std::thread::sleep(std::time::Duration::from_millis(1500)); }).then(move |_| window::screenshot(id).map(Msg::Shot));
            }
            Task::none()
        }
        Msg::Shot(s) => {
            let img = image::Handle::from_rgba(1, 1, vec![0; 4]);
            let _ = img;
            let out = ::image::RgbaImage::from_raw(s.size.width, s.size.height, s.rgba.to_vec()).unwrap();
            out.save(std::env::temp_dir().join("spike_shot.png")).ok();
            iced::exit()
        }
        Msg::Edit(a) => {
            app.content.perform(a);
            Task::none()
        }
        Msg::Quit => iced::exit(),
    }
}

trait PipeShot {
    fn pipe_screenshot(self, id: window::Id) -> Task<Msg>;
}
impl PipeShot for iced::time::Duration {
    fn pipe_screenshot(self, id: window::Id) -> Task<Msg> {
        window::screenshot(id).map(Msg::Shot)
    }
}

fn view(app: &App, _id: window::Id) -> Element<'_, Msg> {
    let bg: Element<Msg> = match &app.shot {
        Some(h) => image(h.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Fill).into(),
        None => text("").into(),
    };
    let editor = text_editor(&app.content).font(MUKTA).size(28).on_action(Msg::Edit).width(500).height(120);
    stack![bg, container(column![text("Spike: iced + Mukta").size(20), editor].spacing(8)).padding(80)].into()
}

fn subscription(_: &App) -> Subscription<Msg> {
    Subscription::run(|| {
        let rx = RX.lock().unwrap().take();
        iced::futures::stream::unfold(rx, |rx| async move {
            let mut rx = rx?;
            let m = rx.next().await?;
            Some((m, Some(rx)))
        })
    })
}

fn main() -> iced::Result {
    let (tx, rx) = mpsc::unbounded();
    *TX.lock().unwrap() = Some(tx);
    *RX.lock().unwrap() = Some(rx);
    let _ = Msg::Quit;
    iced::daemon(boot, update, view)
        .subscription(subscription)
        .font(include_bytes!("../fonts/Mukta-Regular.ttf").as_slice())
        .run()
}
