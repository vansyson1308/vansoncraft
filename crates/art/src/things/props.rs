//! Things people sit on, carry, hold and stand in front of, each built from the solids it is made
//! of in life: a bench is slats on legs, a paper boat is folds, an umbrella is ribs and panels.

use vansoncraft_color::Color;
use vansoncraft_geom::Point;

use crate::chance::{Chance, Drift};
use crate::compile::{Ctx, Out, Placed, facing};
use crate::curve::{self, steps};
use crate::paint::{Edge, Family, Fill, Form, Plane, Role, Unit, minus, union, within};
use crate::scene::Thing;
use crate::solid::{self, Block};
use crate::space::{UP, V3, v3};
use crate::tone;

/// A thing's own frame: `(right, up, front)` centimetres from the middle of its foot.
struct Local {
    at: V3,
    axes: [V3; 3],
}

impl Local {
    fn new(p: &Placed) -> Self {
        let (r, f) = facing(p.turn);
        Self { at: p.at, axes: [r, UP, f] }
    }
    fn at(&self, x: f64, y: f64, z: f64) -> V3 {
        let [r, u, f] = self.axes;
        self.at + r * x + u * y + f * z
    }
    fn block(&self, mid: (f64, f64, f64), half: (f64, f64, f64), round: f64) -> Block {
        Block { mid: self.at(mid.0, mid.1, mid.2), axes: self.axes, half: v3(half.0, half.1, half.2), round, taper: 1.0 }
    }
}

/// The depth something that carries others is painted at: behind whatever is on it.
pub fn behind(ctx: &Ctx, p: &Placed) -> f64 {
    p.corners().iter().map(|c| ctx.depth(*c)).fold(f64::MIN, f64::max)
}

fn cast_box(ctx: &Ctx, out: &mut Out, id: &str, b: &Block) {
    ctx.cast(out, id, &b.corners());
}

/// A board's own shade of the wood.
fn board(c: Color, chance: &mut Chance) -> Color {
    tone::shift(c, 0.022 * chance.lean(), 1.0, 4.0 * chance.lean())
}

pub fn bench(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let l = Local::new(&place);
    let p = ctx.painter();
    let (hw, h, hd) = (t.num("length") * 0.5, t.num("height"), t.num("depth") * 0.5);
    let wood = ctx.role(t, "color", "wood");
    let iron = ctx.palette.role("metal");
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/boards", t.id));
    let mut u = Unit::new(t.id.clone(), "Bench", Plane::Subject, behind(ctx, &place) + 2.0);
    let thick = 2.0;
    let legs = [-0.80, 0.80];
    let mut parts: Vec<(String, &str, Block, Color)> = vec![];
    for (n, q) in legs.into_iter().enumerate() {
        parts.push((format!("backLeg{}", n + 1), "Leg", l.block((q * hw, h * 0.5 - thick, -hd + 3.0), (2.2, h * 0.5 - thick, 2.2), 0.5), iron));
    }
    if t.flag("back") {
        for (n, q) in legs.into_iter().enumerate() {
            parts.push((format!("post{}", n + 1), "Back post", l.block((q * hw, h + 18.0, -hd + 1.0), (2.0, 20.0, 1.6), 0.5), iron));
        }
        for (n, y) in [16.0, 30.0].into_iter().enumerate() {
            parts.push((format!("rest{}", n + 1), "Back slat", l.block((0.0, h + y, -hd + 3.4), (hw, 4.6, 1.2), 0.7), board(wood, &mut c)));
        }
    }
    let n = 4;
    for i in 0..n {
        let w = hd * 2.0 / f64::from(n);
        let z = -hd + w * (f64::from(i) + 0.5);
        parts.push((format!("slat{}", i + 1), "Seat slat", l.block((0.0, h - thick, z), (hw, thick, w * 0.5 - 0.6), 0.6), board(wood, &mut c)));
    }
    for (n, q) in legs.into_iter().enumerate() {
        parts.push((format!("frontLeg{}", n + 1), "Leg", l.block((q * hw, h * 0.5 - thick, hd - 4.0), (2.2, h * 0.5 - thick, 2.2), 0.5), iron));
    }
    for (key, name, b, color) in &parts {
        p.form(&mut u, &solid::block(ctx, key, name, b, *color));
        cast_box(ctx, out, &t.id, b);
    }
    // Grain on the seat only where the eye rests: the front two slats and the back rest.
    if !ctx.minimal() {
        for (i, y, z0, z1) in [(3, h, hd * 0.5 + 0.6, hd - 0.6), (2, h, 0.6, hd * 0.5 - 0.6)] {
            let lit = 0.10 + ctx.lit(l.at(0.0, h, 0.0), UP, 0.0) * 0.92;
            super::room::grain(ctx, &format!("slat{i}"), &|x, z| l.at(x, y, z), (hw, z0, z1), wood, lit, t.num("wear") * 0.6, &mut u);
        }
    }
    out.units.push(u);
}

