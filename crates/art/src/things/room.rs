//! A room round a still life: the wall, a window with its light, the table and its boards.

use vansoncraft_geom::Point;

use crate::chance::{Chance, Drift};
use crate::compile::{Beam, Ctx, Out};
use crate::curve::{self, steps};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit, within};
use crate::scene::Thing;
use crate::space::{FRONT, UP, V3, v3};
use crate::tone;

fn quad(a: V3, b: V3, c: V3, d: V3) -> [V3; 4] {
    [a, b, c, d]
}

fn poly(ctx: &Ctx, pts: &[V3]) -> vansoncraft_geom::PathData {
    curve::polygon(&ctx.cam.polygon(pts))
}

/// The wall behind everything: lighter near the window that lights the room, darker away from it.
pub fn wall(ctx: &Ctx, t: Option<&Thing>, z: f64, out: &mut Out) {
    let color = t.and_then(|t| t.color("color")).unwrap_or_else(|| ctx.palette.role("wall"));
    let mut unit = Unit::new(t.map_or("wall", |t| t.id.as_str()), "Wall", Plane::Far, 1e6);
    let (w, h) = (ctx.scene.width, ctx.scene.height);
    let p = ctx.painter();
    let from_right = ctx.light.dir.x > 0.0;
    let (near, far) = if from_right { (w, 0.0) } else { (0.0, w) };
    let inside = ctx.beam.is_some();
    let (hi, lo) = if inside { (0.30, 0.05) } else { (0.72, 0.42) };
    let fill = match ctx.look.family {
        Family::Ink => Fill::Flat(ctx.look.paper),
        Family::Minimal => Fill::Flat(p.tone(color, hi, 1.1, 0.0)),
        Family::Narrative => Fill::Linear {
            from: Point::new(near, h * 0.25),
            to: Point::new(far, h * 0.7),
            stops: vec![
                (0.0, p.tone(color, hi, 1.15, 0.0), 1.0),
                (0.55, p.tone(color, (hi + lo) * 0.45, 1.0, 0.0), 1.0),
                (1.0, p.tone(color, lo, 0.82, 0.0), 1.0),
            ],
        },
    };
    unit.add("wall", "Wall", Role::Mass, ctx.page(), fill);
    if t.is_none_or(|t| t.flag("floor")) && !super::still_life(ctx.scene) {
        let floor = poly(ctx, &quad(v3(-3000.0, 0.0, z), v3(3000.0, 0.0, z), v3(3000.0, 0.0, 1.0e5), v3(-3000.0, 0.0, 1.0e5)));
        let c = ctx.palette.role("ground");
        let floor = within(&floor, &ctx.page());
        if ctx.look.family != Family::Ink {
            unit.add("floor", "Floor", Role::Mass, floor, Fill::Flat(p.tone(c, 0.55, 0.95, 0.0)));
        }
        let skirt = poly(ctx, &quad(v3(-3000.0, 0.0, z), v3(3000.0, 0.0, z), v3(3000.0, 9.0, z), v3(-3000.0, 9.0, z)));
        if ctx.look.family == Family::Ink {
            let edge = ctx.seen(&[v3(-900.0, 0.0, z), v3(900.0, 0.0, z)]);
            p.pen(&mut unit, "floorLine", "Foot of the wall", &edge, ctx.look.ink, ctx.look.pen * 0.8);
        } else {
            unit.add(
                "skirting",
                "Skirting board",
                Role::Detail,
                within(&skirt, &ctx.page()),
                Fill::Flat(p.tone(tone::shift(color, 0.05, 0.8, 0.0), (hi + lo) * 0.7, 1.0, 0.0)),
            );
        }
    }
    let wear = t.map_or(0.0, |t| t.num("wear"));
    if ctx.narrative() && wear > 0.0 {
        // Broad strokes of the plasterer's float: close in tone, never a pattern.
        let mut c = Chance::new(ctx.scene.seed, "wall/wear");
        let n = (wear * 16.0) as usize;
        for i in 0..n {
            let (x, y) = (c.unit() * w, c.unit() * h * 0.72);
            let (len, tall, tilt) = (w * c.range(0.10, 0.26), h * c.range(0.012, 0.035), c.range(-0.25, 0.25));
            let up = c.unit() > 0.5;
            if !ctx.shows(0.35 + 0.6 * i as f64 / n.max(1) as f64) {
                continue;
            }
            let side = |s: f64| -> Vec<Point> {
                steps(10)
                    .map(|q| {
                        Point::new(
                            x + len * (q - 0.5),
                            y + len * tilt * (q - 0.5) + s * tall * (std::f64::consts::PI * q).sin() * (0.7 + 0.3 * (q * 7.0 + x).sin()),
                        )
                    })
                    .collect()
            };
            let mut back = side(-1.0);
            back.reverse();
            let shade = tone::mix(p.tone(color, hi, 1.1, 0.0), p.tone(color, lo, 0.9, 0.0), x / w);
            if let Some(q) = unit.add(
                format!("wear{}", i + 1),
                "Plaster",
                Role::Detail,
                curve::outline(&[side(1.0), back]),
                Fill::Flat(tone::shift(shade, if up { 0.022 } else { -0.022 }, 1.0, 0.0)),
            ) {
                q.opacity = 0.3;
            }
        }
    }
    out.units.push(unit);
}

