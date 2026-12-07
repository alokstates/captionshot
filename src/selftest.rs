//! Packaging check (build.bat / CI): fonts bundled, icon renders, arrow fitting, Hindi caption
//! composes, layout never loops. Never touches the hotkey, tray or settings. A windowed .exe has no
//! console, so the result goes to %TEMP%\captionshot_selftest.txt. Exit code 0 = OK.
use crate::{app, arrow, layout, render, ui};

pub fn run() -> i32 {
    let mut problems: Vec<String> = Vec::new();
    let r = std::panic::catch_unwind(|| {
        let mut p = Vec::new();
        if !render::mukta_loaded() {
            p.push("Mukta font not bundled".to_string());
        }
        let icon = ui::app_icon_rgba(32);
        if icon.len() != 32 * 32 * 4 || icon.chunks(4).all(|c| c[3] == 0) {
            p.push("app icon does not render".into());
        }
        if arrow::arrow_polyline(&[(0.0, 0.0), (50.0, 1.0), (100.0, 0.0)]).len() != 2
            || arrow::arrow_polyline(&[(0.0, 0.0), (50.0, 60.0), (100.0, 0.0)]).len() < 3
        {
            p.push("curved arrow fitting failed".into());
        }
        let shot = image::RgbaImage::from_pixel(400, 120, image::Rgba([0x33, 0x66, 0xcc, 255]));
        let img = render::compose(&shot, "भुगतान सफल रहा · payment done", "stamp", 1.0, 20.0);
        if img.width() != 400 || img.height() <= 120 {
            p.push("caption compose failed".into());
        }
        // Freeze guard: the planner is a single pass; check it on many small boxes anyway.
        let screen = layout::R::new(0.0, 0.0, 1536.0, 864.0);
        let cap = |w: f32, px: f32| 2.0 * render::pad_for(px) + render::measure("16 Nov 2026 caption", render::Family::Caption, px, Some(w.max(1.0))).1;
        let st = |w: f32, px: f32| render::pad_for(px) + render::measure("16 Nov 2026, 19:32 · Some window", render::Family::Caption, render::stamp_px_for(px), Some(w.max(1.0))).1;
        for (w, h) in [(35.0, 16.0), (60.0, 40.0), (16.0, 120.0), (200.0, 24.0)] {
            for fx in [0.1, 0.5, 0.9] {
                for fy in [0.1, 0.5, 0.95] {
                    let sel = layout::R::new((screen.w * fx).min(screen.w - w), (screen.h * fy).min(screen.h - h), w, h);
                    let plan = layout::plan(&layout::Inputs { screen, sel, side: (46.0, 470.0), actions: (330.0, 46.0),
                        caption_open: true, cap_px: 20.0, caption_h: &cap, stamp_h: &st });
                    if plan.caption_open && plan.card.intersects(&sel) {
                        p.push(format!("caption card covers a {w}x{h} selection"));
                    }
                }
            }
        }
        p
    });
    match r {
        Ok(p) => problems.extend(p),
        Err(_) => problems.push("panic during selftest".into()),
    }
    let out = std::env::temp_dir().join("captionshot_selftest.txt");
    let body = if problems.is_empty() { "OK".to_string() } else { format!("FAIL\n{}", problems.join("\n")) };
    let _ = std::fs::write(out, format!("{} {} selftest: {body}", app::APP_NAME, app::APP_VERSION));
    if problems.is_empty() { 0 } else { 1 }
}