/// A table seen from across the room: legs, rails and a top. (Under a still life only its boards
/// show: `room::table`.)
pub fn whole_table(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let l = Local::new(&place);
    let p = ctx.painter();
    let (hw, h, hd) = (place.half.x, t.num("height"), place.half.z);
    let wood = ctx.role(t, "color", "ground");
    let leg_wood = tone::shift(wood, -0.05, 1.0, 0.0);
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/boards", t.id));
    let mut u = Unit::new(t.id.clone(), "Table", Plane::Subject, behind(ctx, &place) + 2.0);
    let thick = 1.6;
    let (a, b, w) = (hw * 0.93, hd * 0.86, 2.6);
    let leg = |x: f64, z: f64| l.block((x, (h - thick * 2.0) * 0.5, z), (w, (h - thick * 2.0) * 0.5, w), 0.6);
    let rail = h - thick * 2.0 - 5.0;
    let mut parts: Vec<(String, &str, Block, Color)> = vec![
        ("backLeg1".into(), "Leg", leg(-a, -b), leg_wood),
        ("backLeg2".into(), "Leg", leg(a, -b), leg_wood),
        ("backRail".into(), "Rail", l.block((0.0, rail, -b), (a, 5.0, 1.2), 0.4), leg_wood),
        ("sideRail1".into(), "Rail", l.block((-a, rail, 0.0), (1.2, 5.0, b), 0.4), leg_wood),
        ("sideRail2".into(), "Rail", l.block((a, rail, 0.0), (1.2, 5.0, b), 0.4), leg_wood),
        ("frontRail".into(), "Rail", l.block((0.0, rail, b), (a, 5.0, 1.2), 0.4), leg_wood),
        ("frontLeg1".into(), "Leg", leg(-a, b), leg_wood),
        ("frontLeg2".into(), "Leg", leg(a, b), leg_wood),
    ];
    let n = t.num("planks").round().clamp(1.0, 12.0) as usize;
    let each = hd * 2.0 / n as f64;
    for i in 0..n {
        let z = -hd + each * (i as f64 + 0.5);
        parts.push((format!("board{}", i + 1), "Board", l.block((0.0, h - thick, z), (hw, thick, each * 0.5 - 0.15), 0.4), board(wood, &mut c)));
    }
    for (key, name, b, color) in &parts {
        p.form(&mut u, &solid::block(ctx, key, name, b, *color));
        cast_box(ctx, out, &t.id, b);
    }
    out.note(&t.id, "contact", true, "stands on four legs");
    out.units.push(u);
}

