//! Offscreen rendering for the saved/copied image: marks (tiny-skia), text (cosmic-text, the same
//! engine iced uses, so wrapping on screen matches the output), the caption bar and collages.
use crate::shapes::{Op, Shape};
use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use image::RgbaImage;
use std::sync::{Mutex, OnceLock};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub const MUKTA_REGULAR: &[u8] = include_bytes!("../fonts/Mukta-Regular.ttf");
pub const MUKTA_BOLD: &[u8] = include_bytes!("../fonts/Mukta-Bold.ttf");
/// Mukta's line height (hhea ascender 1130 + descender 532, per 1000 units): what Qt used.
pub const CAPTION_LINE: f32 = 1.662;
/// Segoe UI's line height (ascender 2210 + descender 514, per 2048 units).
pub const UI_LINE: f32 = 1.33;

pub const CAP_FG: [u8; 3] = [0x1a, 0x1a, 0x1a];
pub const STAMP_FG: [u8; 3] = [0x5f, 0x5e, 0x5a];
pub const CAP_LINE_RGB: [u8; 3] = [0xd3, 0xd1, 0xc7];
pub const COLLAGE_BG: [u8; 3] = [0xe9, 0xe9, 0xee];

pub fn stamp_px_for(cap_px: f32) -> f32 {
    12f32.max((cap_px * 0.7).round())
}

pub fn pad_for(cap_px: f32) -> f32 {
    10f32.max((cap_px * 0.6).round())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Family {
    /// Captions and stamps: Mukta (Latin + Devanagari).
    Caption,
    /// Text marks: bold UI font.
    UiBold,
}

struct Engine {
    fs: FontSystem,
    cache: SwashCache,
}

fn engine() -> &'static Mutex<Engine> {
    static E: OnceLock<Mutex<Engine>> = OnceLock::new();
    E.get_or_init(|| {
        let mut fs = FontSystem::new();
        fs.db_mut().load_font_data(MUKTA_REGULAR.to_vec());
        fs.db_mut().load_font_data(MUKTA_BOLD.to_vec());
        Mutex::new(Engine { fs, cache: SwashCache::new() })
    })
}

/// True when the bundled Mukta font is usable by the text engine (selftest).
pub fn mukta_loaded() -> bool {
    let e = engine().lock().unwrap();
    e.fs.db().faces().any(|f| f.families.iter().any(|(n, _)| n == "Mukta"))
}

/// The UI font family, chosen once from the system fonts. Never call this while holding the
/// engine lock: it takes that lock on first use (a re-entrant call deadlocked the app).
pub fn ui_family() -> &'static str {
    static F: OnceLock<&'static str> = OnceLock::new();
    F.get_or_init(|| pick_ui_family(&engine().lock().unwrap().fs))
}

fn pick_ui_family(fs: &FontSystem) -> &'static str {
    let has = |n: &str| fs.db().faces().any(|f| f.families.iter().any(|(x, _)| x == n));
    if has("Segoe UI Variable Text") { "Segoe UI Variable Text" } else { "Segoe UI" }
}

fn buffer(e: &mut Engine, text: &str, fam: Family, px: f32, width: Option<f32>, ui: &'static str) -> Buffer {
    let line = if fam == Family::Caption { CAPTION_LINE } else { UI_LINE };
    let mut b = Buffer::new(&mut e.fs, Metrics::new(px, (px * line).ceil()));
    b.set_wrap(&mut e.fs, Wrap::WordOrGlyph);
    b.set_size(&mut e.fs, width, None);
    let attrs = match fam {
        Family::Caption => Attrs::new().family(cosmic_text::Family::Name("Mukta")),
        Family::UiBold => Attrs::new().family(cosmic_text::Family::Name(ui)).weight(Weight::BOLD),
    };
    b.set_text(&mut e.fs, text, &attrs, Shaping::Advanced, None);
    b.shape_until_scroll(&mut e.fs, false);
    b
}

/// Size of `text` (widest line, total height) with optional wrap width.
pub fn measure(text: &str, fam: Family, px: f32, width: Option<f32>) -> (f32, f32) {
    let ui = ui_family(); // before the lock
    let mut e = engine().lock().unwrap();
    let b = buffer(&mut e, text, fam, px, width, ui);
    let (mut w, mut h) = (0f32, 0f32);
    for run in b.layout_runs() {
        w = w.max(run.line_w);
        h = run.line_top + run.line_height;
    }
    if text.is_empty() {
        h = (px * if fam == Family::Caption { CAPTION_LINE } else { UI_LINE }).ceil();
    }
    (w.ceil(), h.ceil())
}

