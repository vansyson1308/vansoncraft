//! A turned vessel: one profile spun round an upright axis. Rim, neck, shoulder, body and foot all
//! come from that profile, so changing it changes the ellipses, the silhouette, the shade, the
//! glaze line and the hatching together.

use vansoncraft_geom::{PathData, Point};

use crate::chance::Drift;
use crate::compile::{Ctx, Out};
use crate::curve::{self, ease, steps};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit, within};
use crate::scene::Thing;
use crate::space::{UP, V3, v3};
use crate::tone;

/// Profile: `(height 0..1, radius as a share of the widest)`.
fn profile(t: &Thing) -> Vec<(f64, f64)> {
    let own = t.pairs("profile");
    if own.len() > 1 {
        let mut p = own;
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
        let top = p.iter().map(|q| q.1).fold(0.05, f64::max);
        return p.into_iter().map(|(h, r)| (h, (r / top).max(0.02))).collect();
    }
    let n = |k: &str, d: f64| t.or(k, d);
    match t.word("form") {
        "round" => {
            let s = n("shoulder", 0.46);
            let (neck, lip) = (n("neck", 0.42), n("lip", 0.50));
            vec![
                (0.0, n("foot", 0.42)),
                (0.03, n("foot", 0.42) + 0.03),
                (s * 0.45, 0.82),
                (s, 1.0),
                (s + (0.86 - s) * 0.55, 0.86),
                (0.86, neck * 1.06),
                (0.93, neck),
                (1.0, lip),
            ]
        }
        "bottle" => {
            let s = n("shoulder", 0.34);
            let (neck, lip) = (n("neck", 0.24), n("lip", 0.33));
            vec![
                (0.0, n("foot", 0.62)),
                (0.025, n("foot", 0.62) + 0.03),
                (s, 1.0),
                (s + 0.16, 0.82),
                (s + 0.29, neck * 1.45),
                (s + 0.42, neck),
                (0.93, neck * 0.98),
                (1.0, lip),
            ]
        }
        "tall" => {
            let s = n("shoulder", 0.74);
            vec![
                (0.0, n("foot", 0.58)),
                (0.02, n("foot", 0.58) + 0.02),
                (s * 0.5, 0.82),
                (s, 1.0),
                (0.9, n("neck", 0.74) + 0.05),
                (0.955, n("neck", 0.74)),
                (1.0, n("lip", 0.82)),
            ]
        }
        "bowl" => {
            let f = n("foot", 0.36);
            vec![(0.0, f), (0.09, f * 0.94), (0.14, f * 1.05), (0.42, 0.78), (0.75, 0.95), (1.0, n("lip", 1.0))]
        }
        "cup" => vec![(0.0, n("foot", 0.70)), (0.04, n("foot", 0.70) + 0.03), (0.4, 0.90), (0.75, 0.97), (1.0, n("lip", 1.0))],
        _ => {
            let s = n("shoulder", 0.64);
            let (neck, lip) = (n("neck", 0.36), n("lip", 0.47));
            vec![
                (0.0, n("foot", 0.46)),
                (0.028, n("foot", 0.46) + 0.025),
                (s * 0.45, 0.76),
                (s, 1.0),
                (s + (0.87 - s) * 0.6, 0.80),
                (0.87, neck * 1.07),
                (0.935, neck),
                (1.0, lip),
            ]
        }
    }
}

/// How wide a form is for its height when nobody says.
fn slenderness(t: &Thing) -> f64 {
    match t.word("form") {
        "round" => 0.92,
        "bottle" => 0.52,
        "tall" => 0.42,
        "bowl" => 2.0,
        "cup" => 0.95,
        _ => 0.68,
    }
}

/// The vessel in its own terms: heights in cm from the foot, radii in cm.
#[derive(Clone, Debug)]
pub struct Vessel {
    pub height: f64,
    pub widest: f64,
    profile: Vec<(f64, f64)>,
}

