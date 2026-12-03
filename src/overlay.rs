//! The capture overlay: frozen, dimmed screen; drag a box; mark up; caption; copy or save.
//! Port of Overlay (captionshot.py 2027-3240) with the input bugs fixed (see build-spec bugs 7, 8).
use crate::app::Message;
use crate::hindi::Lexicon;
use crate::layout::{self, Plan, R};
use crate::render::{self, Family};
use crate::settings::{self, Settings, MAX_W, MIN_W};
use crate::shapes::{Kind, Op, Shape};
use crate::typer::{self, Hk, Typer};
use crate::ui::{self, Th, BTN, GLASS_PAD, SWATCHES};
use crate::win::Monitor;
use iced::keyboard::{key::Named, Key};
use iced::mouse::{self, Interaction};
use iced::widget::canvas::{self, Cache, Frame, Geometry, LineCap, LineDash, LineJoin, Path, Stroke};
use iced::widget::text_editor::{self, Binding, Content, KeyPress};
use iced::widget::{button, column, container, image, mouse_area, pin, row, stack, text, text_input, tooltip, Space};
use iced::{alignment, Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Task, Theme};
use ::image::RgbaImage;
use std::collections::BTreeMap;
use std::sync::Arc;

pub type P = (f64, f64);
const MIN_SEL: f32 = 8.0;
pub const CAPTION_ID: &str = "caption";
const TEXTMARK_ID: &str = "textmark";

