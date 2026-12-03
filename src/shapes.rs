//! Marks drawn on a shot. Geometry is produced once as simple ops (polylines, polygons, text) so the
//! on-screen canvas and the exported PNG draw exactly the same thing. Coordinates are logical px.
use crate::arrow::{self, P};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Pen,
    Line,
    Arrow,
    Rect,
    Oval,
    Marker,
    Text,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Pen => "pen",
            Kind::Line => "line",
            Kind::Arrow => "arrow",
            Kind::Rect => "rect",
            Kind::Oval => "oval",
            Kind::Marker => "marker",
            Kind::Text => "text",
        }
    }
}

pub type Rgba = [u8; 4];

#[derive(Debug, Clone)]
pub enum Op {
    /// Round-capped, round-joined stroke.
    Stroke { pts: Vec<P>, closed: bool, width: f64, color: Rgba },
    Fill { pts: Vec<P>, color: Rgba },
    /// Text with its top-left at `at`, bold UI font of `px`.
    Text { at: P, text: String, px: f64, color: Rgba },
}

#[derive(Debug, Clone)]
pub struct Shape {
    pub kind: Kind,
    pub color: [u8; 3],
    pub width: i32,
    pub pts: Vec<P>,
    pub text: String,
    arrow_cache: RefCell<Option<(Vec<P>, Vec<P>)>>,
}

pub fn text_px(width: i32) -> f64 {
    (12 + width * 3) as f64
}

