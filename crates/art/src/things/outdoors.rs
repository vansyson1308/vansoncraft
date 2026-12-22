//! Out of doors: ground to the horizon, what stands far off, standing water and what it mirrors,
//! rain in depth, and trees that have grown up in the wind.

use vansoncraft_geom::{PathData, Point};

use crate::chance::{Chance, Drift};
use crate::compile::{Ctx, Out};
use crate::curve::{self, steps};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit, area, union, within};
use crate::scene::Thing;
use crate::solid;
use crate::space::{DOWN, UP, V3, v3};
use crate::tone;

/// Far enough to be the horizon.
const FAR: f64 = 60_000.0;

fn horizon(ctx: &Ctx) -> f64 {
    ctx.cam.see(ctx.view.target + ctx.cam.toward() * -FAR + UP * -ctx.view.target.y).map_or(ctx.scene.height * 0.4, |s| s.at.y)
}

/// The ground as it appears, cut to the page: as far as the horizon, or to the foot of a wall.
pub fn ground(ctx: &Ctx) -> PathData {
    if ctx.scene.first("land").is_none() && ctx.scene.first("rain").is_none() {
        let z = super::back(ctx.scene, ctx.placed);
        return within(
            &curve::polygon(&ctx.cam.polygon(&[v3(-3000.0, 0.0, z), v3(3000.0, 0.0, z), v3(3000.0, 0.0, 400.0), v3(-3000.0, 0.0, 400.0)])),
            &ctx.page(),
        );
    }
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let y = crate::space::between(horizon(ctx), -h, h);
    curve::polygon(&[Point::new(0.0, y.max(0.0)), Point::new(w, y.max(0.0)), Point::new(w, h), Point::new(0.0, h)])
}

/// A point on the level ground: `right` and `deep` cm from under the subject, along the picture.
fn floor(ctx: &Ctx, right: f64, deep: f64) -> V3 {
    let t = ctx.view.target;
    let (r, b) = (ctx.cam.right(), -ctx.cam.toward());
    let b = v3(b.x, 0.0, b.z).unit();
    v3(t.x, 0.0, t.z) + v3(r.x, 0.0, r.z).unit() * right + b * deep
}

pub fn land(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let p = ctx.painter();
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let hy = horizon(ctx);
    let ink = ctx.look.family == Family::Ink;
    let haze = ctx.light.haze_color();
    // With the sun nearly down, the upper sky is out of its light already.
    let low = 1.0 - curve::ease(12.0, 24.0, ctx.light.elevation);
    let sky = ctx.light.on(ctx.palette.role("sky"), 0.75 - 0.68 * low, 1.2 - 0.25 * low);
    // Overhead the night has begun: deep blue, through violet, down to the last warm light.
    let sky = tone::mix(sky, vansoncraft_color::Color::rgb8(0x36, 0x40, 0x6e), 0.80 * low);
    let between = tone::mix(tone::mix(sky, haze, 0.42), vansoncraft_color::Color::rgb8(0x9a, 0x6a, 0x8c), 0.55 * low);
    let mut u = Unit::new(format!("{}.sky", t.id), "Sky", Plane::Far, 2e6);
    let fill = match ctx.look.family {
        Family::Ink => Fill::Flat(ctx.look.paper),
        Family::Minimal => Fill::Flat(tone::mix(sky, haze, 0.4)),
        Family::Narrative => Fill::Linear {
            from: Point::new(w * 0.5, 0.0),
            to: Point::new(w * 0.5, hy.max(1.0)),
            stops: vec![(0.0, sky, 1.0), (0.55, between, 1.0), (1.0, tone::mix(sky, haze, 0.92), 1.0)],
        },
    };
    u.add("sky", "Sky", Role::Mass, ctx.page(), fill);
    if ctx.narrative() && ctx.light.dir.dot(ctx.cam.toward()) < -0.05 && ctx.light.elevation < 35.0 && ctx.light.contrast() > 1.0 {
        // Where the light comes from, as near to it as the page goes.
        let from = ctx.view.target + v3(ctx.light.dir.x, 0.0, ctx.light.dir.z).unit() * 1.0e5;
        let x = crate::space::between(ctx.cam.see(from).map_or(w * 0.5, |s| s.at.x), w * 0.06, w * 0.94);
        let c = ctx.light.key_color();
        let stops = vec![(0.0, tone::mix(c, haze, 0.15), 0.85), (0.30, tone::mix(c, haze, 0.45), 0.42), (1.0, haze, 0.0)];
        let fill = Fill::Radial { center: Point::new(x, hy), radius: w * 0.62, flat: 0.8, stops };
        u.add("glow", "Light low in the sky", Role::Tone, ctx.page(), fill);
    }
    if ctx.narrative() && ctx.light.soft < 0.5 && ctx.shows(0.5) {
        clouds(ctx, t, hy, &mut u);
    }
    out.units.push(u);
    skyline(ctx, t, hy, out);
    let color = ctx.role(t, "color", if matches!(t.word("is"), "grass" | "coast") { "leaf" } else { "ground" });
    let lit = 0.25 + 0.85 * ctx.light.dir.y.max(0.0);
    let mut g = Unit::new(t.id.clone(), "Ground", Plane::Ground, 1e5);
    let shape = if t.word("is") == "coast" { coast(ctx, t, hy, out) } else { ground(ctx) };
    let near = p.tone(color, lit, 0.95, 0.0);
    let fill = if ctx.narrative() {
        Fill::Linear {
            from: Point::new(w * 0.5, hy.max(0.0)),
            to: Point::new(w * 0.5, h),
            stops: vec![
                (0.0, p.tone(color, lit, 1.0, 3200.0), 1.0),
                (0.16, p.tone(color, lit, 1.0, 600.0), 1.0),
                (0.6, near, 1.0),
                (1.0, p.tone(color, lit * 0.8, 0.85, 0.0), 1.0),
            ],
        }
    } else {
        Fill::Flat(near)
    };
    g.add("ground", "Ground", Role::Mass, shape.clone(), fill);
    if ink {
        p.pen(
            &mut g,
            "edge",
            "Edge of the ground",
            &[Point::new(-4.0, hy), Point::new(w * 0.5, hy), Point::new(w + 4.0, hy)],
            ctx.light.through_air(ctx.look.ink, 1500.0),
            ctx.look.pen * 0.6,
        );
    }
    match t.word("is") {
        "paving" => paving(ctx, color, lit, &mut g),
        "grass" | "coast" => grass(ctx, t, color, lit, &shape, out),
        _ => {}
    }
    out.units.push(g);
}

