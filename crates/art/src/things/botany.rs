//! Growing things: stems that leave the vessel in a direction, reach for the light and give way
//! under their own heads; leaves with a midrib, two halves and a twist; and flower heads built
//! petal by petal in space, so that each one turns, foreshortens and withers in its own way.

use std::f64::consts::{PI, TAU};

use vansoncraft_color::Color;
use vansoncraft_geom::Point;

use super::vessel;
use crate::chance::{Chance, Drift};
use crate::compile::{Ctx, Out, Placed};
use crate::curve::{self, ease, steps, through};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit};
use crate::scene::{Scene, Thing};
use crate::space::{DOWN, RIGHT, UP, V3, light_dir, v3};
use crate::tone::{self, Light};

/// The mix when nobody asks: one strong flower, a few quiet ones, and things that aren't flowers.
const WILD: &[&str] = &["poppy", "daisy", "cosmos", "umbel", "daisy", "daisy", "bell", "spike", "grass", "cosmos", "bud", "grass"];

/// One stem with its head, solved.
#[derive(Clone, Debug)]
pub struct Bloom {
    pub n: usize,
    pub species: String,
    pub age: f64,
    pub weight: f64,
    bend: f64,
    direction: f64,
    tilt: f64,
    length: f64,
    pub size: f64,
    color: Option<Color>,
    /// Half the opening it comes out of (cm).
    mouth: f64,
    /// The stem from the rim to the head.
    pub stem: Vec<V3>,
    /// Where the head's face points.
    pub axis: V3,
}

impl Bloom {
    pub fn head(&self) -> V3 {
        self.stem.last().copied().unwrap_or_default()
    }
    fn tip(&self) -> V3 {
        match self.stem.as_slice() {
            [.., a, b] => (*b - *a).unit(),
            _ => UP,
        }
    }
    /// Radius of the open head (cm).
    pub fn radius(&self) -> f64 {
        self.size
            * match self.species.as_str() {
                "poppy" => 5.0,
                "cosmos" => 4.3,
                "daisy" => 3.3,
                "umbel" => 4.6,
                "bell" => 3.0,
                "spike" => 1.3,
                "grass" => 0.9,
                _ => 1.1,
            }
    }
}

/// How heavy a species' head is for its stem.
fn heft(species: &str) -> f64 {
    match species {
        "poppy" => 1.15,
        "cosmos" => 0.75,
        "daisy" => 0.6,
        "umbel" => 0.7,
        "bell" => 1.0,
        "grass" => 0.8,
        "spike" => 0.35,
        _ => 0.5,
    }
}

/// Everything the bouquet needs to know of where it stands.
struct Stand {
    mouth: V3,
    /// How far from its middle the stems come out.
    radius: f64,
    mouth_radius: f64,
    toward: V3,
    right: V3,
    light: V3,
    floor: f64,
}

fn stand(scene: &Scene, t: &Thing, placed: &std::collections::BTreeMap<String, Placed>) -> Option<Stand> {
    let v = t.said("in").and_then(|i| scene.thing(i)).or_else(|| scene.first("vase"))?;
    let at = placed.get(&v.id)?;
    let ves = vessel::Vessel::new(v);
    let l = Light::new(&scene.light);
    let az = super::azimuth(scene);
    let toward = v3(0.0, 0.0, 1.0).turned(UP, az);
    Some(Stand {
        mouth: at.at + UP * (ves.height - 0.2),
        // In a wide bowl the stems are gathered in the middle: they don't line its edge.
        radius: ves.mouth().min(3.0 + 0.12 * t.num("count")),
        mouth_radius: ves.mouth(),
        toward,
        right: RIGHT.turned(UP, az),
        light: light_dir(l.azimuth, l.elevation),
        floor: at.at.y,
    })
}

/// Grow the stem: at each step it straightens towards the light and sags under what is still ahead
/// of it, more where it is thin.
fn grow(b: &mut Bloom, s: &Stand, sway: f64) {
    const N: usize = 30;
    let load = heft(&b.species) * b.weight * b.size * (0.55 + 0.75 * b.age);
    let out = s.toward * b.direction.to_radians().cos() + s.right * b.direction.to_radians().sin();
    let mut give = b.bend;
    for _ in 0..14 {
        let mut p = s.mouth + out * (s.radius * (0.25 + 0.55 * (b.tilt / 50.0).min(1.0)));
        let mut d = UP.turned(out.cross(UP).unit_or(s.right), -b.tilt).unit();
        let side = out.cross(UP);
        let mut pts = vec![p];
        for i in 0..N {
            let t = (i as f64 + 0.5) / N as f64;
            let thin = 0.22 + 1.9 * t * t;
            let sin = d.cross(UP).len();
            let sag = load * thin * (0.12 + 0.9 * sin) * 1.7 + give * 3.3 * ease(0.08, 0.75, t);
            let reach = (1.0 - 0.8 * b.age) * (0.75 - 0.45 * t) * 0.8;
            let up = (UP * 1.0 + s.light * 0.35).unit();
            d = d.bent_towards(up, reach / N as f64);
            // Straight up has no side to fall to: it falls the way it leans.
            let down = if sin < 0.05 { (DOWN + out * 1.2).unit() } else { DOWN };
            d = d.bent_towards(down, sag / N as f64);
            // An old stem gives at the neck.
            let nod = (b.age - 0.35).max(0.0) * 2.6 + if b.species == "bell" { 0.7 } else { 0.0 };
            d = d.bent_towards(down, nod * ease(0.78, 0.97, t) * 5.0 / N as f64);
            d = d.turned(UP, sway * (t - 0.4) * 110.0 / N as f64);
            d = (d + side * (sway * 0.030 * (t * 7.0).sin())).unit();
            p = p + d * (b.length / N as f64);
            pts.push(p);
        }
        b.stem = pts;
        // A head may hang down to the table, not through it.
        if b.head().y - b.radius() * 0.55 > s.floor || give < 0.02 {
            break;
        }
        give *= 0.86;
    }
    let tip = b.tip();
    let c = Chance::new(b.n as u64, "face").unit() - 0.5;
    let open = 1.0 - ease(0.45, 0.95, b.age);
    b.axis = (tip * (0.75 + 1.5 * (1.0 - open)) + s.toward * (0.62 * open) + s.light * (0.28 * open) + s.right * (c * 0.5 * open)).unit();
}