/// Points of a rounded slab, slightly out of true with age.
pub fn chair(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let age = t.num("age");
    let mut c = Chance::new(ctx.scene.seed, &format!("{}/age", t.id));
    let mut l = Local::new(&place);
    // An old chair has racked: everything above the floor leans a little together.
    let rack = age * 2.4;
    let [r, up, f] = l.axes;
    l.axes = [r, up.turned(f, rack), f];
    let p = ctx.painter();
    let (seat, hw, back) = (t.num("seat"), t.num("width") * 0.5, t.num("back"));
    let hd = hw * 0.95;
    let wood = ctx.role(t, "color", "wood");
    let mut u = Unit::new(t.id.clone(), "Chair", Plane::Subject, ctx.depth(place.at));
    let w = 1.9;
    // Legs splay outward; one on an old chair has worn shorter.
    let leg = |x: f64, z: f64, top: f64, short: f64| -> Block {
        let (foot, head) = (l.at(x * 1.10, short, z * 1.08), l.at(x, top, z));
        let ax = (head - foot).unit();
        let side = (r - ax * r.dot(ax)).unit();
        Block { mid: (foot + head) * 0.5, axes: [side, ax, side.cross(ax)], half: v3(w, foot.dist(head) * 0.5, w), round: 0.7, taper: 1.12 }
    };
    let (a, b) = (hw - w, hd - w);
    let mut parts: Vec<(String, &str, Block)> = vec![];
    parts.push(("backLeg1".into(), "Leg", leg(-a, -b, seat, 0.0)));
    parts.push(("backLeg2".into(), "Leg", leg(a, -b, seat, 0.0)));
    parts.push(("railBack".into(), "Stretcher", l.block((0.0, seat * 0.42, -b), (a, 1.1, 0.9), 0.5)));
    if back > 4.0 {
        let lean = |x: f64| -> Block {
            let (foot, head) = (l.at(x, seat - 1.0, -b), l.at(x * 0.98, seat + back, -b - back * 0.16));
            let ax = (head - foot).unit();
            let side = (r - ax * r.dot(ax)).unit();
            Block {
                mid: (foot + head) * 0.5,
                axes: [side, ax, side.cross(ax)],
                half: v3(w * 0.95, foot.dist(head) * 0.5, w * 0.85),
                round: 0.8,
                taper: 0.88,
            }
        };
        let rail = |y: f64, tall: f64, off: f64| -> Block {
            let k = (y - seat) / back;
            let mut b0 = l.block((0.0, y, -b - back * 0.16 * k + 0.4), (a, tall, 1.0), 0.8);
            b0.axes = [b0.axes[0].turned(f, off), b0.axes[1].turned(f, off), f];
            b0
        };
        let slats = 3;
        for i in 0..slats {
            // Age slips one slat out of line, and it stays there.
            let off = if i == 1 { age * 5.5 } else { age * 0.8 * c.lean() };
            parts.push((format!("slat{}", i + 1), "Back slat", rail(seat + back * (0.34 + 0.27 * f64::from(i)), back * 0.062, off)));
        }
        parts.push(("post1".into(), "Back post", lean(-a)));
        parts.push(("post2".into(), "Back post", lean(a)));
    }
    parts.push(("railLeft".into(), "Stretcher", l.block((-a, seat * 0.30, 0.0), (0.9, 1.1, b), 0.5)));
    parts.push(("railRight".into(), "Stretcher", l.block((a, seat * 0.30, 0.0), (0.9, 1.1, b), 0.5)));
    parts.push(("frontLeg1".into(), "Leg", leg(-a, b, seat, 0.0)));
    parts.push(("frontLeg2".into(), "Leg", leg(a, b, seat, age * 1.2)));
    parts.push(("apron".into(), "Apron", l.block((0.0, seat - 5.0, b), (a, 2.4, 0.9), 0.4)));
    parts.push(("seat".into(), "Seat", l.block((0.0, seat - 0.6, 0.0), (hw + 1.0, 1.7, hd + 1.0), 1.3)));
    for (key, name, b) in &parts {
        p.form(&mut u, &solid::block(ctx, key, name, b, board(wood, &mut c)));
        cast_box(ctx, out, &t.id, b);
    }
    // Years of sitting have worn the seat pale in the middle, off-centre.
    if ctx.shows(0.35) && !ctx.minimal() {
        let y = seat + 1.12;
        let lit = 0.10 + ctx.lit(l.at(0.0, y, 0.0), UP, 0.0) * 0.92;
        super::room::grain(ctx, "seat", &|x, z| l.at(x, y, z), (hw * 0.94, -hd * 0.9, hd * 0.9), wood, lit, 0.5, &mut u);
        if age > 0.25 && ctx.narrative() {
            let d = Drift::new(ctx.scene.seed, "wear");
            let ring: Vec<V3> = (0..28)
                .map(|i| {
                    let (s, k) = (std::f64::consts::TAU * f64::from(i) / 28.0).sin_cos();
                    let q = 1.0 + 0.12 * d.at(f64::from(i) * 0.3);
                    l.at(1.5 + hw * 0.55 * k * q, y, 2.0 + hd * 0.48 * s * q)
                })
                .collect();
            if let Some(q) = u.add(
                "worn",
                "Worn seat",
                Role::Detail,
                curve::ring(&ctx.seen(&ring)),
                Fill::Flat(p.tone(tone::shift(wood, 0.09, 0.75, 4.0), lit, 1.0, 0.0)),
            ) {
                q.opacity = 0.30 + 0.35 * age;
            }
        }
    }
    if t.flag("cushion") {
        let cloth = ctx.palette.role("cloth");
        let balls: Vec<(V3, f64)> =
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, z)| (l.at(x * hw * 0.66, seat + 3.6, z * hd * 0.62), 2.7)).collect();
        let outline = curve::round_hull(&balls.iter().map(|b| solid::ball_at(ctx, b.0, b.1)).collect::<Vec<_>>());
        let mid = l.at(0.0, seat + 4.0, 0.0);
        p.form(
            &mut u,
            &solid::rounded(ctx, Form::new("cushion", "Cushion", outline.clone(), cloth, 0.8), mid, 3.0 * ctx.cam.scale_at(mid))
                .edged(solid::away(ctx), 1.0),
        );
        // The dent of whoever sat there last.
        let dent: Vec<V3> = (0..24)
            .map(|i| {
                let (s, k) = (std::f64::consts::TAU * f64::from(i) / 24.0).sin_cos();
                l.at(hw * 0.40 * k, seat + 6.0, hd * 0.34 * s)
            })
            .collect();
        u.add(
            "dent",
            "The dent someone left",
            Role::Tone,
            within(&curve::ring(&ctx.seen(&dent)), &outline),
            Fill::Flat(p.tone(cloth, 0.22, 0.8, 0.0)),
        );
    }
    out.note(&t.id, "contact", true, "its four feet stand on the floor");
    out.units.push(u);
}

