//! Sampled lines to clean Bézier paths: few anchors, corners only where a form has one.

use vansoncraft_geom::{Anchor, CubicBez, PathData, Point, SubPath, Vec2};
use vansoncraft_pathops::fit_cubics_through;

/// How far a fitted curve may stray from its samples (pt).
const TOLERANCE: f64 = 0.12;

/// The tolerance for a shape: finer on small ones, whose curves would show it.
fn tolerance(pts: &[Point]) -> f64 {
    let (Some(a), n) = (pts.first(), pts.len()) else { return TOLERANCE };
    let reach = pts.iter().step_by((n / 8).max(1)).map(|p| p.distance(*a)).fold(0.0, f64::max);
    (reach * 0.006).clamp(0.01, TOLERANCE)
}

/// Three decimals: far finer than anything seen, and the same on every machine.
fn tidy(p: Point) -> Point {
    let r = |v: f64| {
        let v = (v * 1000.0).round() / 1000.0;
        if v == 0.0 { 0.0 } else { v }
    };
    Point::new(r(p.x), r(p.y))
}

/// The points without repeats and anything that isn't a number.
fn clean(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if p.x.is_finite() && p.y.is_finite() && out.last().is_none_or(|q| q.distance(*p) > 0.01) {
            out.push(*p);
        }
    }
    out
}

fn unit(v: Vec2) -> Vec2 {
    let l = v.hypot();
    if l > 1e-12 { v / l } else { Vec2::new(1.0, 0.0) }
}

/// The direction a sampled curve leaves its first point, bending as the samples do.
fn leaving(pts: &[Point]) -> Vec2 {
    match (pts.first(), pts.get(1), pts.get(2)) {
        (Some(a), Some(b), Some(c)) => {
            let (ab, bc) = (unit(*b - *a), unit(*c - *b));
            if ab.dot(bc) < 0.5 { ab } else { unit(ab * 1.5 - bc * 0.5) }
        }
        (Some(a), Some(b), None) => unit(*b - *a),
        _ => Vec2::new(1.0, 0.0),
    }
}

/// The direction a sampled curve arrives at its last point.
fn arriving(pts: &[Point]) -> Vec2 {
    let back: Vec<Point> = pts.iter().rev().take(3).copied().collect();
    -leaving(&back)
}

/// Whether the samples all lie on their chord.
fn straight(pts: &[Point]) -> bool {
    let (Some(a), Some(b)) = (pts.first(), pts.last()) else { return true };
    let d = *b - *a;
    let l = d.hypot();
    l < 1e-9 || pts.iter().all(|p| ((*p - *a).cross(d) / l).abs() < TOLERANCE * 0.5)
}

fn cubics(pts: &[Point], t0: Vec2, t1: Vec2) -> Vec<CubicBez> {
    match (pts.first(), pts.last()) {
        (Some(a), Some(b)) if straight(pts) => vec![CubicBez::new(*a, *a, *b, *b)],
        _ => fit_cubics_through(pts, t0, t1, tolerance(pts)),
    }
}

/// The anchors along `cs`; the last one is left out when `closed`, its handle going to the first.
fn anchors(cs: &[CubicBez], closed: bool) -> Vec<Anchor> {
    let mut out: Vec<Anchor> = Vec::with_capacity(cs.len() + 1);
    let n = cs.len();
    for (i, c) in cs.iter().enumerate() {
        let before = if i > 0 {
            cs.get(i - 1)
        } else if closed {
            cs.last()
        } else {
            None
        };
        out.push(anchor(c.p0, before.map_or(c.p0, |b| b.p2), c.p1));
        if i + 1 == n && !closed {
            out.push(anchor(c.p3, c.p2, c.p3));
        }
    }
    out
}

fn anchor(p: Point, h_in: Point, h_out: Point) -> Anchor {
    let (p, i, o) = (tidy(p), tidy(h_in), tidy(h_out));
    // A handle shorter than the rounding is no handle.
    let near = |h: Point| if h.distance(p) < 0.004 { p } else { h };
    Anchor::with_handles(p, near(i), near(o))
}

/// A smooth open line through sampled points.
pub fn open(pts: &[Point]) -> PathData {
    let pts = clean(pts);
    if pts.len() < 2 {
        return PathData::default();
    }
    PathData::single(SubPath::new(anchors(&cubics(&pts, leaving(&pts), arriving(&pts)), false), false))
}