/// Every flower's stem and head. The arrangement is settled first from the group's settings, and
/// then each flower's own settings are applied to it alone: changing one moves no other.
pub fn arrange(scene: &Scene, t: &Thing, placed: &std::collections::BTreeMap<String, Placed>) -> Vec<Bloom> {
    let Some(s) = stand(scene, t, placed) else { return vec![] };
    let n = t.num("count").round().clamp(1.0, 24.0) as usize;
    let vase = t.said("in").and_then(|i| scene.thing(i)).or_else(|| scene.first("vase"));
    let vh = vase.map_or(20.0, |v| v.num("height"));
    let tall = t.or("height", (vh * 1.18).max(8.0));
    let (spread, variety, age) = (t.num("spread"), t.num("variety"), t.num("age"));
    // By itself a bunch leans to the light: that is where it grew towards.
    let lean = t.or("lean", (s.light.dot(s.right) * 0.38).clamp(-0.4, 0.4));
    let list = t.words("species");
    let species = |i: usize| -> String {
        if list.is_empty() {
            return WILD.get(i % WILD.len()).copied().unwrap_or("daisy").to_string();
        }
        // The first of the list comes round twice as often.
        let k = i % (list.len() + 1);
        list.get(if k == list.len() { 0 } else { k }).cloned().unwrap_or_default()
    };
    let mut blooms: Vec<Bloom> = (0..n)
        .map(|i| {
            let mut c = Chance::new(scene.seed, &format!("{}.{}", t.id, i + 1));
            let k = i as f64 / n.max(2) as f64;
            let species = species(i);
            let filler = matches!(species.as_str(), "grass" | "spike" | "umbel");
            // The main flower stands forward and to the light, a little low; the rest fan out round
            // it by the golden angle, further out as they go.
            let direction = if i == 0 { -34.0 + 16.0 * c.lean() } else { -34.0 + 137.5 * i as f64 + 22.0 * c.lean() * variety };
            let tilt = (if i == 0 { 13.0 } else { 10.0 + 38.0 * k.sqrt() } + 9.0 * c.lean() * variety) * (0.35 + 0.95 * spread);
            let rise = if i == 0 {
                0.74
            } else if filler {
                0.95
            } else {
                0.40 + 0.48 * (i as f64 * 0.618_034).fract()
            };
            let length = tall * (rise + 0.13 * c.lean() * variety);
            let size = if i == 0 { 1.12 } else { 0.94 + 0.20 * c.lean() * variety };
            let age = (age + 0.24 * c.lean() * variety * 1.6).clamp(0.0, 0.72);
            let weight = 1.0 + 0.45 * c.lean() * variety;
            Bloom {
                n: i + 1,
                species,
                age,
                weight,
                bend: 0.0,
                direction: wrap(direction),
                tilt: tilt.clamp(1.0, 62.0),
                length,
                size,
                color: None,
                mouth: s.mouth_radius,
                stem: vec![],
                axis: UP,
            }
        })
        .collect();
    let sways: Vec<f64> = blooms.iter().map(|b| Chance::new(scene.seed, &format!("{}.{}/sway", t.id, b.n)).lean() * variety).collect();
    for b in &mut blooms {
        // Leaning is added as a direction in space, so it tips the whole group one way.
        let (sd, cd) = b.direction.to_radians().sin_cos();
        let r = b.tilt.to_radians().tan();
        let (x, z) = (r * sd + lean * 0.55, r * cd);
        b.direction = x.atan2(z).to_degrees();
        b.tilt = x.hypot(z).atan().to_degrees().clamp(1.0, 66.0);
    }
    part(&mut blooms, &s, &sways);
    for (b, sway) in blooms.iter_mut().zip(&sways) {
        let m = t.member(b.n);
        let set = |name: &str, v: &mut f64| {
            if let Some(n) = m.given(name) {
                *v = n;
            }
        };
        if let Some(w) = m.said("species") {
            b.species = w.to_string();
        }
        set("age", &mut b.age);
        set("bend", &mut b.bend);
        set("direction", &mut b.direction);
        set("tilt", &mut b.tilt);
        set("length", &mut b.length);
        if let Some(w) = m.given("weight") {
            b.weight = w;
        }
        b.size *= m.given("size").unwrap_or(1.0);
        b.color = m.color("color");
        grow(b, &s, *sway);
    }
    blooms.retain(|b| !t.member(b.n).flag("gone"));
    blooms
}

fn wrap(d: f64) -> f64 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// Move heads that sit on top of one another apart, as someone arranging them would.
fn part(blooms: &mut [Bloom], s: &Stand, sways: &[f64]) {
    for _ in 0..16 {
        for (b, w) in blooms.iter_mut().zip(sways) {
            grow(b, s, *w);
        }
        let seen: Vec<(f64, f64, f64)> = blooms.iter().map(|b| (b.head().dot(s.right), b.head().y, b.radius())).collect();
        let mut push = vec![(0.0, 0.0); blooms.len()];
        for (i, a) in seen.iter().enumerate() {
            for (j, b) in seen.iter().enumerate() {
                let (dx, dy) = (a.0 - b.0, a.1 - b.1);
                let (d, want) = (dx.hypot(dy), (a.2 + b.2) * 0.80);
                if i != j && d < want {
                    let k = (want - d) / want;
                    let sx = if dx.abs() < 0.2 { if i > j { 1.0 } else { -1.0 } } else { dx.signum() };
                    if let Some(p) = push.get_mut(i) {
                        // The main flower holds its place.
                        let hold = if i == 0 { 0.25 } else { 1.0 };
                        p.0 += sx * k * 6.0 * hold;
                        p.1 += dy.signum() * k * 0.05 * hold;
                    }
                }
            }
        }
        if push.iter().all(|p| p.0 == 0.0 && p.1 == 0.0) {
            break;
        }
        for (b, (dx, dl)) in blooms.iter_mut().zip(push) {
            let (sd, cd) = b.direction.to_radians().sin_cos();
            let r = b.tilt.to_radians().tan();
            let (x, z) = (r * sd + dx / 50.0, r * cd);
            b.direction = x.atan2(z).to_degrees();
            b.tilt = x.hypot(z).atan().to_degrees().clamp(1.0, 66.0);
            b.length *= 1.0 + dl;
        }
    }
}

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let blooms = arrange(ctx.scene, t, ctx.placed);
    let vase = t.said("in").and_then(|i| ctx.scene.thing(i)).or_else(|| ctx.scene.first("vase"));
    let vase_depth = vase.map_or(ctx.subject_depth, |v| vessel::depth(ctx, v));
    for b in &blooms {
        let key = format!("{}.{}", t.id, b.n);
        // Within the bunch, in front of the vase it stands in: ordered by its head.
        // Measured from the vase, not from the other flowers: moving one leaves the rest as they are.
        let place = ((ctx.depth(b.head()) - vase_depth) / 26.0 + 0.5).clamp(0.0, 1.0);
        let mut unit = Unit::new(key.clone(), format!("Flower {} ({})", b.n, b.species), Plane::Subject, vase_depth - 1.0 + place * 0.9);
        let shade = 1.0 - 0.30 * place;
        flower(ctx, t, b, shade, &mut unit);
        ctx.cast_balls(out, &key, &b.stem.iter().step_by(5).map(|p| (*p, 0.16)).collect::<Vec<_>>());
        let r = b.radius() * if matches!(b.species.as_str(), "umbel" | "grass" | "spike") { 0.6 } else { 0.9 };
        let (u, v) = b.axis.basis();
        ctx.cast(
            out,
            &key,
            &(0..14)
                .map(|i| {
                    let (s, k) = (TAU * f64::from(i) / 14.0).sin_cos();
                    b.head() + u * (k * r) + v * (s * r)
                })
                .collect::<Vec<_>>(),
        );
        // From the water to the middle of the head.
        let line: Vec<V3> = b.stem.iter().step_by(3).copied().chain([b.head() + b.axis * (b.radius() * 0.45)]).collect();
        out.gesture.push((key.clone(), ctx.seen(&line)));
        out.guide(&key, curve::ring(&ring(ctx, b.head(), b.axis, b.radius(), 32)));
        let lean = (b.head() - b.stem.first().copied().unwrap_or_default()).unit().cross(UP).len().asin().to_degrees();
        out.note(
            &key,
            "weight",
            true,
            format!("{} of age {:.2} and weight {:.1}: its head is {:.0}° out from upright over the rim", b.species, b.age, b.weight, lean),
        );
        out.units.push(unit);
    }
}

