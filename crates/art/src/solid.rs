//! Plain solids that larger things are built from: limbs, balls, boxes with rounded edges, and
//! flat sheets. Each comes back as a [`Form`] with its outline, shade, contour and hatching lines
//! already worked out for the scene's one light.

use std::f64::consts::TAU;

use vansoncraft_color::Color;
use vansoncraft_geom::{PathData, Point, Vec2};

use crate::compile::Ctx;
use crate::curve::{self, steps};
use crate::paint::{Edge, Form, minus, shifted, within};
use crate::space::{RIGHT, UP, V3, v3};

/// The way light travels across the page: where the shaded side of a form is.
pub fn away(ctx: &Ctx) -> Vec2 {
    let l = ctx.light.dir;
    let v = Vec2::new(-l.dot(ctx.cam.right()), l.dot(ctx.cam.up()));
    // A light from straight ahead still leaves the lower edges a little darker.
    let v = v + Vec2::new(0.0, 0.18);
    v / v.hypot().max(1e-6)
}

/// How much of the light comes from the front: 1 behind the viewer, −1 behind the form.
fn frontal(ctx: &Ctx, p: V3) -> f64 {
    ctx.light.dir.dot(ctx.cam.view_dir(p))
}

pub fn ball_at(ctx: &Ctx, c: V3, r: f64) -> (Point, f64) {
    ctx.cam.see(c).map_or((Point::ZERO, 0.0), |s| (s.at, r * s.scale))
}

/// The tones of a rounded form: crescents left when the outline is moved towards the light.
/// `r` is the form's own thickness on the page.
pub fn rounded(ctx: &Ctx, mut f: Form, mid: V3, r: f64) -> Form {
    let (a, front) = (away(ctx), frontal(ctx, mid));
    let sun = ctx.sun_at(mid);
    let soft = ctx.light.soft;
    // Light from behind leaves only a rim lit; light from the front leaves only an edge dark.
    let shift = |k: f64| {
        let d = r * k;
        minus(&f.outline, &shifted(&f.outline, -a.x * d, -a.y * d))
    };
    let depth = (1.05 + 0.95 * -front).clamp(0.25, 1.85);
    let (lit, dim) = ((0.30 + 0.62 * ((front + 1.0) * 0.5).sqrt()) * sun, 1.0 - 0.45 * soft);
    let half = shift(depth * 0.92);
    let shade = shift(depth * 0.62);
    let core = shift(depth * 0.30);
    f.lit = lit.max(0.18 * sun + 0.12);
    let t = |k: f64| f.lit * (1.0 - (1.0 - k) * dim);
    let (h, s, c) = (t(0.66), t(0.38), t(0.16));
    // A low light from the side or behind catches the edge towards it.
    let behind = ((0.30 - ctx.light.dir.dot(ctx.cam.toward())) / 0.45).clamp(0.0, 1.0) * ((40.0 - ctx.light.elevation) / 15.0).clamp(0.0, 1.0);
    let thin = (r * 0.13).min(ctx.look.pen * 2.6) * behind * sun;
    if ctx.narrative() && ctx.light.contrast() > 1.2 && thin > 0.35 && ctx.shows(0.3) {
        let d = Vec2::new(a.x, a.y - 0.25);
        f.rim = Some(minus(&f.outline, &shifted(&f.outline, d.x * thin, d.y * thin)));
    }
    f.shade("half", "half-tone", half, h, false).shade("shade", "shade", shade, s, true).shade("core", "core shade", core, c, false)
}

/// A limb: balls joined by the lines that touch them.
pub fn limb(ctx: &Ctx, key: &str, name: &str, balls: &[(V3, f64)], color: Color) -> Form {
    let seen: Vec<(Point, f64)> = balls.iter().map(|(c, r)| ball_at(ctx, *c, *r)).collect();
    let outline =
        if seen.len() > 2 { crate::paint::union(&seen.windows(2).map(curve::round_hull).collect::<Vec<_>>()) } else { curve::round_hull(&seen) };
    let n = balls.len().max(1) as f64;
    let mid = balls.iter().fold(V3::default(), |a, b| a + b.0) * (1.0 / n);
    let r = seen.iter().map(|s| s.1).sum::<f64>() / n;
    let mut f = rounded(ctx, Form::new(key, name, outline, color, 0.8).far(ctx.far(mid)), mid, r * 1.35).edged(away(ctx), 1.0);
    f.flow = limb_flow(ctx, balls);
    f
}

/// Lines round a limb, bowed the way its near side turns.
fn limb_flow(ctx: &Ctx, balls: &[(V3, f64)]) -> Vec<Vec<(Point, f64)>> {
    let mut out = vec![];
    let gap = ctx.look.pen * 3.6;
    for w in balls.windows(2) {
        let [(a, ra), (b, rb)] = w else { continue };
        let axis = (*b - *a).unit();
        let long = a.dist(*b) * ctx.cam.scale_at(*a);
        let n = (long / gap.max(0.5)).round().clamp(1.0, 60.0) as usize;
        for s in steps(n) {
            let (c, r) = (a.lerp(*b, s), ra + (rb - ra) * s);
            out.push(round(ctx, c, axis, r));
        }
    }
    out
}