fn clouds(ctx: &Ctx, t: &Thing, hy: f64, u: &mut Unit) {
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/clouds", t.id));
    let w = ctx.scene.width;
    let wind = t.num("wind");
    let haze = ctx.light.haze_color();
    for i in 0..5 {
        // Long and thin near the horizon, shorter and fuller overhead.
        let up = [0.62, 0.30, 0.82, 0.14, 0.47].get(i as usize).copied().unwrap_or(0.5) + 0.05 * c.lean();
        let (x, y) = (w * (0.10 + 0.21 * f64::from(i) + 0.10 * c.lean()), hy * up);
        let (len, tall) = (w * c.range(0.15, 0.24) * (0.75 + 0.75 * up), hy * c.range(0.016, 0.034) * (1.3 - 0.7 * up));
        let d = Drift::new(ctx.scene.seed, &format!("cloud{i}"));
        let side = |s: f64| -> Vec<Point> {
            steps(24)
                .map(|q| {
                    let body = (std::f64::consts::PI * q.powf(1.0 + 0.5 * wind.abs())).sin().max(0.0);
                    Point::new(x + len * (q - 0.5), y + s * tall * body * (0.75 + 0.45 * d.at(q * 5.0 + s * 3.0)) * if s > 0.0 { 0.45 } else { 1.0 })
                })
                .collect()
        };
        let mut under = side(1.0);
        under.reverse();
        let shape = curve::outline(&[side(-1.0), under]);
        if let Some(q) =
            u.add(format!("cloud{}", i + 1), "Cloud", Role::Detail, shape, Fill::Flat(tone::mix(haze, ctx.light.key_color(), 0.15 + 0.5 * up)))
        {
            q.opacity = 0.42;
        }
    }
}

/// What stands far off, flat and pale: it says where we are and then steps back.
fn skyline(ctx: &Ctx, t: &Thing, hy: f64, out: &mut Out) {
    let what = t.said("skyline").unwrap_or("none");
    if what == "none" || !ctx.shows(0.1) {
        return;
    }
    let p = ctx.painter();
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/skyline", t.id));
    let mut u = Unit::new(format!("{}.skyline", t.id), "Skyline", Plane::Backdrop, 1e6);
    let base = ctx.palette.role(if what == "town" { "stone" } else { "leaf" });
    for (row, (tall, far)) in [(0.20, 5200.0), (0.12, 2600.0)].into_iter().enumerate() {
        let color = p.tone(base, 0.35, 0.9, far);
        let shape = if what == "town" {
            // Roofs in steps, with gaps for streets; never one even row.
            let mut parts = vec![];
            let mut x = -0.05 * w;
            while x < w * 1.05 && parts.len() < 60 {
                let bw = w * c.range(0.05, 0.14);
                let top = hy - h * tall * c.range(0.35, 1.0);
                let mut pts = vec![Point::new(x, hy + 2.0), Point::new(x, top)];
                if c.unit() < 0.4 {
                    pts.push(Point::new(x + bw * 0.5, top - bw * c.range(0.12, 0.3)));
                }
                pts.extend([Point::new(x + bw, top), Point::new(x + bw, hy + 2.0)]);
                parts.push(curve::polygon(&pts));
                if c.unit() < 0.35 {
                    let q = x + bw * c.range(0.2, 0.8);
                    parts.push(curve::polygon(&[
                        Point::new(q, top + 2.0),
                        Point::new(q, top - h * 0.018),
                        Point::new(q + w * 0.008, top - h * 0.018),
                        Point::new(q + w * 0.008, top + 2.0),
                    ]));
                }
                x += bw * if c.unit() < 0.22 { c.range(1.15, 1.6) } else { 1.0 };
            }
            union(&parts)
        } else {
            let d = Drift::new(ctx.scene.seed, &format!("ridge{row}"));
            let bumps = if what == "trees" { 22.0 } else { 0.0 };
            let mut top: Vec<Point> = steps(60)
                .map(|q| {
                    Point::new(
                        w * (1.1 * q - 0.05),
                        hy - h * tall * (0.45 + 0.4 * d.at(q * 2.6) + if bumps > 0.0 { 0.10 * d.at(q * bumps) } else { 0.0 }).max(0.05),
                    )
                })
                .collect();
            top.extend([Point::new(w * 1.05, hy + 2.0), Point::new(-0.05 * w, hy + 2.0)]);
            if bumps > 0.0 {
                curve::ring(&top)
            } else {
                let (a, b) = (top.split_off(60), top);
                curve::outline(&[
                    b.clone(),
                    [b.last().copied().into_iter().collect::<Vec<_>>(), a, b.first().copied().into_iter().collect()].concat(),
                ])
            }
        };
        u.add(
            format!("row{}", row + 1),
            if what == "town" { "Roofs, far off" } else { "Far ridge" },
            Role::Mass,
            within(&shape, &ctx.page()),
            Fill::Flat(color),
        );
    }
    out.units.push(u);
}