pub const TOOLS: [(&str, Option<Kind>, &str, char); 8] = [
    ("Select and move", None, "move", 'v'),
    ("Pen", Some(Kind::Pen), "pen", 'p'),
    ("Line", Some(Kind::Line), "line", 'l'),
    ("Arrow", Some(Kind::Arrow), "arrow", 'a'),
    ("Rectangle", Some(Kind::Rect), "rect", 'r'),
    ("Ellipse", Some(Kind::Oval), "oval", 'o'),
    ("Highlighter", Some(Kind::Marker), "marker", 'h'),
    ("Text", Some(Kind::Text), "text", 't'),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum St {
    Idle,
    Selecting,
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Handle {
    Tl,
    T,
    Tr,
    Rr,
    Br,
    B,
    Bl,
    L,
}

const HANDLES: [Handle; 8] = [Handle::Tl, Handle::T, Handle::Tr, Handle::Rr, Handle::Br, Handle::B, Handle::Bl, Handle::L];

#[derive(Debug, Clone, PartialEq)]
enum Drag {
    None,
    New,
    Move,
    Pending,
    Handle(Handle),
    Shape { moved: bool, last: P },
}

/// One kept screenshot of a collage. Marks stay vector shapes, so they remain editable.
#[derive(Clone)]
pub struct Shot {
    pub pix: Arc<RgbaImage>,
    pub mon: Monitor,
    pub sel: R,
    pub shapes: Vec<Shape>,
    pub caption: String,
    pub stamp: String,
    pub sizes: BTreeMap<String, i32>,
    pub color: [u8; 3],
}

impl Shot {
    pub fn image(&self) -> RgbaImage {
        let s = self.sel;
        render::render_selection(&self.pix, (s.x as f64, s.y as f64, s.w as f64, s.h as f64), &self.shapes, self.mon.scale as f64)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Press(Point, bool),
    Moved(Point, bool),
    Release(Point),
    Wheel(f32, Point),
    Tool(Option<Kind>),
    Swatch(usize),
    TogglePalette,
    Undo,
    ToggleHindi,
    Hold,
    Close,
    Save,
    SaveAs,
    SaveMenu,
    ChangeDir,
    OpenDir,
    Bulk,
    Arrange,
    CopyAll,
    Primary,
    CopyAction,
    Escape,
    Expand,
    Caption(text_editor::Action),
    Stamp(text_editor::Action),
    CapHindi(Hk),
    PickSuggestion(usize),
    TextMark(String),
    TextMarkDone,
    HidePreview(u64),
    Noop,
}

/// Things only the app can do, collected during an update.
pub enum Out {
    Close,
    Toast(String),
    Copy(RgbaImage),
    Hold,
    /// Keep this shot in the session, close, then do the next step.
    Keep(Next),
    Saved,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    Pause,
    Composer,
    CopyAll,
}

struct TextMark {
    anchor: P,
    value: String,
}

pub struct Overlay {
    pub id: iced::window::Id,
    pub hwnd: isize,
    pub mon: Monitor,
    pub size: Size,
    pub dpr: f64,
    pub pix: Arc<RgbaImage>,
    handle: image::Handle,
    pub sel: Option<R>,
    pub state: St,
    pub tool: Option<Kind>,
    pub shapes: Vec<Shape>,
    cur: Option<Shape>,
    selected: Option<usize>,
    history: Vec<Vec<Shape>>,
    drag: Drag,
    shape_before: Vec<Shape>,
    drag_origin: P,
    sel_origin: Option<R>,
    text_mark: Option<TextMark>,
    pub color: [u8; 3],
    pub sizes: BTreeMap<String, i32>,
    pub on_hold: bool,
    caption_open: bool,
    pub caption: Content,
    pub stamp: Content,
    typer: Typer,
    pub hindi: bool,
    palette: bool,
    save_menu: bool,
    pub edit_index: Option<usize>,
    pub collage: bool,
    mouse: Option<Point>,
    preview: Option<Point>,
    preview_gen: u64,
    wheel_acc: f32,
    plan: Option<Plan>,
    sel_cache: Cache,
    t: Th,
    pub handing_off: bool,
    pub out: Vec<Out>,
    // what the action bar shows (decided at creation, like the Python app)
    bulk_now: bool,
    session_len: usize,
}

fn rect_from(a: P, b: P) -> R {
    let (x0, x1) = (a.0.min(b.0) as f32, a.0.max(b.0) as f32);
    let (y0, y1) = (a.1.min(b.1) as f32, a.1.max(b.1) as f32);
    R::new(x0, y0, x1 - x0, y1 - y0)
}

fn clip(r: R, to: R) -> R {
    let x0 = r.x.max(to.x);
    let y0 = r.y.max(to.y);
    let x1 = r.right().min(to.right());
    let y1 = r.bottom().min(to.bottom());
    R::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

fn pt(p: Point) -> P {
    (p.x as f64, p.y as f64)
}

fn color_of(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3] as f32 / 255.0)
}

pub fn ui_font(bold: bool) -> Font {
    Font {
        family: iced::font::Family::Name(render::ui_family()),
        weight: if bold { iced::font::Weight::Bold } else { iced::font::Weight::Normal },
        ..Font::DEFAULT
    }
}

pub fn ui_font_medium() -> Font {
    Font { weight: iced::font::Weight::Medium, ..ui_font(false) }
}

pub const MUKTA: Font = Font::with_name("Mukta");

impl Overlay {
    pub fn new(id: iced::window::Id, mon: Monitor, pix: Arc<RgbaImage>, stamp: &str, s: &Settings,
               edit_index: Option<usize>, session_len: usize, bulk: bool) -> Self {
        let dpr = mon.scale as f64;
        let size = Size::new((pix.width() as f64 / dpr) as f32, (pix.height() as f64 / dpr) as f32);
        let handle = image::Handle::from_rgba(pix.width(), pix.height(), pix.as_raw().clone());
        Self {
            id,
            hwnd: 0,
            mon,
            size,
            dpr,
            pix,
            handle,
            sel: None,
            state: St::Idle,
            tool: None,
            shapes: Vec::new(),
            cur: None,
            selected: None,
            history: Vec::new(),
            drag: Drag::None,
            shape_before: Vec::new(),
            drag_origin: (0.0, 0.0),
            sel_origin: None,
            text_mark: None,
            color: s.rgb(),
            sizes: s.sizes.clone(),
            on_hold: false,
            caption_open: true,
            caption: Content::new(),
            stamp: Content::with_text(stamp),
            typer: Typer::default(),
            hindi: s.hindi_mode,
            palette: false,
            save_menu: false,
            edit_index,
            collage: edit_index.is_some() || session_len > 0,
            mouse: None,
            preview: None,
            preview_gen: 0,
            wheel_acc: 0.0,
            plan: None,
            sel_cache: Cache::new(),
            t: ui::theme(),
            handing_off: false,
            out: Vec::new(),
            bulk_now: bulk,
            session_len,
        }
    }

    /// Re-open a kept shot for editing: same area, marks, captions.
    pub fn restore(&mut self, shot: &Shot, s: &Settings) {
        self.sel = Some(shot.sel);
        self.shapes = shot.shapes.clone();
        self.sizes = shot.sizes.clone();
        self.color = shot.color;
        self.caption = Content::with_text(&shot.caption);
        self.stamp = Content::with_text(&shot.stamp);
        self.state = St::Ready;
        self.caption_open = true;
        self.relayout(s);
    }

    fn screen(&self) -> R {
        R::new(0.0, 0.0, self.size.width, self.size.height)
    }

    fn width(&self) -> i32 {
        *self.sizes.get(self.tool.map(|k| k.key()).unwrap_or("pen")).unwrap_or(&3)
    }

    fn dirty(&mut self) {
        self.sel_cache.clear();
    }

    fn collecting(&self) -> bool {
        self.collage && self.edit_index.is_none()
    }

    // ---------------------------------------------------------------- layout
    fn side_size(&self) -> (f32, f32) {
        // 12 buttons, 2 dividers (13 each), 2 px spacing, glass padding
        let n = 14.0;
        (BTN + 2.0 * GLASS_PAD, 12.0 * BTN + 2.0 * 13.0 + (n - 1.0) * 2.0 + 2.0 * GLASS_PAD)
    }

    pub fn text_btn_w(label: &str) -> f32 {
        let (w, _) = render::measure(label, Family::UiBold, 13.0, None);
        14.0 + 16.0 + 6.0 + w + 14.0
    }

    fn action_items(&self) -> Vec<(&'static str, f32)> {
        let mut v: Vec<(&str, f32)> = vec![("close", BTN), ("save", BTN + 16.0)];
        let show_bulk = self.edit_index.is_none() && !self.collage;
        let collecting = self.collecting();
        if show_bulk || collecting {
            v.push(("sep", 13.0));
        }
        if show_bulk {
            v.push(("bulk", Self::text_btn_w("Bulk")));
        }
        if collecting {
            v.push(("arrange", BTN));
        }
        v.push(("sep", 13.0));
        if collecting && self.capture_mode() {
            v.push(("copyall", Self::text_btn_w("Copy")));
        }
        v.push(("primary", Self::text_btn_w(self.primary_label().0)));
        v
    }

    fn capture_mode(&self) -> bool {
        self.collecting() && self.bulk_now && self.session_len + 1 >= 2
    }

    fn primary_label(&self) -> (&'static str, &'static str, &'static str) {
        if self.edit_index.is_some() {
            ("Done", "copy", "Save changes to this shot")
        } else if self.capture_mode() {
            ("Done", "grid", "Keep this shot and open the collage editor")
        } else if self.collecting() {
            ("Copy", "copy", "Copy all shots as one image  (Ctrl+C)")
        } else {
            ("Copy", "copy", "Copy image with caption  (Ctrl+C)")
        }
    }

    fn actions_size(&self) -> (f32, f32) {
        let items = self.action_items();
        let w: f32 = items.iter().map(|i| i.1).sum::<f32>() + (items.len() as f32 - 1.0) * 2.0 + 2.0 * GLASS_PAD;
        (w, BTN + 2.0 * GLASS_PAD)
    }

    pub fn relayout(&mut self, s: &Settings) {
        let Some(sel) = self.sel.filter(|_| self.state == St::Ready) else {
            self.plan = None;
            return;
        };
        let cap_text = self.caption.text();
        let stamp_text = self.stamp.text();
        let caption_h = |inner: f32, px: f32| {
            let pad = render::pad_for(px);
            let t = if cap_text.trim_end_matches('\n').is_empty() { "X" } else { cap_text.trim_end_matches('\n') };
            2.0 * pad + render::measure(t, Family::Caption, px, Some((inner - 2.0 * pad).max(1.0))).1 + 2.0
        };
        let stamp_h = |inner: f32, px: f32| {
            let pad = render::pad_for(px);
            let t = if stamp_text.trim_end_matches('\n').is_empty() { "X" } else { stamp_text.trim_end_matches('\n') };
            pad + render::measure(t, Family::Caption, render::stamp_px_for(px), Some((inner - 2.0 * pad).max(1.0))).1 + 2.0
        };
        let p = layout::plan(&layout::Inputs {
            screen: self.screen(),
            sel,
            side: self.side_size(),
            actions: self.actions_size(),
            caption_open: self.caption_open,
            cap_px: settings::caption_px(s, sel.w),
            caption_h: &caption_h,
            stamp_h: &stamp_h,
        });
        crate::app::log(&format!("plan {p:?} stamp={:?}", self.stamp.text()));
        self.caption_open = p.caption_open;
        if !p.caption_open {
            self.typer.hide();
        }
        self.plan = Some(p);
    }

    // ---------------------------------------------------------------- geometry
    fn handle_points(&self) -> Vec<(Handle, P)> {
        let Some(s) = self.sel else { return vec![] };
        let (l, t, r, b) = (s.x as f64, s.y as f64, s.right() as f64, s.bottom() as f64);
        let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
        HANDLES.iter().map(|&h| (h, match h {
            Handle::Tl => (l, t),
            Handle::T => (cx, t),
            Handle::Tr => (r, t),
            Handle::Rr => (r, cy),
            Handle::Br => (r, b),
            Handle::B => (cx, b),
            Handle::Bl => (l, b),
            Handle::L => (l, cy),
        })).collect()
    }

    fn hit_handle(&self, p: P) -> Option<Handle> {
        self.handle_points().into_iter().find(|(_, q)| (p.0 - q.0).abs() <= 7.5 && (p.1 - q.1).abs() <= 7.5).map(|h| h.0)
    }

    fn resized(&self, h: Handle, dx: f32, dy: f32) -> R {
        let o = self.sel_origin.unwrap_or_default();
        let (mut l, mut t, mut r, mut b) = (o.x, o.y, o.right(), o.bottom());
        if matches!(h, Handle::Tl | Handle::Bl | Handle::L) {
            l = (l + dx).min(r - MIN_SEL);
        }
        if matches!(h, Handle::Tr | Handle::Br | Handle::Rr) {
            r = (r + dx).max(l + MIN_SEL);
        }
        if matches!(h, Handle::Tl | Handle::T | Handle::Tr) {
            t = (t + dy).min(b - MIN_SEL);
        }
        if matches!(h, Handle::Bl | Handle::B | Handle::Br) {
            b = (b + dy).max(t + MIN_SEL);
        }
        clip(R::new(l, t, r - l, b - t), self.screen())
    }

    fn moved(&self, dx: f32, dy: f32) -> R {
        let o = self.sel_origin.unwrap_or_default();
        let sr = self.screen();
        R::new((o.x + dx).clamp(0.0, (sr.w - o.w).max(0.0)), (o.y + dy).clamp(0.0, (sr.h - o.h).max(0.0)), o.w, o.h)
    }

    fn shape_at(&self, p: P) -> Option<usize> {
        self.shapes.iter().rposition(|s| s.hit(p, 6.0))
    }

    fn inside(&self, p: P) -> bool {
        self.sel.map(|s| s.contains(p.0 as f32, p.1 as f32)).unwrap_or(false)
    }

    fn snapshot(&mut self) {
        self.history.push(self.shapes.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }
    }

    // ---------------------------------------------------------------- text marks
    fn start_text(&mut self, p: P) -> Task<Message> {
        self.commit_text();
        self.text_mark = Some(TextMark { anchor: p, value: String::new() });
        iced::widget::operation::focus(TEXTMARK_ID)
    }

    fn commit_text(&mut self) {
        let Some(tm) = self.text_mark.take() else { return };
        let mut sh = Shape::new(Kind::Text, self.color, self.width(), tm.anchor);
        sh.text = tm.value;
        if sh.valid() {
            self.snapshot();
            self.shapes.push(sh);
        }
        self.dirty();
    }

    // ---------------------------------------------------------------- output
    pub fn final_image(&mut self, s: &Settings) -> Option<RgbaImage> {
        self.commit_text();
        let sel = self.sel?;
        let img = render::render_selection(&self.pix, (sel.x as f64, sel.y as f64, sel.w as f64, sel.h as f64), &self.shapes, self.dpr);
        Some(render::compose(&img, &self.caption.text(), &self.stamp.text(), self.dpr as f32, settings::caption_px(s, sel.w)))
    }

    pub fn to_shot(&mut self) -> Option<Shot> {
        self.commit_text();
        Some(Shot {
            pix: self.pix.clone(),
            mon: self.mon,
            sel: self.sel?,
            shapes: self.shapes.clone(),
            caption: self.caption.text().trim_end_matches('\n').to_string(),
            stamp: self.stamp.text().trim_end_matches('\n').to_string(),
            sizes: self.sizes.clone(),
            color: self.color,
        })
    }

    fn keep(&mut self, next: Next) {
        if self.state == St::Ready {
            self.handing_off = true;
            self.out.push(Out::Keep(next));
        }
    }

    fn primary(&mut self, s: &Settings) {
        if self.state != St::Ready {
            return;
        }
        if self.edit_index.is_some() || (self.collage && self.bulk_now) {
            self.keep(Next::Composer);
        } else if self.collage {
            self.keep(Next::CopyAll);
        } else if let Some(img) = self.final_image(s) {
            self.out.push(Out::Copy(img));
            self.out.push(Out::Close);
        }
    }

    fn copy_action(&mut self, s: &Settings) {
        if self.state != St::Ready {
            return;
        }
        if self.collecting() {
            self.keep(Next::CopyAll);
        } else if self.edit_index.is_some() {
            self.keep(Next::Composer);
        } else {
            self.primary(s);
        }
    }

    fn write(&mut self, path: &std::path::Path, s: &Settings) {
        let Some(img) = self.final_image(s) else { return };
        match render::save_png(&img, path) {
            Ok(()) => {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.out.push(Out::Toast(format!("Saved {name}")));
                self.out.push(Out::Saved);
                self.out.push(Out::Close);
            }
            Err(e) => {
                crate::win::alert("Couldn't save the screenshot", &format!("{} can't be written ({e}). Choose another folder.", path.display()), false);
            }
        }
    }

    fn save(&mut self, s: &Settings) {
        if self.state != St::Ready {
            return;
        }
        match crate::names::next_save_path(std::path::Path::new(&s.save_dir), &self.caption.text()) {
            Ok(p) => self.write(&p, s),
            Err(e) => {
                crate::win::alert("Can't use the save folder",
                                  &format!("{}\n{e}\nChoose another with the arrow next to Save.", s.save_dir), false);
            }
        }
    }

    fn save_as(&mut self, s: &Settings) {
        if self.state != St::Ready {
            return;
        }
        let dir = std::path::PathBuf::from(&s.save_dir);
        // Bug fix: with a missing default folder, still suggest a file name (in the home folder).
        let (folder, name) = if dir.is_dir() {
            let p = crate::names::next_save_path(&dir, &self.caption.text()).unwrap_or_else(|_| dir.join("0001.CS.png"));
            (dir, p.file_name().unwrap().to_string_lossy().to_string())
        } else {
            (settings::home(), crate::names::suggest_name(1, &self.caption.text()))
        };
        let pick = rfd::FileDialog::new()
            .set_title("Save screenshot")
            .set_directory(&folder)
            .set_file_name(&name)
            .add_filter("PNG", &["png"])
            .set_parent(&crate::win::Parent(self.hwnd))
            .save_file();
        crate::win::force_foreground(self.hwnd);
        if let Some(mut p) = pick {
            if p.extension().map(|e| !e.eq_ignore_ascii_case("png")).unwrap_or(true) {
                p.set_extension(match p.extension() { Some(e) => format!("{}.png", e.to_string_lossy()), None => "png".into() });
            }
            self.write(&p, s);
        }
    }

    // ---------------------------------------------------------------- update
    pub fn update(&mut self, msg: Msg, s: &mut Settings, lex: &mut Lexicon) -> Task<Message> {
        let mut task = Task::none();
        match msg {
            Msg::Press(p, right) => task = self.press(pt(p), right, s),
            Msg::Moved(p, buttons) => {
                self.mouse_move(pt(p), buttons, s);
                self.mouse = Some(p);
            }
            Msg::Release(p) => task = self.release(pt(p), s),
            Msg::Wheel(lines, p) => {
                if self.tool.is_some() && self.state == St::Ready {
                    self.wheel_acc += lines;
                    let steps = self.wheel_acc.trunc() as i32;
                    if steps != 0 {
                        self.wheel_acc -= steps as f32;
                        let w = (self.width() + steps).clamp(MIN_W, MAX_W);
                        let key = self.tool.map(|k| k.key()).unwrap_or("pen").to_string();
                        self.sizes.insert(key, w);
                    }
                    self.preview = Some(p);
                    self.preview_gen += 1;
                    let g = self.preview_gen;
                    let id = self.id;
                    crate::app::after(1000, Message::OvFor(id, Msg::HidePreview(g)));
                }
            }
            Msg::HidePreview(g) => {
                if g == self.preview_gen {
                    self.preview = None;
                }
            }
            Msg::Tool(k) => {
                self.commit_text();
                self.tool = k;
            }
            Msg::Swatch(i) => {
                if let Some(c) = settings::parse_color(SWATCHES[i]) {
                    self.color = c;
                    s.color = SWATCHES[i].to_string();
                    settings::save(s);
                }
                self.palette = false;
            }
            Msg::TogglePalette => {
                self.palette = !self.palette;
                self.save_menu = false;
            }
            Msg::Undo => {
                if self.text_mark.is_some() {
                    self.text_mark = None;
                } else if let Some(h) = self.history.pop() {
                    self.shapes = h;
                    self.selected = None;
                }
            }
            Msg::ToggleHindi => {
                self.hindi = !self.hindi;
                s.hindi_mode = self.hindi;
                settings::save(s);
                if !self.hindi {
                    self.typer.hide();
                }
                self.out.push(Out::Toast(if self.hindi { "Hindi typing on — type Hinglish, space converts".into() } else { "Hindi typing off".into() }));
                if self.state == St::Ready && self.caption_open {
                    task = iced::widget::operation::focus(CAPTION_ID);
                }
            }
            Msg::Hold => {
                if self.state == St::Ready && !self.on_hold {
                    self.commit_text();
                    self.typer.hide();
                    self.on_hold = true;
                    self.out.push(Out::Hold);
                }
            }
            Msg::Close => self.out.push(Out::Close),
            Msg::Save => {
                self.save_menu = false;
                self.save(s);
            }
            Msg::SaveAs => {
                self.save_menu = false;
                self.save_as(s);
            }
            Msg::SaveMenu => {
                self.save_menu = !self.save_menu;
                self.palette = false;
            }
            Msg::ChangeDir => {
                self.save_menu = false;
                let pick = rfd::FileDialog::new().set_title("Default folder for screenshots")
                    .set_directory(&s.save_dir).set_parent(&crate::win::Parent(self.hwnd)).pick_folder();
                crate::win::force_foreground(self.hwnd);
                if let Some(d) = pick {
                    s.save_dir = d.display().to_string();
                    settings::save(s);
                    self.out.push(Out::Toast(format!("Screenshots now save to {}", short(&s.save_dir))));
                }
            }
            Msg::OpenDir => {
                self.save_menu = false;
                let d = std::path::PathBuf::from(&s.save_dir);
                let _ = std::fs::create_dir_all(&d);
                crate::win::open_folder(&d);
            }
            Msg::Bulk => {
                if self.state == St::Ready {
                    self.keep(Next::Pause);
                    self.out.push(Out::Toast(String::new())); // app fills in "Shot N kept"
                }
            }
            Msg::Arrange => self.keep(Next::Composer),
            Msg::CopyAll => self.keep(Next::CopyAll),
            Msg::Primary => self.primary(s),
            Msg::CopyAction => self.copy_action(s),
            Msg::Escape => self.escape(),
            Msg::Expand => {
                if self.state == St::Ready {
                    self.caption_open = true;
                    self.relayout(s);
                    task = iced::widget::operation::focus(CAPTION_ID);
                }
            }
            Msg::Caption(a) => {
                let edit = a.is_edit();
                self.typer.after_action(&a);
                self.caption.perform(a);
                if self.hindi {
                    let id = self.id;
                    self.typer.refresh(&self.caption, lex, |lex, w| {
                        lex.fetch(w, move |w, c| crate::app::send(Message::HindiAnswer(Some(id), w, c)))
                    });
                }
                if edit {
                    self.relayout(s);
                }
            }
            Msg::Stamp(a) => {
                let edit = a.is_edit();
                self.stamp.perform(a);
                if edit {
                    self.relayout(s);
                }
            }
            Msg::CapHindi(h) => {
                self.typer.handle(&mut self.caption, lex, h);
                self.relayout(s);
            }
            Msg::PickSuggestion(i) => {
                self.typer.commit(&mut self.caption, lex, Some(i));
                self.relayout(s);
                task = iced::widget::operation::focus(CAPTION_ID);
            }
            Msg::TextMark(v) => {
                if let Some(tm) = &mut self.text_mark {
                    tm.value = v;
                }
            }
            Msg::TextMarkDone => self.commit_text(),
            Msg::Noop => {}
        }
        self.dirty();
        task
    }

    pub fn hindi_answer(&mut self, lex: &mut Lexicon, word: &str) {
        self.typer.on_answer(&mut self.caption, lex, word, self.hindi);
    }

    fn escape(&mut self) {
        if self.text_mark.is_some() {
            self.text_mark = None;
        } else if self.typer.popup.is_some() {
            self.typer.hide();
        } else if self.palette || self.save_menu {
            self.palette = false;
            self.save_menu = false;
        } else if self.selected.is_some() {
            self.selected = None; // first Esc only drops the picked mark
        } else {
            self.out.push(Out::Close);
        }
    }

    /// Keys that reached the overlay itself (no text box took them).
    pub fn key(&mut self, key: &Key, mods: iced::keyboard::Modifiers, s: &mut Settings, lex: &mut Lexicon) -> Task<Message> {
        let ctrl = mods.control();
        let ch = match key {
            Key::Character(c) => c.chars().next().map(|c| c.to_ascii_lowercase()),
            _ => None,
        };
        let m = match (key, ch) {
            (Key::Named(Named::Escape), _) => Some(Msg::Escape),
            (_, Some('c')) if ctrl => Some(Msg::CopyAction),
            (Key::Named(Named::Enter), _) if ctrl => Some(Msg::Primary),
            (_, Some('s')) if ctrl && mods.shift() => Some(Msg::SaveAs),
            (_, Some('s')) if ctrl => Some(Msg::Save),
            (_, Some('z')) if ctrl => Some(Msg::Undo),
            (_, Some('g')) if ctrl => Some(Msg::ToggleHindi),
            (_, Some('p')) if ctrl => Some(Msg::Hold),
            (_, Some('n')) if ctrl && self.edit_index.is_none() && !self.collage => Some(Msg::Bulk),
            _ if self.state == St::Ready && !ctrl && !mods.alt() && !mods.logo() => {
                if let Some(d) = ch.and_then(|c| c.to_digit(10)).filter(|d| (1..=6).contains(d)) {
                    Some(Msg::Swatch(d as usize - 1))
                } else if matches!(key, Key::Named(Named::Delete | Named::Backspace)) && self.selected.is_some() {
                    if let Some(i) = self.selected.take() {
                        self.snapshot();
                        self.shapes.remove(i);
                        self.dirty();
                    }
                    None
                } else {
                    TOOLS.iter().find(|t| Some(t.3) == ch).map(|t| Msg::Tool(t.1))
                }
            }
            _ => None,
        };
        match m {
            Some(m) => self.update(m, s, lex),
            None => Task::none(),
        }
    }

    fn collapse_caption(&mut self, s: &Settings) {
        if self.state == St::Ready && self.caption_open {
            self.caption_open = false;
            self.typer.hide();
            self.relayout(s);
        }
    }

    fn press(&mut self, p: P, right: bool, s: &Settings) -> Task<Message> {
        if right {
            if self.cur.is_some() {
                self.cur = None;
            } else if self.state != St::Ready {
                self.out.push(Out::Close);
            }
            return Task::none();
        }
        self.commit_text();
        self.palette = false;
        self.save_menu = false;
        self.drag_origin = p;
        self.sel_origin = self.sel;
        if self.state == St::Ready && self.sel.is_some() {
            // Bug fix: a handle is grabbed on both halves of its knob, inside or outside the box.
            if let Some(h) = self.hit_handle(p) {
                self.drag = Drag::Handle(h);
                return Task::none();
            }
            if self.inside(p) {
                self.collapse_caption(s); // looking at / marking the shot: full view
                if self.tool == Some(Kind::Text) {
                    return self.start_text(p);
                } else if let Some(k) = self.tool {
                    self.selected = None;
                    self.cur = Some(Shape::new(k, self.color, self.width(), p));
                } else if let Some(i) = self.shape_at(p) {
                    self.selected = Some(i); // pick up a mark: drag to move, Delete to remove
                    self.shape_before = self.shapes.clone();
                    self.drag = Drag::Shape { moved: false, last: p };
                } else if self.edit_index.is_none() {
                    self.selected = None;
                    self.drag = Drag::Move;
                } else {
                    self.selected = None;
                }
            } else if self.edit_index.is_none() {
                // Bug fix: a click outside keeps the box; only a real drag starts a new one.
                self.drag = Drag::Pending;
            } else {
                self.selected = None; // editing a kept shot: the area changes only via the handles
            }
            return Task::none();
        }
        self.drag = Drag::New;
        self.state = St::Selecting;
        self.sel = Some(R::new(p.0 as f32, p.1 as f32, 0.0, 0.0));
        self.plan = None;
        Task::none()
    }

    fn mouse_move(&mut self, p: P, buttons: bool, s: &Settings) {
        if self.drag == Drag::Pending && ((p.0 - self.drag_origin.0).abs() + (p.1 - self.drag_origin.1).abs()) > 4.0 {
            self.drag = Drag::New;
            self.state = St::Selecting;
            self.plan = None; // the bars hide while a new box is drawn
            self.typer.hide();
        }
        if let Some(cur) = &mut self.cur {
            cur.add(p);
            return;
        }
        match self.drag.clone() {
            Drag::Shape { last, .. } => {
                if let Some(i) = self.selected {
                    self.shapes[i].translate(p.0 - last.0, p.1 - last.1);
                    self.drag = Drag::Shape { moved: true, last: p };
                }
            }
            Drag::New => self.sel = Some(clip(rect_from(self.drag_origin, p), self.screen())),
            Drag::Move => {
                self.sel = Some(self.moved((p.0 - self.drag_origin.0) as f32, (p.1 - self.drag_origin.1) as f32));
                self.relayout(s);
            }
            Drag::Handle(h) => {
                self.sel = Some(self.resized(h, (p.0 - self.drag_origin.0) as f32, (p.1 - self.drag_origin.1) as f32));
                self.relayout(s);
            }
            _ => {
                let _ = buttons;
                return;
            }
        }
        self.dirty();
    }

    fn release(&mut self, _p: P, s: &Settings) -> Task<Message> {
        let mut task = Task::none();
        if let Some(cur) = self.cur.take() {
            if cur.valid() {
                self.snapshot();
                self.shapes.push(cur);
            }
        } else {
            match self.drag.clone() {
                Drag::Shape { moved, .. } => {
                    if moved {
                        let before = std::mem::take(&mut self.shape_before);
                        self.history.push(before);
                    }
                }
                Drag::New => {
                    let sel = self.sel.unwrap_or_default();
                    if sel.w < MIN_SEL || sel.h < MIN_SEL {
                        match self.sel_origin.filter(|o| o.w >= MIN_SEL && o.h >= MIN_SEL) {
                            Some(o) => {
                                self.sel = Some(o); // restore the old box
                                self.state = St::Ready;
                                self.relayout(s);
                            }
                            None => {
                                self.state = St::Idle;
                                self.sel = None;
                            }
                        }
                    } else if self.bulk_now && self.edit_index.is_none() {
                        self.state = St::Ready; // bulk: keep it straight away, then pause again
                        self.keep(Next::Pause);
                        self.out.push(Out::Toast(String::new()));
                    } else {
                        self.state = St::Ready;
                        self.caption_open = true; // every new shot starts with the note open
                        self.relayout(s);
                        task = iced::widget::operation::focus(CAPTION_ID);
                    }
                }
                _ => {}
            }
        }
        self.drag = Drag::None;
        self.dirty();
        task
    }

    // ---------------------------------------------------------------- cursor
    fn interaction(&self, p: Option<Point>) -> Interaction {
        let Some(p) = p else { return Interaction::Idle };
        let q = pt(p);
        if self.state != St::Ready {
            return Interaction::Crosshair;
        }
        match &self.drag {
            Drag::Shape { .. } => return Interaction::Grabbing,
            Drag::Move => return Interaction::Move,
            _ => {}
        }
        if let Some(h) = self.hit_handle(q) {
            return match h {
                Handle::Tl | Handle::Br => Interaction::ResizingDiagonallyDown,
                Handle::Tr | Handle::Bl => Interaction::ResizingDiagonallyUp,
                Handle::T | Handle::B => Interaction::ResizingVertically,
                Handle::L | Handle::Rr => Interaction::ResizingHorizontally,
            };
        }
        let inside = self.inside(q);
        match self.tool {
            None if inside && self.shape_at(q).is_some() => Interaction::Grab,
            None if inside && self.edit_index.is_some() => Interaction::Idle,
            None if inside => Interaction::Move,
            Some(Kind::Text) if inside => Interaction::Text,
            Some(_) if inside => Interaction::Crosshair,
            _ if self.edit_index.is_some() => Interaction::Idle,
            _ => Interaction::Crosshair,
        }
    }

    // ---------------------------------------------------------------- drawing
    fn pill(&self, f: &mut Frame, r: Rectangle, label: &str, px: f32, bold: bool) {
        let path = Path::rounded_rectangle(r.position(), r.size(), (r.height / 2.0).into());
        f.fill(&path, self.t.glass);
        f.stroke(&path, Stroke::default().with_width(1.0).with_color(self.t.border));
        f.fill_text(canvas::Text {
            content: label.to_string(),
            position: Point::new(r.center_x(), r.center_y()),
            color: self.t.label,
            size: Pixels(px),
            font: ui_font(bold),
            align_x: iced::advanced::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Default::default()
        });
    }

    fn draw_ops(f: &mut Frame, ops: Vec<Op>) {
        for op in ops {
            match op {
                Op::Stroke { pts, closed, width, color } => {
                    let path = Path::new(|b| {
                        b.move_to(Point::new(pts[0].0 as f32, pts[0].1 as f32));
                        for q in &pts[1..] {
                            b.line_to(Point::new(q.0 as f32, q.1 as f32));
                        }
                        if closed {
                            b.close();
                        }
                    });
                    f.stroke(&path, Stroke::default().with_width(width as f32).with_color(color_of(color))
                        .with_line_cap(LineCap::Round).with_line_join(LineJoin::Round));
                }
                Op::Fill { pts, color } => {
                    let path = Path::new(|b| {
                        b.move_to(Point::new(pts[0].0 as f32, pts[0].1 as f32));
                        for q in &pts[1..] {
                            b.line_to(Point::new(q.0 as f32, q.1 as f32));
                        }
                        b.close();
                    });
                    f.fill(&path, color_of(color));
                }
                Op::Text { at, text, px, color } => f.fill_text(canvas::Text {
                    content: text,
                    position: Point::new(at.0 as f32, at.1 as f32),
                    color: color_of(color),
                    size: Pixels(px as f32),
                    font: ui_font(true),
                    line_height: iced::widget::text::LineHeight::Relative(render::UI_LINE),
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Default::default()
                }),
            }
        }
    }

    /// The frozen screen is an image layer under this canvas (iced draws a canvas's images above
    /// its shapes, so an image here would cover the dim and every mark). Here: dim around the box,
    /// then marks, border, handles.
    fn draw_selection(&self, f: &mut Frame) {
        let dim = ui::rgba(0, 0, 0, 120);
        let Some(s) = self.sel else {
            f.fill_rectangle(Point::ORIGIN, self.size, dim);
            return;
        };
        let (w, h) = (self.size.width, self.size.height);
        f.fill_rectangle(Point::ORIGIN, Size::new(w, s.y.max(0.0)), dim);
        f.fill_rectangle(Point::new(0.0, s.bottom()), Size::new(w, (h - s.bottom()).max(0.0)), dim);
        f.fill_rectangle(Point::new(0.0, s.y), Size::new(s.x.max(0.0), s.h), dim);
        f.fill_rectangle(Point::new(s.right(), s.y), Size::new((w - s.right()).max(0.0), s.h), dim);
        let sr = Rectangle::new(Point::new(s.x, s.y), Size::new(s.w, s.h));
        f.with_clip(sr, |f| {
            for sh in &self.shapes {
                Self::draw_ops(f, sh.ops());
            }
        });
        if let Some(i) = self.selected.filter(|i| *i < self.shapes.len()) {
            let (x0, y0, x1, y1) = self.shapes[i].bounds();
            let b = Path::rounded_rectangle(Point::new(x0 as f32 - 3.0, y0 as f32 - 3.0),
                                            Size::new((x1 - x0) as f32 + 6.0, (y1 - y0) as f32 + 6.0), 4.0.into());
            f.stroke(&b, Stroke::default().with_width(3.0).with_color(ui::rgba(255, 255, 255, 230)));
            f.stroke(&b, Stroke { line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 }, ..Stroke::default().with_width(1.5).with_color(self.t.accent) });
        }
        // dotted border: white base with black dots, readable on any background
        let border = Path::rectangle(Point::new(s.x + 0.5, s.y + 0.5), Size::new(s.w - 1.0, s.h - 1.0));
        f.stroke(&border, Stroke::default().with_width(1.0).with_color(Color::WHITE));
        f.stroke(&border, Stroke { line_dash: LineDash { segments: &[3.0, 3.0], offset: 0 }, ..Stroke::default().with_width(1.0).with_color(Color::BLACK) });
        // size badge in device pixels
        let label = format!("{} × {}", (s.w as f64 * self.dpr).round(), (s.h as f64 * self.dpr).round());
        let bw = render::measure(&label, Family::UiBold, 12.0, None).0 + 18.0;
        let by = if s.y >= 30.0 { s.y - 28.0 } else { s.y + 6.0 };
        self.pill(f, Rectangle::new(Point::new(s.x, by), Size::new(bw, 22.0)), &label, 12.0, false);
        if self.state == St::Ready {
            for (_, q) in self.handle_points() {
                let c = Point::new(q.0 as f32, q.1 as f32);
                f.fill(&Path::circle(Point::new(c.x, c.y + 0.8), 5.6), ui::rgba(0, 0, 0, 55));
                let knob = Path::circle(c, 4.8);
                f.fill(&knob, Color::WHITE);
                f.stroke(&knob, Stroke::default().with_width(0.8).with_color(ui::rgba(0, 0, 0, 40)));
            }
        }
    }

    fn draw_live(&self, f: &mut Frame, cursor: Option<Point>, s: &Settings) {
        if let (Some(cur), Some(sel)) = (&self.cur, self.sel) {
            f.with_clip(Rectangle::new(Point::new(sel.x, sel.y), Size::new(sel.w, sel.h)), |f| Self::draw_ops(f, cur.ops()));
        }
        if self.sel.is_none() {
            if let Some(m) = cursor.filter(|_| self.state == St::Idle) {
                // full-screen two-tone guide lines: the pointer is easy to find on any background
                for (off, col) in [(0.0, ui::rgba(0, 0, 0, 150)), (1.0, ui::rgba(255, 255, 255, 190))] {
                    let y = m.y.floor() + off + 0.5;
                    let x = m.x.floor() + off + 0.5;
                    f.stroke(&Path::line(Point::new(0.0, y), Point::new(self.size.width, y)), Stroke::default().with_width(1.0).with_color(col));
                    f.stroke(&Path::line(Point::new(x, 0.0), Point::new(x, self.size.height)), Stroke::default().with_width(1.0).with_color(col));
                }
            }
            let hint = if self.bulk_now && self.edit_index.is_none() {
                format!("Bulk  ·  drag to keep shot {}   ·   Esc to stop", self.session_len + 1)
            } else {
                "Drag to select   ·   Esc to cancel".to_string()
            };
            let w = render::measure(&hint, Family::UiBold, 14.0, None).0 + 40.0;
            self.pill(f, Rectangle::new(Point::new(self.size.width / 2.0 - w / 2.0, 32.0), Size::new(w, 38.0)), &hint, 14.0, false);
            return;
        }
        // tool badge next to the pointer: shows the colour a drag will draw with
        if let (Some(m), Some(k)) = (cursor, self.tool) {
            if self.state == St::Ready && self.inside(pt(m)) && k != Kind::Text && self.drag == Drag::None && self.hit_handle(pt(m)).is_none() {
                let c = Point::new(m.x + 13.0, m.y + 13.0);
                f.fill(&Path::circle(c, 5.5), Color::WHITE);
                let [r, g, b] = self.color;
                f.fill(&Path::circle(c, 4.0), Color::from_rgb8(r, g, b));
                f.stroke(&Path::circle(c, 5.5), Stroke::default().with_width(1.0).with_color(ui::rgba(0, 0, 0, 120)));
            }
        }
        if let (Some(pos), Some(k)) = (self.preview, self.tool) {
            let [r, g, b] = self.color;
            let w = self.width();
            let (label, top);
            if k == Kind::Text {
                let px = crate::shapes::text_px(w) as f32;
                let (tw, th) = render::measure("Aa", Family::UiBold, px, None);
                let rr = Rectangle::new(Point::new(pos.x + 14.0, pos.y - th / 2.0), Size::new(tw + 12.0, th));
                f.fill(&Path::rounded_rectangle(rr.position(), rr.size(), 6.0.into()), ui::rgba(0, 0, 0, 90));
                f.fill_text(canvas::Text { content: "Aa".into(), position: Point::new(rr.center_x(), rr.center_y()),
                    color: Color::from_rgb8(r, g, b), size: Pixels(px), font: ui_font(true),
                    align_x: iced::advanced::text::Alignment::Center, align_y: alignment::Vertical::Center, ..Default::default() });
                label = format!("Text {px}px");
                top = rr.y;
            } else {
                let d = (if k == Kind::Marker { w * 5 } else { w }).max(2) as f32;
                let a = if k == Kind::Marker { 110.0 / 255.0 } else { 1.0 };
                let dotp = Path::circle(pos, d / 2.0 + 1.0);
                f.fill(&dotp, Color::from_rgba8(r, g, b, a));
                f.stroke(&dotp, Stroke::default().with_width(1.5).with_color(Color::WHITE));
                f.stroke(&Path::circle(pos, d / 2.0 + 2.5), Stroke::default().with_width(1.0).with_color(ui::rgba(0, 0, 0, 160)));
                label = format!("Size {w}");
                top = pos.y - d / 2.0;
            }
            let lw = render::measure(&label, Family::UiBold, 12.0, None).0 + 18.0;
            self.pill(f, Rectangle::new(Point::new(pos.x - lw / 2.0, top - 34.0), Size::new(lw, 24.0)), &label, 12.0, true);
        }
        let _ = s;
    }

    // ---------------------------------------------------------------- view
    pub fn view<'a>(&'a self, s: &'a Settings, _lex: &'a Lexicon) -> Element<'a, Message> {
        let id = self.id;
        let wrap = move |m: Msg| Message::OvFor(id, m);
        let mut layers: Vec<Element<'a, Message>> = vec![
            image(self.handle.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Fill)
                .filter_method(image::FilterMethod::Nearest).into(),
            canvas::Canvas::new(OvCanvas { ov: self, s }).width(Length::Fill).height(Length::Fill).into(),
        ];
        let Some(p) = self.plan.as_ref().filter(|_| self.state == St::Ready && self.drag != Drag::New) else {
            return stack(layers).width(Length::Fill).height(Length::Fill).into();
        };
        let t = self.t;
        let at = |e: Element<'a, Message>, x: f32, y: f32| -> Element<'a, Message> { pin(e).x(x).y(y).into() };
        let block = |e: Element<'a, Message>| -> Element<'a, Message> {
            mouse_area(e).interaction(Interaction::Idle).on_press(wrap(Msg::Noop)).into()
        };
        let tip = |e: Element<'a, Message>, label: String, pos: tooltip::Position| -> Element<'a, Message> {
            tooltip(e, container(text(label).size(12).font(ui_font(false))).padding([4, 8]).style(ui::panel(t, 6.0)), pos).gap(6).into()
        };
        let icon_btn = |name: &str, m: Msg, checked: bool, label: String, pos: tooltip::Position| -> Element<'a, Message> {
            let b = button(container(ui::icon(name, if checked { t.accent } else { t.label }, 20.0)).center(BTN))
                .width(BTN).height(BTN).padding(0).style(ui::tool_btn(t, checked, BTN / 2.0)).on_press(wrap(m));
            tip(b.into(), label, pos)
        };

        // caption card
        if p.caption_open {
            let pad = render::pad_for(p.cap_px);
            let card = container(Space::new()).width(p.card.w).height(p.card.h).style(ui::card(14.0));
            layers.push(at(card.into(), p.card.x, p.card.y));
            let hindi_on = self.hindi;
            let typer = &self.typer;
            let has_sel = self.caption.selection().is_some();
            let has_word = typer::current_word(&self.caption).is_some();
            let cap = iced::widget::text_editor(&self.caption)
                .id(CAPTION_ID)
                .placeholder(if hindi_on { "Hinglish में लिखें — space से हिंदी बनेगा…" } else { "Add a caption…" })
                .font(MUKTA)
                .size(p.cap_px)
                .line_height(iced::widget::text::LineHeight::Relative(render::CAPTION_LINE))
                .padding(pad)
                .width(p.caption.w)
                .height(p.caption.h.max(10.0))
                .style(ui::caption_editor(ui::hex("#1a1a1a")))
                .on_action(move |a| wrap(Msg::Caption(a)))
                .key_binding(move |kp: KeyPress| {
                    if hindi_on {
                        if let Some(b) = typer.binding(&kp, has_word, |h| wrap(Msg::CapHindi(h))) {
                            return Some(b);
                        }
                    }
                    editor_keys(kp, has_sel, false, wrap)
                });
            layers.push(at(cap.into(), p.caption.x, p.caption.y));
            let has_sel_st = self.stamp.selection().is_some();
            let stamp = iced::widget::text_editor(&self.stamp)
                .placeholder("Proof stamp (empty = none)")
                .font(MUKTA)
                .size(render::stamp_px_for(p.cap_px))
                .line_height(iced::widget::text::LineHeight::Relative(render::CAPTION_LINE))
                .padding(iced::Padding { top: 0.0, right: pad, bottom: pad, left: pad })
                .width(p.stamp.w)
                .height(p.stamp.h.max(10.0))
                .style(ui::caption_editor(ui::hex("#5f5e5a")))
                .on_action(move |a| wrap(Msg::Stamp(a)))
                .key_binding(move |kp: KeyPress| editor_keys(kp, has_sel_st, true, wrap));
            layers.push(at(stamp.into(), p.stamp.x, p.stamp.y));
        } else {
            let note = self.caption.text();
            let note = note.trim();
            let dotted = !note.is_empty();
            let face: Element<'a, Message> = stack![
                container(ui::icon("chat", t.label, 22.0)).center(layout::BUBBLE),
                if dotted {
                    pin(container(Space::new()).width(10).height(10).style(move |_| container::Style {
                        background: Some(t.accent.into()),
                        border: iced::Border { color: t.glass, width: 2.0, radius: 6.0.into() },
                        ..Default::default()
                    })).x(layout::BUBBLE - 16.0).y(6.0).into()
                } else {
                    Element::from(Space::new())
                }
            ].into();
            let bubble = button(face).width(layout::BUBBLE).height(layout::BUBBLE).padding(0)
                .style(move |_, st| button::Style {
                    background: Some(t.glass.into()),
                    border: iced::Border { color: if st == button::Status::Hovered { t.accent } else { t.border },
                                           width: if st == button::Status::Hovered { 1.5 } else { 1.0 }, radius: (layout::BUBBLE / 2.0).into() },
                    shadow: iced::Shadow { color: t.shadow, offset: iced::Vector::new(0.0, 3.0), blur_radius: 14.0 },
                    ..Default::default()
                })
                .on_press(wrap(Msg::Expand));
            let label = if note.is_empty() { "Caption  —  click to write a note".to_string() } else {
                let short: String = note.chars().take(80).collect();
                format!("Caption:  {short}{}", if note.chars().count() > 80 { "…" } else { "" })
            };
            layers.push(at(tip(bubble.into(), label, tooltip::Position::Top), p.bubble.x, p.bubble.y));
        }

        // side toolbar
        let mut side = column![].spacing(2).align_x(alignment::Horizontal::Center);
        for (label, kind, icon, key) in TOOLS {
            let extra = if kind.is_some() { "\nCtrl + scroll to change size" } else { "" };
            side = side.push(icon_btn(icon, Msg::Tool(kind), self.tool == kind,
                                      format!("{label}  ({})", key.to_ascii_uppercase()) + extra, tooltip::Position::Left));
        }
        side = side.push(ui::sep(t, true));
        let colour = button(container(ui::dot(self.color, Some(t.label), t.dark, 26.0)).center(BTN))
            .width(BTN).height(BTN).padding(0).style(ui::tool_btn(t, false, BTN / 2.0)).on_press(wrap(Msg::TogglePalette));
        side = side.push(tip(colour.into(), "Colour  (1–6)".into(), tooltip::Position::Left));
        side = side.push(icon_btn("undo", Msg::Undo, false, "Undo  (Ctrl+Z)".into(), tooltip::Position::Left));
        side = side.push(ui::sep(t, true));
        side = side.push(icon_btn("hindi", Msg::ToggleHindi, self.hindi,
            "Hindi typing  (Ctrl+G)\nType Hinglish in the caption — space converts to हिंदी.".into(), tooltip::Position::Left));
        side = side.push(icon_btn("pause", Msg::Hold, false,
            "Hold capture  (Ctrl+P)\nHides this screen so you can copy text from anywhere.\nResume brings everything back.".into(), tooltip::Position::Left));
        let side = container(side).padding(GLASS_PAD).style(ui::glass(t, BTN / 2.0 + GLASS_PAD));
        layers.push(at(block(side.into()), p.side.x, p.side.y));

        // colour palette
        if self.palette {
            let mut r = row![].spacing(2);
            for (i, c) in SWATCHES.iter().enumerate() {
                let rgb = settings::parse_color(c).unwrap();
                let ring = (rgb == self.color).then_some(t.label);
                let b = button(container(ui::dot(rgb, ring, t.dark, 28.0)).center(BTN)).width(BTN).height(BTN).padding(0)
                    .style(ui::tool_btn(t, false, BTN / 2.0)).on_press(wrap(Msg::Swatch(i)));
                r = r.push(tip(b.into(), format!("Colour  ({})", i + 1), tooltip::Position::Top));
            }
            let pw = 6.0 * BTN + 5.0 * 2.0 + 2.0 * GLASS_PAD;
            let ph = BTN + 2.0 * GLASS_PAD;
            let colour_y = p.side.y + GLASS_PAD + 8.0 * (BTN + 2.0) + 13.0 + 2.0;
            let x = if p.side.x - pw - 8.0 >= 0.0 { p.side.x - pw - 8.0 } else { p.side.right() + 8.0 };
            let y = (colour_y + BTN / 2.0 - ph / 2.0).clamp(0.0, self.size.height - ph);
            let pal = container(r).padding(GLASS_PAD).style(ui::glass(t, BTN / 2.0 + GLASS_PAD));
            layers.push(at(block(pal.into()), x, y));
        }

        // action bar
        let mut bar = row![].spacing(2).align_y(alignment::Vertical::Center);
        for (name, _) in self.action_items() {
            let e: Element<'a, Message> = match name {
                "close" => icon_btn("close", Msg::Close, false, "Close  (Esc)".into(), tooltip::Position::Top),
                "save" => {
                    let main = button(container(ui::icon("save", t.label, 20.0)).center(BTN)).width(BTN).height(BTN).padding(0)
                        .style(ui::tool_btn(t, false, BTN / 2.0)).on_press(wrap(Msg::Save));
                    let more = button(container(ui::icon("chevron", t.label, 12.0)).center_y(BTN).center_x(16.0)).width(16.0).height(BTN).padding(0)
                        .style(ui::tool_btn(t, self.save_menu, 8.0)).on_press(wrap(Msg::SaveMenu));
                    let save_tip = format!("Save to {}  (Ctrl+S)", short(&s.save_dir));
                    row![tip(main.into(), save_tip, tooltip::Position::Top), tip(more.into(), "More save options".into(), tooltip::Position::Top)].into()
                }
                "sep" => ui::sep(t, false),
                "bulk" => {
                    let b = text_button(t, "Bulk", "stack", false, wrap(Msg::Bulk));
                    tip(b, "Bulk  (Ctrl+N)  —  several screenshots as one image\nKeeps this shot and pauses: go to any page or scroll,\npress the hotkey, drag. Each selection is kept. Finish with Copy.".into(), tooltip::Position::Top)
                }
                "arrange" => icon_btn("grid", Msg::Arrange, false, "Arrange  —  order, captions, caption for all".into(), tooltip::Position::Top),
                "copyall" => tip(text_button(t, "Copy", "copy", false, wrap(Msg::CopyAll)), "Copy all shots as one image  (Ctrl+C)".into(), tooltip::Position::Top),
                _ => {
                    let (label, icon, tipx) = self.primary_label();
                    tip(text_button(t, label, icon, true, wrap(Msg::Primary)), tipx.into(), tooltip::Position::Top)
                }
            };
            bar = bar.push(e);
        }
        let bar = container(bar).padding(GLASS_PAD).style(ui::glass(t, BTN / 2.0 + GLASS_PAD));
        layers.push(at(block(bar.into()), p.actions.x, p.actions.y));

        if self.save_menu {
            let item = |label: String, m: Option<Msg>| -> Element<'a, Message> {
                let mut b = button(text(label).size(13).font(ui_font(false))).width(Length::Fill).padding([6, 14]).style(ui::menu_item(t));
                if let Some(m) = m {
                    b = b.on_press(wrap(m));
                }
                b.into()
            };
            let menu = container(column![
                item(format!("Default folder:  {}", short(&s.save_dir)), None),
                item("Save to default folder".into(), Some(Msg::Save)),
                item("Save as…".into(), Some(Msg::SaveAs)),
                ui::sep(t, true),
                item("Change default folder…".into(), Some(Msg::ChangeDir)),
                item("Open default folder".into(), Some(Msg::OpenDir)),
            ].width(300)).padding(5).style(ui::panel(t, 12.0));
            let mh = 5.0 * 32.0 + 13.0 + 10.0;
            let below = p.actions.bottom() + 6.0;
            let y = if below + mh <= self.size.height { below } else { (p.actions.y - mh - 6.0).max(0.0) };
            let x = (p.actions.x + 2.0 * BTN).min(self.size.width - 300.0).max(0.0);
            layers.push(at(block(menu.into()), x, y));
        }

        // inline text mark
        if let Some(tm) = &self.text_mark {
            let px = crate::shapes::text_px(self.width()) as f32;
            let [r, g, b] = self.color;
            let c = Color::from_rgb8(r, g, b);
            let (tw, th) = render::measure(if tm.value.is_empty() { "X" } else { &tm.value }, Family::UiBold, px, None);
            let input = text_input("", &tm.value)
                .id(TEXTMARK_ID)
                .font(ui_font(true))
                .size(px)
                .line_height(iced::widget::text::LineHeight::Relative(render::UI_LINE))
                .padding([0, 2])
                .width((tw + 16.0).max(60.0))
                .style(ui::text_mark_input(c))
                .on_input(move |v| wrap(Msg::TextMark(v)))
                .on_submit(wrap(Msg::TextMarkDone));
            let _ = th;
            layers.push(at(input.into(), tm.anchor.0 as f32 - 3.0, tm.anchor.1 as f32 - 1.0));
        }

        // Hindi suggestions under the caret
        if let (Some(pop), true) = (&self.typer.popup, p.caption_open && self.hindi) {
            let pad = render::pad_for(p.cap_px);
            let inner = (p.caption.w - 2.0 * pad).max(1.0);
            let cur = self.caption.cursor().position;
            let line_text = self.caption.line(cur.line).map(|l| l.text.to_string()).unwrap_or_default();
            let ci = line_text.get(..cur.position_column_clamped(&line_text)).map(|x| x.chars().count()).unwrap_or(0);
            let (cx, cy, lh) = render::caret_xy(&self.caption.text(), Family::Caption, p.cap_px, inner, cur.line, ci);
            let mut col = column![text(format!("{}   ·   space = 1   ·   Esc = keep English", pop.word)).size(12).font(ui_font(false)).color(t.label2)].spacing(1);
            for (i, c) in pop.cands.iter().enumerate() {
                let sel = i == pop.sel;
                col = col.push(button(text(format!("{}   {c}", i + 1)).size(17).font(MUKTA)).width(Length::Fill).padding([4, 12])
                    .style(move |_, st| button::Style {
                        background: if sel { Some(t.accent_fill.into()) } else if st == button::Status::Hovered { Some(t.hover.into()) } else { None },
                        text_color: if sel { t.on_accent } else { t.label },
                        border: iced::border::rounded(9),
                        ..Default::default()
                    })
                    .on_press(wrap(Msg::PickSuggestion(i))));
            }
            let ph = 22.0 + pop.cands.len() as f32 * 37.0 + 12.0;
            let pw = 300.0;
            let x = (p.caption.x + pad + cx).min(self.size.width - pw).max(0.0);
            let below = p.caption.y + pad + cy + lh + 4.0;
            let y = if below + ph <= self.size.height { below } else { (p.caption.y + pad + cy - ph - 4.0).max(0.0) };
            let pop = container(col.width(pw - 10.0)).padding(5).style(ui::glass(t, 14.0));
            layers.push(at(block(pop.into()), x, y));
        }

        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