/// A paper boat, by its folds: two hull sides that meet at bow and stern, and the peak between.
pub fn boat(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let l = Local::new(&place);
    let p = ctx.painter();
    let s = t.num("size");
    let wet = t.num("wet");
    // Held near a lamp, thin paper takes its colour and lets some of it through.
    let warm = super::holder(ctx.scene, t)
        .and_then(|f| {
            let r = super::figure::solve(ctx.scene, f, ctx.placed);
            r.lamp(f).map(|l| (1.0 - l.dist(place.middle()) / (r.tall() * 0.55)).clamp(0.0, 1.0))
        })
        .unwrap_or(0.0);
    let paper = tone::mix(ctx.role(t, "color", "paper"), ctx.palette.role("glow"), 0.40 * warm);
    let q = |x: f64, y: f64, z: f64| {
        // Soaked paper gives: the ends droop and the peak leans.
        let droop = wet * 0.055 * (x.abs() * 2.0).powi(2);
        l.at((x + wet * 0.05 * (y - 0.28).max(0.0) * 2.0) * s, (y - droop).max(0.0) * s, z * s)
    };
    let mut u = Unit::new(t.id.clone(), "Paper boat", Plane::Subject, ctx.depth(place.at + l.axes[2] * (s * 0.2)) - s * 0.3);
    let (bow, stern) = (q(-0.52, 0.31, 0.0), q(0.52, 0.31, 0.0));
    let side = |z: f64| [bow, q(-0.27, 0.0, z * 0.45), q(0.27, 0.0, z * 0.45), stern, q(0.0, 0.225, z)];
    let front = l.axes[2];
    let face = |key: &str, name: &str, pts: &[V3], n: V3, thin: f64| {
        let mut f = solid::sheet(ctx, key, name, pts, n, paper, thin);
        f.lit += 0.85 * warm;
        f
    };
    p.form(&mut u, &face("far", "Far side, inside", &side(-0.13), (front - UP * 0.5).unit(), 0.35).open(0.6));
    let (foot0, foot1, peak) = (q(-0.215, 0.215, 0.0), q(0.215, 0.215, 0.0), q(0.0, 0.60, 0.0));
    p.form(&mut u, &face("peakBack", "Peak, far fold", &[foot0, peak, foot1, q(0.0, 0.17, -0.07)], (front * -1.0 + UP * 0.3).unit(), 0.4));
    let mid = q(0.0, 0.17, 0.07);
    p.form(&mut u, &face("peakLeft", "Peak, left fold", &[foot0, peak, mid], (front - l.axes[0] * 0.75 + UP * 0.2).unit(), 0.4));
    p.form(&mut u, &face("peakRight", "Peak, right fold", &[mid, peak, foot1], (front + l.axes[0] * 0.75 + UP * 0.2).unit(), 0.4));
    let hull = side(0.13);
    let near = face("near", "Near side", &hull, (front + UP * 0.35).unit(), 0.3);
    let outline = near.outline.clone();
    p.form(&mut u, &near);
    if ctx.look.family != Family::Ink && ctx.shows(0.2) {
        // The turned-up brim catches the light.
        let brim = [bow, q(-0.40, 0.17, 0.05), q(0.0, 0.10, 0.12), q(0.40, 0.17, 0.05), stern, q(0.0, 0.225, 0.13)];
        let lit = 0.12 + ctx.lit(place.at, (front + UP * 0.8).unit(), 0.3) * 0.92 + 0.85 * warm;
        u.add(
            "brim",
            "Turned-up edge",
            Role::Tone,
            within(&curve::polygon(&ctx.cam.polygon(&brim)), &outline),
            Fill::Flat(p.tone(paper, (lit * 1.15 + 0.12).min(1.0), 1.1, 0.0)),
        );
        if wet > 0.05 {
            let soak = [
                q(-0.6, -0.1, 0.06),
                q(0.6, -0.1, 0.06),
                q(0.6, 0.07 + 0.10 * wet, 0.08),
                q(0.2, 0.05 + 0.13 * wet, 0.08),
                q(-0.1, 0.09 + 0.13 * wet, 0.08),
                q(-0.6, 0.05 + 0.12 * wet, 0.08),
            ];
            let ring = curve::ring(&ctx.seen(&soak));
            u.add(
                "soaked",
                "Soaked paper",
                Role::Tone,
                within(&ring, &outline),
                Fill::Flat(p.tone(tone::shift(paper, -0.10, 1.0, 0.0), 0.32 + 0.6 * warm, 0.95, 0.0)),
            );
        }
    }
    let pts: Vec<V3> = hull.iter().chain(&side(-0.13)).chain(&[peak]).copied().collect();
    ctx.cast(out, &t.id, &pts);
    let held = ctx.scene.things.iter().find(|f| f.said("holds") == Some(t.id.as_str()));
    out.note(
        &t.id,
        "contact",
        true,
        held.map_or("it rests on its flat bottom".to_string(), |f| format!("it rests in the hand of {}: move the hand and it goes along", f.id)),
    );
    out.units.push(u);
}

/// Where an umbrella's shaft goes: its hand, its top, and its direction.
pub fn umbrella_axis(ctx: &Ctx, t: &Thing) -> (V3, V3, f64) {
    let place = ctx.at(&t.id);
    let r = t.num("size") * 0.5;
    let holder = ctx.scene.things.iter().find(|f| f.said("holds") == Some(t.id.as_str()));
    let tilt = t.given("tilt").unwrap_or_else(|| {
        let over = t.said("over").map(|i| ctx.at(i).at - place.at);
        over.map_or(0.0, |d| (d.dot(ctx.cam.right()) * 0.45).clamp(-20.0, 20.0))
    });
    let dir = UP.turned(ctx.cam.toward(), -tilt).unit();
    // Whoever holds it has their head under it: the crown stands over the head, not before the face.
    let len = holder.map_or(r * 1.5, |f| {
        let (head, _, _) = super::figure::solve(ctx.scene, f, ctx.placed).wet_points();
        ((head.y - place.at.y + r * 0.62) / dir.y.max(0.5)).max(r * 0.9)
    });
    let foot = if holder.is_some() { place.at - dir * (r * 0.18) } else { place.at };
    (foot, foot + dir * len, r)
}