/// The window's opening and its panes, in the wall's plane.
struct Opening {
    x: (f64, f64),
    y: (f64, f64),
    z: f64,
    panes: Vec<[f64; 4]>,
}

fn opening(ctx: &Ctx, t: &Thing) -> Opening {
    let p = ctx.at(&t.id);
    let (w, h) = (t.num("width"), t.num("height"));
    let (x0, y0) = (p.at.x - w * 0.5, p.at.y);
    let (cols, rows) = (t.num("columns").round().max(1.0), t.num("rows").round().max(1.0));
    let (rim, bar) = (3.6, 2.0);
    let (iw, ih) = (w - 2.0 * rim, h - 2.0 * rim);
    let (pw, ph) = ((iw - bar * (cols - 1.0)) / cols, (ih - bar * (rows - 1.0)) / rows);
    let mut panes = vec![];
    for r in 0..rows as usize {
        for c in 0..cols as usize {
            let (a, b) = (x0 + rim + (pw + bar) * c as f64, y0 + rim + (ph + bar) * r as f64);
            panes.push([a, b, a + pw, b + ph]);
        }
    }
    Opening { x: (x0, x0 + w), y: (y0, y0 + h), z: p.at.z, panes }
}

/// The sun comes in only when it stands behind the wall.
pub fn beam(ctx: &Ctx) -> Option<Beam> {
    let t = ctx.scene.first("window").filter(|t| t.flag("beam"))?;
    if ctx.light.dir.z > -0.08 || ctx.light.contrast() < 0.8 {
        return None;
    }
    let o = opening(ctx, t);
    Some(Beam { z: o.z, panes: o.panes })
}