/// A closed outline made of runs, each a smooth sampled curve that starts where the one before it
/// ends (or near it: a straight line joins them). Runs meet in a corner, except where the two
/// directions already agree, which stay smooth.
pub fn outline(runs: &[Vec<Point>]) -> PathData {
    let mut runs: Vec<Vec<Point>> = runs.iter().map(|r| clean(r)).filter(|r| r.len() > 1).collect();
    let n = runs.len();
    if n == 0 {
        return PathData::default();
    }
    let firsts: Vec<Point> = runs.iter().filter_map(|r| r.first().copied()).collect();
    let mut joins = Vec::new();
    for (i, r) in runs.iter_mut().enumerate() {
        let (Some(end), Some(next)) = (r.last().copied(), firsts.get((i + 1) % n).copied()) else { continue };
        if end.distance(next) > 0.05 {
            joins.push(i);
        } else if n > 1
            && let Some(l) = r.last_mut()
        {
            *l = next;
        }
    }
    // The gaps, as straight runs of their own.
    for i in joins.into_iter().rev() {
        let (Some(a), Some(b)) = (runs.get(i).and_then(|r| r.last().copied()), firsts.get((i + 1) % n).copied()) else { continue };
        runs.insert(i + 1, vec![a, b]);
    }
    let n = runs.len();
    let ends: Vec<(Vec2, Vec2)> = runs.iter().map(|r| (leaving(r), arriving(r))).collect();
    let mut cs = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        let Some((mut t0, mut t1)) = ends.get(i).copied() else { continue };
        if n > 1 {
            // Nearly one direction across the join: make it one.
            if let Some((_, before)) = ends.get((i + n - 1) % n)
                && before.dot(t0) > 0.985
            {
                t0 = unit(t0 + *before);
            }
            if let Some((after, _)) = ends.get((i + 1) % n)
                && after.dot(t1) > 0.985
            {
                t1 = unit(t1 + *after);
            }
        }
        cs.extend(cubics(r, t0, t1));
    }
    if cs.len() < 2 {
        return PathData::default();
    }
    PathData::single(SubPath::new(anchors(&cs, true), true))
}

/// A closed smooth loop through sampled points, with no corner.
pub fn ring(pts: &[Point]) -> PathData {
    let mut pts = clean(pts);
    if let (Some(a), Some(b)) = (pts.first().copied(), pts.last().copied())
        && a.distance(b) < 0.01
    {
        pts.pop();
    }
    let (Some(first), true) = (pts.first().copied(), pts.len() > 3) else { return PathData::default() };
    // Directions at the seam from its two neighbours, so it stays smooth there.
    let t = match (pts.get(1), pts.last()) {
        (Some(b), Some(z)) => unit(*b - *z),
        _ => return PathData::default(),
    };
    pts.push(first);
    let cs = fit_cubics_through(&pts, t, t, tolerance(&pts));
    if cs.len() < 2 {
        return PathData::default();
    }
    PathData::single(SubPath::new(anchors(&cs, true), true))
}

/// A closed shape with straight sides.
pub fn polygon(pts: &[Point]) -> PathData {
    let pts: Vec<Point> = clean(pts).into_iter().map(tidy).collect();
    if pts.len() < 3 { PathData::default() } else { PathData::single(SubPath::polyline(&pts, true)) }
}

/// The convex hull of the points, in order round it.
pub fn hull(pts: &[Point]) -> Vec<Point> {
    let mut p: Vec<Point> = pts.iter().copied().filter(|p| p.x.is_finite() && p.y.is_finite()).collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let half = |it: &mut dyn Iterator<Item = &Point>| {
        let mut h: Vec<Point> = Vec::new();
        for q in it {
            while let [.., a, b] = h.as_slice() {
                if (*b - *a).cross(*q - *b) <= 0.0 {
                    h.pop();
                } else {
                    break;
                }
            }
            h.push(*q);
        }
        h.pop();
        h
    };
    let mut out = half(&mut p.iter());
    out.extend(half(&mut p.iter().rev()));
    out
}

/// The outline round a set of circles: arcs joined by the lines that touch both (a limb, a rounded
/// box seen from any side).
pub fn round_hull(circles: &[(Point, f64)]) -> PathData {
    const N: usize = 40;
    let mut pts = Vec::with_capacity(circles.len() * N);
    let mut finest = f64::INFINITY;
    for (c, r) in circles {
        let r = r.max(0.01);
        finest = finest.min(r);
        pts.extend((0..N).map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Point::new(c.x + r * a.cos(), c.y + r * a.sin())
        }));
    }
    let h = hull(&pts);
    if h.len() < 4 {
        return PathData::default();
    }
    // A side much longer than a step along its circle is one of the touching lines.
    let largest = circles.iter().map(|c| c.1).fold(0.0, f64::max);
    let step = std::f64::consts::TAU / N as f64;
    let long = |a: Point, b: Point| a.distance(b) > (largest * step * 1.6).max(finest * step * 2.5);
    let n = h.len();
    let at = |i: usize| h.get(i % n).copied().unwrap_or_default();
    let Some(start) = (0..n).find(|i| long(at(*i), at(i + 1))) else { return ring(&h) };
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut run = vec![at(start + 1)];
    for i in start + 1..=start + n {
        let (a, b) = (at(i), at(i + 1));
        if long(a, b) {
            runs.push(std::mem::take(&mut run));
            runs.push(vec![a, b]);
        }
        run.push(b);
    }
    outline(&runs)
}