/// The sea beyond a broken edge of land; the land's own shape comes back.
fn coast(ctx: &Ctx, t: &Thing, hy: f64, out: &mut Out) -> PathData {
    let p = ctx.painter();
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let sea = tone::mix(ctx.palette.role("glaze"), ctx.palette.role("sky"), 0.35);
    let mut u = Unit::new(format!("{}.sea", t.id), "Sea", Plane::Backdrop, 9e5);
    let at = |c: vansoncraft_color::Color, far: f64| p.tone(c, 0.55, 1.05, far);
    let fill = if ctx.narrative() {
        Fill::Linear {
            from: Point::new(0.0, hy),
            to: Point::new(0.0, hy + (h - hy) * 0.7),
            stops: vec![(0.0, at(sea, 3800.0), 1.0), (0.35, at(sea, 900.0), 1.0), (1.0, at(tone::shift(sea, -0.06, 1.05, 0.0), 200.0), 1.0)],
        }
    } else {
        Fill::Flat(at(sea, 700.0))
    };
    u.add("sea", "Sea", Role::Mass, ground(ctx), fill);
    let mut c = Chance::new(ctx.scene.seed, "sea");
    let foam = tone::mix(at(sea, 900.0), ctx.light.key_color(), 0.55);
    for i in 0..14 {
        if !ctx.shows(0.3 + 0.045 * f64::from(i)) {
            break;
        }
        let k = c.unit();
        let y = hy + (h - hy) * (0.02 + 0.30 * k * k);
        let (x, len) = (w * c.unit(), w * (0.04 + 0.14 * k));
        u.line(
            format!("glint{}", i + 1),
            "Light on the sea",
            Role::Detail,
            &[Point::new(x, y), Point::new(x + len * 0.5, y - 1.0), Point::new(x + len, y)],
            foam,
            ctx.look.pen * (0.5 + 1.1 * k),
            &[(0.0, 0.05), (0.5, 1.0), (1.0, 0.05)],
        );
    }
    out.units.push(u);
    // The edge runs across behind the subject and comes forward on the side the wind blows to.
    let lee = if t.num("wind") < 0.0 { -1.0 } else { 1.0 };
    let d = Drift::new(ctx.scene.seed, "cliff");
    let span = ctx.view.distance;
    let edge: Vec<V3> = steps(40)
        .map(|q| {
            let x = (1.0 - q * 2.0) * lee;
            let forward = curve::ease(0.05, 0.95, -x * lee * lee * lee);
            let deep = span * (0.62 - 0.92 * curve::ease(0.28, 1.0, x * lee) + 0.07 * d.at(q * 7.0)) - 0.0 * forward;
            floor(ctx, x * span * 1.3, deep)
        })
        .collect();
    let rock = ctx.palette.role("stone");
    let mut face = Unit::new(format!("{}.cliff", t.id), "Cliff", Plane::Backdrop, 8e5);
    let low: Vec<V3> = edge.iter().rev().enumerate().map(|(i, q)| *q + DOWN * (span * (0.55 + 0.08 * d.at(i as f64 * 0.6)))).collect();
    let shape = curve::polygon(&ctx.cam.polygon(&edge.iter().chain(&low).copied().collect::<Vec<_>>()));
    face.add("face", "Cliff face", Role::Mass, within(&shape, &ctx.page()), Fill::Flat(p.tone(rock, 0.18, 0.8, 120.0)));
    out.units.push(face);
    let page = ctx.seen(&edge);
    let (Some(a), Some(b)) = (page.first().copied(), page.last().copied()) else { return ground(ctx) };
    let (left, right) = if a.x < b.x { (page.clone(), b) } else { (page.iter().rev().copied().collect(), a) };
    let first = left.first().copied().unwrap_or(right);
    let end = left.last().copied().unwrap_or(right);
    let under = vec![
        end,
        Point::new(end.x.max(w + 10.0), end.y),
        Point::new(w + 10.0, h + 10.0),
        Point::new(-10.0, h + 10.0),
        Point::new(first.x.min(-10.0), first.y),
        first,
    ];
    within(&union(&[curve::outline(&[left, under])]), &ctx.page())
}

fn paving(ctx: &Ctx, color: vansoncraft_color::Color, lit: f64, g: &mut Unit) {
    if ctx.minimal() || !ctx.shows(0.25) {
        return;
    }
    let p = ctx.painter();
    let unit = ctx.view.distance * 0.16;
    let ink = ctx.look.family == Family::Ink;
    let near = -ctx.view.distance * 0.62;
    let mut n = 0;
    for r in 0..13 {
        let z = near + unit * f64::from(r);
        let far = ctx.far(floor(ctx, 0.0, z)) * 1.6;
        let joint = if ink { ctx.light.through_air(ctx.look.ink, far) } else { p.tone(tone::shift(color, -0.035, 0.95, 0.0), lit * 0.85, 0.95, far) };
        let mut line = |a: V3, b: V3| {
            let pts = ctx.cam.polygon(&[a, a.lerp(b, 0.5), b]);
            if pts.len() < 2 {
                return;
            }
            let w = crate::space::between(0.9 * ctx.cam.scale_at(a.lerp(b, 0.5)), 0.2, ctx.look.pen * 1.4);
            n += 1;
            g.line(format!("joint{n}"), "Joint", Role::Detail, &pts, joint, w, &[]);
            if let Some(q) = g.pieces.last_mut() {
                q.opacity = (0.85 - f64::from(r) * 0.065).max(0.1);
            }
        };
        let wide = ctx.view.distance * 1.4;
        line(floor(ctx, -wide, z), floor(ctx, wide, z));
        for c in -7..=7 {
            let x = (f64::from(c) + if r % 2 == 0 { 0.0 } else { 0.5 }) * unit * 1.7;
            line(floor(ctx, x, z), floor(ctx, x, z + unit));
        }
    }
}