pub fn window(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let o = opening(ctx, t);
    let p = ctx.painter();
    let ink = ctx.look.family == Family::Ink;
    let mut unit = Unit::new(t.id.clone(), "Window", Plane::Backdrop, ctx.depth(v3((o.x.0 + o.x.1) * 0.5, o.y.0, o.z)));
    let deep = 9.0;
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64, z: f64| quad(v3(x0, y0, z), v3(x1, y0, z), v3(x1, y1, z), v3(x0, y1, z));
    let sky = ctx.palette.role("sky");
    let bright = ctx.light.contrast() > 0.8;
    // Looking out into the light: the brightest shape in the picture, but still a colour.
    let glow =
        |k: f64| if ink { ctx.look.paper } else { tone::mix(ctx.light.on(sky, if bright { 0.85 } else { 0.5 }, 1.25), ctx.light.key_color(), k) };
    let (top, foot) = (ctx.cam.see(v3(o.x.0, o.y.1, o.z)), ctx.cam.see(v3(o.x.0, o.y.0, o.z)));
    let (Some(top), Some(foot)) = (top, foot) else { return };
    let fill = if ctx.narrative() {
        Fill::Linear { from: top.at, to: foot.at, stops: vec![(0.0, glow(0.05), 1.0), (0.6, glow(0.45), 1.0), (1.0, glow(0.62), 1.0)] }
    } else {
        Fill::Flat(glow(0.3))
    };
    unit.add("outside", "Daylight", Role::Mass, poly(ctx, &rect(o.x.0, o.y.0, o.x.1, o.y.1, o.z)), fill);
    outlook(ctx, t, &o, &mut unit);
    let frame = t.color("color").unwrap_or_else(|| tone::mix(ctx.palette.role("stone"), ctx.palette.role("wood"), 0.30));
    // Bars against the light are dark, with a lit inner edge on the side the sun comes past.
    let bar = |ctx: &Ctx, key: String, name: &str, r: [f64; 4], unit: &mut Unit| {
        let face = rect(r[0], r[1], r[2], r[3], o.z + 1.5);
        let mut f = Form::new(key, name, poly(ctx, &face), frame, 0.10).open(0.72);
        f.edges.push(crate::paint::Edge { pts: ctx.seen(&[face[0], face[3]]), weight: 0.7 });
        f.edges.push(crate::paint::Edge { pts: ctx.seen(&[face[1], face[2]]), weight: 0.55 });
        f.edges.push(crate::paint::Edge { pts: ctx.seen(&[face[0], face[1]]), weight: 0.7 });
        ctx.painter().form(unit, &f);
        if bright && !ink && !ctx.minimal() {
            let e = 0.7;
            let upright = r[3] - r[1] > r[2] - r[0];
            let lit = if upright { rect(r[2] - e, r[1], r[2], r[3], o.z + 1.6) } else { rect(r[0], r[1], r[2], r[1] + e, o.z + 1.6) };
            unit.add(
                format!("{name}Light{}", unit.pieces.len()),
                "Light on the bar",
                Role::Detail,
                poly(ctx, &lit),
                Fill::Flat(p.tone(frame, 0.85, 1.1, 0.0)),
            );
        }
    };
    let (rim, half) = (3.6, 1.0);
    let cols = t.num("columns").round().max(1.0) as usize;
    let rows = t.num("rows").round().max(1.0) as usize;
    for r in 1..rows {
        if let Some(q) = o.panes.get(r * cols) {
            bar(ctx, format!("rail{r}"), "Rail", [o.x.0 + rim, q[1] - 2.0 * half, o.x.1 - rim, q[1]], &mut unit);
        }
    }
    for c in 1..cols {
        if let Some(q) = o.panes.get(c) {
            bar(ctx, format!("post{c}"), "Post", [q[0] - 2.0 * half, o.y.0 + rim, q[0], o.y.1 - rim], &mut unit);
        }
    }
    bar(ctx, "frameLeft".into(), "Frame", [o.x.0, o.y.0, o.x.0 + rim, o.y.1], &mut unit);
    bar(ctx, "frameRight".into(), "Frame", [o.x.1 - rim, o.y.0, o.x.1, o.y.1], &mut unit);
    bar(ctx, "frameTop".into(), "Frame", [o.x.0, o.y.1 - rim, o.x.1, o.y.1], &mut unit);
    bar(ctx, "frameFoot".into(), "Frame", [o.x.0, o.y.0, o.x.1, o.y.0 + rim], &mut unit);
    // The wall's thickness: the reveal across from the sun takes its light.
    let wall = ctx.scene.first("wall").and_then(|t| t.color("color")).unwrap_or_else(|| ctx.palette.role("wall"));
    let s = ctx.light.dir.x;
    let (lx, rx) = (if s > 0.0 { 0.8 } else { 0.05 }, if s < 0.0 { 0.8 } else { 0.05 });
    let lit = |k: f64| if bright { k } else { k * 0.5 + 0.2 };
    let side = |x: f64| quad(v3(x, o.y.0, o.z), v3(x, o.y.1, o.z), v3(x, o.y.1, o.z + deep), v3(x, o.y.0, o.z + deep));
    p.form(&mut unit, &Form::new("revealLeft", "Reveal", poly(ctx, &side(o.x.0)), wall, lit(lx)));
    p.form(&mut unit, &Form::new("revealRight", "Reveal", poly(ctx, &side(o.x.1)), wall, lit(rx)));
    // The sill.
    let (a, b) = (o.x.0 - 5.0, o.x.1 + 5.0);
    let (y, z1) = (o.y.0, o.z + deep + 5.0);
    let sill_top = quad(v3(a, y, o.z), v3(b, y, o.z), v3(b, y, z1), v3(a, y, z1));
    let sill_front = quad(v3(a, y, z1), v3(b, y, z1), v3(b, y - 3.0, z1), v3(a, y - 3.0, z1));
    let mut top = Form::new("sill", "Sill", poly(ctx, &sill_top), frame, lit(1.0));
    top.edges.push(crate::paint::Edge { pts: ctx.seen(&[v3(a, y, z1), v3(b, y, z1)]), weight: 0.8 });
    p.form(&mut unit, &top);
    let mut front = Form::new("sillFront", "Sill edge", poly(ctx, &sill_front), frame, 0.10).open(0.8);
    front.edges.push(crate::paint::Edge { pts: ctx.seen(&[v3(a, y - 3.0, z1), v3(b, y - 3.0, z1)]), weight: 1.0 });
    p.form(&mut unit, &front);
    if t.flag("curtain") {
        curtain(ctx, &o, deep, &mut unit);
    }
    out.units.push(unit);
}