/// The visible half of a ring of radius `r` round `axis`, with the light along it.
fn round(ctx: &Ctx, c: V3, axis: V3, r: f64) -> Vec<(Point, f64)> {
    let to = ctx.cam.view_dir(c);
    let front = (to - axis * to.dot(axis)).unit_or(UP);
    let side = axis.cross(front);
    steps(20)
        .filter_map(|s| {
            let (sn, cs) = ((s - 0.5) * std::f64::consts::PI * 0.94).sin_cos();
            let n = front * cs + side * sn;
            let p = c + n * r;
            Some((ctx.cam.see(p)?.at, 0.10 + ctx.lit(p, n, 0.0)))
        })
        .collect()
}

pub fn ball(ctx: &Ctx, key: &str, name: &str, c: V3, r: f64, color: Color) -> Form {
    let seen = ball_at(ctx, c, r);
    let mut f = rounded(ctx, Form::new(key, name, curve::round_hull(&[seen]), color, 0.8).far(ctx.far(c)), c, seen.1).edged(away(ctx), 1.0);
    let gap = (seen.1 * 2.0 / (ctx.look.pen * 3.6).max(0.5)).clamp(3.0, 60.0) as usize;
    for s in steps(gap).skip(1).take(gap.saturating_sub(1)) {
        let y = r * (2.0 * s - 1.0);
        f.flow.push(round(ctx, c + UP * y, UP, (r * r - y * y).max(0.0).sqrt()));
    }
    f
}

/// A flat-sided block: where its middle is, how it is turned, and how large. `round` is the radius
/// of its edges (cm).
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub mid: V3,
    /// Its own right, up and front.
    pub axes: [V3; 3],
    /// Half sizes along them.
    pub half: V3,
    pub round: f64,
    /// Width of the top (right and front) as a share of the foot's: under 1 tapers up.
    pub taper: f64,
}

impl Block {
    pub fn upright(mid: V3, half: V3, turn: f64, round: f64) -> Self {
        Self { mid, axes: [RIGHT.turned(UP, turn), UP, v3(0.0, 0.0, 1.0).turned(UP, turn)], half, round, taper: 1.0 }
    }
    /// The point at `(x, y, z)`, each −1..1 from side to side.
    pub fn at(&self, x: f64, y: f64, z: f64) -> V3 {
        let [r, u, f] = self.axes;
        let k = 1.0 + (self.taper - 1.0) * (y + 1.0) * 0.5;
        self.mid + r * (x * self.half.x * k) + u * (y * self.half.y) + f * (z * self.half.z * k)
    }
    pub fn corners(&self) -> Vec<V3> {
        let mut v = vec![];
        for y in [-1.0, 1.0] {
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                v.push(self.at(x, y, z));
            }
        }
        v
    }
    /// Whether the side whose outward direction is axis `i` (times `sign`) is seen.
    pub fn sees(&self, ctx: &Ctx, i: usize, sign: f64) -> bool {
        let n = self.axes.get(i).copied().unwrap_or(UP) * sign;
        let h = [self.half.x, self.half.y, self.half.z];
        let c = self.mid + n * h.get(i).copied().unwrap_or(0.0);
        n.dot(ctx.cam.view_dir(c)) > 0.01
    }
    pub fn outline(&self, ctx: &Ctx) -> PathData {
        let r = self.round.max(0.05).min(self.half.x.min(self.half.y).min(self.half.z));
        let inner = Self { half: v3(self.half.x - r, self.half.y - r, self.half.z - r), ..*self };
        let balls: Vec<(Point, f64)> = inner.corners().iter().map(|c| ball_at(ctx, *c, r)).collect();
        curve::round_hull(&balls)
    }
}