trait ColumnClamp {
    fn position_column_clamped(&self, line: &str) -> usize;
}

impl ColumnClamp for text_editor::Position {
    fn position_column_clamped(&self, line: &str) -> usize {
        let mut c = self.column.min(line.len());
        while c > 0 && !line.is_char_boundary(c) {
            c -= 1;
        }
        c
    }
}

pub fn short(path: &str) -> String {
    let home = settings::home().display().to_string();
    match path.strip_prefix(&home) {
        Some(rest) => format!("~{rest}"),
        None => path.to_string(),
    }
}

/// Icon + text drawn as one centred unit; `primary` is the filled accent button.
pub fn text_button<'a>(t: Th, label: &'a str, icon: &str, primary: bool, m: Message) -> Element<'a, Message> {
    let fg = if primary { t.on_accent } else { t.label };
    let content = row![ui::icon(icon, fg, 16.0), text(label).size(13).font(ui_font(true)).color(fg)]
        .spacing(6).align_y(alignment::Vertical::Center);
    let style: Box<dyn Fn(&Theme, button::Status) -> button::Style> =
        if primary { Box::new(ui::primary_btn(t, BTN / 2.0)) } else { Box::new(ui::tool_btn(t, false, BTN / 2.0)) };
    button(container(content).center_y(BTN)).height(BTN).padding([0, 14]).style(move |th, st| style(th, st)).on_press(m).into()
}