/// What is outside, kept to a few pale shapes: it is seen past the light and must not compete.
fn outlook(ctx: &Ctx, t: &Thing, o: &Opening, unit: &mut Unit) {
    let what = t.word("outlook");
    if what == "light" || !ctx.shows(0.25) {
        return;
    }
    let open = curve::polygon(&ctx.cam.polygon(&[v3(o.x.0, o.y.0, o.z), v3(o.x.1, o.y.0, o.z), v3(o.x.1, o.y.1, o.z), v3(o.x.0, o.y.1, o.z)]));
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/outlook", t.id));
    let p = ctx.painter();
    let sky = ctx.light.on(ctx.palette.role("sky"), 0.85, 1.25);
    let (w, h) = (o.x.1 - o.x.0, o.y.1 - o.y.0);
    for (row, (rise, n, fade)) in [(0.40, 5, 0.86), (0.24, 6, 0.70)].into_iter().enumerate() {
        // One soft mass for each depth, its top made of overlapping crowns.
        let lumps: Vec<vansoncraft_geom::PathData> = (0..=n)
            .filter_map(|j| {
                let r = w * c.range(0.12, 0.20);
                let q = ctx.cam.see(v3(o.x.0 + w * f64::from(j) / f64::from(n), o.y.0 + h * rise * c.range(0.55, 1.0) - r * 0.5, o.z))?;
                let foot = ctx.cam.see(v3(o.x.0 + w * f64::from(j) / f64::from(n), o.y.0 - r, o.z))?;
                Some(curve::round_hull(&[(q.at, r * q.scale), (foot.at, r * 1.2 * q.scale)]))
            })
            .collect();
        let green = tone::mix(p.tone(ctx.palette.role("leaf"), 0.75, 1.1, 0.0), sky, fade);
        unit.add(format!("trees{}", row + 1), "Garden, far off", Role::Detail, within(&crate::paint::union(&lumps), &open), Fill::Flat(green));
    }
}