/// Caret position (x, y of the line top, line height) for `char_index` in `line_index`, wrapped at `width`.
pub fn caret_xy(text: &str, fam: Family, px: f32, width: f32, line_index: usize, char_index: usize) -> (f32, f32, f32) {
    let ui = ui_family(); // before the lock
    let mut e = engine().lock().unwrap();
    let b = buffer(&mut e, text, fam, px, Some(width), ui);
    let line_text = text.split('\n').nth(line_index).unwrap_or("");
    let byte = line_text.char_indices().nth(char_index).map(|(i, _)| i).unwrap_or(line_text.len());
    let mut last = (0.0, 0.0, px * CAPTION_LINE);
    for run in b.layout_runs().filter(|r| r.line_i == line_index) {
        last = (run.line_w, run.line_top, run.line_height);
        let start = run.glyphs.first().map(|g| g.start).unwrap_or(0);
        let end = run.glyphs.last().map(|g| g.end).unwrap_or(0);
        if byte >= start && byte <= end {
            let mut x = 0.0;
            for g in run.glyphs {
                if g.start >= byte {
                    break;
                }
                x = g.x + g.w;
            }
            return (x, run.line_top, run.line_height);
        }
    }
    last
}

fn blend(px: &mut [u8], c: [u8; 4]) {
    let a = c[3] as u32;
    if a == 0 {
        return;
    }
    for i in 0..3 {
        px[i] = ((c[i] as u32 * a + px[i] as u32 * (255 - a)) / 255) as u8;
    }
    px[3] = 255;
}

/// Draw text onto an opaque RGBA image, top-left at (x, y).
pub fn draw_text(img: &mut RgbaImage, text: &str, fam: Family, px: f32, color: [u8; 4], x: f32, y: f32, width: Option<f32>) {
    let ui = ui_family(); // before the lock
    let mut e = engine().lock().unwrap();
    let b = buffer(&mut e, text, fam, px, width, ui);
    let (w, h) = (img.width() as i32, img.height() as i32);
    let Engine { fs, cache } = &mut *e;
    let base = Color::rgba(color[0], color[1], color[2], color[3]);
    b.draw(fs, cache, base, |gx, gy, gw, gh, c| {
        let (ox, oy) = (x.round() as i32 + gx, y.round() as i32 + gy);
        for yy in oy.max(0)..(oy + gh as i32).min(h) {
            for xx in ox.max(0)..(ox + gw as i32).min(w) {
                let p = img.get_pixel_mut(xx as u32, yy as u32);
                blend(&mut p.0, [c.r(), c.g(), c.b(), c.a()]);
            }
        }
    });
}