/// How far `p` lies inside what an umbrella keeps dry (cm; negative outside).
pub fn dry(ctx: &Ctx, t: &Thing, p: V3) -> f64 {
    let (foot, top, r) = umbrella_axis(ctx, t);
    let dir = (top - foot).unit();
    let wind = super::outdoors::rain_way(ctx);
    let c = top - dir * (r * 0.35);
    if p.y > c.y {
        return -r;
    }
    let k = (p.y - c.y) / wind.y.min(-0.05);
    let at = c + wind * k;
    r * 0.94 - v3(p.x - at.x, 0.0, p.z - at.z).len()
}

pub fn umbrella(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let p = ctx.painter();
    let (foot, top, r) = umbrella_axis(ctx, t);
    let dir = (top - foot).unit();
    let cloth = ctx.role(t, "color", "cloth");
    let n = t.num("ribs").round().clamp(5.0, 12.0) as usize;
    let (a, b) = dir.basis();
    let drop = r * 0.46;
    // The dome: down a rib, `s` 0 at the crown to 1 at its tip; `w` 0..1 between two ribs.
    let on = |i: f64, s: f64| {
        let ang = std::f64::consts::TAU * (i + 0.5) / n as f64;
        let (sn, cs) = ang.sin_cos();
        let slack = 1.0 - 0.085 * (std::f64::consts::PI * i.rem_euclid(1.0)).sin() * s * s;
        top + (a * cs + b * sn) * (r * (s * 1.45).sin() / 1.45_f64.sin() * slack)
            - dir * (drop * s * s * (1.0 - 0.10 * (std::f64::consts::PI * i.rem_euclid(1.0)).sin()))
    };
    let far = ctx.depth(top);
    let mut inside = Unit::new(format!("{}.inside", t.id), "Umbrella, inside", Plane::Subject, far + r);
    let mut canopy = Unit::new(format!("{}.canopy", t.id), "Umbrella, canopy", Plane::Subject, far - r);
    let mut shaft = Unit::new(format!("{}.shaft", t.id), "Umbrella, handle", Plane::Subject, ctx.depth(foot) - 0.6);
    for i in 0..n {
        let k = i as f64;
        let runs = [
            steps(8).map(|s| on(k, s)).collect::<Vec<_>>(),
            steps(8).map(|w| on(k + w * 0.9999, 1.0)).collect(),
            steps(8).map(|s| on(k + 0.9999, 1.0 - s)).collect(),
        ];
        let page: Vec<Vec<Point>> = runs.iter().map(|r| ctx.seen(r)).collect();
        let (mid, u0, u1) = (on(k + 0.5, 0.6), on(k + 0.5, 0.7) - on(k + 0.5, 0.5), on(k + 0.7, 0.6) - on(k + 0.3, 0.6));
        let mut nn = u0.cross(u1).unit();
        if nn.dot(dir) < 0.0 {
            nn = -nn;
        }
        let outward = nn.dot(ctx.cam.view_dir(mid)) > 0.0;
        let lit = if outward { 0.12 + ctx.lit(mid, nn, 0.0) * 0.9 } else { 0.10 + ctx.lit(mid, nn, 0.22) * 0.6 };
        let shape = curve::outline(&page);
        let mut f = Form::new(format!("panel{}", i + 1), "Panel", shape, tone::shift(cloth, if i % 2 == 0 { 0.012 } else { -0.012 }, 1.0, 0.0), lit)
            .open(if outward { 1.0 } else { 0.62 });
        if let (Some(rib), Some(hem)) = (page.first(), page.get(1)) {
            f.edges.push(Edge { pts: rib.clone(), weight: 0.5 });
            f.edges.push(Edge { pts: hem.clone(), weight: 1.1 });
        }
        f.flow = steps(9)
            .skip(2)
            .map(|s| ctx.seen(&steps(6).map(|w| on(k + w * 0.9999, s)).collect::<Vec<_>>()).into_iter().map(|q| (q, lit)).collect())
            .collect();
        p.form(if outward { &mut canopy } else { &mut inside }, &f);
    }
    let metal = ctx.palette.role("metal");
    p.form(&mut shaft, &solid::limb(ctx, "rod", "Shaft", &[(foot, 0.9), (top - dir * 1.0, 0.7)], metal));
    p.form(&mut shaft, &solid::limb(ctx, "grip", "Handle", &[(foot - dir * 5.0, 1.7), (foot + dir * 7.0, 1.5)], ctx.palette.role("wood")));
    let tip = solid::limb(ctx, "ferrule", "Tip", &[(top, 0.9), (top + dir * (r * 0.10), 0.5)], metal);
    p.form(&mut canopy, &tip);
    let rim: Vec<V3> = (0..n * 2).map(|i| on(i as f64 * 0.5, 1.0)).chain([top]).collect();
    ctx.cast(out, &t.id, &rim);
    for f in ctx.scene.things.iter().filter(|f| f.kind.id == "figure") {
        let r = super::figure::solve(ctx.scene, f, ctx.placed);
        let (head, l, right) = r.wet_points();
        let says = |k: f64| if k > 0.0 { "dry" } else { "in the rain" };
        out.note(
            &t.id,
            "shelter",
            true,
            format!(
                "{}: head {}, left shoulder {}, right shoulder {}",
                f.id,
                says(dry(ctx, t, head)),
                says(dry(ctx, t, l)),
                says(dry(ctx, t, right))
            ),
        );
    }
    out.units.extend([inside, shaft, canopy]);
}