fn ellipse_pts(a: P, b: P) -> Vec<P> {
    let (cx, cy) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (rx, ry) = ((a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0);
    let n = ((rx + ry) * 0.6).clamp(24.0, 180.0) as usize;
    (0..n).map(|i| {
        let t = i as f64 / n as f64 * std::f64::consts::TAU;
        (cx + rx * t.cos(), cy + ry * t.sin())
    }).collect()
}

fn rect_pts(a: P, b: P) -> Vec<P> {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

impl Shape {
    pub fn new(kind: Kind, color: [u8; 3], width: i32, pt: P) -> Self {
        Self { kind, color, width, pts: vec![pt], text: String::new(), arrow_cache: RefCell::new(None) }
    }

    pub fn add(&mut self, pt: P) {
        match self.kind {
            Kind::Pen | Kind::Marker => self.pts.push(pt),
            _ if self.pts.len() == 1 => self.pts.push(pt),
            Kind::Arrow => {
                // keep the mouse's path; the tip is always the pointer
                let last = *self.pts.last().unwrap();
                if self.pts.len() > 2 && (pt.0 - last.0).hypot(pt.1 - last.1) < 2.0 {
                    *self.pts.last_mut().unwrap() = pt;
                } else {
                    self.pts.push(pt);
                }
            }
            _ => *self.pts.last_mut().unwrap() = pt,
        }
    }

    /// Fitted line for an arrow, refitted only when its points have changed.
    pub fn arrow_line(&self) -> Vec<P> {
        let mut c = self.arrow_cache.borrow_mut();
        if c.as_ref().map(|(k, _)| k != &self.pts).unwrap_or(true) {
            *c = Some((self.pts.clone(), arrow::arrow_polyline(&self.pts)));
        }
        c.as_ref().unwrap().1.clone()
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        for p in &mut self.pts {
            p.0 += dx;
            p.1 += dy;
        }
        *self.arrow_cache.borrow_mut() = None;
    }

    fn stroke_w(&self) -> f64 {
        if self.kind == Kind::Marker { self.width as f64 * 5.0 } else { self.width as f64 }
    }

    /// Text box size (logical px), from the shared text engine.
    pub fn text_size(&self) -> (f64, f64) {
        let (w, h) = crate::render::measure(&self.text, crate::render::Family::UiBold, text_px(self.width) as f32, None);
        (w as f64, h as f64)
    }

    /// The path along what is drawn (for hit-testing and the selection box).
    fn outline(&self) -> (Vec<P>, bool) {
        let (a, b) = (self.pts[0], *self.pts.last().unwrap());
        match self.kind {
            Kind::Text => {
                let (w, h) = self.text_size();
                (rect_pts(a, (a.0 + w, a.1 + h)), true)
            }
            Kind::Pen | Kind::Marker => (self.pts.clone(), false),
            Kind::Line => (vec![a, b], false),
            Kind::Arrow => (self.arrow_line(), false),
            Kind::Rect => (rect_pts(a, b), true),
            Kind::Oval => (ellipse_pts(a, b), true),
        }
    }

    pub fn hit(&self, p: P, slop: f64) -> bool {
        let (pts, closed) = self.outline();
        if self.kind == Kind::Text {
            let (x0, y0) = pts[0];
            let (x1, y1) = pts[2];
            return p.0 >= x0 - slop && p.0 <= x1 + slop && p.1 >= y0 - slop && p.1 <= y1 + slop;
        }
        let reach = self.stroke_w() / 2.0 + slop;
        if pts.len() == 1 {
            return (p.0 - pts[0].0).hypot(p.1 - pts[0].1) <= reach;
        }
        let mut segs: Vec<(P, P)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
        if closed {
            segs.push((*pts.last().unwrap(), pts[0]));
        }
        segs.iter().any(|&(a, b)| seg_dist(p, a, b) <= reach)
    }

    /// Bounding box (x0, y0, x1, y1) including the stroke.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let (pts, _) = self.outline();
        let w = self.stroke_w() / 2.0 + if self.kind == Kind::Arrow { 12.0 } else { 2.0 };
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pts {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
        (x0 - w, y0 - w, x1 + w, y1 + w)
    }

    pub fn valid(&self) -> bool {
        match self.kind {
            Kind::Text => !self.text.trim().is_empty(),
            Kind::Pen | Kind::Marker => true,
            Kind::Arrow => arrow::path_len(&self.arrow_line()) > 3.0,
            _ => {
                let (a, b) = (self.pts[0], *self.pts.last().unwrap());
                (a.0 - b.0).abs() + (a.1 - b.1).abs() > 3.0
            }
        }
    }

    pub fn ops(&self) -> Vec<Op> {
        let (a, b) = (self.pts[0], *self.pts.last().unwrap());
        let [r, g, bl] = self.color;
        let solid = [r, g, bl, 255];
        let w = self.width as f64;
        match self.kind {
            Kind::Text => vec![Op::Text { at: a, text: self.text.clone(), px: text_px(self.width), color: solid }],
            Kind::Pen | Kind::Marker => {
                let (color, w) = if self.kind == Kind::Marker { ([r, g, bl, 90], w * 5.0) } else { (solid, w) };
                let mut pts = self.pts.clone();
                if pts.len() == 1 {
                    pts.push((a.0 + 0.1, a.1 + 0.1));
                }
                vec![Op::Stroke { pts, closed: false, width: w, color }]
            }
            Kind::Line => vec![Op::Stroke { pts: vec![a, b], closed: false, width: w, color: solid }],
            Kind::Rect => vec![Op::Stroke { pts: rect_pts(a, b), closed: true, width: w, color: solid }],
            Kind::Oval => vec![Op::Stroke { pts: ellipse_pts(a, b), closed: true, width: w, color: solid }],
            Kind::Arrow => {
                let line = self.arrow_line();
                let size = 10.0 + w * 2.0;
                // The head points along the last stretch of the curve, so a flick on release can't twist it.
                let base = *arrow::trim_end(&line, size).last().unwrap();
                let ang = (b.1 - base.1).atan2(b.0 - base.0);
                let shaft = arrow::trim_end(&line, size * 0.6);
                let p1 = (b.0 - size * (ang - 0.45).cos(), b.1 - size * (ang - 0.45).sin());
                let p2 = (b.0 - size * (ang + 0.45).cos(), b.1 - size * (ang + 0.45).sin());
                let mut ops = Vec::new();
                if shaft.len() >= 2 {
                    ops.push(Op::Stroke { pts: shaft, closed: false, width: w, color: solid });
                }
                ops.push(Op::Fill { pts: vec![b, p1, p2], color: solid });
                ops.push(Op::Stroke { pts: vec![b, p1, p2], closed: true, width: 1.0, color: solid });
                ops
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_and_valid() {
        let mut s = Shape::new(Kind::Rect, [255, 0, 0], 3, (10.0, 10.0));
        s.add((110.0, 60.0));
        assert!(s.valid());
        assert!(s.hit((10.0, 30.0), 6.0));
        assert!(!s.hit((60.0, 35.0), 6.0)); // inside, away from the outline
        let mut a = Shape::new(Kind::Arrow, [0, 0, 0], 3, (0.0, 0.0));
        for i in 1..50 {
            a.add((i as f64 * 3.0, 0.0));
        }
        assert_eq!(a.arrow_line().len(), 2);
        assert!(!a.ops().is_empty());
    }
}