impl Vessel {
    pub fn new(t: &Thing) -> Self {
        let height = t.num("height");
        let widest = t.or("width", height * slenderness(t)) * 0.5;
        Self { height, widest, profile: profile(t) }
    }
    pub fn radius(&self, h: f64) -> f64 {
        // A little smoothing over the profile's points: a turned pot has no sudden change of curve.
        let t = h / self.height;
        let e = 0.022_f64.min(t.clamp(0.0, 1.0)).min((1.0 - t).max(0.0));
        let r = |t: f64| curve::through(&self.profile, t);
        self.widest * (r(t - e) + 2.0 * r(t) + r(t + e)) * 0.25
    }
    fn slope(&self, h: f64) -> f64 {
        let e = self.height * 0.004;
        let (a, b) = ((h - e).max(0.0), (h + e).min(self.height));
        (self.radius(b) - self.radius(a)) / (b - a).max(1e-9)
    }
    pub fn mouth(&self) -> f64 {
        self.radius(self.height) - self.wall()
    }
    fn wall(&self) -> f64 {
        (self.widest * 0.045).clamp(0.15, 0.6)
    }
}

/// A ring of the vessel as it appears: an ellipse.
#[derive(Clone, Copy)]
struct Ring {
    c: Point,
    a: f64,
    b: f64,
}

impl Ring {
    fn at(&self, phi: f64) -> Point {
        Point::new(self.c.x + self.a * phi.sin(), self.c.y + self.b * phi.cos())
    }
    fn arc(&self, from: f64, to: f64, n: usize) -> Vec<Point> {
        steps(n).map(|t| self.at(from + (to - from) * t)).collect()
    }
}

/// The vessel as seen: rings, where its surface turns away, and the light on it.
pub struct Turned<'a> {
    ctx: &'a Ctx<'a>,
    pub v: Vessel,
    base: V3,
    toward: V3,
    right: V3,
    /// Distance and height of the eye from the axis' foot.
    eye: (f64, f64),
}

const ROWS: usize = 72;

