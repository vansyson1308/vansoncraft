//! A cat, by where its weight is. Wound up to jump, the haunches are loaded and high, the chest is
//! low between bent forelegs and the eyes are already where it is going; sitting, the weight has
//! dropped into the haunches and the forelegs only prop.

use crate::compile::{Ctx, Out, facing};
use crate::curve::{self, steps};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit, union};
use crate::scene::Thing;
use crate::solid;
use crate::space::{UP, V3};
use crate::tone;

/// The way it faces, in the picture: along the page, turned a little to the viewer.
fn axes(t: &Thing, turn: f64) -> (V3, V3) {
    let q = if t.said("faces") == Some("left") { -1.0 } else { 1.0 };
    let (r, f) = facing(turn - q * 24.0);
    let fwd = r * q;
    // Its flank that the viewer sees.
    (fwd, f)
}

struct Pose {
    haunch: (f64, f64, f64),
    loin: (f64, f64, f64),
    chest: (f64, f64, f64),
    head: (f64, f64),
    /// Hind leg: knee, hock, toe; then foreleg: elbow, wrist, toe. `(along, up)`.
    hind: [(f64, f64); 3],
    fore: [(f64, f64); 3],
    tail: [(f64, f64); 5],
}

/// All in shoulder heights, along the cat's own length from under its hips.
fn pose(t: &Thing) -> Pose {
    if t.word("pose") == "sit" {
        return Pose {
            haunch: (0.04, 0.34, 0.33),
            loin: (0.20, 0.62, 0.27),
            chest: (0.42, 0.86, 0.23),
            head: (0.56, 1.34),
            hind: [(0.36, 0.30), (-0.02, 0.10), (0.36, 0.05)],
            fore: [(0.50, 0.62), (0.56, 0.26), (0.62, 0.045)],
            tail: [(-0.22, 0.12), (-0.38, 0.06), (-0.30, 0.05), (0.05, 0.05), (0.42, 0.05)],
        };
    }
    let k = t.num("tension");
    let l = |a: f64, b: f64| a + (b - a) * k;
    Pose {
        // Wound up: hips draw forward over the hind feet and stay high; the chest sinks.
        haunch: (l(0.0, 0.10), l(0.80, 0.66), 0.27),
        loin: (l(0.50, 0.52), l(0.78, 0.55), 0.225),
        chest: (l(1.10, 0.98), l(0.76, 0.40), 0.235),
        head: (l(1.58, 1.42), l(1.10, 0.66)),
        hind: [(l(0.24, 0.42), l(0.46, 0.32)), (l(-0.14, 0.02), l(0.26, 0.17)), (l(0.04, 0.34), 0.045)],
        fore: [(l(1.02, 0.80), l(0.50, 0.30)), (l(1.14, 1.10), l(0.24, 0.13)), (l(1.20, 1.28), 0.045)],
        tail: [
            (l(-0.22, -0.12), l(0.84, 0.62)),
            (l(-0.50, -0.42), l(0.80, 0.40)),
            (l(-0.78, -0.74), l(0.66, 0.24)),
            (l(-1.02, -1.04), l(0.62, 0.22)),
            (l(-1.20, -1.26), l(0.74, 0.38)),
        ],
    }
}

