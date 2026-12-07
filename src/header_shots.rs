//! Makes the marked-up shot in the README header (assets/header.png) with the app's own drawing
//! code, so the header shows real CaptionShot output. Skipped in normal test runs:
//!
//!   $env:HEADER_IMG="<folder with desktop.png>"; $env:HEADER_OUT="<folder>"
//!   cargo test --release header_shots -- --ignored
//!
//! desktop.png is a 1920x1137 render of a Windows desktop (header-design/screen/desktop.html).
//! It writes sel.png (the selection with its marks, as the capture screen shows it) and
//! shot.png (the finished image with its caption bar, as it is copied or saved).
use crate::render;
use crate::shapes::{Kind, Shape};
use std::path::PathBuf;

const RED: [u8; 3] = [0xe5, 0x39, 0x35]; // the app's default mark colour

fn shape(kind: Kind, width: i32, pts: &[(f64, f64)]) -> Shape {
    let mut s = Shape::new(kind, RED, width, pts[0]);
    for &p in &pts[1..] {
        s.add(p);
    }
    s
}

/// A drag along a gentle curve from `a` to `b`, bowing by `bow` px.
fn curve(a: (f64, f64), b: (f64, f64), bow: f64) -> Vec<(f64, f64)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let (nx, ny) = (-dy / len, dx / len);
    (0..=24).map(|i| {
        let t = i as f64 / 24.0;
        let k = bow * 4.0 * t * (1.0 - t);
        (a.0 + dx * t + nx * k, a.1 + dy * t + ny * k)
    }).collect()
}

/// The selection on the desktop, in its pixels: x, y, w, h.
pub const SEL: (f64, f64, f64, f64) = (556.0, 462.0, 764.0, 330.0);

#[test]
#[ignore]
fn header_shots() {
    let dir = PathBuf::from(std::env::var("HEADER_IMG").expect("set HEADER_IMG"));
    let out = PathBuf::from(std::env::var("HEADER_OUT").expect("set HEADER_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let desk = image::open(dir.join("desktop.png")).unwrap().to_rgba8();
    let marks = [
        shape(Kind::Rect, 5, &[(564.0, 512.0), (794.0, 582.0)]),
        shape(Kind::Oval, 5, &[(1016.0, 710.0), (1098.0, 768.0)]),
        shape(Kind::Arrow, 5, &curve((1236.0, 540.0), (1104.0, 702.0), -36.0)),
    ];
    let sel = render::render_selection(&desk, SEL, &marks, 1.0);
    render::save_png(&sel, &out.join("sel.png")).unwrap();
    let shot = render::compose(&sel, "बटन को text से 24px नीचे करो, और price card का text कट रहा है", "07 Dec 2026, 10:42 · Kesar Bakehouse — dev", 1.0, 28.0);
    render::save_png(&shot, &out.join("shot.png")).unwrap();
}

/// Writes the logo at each icon size as PNGs (logo-<n>.png), from the same code the app draws its
/// window and tray icon with; packaging/captionshot.ico is built from these.
#[test]
#[ignore]
fn logo_pngs() {
    let out = PathBuf::from(std::env::var("HEADER_OUT").expect("set HEADER_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    for n in [16u32, 20, 24, 32, 40, 48, 64, 128, 256, 512] {
        let px = crate::ui::app_icon_rgba(n);
        image::RgbaImage::from_raw(n, n, px).unwrap().save(out.join(format!("logo-{n}.png"))).unwrap();
    }
}