impl<'a> Turned<'a> {
    pub fn new(ctx: &'a Ctx<'a>, t: &Thing) -> Self {
        let base = ctx.at(&t.id).at;
        let to = ctx.cam.view_dir(base);
        let toward = v3(to.x, 0.0, to.z).unit_or(ctx.cam.toward());
        let e = ctx.cam.eye - base;
        Self { ctx, v: Vessel::new(t), base, toward, right: UP.cross(toward).unit(), eye: (e.x.hypot(e.z).max(1.0), e.y) }
    }
    fn ring_r(&self, h: f64, r: f64) -> Ring {
        let s = self.ctx.cam.see(self.base + UP * h);
        let (c, k) = s.map_or((Point::ZERO, 0.0), |s| (s.at, s.scale));
        let drop = self.eye.1 - h;
        Ring { c, a: r * k, b: r * k * drop / self.eye.0.hypot(drop) }
    }
    fn ring(&self, h: f64) -> Ring {
        self.ring_r(h, self.v.radius(h))
    }
    /// Half the visible angle at `h` (0: nothing, π: all round).
    fn turn_away(&self, h: f64) -> f64 {
        let c = (self.v.radius(h) + self.v.slope(h) * (self.eye.1 - h)) / self.eye.0;
        c.clamp(-1.0, 1.0).acos()
    }
    fn normal(&self, h: f64, phi: f64) -> V3 {
        (self.toward * phi.cos() + self.right * phi.sin() + UP * -self.v.slope(h)).unit()
    }
    fn lit(&self, h: f64, phi: f64) -> f64 {
        let r = self.v.radius(h);
        let p = self.base + UP * h + (self.toward * phi.cos() + self.right * phi.sin()) * r;
        self.ctx.lit(p, self.normal(h, phi), 0.0)
    }
    /// The rows from foot to rim, closer together where the profile bends.
    fn rows(&self) -> impl Iterator<Item = f64> + '_ {
        steps(ROWS).map(|t| t * self.v.height)
    }
    /// Half the width of the silhouette at a level of the page: the widest of all rings there.
    fn half_at(&self, rings: &[Ring], y: f64) -> f64 {
        rings
            .iter()
            .map(|r| {
                if r.b.abs() < 1e-6 {
                    0.0
                } else {
                    let q = (y - r.c.y) / r.b;
                    if q.abs() < 1.0 { r.a * (1.0 - q * q).sqrt() } else { 0.0 }
                }
            })
            .fold(0.0, f64::max)
    }
    /// Left side, bottom, right side and rim of the silhouette.
    fn sides(&self) -> (Vec<Point>, Vec<Point>) {
        let rings: Vec<Ring> = steps(ROWS * 2).map(|t| self.ring(t * self.v.height)).collect();
        let (top, foot) = (self.ring(self.v.height), self.ring(0.0));
        let x = foot.c.x;
        // Down to the level of the foot's widest line; the foot's front arc closes it.
        let right: Vec<Point> = steps(ROWS)
            .map(|t| {
                let y = top.c.y + (foot.c.y - top.c.y) * t;
                Point::new(x + self.half_at(&rings, y), y)
            })
            .collect();
        let left = right.iter().map(|p| Point::new(2.0 * x - p.x, p.y)).collect();
        (left, right)
    }
    fn outline(&self) -> PathData {
        use std::f64::consts::PI;
        let (left, right) = self.sides();
        let (top, foot) = (self.ring(self.v.height), self.ring(0.0));
        let up: Vec<Point> = left.into_iter().rev().collect();
        // Rim over the back when seen from above, over the front when seen from below.
        let rim = if top.b >= 0.0 { top.arc(-PI / 2.0, -PI * 1.5, 24) } else { top.arc(-PI / 2.0, PI / 2.0, 24) };
        let base = if foot.b >= 0.0 { foot.arc(PI / 2.0, -PI / 2.0, 24) } else { foot.arc(PI / 2.0, PI * 1.5, 24) };
        curve::outline(&[rim, right, base, up])
    }
    /// Where less than `level` of the key light arrives, on both sides of the lit part.
    fn shade(&self, level: f64, body: &PathData) -> PathData {
        let mut parts = vec![];
        for side in [1.0, -1.0] {
            let mut inner = vec![];
            let mut outer = vec![];
            let mut ends = vec![];
            for h in self.rows() {
                let away = self.turn_away(h);
                let ring = self.ring(h);
                // Walk in from the edge while it is dark, then close in on the place where it turns.
                let mut phi = away;
                let mut dark = away;
                for k in 0..=40 {
                    let a = away * (1.0 - 2.0 * f64::from(k) / 40.0);
                    phi = a;
                    if self.lit(h, a * side) >= level {
                        break;
                    }
                    dark = a;
                }
                if self.lit(h, phi * side) >= level {
                    for _ in 0..12 {
                        let m = (phi + dark) * 0.5;
                        if self.lit(h, m * side) >= level { phi = m } else { dark = m }
                    }
                }
                inner.push(ring.at(phi * side));
                ends.push((phi, away));
                let e = ring.at(away * side);
                outer.push(Point::new(e.x + side * ring.a * 0.12, e.y + ring.b * 0.1));
            }
            // Closed along the foot, whose curve the shade follows.
            let close = |h: f64, e: Option<&(f64, f64)>, grow: f64| -> Vec<Point> {
                let Some((phi, away)) = e else { return vec![] };
                let mut r = self.ring(h);
                r.b += r.b.signum() * grow;
                r.arc(phi * side, away * side, 12)
            };
            let foot = close(0.0, ends.first(), 1.5);
            outer.reverse();
            if let (Some(a), Some(b)) = (inner.first_mut(), foot.first()) {
                *a = *b;
            }
            let mut foot = foot;
            foot.reverse();
            parts.push(within(&curve::outline(&[inner, outer, foot]), body));
        }
        crate::paint::union(&parts)
    }
    /// A patch of the surface between two heights and two angles, as it bends round the form.
    fn patch(&self, h: (f64, f64), phi: (f64, f64), body: &PathData) -> PathData {
        let row = |h: f64| -> Vec<Point> { steps(10).map(|t| self.ring(h).at(phi.0 + (phi.1 - phi.0) * t)).collect() };
        let col = |p: f64| -> Vec<Point> {
            steps(10)
                .map(|t| {
                    let y = h.0 + (h.1 - h.0) * t;
                    self.ring(y).at(p)
                })
                .collect()
        };
        let mut back = row(h.1);
        back.reverse();
        let mut down = col(phi.0);
        down.reverse();
        within(&curve::outline(&[row(h.0), col(phi.1), back, down]), body)
    }
    /// Lines round the form for hatching: cross-contours, each point with its light.
    fn flow(&self, every: f64) -> Vec<Vec<(Point, f64)>> {
        let n = (self.v.height * self.ctx.cam.scale_at(self.base) / every.max(1.0)).round().clamp(4.0, 120.0) as usize;
        steps(n)
            .skip(1)
            .map(|t| {
                let h = t * self.v.height * 0.985;
                let (w, ring) = (self.turn_away(h) * 0.97, self.ring(h));
                steps(36)
                    .map(|s| {
                        let phi = w * (2.0 * s - 1.0);
                        (ring.at(phi), self.lit(h, phi))
                    })
                    .collect()
            })
            .collect()
    }
}