fn ring(ctx: &Ctx, c: V3, axis: V3, r: f64, n: usize) -> Vec<Point> {
    let (u, v) = axis.basis();
    ctx.seen(
        &(0..n)
            .map(|i| {
                let (s, k) = (TAU * i as f64 / n as f64).sin_cos();
                c + u * (k * r) + v * (s * r)
            })
            .collect::<Vec<_>>(),
    )
}

fn flower(ctx: &Ctx, t: &Thing, b: &Bloom, open: f64, unit: &mut Unit) {
    let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}/leaves", t.id, b.n));
    let old = ease(0.45, 1.0, b.age);
    let stem_color = wither(ctx.palette.role("stem"), old * 0.8);
    let leaf_color = wither(ctx.palette.role("leaf"), old * 0.7);
    // Leaves behind the stem, stem, leaves before it.
    let n = (t.num("leaves") * 7.0 * if b.species == "grass" { 1.4 } else { 1.0 }).round() as usize;
    let mut leaves = vec![];
    for i in 0..n {
        let s = 0.10 + 0.52 * ((i as f64 + 0.5 + 0.35 * c.lean()) / n as f64);
        let round = 137.5 * i as f64 + 50.0 * c.lean() + b.direction;
        let size = c.range(0.75, 1.2) * (1.15 - 0.6 * s);
        let twist = 55.0 * c.lean();
        leaves.push((s, round, size, twist));
    }
    let mut before = vec![];
    for (i, (s, round, size, twist)) in leaves.into_iter().enumerate() {
        // The leaves kept as detail falls are the ones low on the stem.
        if !ctx.shows(0.12 + 0.5 * i as f64 / n.max(1) as f64) {
            continue;
        }
        let Some((p, d)) = along(&b.stem, s) else { continue };
        let side = (ctx.cam.toward() * round.to_radians().cos() + ctx.cam.right() * round.to_radians().sin()).unit();
        let len = if b.species == "grass" { 13.0 } else { 7.2 } * size * b.size.max(0.7);
        let leaf = Leaf {
            root: p,
            dir: (d * 0.75 + side * 0.8).unit(),
            len,
            wide: if b.species == "grass" { 0.05 } else { 0.17 },
            droop: 0.9 + 1.2 * old + 0.3 * twist.abs() / 55.0,
            twist,
            color: leaf_color,
            open,
        };
        if side.dot(ctx.cam.toward()) > 0.1 { before.push((i, leaf)) } else { draw_leaf(ctx, &format!("leaf{}", i + 1), &leaf, unit) }
    }
    stem(ctx, b, stem_color, open, unit);
    for (i, leaf) in before {
        draw_leaf(ctx, &format!("leaf{}", i + 1), &leaf, unit);
    }
    head(ctx, t, b, open, unit);
}

/// A colour as it goes when a plant dries: browner, duller, a little darker.
fn wither(c: Color, by: f64) -> Color {
    let brown = Color::rgb8(0x8a, 0x64, 0x3c);
    tone::shift(tone::mix(c, brown, by * 0.62), -0.05 * by, 1.0 - 0.25 * by, 0.0)
}

fn along(stem: &[V3], s: f64) -> Option<(V3, V3)> {
    let i = ((stem.len().saturating_sub(1)) as f64 * s) as usize;
    let (a, b) = (stem.get(i)?, stem.get(i + 1)?);
    Some((*a, (*b - *a).unit()))
}

/// The stem goes on down into the dark of the neck: what shows of that lies inside the mouth.
///
/// From above we look further down into a wide vessel, and see more of it.
fn foot_of(ctx: &Ctx, b: &Bloom) -> Vec<V3> {
    let (Some(a), Some(n)) = (b.stem.first(), b.stem.get(1)) else { return b.stem.clone() };
    let d = (*a - *n).unit();
    let steep = ctx.cam.view_dir(*a).y.clamp(0.0, 0.8);
    let deep = (b.mouth * 0.75 * steep / (1.0 - steep * steep).sqrt()).clamp(0.9, 9.0);
    [*a + d * deep, *a + d * (deep * 0.5)].into_iter().chain(b.stem.iter().copied()).collect()
}

fn stem(ctx: &Ctx, b: &Bloom, color: Color, open: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let pts = ctx.seen(&foot_of(ctx, b));
    let mid = along(&b.stem, 0.5).map_or(b.head(), |q| q.0);
    let k = ctx.cam.scale_at(mid);
    let r = 0.19 * b.size.sqrt() * if b.species == "grass" { 0.55 } else { 1.0 };
    let w = (r * 2.0 * k).max(ctx.look.pen * 0.6);
    let taper = [(0.0, 1.0), (0.6, 0.8), (1.0, 0.62)];
    let far = ctx.far(mid);
    if ctx.look.family == Family::Ink {
        // Two pen lines would crowd: one stem line, thick and thin.
        unit.line("stem", "Stem", Role::Mass, &pts, tone::mix(ctx.look.ink, color, 0.45), w * 0.8, &taper);
        return;
    }
    let sun = ctx.sun_at(mid);
    unit.line("stem", "Stem", Role::Mass, &pts, p.tone(color, 0.34 * sun, open, far), w, &taper);
    if !ctx.minimal() {
        // The side to the light.
        let dx = if ctx.light.dir.dot(ctx.cam.right()) < 0.0 { -0.24 } else { 0.24 } * w;
        let lit: Vec<Point> = pts.iter().skip(1).map(|q| Point::new(q.x + dx, q.y)).collect();
        unit.line("stemLight", "Light on the stem", Role::Tone, &lit, p.tone(color, 1.0 * sun, open, far), w * 0.42, &taper);
    }
}