/// A block as a form: its broadest visible side is the ordinary tone, the others are shapes on it.
pub fn block(ctx: &Ctx, key: &str, name: &str, b: &Block, color: Color) -> Form {
    let outline = b.outline(ctx);
    let far = ctx.far(b.mid);
    // Sides: (axis, sign, corners).
    type Side = (usize, f64, [(f64, f64, f64); 4]);
    let sides: [Side; 6] = [
        (2, 1.0, [(-1.0, -1.0, 1.0), (1.0, -1.0, 1.0), (1.0, 1.0, 1.0), (-1.0, 1.0, 1.0)]),
        (2, -1.0, [(-1.0, -1.0, -1.0), (1.0, -1.0, -1.0), (1.0, 1.0, -1.0), (-1.0, 1.0, -1.0)]),
        (0, 1.0, [(1.0, -1.0, -1.0), (1.0, -1.0, 1.0), (1.0, 1.0, 1.0), (1.0, 1.0, -1.0)]),
        (0, -1.0, [(-1.0, -1.0, -1.0), (-1.0, -1.0, 1.0), (-1.0, 1.0, 1.0), (-1.0, 1.0, -1.0)]),
        (1, 1.0, [(-1.0, 1.0, -1.0), (1.0, 1.0, -1.0), (1.0, 1.0, 1.0), (-1.0, 1.0, 1.0)]),
        (1, -1.0, [(-1.0, -1.0, -1.0), (1.0, -1.0, -1.0), (1.0, -1.0, 1.0), (-1.0, -1.0, 1.0)]),
    ];
    let mut seen: Vec<(f64, f64, PathData, Vec<Point>, V3)> = vec![];
    for (i, sign, c) in sides {
        if !b.sees(ctx, i, sign) {
            continue;
        }
        let pts: Vec<V3> = c.iter().map(|(x, y, z)| b.at(*x, *y, *z)).collect();
        let page = ctx.seen(&pts);
        let n = b.axes.get(i).copied().unwrap_or(UP) * sign;
        let mid = pts.iter().fold(V3::default(), |a, p| a + *p) * 0.25;
        let lit = 0.10 + ctx.lit(mid, n, 0.0) * 0.92;
        let shape = curve::polygon(&page);
        seen.push((crate::paint::area(&shape), lit, shape, page, n));
    }
    seen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let base = seen.first().map_or(0.5, |s| s.1);
    let mut f = Form::new(key, name, outline.clone(), color, base).far(far);
    const KEYS: [(&str, &str); 2] = [("side1", "side"), ("side2", "side")];
    for (s, (k, n)) in seen.iter().skip(1).zip(KEYS) {
        f = f.shade(k, n, within(&grown(&s.2, ctx, b), &minus(&outline, &others(&seen, &s.2))), s.1, true);
    }
    for s in &seen {
        if s.1 < 0.45 {
            f.flow.extend(across(&s.3, ctx.look.pen * 3.8, s.1));
        }
    }
    f.edged(away(ctx), 1.0)
}

/// The other visible sides, so that a side grown over the rounded edge doesn't cover them.
fn others(seen: &[(f64, f64, PathData, Vec<Point>, V3)], this: &PathData) -> PathData {
    crate::paint::union(&seen.iter().filter(|s| s.2 != *this).map(|s| s.2.clone()).collect::<Vec<_>>())
}

/// A side carried outward so it reaches the block's rounded outline.
fn grown(side: &PathData, ctx: &Ctx, b: &Block) -> PathData {
    let by = b.round * ctx.cam.scale_at(b.mid) * 1.2 + 0.5;
    vansoncraft_pathops::offset_path(side, by, vansoncraft_pathops::Join::Miter, 3.0)
}

/// Parallel lines over a four-sided face, along its shorter way.
fn across(quad: &[Point], gap: f64, lit: f64) -> Vec<Vec<(Point, f64)>> {
    let [a, b, c, d] = quad else { return vec![] };
    let (w, h) = (a.distance(*b), a.distance(*d));
    let (p, q, r, s, len) = if w > h { (a, b, d, c, w) } else { (a, d, b, c, h) };
    let n = (len / gap.max(0.5)).round().clamp(2.0, 90.0) as usize;
    steps(n)
        .skip(1)
        .take(n.saturating_sub(1))
        .map(|t| {
            let (x, y) = (p.lerp(*q, t), r.lerp(*s, (t + 0.03).min(1.0)));
            steps(6).map(|u| (x.lerp(y, 0.03 + 0.94 * u), lit)).collect()
        })
        .collect()
}

/// A flat sheet through points in space, lit by its own direction.
pub fn sheet(ctx: &Ctx, key: &str, name: &str, pts: &[V3], normal: V3, color: Color, through: f64) -> Form {
    let mid = pts.iter().fold(V3::default(), |a, p| a + *p) * (1.0 / pts.len().max(1) as f64);
    let n = if normal.dot(ctx.cam.view_dir(mid)) < 0.0 { -normal } else { normal };
    let lit = 0.12 + ctx.lit(mid, n, through) * 0.92;
    let page = ctx.cam.polygon(pts);
    let mut f = Form::new(key, name, curve::polygon(&page), color, lit).far(ctx.far(mid));
    if let (Some(a), true) = (page.first().copied(), page.len() > 2) {
        let mut closed = page.clone();
        closed.push(a);
        for w in closed.windows(2) {
            f.edges.push(Edge { pts: w.to_vec(), weight: 0.8 });
        }
    }
    if lit < 0.45 && page.len() == 4 {
        f.flow = across(&page, ctx.look.pen * 3.8, lit);
    }
    f
}

/// A ring in space as it appears.
pub fn circle(ctx: &Ctx, c: V3, axis: V3, r: f64) -> PathData {
    let (u, v) = axis.basis();
    curve::ring(
        &ctx.seen(
            &(0..32)
                .map(|i| {
                    let (s, k) = (TAU * f64::from(i) / 32.0).sin_cos();
                    c + u * (k * r) + v * (s * r)
                })
                .collect::<Vec<_>>(),
        ),
    )
}