const LEVELS: [(&str, &str, f64, f64); 4] =
    [("half", "half-tone", 0.62, 0.46), ("shade", "shade", 0.34, 0.20), ("core", "core shade", 0.12, 0.05), ("deep", "deep shade", 0.01, 0.0)];

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let v = Turned::new(ctx, t);
    let p = ctx.painter();
    let body = v.outline();
    let depth = depth(ctx, t);
    let mut unit = Unit::new(t.id.clone(), title(t), Plane::Subject, depth);
    let far = ctx.far(v.base);
    let clay = ctx.role(t, "clay", "vessel");
    let glaze = ctx.role(t, "color", "glaze");
    let share = t.or(
        "glaze",
        match t.word("material") {
            "porcelain" => 1.0,
            "earthenware" => 0.0,
            _ => 0.74,
        },
    );
    let shaded = |key: &str, name: &str, area: &PathData, color| {
        let mut f = Form::new(key, name, area.clone(), color, 0.86).far(far);
        for (k, n, below, lit) in LEVELS {
            f = f.shade(k, n, within(&v.shade(below, &body), area), lit, k == "shade");
        }
        f
    };
    // The body: bare clay, then the glaze over it.
    let spacing = ctx.look.pen * 3.4;
    if share < 0.995 {
        let mut f = shaded("clay", "Clay", &body, clay);
        if share < 0.02 {
            f.flow = v.flow(spacing);
        }
        p.form(&mut unit, &f);
    }
    if share > 0.02 {
        let area = if share > 0.995 { body.clone() } else { within(&glazed(ctx, t, &v, share), &body) };
        let mut f = shaded("glaze", "Glaze", &area, glaze);
        f.flow = v.flow(spacing);
        p.form(&mut unit, &f);
        if ctx.narrative() && share < 0.995 && ctx.shows(0.45) {
            pooled(ctx, t, &v, share, glaze, &mut unit);
        }
    }
    bounce(ctx, &v, &body, share, (glaze, clay), &mut unit);
    rings(ctx, t, &v, share, &mut unit);
    highlight(ctx, t, &v, &body, share, &mut unit);
    mouth(ctx, &v, if share > 0.02 { glaze } else { clay }, clay, &mut unit);
    contour(ctx, &v, glaze, &mut unit);
    if ctx.scene.things.iter().any(|b| b.kind.id == "bouquet") {
        neck(ctx, t, &v, if share > 0.02 { glaze } else { clay }, depth, out);
    }
    contact(ctx, t, &v, out);
    guides(t, &v, out);
    let steps_up: Vec<(V3, f64)> = steps(7).map(|s| (v.base + UP * (s * v.v.height), v.v.radius(s * v.v.height))).collect();
    let shadow: Vec<Vec<V3>> = steps_up
        .iter()
        .map(|(c, r)| {
            (0..20)
                .map(|i| {
                    let (s, k) = (std::f64::consts::TAU * f64::from(i) / 20.0).sin_cos();
                    *c + v3(s * r, 0.0, k * r)
                })
                .collect()
        })
        .collect();
    for w in shadow.windows(2) {
        ctx.cast(out, &t.id, &w.concat());
    }
    out.units.push(unit);
}

fn title(t: &Thing) -> String {
    match t.word("form") {
        "bowl" => "Bowl".into(),
        "cup" => "Cup".into(),
        "bottle" => "Bottle".into(),
        _ => "Vase".into(),
    }
}