struct Leaf {
    root: V3,
    dir: V3,
    len: f64,
    /// Half width as a share of the length.
    wide: f64,
    /// Radians it gives way to gravity along its length.
    droop: f64,
    /// Degrees it turns about its midrib from root to tip.
    twist: f64,
    color: Color,
    open: f64,
}

fn draw_leaf(ctx: &Ctx, key: &str, l: &Leaf, unit: &mut Unit) {
    const N: usize = 14;
    let mut p = l.root;
    let mut d = l.dir;
    let mut across = d.cross(UP).unit_or(RIGHT);
    let (mut rib, mut a, mut b, mut na, mut nb) = (vec![], vec![], vec![], V3::default(), V3::default());
    for i in 0..=N {
        let t = i as f64 / N as f64;
        // Broadest a third of the way up, a stalk at the root, a drawn-out tip.
        let w = l.len * l.wide * through(&[(0.0, 0.05), (0.10, 0.12), (0.38, 1.0), (0.68, 0.72), (0.92, 0.16), (1.0, 0.0)], t);
        let up = across.cross(d).unit();
        // The halves fold up from the midrib like an open book.
        let (ea, eb) = ((across + up * 0.42).unit(), (-across + up * 0.42).unit());
        rib.push(p);
        a.push(p + ea * w);
        b.push(p + eb * w);
        if i == N / 2 {
            na = d.cross(ea).unit();
            nb = eb.cross(d).unit();
        }
        d = d.bent_towards(DOWN, l.droop * (0.4 + t) / N as f64);
        across = (across - d * across.dot(d)).unit_or(RIGHT).turned(d, l.twist / N as f64);
        p = p + d * (l.len / N as f64);
    }
    let painter = ctx.painter();
    let mid = rib.get(N / 2).copied().unwrap_or(l.root);
    // Which face the viewer sees; a leaf seen from below is paler and duller.
    let flip = |n: V3| if n.dot(ctx.cam.view_dir(mid)) < 0.0 { (-n, true) } else { (n, false) };
    let ((na, under), (nb, _)) = (flip(na), flip(nb));
    let color = if under { tone::shift(l.color, 0.05, 0.75, 0.0) } else { l.color };
    let (la, lb) = (0.12 + ctx.lit(mid, na, 0.45), 0.12 + ctx.lit(mid, nb, 0.45));
    let (ra, aa, bb) = (ctx.seen(&rib), ctx.seen(&a), ctx.seen(&b));
    let whole: Vec<Point> = aa.iter().copied().chain(bb.iter().rev().skip(1).copied()).collect();
    let (light_side, dark_side, hi, lo) = if la >= lb { (&aa, &bb, la, lb) } else { (&bb, &aa, lb, la) };
    let half: Vec<Point> = dark_side.clone();
    let mut back = ra.clone();
    back.reverse();
    let _ = light_side;
    let far = ctx.far(mid);
    let mut f = Form::new(key, "Leaf", curve::outline(&[whole]), color, hi.min(1.0)).open(l.open).far(far);
    f = f.shade("half", "shaded half", curve::outline(&[half, back]), lo.min(hi * 0.72), true);
    f = f.edge(aa, if ctx.narrative() { 0.5 } else { 0.75 }).edge(bb, if ctx.narrative() { 0.5 } else { 0.75 });
    painter.form(unit, &f);
    if ctx.shows(0.5) && ctx.look.family != Family::Minimal {
        let c = if ctx.look.family == Family::Ink {
            painter.pen_color(color, 1.0, far)
        } else {
            painter.tone(tone::shift(color, 0.10, 0.9, 0.0), hi.min(1.0), l.open, far)
        };
        let w = ctx.look.pen * if ctx.look.family == Family::Ink { 0.4 } else { 0.6 };
        unit.line(format!("{key}.rib"), "Midrib", Role::Detail, ra.get(1..N).unwrap_or(&ra), c, w, &[(0.0, 1.0), (1.0, 0.15)]);
    }
}

/// How a species' petals are made.
struct Petals {
    count: usize,
    /// Radii: where they start, and their length, as shares of the head's radius.
    from: f64,
    long: f64,
    /// Half width at places along the length, as a share of the length.
    wide: &'static [(f64, f64)],
    /// Degrees they rise from the flower's plane at the root and at the tip, when just open.
    cup: (f64, f64),
    /// How far the tip is cut in (cosmos) or ruffled (poppy).
    notch: f64,
    ruffle: f64,
    layers: usize,
}

fn petals(species: &str) -> Petals {
    match species {
        "poppy" => Petals {
            count: 5,
            from: 0.04,
            long: 0.98,
            wide: &[(0.0, 0.16), (0.3, 0.50), (0.7, 0.74), (0.93, 0.60), (1.0, 0.34)],
            cup: (50.0, 18.0),
            notch: 0.0,
            ruffle: 0.10,
            layers: 1,
        },
        "cosmos" => Petals {
            count: 8,
            from: 0.10,
            long: 0.92,
            wide: &[(0.0, 0.07), (0.35, 0.25), (0.72, 0.38), (0.93, 0.30), (1.0, 0.18)],
            cup: (16.0, 4.0),
            notch: 0.10,
            ruffle: 0.03,
            layers: 1,
        },
        _ => Petals {
            count: 15,
            from: 0.20,
            long: 0.80,
            wide: &[(0.0, 0.06), (0.3, 0.125), (0.75, 0.15), (0.95, 0.09), (1.0, 0.03)],
            cup: (10.0, -2.0),
            notch: 0.0,
            ruffle: 0.0,
            layers: 2,
        },
    }
}

fn head(ctx: &Ctx, t: &Thing, b: &Bloom, open: f64, unit: &mut Unit) {
    let color = b.color.unwrap_or_else(|| match b.species.as_str() {
        _ if b.n == 1 => ctx.role(t, "accent", "accent"),
        "poppy" => ctx.role(t, "accent", "accent"),
        "cosmos" | "bell" | "spike" | "bud" => ctx.role(t, "color2", "petal2"),
        _ => ctx.role(t, "color", "petal"),
    });
    let color = wither(color, ease(0.45, 1.0, b.age) * 0.75);
    match b.species.as_str() {
        "umbel" => umbel(ctx, t, b, color, open, unit),
        "spike" => spike(ctx, t, b, color, open, unit),
        "grass" => plume(ctx, t, b, open, unit),
        "bell" => bells(ctx, t, b, color, open, unit),
        "bud" => bud(ctx, b.head(), b.tip(), b.radius(), color, open, "bud", unit),
        _ => disc(ctx, t, b, color, open, unit),
    }
}

