//! `path.create {through}`: a smooth path through given points, each one an anchor.
//!
//! The curve is a centripetal Catmull-Rom spline (knot spacing the square root of the distance
//! between points, after Barry and Goldman's recursive form; Yuksel, Schaefer and Keyser show that
//! this spacing makes no cusps or self-intersections inside a segment), written as one cubic Bézier
//! per segment. At each anchor the curve's tangent `m` (with respect to the knots) is
//!
//! `m = (P − P₋)/d₋ − (P₊ − P₋)/(d₋ + d₊) + (P₊ − P)/d₊`, with `d = |ΔP|^½`,
//!
//! and the anchor's handles lie on it: `P − k·m·d₋` and `P + k·m·d₊`, `k = 2·tension / 3`. A
//! tension of 0.5 is the Catmull-Rom curve itself, 0 draws straight lines (the handles on the
//! anchors), and 1 doubles the handles, a rounder curve. Both handles of an anchor lie along `m`,
//! so the curve is smooth there (G1). The ends of an open path take a mirrored neighbour: the curve
//! leaves the first point towards the second, and comes into the last from the one before it.

use serde_json::Value;
use vansoncraft_geom::{Anchor, Point, SubPath};

use super::super::{Result, bad, finite_numbers};

/// Most points `through` takes.
pub(crate) const MAX_POINTS: usize = 10_000;

/// Points nearer to each other than this (pt) count as one.
const SAME_POINT: f64 = 1e-6;

/// The tension `path.create {through}` takes when it is left out: the Catmull-Rom curve.
pub(crate) const DEFAULT_TENSION: f64 = 0.5;

/// The subpath `path.create` draws for `through` in params `p` (`closed`, `tension`): one anchor at
/// each point, consecutive repeated points (and a closed path's last point repeating its first)
/// counting once. At least 2 different points (3 for a closed path), at most [`MAX_POINTS`], each
/// `[x, y]` of finite numbers within the canvas.
pub(crate) fn through_path(p: &Value, closed: bool, cmd: &str) -> Result<SubPath> {
    let list = p.get("through").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`through` must be a list of points [x, y]"))?;
    if list.len() > MAX_POINTS {
        return Err(bad(cmd, format!("`through` takes at most {MAX_POINTS} points, not {}", list.len())));
    }
    let mut points: Vec<Point> = Vec::with_capacity(list.len());
    for (i, v) in list.iter().enumerate() {
        let [x, y] = finite_numbers(v).ok_or_else(|| bad(cmd, format!("`through[{i}]` must be [x, y], two numbers, not {v}")))?;
        if x.abs() > crate::MAX_COORD || y.abs() > crate::MAX_COORD {
            return Err(bad(cmd, format!("`through[{i}]` lies outside the canvas (±{} pt)", crate::MAX_COORD)));
        }
        let q = Point::new(x, y);
        if points.last().is_none_or(|last| last.distance(q) > SAME_POINT) {
            points.push(q);
        }
    }
    if closed && points.len() > 1 && points.first().zip(points.last()).is_some_and(|(a, b)| a.distance(*b) <= SAME_POINT) {
        points.pop();
    }
    let need = if closed { 3 } else { 2 };
    if points.len() < need {
        let what = if closed { " for a closed path" } else { "" };
        return Err(bad(cmd, format!("`through` needs at least {need} different points{what}")));
    }
    let tension = match p.get("tension") {
        None | Some(Value::Null) => DEFAULT_TENSION,
        Some(v) => {
            v.as_f64().filter(|t| (0.0..=1.0).contains(t)).ok_or_else(|| bad(cmd, format!("`tension` must be a number from 0 to 1, not {v}")))?
        }
    };
    Ok(SubPath::new(catmull_rom(&points, closed, tension), closed))
}

/// The anchors of the centripetal Catmull-Rom curve through `points` (at least two, none repeated
/// next to each other, nor the last and the first of a closed path) with `tension` 0..1: one at
/// each point, in order. The handles of the ends of an open path are on their anchors on the
/// outside.
pub(crate) fn catmull_rom(points: &[Point], closed: bool, tension: f64) -> Vec<Anchor> {
    let n = points.len();
    let k = 2.0 * tension / 3.0;
    let at = |i: usize| points.get(i).copied().unwrap_or_default();
    (0..n)
        .map(|i| {
            let p = at(i);
            let first = i == 0;
            let last = i + 1 == n;
            // The neighbours: around a closed path; mirrored past the ends of an open one.
            let prev = match (first, closed) {
                (false, _) => at(i - 1),
                (true, true) => at(n - 1),
                (true, false) => p + (p - at(1)),
            };
            let next = match (last, closed) {
                (false, _) => at(i + 1),
                (true, true) => at(0),
                (true, false) => p + (p - at(i.saturating_sub(1))),
            };
            let (d0, d1) = (prev.distance(p).sqrt(), p.distance(next).sqrt());
            if d0 <= 0.0 || d1 <= 0.0 {
                return Anchor::corner(p);
            }
            let m = (p - prev) / d0 - (next - prev) / (d0 + d1) + (next - p) / d1;
            let h_in = if first && !closed { p } else { p - m * (k * d0) };
            let h_out = if last && !closed { p } else { p + m * (k * d1) };
            Anchor::with_handles(p, h_in, h_out)
        })
        .collect()
}