pub fn extent(t: &Thing, at: V3, turn: f64) -> Vec<V3> {
    let (fwd, _) = axes(t, turn);
    let (h, p) = (t.num("height"), pose(t));
    let q = |x: f64, y: f64| at + fwd * ((x - 0.5) * h) + UP * (y * h);
    vec![
        q(p.tail[4].0, p.tail[4].1),
        q(p.head.0 + 0.3, p.head.1),
        q(p.head.0, p.head.1 + 0.45),
        q(p.hind[2].0, 0.0),
        q(p.haunch.0, p.haunch.1 + p.haunch.2),
    ]
}

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let (fwd, side) = axes(t, place.turn);
    let (h, s) = (t.num("height"), pose(t));
    let p = ctx.painter();
    let fur = ctx.role(t, "color", "body");
    let at = |x: f64, y: f64, z: f64| place.at + fwd * ((x - 0.5) * h) + UP * (y * h) + side * (z * h);
    let mut u = Unit::new(t.id.clone(), "Cat", Plane::Subject, ctx.depth(place.at));
    let leg = |v: &[(f64, f64); 3], z: f64, off: f64, r: [f64; 3]| -> Vec<(V3, f64)> {
        let toe = v[2];
        vec![
            (at(v[0].0 + off, v[0].1, z), r[0] * h),
            (at(v[1].0 + off, v[1].1, z), r[1] * h),
            (at(toe.0 - 0.05 + off, toe.1, z), r[2] * h),
            (at(toe.0 + 0.05 + off, toe.1, z), r[2] * h),
        ]
    };
    let dark = tone::shift(fur, -0.045, 1.0, 0.0);
    // The far legs, then the tail, the body, the near legs, the head.
    p.form(&mut u, &solid::limb(ctx, "farFore", "Far foreleg", &leg(&s.fore, -0.12, 0.09, [0.10, 0.065, 0.055]), dark));
    p.form(&mut u, &solid::limb(ctx, "farHind", "Far hind leg", &leg(&s.hind, -0.13, 0.07, [0.15, 0.065, 0.055]), dark));
    let tail: Vec<(V3, f64)> = steps(16)
        .map(|q| {
            let k =
                |f: fn(&(f64, f64)) -> f64| curve::through(&s.tail.iter().enumerate().map(|(i, v)| (i as f64 * 0.25, f(v))).collect::<Vec<_>>(), q);
            (at(k(|v| v.0), k(|v| v.1), if t.word("pose") == "sit" { 0.30 * q } else { -0.02 }), h * (0.062 - 0.022 * q))
        })
        .collect();
    let tail_form = solid::limb(ctx, "tail", "Tail", &tail, fur);
    if t.word("pose") != "sit" {
        p.form(&mut u, &tail_form);
    }
    let ball = |v: (f64, f64, f64)| (at(v.0, v.1, 0.0), v.2 * h);
    let neck = (at(s.chest.0 + (s.head.0 - s.chest.0) * 0.5, s.chest.1 + (s.head.1 - s.chest.1) * 0.5 + 0.04, 0.0), 0.165 * h);
    let body = [ball(s.haunch), ball(s.loin), ball(s.chest), neck, (at(s.head.0, s.head.1, 0.0), 0.15 * h)];
    let seen: Vec<_> = body.iter().map(|b| solid::ball_at(ctx, b.0, b.1)).collect();
    // The shoulder blades stand up through the low back when it is wound.
    let blade = solid::ball_at(ctx, at(s.chest.0 - 0.06, s.chest.1 + 0.13 + 0.03 * t.num("tension"), 0.05), 0.13 * h);
    let shape = union(&[union(&seen.windows(2).map(curve::round_hull).collect::<Vec<_>>()), curve::round_hull(&[blade])]);
    let mid = at(s.loin.0, s.loin.1, 0.0);
    let mut f = solid::rounded(ctx, Form::new("body", "Body", shape, fur, 0.8), mid, 0.23 * h * ctx.cam.scale_at(mid)).edged(solid::away(ctx), 1.1);
    f.flow = solid::limb(ctx, "", "", &body, fur).flow;
    p.form(&mut u, &f);
    p.form(&mut u, &solid::limb(ctx, "nearFore", "Near foreleg", &leg(&s.fore, 0.12, 0.0, [0.115, 0.07, 0.06]), fur));
    p.form(
        &mut u,
        &solid::limb(
            ctx,
            "nearHind",
            "Near hind leg",
            &{
                let mut v = vec![(at(s.haunch.0, s.haunch.1 - 0.04, 0.10), 0.23 * h)];
                v.extend(leg(&s.hind, 0.14, 0.0, [0.14, 0.07, 0.062]));
                v
            },
            fur,
        ),
    );
    if t.word("pose") == "sit" {
        p.form(&mut u, &tail_form);
    }
    head(ctx, t, (at(s.head.0, s.head.1, 0.0), fwd, side), h, fur, &mut u);
    ctx.cast_balls(out, &t.id, &body);
    ctx.cast_balls(out, &t.id, &tail);
    for v in [(&s.fore, 0.12), (&s.hind, 0.14)] {
        ctx.cast_balls(out, &t.id, &leg(v.0, v.1, 0.0, [0.10, 0.07, 0.06]));
    }
    let spine: Vec<V3> = tail.iter().rev().map(|q| q.0).chain(body.iter().map(|b| b.0)).collect();
    out.gesture.push((t.id.clone(), ctx.seen(&spine)));
    out.gesture.push((
        t.id.clone(),
        ctx.seen(&[at(s.haunch.0, s.haunch.1, 0.0), at(s.hind[0].0, s.hind[0].1, 0.0), at(s.hind[1].0, s.hind[1].1, 0.0), at(s.hind[2].0, 0.0, 0.0)]),
    ));
    if t.word("pose") == "crouch" {
        // Ready to jump means the hips are over the feet that will push.
        let off = (s.haunch.0 + 0.35 * (s.chest.0 - s.haunch.0)) - s.hind[2].0;
        let ok = off.abs() < 0.32;
        out.note(
            &t.id,
            "balance",
            ok,
            if ok {
                "its weight is over the hind feet that will push"
            } else {
                "its weight is ahead of its hind feet: it reads as standing, not as about to jump"
            },
        );
    }
    out.note(&t.id, "contact", true, "its paws are flat on what it stands on");
    out.units.push(u);
}