/// One petal in space: its two edges from root to tip, and its middle line.
struct Petal {
    left: Vec<V3>,
    right: Vec<V3>,
    rib: Vec<V3>,
    normal: V3,
}

fn petal(b: &Bloom, q: &Petals, j: usize, seed: &str, scene_seed: u64) -> Petal {
    const N: usize = 9;
    let mut c = Chance::new(scene_seed, &format!("{seed}.{j}"));
    let (u, v) = b.axis.basis();
    let old = ease(0.4, 1.0, b.age);
    let angle = TAU * (j as f64 + 0.16 * c.lean() + if j % 2 == 1 { 0.12 } else { 0.0 }) / q.count as f64 + b.n as f64;
    let out = u * angle.cos() + v * angle.sin();
    let across = b.axis.cross(out);
    let len = b.radius() * q.long * (1.0 + 0.09 * c.lean() - 0.14 * old * c.unit());
    // Young petals still hold together; old ones fall back past the flower's plane, each by its own amount.
    let young = 1.0 - ease(0.0, 0.3, b.age);
    let fall = old * (58.0 + 70.0 * c.unit());
    let (a0, a1) = (q.cup.0 + 34.0 * young - fall * 0.45, q.cup.1 + 30.0 * young - fall + 9.0 * c.lean());
    let twist = 18.0 * c.lean() + old * 46.0 * c.lean();
    let ruffle = Drift::new(scene_seed, &format!("{seed}.{j}/edge"));
    let mut p = b.head() + out * (b.radius() * q.from);
    let mut petal = Petal { left: vec![], right: vec![], rib: vec![], normal: b.axis };
    for i in 0..=N {
        let s = i as f64 / N as f64;
        let ang = (a0 + (a1 - a0) * s).to_radians();
        let d = (out * ang.cos() + b.axis * ang.sin()).unit();
        let side = across.turned(d, twist * s);
        let w = len * through(q.wide, s) * (1.0 - 0.22 * old);
        let up = d.cross(side).unit();
        // Petals are troughs: their edges stand up a little from the middle.
        let wave = |k: f64| up * (len * (0.10 * s + q.ruffle * ruffle.at(s * 2.3 + k) * s));
        let reach = |k: f64| d * (len * q.ruffle * 0.8 * ruffle.at(s * 3.1 + k) * s);
        petal.rib.push(p);
        petal.left.push(p + side * w + wave(0.0) + reach(5.0));
        petal.right.push(p - side * w + wave(9.0) + reach(13.0));
        if i == N / 2 {
            petal.normal = -up;
        }
        p = p + d * (len / N as f64);
    }
    if q.notch > 0.0
        && let Some(l) = petal.rib.last_mut()
    {
        *l = *l - out * (len * q.notch);
    }
    if petal.normal.dot(b.axis) < 0.0 {
        petal.normal = -petal.normal;
    }
    petal
}

fn disc(ctx: &Ctx, t: &Thing, b: &Bloom, color: Color, open: f64, unit: &mut Unit) {
    let q = petals(&b.species);
    let seed = format!("{}.{}/petal", t.id, b.n);
    let facing = b.axis.dot(ctx.cam.view_dir(b.head()));
    let mut order: Vec<(f64, usize, Petal)> = (0..q.count)
        .map(|j| {
            let p = petal(b, &q, j, &seed, ctx.scene.seed);
            let mid = p.rib.get(5).copied().unwrap_or(b.head());
            // Alternate petals form an under layer.
            let under = if q.layers > 1 && j % 2 == 0 { 2.0 } else { 0.0 };
            (ctx.depth(mid) + under * b.radius() * 0.2, j, p)
        })
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    // An old flower has lost some.
    let lost = (ease(0.62, 1.0, b.age) * q.count as f64 * 0.45).round() as usize;
    let gone: Vec<usize> = (0..lost).map(|i| (i * 3 + b.n) % q.count).collect();
    let cupped = q.cup.0 > 30.0;
    let mut center_done = false;
    if facing < 0.05 {
        sepals(ctx, b, open, unit);
    }
    let here = ctx.depth(b.head());
    for (depth, j, p) in &order {
        if gone.contains(j) {
            continue;
        }
        if cupped && !center_done && facing > -0.1 && *depth < here {
            center(ctx, b, open, unit);
            center_done = true;
        }
        let under = q.layers > 1 && j % 2 == 0;
        draw_petal(ctx, b, &q, (*j, p), color, open * if under { 0.80 } else { 1.0 }, unit);
    }
    if !center_done && facing > -0.05 {
        center(ctx, b, open, unit);
    } else if facing <= -0.05 {
        sepals(ctx, b, open, unit);
    }
}

fn draw_petal(ctx: &Ctx, b: &Bloom, q: &Petals, (j, p): (usize, &Petal), color: Color, open: f64, unit: &mut Unit) {
    let painter = ctx.painter();
    let (l, r, rib) = (ctx.seen(&p.left), ctx.seen(&p.right), ctx.seen(&p.rib));
    let mut round: Vec<Point> = l.clone();
    if q.notch > 0.0 {
        round.extend(rib.last());
    }
    round.extend(r.iter().rev());
    let mid = p.rib.get(5).copied().unwrap_or(b.head());
    let inside = p.normal.dot(ctx.cam.view_dir(mid)) > 0.0;
    let n = if inside { p.normal } else { -p.normal };
    let mut chance = Chance::new(ctx.scene.seed, &format!("{}/tone{j}", unit.key));
    // Petals are thin: lit from behind they glow.
    let lit = (0.16 + ctx.lit(mid, n, 0.72) + 0.08 * chance.lean()).clamp(0.05, 1.15);
    let color = if inside { color } else { tone::shift(color, 0.03, 0.85, 0.0) };
    let color = tone::shift(color, 0.0, 1.0, 5.0 * chance.lean());
    let far = ctx.far(mid);
    let mut f = Form::new(format!("petal{}", j + 1), "Petal", curve::outline(&[round]), color, lit).open(open).far(far);
    // The half that turns away, and the throat where petals shade each other.
    let away = if ctx.light.dir.dot(p.left.get(5).copied().unwrap_or(mid) - mid) < 0.0 { l.clone() } else { r.clone() };
    let mut back = rib.clone();
    back.reverse();
    let fold: Vec<Point> = away.iter().zip(&rib).map(|(e, m)| m.lerp(*e, 0.12)).rev().collect();
    if q.count < 12 || ctx.shows(0.55) {
        f = f.shade("half", "shaded half", curve::outline(&[away.clone(), fold]), lit * 0.66, q.count < 9);
    }
    let k = if q.count > 10 { 3 } else { 4 };
    let throat: Vec<Point> = l.iter().take(k).chain(rib.get(k)).copied().chain(r.iter().take(k).rev().copied()).collect();
    if ctx.shows(0.3) {
        f = f.shade("throat", "throat", curve::outline(&[throat]), lit * 0.42, false);
    }
    f.edges.push(crate::paint::Edge { pts: l, weight: 0.62 });
    f.edges.push(crate::paint::Edge { pts: r, weight: 0.62 });
    if ctx.look.hatch > 0.0 && q.count < 12 {
        for w in [0.25, 0.5, 0.75] {
            f.flow.push(rib.iter().zip(&away).take(7).map(|(m, e)| (m.lerp(*e, w), lit * 0.55)).collect());
        }
    }
    painter.form(unit, &f);
    if ctx.shows(0.62) && q.count < 12 && ctx.narrative() {
        let c = painter.tone(tone::shift(color, -0.05, 1.08, 0.0), lit * 0.75, open, far);
        for (i, w) in [-0.45_f64, 0.4].into_iter().enumerate() {
            let edge = if w < 0.0 { &p.left } else { &p.right };
            let v: Vec<V3> = p.rib.iter().zip(edge).skip(2).take(5).map(|(m, e)| m.lerp(*e, w.abs())).collect();
            unit.line(
                format!("petal{}.crease{}", j + 1, i + 1),
                "Crease",
                Role::Detail,
                &ctx.seen(&v),
                c,
                ctx.look.pen * 0.5,
                &[(0.0, 0.2), (0.3, 1.0), (1.0, 0.1)],
            );
        }
    }
}