/// What the lit table throws back up: the far side of the form is never its darkest at the edge.
fn bounce(ctx: &Ctx, v: &Turned, body: &PathData, share: f64, (glaze, clay): (vansoncraft_color::Color, vansoncraft_color::Color), unit: &mut Unit) {
    if !ctx.narrative() || ctx.light.contrast() < 0.8 {
        return;
    }
    let p = ctx.painter();
    let a = crate::solid::away(ctx);
    let w = v.ring(v.v.height * 0.5).a * 0.17;
    let dx = -a.x.signum() * w;
    let rim = crate::paint::minus(body, &crate::paint::shifted(body, dx, -w * 0.35));
    let line = v.ring(v.v.height * (1.0 - share)).c.y;
    let (top, foot) = (v.ring(v.v.height * 0.74).c.y, v.ring(0.0).c.y + w * 2.0);
    let x = v.ring(0.0).c.x;
    let band = |y0: f64, y1: f64| {
        curve::polygon(&[Point::new(x, y0), Point::new(x - dx.signum() * 1e4, y0), Point::new(x - dx.signum() * 1e4, y1), Point::new(x, y1)])
    };
    let warm = p.tone(ctx.palette.role("ground"), 0.9, 1.1, 0.0);
    for (key, y0, y1, c) in [("bounceGlaze", top, line.min(foot), glaze), ("bounceClay", line.max(top), foot, clay)] {
        if y1 > y0 {
            unit.add(
                key,
                "Light thrown back by the table",
                Role::Tone,
                within(&rim, &band(y0, y1)),
                Fill::Linear {
                    from: Point::new(x, y0),
                    to: Point::new(x, foot),
                    stops: vec![
                        (0.0, tone::mix(p.tone(c, 0.12, 1.0, 0.0), warm, 0.30), if key == "bounceGlaze" { 0.0 } else { 0.8 }),
                        (0.6, tone::mix(p.tone(c, 0.12, 1.0, 0.0), warm, 0.36), 0.8),
                        (1.0, tone::mix(p.tone(c, 0.10, 1.0, 0.0), warm, 0.30), 0.6),
                    ],
                },
            );
        }
    }
}

/// The lower edge of the glaze at angle `phi`: it was dipped, so it is nearly level, and ran a
/// little before it set.
fn glaze_line(ctx: &Ctx, t: &Thing, v: &Turned, share: f64, phi: f64) -> f64 {
    let d = Drift::new(ctx.scene.seed, &format!("{}/glaze", t.id));
    let run = (d.at(phi * 1.7 + 4.0) - 0.25).max(0.0).powf(1.4) * 0.11 + d.at(phi * 0.6) * 0.018;
    v.v.height * (1.0 - share - run * ctx.look.organic.min(1.0) * 1.5).clamp(0.03, 0.98)
}

fn glazed(ctx: &Ctx, t: &Thing, v: &Turned, share: f64) -> PathData {
    let line: Vec<Point> = steps(64)
        .map(|s| {
            let phi = std::f64::consts::FRAC_PI_2 * 1.08 * (2.0 * s - 1.0);
            let h = glaze_line(ctx, t, v, share, phi);
            let e = v.ring(h).at(phi);
            Point::new(e.x + (2.0 * s - 1.0).powi(9) * v.ring(h).a * 0.1, e.y)
        })
        .collect();
    let (Some(a), Some(b)) = (line.first().copied(), line.last().copied()) else { return PathData::default() };
    let wide = v.ring(v.v.height * 0.5).a.max(v.v.widest * ctx.cam.scale_at(v.base)) * 1.5;
    let top = v.ring(v.v.height);
    let y = top.c.y - top.b.abs() - 4.0;
    let x = top.c.x;
    curve::outline(&[
        line,
        vec![b, Point::new(x + wide, b.y)],
        vec![Point::new(x + wide, b.y), Point::new(x + wide, y)],
        vec![Point::new(x + wide, y), Point::new(x - wide, y)],
        vec![Point::new(x - wide, y), Point::new(x - wide, a.y)],
        vec![Point::new(x - wide, a.y), a],
    ])
}

/// Glaze gathers in a thicker, darker line at its lower edge.
fn pooled(ctx: &Ctx, t: &Thing, v: &Turned, share: f64, glaze: vansoncraft_color::Color, unit: &mut Unit) {
    let w = v.turn_away(v.v.height * (1.0 - share));
    let pts: Vec<Point> = steps(48)
        .map(|s| {
            let phi = w * 0.985 * (2.0 * s - 1.0);
            let h = glaze_line(ctx, t, v, share, phi);
            v.ring(h).at(phi)
        })
        .collect();
    let c = tone::shift(ctx.light.on(glaze, 0.25, 0.9), -0.10, 1.1, 0.0);
    unit.line("pool", "Pooled glaze", Role::Detail, &pts, c, ctx.look.pen * 1.3, &[(0.0, 0.3), (0.3, 1.0), (0.55, 0.5), (0.8, 1.2), (1.0, 0.4)]);
}