/// Shortcuts typed inside the caption/stamp boxes: Esc closes, Ctrl+C (no selection) copies the image, ...
fn editor_keys(kp: KeyPress, has_sel: bool, is_stamp: bool, wrap: impl Fn(Msg) -> Message) -> Option<Binding<Message>> {
    let ctrl = kp.modifiers.control();
    let ch = kp.key.to_latin(kp.physical_key);
    match (&kp.key, ch) {
        (Key::Named(Named::Escape), _) => Some(Binding::Custom(wrap(Msg::Escape))),
        (Key::Named(Named::Enter), _) if ctrl => Some(Binding::Custom(wrap(Msg::Primary))),
        (Key::Named(Named::Enter), _) if is_stamp => Some(Binding::Custom(wrap(Msg::Noop))), // stamp stays one paragraph
        (_, Some('c')) if ctrl && !has_sel => Some(Binding::Custom(wrap(Msg::CopyAction))),
        (_, Some('s')) if ctrl && kp.modifiers.shift() => Some(Binding::Custom(wrap(Msg::SaveAs))),
        (_, Some('s')) if ctrl => Some(Binding::Custom(wrap(Msg::Save))),
        (_, Some('g')) if ctrl => Some(Binding::Custom(wrap(Msg::ToggleHindi))),
        (_, Some('p')) if ctrl => Some(Binding::Custom(wrap(Msg::Hold))),
        (_, Some('n')) if ctrl => Some(Binding::Custom(wrap(Msg::Bulk))),
        (_, Some('z')) if ctrl => Some(Binding::Custom(wrap(Msg::Noop))),
        _ => Binding::from_key_press(kp),
    }
}