/// The middle of a flower: a low dome with its own light and a ring of stamens.
fn center(ctx: &Ctx, b: &Bloom, open: f64, unit: &mut Unit) {
    let poppy = b.species == "poppy";
    let r = b.radius() * if poppy || b.species == "cosmos" { 0.19 } else { 0.27 };
    let color = if poppy { Color::rgb8(0x35, 0x2b, 0x33) } else { wither(ctx.palette.role("center"), ease(0.4, 1.0, b.age)) };
    let p = ctx.painter();
    let base = b.head() + b.axis * (r * 0.25);
    let far = ctx.far(base);
    let lit = 0.15 + ctx.lit(base, b.axis, 0.2);
    let dome = curve::ring(&ring(ctx, base, b.axis, r, 24));
    let up = ring(ctx, base + b.axis * (r * 0.38) + ctx.light.dir * (r * 0.2), b.axis, r * 0.62, 20);
    if poppy && ctx.shows(0.35) {
        // Stamens stand round it.
        let (u, v) = b.axis.basis();
        let mut c = Chance::new(ctx.scene.seed, &format!("{}/stamens", unit.key));
        let ink = p.tone(color, lit, open, far);
        for i in 0..14 {
            let (s, k) = (TAU * (f64::from(i) + 0.5 * c.lean()) / 14.0).sin_cos();
            let tip = b.head() + (u * k + v * s) * (r * c.range(1.6, 2.2)) + b.axis * (r * c.range(0.9, 1.5));
            let pts = ctx.seen(&[b.head(), b.head().lerp(tip, 0.6) + b.axis * (r * 0.2), tip]);
            unit.line(format!("stamen{}", i + 1), "Stamen", Role::Detail, &pts, ink, ctx.look.pen * 0.5, &[(0.0, 0.5), (0.85, 0.6), (1.0, 2.2)]);
        }
    }
    let f = Form::new("center", "Flower centre", dome.clone(), color, lit * 0.62).open(open).far(far).shade(
        "top",
        "lit top",
        crate::paint::within(&curve::ring(&up), &dome),
        (lit * 1.1).min(1.1),
        true,
    );
    p.form(unit, &f);
    if !poppy && ctx.shows(0.6) && !ctx.minimal() {
        let (u, v) = b.axis.basis();
        let dot = p.tone(tone::shift(color, -0.12, 1.0, -12.0), lit * 0.8, open, far);
        for i in 0..9 {
            let (s, k) = (f64::from(i) * 2.4).sin_cos();
            let q = r * (0.25 + 0.6 * (f64::from(i) / 9.0).sqrt());
            let at = base + (u * k + v * s) * q + b.axis * (r * 0.2);
            unit.add(format!("dot{}", i + 1), "Floret", Role::Detail, curve::ring(&ring(ctx, at, b.axis, r * 0.085, 8)), Fill::Flat(dot));
        }
    }
}

/// The green cup behind a flower, seen when it turns away or hangs.
fn sepals(ctx: &Ctx, b: &Bloom, open: f64, unit: &mut Unit) {
    let r = b.radius() * 0.24;
    let c = b.head() - b.axis * (r * 0.35);
    let color = wither(ctx.palette.role("stem"), ease(0.4, 1.0, b.age));
    let shape = curve::round_hull(&[seen_ball(ctx, c, r), seen_ball(ctx, c - b.axis * (r * 1.1), r * 0.45)]);
    unit.pieces.retain(|p| p.key != "sepals.shape");
    ctx.painter().form(unit, &Form::new("sepals", "Sepals", shape, color, 0.12 + ctx.lit(c, -b.axis, 0.3)).open(open).far(ctx.far(c)));
}

fn seen_ball(ctx: &Ctx, c: V3, r: f64) -> (Point, f64) {
    ctx.cam.see(c).map_or((Point::ZERO, 0.0), |s| (s.at, r * s.scale))
}