fn rings(ctx: &Ctx, t: &Thing, v: &Turned, share: f64, unit: &mut Unit) {
    let amount = t.num("rings");
    if amount < 0.02 || ctx.look.family == Family::Minimal {
        return;
    }
    let d = Drift::new(ctx.scene.seed, &format!("{}/rings", t.id));
    let n = (3.0 + amount * 7.0) as usize;
    for i in 0..n {
        if !ctx.shows(0.35 + 0.6 * i as f64 / n as f64) {
            break;
        }
        // Spread up the body in an order that stays put as the number changes.
        let k = (i as f64 * 0.618_034 + 0.21).fract();
        let h = v.v.height * (0.07 + 0.72 * k);
        let w = v.turn_away(h);
        let (a, b) = (-w * (0.92 - 0.35 * (d.at(k * 9.0) + 1.0) * 0.5), w * (0.95 - 0.55 * (d.at(k * 7.0 + 3.0) + 1.0) * 0.5));
        let ring = v.ring(h);
        let on_clay = h < v.v.height * (1.0 - share);
        let base = if on_clay { ctx.role(t, "clay", "vessel") } else { ctx.role(t, "color", "glaze") };
        let mid = v.lit(h, (a + b) * 0.5);
        let c = if ctx.look.family == Family::Ink {
            ctx.painter().pen_color(base, 1.0, 0.0)
        } else {
            tone::shift(ctx.light.on(base, mid * 0.75, 0.95), -0.035, 1.0, 0.0)
        };
        let w = ctx.look.pen * if ctx.look.family == Family::Ink { 0.35 } else { 0.8 };
        unit.line(
            format!("ring{}", i + 1),
            "Throwing ring",
            Role::Detail,
            &ring.arc(a, b, 24),
            c,
            w,
            &[(0.0, 0.05), (0.35, 1.0), (0.7, 0.55), (1.0, 0.05)],
        );
    }
}

/// Glazed clay mirrors the window (or a soft light): one or two panes bent round the form, where
/// the surface faces half-way between the light and the eye.
fn highlight(ctx: &Ctx, t: &Thing, v: &Turned, body: &PathData, share: f64, unit: &mut Unit) {
    if ctx.look.family == Family::Ink || share < 0.05 {
        return;
    }
    let side = ctx.light.dir.dot(v.right);
    let front = ctx.light.dir.dot(v.toward);
    let phi = side.atan2(front) * 0.52;
    let (vs, h) = (v.v.height, v.v.height);
    // The highest place whose surface looks up at the light.
    let half = (ctx.light.dir + ctx.cam.view_dir(v.base)).unit();
    let best = steps(60)
        .skip(6)
        .take(50)
        .map(|s| s * vs)
        .filter(|y| *y > h * (1.0 - share))
        .max_by(|a, b| v.normal(*a, phi).dot(half).total_cmp(&v.normal(*b, phi).dot(half)));
    let Some(best) = best else { return };
    let away = v.turn_away(best);
    let phi = crate::space::between(phi, -away * 0.74, away * 0.74);
    if v.ctx.sun_at(v.base + UP * best) < 0.5 && ctx.light.contrast() > 1.0 {
        return;
    }
    let c = tone::mix(ctx.light.on(ctx.role(t, "color", "glaze"), 1.1, 1.2), ctx.light.key_color(), 0.72);
    let (dh, dp) = (h * 0.135, 0.17);
    let strength = if t.word("material") == "earthenware" { 0.35 } else { 0.92 };
    let mut add = |key: &str, a: (f64, f64), b: (f64, f64), o: f64| {
        let shape = v.patch(a, b, body);
        if let Some(p) = unit.add(key, "Window reflected in the glaze", Role::Tone, shape, Fill::Flat(c)) {
            p.opacity = o * strength;
        }
    };
    let top = (best + dh * 0.5).min(h * 0.86);
    if ctx.minimal() {
        add("light1", (top - dh, top), (phi - dp, phi + dp), 0.8);
        return;
    }
    add("light1", (top - dh * 0.46, top), (phi - dp, phi - 0.018), 1.0);
    add("light2", (top - dh * 0.46, top), (phi + 0.022, phi + dp * 0.8), 0.9);
    add("light3", (top - dh * 1.25, top - dh * 0.54), (phi - dp * 1.04, phi - 0.018), 0.8);
    add("light4", (top - dh * 1.12, top - dh * 0.54), (phi + 0.022, phi + dp * 0.74), 0.62);
}

