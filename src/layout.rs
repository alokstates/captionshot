//! Where the toolbar, caption card and action bar go around a selection (port of
//! Overlay._place_widgets, captionshot.py 2386-2510). One pure pass: the caption font for each
//! candidate area is decided before measuring, so it can never loop (the Python freeze).
//! Rectangles are logical px, (x, y, w, h), right/bottom exclusive.

pub const M: f32 = 8.0;
pub const CARD_IN: f32 = 4.0;
pub const BUBBLE: f32 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn intersects(&self, o: &R) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Below,
    Above,
    Right,
    Left,
    Inside,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub side: R,
    pub place: Place,
    pub caption_open: bool,
    /// Caption font px (the side panels cap it at 22).
    pub cap_px: f32,
    pub card: R,
    pub caption: R,
    pub stamp: R,
    pub actions: R,
    pub bubble: R,
}

pub struct Inputs<'a> {
    pub screen: R,
    pub sel: R,
    pub side: (f32, f32),
    pub actions: (f32, f32),
    pub caption_open: bool,
    pub cap_px: f32,
    /// Height of the caption editor (padding included) for (inner width, font px).
    pub caption_h: &'a dyn Fn(f32, f32) -> f32,
    /// Height of the stamp editor (padding included) for (inner width, caption font px).
    pub stamp_h: &'a dyn Fn(f32, f32) -> f32,
}