/// Queen Anne's lace: rays from one point, each ending in a small cloud of florets.
fn umbel(ctx: &Ctx, t: &Thing, b: &Bloom, color: Color, open: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}/umbel", t.id, b.n));
    let (u, v) = b.axis.basis();
    let (r, far) = (b.radius(), ctx.far(b.head()));
    let rays = 13;
    let green = p.tone(ctx.palette.role("stem"), 0.35 * ctx.sun_at(b.head()), open, far);
    let foot = b.head() - b.tip() * (r * 0.75);
    let mut heads = vec![];
    for i in 0..rays {
        let q = ((f64::from(i) + 0.4) / f64::from(rays)).sqrt();
        let (s, k) = (f64::from(i) * 2.399_963).sin_cos();
        let at = b.head() + (u * k + v * s) * (r * q * (0.95 + 0.1 * c.lean())) + b.axis * (r * 0.28 * (1.0 - q * q));
        let bow = foot.lerp(at, 0.55) + (at - b.head()) * 0.12;
        unit.line(format!("ray{}", i + 1), "Ray", Role::Detail, &ctx.seen(&[foot, bow, at]), green, ctx.look.pen * 0.6, &[(0.0, 1.0), (1.0, 0.5)]);
        heads.push((ctx.depth(at), i, at, q));
    }
    heads.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i, at, q) in heads {
        let lit = 0.18 + ctx.lit(at, (b.axis + (at - b.head()) * (0.4 / r)).unit(), 0.6) + 0.1 * c.lean();
        let size = r * (0.27 - 0.08 * q);
        // One soft mass, then the florets that catch the light on it.
        let lumps: Vec<(Point, f64)> = (0..5)
            .map(|j| {
                let (s, k) = (TAU * f64::from(j) / 5.0 + f64::from(i)).sin_cos();
                seen_ball(ctx, at + (u * k + v * s) * (size * 0.5), size * 0.42)
            })
            .collect();
        let mass = crate::paint::union(&lumps.iter().map(|(c, r)| curve::round_hull(&[(*c, *r)])).collect::<Vec<_>>());
        let mut f = Form::new(format!("floret{}", i + 1), "Florets", mass, color, lit * 0.55).open(open).far(far);
        if ctx.look.family == Family::Ink {
            f = f.edged(crate::solid::away(ctx), 0.55);
        }
        p.form(unit, &f);
        for (j, (c, r)) in lumps.iter().enumerate() {
            if ctx.shows(0.3 + 0.09 * j as f64) {
                let c = Point::new(c.x + r * 0.3 * ctx.light.dir.dot(ctx.cam.right()), c.y - r * 0.3);
                unit.add(
                    format!("floret{}.{}", i + 1, j + 1),
                    "Floret",
                    Role::Detail,
                    curve::round_hull(&[(c, r * 0.58)]),
                    Fill::Flat(p.tone(color, (lit * 1.25).min(1.1), open, far)),
                );
            }
        }
    }
}

/// A spike of small flowers, opening from below: the top is still in bud.
fn spike(ctx: &Ctx, t: &Thing, b: &Bloom, color: Color, open: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}/spike", t.id, b.n));
    let n = 26;
    let mut florets = vec![];
    for i in 0..n {
        let k = f64::from(i) / f64::from(n - 1);
        let Some((at, d)) = along(&b.stem, 0.60 + 0.395 * k) else { continue };
        let (u, v) = d.basis();
        let (s, q) = (f64::from(i) * 2.399_963).sin_cos();
        let out = (u * q + v * s).unit();
        let size = b.size * (1.7 - 1.1 * k) * c.range(0.85, 1.15);
        florets.push((ctx.depth(at + out), i, at, (out + d * 0.75).unit(), size, k));
    }
    florets.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i, at, dir, size, k) in florets {
        let tip = at + dir * size;
        let lit = 0.15 + ctx.lit(at, dir, 0.55);
        let shape = lens(ctx, at, tip, size * 0.40);
        let col = tone::mix(color, ctx.palette.role("stem"), ease(0.6, 1.0, k) * 0.7);
        p.form(
            unit,
            &Form::new(format!("floret{}", i + 1), "Floret", shape, tone::shift(col, 0.0, 1.0, 8.0 * c.lean()), lit).open(open).far(ctx.far(at)),
        );
    }
}

/// A pointed leaf shape between two places, `w` half-wide (cm).
fn lens(ctx: &Ctx, a: V3, b: V3, w: f64) -> vansoncraft_geom::PathData {
    let (pa, pb) = (seen_ball(ctx, a, 1.0), seen_ball(ctx, b, 1.0));
    let d = pb.0 - pa.0;
    let n = vansoncraft_geom::Vec2::new(-d.y, d.x) / d.hypot().max(1e-6);
    // Seen end on, it is a dot.
    let w = w * pa.1;
    let side = |s: f64| -> Vec<Point> { steps(8).map(|t| pa.0 + d * t + n * (s * w * (PI * t.powf(0.8)).sin())).collect() };
    let mut back = side(-1.0);
    back.reverse();
    if d.hypot() < w * 0.9 { curve::round_hull(&[(pa.0.lerp(pb.0, 0.5), w * 0.8)]) } else { curve::outline(&[side(1.0), back]) }
}

/// A seeding grass: spikelets set alternately along an arching tip.
fn plume(ctx: &Ctx, t: &Thing, b: &Bloom, open: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}/plume", t.id, b.n));
    let color = tone::mix(ctx.palette.role("stem"), ctx.palette.role("center"), 0.45);
    let n = 15;
    for i in 0..n {
        let k = f64::from(i) / f64::from(n - 1);
        let Some((at, d)) = along(&b.stem, 0.66 + 0.33 * k) else { continue };
        let side = d.cross(ctx.cam.toward()).unit_or(RIGHT) * if i % 2 == 0 { 1.0 } else { -1.0 };
        let dir = (d + side * (0.42 - 0.2 * k) + DOWN * 0.15).unit();
        let len = b.size * (2.3 - 1.0 * k) * c.range(0.9, 1.1);
        let lit = 0.25 + ctx.lit(at, side, 0.7);
        p.form(
            unit,
            &Form::new(format!("grain{}", i + 1), "Spikelet", lens(ctx, at, at + dir * len, len * 0.13), color, lit).open(open).far(ctx.far(at)),
        );
    }
}

/// Bells hang from one side of the stem's end, the lowest open widest.
fn bells(ctx: &Ctx, t: &Thing, b: &Bloom, color: Color, open: f64, unit: &mut Unit) {
    let p = ctx.painter();
    let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}/bells", t.id, b.n));
    let green = p.tone(ctx.palette.role("stem"), 0.4, open, 0.0);
    for i in 0..4 {
        let k = f64::from(i) / 3.0;
        let Some((at, d)) = along(&b.stem, 0.70 + 0.285 * k) else { continue };
        let side = (d.cross(ctx.cam.toward()).unit_or(RIGHT) * if i % 2 == 0 { 1.0 } else { -0.7 } + ctx.cam.toward() * c.range(-0.2, 0.7)).unit();
        let hang = (DOWN + side * 0.55 + v3(0.0, 0.0, 0.0)).unit();
        let len = b.size * (3.4 - 1.3 * k) * c.range(0.92, 1.08);
        let root = at + side * 0.9 + DOWN * 0.1;
        unit.line(
            format!("stalk{}", i + 1),
            "Stalk",
            Role::Detail,
            &ctx.seen(&[at, at.lerp(root, 0.6) + UP * 0.25, root]),
            green,
            ctx.look.pen * 0.9,
            &[],
        );
        bell(ctx, root, hang * len, color, open, &format!("bell{}", i + 1), unit);
    }
}