fn head(ctx: &Ctx, t: &Thing, (c, fwd, side): (V3, V3, V3), h: f64, fur: vansoncraft_color::Color, u: &mut Unit) {
    let p = ctx.painter();
    let mut face = (fwd * 0.72 + side * 0.69).unit();
    if let Some(q) = t.said("looksAt").map(|i| ctx.at(i).middle()) {
        let d = (q - c).unit();
        face = (d * 0.86 + side * 0.40).unit();
    }
    let right = UP.cross(face).unit();
    let up = face.cross(right).unit();
    let r = 0.225 * h;
    let at = |x: f64, y: f64, z: f64| c + right * (x * r) + up * (y * r) + face * (z * r);
    // Ears first: the skull covers their roots. Pricked forward, they point where it looks.
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        let (tip, a, b) = (at(q * 0.80, 1.72, 0.10), at(q * 0.18, 0.80, 0.15), at(q * 1.02, 0.40, -0.05));
        let runs = |k: f64| {
            let m = (tip + a + b) * (1.0 / 3.0);
            let g = |v: V3| m.lerp(v, k);
            [
                ctx.seen(&[g(a), g(a).lerp(g(tip), 0.5) + right * (-q * 0.06 * r), g(tip)]),
                ctx.seen(&[g(tip), g(tip).lerp(g(b), 0.5) + right * (q * 0.07 * r), g(b)]),
                ctx.seen(&[g(b), g(a)]),
            ]
        };
        p.form(
            u,
            &Form::new(format!("ear{}", n + 1), "Ear", curve::outline(&runs(1.0)), fur, 0.15 + ctx.lit(tip, face, 0.3) * 0.8)
                .edged(solid::away(ctx), 0.9),
        );
        if ctx.shows(0.35) {
            u.add(
                format!("earIn{}", n + 1),
                "Inside of the ear",
                Role::Detail,
                curve::outline(&runs(0.62)),
                Fill::Flat(p.tone(ctx.palette.role("petal2"), 0.35, 0.9, 0.0)),
            );
        }
    }
    let balls = [solid::ball_at(ctx, at(0.0, 0.06, -0.05), r * 1.02), solid::ball_at(ctx, at(0.0, -0.28, 0.48), r * 0.55)];
    let f =
        solid::rounded(ctx, Form::new("head", "Head", curve::round_hull(&balls), fur, 0.8), c, r * ctx.cam.scale_at(c)).edged(solid::away(ctx), 1.1);
    p.form(u, &f);
    let pale = tone::mix(fur, ctx.palette.role("paper"), 0.42);
    if ctx.shows(0.15) && ctx.look.family != Family::Ink {
        u.add(
            "muzzle",
            "Muzzle",
            Role::Detail,
            curve::round_hull(&[solid::ball_at(ctx, at(-0.17, -0.42, 0.86), r * 0.24), solid::ball_at(ctx, at(0.17, -0.42, 0.86), r * 0.24)]),
            Fill::Flat(p.tone(pale, 0.72, 1.0, 0.0)),
        );
    }
    let ink = ctx.palette.role("ink");
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        let e = at(q * 0.44, 0.06, 0.90);
        if (e - c).unit().dot(ctx.cam.view_dir(e)) < 0.05 {
            continue;
        }
        let (o, k) = solid::ball_at(ctx, e, r * 0.20);
        u.add(
            format!("eye{}", n + 1),
            "Eye",
            Role::Detail,
            curve::round_hull(&[(o, k)]),
            Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.paper } else { ctx.palette.role("center") }),
        );
        // Wide pupils: it has fixed on something.
        let (o, k) = solid::ball_at(ctx, e + face * (0.02 * r), r * 0.115);
        u.add(
            format!("pupil{}", n + 1),
            "Pupil",
            Role::Detail,
            curve::round_hull(&[
                (vansoncraft_geom::Point::new(o.x, o.y - k * 0.35), k * 0.8),
                (vansoncraft_geom::Point::new(o.x, o.y + k * 0.35), k * 0.8),
            ]),
            Fill::Flat(ink),
        );
    }
    u.add(
        "nose",
        "Nose",
        Role::Detail,
        curve::round_hull(&[
            solid::ball_at(ctx, at(-0.06, -0.24, 1.04), r * 0.065),
            solid::ball_at(ctx, at(0.06, -0.24, 1.04), r * 0.065),
            solid::ball_at(ctx, at(0.0, -0.33, 1.05), r * 0.05),
        ]),
        Fill::Flat(p.tone(ctx.palette.role("petal2"), 0.4, 0.9, 0.0)),
    );
    if ctx.shows(0.6) && !ctx.minimal() {
        for q in [-1.0, 1.0] {
            for (i, y) in [-0.30, -0.42].into_iter().enumerate() {
                let line = ctx.seen(&[at(q * 0.30, y, 0.98), at(q * 0.95, y + 0.02, 0.85), at(q * 1.55, y - 0.12 - 0.05 * i as f64, 0.55)]);
                u.line(
                    format!("whisker{}{}", if q < 0.0 { "L" } else { "R" }, i + 1),
                    "Whisker",
                    Role::Detail,
                    &line,
                    if ctx.look.family == Family::Ink { ink } else { ctx.palette.role("paper") },
                    ctx.look.pen * 0.4,
                    &[(0.0, 1.0), (1.0, 0.1)],
                );
            }
        }
    }
}