/// The rim's thickness and the dark inside, with a little light on the far inner wall.
fn mouth(ctx: &Ctx, v: &Turned, outer: vansoncraft_color::Color, clay: vansoncraft_color::Color, unit: &mut Unit) {
    use std::f64::consts::{PI, TAU};
    let h = v.v.height;
    let rim = v.ring(h);
    if rim.b <= 0.2 {
        return;
    }
    let p = ctx.painter();
    let whole = |r: &Ring| curve::ring(&r.arc(0.0, TAU * 47.0 / 48.0, 47));
    let far = ctx.far(v.base);
    let lip = tone::mix(outer, clay, 0.55);
    let top_lit = ctx.lit(v.base + UP * h, UP, 0.0);
    unit.add("rim", "Rim", Role::Mass, whole(&rim), Fill::Flat(p.tone(lip, 0.25 + top_lit, 1.0, far)));
    let inner = v.ring_r(h - v.v.wall() * 0.4, v.v.mouth());
    let dark = whole(&inner);
    unit.add(
        "inside",
        "Inside of the neck",
        Role::Mass,
        dark.clone(),
        Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.ink } else { p.tone(outer, 0.0, 0.32, far) }),
    );
    // The wall across from the light catches some of it.
    let across = (-ctx.light.dir.dot(v.right)).atan2(-ctx.light.dir.dot(v.toward));
    if ctx.look.family != Family::Ink && across.cos() < 0.4 {
        let deep = v.ring_r(h - v.v.mouth() * 0.55, v.v.radius(h * 0.95) - v.v.wall());
        let a = across - 0.95;
        let b = across + 0.95;
        let mut low = deep.arc(a, b, 20);
        low.reverse();
        let wall = within(&curve::outline(&[inner.arc(a, b, 20), low]), &dark);
        unit.add("innerWall", "Lit inner wall", Role::Tone, wall, Fill::Flat(p.tone(outer, 0.32, 0.6, far)));
    }
    if ctx.look.family == Family::Narrative {
        // The lip's bright edge on the side of the light.
        let l = ctx.light.dir.dot(v.right).atan2(ctx.light.dir.dot(v.toward));
        let mid = v.ring_r(h, (v.v.radius(h) + v.v.mouth()) * 0.5);
        unit.line(
            "rimLight",
            "Light on the rim",
            Role::Detail,
            &mid.arc(l - 1.0, l + 0.9, 20),
            p.tone(lip, 1.05, 1.2, far),
            ctx.look.pen * 0.8,
            &[(0.0, 0.1), (0.5, 1.0), (1.0, 0.1)],
        );
    }
    let c = p.pen_color(outer, 1.0, far);
    if ctx.look.line * (0.4 + ctx.look.line) > 0.35 {
        p.pen(unit, "rimLine", "Rim line", &rim.arc(PI * 0.75, PI * 0.75 - TAU * 0.96, 60), c, ctx.look.pen * 0.9);
        p.pen(unit, "innerLine", "Inner rim line", &inner.arc(-PI * 0.7, PI * 0.55, 40), c, ctx.look.pen * 0.55);
    }
}

/// Contour: strong on the shaded side and under the foot, thinner and broken towards the light.
fn contour(ctx: &Ctx, v: &Turned, glaze: vansoncraft_color::Color, unit: &mut Unit) {
    let line = ctx.look.line;
    if line < 0.02 {
        return;
    }
    let p = ctx.painter();
    let c = p.pen_color(glaze, 1.0, ctx.far(v.base));
    let (left, right) = v.sides();
    let from_right = ctx.light.dir.dot(v.right) > 0.0;
    let (dark, lit) = if from_right { (left, right) } else { (right, left) };
    let pen = ctx.look.pen;
    p.pen(unit, "contourShade", "Contour, shaded side", &dark, c, pen * (0.55 + 1.1 * line));
    if line > 0.3 {
        // The lit side breaks off under the shoulder, where light swallows the edge.
        let n = lit.len();
        let gap = (n as f64 * (0.36 + 0.10 * (1.0 - line))) as usize;
        let end = (n as f64 * (0.36 + 0.20 * (1.35 - line))) as usize;
        p.pen(unit, "contourLit1", "Contour, lit side", lit.get(..gap.min(n)).unwrap_or(&lit), c, pen * (0.25 + 0.6 * line));
        p.pen(unit, "contourLit2", "Contour, lit side", lit.get(end.min(n)..).unwrap_or(&[]), c, pen * (0.25 + 0.6 * line));
    }
    let foot = v.ring(0.0);
    p.pen(unit, "footLine", "Line under the foot", &foot.arc(1.45, -1.45, 30), c, pen * (0.8 + 1.4 * line));
}