fn bell(ctx: &Ctx, root: V3, hang: V3, color: Color, open: f64, key: &str, unit: &mut Unit) {
    let p = ctx.painter();
    let Some(a) = ctx.cam.see(root) else { return };
    let Some(z) = ctx.cam.see(root + hang) else { return };
    let d = z.at - a.at;
    let l = d.hypot().max(1e-6);
    let (e, n) = (d / l, vansoncraft_geom::Vec2::new(-d.y, d.x) / l);
    let len = hang.dot(hang).sqrt();
    let w = |t: f64| len * a.scale * through(&[(0.0, 0.10), (0.18, 0.26), (0.6, 0.31), (1.0, 0.45)], t);
    let side = |s: f64| -> Vec<Point> { steps(10).map(|t| a.at + e * (l * t) + n * (s * w(t))).collect() };
    let mouth_flat = (hang.dot(ctx.cam.view_dir(root)).abs() * 0.8 + 0.12).min(0.9);
    // A wavy rim with five points.
    let rim: Vec<Point> = steps(30)
        .map(|t| {
            let an = PI * t;
            let point = 1.0 + 0.16 * (an * 5.0).cos().abs();
            z.at - n * (w(1.0) * an.cos()) + e * (w(1.0) * mouth_flat * an.sin() * point)
        })
        .collect();
    let mut left = side(-1.0);
    let right = side(1.0);
    left.reverse();
    let mut rim_back = rim;
    rim_back.reverse();
    let shape = curve::outline(&[right, rim_back, left]);
    let mid = root + hang * (len * 0.5);
    let lit = 0.2 + ctx.lit(mid, (ctx.cam.toward() + ctx.light.dir).unit(), 0.6) * 0.9;
    let away = if ctx.light.dir.dot(ctx.cam.right()) < 0.0 { 1.0 } else { -1.0 } * if n.x >= 0.0 { 1.0 } else { -1.0 };
    let mut mid_line: Vec<Point> = steps(10).map(|t| a.at + e * (l * t * 1.05) + n * (away * w(t) * 0.18)).collect();
    mid_line.reverse();
    let half = crate::paint::within(&curve::outline(&[side(away), mid_line]), &shape);
    let f = Form::new(key, "Bell", shape.clone(), color, lit)
        .open(open)
        .far(ctx.far(root))
        .shade("half", "shaded side", half, lit * 0.55, true)
        .edged(vansoncraft_geom::Vec2::new(away, 0.5), 0.6);
    p.form(unit, &f);
}

#[expect(clippy::too_many_arguments, reason = "one bud: where, which way, how large, what colour, how open to the light, and where it goes")]
fn bud(ctx: &Ctx, at: V3, dir: V3, r: f64, color: Color, open: f64, key: &str, unit: &mut Unit) {
    let p = ctx.painter();
    let lit = 0.2 + ctx.lit(at, dir, 0.5);
    let tip = at + dir * (r * 2.3);
    p.form(unit, &Form::new(format!("{key}.petals"), "Closed petals", lens(ctx, at, tip, r * 0.78), color, lit).open(open));
    let cup = curve::round_hull(&[seen_ball(ctx, at + dir * (r * 0.45), r * 0.72), seen_ball(ctx, at - dir * (r * 0.4), r * 0.28)]);
    p.form(unit, &Form::new(format!("{key}.cup"), "Bud cup", cup, ctx.palette.role("stem"), lit * 0.8).open(open));
}

/// Petals that have dropped: curled shells lying on what is below, each with its own shadow line.
pub fn fallen(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    let color = ctx.role(t, "color", "accent");
    let n = t.num("count").round() as usize;
    let p = ctx.painter();
    let mut unit = Unit::new(t.id.clone(), "Fallen petals", Plane::Shadows, ctx.depth(place.at) - 0.6);
    for i in 0..n {
        let mut c = Chance::new(ctx.scene.seed, &format!("{}.{}", t.id, i + 1));
        let far = t.num("scatter") * (i as f64).sqrt();
        let (s, k) = (i as f64 * 2.4 + c.unit()).sin_cos();
        let at = place.at + v3(far * k, 0.02, far * s * 0.6);
        let len = 4.4 * t.num("size") * c.range(0.8, 1.1);
        let along = RIGHT.turned(UP, c.range(-70.0, 70.0));
        let across = along.cross(UP);
        let curl = c.range(0.25, 0.55);
        let edge = |side: f64| -> Vec<V3> {
            steps(9)
                .map(|s| {
                    let w = len * 0.42 * through(&[(0.0, 0.15), (0.35, 0.8), (0.75, 1.0), (1.0, 0.25)], s);
                    let lift = len * curl * ((s - 0.45).powi(2) * 1.1 + 0.10 * (1.0 + side));
                    at + along * (len * (s - 0.5)) + across * (w * side) + UP * lift
                })
                .collect()
        };
        let (l, r) = (edge(1.0), edge(-1.0));
        let floor: Vec<V3> = l.iter().chain(r.iter().rev()).map(|q| crate::space::cast(*q, ctx.light.dir, at.y)).collect();
        let shade = p.tone(ctx.palette.role("ground"), 0.0, 0.45, 0.0);
        if ctx.look.family != Family::Minimal {
            unit.add(
                format!("{}.shade", i + 1),
                "Petal's shadow",
                Role::Tone,
                curve::ring(&ctx.seen(&floor)),
                Fill::Flat(if ctx.look.family == Family::Ink { tone::mix(ctx.look.paper, ctx.look.ink, 0.55) } else { shade }),
            );
        }
        let (sl, sr) = (ctx.seen(&l), ctx.seen(&r));
        let round: Vec<Point> = sl.iter().copied().chain(sr.iter().rev().copied()).collect();
        let lit = 0.25 + ctx.lit(at + UP * 0.5, UP, 0.5) * 1.1;
        let mut mid: Vec<Point> = sl.iter().zip(&sr).map(|(a, b)| a.lerp(*b, 0.42)).collect();
        mid.reverse();
        let f = Form::new(format!("{}", i + 1), "Fallen petal", curve::outline(&[round]), color, lit)
            .shade("half", "inside of the curl", curve::outline(&[sl.clone(), mid]), lit * 0.55, true)
            .edge(sl, 0.7)
            .edge(sr, 0.7);
        p.form(&mut unit, &f);
    }
    out.note(&t.id, "contact", true, format!("{n} petals lie on the surface, each with its own shadow"));
    out.units.push(unit);
}

/// The points that frame a bouquet: every head with its size.
pub fn extent(scene: &Scene, t: &Thing, placed: &std::collections::BTreeMap<String, Placed>) -> Vec<V3> {
    arrange(scene, t, placed)
        .iter()
        .flat_map(|b| {
            let (h, r) = (b.head(), b.radius());
            [h + UP * r, h - UP * r, h + RIGHT * r, h - RIGHT * r]
        })
        .collect()
}