/// Tufts stand where the eye goes: round the subject's foot and along the near edge, not evenly.
fn grass(ctx: &Ctx, t: &Thing, color: vansoncraft_color::Color, lit: f64, shape: &PathData, out: &mut Out) {
    let much = t.num("grass");
    if much < 0.02 || ctx.minimal() {
        return;
    }
    let p = ctx.painter();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/grass", t.id));
    let wind = t.num("wind");
    let span = ctx.view.distance;
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let ink = ctx.look.family == Family::Ink;
    let on_ground = crate::paint::inside(shape);
    let blade = |path: &mut PathData, root: Point, hh: f64, lean: f64| {
        let tip = Point::new(root.x + lean * hh, root.y - hh * (1.0 - 0.32 * lean.abs()).max(0.35));
        let mid = Point::new(root.x + lean * hh * 0.28, root.y - hh * 0.62);
        let half = hh * 0.045;
        path.subpaths.extend(
            curve::outline(&[
                vec![Point::new(root.x - half, root.y), Point::new(mid.x - half * 0.8, mid.y), tip],
                vec![tip, Point::new(mid.x + half * 0.8, mid.y), Point::new(root.x + half, root.y)],
            ])
            .subpaths,
        );
    };
    // A field: single blades all over it in two tones, thicker at the feet of what stands there.
    let mut u = Unit::new(format!("{}.grass", t.id), "Grass", Plane::Shadows, -2e5);
    let (mut light, mut dark) = (PathData::default(), PathData::default());
    let feet: Vec<V3> =
        ctx.scene.things.iter().filter(|o| matches!(o.kind.id, "tree" | "figure" | "cat" | "bench" | "chair")).map(|o| ctx.at(&o.id).at).collect();
    let n = (much * 420.0 * (0.35 + 0.65 * ctx.look.detail)) as usize;
    for i in 0..n {
        let foot = match feet.get(i % 9) {
            Some(f) => *f + ctx.cam.right() * (span * 0.09 * c.lean()) + ctx.cam.toward() * (span * 0.03 * c.lean()),
            // As dense on the page near as far: the ground runs away from us.
            None => floor(ctx, span * 0.85 * c.lean(), span * (0.55 - 1.9 * c.unit().powf(1.6))),
        };
        let Some(s) = ctx.cam.see(foot) else { continue };
        if !(s.at.x > -20.0 && s.at.x < w + 20.0 && s.at.y < h * 1.03) || !on_ground(s.at) {
            continue;
        }
        let tall = span * 0.030 * s.scale * c.range(0.5, 1.2);
        for _ in 0..1 + i % 3 {
            let lean = wind * 1.15 + 0.42 * c.lean();
            let root = Point::new(s.at.x + tall * 0.5 * c.lean(), s.at.y);
            blade(if c.unit() > 0.5 { &mut light } else { &mut dark }, root, tall * c.range(0.7, 1.1), lean);
        }
    }
    for (key, name, path, dl, hue) in [("dark", "Blades in shade", dark, -0.055, -4.0), ("light", "Blades in light", light, 0.05, 8.0)] {
        let col = if ink {
            ctx.light.through_air(ctx.look.ink, if dl > 0.0 { 900.0 } else { 0.0 })
        } else {
            p.tone(tone::shift(color, dl, 1.0, hue), lit, 1.0, 0.0)
        };
        u.add(key, name, Role::Detail, path, Fill::Flat(col));
    }
    out.units.push(u);
    if much < 0.3 || !ctx.shows(0.4) || ink {
        return;
    }
    // Close to us it is dark and out of the light, and frames the picture: high at the corners.
    let mut u = Unit::new(format!("{}.near", t.id), "Grass close by", Plane::Air, 1.0);
    let mut path = PathData::default();
    for _ in 0..(much * 150.0) as usize {
        let x = c.unit();
        let side = (2.0 * x - 1.0).abs().powi(2);
        let hh = h * (0.020 + 0.085 * side) * c.range(0.6, 1.15);
        blade(&mut path, Point::new(w * x, h * 1.012), hh, wind * 1.1 + 0.45 * c.lean());
    }
    let col = p.tone(tone::shift(color, -0.16, 0.9, -10.0), lit * 0.35, 0.75, 0.0);
    u.add("blades", "Blades", Role::Detail, path, Fill::Flat(col));
    out.units.push(u);
}

// ---- water on the ground --------------------------------------------------------------------

/// Standing water: one pool where the subject is mirrored, the rest where they balance it.
pub fn pools(ctx: &Ctx, t: &Thing) -> Vec<PathData> {
    let wet = t.num("wet");
    if wet < 0.05 {
        return vec![];
    }
    let span = ctx.view.distance;
    let d = Drift::new(ctx.scene.seed, &format!("{}/pools", t.id));
    [(0.05, -0.17, 0.20, 0.085), (0.47, -0.12, 0.15, 0.040), (-0.34, 0.16, 0.13, 0.035), (0.30, 0.42, 0.16, 0.045), (-0.42, -0.30, 0.13, 0.035)]
        .into_iter()
        .enumerate()
        .take((1.0 + wet * 4.2) as usize)
        .map(|(i, (x, z, rx, rz))| {
            let ring: Vec<V3> = (0..36)
                .map(|j| {
                    let a = std::f64::consts::TAU * f64::from(j) / 36.0;
                    let (s, c) = a.sin_cos();
                    let q = (0.75 + 0.35 * wet) * (1.0 + 0.20 * d.at(3.0 * c + i as f64 * 9.0) + 0.14 * d.at(3.0 * s + 40.0 + i as f64 * 5.0));
                    floor(ctx, span * (x + rx * c * q), span * (z + rz * s * q))
                })
                .collect();
            within(&curve::ring(&ctx.cam.polygon(&ring)), &ground(ctx))
        })
        .filter(|p| area(p) > 1.0)
        .collect()
}

/// The pools, with everything that stands over them seen upside down in them.
pub fn water(ctx: &Ctx, t: &Thing, mirrored: Vec<Unit>, out: &mut Out) {
    let pools = pools(ctx, t);
    if pools.is_empty() {
        return;
    }
    let p = ctx.painter();
    let ink = ctx.look.family == Family::Ink;
    let ground = p.tone(ctx.role(t, "color", "ground"), 0.35, 0.8, 0.0);
    let sky = tone::mix(ctx.light.on(ctx.palette.role("sky"), 0.7, 1.15), ctx.light.haze_color(), 0.5);
    let surface = if ink { tone::mix(ctx.look.paper, ctx.look.ink, 0.10) } else { tone::mix(ground, sky, 0.52) };
    let mut u = Unit::new(format!("{}.water", t.id), "Standing water", Plane::Ground, 0.0);
    for (i, q) in pools.iter().enumerate() {
        u.add(format!("pool{}", i + 1), "Pool", Role::Mass, q.clone(), Fill::Flat(surface));
    }
    let all = union(&pools);
    let mut n = 0;
    for m in mirrored {
        for q in m.pieces {
            if n > 260 || q.mark.is_some() || !matches!(q.role, Role::Mass | Role::Tone) {
                continue;
            }
            let path = within(&q.path, &all);
            if area(&path) < 0.8 {
                continue;
            }
            let dim = |c: vansoncraft_color::Color| tone::mix(c, surface, 0.42);
            let fill = match q.fill {
                Fill::Flat(c) => Fill::Flat(dim(c)),
                Fill::Radial { center, radius, flat, stops } => {
                    Fill::Radial { center, radius, flat, stops: stops.into_iter().map(|(a, c, o)| (a, dim(c), o)).collect() }
                }
                other => other,
            };
            n += 1;
            u.add(format!("{}/{}", m.key, q.key), format!("{} mirrored", q.name), Role::Tone, path, fill);
        }
    }
    if ctx.narrative() {
        streaks(ctx, &mut u);
    }
    if ctx.shows(0.3) {
        // The water moves: a few level slivers of sky cut the reflection.
        let mut c = Chance::new(ctx.scene.seed, "ripples");
        for i in 0..7 {
            let span = ctx.view.distance;
            let (x, z) = (span * 0.22 * c.lean(), span * c.range(-0.29, -0.10));
            let len = span * c.range(0.03, 0.10);
            let line = ctx.seen(&[floor(ctx, x - len, z), floor(ctx, x, z + 0.4), floor(ctx, x + len, z)]);
            let (Some(a), Some(b)) = (line.first(), line.last()) else { continue };
            let k = ctx.look.pen * c.range(0.5, 1.2);
            let sliver =
                curve::outline(&[vec![*a, Point::new((a.x + b.x) * 0.5, a.y - k), *b], vec![*b, Point::new((a.x + b.x) * 0.5, a.y + k), *a]]);
            u.add(
                format!("ripple{}", i + 1),
                "Ripple",
                Role::Detail,
                within(&sliver, &all),
                Fill::Flat(if ink { ctx.look.ink } else { tone::mix(surface, sky, 0.75) }),
            );
        }
    }
    out.units.push(u);
}