/// `n + 1` places from 0 to 1.
pub fn steps(n: usize) -> impl Iterator<Item = f64> {
    (0..=n).map(move |i| i as f64 / n.max(1) as f64)
}

/// 0 below `a`, 1 above `b`, eased between.
pub fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A value read off a list of `(place, value)` pairs, easing through them without overshooting.
pub fn through(points: &[(f64, f64)], t: f64) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return 0.0 };
    if t <= first.0 {
        return first.1;
    }
    let slope = |i: usize| -> f64 {
        let at = |k: usize| points.get(k).copied();
        let sec = |a: Option<(f64, f64)>, b: Option<(f64, f64)>| match (a, b) {
            (Some(a), Some(b)) if b.0 > a.0 => Some((b.1 - a.1) / (b.0 - a.0)),
            _ => None,
        };
        match (i.checked_sub(1).and_then(|k| sec(at(k), at(i))), sec(at(i), at(i + 1))) {
            // Fritsch–Carlson: flat at a turn, otherwise the harmonic mean.
            (Some(a), Some(b)) if a * b <= 0.0 => 0.0,
            (Some(a), Some(b)) => 2.0 * a * b / (a + b),
            (Some(a), None) | (None, Some(a)) => a,
            _ => 0.0,
        }
    };
    for (i, w) in points.windows(2).enumerate() {
        let [a, b] = w else { continue };
        if t <= b.0 {
            let h = b.0 - a.0;
            if h <= 1e-12 {
                return b.1;
            }
            let u = (t - a.0) / h;
            let (u2, u3) = (u * u, u * u * u);
            return a.1 * (2.0 * u3 - 3.0 * u2 + 1.0)
                + slope(i) * h * (u3 - 2.0 * u2 + u)
                + b.1 * (3.0 * u2 - 2.0 * u3)
                + slope(i + 1) * h * (u3 - u2);
        }
    }
    last.1
}

#[cfg(test)]
mod tests {
    use vansoncraft_geom::Shape;

    use super::*;

    fn circle(n: usize, r: f64) -> Vec<Point> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                Point::new(r * a.cos(), r * a.sin())
            })
            .collect()
    }

    #[test]
    fn a_circle_takes_few_anchors() {
        let p = ring(&circle(60, 50.0));
        assert!(p.anchor_count() <= 10, "{}", p.anchor_count());
        assert!((p.to_bezpath().area().abs() - std::f64::consts::PI * 2500.0).abs() < 20.0);
    }

    #[test]
    fn runs_meet_in_corners_and_gaps_close() {
        let p = outline(&[vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)], vec![Point::new(10.0, 10.0), Point::new(0.0, 10.0)]]);
        assert_eq!(p.anchor_count(), 4);
        assert!((p.to_bezpath().area().abs() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn a_limb_is_two_arcs_and_two_lines() {
        let p = round_hull(&[(Point::new(0.0, 0.0), 10.0), (Point::new(60.0, 0.0), 6.0)]);
        assert!(p.anchor_count() <= 12, "{}", p.anchor_count());
        let b = p.to_bezpath().bounding_box();
        assert!((b.x0 + 10.0).abs() < 0.3 && (b.x1 - 66.0).abs() < 0.3 && (b.y0 + 10.0).abs() < 0.3);
        assert!(round_hull(&[(Point::ZERO, 5.0)]).anchor_count() >= 3);
    }

    #[test]
    fn hostile_points_make_nothing() {
        let bad = [Point::new(f64::NAN, 0.0), Point::new(f64::INFINITY, 1.0)];
        assert!(open(&bad).is_empty() && ring(&bad).is_empty() && outline(&[bad.to_vec()]).is_empty() && round_hull(&[]).is_empty());
    }

    #[test]
    fn values_ease_through_their_points_without_overshoot() {
        let pts = [(0.0, 1.0), (0.4, 3.0), (0.7, 1.0), (1.0, 1.2)];
        for t in steps(200) {
            let v = through(&pts, t);
            assert!((1.0 - 1e-9..=3.0 + 1e-9).contains(&v), "{t} {v}");
        }
        assert_eq!(through(&pts, 0.4), 3.0);
    }
}