fn path(pts: &[(f64, f64)], closed: bool) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0 as f32, pts[0].1 as f32);
    for p in &pts[1..] {
        pb.line_to(p.0 as f32, p.1 as f32);
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

fn paint(c: [u8; 4]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

/// Draw marks onto `img`. Shapes are in logical px; `scale` maps them to the image (device px),
/// after shifting by (-ox, -oy) logical.
pub fn draw_shapes(img: &mut RgbaImage, shapes: &[Shape], ox: f64, oy: f64, scale: f64) {
    let (w, h) = (img.width(), img.height());
    let Some(mut pm) = Pixmap::new(w, h) else { return };
    // RgbaImage is opaque, so premultiplied == straight here.
    pm.data_mut().copy_from_slice(img.as_raw());
    let tf = Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, (-ox * scale) as f32, (-oy * scale) as f32);
    let mut texts = Vec::new();
    for sh in shapes {
        for op in sh.ops() {
            match op {
                Op::Stroke { pts, closed, width, color } => {
                    if let Some(p) = path(&pts, closed) {
                        let st = Stroke { width: width as f32, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                        pm.stroke_path(&p, &paint(color), &st, tf, None);
                    }
                }
                Op::Fill { pts, color } => {
                    if let Some(p) = path(&pts, true) {
                        pm.fill_path(&p, &paint(color), FillRule::Winding, tf, None);
                    }
                }
                Op::Text { .. } => texts.push(op),
            }
        }
    }
    img.copy_from_slice(pm.data());
    for op in texts {
        if let Op::Text { at, text, px, color } = op {
            draw_text(img, &text, Family::UiBold, (px * scale) as f32, color,
                      ((at.0 - ox) * scale) as f32, ((at.1 - oy) * scale) as f32, None);
        }
    }
}

fn fill(img: &mut RgbaImage, rgb: [u8; 3]) {
    for p in img.pixels_mut() {
        p.0 = [rgb[0], rgb[1], rgb[2], 255];
    }
}

/// Shot with a caption bar of the same width appended below it.
pub fn compose(shot: &RgbaImage, caption: &str, stamp: &str, dpr: f32, cap_px: f32) -> RgbaImage {
    let (caption, stamp) = (caption.trim(), stamp.trim());
    if caption.is_empty() && stamp.is_empty() {
        return shot.clone();
    }
    let w = shot.width();
    let pad = (pad_for(cap_px) * dpr).round();
    let tw = (w as f32 - 2.0 * pad).max(1.0);
    let (f1, f2) = (cap_px * dpr, stamp_px_for(cap_px) * dpr);
    let h1 = if caption.is_empty() { 0.0 } else { measure(caption, Family::Caption, f1, Some(tw)).1 };
    let h2 = if stamp.is_empty() { 0.0 } else { measure(stamp, Family::Caption, f2, Some(tw)).1 };
    let gap = if !caption.is_empty() && !stamp.is_empty() { (4.0 * dpr).round() } else { 0.0 };
    let bar = (pad + h1 + gap + h2 + pad).ceil() as u32;
    let mut out = RgbaImage::new(w, shot.height() + bar);
    fill(&mut out, [255, 255, 255]);
    image::imageops::replace(&mut out, shot, 0, 0);
    let lw = dpr.round().max(1.0) as u32;
    for y in shot.height()..(shot.height() + lw).min(out.height()) {
        for x in 0..w {
            out.get_pixel_mut(x, y).0 = [CAP_LINE_RGB[0], CAP_LINE_RGB[1], CAP_LINE_RGB[2], 255];
        }
    }
    let mut y = shot.height() as f32 + pad;
    if !caption.is_empty() {
        draw_text(&mut out, caption, Family::Caption, f1, [CAP_FG[0], CAP_FG[1], CAP_FG[2], 255], pad, y, Some(tw));
        y += h1 + gap;
    }
    if !stamp.is_empty() {
        draw_text(&mut out, stamp, Family::Caption, f2, [STAMP_FG[0], STAMP_FG[1], STAMP_FG[2], 255], pad, y, Some(tw));
    }
    out
}

/// Number badge on a shot's top-left, so a prompt can say "in #2 ...".
pub fn badge(img: &mut RgbaImage, n: usize, dpr: f32) {
    let Some(mut pm) = Pixmap::new(img.width(), img.height()) else { return };
    pm.data_mut().copy_from_slice(img.as_raw());
    let r = 13.0 * dpr;
    let (cx, cy) = (10.0 * dpr + r, 10.0 * dpr + r);
    if let Some(c) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&c, &paint([0x00, 0x71, 0xE3, 255]), FillRule::Winding, Transform::identity(), None);
        let st = Stroke { width: 2.0 * dpr, ..Default::default() };
        pm.stroke_path(&c, &paint([255, 255, 255, 255]), &st, Transform::identity(), None);
    }
    img.copy_from_slice(pm.data());
    let label = n.to_string();
    let px = 14.0 * dpr;
    let (tw, th) = {
        let ui = ui_family(); // before the lock
        let mut e = engine().lock().unwrap();
        let b = buffer(&mut e, &label, Family::UiBold, px, None, ui);
        let mut w = 0f32;
        for run in b.layout_runs() {
            w = w.max(run.line_w);
        }
        (w, px * UI_LINE)
    };
    draw_text(img, &label, Family::UiBold, px, [255, 255, 255, 255], cx - tw / 2.0, cy - th / 2.0, None);
}

