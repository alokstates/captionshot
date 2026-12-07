//! Curved arrows. The arrow follows the mouse path; hand wobble is removed by fitting cubic Bézier
//! curves (Schneider, "An Algorithm for Automatically Fitting Digitized Curves", Graphics Gems, 1990).
//! A nearly straight drag gives a perfectly straight arrow. Port of captionshot.py 628-801.

pub type P = (f64, f64);
type Bez = [P; 4];

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

pub fn path_len(pts: &[P]) -> f64 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

fn unit(x: f64, y: f64) -> P {
    let n = x.hypot(y);
    if n > 1e-9 { (x / n, y / n) } else { (0.0, 0.0) }
}

/// Evenly spaced points along the path, keeping its exact start and end.
fn resample(pts: &[P], step: f64) -> Vec<P> {
    let mut out = vec![pts[0]];
    let mut gap = 0.0;
    for i in 0..pts.len() - 1 {
        let (mut a, b) = (pts[i], pts[i + 1]);
        let mut seg = dist(a, b);
        while seg > 0.0 && gap + seg >= step {
            let f = (step - gap) / seg;
            a = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            out.push(a);
            seg = dist(a, b);
            gap = 0.0;
        }
        gap += seg;
    }
    if out.len() > 1 && dist(*out.last().unwrap(), *pts.last().unwrap()) < step / 2.0 {
        out.pop();
    }
    out.push(*pts.last().unwrap());
    out
}

pub fn bez_at(c: &Bez, t: f64) -> P {
    let s = 1.0 - t;
    let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    (
        b0 * c[0].0 + b1 * c[1].0 + b2 * c[2].0 + b3 * c[3].0,
        b0 * c[0].1 + b1 * c[1].1 + b2 * c[2].1 + b3 * c[3].1,
    )
}

/// Least-squares control points for fixed ends and fixed end directions.
fn bez_solve(pts: &[P], u: &[f64], t1: P, t2: P) -> Bez {
    let (p0, p3) = (pts[0], *pts.last().unwrap());
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in pts.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let a1 = (t1.0 * b1, t1.1 * b1);
        let a2 = (t2.0 * b2, t2.1 * b2);
        c00 += a1.0 * a1.0 + a1.1 * a1.1;
        c01 += a1.0 * a2.0 + a1.1 * a2.1;
        c11 += a2.0 * a2.0 + a2.1 * a2.1;
        let rx = p.0 - p0.0 * (b0 + b1) - p3.0 * (b2 + b3);
        let ry = p.1 - p0.1 * (b0 + b1) - p3.1 * (b2 + b3);
        x0 += a1.0 * rx + a1.1 * ry;
        x1 += a2.0 * rx + a2.1 * ry;
    }
    let det = c00 * c11 - c01 * c01;
    let mut al = if det.abs() > 1e-9 { (x0 * c11 - x1 * c01) / det } else { 0.0 };
    let mut ar = if det.abs() > 1e-9 { (c00 * x1 - c01 * x0) / det } else { 0.0 };
    let span = path_len(pts);
    if !(1e-3 * span < al && al < span && 1e-3 * span < ar && ar < span) {
        al = span / 3.0;
        ar = span / 3.0;
    }
    [p0, (p0.0 + t1.0 * al, p0.1 + t1.1 * al), (p3.0 + t2.0 * ar, p3.1 + t2.1 * ar), p3]
}

/// One Newton step: for each point, move t towards the nearest place on the curve.
fn bez_refine(c: &Bez, pts: &[P], u: &[f64]) -> Vec<f64> {
    let d1: Vec<P> = (0..3).map(|i| (3.0 * (c[i + 1].0 - c[i].0), 3.0 * (c[i + 1].1 - c[i].1))).collect();
    let d2: Vec<P> = (0..2).map(|i| (2.0 * (d1[i + 1].0 - d1[i].0), 2.0 * (d1[i + 1].1 - d1[i].1))).collect();
    pts.iter()
        .zip(u)
        .map(|(p, &t)| {
            let s = 1.0 - t;
            let q = bez_at(c, t);
            let q1 = (s * s * d1[0].0 + 2.0 * s * t * d1[1].0 + t * t * d1[2].0,
                      s * s * d1[0].1 + 2.0 * s * t * d1[1].1 + t * t * d1[2].1);
            let q2 = (s * d2[0].0 + t * d2[1].0, s * d2[0].1 + t * d2[1].1);
            let (ex, ey) = (q.0 - p.0, q.1 - p.1);
            let den = q1.0 * q1.0 + q1.1 * q1.1 + ex * q2.0 + ey * q2.1;
            if den.abs() > 1e-9 { (t - (ex * q1.0 + ey * q1.1) / den).clamp(0.0, 1.0) } else { t }
        })
        .collect()
}