pub fn plan(i: &Inputs) -> Plan {
    let (s, sr) = (i.sel, i.screen);
    let (sw, sh) = i.side;
    let x = if s.right() + M + sw <= sr.right() {
        s.right() + M
    } else if s.x - M - sw >= 0.0 {
        s.x - M - sw
    } else {
        s.right() - sw - M
    };
    let side = R::new(x, 0f32.max(s.y.min(sr.bottom() - sh)), sw, sh);
    let side_out = !side.intersects(&s);
    let (aw, ah) = i.actions;
    let right_x = (if side_out && side.x >= s.right() { side.right() } else { s.right() }) + M;
    let left_r = (if side_out && side.right() <= s.x { side.x } else { s.x }) - M;
    let area = |p: Place| match p {
        Place::Below => R::new(s.x, s.bottom() + M, s.w, sr.bottom() - s.bottom() - M),
        Place::Above => R::new(s.x, 0.0, s.w, s.y - M),
        Place::Right => R::new(right_x, 0.0, sr.right() - right_x - M, sr.h),
        Place::Left => R::new(M, 0.0, left_r - M, sr.h),
        Place::Inside => s,
    };
    let order = if s.h > s.w {
        [Place::Right, Place::Left, Place::Below, Place::Above]
    } else {
        [Place::Below, Place::Above, Place::Right, Place::Left]
    };
    let font_for = |p: Place| if matches!(p, Place::Left | Place::Right) { i.cap_px.min(22.0) } else { i.cap_px };

    // (x, y, w, caption_h, stamp_h)
    let try_plan = |p: Place, open: bool| -> Option<(f32, f32, f32, f32, f32)> {
        let a = area(p);
        let w = if matches!(p, Place::Below | Place::Above) {
            a.w
        } else {
            let w = a.w.min(380.0);
            if w < aw.max(220.0) {
                return None;
            }
            w
        };
        let (ch, st, total);
        if open {
            let cp = font_for(p);
            let min_cap = 40f32.max(cp + 2.0 * crate::render::pad_for(cp));
            let inner = (w - 2.0 * CARD_IN).max(1.0);
            st = (i.stamp_h)(inner, cp).max(20.0) + CARD_IN;
            if a.h < min_cap + st + M + ah {
                return None;
            }
            let want = (i.caption_h)(inner, cp).max(40.0) + CARD_IN;
            ch = want.min(a.h - st - M - ah);
            total = ch + st + M + ah;
        } else {
            ch = 0.0;
            st = 0.0;
            total = ah.max(BUBBLE);
            if a.h < total {
                return None;
            }
        }
        let y = match p {
            Place::Below => a.y,
            Place::Above => a.bottom() - total,
            _ => 0f32.max(s.y.min(sr.bottom() - total)),
        };
        let x = if p == Place::Left { a.right() - w } else { a.x };
        Some((x, y, w, ch, st))
    };

    let mut open = i.caption_open;
    let mut chosen = order.iter().find_map(|&p| try_plan(p, open).map(|v| (p, v)));
    if chosen.is_none() && open {
        open = false; // shot fills the screen: fold, never cover it
        chosen = order.iter().find_map(|&p| try_plan(p, false).map(|v| (p, v)));
    }
    let (place, (x, y, w, ch, st)) = chosen.unwrap_or((
        Place::Inside,
        (0f32.max(s.right() - aw - BUBBLE - 2.0 * M), 0f32.max(s.bottom() - ah - M), aw, 0.0, 0.0),
    ));

    let mut p = Plan {
        side,
        place,
        caption_open: open,
        cap_px: font_for(place),
        card: R::default(),
        caption: R::default(),
        stamp: R::default(),
        actions: R::default(),
        bubble: R::default(),
    };
    let (ax, ay);
    if open {
        p.card = R::new(x, y, w, ch + st);
        p.caption = R::new(x + CARD_IN, y + CARD_IN, w - 2.0 * CARD_IN, ch - CARD_IN);
        p.stamp = R::new(x + CARD_IN, y + ch, w - 2.0 * CARD_IN, st - CARD_IN);
        ay = y + ch + st + M;
        ax = if place != Place::Right { x + w - aw } else { x };
    } else {
        let bx;
        if place == Place::Left {
            bx = x + w - aw - M - BUBBLE;
            ax = x + w - aw;
        } else {
            bx = x;
            ax = x + BUBBLE + M;
        }
        p.bubble = R::new(bx, y + (ah.max(BUBBLE) - BUBBLE) / 2.0, BUBBLE, BUBBLE);
        ay = y + (ah.max(BUBBLE) - ah) / 2.0;
    }
    p.actions = R::new(0f32.max(ax.min(sr.right() - aw)), ay, aw, ah);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(screen: R, sel: R, open: bool) -> Plan {
        let cap = |w: f32, px: f32| 2.0 * crate::render::pad_for(px) + px * 1.662 * (200.0 / w).ceil().max(1.0);
        let st = |_w: f32, px: f32| crate::render::pad_for(px) + crate::render::stamp_px_for(px) * 1.662;
        plan(&Inputs { screen, sel, side: (46.0, 420.0), actions: (330.0, 46.0), caption_open: open, cap_px: 20.0,
                       caption_h: &cap, stamp_h: &st })
    }

    #[test]
    fn never_covers_the_shot_and_never_hangs() {
        let screen = R::new(0.0, 0.0, 1536.0, 864.0);
        for (w, h) in [(35.0, 16.0), (60.0, 40.0), (16.0, 120.0), (200.0, 24.0), (900.0, 500.0), (1536.0, 864.0)] {
            for fx in [0.0, 0.1, 0.5, 0.9] {
                for fy in [0.0, 0.1, 0.5, 0.95] {
                    let sel = R::new((screen.w * fx).min(screen.w - w), (screen.h * fy).min(screen.h - h), w, h);
                    let p = run(screen, sel, true);
                    if p.caption_open {
                        assert!(!p.card.intersects(&sel), "card covers {sel:?}: {p:?}");
                    }
                    assert!(p.actions.x >= 0.0);
                }
            }
        }
    }

    #[test]
    fn full_screen_folds_caption() {
        let screen = R::new(0.0, 0.0, 1536.0, 864.0);
        let p = run(screen, screen, true);
        assert!(!p.caption_open);
    }

    #[test]
    fn wide_shot_caption_below() {
        let screen = R::new(0.0, 0.0, 1536.0, 864.0);
        let p = run(screen, R::new(100.0, 100.0, 800.0, 300.0), true);
        assert_eq!(p.place, Place::Below);
        assert_eq!(p.card.x, 100.0);
        assert_eq!(p.card.w, 800.0);
    }
}