/// A light curtain drawn to the side away from the subject, in a few hanging folds.
fn curtain(ctx: &Ctx, o: &Opening, deep: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let left = o.x.0 + o.x.1 < 0.0;
    let color = ctx.palette.role("petal");
    let z = o.z + deep + 1.0;
    let w = (o.x.1 - o.x.0) * 0.30;
    let start = if left { o.x.0 - 7.0 } else { o.x.1 + 7.0 - w };
    let d = Drift::new(ctx.scene.seed, "curtain");
    let folds = 5;
    for i in 0..folds {
        let edge = |k: f64| -> Vec<Point> {
            ctx.seen(
                &steps(14)
                    .map(|t| {
                        let x = start + w * k + w * 0.05 * d.at(t * 0.8 + k * 3.0) * t;
                        v3(x, o.y.1 + 8.0 - (o.y.1 - o.y.0 + 22.0) * t, z)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let (a, b) = (f64::from(i) / f64::from(folds), f64::from(i + 1) / f64::from(folds));
        let (l, mut r) = (edge(a), edge(b));
        r.reverse();
        let lit = if i % 2 == 0 { 0.75 } else { 0.35 };
        p.form(unit, &Form::new(format!("fold{}", i + 1), "Curtain fold", curve::outline(&[l.clone(), r]), color, lit).edge(l, 0.5));
    }
}

/// The table: boards side by side, each its own piece of wood, with grain along it.
pub fn table(ctx: &Ctx, t: &Thing, out: &mut Out) {
    if !super::holds_subject(ctx.scene, t) {
        return super::props::whole_table(ctx, t, out);
    }
    let place = ctx.at(&t.id);
    let y = place.top.unwrap_or(place.at.y);
    let (hw, hd) = (place.half.x, place.half.z);
    let color = ctx.role(t, "color", "ground");
    let p = ctx.painter();
    let mut unit = Unit::new(t.id.clone(), "Table", Plane::Ground, ctx.depth(place.at));
    let c = |x: f64, z: f64, y: f64| place.at + v3(x, 0.0, z).turned(UP, place.turn) + UP * (y - place.at.y);
    let n = t.num("planks").round().max(1.0) as usize;
    let wear = t.num("wear");
    let ink = ctx.look.family == Family::Ink;
    for i in 0..n {
        let (z0, z1) = (-hd + 2.0 * hd * i as f64 / n as f64, -hd + 2.0 * hd * (i + 1) as f64 / n as f64);
        let mut chance = Chance::new(ctx.scene.seed, &format!("{}/plank{i}", t.id));
        // No two boards are the same wood.
        let own = tone::shift(color, 0.030 * chance.lean(), 1.0 + 0.1 * chance.lean(), 4.0 * chance.lean());
        let face = poly(ctx, &quad(c(-hw, z0, y), c(hw, z0, y), c(hw, z1, y), c(-hw, z1, y)));
        let up = ctx.light.dir.y.max(0.0);
        let lit = 0.25 + 1.15 * up;
        let key = format!("board{}", i + 1);
        p.form(&mut unit, &Form::new(key.clone(), "Board", within(&face, &ctx.page()), own, lit));
        if ctx.minimal() {
            continue;
        }
        grain(ctx, &key, &|x, z| c(x, z, y), (hw, z0, z1), own, lit, wear, &mut unit);
        if i > 0 {
            // The gap between boards: a dark line, lit along its far lip.
            let gap: Vec<V3> = steps(8).map(|s| c(-hw + 2.0 * hw * s, z0, y)).collect();
            let pts = ctx.seen(&gap);
            let w = 0.32 * ctx.cam.scale_at(c(0.0, z0, y));
            let dark = if ink { ctx.look.ink } else { p.tone(own, 0.02, 0.45, 0.0) };
            unit.line(
                format!("gap{i}"),
                "Gap between boards",
                Role::Detail,
                &pts,
                dark,
                w.max(ctx.look.pen * 0.6),
                &[(0.0, 0.8), (0.22, 1.2), (0.45, 0.7), (0.7, 1.15), (1.0, 0.9)],
            );
            if !ink {
                let lip: Vec<V3> = gap.iter().map(|q| *q + FRONT * 0.45).collect();
                unit.line(
                    format!("lip{i}"),
                    "Lit board edge",
                    Role::Detail,
                    &ctx.seen(&lip),
                    p.tone(tone::shift(own, 0.05, 1.0, 0.0), lit * 1.1, 1.05, 0.0),
                    ctx.look.pen * 0.7,
                    &[],
                );
            }
        }
    }
    // The front edge, in its own shade.
    let thick = 3.6;
    let front = poly(ctx, &quad(c(-hw, hd, y), c(hw, hd, y), c(hw, hd, y - thick), c(-hw, hd, y - thick)));
    let facing = ctx.light.dir.dot(FRONT.turned(UP, place.turn)).max(0.0);
    let mut f = Form::new("edge", "Table edge", within(&front, &ctx.page()), color, 0.08 + facing).open(0.8);
    f.edges.push(crate::paint::Edge { pts: ctx.seen(&[c(-hw, hd, y), c(hw, hd, y)]), weight: 0.9 });
    f.edges.push(crate::paint::Edge { pts: ctx.seen(&[c(-hw, hd, y - thick), c(hw, hd, y - thick)]), weight: 1.2 });
    p.form(&mut unit, &f);
    let under = poly(
        ctx,
        &quad(
            c(-hw * 2.0, hd - 4.0, y - thick),
            c(hw * 2.0, hd - 4.0, y - thick),
            c(hw * 2.0, hd - 4.0, y - 140.0),
            c(-hw * 2.0, hd - 4.0, y - 140.0),
        ),
    );
    if !ink {
        unit.pieces.insert(
            0,
            crate::paint::Piece {
                key: "under".into(),
                name: "Under the table".into(),
                path: within(&under, &ctx.page()),
                fill: Fill::Flat(p.tone(color, 0.0, 0.32, 0.0)),
                mark: None,
                opacity: 1.0,
                blend: vansoncraft_color::BlendMode::Normal,
                role: Role::Tone,
            },
        );
        unit.pieces.retain(|q| !q.path.is_empty());
    }
    out.units.push(unit);
}

/// Grain runs along a board and parts round a knot. `at` maps the board's own x and z to space.
#[expect(clippy::too_many_arguments, reason = "a board: where, how large, what wood, how lit, how worn")]
pub fn grain(
    ctx: &Ctx,
    key: &str,
    at: &dyn Fn(f64, f64) -> V3,
    (hw, z0, z1): (f64, f64, f64),
    wood: vansoncraft_color::Color,
    lit: f64,
    wear: f64,
    unit: &mut Unit,
) {
    if wear < 0.02 {
        return;
    }
    let p = ctx.painter();
    let ink = ctx.look.family == Family::Ink;
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/{key}/grain", unit.key));
    let d = Drift::new(ctx.scene.seed, &format!("{}/{key}/grain", unit.key));
    let wide = z1 - z0;
    let knot = (c.range(-0.7, 0.7) * hw, z0 + wide * c.range(0.35, 0.65), wide * 0.075);
    let has_knot = c.unit() < 0.2 + 0.4 * wear;
    let n = (4.0 + wear * 9.0) as usize;
    let dark = if ink { ctx.look.ink } else { p.tone(tone::shift(wood, -0.05, 1.06, -3.0), lit * 0.92, 0.95, 0.0) };
    let pale = p.tone(tone::shift(wood, 0.035, 0.95, 3.0), lit, 1.0, 0.0);
    for i in 0..n {
        let k = (i as f64 * 0.618_034 + 0.13).fract();
        let (from, long) = (c.range(-1.0, 0.45), c.range(0.35, 1.1));
        if !ctx.shows(0.28 + 0.66 * i as f64 / n as f64) {
            break;
        }
        let z = z0 + wide * (0.07 + 0.86 * k);
        let line: Vec<V3> = steps(26)
            .map(|s| {
                let x = (from + long * s).min(1.0) * hw;
                let mut zz = z + wide * 0.05 * d.at(x / hw * 2.2 + k * 11.0);
                if has_knot {
                    let (dx, dz) = ((x - knot.0) / (knot.2 * 3.4), (zz - knot.1) / knot.2);
                    let push = (-(dx * dx)).exp();
                    zz += push * knot.2 * 1.25 * if dz >= 0.0 { 1.0 } else { -1.0 } * (-(dz.abs() - 0.4).max(0.0) * 0.55).exp();
                }
                at(x, crate::space::between(zz, z0 + wide * 0.02, z1 - wide * 0.02))
            })
            .collect();
        let w = ctx.look.pen * if ink { 0.35 } else { c.range(0.5, 1.5) };
        let color = if !ink && i % 4 == 3 { pale } else { dark };
        unit.line(
            format!("{key}.grain{}", i + 1),
            "Grain",
            Role::Detail,
            &ctx.seen(&line),
            color,
            w,
            &[(0.0, 0.05), (0.2, 0.9), (0.5, 0.45), (0.8, 1.0), (1.0, 0.05)],
        );
    }
    if has_knot && ctx.shows(0.55) {
        for (i, r) in [1.0, 0.55].iter().enumerate() {
            let ring: Vec<V3> = (0..24)
                .map(|j| {
                    let a = std::f64::consts::TAU * f64::from(j) / 24.0;
                    let r = r * (1.0 + 0.16 * (a * 2.0 + knot.0).sin() + 0.10 * (a * 3.0 + knot.1).cos());
                    let (s, k) = a.sin_cos();
                    at(knot.0 + knot.2 * 1.5 * r * k, knot.1 + knot.2 * 0.75 * r * s)
                })
                .collect();
            let col = if ink { ctx.look.ink } else { p.tone(tone::shift(wood, -0.07 - 0.05 * i as f64, 1.0, -5.0), lit * 0.85, 0.9, 0.0) };
            unit.add(
                format!("{key}.knot{}", i + 1),
                "Knot",
                Role::Detail,
                curve::ring(&ctx.seen(&ring)),
                if ink && i == 0 { Fill::Flat(tone::mix(ctx.look.paper, ctx.look.ink, 0.35)) } else { Fill::Flat(col) },
            );
        }
    }
}

/// Where the sun has to come through the wall to reach `p`.
pub fn way_in(light: V3, p: V3, z: f64) -> Option<(f64, f64)> {
    (light.z < -0.05).then(|| {
        let t = (z - p.z) / light.z;
        (p.x + light.x * t, p.y + light.y * t)
    })
}