/// A soft bag: it slumps over what it stands on, and its weight gathers low.
pub fn bag(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let l = Local::new(&place);
    let p = ctx.painter();
    let (s, w) = (t.num("size"), t.num("weight"));
    let cloth = ctx.role(t, "color", "cloth");
    let holder = ctx.scene.things.iter().find(|f| f.said("holds") == Some(t.id.as_str()));
    let mid = place.at + UP * (s * 0.5);
    let mut u = Unit::new(
        t.id.clone(),
        "Bag",
        Plane::Subject,
        holder.map_or(ctx.depth(mid), |f| {
            let r = super::figure::solve(ctx.scene, f, ctx.placed);
            let d = ctx.depth(r.chest());
            if ctx.depth(mid) > d { d + 2.0 } else { d - 2.0 }
        }),
    );
    let low = 0.30 + 0.07 * w;
    let balls = [
        (l.at(-s * low * 0.55, s * 0.27, s * 0.02), s * 0.27),
        (l.at(s * low * 0.55, s * 0.26, s * 0.02), s * 0.26),
        (l.at(-s * 0.13, s * 0.62, 0.0), s * (0.235 - 0.03 * w)),
        (l.at(s * 0.12, s * 0.64, 0.0), s * (0.225 - 0.03 * w)),
        (l.at(0.0, s * 0.86, 0.0), s * 0.13),
    ];
    let seen: Vec<(Point, f64)> = balls.iter().map(|b| solid::ball_at(ctx, b.0, b.1)).collect();
    let body = curve::round_hull(&seen);
    let f = solid::rounded(ctx, Form::new("body", "Bag", body.clone(), cloth, 0.8).far(ctx.far(mid)), mid, s * 0.36 * ctx.cam.scale_at(mid))
        .edged(solid::away(ctx), 1.1);
    p.form(&mut u, &f);
    // The flap, its buckle, and folds that run to the load.
    let facing = l.axes[2].dot(ctx.cam.view_dir(mid)) * if holder.is_some() { -1.0 } else { 1.0 };
    let front = |x: f64, y: f64| l.at(x * s, y * s, s * 0.30 * if holder.is_some() { -1.0 } else { 1.0 });
    if facing > -0.35 && ctx.shows(0.2) {
        let flap = [front(-0.5, 1.1), front(0.5, 1.1), front(0.42, 0.60), front(0.0, 0.50 - 0.02 * w), front(-0.42, 0.60)];
        let flap = within(&curve::polygon(&ctx.cam.polygon(&flap)), &body);
        let g = Form::new(
            "flap",
            "Flap",
            flap,
            tone::shift(cloth, 0.03, 1.0, 0.0),
            0.12 + ctx.lit(mid, (l.axes[2] * if holder.is_some() { -1.0 } else { 1.0 } + UP * 0.6).unit(), 0.0) * 0.8,
        );
        p.form(&mut u, &g);
        for (n, x) in [-0.18, 0.18].into_iter().enumerate() {
            let strap =
                curve::polygon(&ctx.cam.polygon(&[front(x - 0.028, 0.66), front(x + 0.028, 0.66), front(x + 0.030, 0.34), front(x - 0.030, 0.34)]));
            u.add(
                format!("buckle{}", n + 1),
                "Strap and buckle",
                Role::Detail,
                within(&strap, &body),
                Fill::Flat(p.tone(ctx.palette.role("wood"), 0.3, 0.9, 0.0)),
            );
        }
    }
    let ink = p.pen_color(cloth, 0.9, 0.0);
    // Folds hang where the load pulls, inside the cloth as it is seen.
    let (heavy, tight) = (solid::ball_at(ctx, l.at(0.0, s * 0.30, 0.0), s * 0.42), ctx.cam.right());
    for (n, (x0, x1, y)) in [(-0.62, -0.12, 0.10), (0.05, 0.60, 0.02), (-0.30, 0.22, -0.34)].into_iter().enumerate() {
        if ctx.shows(0.45 + 0.12 * n as f64) && !ctx.minimal() {
            let lean = tight.dot(l.axes[0]).signum();
            let line: Vec<Point> = steps(8)
                .map(|q| {
                    let x = (x0 + (x1 - x0) * q) * lean;
                    let sag = (0.10 + 0.12 * w) * (std::f64::consts::PI * q).sin();
                    Point::new(heavy.0.x + heavy.1 * x, heavy.0.y - heavy.1 * (y - sag))
                })
                .collect();
            u.line(format!("fold{}", n + 1), "Fold", Role::Detail, &line, ink, ctx.look.pen * 0.9, &[(0.0, 0.1), (0.45, 1.0), (1.0, 0.1)]);
        }
    }
    let ball: Vec<(V3, f64)> = balls.to_vec();
    ctx.cast_balls(out, &t.id, &ball);
    if let Some(f) = holder {
        straps(ctx, t, f, &l, s, cloth, out);
        out.note(&t.id, "contact", true, format!("it hangs from {} and its weight is counted in how they stand", f.id));
    } else {
        out.note(&t.id, "contact", true, "it slumps on its broad foot");
    }
    out.units.push(u);
}