/// On wet ground a light is drawn out towards the viewer: one soft upright streak under each lamp.
fn streaks(ctx: &Ctx, u: &mut Unit) {
    let glow = ctx.palette.role("glow");
    let page = ground(ctx);
    for (i, f) in ctx.scene.things.iter().filter(|t| t.kind.id == "figure").enumerate() {
        let r = super::figure::solve(ctx.scene, f, ctx.placed);
        let Some(l) = r.lamp(f) else { continue };
        let (Some(under), Some(image)) = (ctx.cam.see(v3(l.x, 0.0, l.z)), ctx.cam.see(v3(l.x, -l.y, l.z))) else { continue };
        let foot = under.at.lerp(image.at, 0.35);
        let (long, half) = (image.at.y - foot.y, r.tall() * 0.045 * image.scale);
        let end = Point::new(image.at.x, image.at.y + long * 0.15);
        let side = |s: f64| -> Vec<Point> {
            steps(22)
                .map(|q| {
                    Point::new(
                        foot.x + s * half * (std::f64::consts::PI * q).sin().max(0.0).powf(0.8) * (1.0 + 0.10 * (q * 23.0).sin()),
                        foot.y + (end.y - foot.y) * q,
                    )
                })
                .collect()
        };
        let mut back = side(-1.0);
        back.reverse();
        let fill = Fill::Linear { from: foot, to: end, stops: vec![(0.0, glow, 0.0), (0.45, glow, 0.14), (0.75, glow, 0.30), (1.0, glow, 0.0)] };
        u.add(format!("streak{}", i + 1), "Light drawn out on the wet ground", Role::Tone, within(&curve::outline(&[side(1.0), back]), &page), fill);
    }
}

// ---- rain -----------------------------------------------------------------------------------

/// Which way rain falls.
pub fn rain_way(ctx: &Ctx) -> V3 {
    let wind = ctx.scene.first("rain").map_or(0.0, |t| t.num("wind"));
    (DOWN + ctx.cam.right() * (wind * 0.62)).unit()
}

pub fn rain(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let much = t.num("amount");
    if much < 0.01 {
        return;
    }
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let slant = t.num("wind") * 0.62;
    let ink = ctx.look.family == Family::Ink;
    let cover = shelter(ctx, slant);
    let light = if ink { ctx.look.ink } else { tone::mix(ctx.light.haze_color(), vansoncraft_color::Color::WHITE, 0.45) };
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/drops", t.id));
    // Far rain is fine, close and pale; near rain is long, few and soft.
    for (key, name, n, len, wide, op, plane, depth) in [
        ("far", "Rain, far", 150.0, 0.035, 0.32, 0.30, Plane::Backdrop, -1e4),
        ("mid", "Rain", 90.0, 0.075, 0.55, 0.42, Plane::Air, 2.0),
        ("near", "Rain, near", 16.0, 0.17, 1.0, 0.26, Plane::Air, 1.0),
    ] {
        let mut path = PathData::default();
        for _ in 0..(n * much * if ctx.minimal() { 0.35 } else { 1.0 }) as usize {
            let (x, y) = (w * c.range(-0.1, 1.1), h * c.range(-0.05, 1.0));
            let l = h * len * c.range(0.6, 1.3);
            let (a, b) = (Point::new(x, y), Point::new(x + slant * l, y + l));
            if key != "far" && cover.iter().any(|s| inside(s, a) || inside(s, b) || inside(s, a.midpoint(b))) {
                continue;
            }
            path.subpaths.extend(curve::open(&[a, b]).subpaths);
        }
        let mut u = Unit::new(format!("{}.{key}", t.id), name, plane, depth);
        if let Some(q) = u.add("drops", name, Role::Detail, path, Fill::None) {
            q.mark = Some(crate::paint::Mark { color: light, width: ctx.look.pen * wide, swell: vec![] });
            q.opacity = if ink { op * 1.3 } else { op };
        }
        out.units.push(u);
    }
    splashes(ctx, t, much, light, out);
}