fn bez_fit(pts: &[P], t1: P, t2: P, tol: f64, depth: u32) -> Vec<Bez> {
    let last = *pts.last().unwrap();
    if pts.len() < 3 {
        let span = path_len(pts) / 3.0;
        return vec![[pts[0], (pts[0].0 + t1.0 * span, pts[0].1 + t1.1 * span),
                     (last.0 + t2.0 * span, last.1 + t2.1 * span), last]];
    }
    let total = { let l = path_len(pts); if l == 0.0 { 1.0 } else { l } };
    let mut u = vec![0.0];
    let mut run = 0.0;
    for i in 0..pts.len() - 1 {
        run += dist(pts[i], pts[i + 1]);
        u.push(run / total);
    }
    let mut best: Option<(f64, Bez)> = None;
    let mut split = pts.len() / 2;
    for _ in 0..5 {
        let c = bez_solve(pts, &u, t1, t2);
        let errs: Vec<f64> = pts.iter().zip(&u).map(|(p, &t)| dist(bez_at(&c, t), *p)).collect();
        let err = errs.iter().cloned().fold(f64::MIN, f64::max);
        if best.is_none() || err < best.unwrap().0 {
            best = Some((err, c));
            split = errs.iter().position(|&e| e == err).unwrap();
        }
        if err <= tol {
            return vec![c];
        }
        u = bez_refine(&c, pts, &u);
    }
    if depth >= 5 {
        return vec![best.unwrap().1];
    }
    let n = pts.len();
    let split_raw = split;
    let k0 = split_raw.min(n - 1 - split_raw).min(4).max(1);
    let split = split_raw.clamp(1, n - 2);
    let k = k0.min(split).min(n - 1 - split);
    let tc = unit(pts[split - k].0 - pts[split + k].0, pts[split - k].1 - pts[split + k].1);
    let mut out = bez_fit(&pts[..=split], t1, tc, tol, depth + 1);
    out.extend(bez_fit(&pts[split..], (-tc.0, -tc.1), t2, tol, depth + 1));
    out
}

/// True when an evenly spaced mouse path is a straight drag with some hand wobble in it.
fn meant_straight(even: &[P]) -> bool {
    let (a, b) = (even[0], *even.last().unwrap());
    let chord = dist(a, b);
    if chord < 1.0 {
        return false;
    }
    let (ux, uy) = unit(b.0 - a.0, b.1 - a.1);
    let slack = (chord * 0.07).max(10.0);
    let off: Vec<P> = even.iter().map(|q| (q.0 - a.0, q.1 - a.1)).collect();
    if off.iter().any(|&(x, y)| { let d = x * ux + y * uy; !(-slack <= d && d <= chord + slack) }) {
        return false;
    }
    let side: Vec<f64> = off.iter().map(|&(x, y)| x * uy - y * ux).collect();
    let w = (side.len() / 24).max(1);
    let n = side.len();
    let calm_all: Vec<f64> = (0..n)
        .map(|i| {
            let lo = i.saturating_sub(w);
            let hi = (i + w + 1).min(n);
            side[lo..hi].iter().sum::<f64>() / (hi - lo) as f64
        })
        .collect();
    let skip = calm_all.len() / 20;
    let calm: Vec<f64> = if calm_all.len() > 2 * skip { calm_all[skip..calm_all.len() - skip].to_vec() } else { calm_all.clone() };
    let calm = if calm.is_empty() { calm_all } else { calm };
    let peak = calm.iter().map(|v| v.abs()).fold(0.0, f64::max);
    if peak <= slack {
        return true;
    }
    let big: Vec<f64> = calm.iter().cloned().filter(|v| v.abs() > 2.0).collect();
    let crossings = big.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    crossings >= 3 && peak <= slack * 1.25
}

/// The drawn line for a mouse path: two points when straight, else closely spaced points on a curve.
pub fn arrow_polyline(raw: &[P]) -> Vec<P> {
    let mut pts = vec![raw[0]];
    for &q in &raw[1..] {
        if q != *pts.last().unwrap() {
            pts.push(q);
        }
    }
    let (a, b) = (pts[0], *pts.last().unwrap());
    if pts.len() < 3 {
        return vec![a, b];
    }
    let total = path_len(&pts);
    let even = resample(&pts, (total / 80.0).max(2.0));
    if meant_straight(&even) {
        return vec![a, b];
    }
    let avg = { let s = path_len(&even) / (even.len() - 1) as f64; if s == 0.0 { 1.0 } else { s } };
    let k = (((total * 0.12).min(40.0) / avg).round() as usize).clamp(1, even.len() - 1);
    let t1 = unit(even[k].0 - a.0, even[k].1 - a.1);
    let t2 = unit(even[even.len() - 1 - k].0 - b.0, even[even.len() - 1 - k].1 - b.1);
    let mut out = vec![a];
    for c in bez_fit(&even, t1, t2, (total * 0.025).clamp(5.0, 14.0), 0) {
        let n = ((path_len(&c) / 1.5).ceil() as usize).max(8);
        out.extend((1..=n).map(|i| bez_at(&c, i as f64 / n as f64)));
    }
    out
}

/// The polyline with length d removed from its end.
pub fn trim_end(pts: &[P], mut d: f64) -> Vec<P> {
    for i in (1..pts.len()).rev() {
        let seg = dist(pts[i], pts[i - 1]);
        if seg > d {
            let f = d / seg;
            let mut out = pts[..i].to_vec();
            out.push((pts[i].0 + (pts[i - 1].0 - pts[i].0) * f, pts[i].1 + (pts[i - 1].1 - pts[i].1) * f));
            return out;
        }
        d -= seg;
    }
    pts[..1].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_and_curved() {
        assert_eq!(arrow_polyline(&[(0.0, 0.0), (50.0, 1.0), (100.0, 0.0)]).len(), 2);
        assert!(arrow_polyline(&[(0.0, 0.0), (50.0, 60.0), (100.0, 0.0)]).len() >= 3);
    }
}