/// Straps go from the bag over the shoulders to the hands that hold them.
fn straps(ctx: &Ctx, t: &Thing, holder: &Thing, l: &Local, s: f64, cloth: Color, out: &mut Out) {
    let r = super::figure::solve(ctx.scene, holder, ctx.placed);
    let p = ctx.painter();
    let mut u = Unit::new(format!("{}.straps", t.id), "Bag straps", Plane::Subject, ctx.depth(r.middle()) - 2.9);
    for (n, (sh, hand)) in r.shoulders().into_iter().enumerate() {
        // Out of the bag's neck, up over the shoulder it presses on, and down to the hand that pulls.
        let tall = super::figure::height(holder);
        let over = sh + UP * (0.052 * tall) + (r.chest() - sh) * 0.10;
        let back = l.at(0.0, s * 0.74, 0.0).lerp(sh, 0.45);
        let down = over.lerp(hand, 0.5) + (hand - back).unit() * (0.030 * tall);
        let pts = [back, back.lerp(over, 0.6) + UP * (0.022 * tall), over, down, hand];
        let w = 0.016 * super::figure::height(holder) * ctx.cam.scale_at(sh);
        u.line(format!("strap{}", n + 1), "Strap", Role::Mass, &ctx.seen(&pts), p.tone(tone::shift(cloth, -0.05, 1.0, 0.0), 0.35, 0.9, 0.0), w, &[]);
    }
    out.units.push(u);
}

/// A closed door in the wall, with the light of the room behind it along its foot.
pub fn door(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let (w, h) = (t.num("width") * 0.5, t.num("height"));
    let l = Local { at: place.at, axes: [crate::space::RIGHT, UP, crate::space::FRONT] };
    let p = ctx.painter();
    let color = ctx.role(t, "color", "cloth");
    let trim = tone::mix(ctx.palette.role("stone"), ctx.palette.role("wood"), 0.25);
    let mut u = Unit::new(t.id.clone(), "Door", Plane::Backdrop, ctx.depth(place.at));
    let jamb = 6.0;
    for (key, mid, half) in [
        ("jambLeft", (-w - jamb * 0.5, h * 0.5 + 2.0), (jamb * 0.5, h * 0.5 + 2.0)),
        ("jambRight", (w + jamb * 0.5, h * 0.5 + 2.0), (jamb * 0.5, h * 0.5 + 2.0)),
        ("lintel", (0.0, h + jamb * 0.5 + 1.0), (w + jamb, jamb * 0.5)),
    ] {
        p.form(&mut u, &solid::block(ctx, key, "Door frame", &l.block((mid.0, mid.1, 1.5), (half.0, half.1, 2.0), 0.3), trim));
    }
    // The room behind, then the leaf, swung in when it is ajar.
    let hole = curve::polygon(&ctx.cam.polygon(&[l.at(-w, 0.0, 0.0), l.at(w, 0.0, 0.0), l.at(w, h, 0.0), l.at(-w, h, 0.0)]));
    let glow = ctx.palette.role("glow");
    let warm = t.flag("light");
    let behind = if warm { tone::mix(glow, ctx.palette.role("paper"), 0.25) } else { p.tone(ctx.palette.role("ink"), 0.1, 0.6, 0.0) };
    u.add("behind", "The room behind", Role::Mass, hole.clone(), Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.paper } else { behind }));
    let ajar = t.num("ajar") * 75.0;
    let gap = if warm { 1.3 } else { 0.5 };
    let (sn, cs) = ajar.to_radians().sin_cos();
    let hinge = l.at(-w, 0.0, 0.0);
    let on = |x: f64, y: f64| hinge + v3(x * 2.0 * w * cs, gap + y * (h - gap), -x * 2.0 * w * sn);
    let leaf = [on(0.0, 0.0), on(1.0, 0.0), on(1.0, 1.0), on(0.0, 1.0)];
    let face = solid::sheet(ctx, "leaf", "Door leaf", &leaf, v3(sn, 0.0, cs), color, 0.0);
    let lit = face.lit;
    p.form(&mut u, &face);
    let quad = |x0: f64, y0: f64, x1: f64, y1: f64| curve::polygon(&ctx.cam.polygon(&[on(x0, y0), on(x1, y0), on(x1, y1), on(x0, y1)]));
    if ctx.shows(0.2) {
        let left = ctx.light.dir.x < 0.0;
        for (n, (y0, y1)) in [(0.10, 0.44), (0.54, 0.90)].into_iter().enumerate() {
            let k = n + 1;
            let (x0, x1) = (0.16, 0.84);
            u.add(format!("panelEdge{k}"), "Panel moulding", Role::Detail, quad(x0, y0, x1, y1), Fill::Flat(p.tone(color, lit * 0.45, 0.8, 0.0)));
            let (dx, dy): (f64, f64) = (if left { 0.014 } else { -0.014 }, -0.008);
            let inner = within(&quad(x0 + dx.max(0.0), y0, x1 + dx.min(0.0), y1 + dy), &quad(x0, y0, x1, y1));
            u.add(format!("panel{k}"), "Panel", Role::Detail, inner, Fill::Flat(p.tone(tone::shift(color, 0.012, 1.0, 0.0), lit * 0.94, 1.0, 0.0)));
        }
    }
    let knob = on(0.92, 0.49) + v3(0.0, 0.0, 3.4);
    p.form(&mut u, &solid::limb(ctx, "handle", "Handle", &[(knob, 1.3), (knob - v3(9.0 * cs, 0.0, 0.0), 1.0)], ctx.palette.role("accent")));
    if warm && ctx.look.family != Family::Ink {
        // What gets under the door lies on the floor in front of it.
        let spill = [l.at(-w, 0.0, 1.0), l.at(w, 0.0, 1.0), l.at(w * 1.18, 0.0, 34.0), l.at(-w * 1.18, 0.0, 34.0)];
        let (Some(a), Some(b)) = (ctx.cam.see(l.at(0.0, 0.0, 1.0)), ctx.cam.see(l.at(0.0, 0.0, 34.0))) else { return };
        let path = within(&curve::polygon(&ctx.cam.polygon(&spill)), &ctx.page());
        let fill = if ctx.narrative() {
            Fill::Linear { from: a.at, to: b.at, stops: vec![(0.0, glow, 0.75), (1.0, glow, 0.0)] }
        } else {
            Fill::Flat(tone::mix(glow, ctx.palette.role("ground"), 0.5))
        };
        let mut s = Unit::new(format!("{}.light", t.id), "Light under the door", Plane::Shadows, -1e5);
        s.add("spill", "Light on the floor", Role::Tone, path, fill);
        out.units.push(s);
    }
    for f in ctx.scene.things.iter().filter(|f| f.kind.id == "figure") {
        let r = super::figure::solve(ctx.scene, f, ctx.placed);
        if let Some(hand) = r.knocking(f) {
            let d = hand.z - place.at.z - 0.03 * super::figure::height(f);
            out.note(
                &f.id,
                "reach",
                d > 0.5,
                if d > 0.5 {
                    format!("the fist stops {d:.0} cm short of {}: it has not knocked", t.id)
                } else {
                    format!("the fist goes {:.0} cm into {}", -d, t.id)
                },
            );
        }
    }
    out.units.push(u);
}