fn splashes(ctx: &Ctx, t: &Thing, much: f64, light: vansoncraft_color::Color, out: &mut Out) {
    if !ctx.shows(0.3) || ctx.minimal() {
        return;
    }
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/splash", t.id));
    let mut u = Unit::new(format!("{}.splashes", t.id), "Splashes", Plane::Shadows, -3e5);
    let span = ctx.view.distance;
    let brollies: Vec<&Thing> = ctx.scene.things.iter().filter(|t| t.kind.id == "umbrella").collect();
    for i in 0..(much * 46.0) as usize {
        let at = floor(ctx, span * 0.7 * c.lean(), span * c.range(-0.5, 0.25));
        if brollies.iter().any(|b| super::props::dry(ctx, b, at) > 0.0) {
            continue;
        }
        let Some(s) = ctx.cam.see(at) else { continue };
        let r = span * 0.0065 * s.scale * c.range(0.6, 1.3);
        // Where a drop lands: a ring that opens on the ground, a second one inside it when it is near.
        let ring = |k: f64| {
            curve::ring(
                &(0..12)
                    .map(|j| {
                        let (sn, cs) = (std::f64::consts::TAU * f64::from(j) / 12.0).sin_cos();
                        Point::new(s.at.x + r * k * cs, s.at.y + r * k * 0.30 * sn)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let mut path = ring(1.0);
        if c.unit() < 0.4 {
            path.subpaths.extend(ring(0.45).subpaths);
        }
        if let Some(p) = u.add(format!("splash{}", i + 1), "Splash", Role::Detail, path, Fill::None) {
            p.mark = Some(crate::paint::Mark { color: light, width: ctx.look.pen * 0.45, swell: vec![] });
            p.opacity = 0.4;
        }
    }
    out.units.push(u);
}

/// What umbrellas keep the rain off, on the page: from the rim down along the fall.
fn shelter(ctx: &Ctx, slant: f64) -> Vec<Vec<Point>> {
    ctx.scene
        .things
        .iter()
        .filter(|t| t.kind.id == "umbrella")
        .filter_map(|t| {
            let (foot, top, r) = super::props::umbrella_axis(ctx, t);
            let dir = (top - foot).unit();
            let c = top - dir * (r * 0.40);
            let (a, b) = (dir.cross(ctx.cam.toward()).unit(), ());
            let () = b;
            let (l, rr) = (ctx.cam.see(c + a * r)?.at, ctx.cam.see(c - a * r)?.at);
            let (l, rr) = if l.x < rr.x { (l, rr) } else { (rr, l) };
            let down = ctx.cam.see(v3(c.x, 0.0, c.z))?.at.y;
            Some(vec![l, rr, Point::new(rr.x + slant * (down - rr.y), down), Point::new(l.x + slant * (down - l.y), down)])
        })
        .collect()
}

fn inside(poly: &[Point], p: Point) -> bool {
    let mut sign = 0.0;
    for (i, a) in poly.iter().enumerate() {
        let Some(b) = poly.get((i + 1) % poly.len()) else { return false };
        let k = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if sign == 0.0 {
            sign = k.signum();
        } else if k.signum() != sign {
            return false;
        }
    }
    !poly.is_empty()
}

// ---- trees ----------------------------------------------------------------------------------

struct Branch {
    pts: Vec<(V3, f64)>,
    level: u8,
}

struct Grower<'a> {
    c: Chance,
    d: Drift,
    /// The way the wind blows, times its strength.
    wind: V3,
    age: f64,
    out: &'a mut Vec<Branch>,
}

impl Grower<'_> {
    /// A branch bends up to the light, away with the wind, and a little its own way; it forks where
    /// it has thinned, and the children share its thickness.
    fn grow(&mut self, from: V3, dir: V3, len: f64, r: f64, level: u8) {
        if self.out.len() > 150 {
            return;
        }
        let n = 9;
        let (mut p, mut d) = (from, dir.unit());
        let mut pts = vec![(p, r)];
        let seed = self.c.range(0.0, 90.0);
        let (u, v) = d.basis();
        let mut forks: Vec<(usize, V3, V3)> = vec![];
        for i in 1..=n {
            let s = f64::from(i) / f64::from(n);
            let own = u * self.d.at(seed + s * 3.0) + v * self.d.at(seed + 40.0 + s * 3.0);
            let give = [0.055, 0.12, 0.20, 0.30].get(usize::from(level)).copied().unwrap_or(0.3);
            d = (d + own * (0.10 + 0.16 * self.age) + UP * if level == 0 { 0.02 } else { 0.05 } + self.wind * give).unit();
            p = p + d * (len / f64::from(n));
            pts.push((p, r * (1.0 - 0.62 * s)));
            forks.push((i as usize, p, d));
        }
        self.out.push(Branch { pts: pts.clone(), level });
        if level >= 3 {
            return;
        }
        let places: &[f64] = match level {
            0 => &[0.42, 0.56, 0.68, 0.79, 0.90, 1.0],
            1 => &[0.45, 0.68, 0.86, 1.0],
            _ => &[0.55, 1.0],
        };
        let turn = self.c.range(0.0, 360.0);
        for (k, s) in places.iter().enumerate() {
            let i = ((s * f64::from(n)).round() as usize).clamp(1, n as usize);
            let (Some((_, at, along)), Some((_, rr))) = (forks.get(i - 1).copied(), pts.get(i).copied()) else { continue };
            let (a, _) = along.basis();
            let last = *s > 0.99;
            let open = if last { 14.0 } else { self.c.range(34.0, 62.0) };
            let round = turn + 137.5 * k as f64;
            let way = along.turned(a.turned(along, round), open).unit();
            // Shoots into the wind are killed back: the crown grows to the lee.
            let lee = 1.0 + 0.55 * way.dot(self.wind);
            let l = len
                * [0.56, 0.60, 0.58].get(usize::from(level)).copied().unwrap_or(0.5)
                * (1.12 - 0.35 * s)
                * self.c.range(0.8, 1.15)
                * lee.clamp(0.35, 1.5);
            self.grow(at, way, l, rr * if last { 0.95 } else { 0.68 }, level + 1);
        }
    }
}

fn wood(t: &Thing, at: V3, seed: u64, right: V3) -> Vec<Branch> {
    let h = t.num("height");
    let (wind, age) = (t.num("wind"), t.num("age"));
    let mut out = vec![];
    let mut g = Grower {
        c: Chance::new(seed, &format!("{}/wood", t.id)),
        d: Drift::new(seed, &format!("{}/bend", t.id)),
        wind: right * wind,
        age,
        out: &mut out,
    };
    let dir = (UP + right * (wind * 0.42)).unit();
    g.grow(at - UP * (h * 0.012), dir, h * (0.62 - 0.10 * wind.abs()), h * (0.026 + 0.030 * age), 0);
    out
}

pub fn tree_extent(t: &Thing, at: V3, seed: u64, right: V3) -> Vec<V3> {
    wood(t, at, seed, right).iter().flat_map(|b| b.pts.iter().map(|p| p.0)).collect()
}

pub fn tree(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let p = ctx.painter();
    let h = t.num("height");
    let right = ctx.cam.right();
    let branches = wood(t, place.at, ctx.scene.seed, right);
    let bark = ctx.role(t, "bark", "wood");
    let ink = ctx.look.family == Family::Ink;
    let far = ctx.depth(place.at);
    let shape = |b: &Branch| -> PathData {
        let balls: Vec<(Point, f64)> = b.pts.iter().map(|(q, r)| solid::ball_at(ctx, *q, *r)).collect();
        union(&balls.windows(2).map(curve::round_hull).collect::<Vec<_>>())
    };
    let keep = if ctx.minimal() { 2 } else { 4 };
    let mut u = Unit::new(format!("{}.wood", t.id), "Trunk and branches", Plane::Subject, far);
    // The foot spreads into roots that grip the ground.
    let r0 = h * (0.026 + 0.030 * t.num("age"));
    let mut parts: Vec<PathData> = branches.iter().filter(|b| b.level < keep).map(shape).collect();
    let trunk = branches.first().map(|b| b.pts.as_slice()).unwrap_or_default();
    // The trunk's middle at a height: a leaning tree's roots start where it is, not over its foot.
    let core = |up: f64| {
        let k = trunk.windows(2).find_map(|w| {
            let [(a, _), (b, _)] = w else { return None };
            let rise = b.y - a.y;
            (b.y - place.at.y >= up && rise > 1e-6).then(|| a.lerp(*b, ((place.at.y + up - a.y) / rise).clamp(0.0, 1.0)))
        });
        k.unwrap_or(place.at + UP * up)
    };
    for q in [-1.0, -0.35, 0.8] {
        let fore = ctx.cam.toward() * (r0 * (0.9 - q * q * 0.5));
        let balls = [(0.12, 2.6, 0.55), (0.55, 1.1, 0.50), (1.25, 0.42, 0.34), (2.5, 0.06, 0.10)]
            .map(|(out, up, r)| solid::ball_at(ctx, core(r0 * up) + right * (q * r0 * out) + fore * (out * 0.4), r0 * r));
        parts.extend(balls.windows(2).map(curve::round_hull));
    }
    // It goes into the ground, it doesn't end there: nothing of it shows below the line where it enters.
    let entry = steps(24).map(|s| {
        let x = (s - 0.5) * 7.0;
        place.at + right * (x * r0) + ctx.cam.toward() * (r0 * (0.62 + 0.16 * (x * 2.6).cos()))
    });
    let (wide, high) = (right * (h * 3.0), UP * (h * 3.0));
    let above: Vec<V3> = entry.chain([place.at + wide, place.at + wide + high, place.at - wide + high, place.at - wide]).collect();
    let all = within(&union(&parts), &curve::polygon(&ctx.seen(&above)));
    let mid = place.at + UP * (h * 0.3);
    let form = solid::rounded(ctx, Form::new("wood", "Trunk", all, bark, 0.7), mid, r0 * 0.8 * ctx.cam.scale_at(mid)).edged(solid::away(ctx), 1.1);
    p.form(&mut u, &form);
    if let (Some(trunk), true) = (branches.first(), ctx.shows(0.5) && !ctx.minimal()) {
        // Bark runs with the trunk's twist.
        for (n, q) in [-0.45, 0.05, 0.5].into_iter().enumerate() {
            let line: Vec<V3> = trunk
                .pts
                .iter()
                .filter(|(c, _)| c.y > place.at.y + r0 * 0.9)
                .take(6 + n % 2)
                .map(|(c, r)| *c + right * (r * q) + ctx.cam.toward() * (*r * 0.8))
                .collect();
            u.line(
                format!("bark{}", n + 1),
                "Bark",
                Role::Detail,
                &ctx.seen(&line),
                if ink { ctx.look.ink } else { p.pen_color(bark, 0.7, 0.0) },
                ctx.look.pen * 0.8,
                &[(0.0, 0.2), (0.3, 1.0), (0.7, 0.5), (1.0, 0.05)],
            );
        }
    }
    for b in branches.iter().filter(|b| b.level < 2) {
        ctx.cast_balls(out, &t.id, &b.pts);
    }
    crown(ctx, t, &branches, h, far, out);
    out.units.push(u);
    if let Some(b) = branches.first() {
        out.gesture.push((t.id.clone(), ctx.seen(&b.pts.iter().map(|q| q.0).collect::<Vec<_>>())));
    }
    for b in branches.iter().filter(|b| b.level == 1) {
        out.gesture.push((t.id.clone(), ctx.seen(&b.pts.iter().map(|q| q.0).collect::<Vec<_>>())));
    }
    out.note(&t.id, "contact", true, "its roots spread into the ground");
}

fn leaf_at(at: Point, l: f64, turn: f64) -> PathData {
    let (sn, cs) = turn.sin_cos();
    let q = |x: f64, y: f64| Point::new(at.x + l * (x * cs - y * sn), at.y + l * (x * sn + y * cs));
    curve::outline(&[vec![q(-1.0, 0.0), q(0.0, -0.42), q(1.0, 0.0)], vec![q(1.0, 0.0), q(0.0, 0.34), q(-1.0, 0.0)]])
}

/// Leaves in masses at the ends of the branches, streaming to the lee: dark behind, light in front.
fn crown(ctx: &Ctx, t: &Thing, branches: &[Branch], h: f64, far: f64, out: &mut Out) {
    let much = t.num("leaves");
    if much < 0.02 {
        return;
    }
    let p = ctx.painter();
    let color = ctx.role(t, "color", "leaf");
    let wind = t.num("wind");
    let right = ctx.cam.right();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/leaves", t.id));
    let mut tips: Vec<V3> = branches.iter().filter(|b| b.level >= 2).filter_map(|b| b.pts.last().map(|q| q.0)).collect();
    tips.sort_by(|a, b| ctx.depth(*b).total_cmp(&ctx.depth(*a)));
    let n = tips.len().max(1);
    let r = h * (0.036 + 0.030 * much);
    // The leaves keep more light off the ground than all the branches do.
    for q in &tips {
        ctx.cast_balls(out, &t.id, &[(*q + right * (wind * r * 0.7), r * 1.05)]);
    }
    for (k, (name, lit, dl)) in [("Leaves, far side", 0.18, -0.05), ("Leaves", 0.45, 0.0), ("Leaves, near side", 0.80, 0.03)].into_iter().enumerate()
    {
        let mut masses = vec![];
        let (mut loose, mut bright, mut dim) = (PathData::default(), PathData::default(), PathData::default());
        for (i, q) in tips.iter().enumerate() {
            if i * 3 / n != k || c.unit() > 0.45 + 0.6 * much {
                continue;
            }
            let at = *q + right * (wind * r * 0.7);
            let Some(s) = ctx.cam.see(at) else { continue };
            let rr = r * s.scale * c.range(0.7, 1.25);
            let d = Drift::new(ctx.scene.seed, &format!("{}/mass{k}.{i}", t.id));
            // Combed by the wind: longer to the lee, ragged at its trailing edge.
            let ring: Vec<Point> = (0..26)
                .map(|j| {
                    let a = std::f64::consts::TAU * f64::from(j) / 26.0;
                    let (sn, cs) = a.sin_cos();
                    let lee = 1.0 + 0.85 * wind.abs() * (cs * wind.signum()).max(0.0);
                    let tooth = if ctx.minimal() { 0.0 } else { 0.07 * if j % 2 == 0 { 1.0 } else { -1.0 } };
                    let q = rr * lee * (1.0 + tooth + 0.18 * d.at(f64::from(j) * 0.35));
                    Point::new(s.at.x + q * cs, s.at.y + q * sn * (0.72 - 0.12 * wind.abs()) + wind.abs() * (cs * wind.signum()).max(0.0) * rr * 0.12)
                })
                .collect();
            masses.push(curve::ring(&ring));
            if ctx.minimal() {
                continue;
            }
            // Single leaves: some break the edge, some catch the light on the mass.
            let turn = if wind.abs() > 0.05 { if wind > 0.0 { 0.0 } else { std::f64::consts::PI } } else { -std::f64::consts::FRAC_PI_2 };
            for j in 0..18 {
                let (a, edge) = (c.unit() * std::f64::consts::TAU, j % 3 != 0);
                let far = if edge { c.range(0.86, 1.16) } else { c.range(0.15, 0.80) };
                let lee = 1.0 + 0.85 * wind.abs() * (a.cos() * wind.signum()).max(0.0);
                let at = Point::new(s.at.x + rr * lee * far * a.cos(), s.at.y + rr * far * a.sin() * (0.72 - 0.12 * wind.abs()));
                // Leaves lie the way the wind combs them; in still air they turn out from the mass.
                let own = if edge { a } else { turn };
                let way = turn * wind.abs().min(1.0) + own * (1.0 - wind.abs().min(1.0)) + 0.55 * c.lean();
                let leaf = leaf_at(at, h * s.scale * c.range(0.010, 0.017), way);
                // Up and towards the light is lighter.
                let high = -a.sin() * 0.7 + a.cos() * ctx.light.dir.dot(right).signum() * 0.5;
                if edge {
                    &mut loose
                } else if high > -0.15 {
                    &mut bright
                } else {
                    &mut dim
                }
                .subpaths
                .extend(leaf.subpaths);
            }
        }
        if masses.is_empty() {
            continue;
        }
        let shape = union(&masses);
        let mut u = Unit::new(format!("{}.leaves{}", t.id, k + 1), name, Plane::Subject, far + if k == 0 { 5.0 } else { -5.0 * k as f64 });
        let mid = tips.get(n * (2 * k + 1) / 6).copied().unwrap_or_default();
        let base = tone::shift(color, dl, 1.0, 0.0);
        let mut f = solid::rounded(ctx, Form::new("mass", name, shape, base, lit).far(ctx.far(mid)), mid, r * 0.8 * ctx.cam.scale_at(mid));
        f.lit = (f.lit * 0.5 + lit * 0.5).max(0.1);
        f.shades.retain(|s| s.main);
        let (own, far_off) = (f.lit, ctx.far(mid));
        p.form(&mut u, &f.edged(solid::away(ctx), 0.6));
        if ctx.look.family != Family::Ink {
            for (key, name, path, l, d) in [
                ("loose", "Leaves at the edge", loose, own, 0.0),
                ("dim", "Leaves in the shade", dim, own * 0.55, -0.02),
                ("bright", "Leaves in the light", bright, own * 1.5 + 0.12, 0.03),
            ] {
                u.add(key, name, Role::Detail, path, Fill::Flat(p.tone(tone::shift(base, d, 1.0, 0.0), l, 1.0, far_off)));
            }
        }
        out.units.push(u);
    }
    if wind.abs() > 0.25 && ctx.shows(0.45) {
        // A few that have let go: the wind, seen.
        let mut u = Unit::new(format!("{}.blown", t.id), "Leaves in the wind", Plane::Air, 5.0);
        let edge = tips.iter().map(|q| q.dot(right) * wind.signum()).fold(f64::MIN, f64::max);
        for i in 0..6 {
            let at = right * ((edge + h * (0.05 + 0.10 * f64::from(i)) - 0.0) * wind.signum())
                + UP * (h * c.range(0.42, 0.85))
                + ctx.cam.toward() * place_deep(ctx, t);
            let Some(s) = ctx.cam.see(at) else { continue };
            let (l, a) = (h * 0.016 * s.scale, c.range(-0.7, 0.7));
            let (sn, cs) = a.sin_cos();
            let q = |x: f64, y: f64| Point::new(s.at.x + l * (x * cs - y * sn), s.at.y + l * (x * sn + y * cs));
            u.add(
                format!("leaf{}", i + 1),
                "Leaf",
                Role::Detail,
                curve::outline(&[vec![q(-1.0, 0.0), q(0.0, -0.42), q(1.0, 0.0)], vec![q(1.0, 0.0), q(0.0, 0.34), q(-1.0, 0.0)]]),
                Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.ink } else { p.tone(color, 0.5, 1.0, 0.0) }),
            );
        }
        out.units.push(u);
    }
}

fn place_deep(ctx: &Ctx, t: &Thing) -> f64 {
    ctx.at(&t.id).at.dot(ctx.cam.toward())
}