struct OvCanvas<'a> {
    ov: &'a Overlay,
    s: &'a Settings,
}

impl canvas::Program<Message> for OvCanvas<'_> {
    type State = ();

    fn update(&self, _: &mut (), event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        let id = self.ov.id;
        let wrap = |m| canvas::Action::publish(Message::OvFor(id, m));
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(b)) => {
                let p = cursor.position_in(bounds)?;
                match b {
                    mouse::Button::Left => Some(wrap(Msg::Press(p, false)).and_capture()),
                    mouse::Button::Right => Some(wrap(Msg::Press(p, true)).and_capture()),
                    _ => None,
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let p = cursor.land().position_in(bounds)?;
                let busy = self.ov.drag != Drag::None || self.ov.cur.is_some();
                Some(wrap(Msg::Moved(p, busy)))
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let p = cursor.land().position_in(bounds).unwrap_or(Point::ORIGIN);
                Some(wrap(Msg::Release(p)))
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) if crate::win::is_key_down(0x11) => {
                let p = cursor.land().position_in(bounds)?;
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 120.0,
                };
                Some(wrap(Msg::Wheel(lines, p)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let ov = self.ov;
        let sel = ov.sel_cache.draw(renderer, bounds.size(), |f| ov.draw_selection(f));
        let mut live = Frame::new(renderer, bounds.size());
        ov.draw_live(&mut live, cursor.land().position_in(bounds), self.s);
        vec![sel, live.into_geometry()]
    }

    fn mouse_interaction(&self, _: &(), bounds: Rectangle, cursor: mouse::Cursor) -> Interaction {
        if cursor.is_levitating() {
            return Interaction::None;
        }
        self.ov.interaction(cursor.position_in(bounds))
    }
}