/// One crop + marks, in device pixels. `pix` is the full screenshot (device px), `sel` is logical.
pub fn render_selection(pix: &RgbaImage, sel: (f64, f64, f64, f64), shapes: &[Shape], dpr: f64) -> RgbaImage {
    let (x, y, w, h) = sel;
    let (px, py) = ((x * dpr).round() as i64, (y * dpr).round() as i64);
    let (pw, ph) = (((w * dpr).round() as u32).max(1), ((h * dpr).round() as u32).max(1));
    let mut out = RgbaImage::from_pixel(pw, ph, image::Rgba([0, 0, 0, 255]));
    let sx = px.clamp(0, pix.width() as i64) as u32;
    let sy = py.clamp(0, pix.height() as i64) as u32;
    let cw = pw.min(pix.width() - sx);
    let ch = ph.min(pix.height() - sy);
    let crop = image::imageops::crop_imm(pix, sx, sy, cw, ch).to_image();
    image::imageops::replace(&mut out, &crop, sx as i64 - px, sy as i64 - py);
    draw_shapes(&mut out, shapes, x, y, dpr);
    out
}

pub struct Part<'a> {
    pub image: RgbaImage,
    pub caption: &'a str,
    pub stamp: &'a str,
    pub dpr: f32,
    pub cap_px: f32,
}

/// Each shot keeps its own caption (+ stamp); the caption for all is appended at the end.
/// `grid` = two columns, else one.
pub fn compose_collage(parts: Vec<Part>, overall: &str, grid: bool, numbered: bool,
                       overall_px: impl Fn(f32) -> f32) -> Option<RgbaImage> {
    if parts.is_empty() {
        return None;
    }
    let dpr = parts.iter().map(|p| p.dpr).fold(1.0, f32::max);
    let many = parts.len() > 1;
    let imgs: Vec<RgbaImage> = parts
        .into_iter()
        .enumerate()
        .map(|(i, mut p)| {
            if numbered && many {
                badge(&mut p.image, i + 1, p.dpr);
            }
            compose(&p.image, p.caption, p.stamp, p.dpr, p.cap_px)
        })
        .collect();
    let (gap, margin) = ((16.0 * dpr).round() as u32, (16.0 * dpr).round() as u32);
    let cols = if grid && imgs.len() > 1 { 2 } else { 1 };
    let rows: Vec<&[RgbaImage]> = imgs.chunks(cols).collect();
    let colw: Vec<u32> = (0..cols).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|i| i.width()).max().unwrap_or(0)).collect();
    let w = colw.iter().sum::<u32>() + gap * (cols as u32 - 1) + 2 * margin;
    let h = rows.iter().map(|r| r.iter().map(|i| i.height()).max().unwrap()).sum::<u32>()
        + gap * (rows.len() as u32 - 1) + 2 * margin;
    let mut out = RgbaImage::new(w, h);
    fill(&mut out, COLLAGE_BG);
    let mut y = margin;
    for r in &rows {
        let mut x = margin;
        for (c, im) in r.iter().enumerate() {
            image::imageops::replace(&mut out, im, (x + (colw[c] - im.width()) / 2) as i64, y as i64);
            x += colw[c] + gap;
        }
        y += r.iter().map(|i| i.height()).max().unwrap() + gap;
    }
    Some(compose(&out, overall, "", dpr, overall_px((w as f32 / dpr).round())))
}


/// Saved files are opaque RGB, like the Python app's RGB32 output.
pub fn save_png(img: &RgbaImage, path: &std::path::Path) -> image::ImageResult<()> {
    image::DynamicImage::ImageRgba8(img.clone()).to_rgb8().save_with_format(path, image::ImageFormat::Png)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first UiBold measure once deadlocked (lock taken twice). Fails by hanging on old code.
    #[test]
    fn ui_measure_first_use_does_not_deadlock() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(measure("Running in the tray", Family::UiBold, 14.0, Some(460.0)));
        });
        let (w, h) = rx.recv_timeout(std::time::Duration::from_secs(20)).expect("measure hung");
        assert!(w > 0.0 && h > 0.0);
    }

    #[test]
    fn compose_hindi_caption() {
        let shot = RgbaImage::from_pixel(400, 120, image::Rgba([0x33, 0x66, 0xcc, 255]));
        let img = compose(&shot, "भुगतान सफल रहा · payment done", "stamp", 1.0, 20.0);
        assert_eq!(img.width(), 400);
        assert!(img.height() > 120);
        // some dark caption ink was drawn under the line
        let dark = img.pixels().skip(400 * 125).filter(|p| p.0[0] < 100).count();
        assert!(dark > 50, "caption ink missing ({dark})");
        assert!(mukta_loaded());
        let _ = save_png(&img, &std::env::temp_dir().join("cs_compose_test.png"));
    }
}