/// Where a vessel comes in the order of things: what stands in it goes by the same measure.
pub fn depth(ctx: &Ctx, t: &Thing) -> f64 {
    ctx.depth(ctx.at(&t.id).at + UP * (t.num("height") * 0.5))
}

/// The dark of the neck closes over the stems: they go down into it, they don't end on it.
fn neck(ctx: &Ctx, t: &Thing, v: &Turned, outer: vansoncraft_color::Color, depth: f64, out: &mut Out) {
    let inner = v.ring_r(v.v.height - v.v.wall() * 0.4, v.v.mouth());
    if inner.b <= 0.2 {
        return;
    }
    let dark = if ctx.look.family == Family::Ink { ctx.look.ink } else { ctx.painter().tone(outer, 0.0, 0.32, ctx.far(v.base)) };
    let (from, to) = (Point::new(inner.c.x, inner.c.y - inner.b * 0.35), Point::new(inner.c.x, inner.c.y + inner.b * 0.80));
    let mut unit = Unit::new(format!("{}.neck", t.id), "Dark of the neck, over the stems", Plane::Subject, depth - 1.05);
    let shape = curve::ring(&inner.arc(0.0, std::f64::consts::TAU * 47.0 / 48.0, 47));
    unit.add("dark", "Dark of the neck", Role::Tone, shape, Fill::Linear { from, to, stops: vec![(0.0, dark, 0.0), (1.0, dark, 1.0)] });
    out.units.push(unit);
}

/// The foot sits: a dark line of contact under it, tightest where it touches.
fn contact(ctx: &Ctx, t: &Thing, v: &Turned, out: &mut Out) {
    let foot = v.ring(0.0);
    let wide = v.ring_r(0.0, v.v.radius(0.0) * 1.10);
    let mut unit = Unit::new(format!("{}.contact", t.id), "Contact shade under the vase", Plane::Shadows, ctx.depth(v.base) - 0.5);
    if ctx.look.family != Family::Minimal && foot.a > 0.0 {
        let c = if ctx.look.family == Family::Ink {
            ctx.look.ink
        } else {
            tone::shift(ctx.light.on(ctx.palette.role("ground"), 0.0, 0.30), -0.04, 1.0, 0.0)
        };
        let shape = Ring { c: Point::new(wide.c.x + ctx.look.pen * 0.8, wide.c.y + ctx.look.pen * 0.5), ..wide };
        unit.add("contact", "Contact shade", Role::Tone, curve::ring(&shape.arc(0.0, std::f64::consts::TAU * 39.0 / 40.0, 39)), Fill::Flat(c));
        out.units.push(unit);
    }
    let rests = ctx.scene.thing(&t.id).and_then(|t| t.said("on")).unwrap_or("the ground");
    out.note(&t.id, "contact", true, format!("its foot, {:.1} cm across, stands flat on {rests}", v.v.radius(0.0) * 2.0));
}

fn guides(t: &Thing, v: &Turned, out: &mut Out) {
    let (a, b) = (v.ring(0.0).c, v.ring(v.v.height).c);
    out.guide(&t.id, curve::open(&[Point::new(a.x, a.y + 14.0), Point::new(b.x, b.y - 14.0)]));
    let widest = v.rows().max_by(|a, b| v.v.radius(*a).total_cmp(&v.v.radius(*b))).unwrap_or(0.0);
    for h in [0.0, v.v.height * 0.22, widest, v.v.height * 0.87, v.v.height * 0.935, v.v.height] {
        out.guide(&t.id, curve::ring(&v.ring(h).arc(0.0, std::f64::consts::TAU * 39.0 / 40.0, 39)));
    }
    out.gesture.push((t.id.clone(), vec![a, b]));
}

/// Where stems leave: the middle of the mouth and its radius.
pub fn opening(ctx: &Ctx, t: &Thing) -> (V3, f64) {
    let v = Vessel::new(t);
    (ctx.at(&t.id).at + UP * (v.height - v.wall() * 0.4), v.mouth())
}

/// How far down the light falls off to the foot; used by the review.
pub fn eased(x: f64) -> f64 {
    ease(0.0, 1.0, x)
}