/// A plain solid that stands in for something there is no drawing knowledge of.
pub fn plain(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let l = Local::new(&place);
    let p = ctx.painter();
    let (w, h, d) = (t.num("width") * 0.5, t.num("height"), t.or("depth", t.num("width")) * 0.5);
    let color = ctx.role(t, "color", "stone");
    let name = t.said("stands").unwrap_or("Solid").to_string();
    let mut u = Unit::new(t.id.clone(), name, Plane::Subject, ctx.depth(place.at));
    let mid = l.at(0.0, h * 0.5, 0.0);
    match t.word("shape") {
        "ball" => {
            let r = w.min(h * 0.5);
            p.form(&mut u, &solid::ball(ctx, "ball", "Ball", l.at(0.0, r, 0.0), r, color));
            ctx.cast_balls(out, &t.id, &[(l.at(0.0, r, 0.0), r)]);
        }
        "cylinder" | "cone" => {
            let top = if t.word("shape") == "cone" { 0.02 } else { 1.0 };
            let ring = |y: f64, k: f64| -> Vec<V3> {
                (0..40)
                    .map(|i| {
                        let (s, c) = (std::f64::consts::TAU * f64::from(i) / 40.0).sin_cos();
                        l.at(w * k * c, y, d * k * s)
                    })
                    .collect()
            };
            let (lo, hi) = (ring(0.0, 1.0), ring(h, top));
            let all: Vec<V3> = lo.iter().chain(&hi).copied().collect();
            let outline = curve::polygon(&curve::hull(&ctx.seen(&all)));
            let outline = union(&[outline, curve::ring(&ctx.seen(&lo)), curve::ring(&ctx.seen(&hi))]);
            let lid = curve::ring(&ctx.seen(&hi));
            let seen_lid = top > 0.5 && ctx.cam.view_dir(l.at(0.0, h, 0.0)).y > 0.0;
            let mut f = solid::rounded(ctx, Form::new("side", "Side", outline, color, 0.8), mid, w * ctx.cam.scale_at(mid) * 0.95)
                .edged(solid::away(ctx), 1.0);
            if seen_lid {
                for s in &mut f.shades {
                    s.path = minus(&s.path, &lid);
                }
            }
            p.form(&mut u, &f);
            if seen_lid {
                p.form(&mut u, &Form::new("top", "Top", lid, color, 0.12 + ctx.lit(mid, UP, 0.0)));
            }
            ctx.cast(out, &t.id, &all);
        }
        _ => {
            let b = l.block((0.0, h * 0.5, 0.0), (w, h * 0.5, d), t.num("round") * w.min(d).min(h * 0.5));
            p.form(&mut u, &solid::block(ctx, "box", "Box", &b, color));
            cast_box(ctx, out, &t.id, &b);
        }
    }
    out.note(&t.id, "stand-in", true, format!("{} is a plain {}: the engine has no drawing knowledge of the real thing", t.id, t.word("shape")));
    out.units.push(u);
}
