//! Someone: a skeleton solved in space, then dressed. The mood sets the whole body at once (spine,
//! head, shoulders, hands), hands and feet are placed by what they do and the joints between them
//! follow, and the body is balanced over what carries it, whatever it is loaded with.

use std::collections::BTreeMap;

use vansoncraft_color::Color;
use vansoncraft_geom::{PathData, Point};

use crate::compile::{Ctx, Out, Placed, facing};
use crate::curve::{self, steps};
use crate::paint::{Family, Fill, Form, Plane, Role, Unit, within};
use crate::scene::{Scene, Thing};
use crate::solid::{self, Block};
use crate::space::{DOWN, RIGHT, UP, V3, v3};
use crate::tone;

/// What the body says, in degrees and shares; each mood is one line.
#[derive(Clone, Copy, Debug)]
struct Mood {
    lean: f64,
    curl: f64,
    sway: f64,
    nod: f64,
    turn: f64,
    tilt: f64,
    /// Uneven shoulders.
    drop: f64,
    /// Both shoulders up (1) or down (−1).
    lift: f64,
    /// How far the eyelids are down.
    lids: f64,
    /// Which way the brows or lids slope: up in the middle (1), down (−1).
    brow: f64,
}

const fn mood_of(v: [f64; 10]) -> Mood {
    let [lean, curl, sway, nod, turn, tilt, drop, lift, lids, brow] = v;
    Mood { lean, curl, sway, nod, turn, tilt, drop, lift, lids, brow }
}

const CALM: Mood = mood_of([1.0, 6.0, 0.0, 4.0, 0.0, 0.0, 0.10, 0.0, 0.16, 0.0]);

fn mood(name: &str) -> Mood {
    match name {
        "waiting" => mood_of([7.0, 27.0, 3.0, 15.0, 20.0, 8.0, 0.55, -0.35, 0.30, 0.6]),
        "defeated" => mood_of([16.0, 40.0, 3.0, 37.0, 4.0, 5.0, 0.40, -0.9, 0.52, 0.7]),
        "hopeful" => mood_of([3.0, 1.0, -2.0, -13.0, 20.0, 9.0, 0.15, 0.25, 0.02, 0.6]),
        "hesitant" => mood_of([-2.0, 15.0, -3.0, 13.0, 0.0, 9.0, 0.30, 0.55, 0.12, 0.8]),
        "curious" => mood_of([12.0, 4.0, 2.0, 2.0, 12.0, 15.0, 0.20, 0.1, 0.0, 0.2]),
        "proud" => mood_of([-4.0, -7.0, 0.0, -8.0, 0.0, 0.0, 0.0, 0.2, 0.22, -0.2]),
        "tired" => mood_of([9.0, 28.0, 5.0, 25.0, -6.0, 11.0, 0.55, -0.7, 0.60, 0.3]),
        "joyful" => mood_of([-4.0, -8.0, 3.0, -15.0, 8.0, 6.0, 0.10, 0.4, 0.0, 0.3]),
        "afraid" => mood_of([-8.0, 27.0, 0.0, 9.0, -8.0, 4.0, 0.10, 1.0, 0.0, 1.0]),
        _ => CALM,
    }
}

/// A mouth says little; the body has said it already.
fn mouth(mood: &str) -> f64 {
    match mood {
        "joyful" => 1.0,
        "hopeful" => 0.5,
        "proud" => 0.35,
        "calm" => 0.2,
        "waiting" | "hesitant" => -0.15,
        "tired" => -0.3,
        "afraid" => -0.5,
        "defeated" => -0.6,
        _ => 0.0,
    }
}

/// Proportions, as shares of the standing height.
#[derive(Clone, Copy, Debug)]
struct Shape {
    head: f64,
    neck: f64,
    trunk: f64,
    leg: f64,
    arm: f64,
    shoulder: f64,
    hip: f64,
    /// Thickness of an arm and a leg.
    limb: f64,
    robot: bool,
}

fn shape(t: &Thing) -> Shape {
    let heads = |d: f64| t.or("heads", d);
    match t.word("build") {
        "robot" => {
            let head = 1.0 / heads(3.5);
            Shape { head, neck: 0.045, trunk: 0.31, leg: 0.93 - head - 0.31, arm: 0.43, shoulder: 0.185, hip: 0.095, limb: 0.032, robot: true }
        }
        "adult" | "elder" => {
            let head = 1.0 / heads(if t.word("build") == "adult" { 6.1 } else { 5.9 });
            Shape { head, neck: 0.045, trunk: 0.30, leg: 0.655 - head, arm: 0.42, shoulder: 0.116, hip: 0.056, limb: 0.035, robot: false }
        }
        _ => {
            let head = 1.0 / heads(3.6);
            Shape { head, neck: 0.018, trunk: 0.285, leg: 0.697 - head, arm: 0.345, shoulder: 0.108, hip: 0.056, limb: 0.042, robot: false }
        }
    }
}

pub fn height(t: &Thing) -> f64 {
    t.or(
        "height",
        match t.word("build") {
            "robot" => 92.0,
            "adult" => 172.0,
            "elder" => 164.0,
            _ => 108.0,
        },
    )
}

/// A solved body. Sides are as seen in the picture: `[left, right]`.
#[derive(Clone, Debug)]
pub struct Rig {
    h: f64,
    shape: Shape,
    pelvis: V3,
    chest: V3,
    neck: V3,
    head: V3,
    /// Right, up and front of the trunk and of the head.
    trunk_axes: [V3; 3],
    head_axes: [V3; 3],
    shoulder: [V3; 2],
    elbow: [V3; 2],
    hand: [V3; 2],
    hip: [V3; 2],
    knee: [V3; 2],
    foot: [V3; 2],
    /// The way each foot points.
    toe: [V3; 2],
    /// Front of the whole body.
    front: V3,
    /// The body's own direction of the picture's right.
    side: V3,
    lids: f64,
    brow: f64,
    /// The corners of the mouth: up (1) or down (−1).
    mouth: f64,
    /// The feet's distance from the ground.
    hang: f64,
    /// How far the centre of mass is outside its support (cm); 0 is balanced.
    pub off: f64,
    pub mass: V3,
    sits: bool,
    /// The leg the line of the body runs down, and how far it leaves the middle for it.
    carries: usize,
    leans_on: f64,
}

fn two<T: Copy>(v: &[T; 2], i: usize) -> T {
    let [a, b] = v;
    if i == 0 { *a } else { *b }
}

/// Where the middle joint of a two-bone limb goes: bent towards `pole`. Out of reach, the limb is
/// straight and the end comes as near as it can.
fn bend(a: V3, target: V3, l1: f64, l2: f64, pole: V3) -> (V3, V3) {
    let d = target - a;
    let reach = crate::space::between(d.len(), (l1 - l2).abs() + 0.01, (l1 + l2) * 0.998);
    let dir = d.unit_or(DOWN);
    let end = a + dir * reach;
    let x = (reach * reach + l1 * l1 - l2 * l2) / (2.0 * reach);
    let y = (l1 * l1 - x * x).max(0.0).sqrt();
    let out = (pole - dir * pole.dot(dir)).unit_or(dir.cross(RIGHT).unit_or(UP));
    (a + dir * x + out * y, end)
}

/// The part of a scene that decides a body: solved again wherever it is needed.
pub fn solve(scene: &Scene, t: &Thing, placed: &BTreeMap<String, Placed>) -> Rig {
    let place = placed.get(&t.id).copied().unwrap_or(Placed { at: V3::default(), turn: 0.0, half: v3(1.0, 1.0, 1.0), top: None, drop: 0.0 });
    let s = shape(t);
    let h = height(t);
    let (right, front) = facing(place.turn);
    let az = super::azimuth(scene);
    let page_right = RIGHT.turned(UP, az);
    // The body's own direction that is the picture's right.
    let side = if right.dot(page_right) >= -0.02 { right } else { -right };
    let m = mood(t.word("mood"));
    let k = t.num("moodAmount");
    let blend = |a: f64, b: f64| a + (b - a) * k;
    let mut m = Mood {
        lean: t.or("lean", blend(CALM.lean, m.lean)),
        curl: t.or("curl", blend(CALM.curl, m.curl)),
        sway: t.or("sway", blend(CALM.sway, m.sway)),
        nod: t.or("headNod", blend(CALM.nod, m.nod)),
        turn: t.or("headTurn", blend(CALM.turn, m.turn)),
        tilt: t.or("headTilt", blend(CALM.tilt, m.tilt)),
        drop: t.or("shoulders", blend(CALM.drop, m.drop)),
        lift: blend(CALM.lift, m.lift),
        lids: blend(CALM.lids, m.lids).clamp(0.0, 0.85),
        brow: blend(CALM.brow, m.brow),
    };
    let pose = t.word("pose");
    if t.word("build") == "elder" {
        m.curl += 14.0;
        m.lean += 4.0;
    }
    if pose == "run" {
        m.lean += 16.0;
    } else if pose == "walk" {
        m.lean += 4.0;
    } else if pose == "crouch" {
        m.lean += 24.0;
        m.curl += 12.0;
    }
    let load = load(scene, t);
    let mut rig = build(t, &s, h, place, pose, &m, side, front, load);
    if pose != "sit" && t.given("lean").is_none() {
        // Lean against the load until the weight is over the feet.
        for _ in 0..24 {
            // The weight goes over the feet, nearer the one that carries it.
            let (a, b) = (two(&rig.foot, weight_on(load)), two(&rig.foot, 1 - weight_on(load)));
            let o = rig.mass - a.lerp(b, 0.5 - 0.22 * at_ease(t, pose));
            let (fwd, lat) = (o.dot(front), o.dot(side));
            let slack = if pose == "run" {
                0.10
            } else if pose == "walk" {
                0.05
            } else {
                0.012
            } * h;
            if fwd.abs() < slack && lat.abs() < 0.01 * h {
                break;
            }
            m.lean = (m.lean - (fwd - slack * fwd.signum()) / h * 38.0).clamp(-24.0, 40.0);
            if t.given("sway").is_none() {
                m.sway = (m.sway - lat / h * 60.0).clamp(-22.0, 22.0);
            }
            rig = build(t, &s, h, place, pose, &m, side, front, load);
        }
    }
    look(scene, t, placed, &mut rig, &m);
    rig.off = off_balance(&rig);
    rig
}

/// What is carried: `(share of the body's own weight, which hand, on the back)`.
fn load(scene: &Scene, t: &Thing) -> (f64, Hand, bool, bool) {
    let Some(held) = t.said("holds").and_then(|i| scene.thing(i)) else { return (0.0, Hand::Right, false, false) };
    let which = Hand::of(t);
    match held.kind.id {
        // As heavy as its size cubed says, against the body's own.
        "bag" => {
            // One too large for a hand goes on the back, and takes both hands to steady.
            let back = held.num("size") > height(t) * 0.34;
            (
                (held.num("size") / height(t)).powi(2) * 1.7 * (0.25 + held.num("weight")),
                if back && t.said("holdWith").is_none() { Hand::Both } else { which },
                back,
                false,
            )
        }
        "umbrella" => (0.03, which, false, true),
        _ => (0.01, which, false, false),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hand {
    Left,
    Right,
    Both,
}

impl Hand {
    fn of(t: &Thing) -> Self {
        match t.said("holdWith") {
            Some("left") => Self::Left,
            Some("both") => Self::Both,
            _ => Self::Right,
        }
    }
    fn has(self, i: usize) -> bool {
        self == Self::Both || (self == Self::Left) == (i == 0)
    }
}

#[expect(clippy::too_many_arguments, reason = "one body: who, how built, how tall, where, doing what, in what mood, facing where, carrying what")]
fn build(t: &Thing, s: &Shape, h: f64, place: Placed, pose: &str, m: &Mood, side: V3, front: V3, load: (f64, Hand, bool, bool)) -> Rig {
    let sits = pose == "sit";
    let leg = s.leg * h;
    let (thigh, shin) = (leg * 0.50, leg * 0.50);
    let ankle = 0.045 * h;
    let ground = place.at.y;
    // Pelvis: on the seat, or as high as the bent legs hold it.
    let seat_r = if s.robot { 0.075 } else { 0.070 } * h;
    let stand = ground + leg + ankle;
    let pelvis = place.at
        + side * (at_ease(t, pose) * 0.024 * h * if weight_on(load) == 0 { -1.0 } else { 1.0 })
        + UP * match pose {
            "sit" => seat_r,
            "crouch" => (stand - ground) * 0.52,
            "walk" => (stand - ground) * 0.965,
            "run" => (stand - ground) * 0.93,
            _ => (stand - ground) * 0.992,
        }
        + if pose == "crouch" { front * (-0.06 * h) } else { V3::default() };
    // Trunk: leans as a whole, and curls more towards the neck. `side` leans to the picture's right.
    let across = UP.cross(front);
    let tip = |lean: f64, sway: f64| UP.turned(across, lean).turned(front, if side.dot(across) >= 0.0 { -sway } else { sway }).unit();
    let trunk = s.trunk * h;
    let low = tip(m.lean, m.sway);
    let high = tip(m.lean + m.curl, m.sway * 1.6);
    let chest = pelvis + low * (trunk * 0.52);
    let neck = chest + high * (trunk * 0.48);
    let mid = (neck - pelvis).unit();
    let tr = (side - mid * side.dot(mid)).unit();
    let trunk_axes = [tr, mid, square(tr, mid, front)];
    let shrug = m.lift * 0.022 * h;
    // Shoulders slope from the neck; a machine's sit square.
    let shoulder_mid = neck - high * (if s.robot { 0.045 } else { 0.070 } * h);
    let shoulder = [-1.0, 1.0].map(|q: f64| {
        shoulder_mid
            + tr * (q * s.shoulder * h)
            + UP * (shrug + q * (m.drop * 0.030 - at_ease(t, pose) * 0.010 * if weight_on(load) == 0 { -1.0 } else { 1.0 }) * h)
            + front * (m.curl.max(0.0) / 60.0 * 0.05 * h)
    });
    // Standing at ease, the hip over the straight leg rides up and out.
    let ease = at_ease(t, pose);
    let over = if weight_on(load) == 0 { -1.0 } else { 1.0 };
    let hip = [-1.0, 1.0].map(|q: f64| pelvis + side * (q * s.hip * h) + UP * (q * over * ease * 0.012 * h));
    let mut rig = Rig {
        h,
        shape: *s,
        pelvis,
        chest,
        neck,
        head: neck,
        trunk_axes,
        head_axes: [side, UP, front],
        shoulder,
        elbow: shoulder,
        hand: shoulder,
        hip,
        knee: hip,
        foot: hip,
        toe: [front, front],
        front,
        side,
        lids: m.lids,
        brow: m.brow,
        mouth: mouth(t.word("mood")) * t.num("moodAmount").min(1.0),
        hang: 0.0,
        off: 0.0,
        mass: pelvis,
        sits,
        carries: weight_on(load),
        leans_on: if pose == "stand" { at_ease(t, pose) } else { 1.0 },
    };
    legs(t, &mut rig, pose, (thigh, shin, ankle), (ground, weight_on(load)), place);
    arms(t, &mut rig, pose, load);
    rig.head = neck + high.lerp(UP, 0.35).unit() * ((s.neck + s.head * 0.5) * h);
    rig.mass = mass(&rig, load);
    rig
}

/// The leg that carries a standing body: the one away from what it holds.
fn weight_on(load: (f64, Hand, bool, bool)) -> usize {
    usize::from(load.0 > 0.0 && load.1 == Hand::Left)
}

/// How far a standing body lets its weight down on one leg. Nobody at ease stands on both alike.
fn at_ease(t: &Thing, pose: &str) -> f64 {
    if !matches!(pose, "stand" | "lean") || t.said("holds").is_some_and(|_| t.word("mood") == "afraid") {
        return 0.0;
    }
    let of = |m: &str| match m {
        "waiting" | "tired" => 1.0,
        "curious" | "calm" => 0.8,
        "hopeful" | "defeated" => 0.6,
        "hesitant" => 0.45,
        "proud" | "joyful" => 0.3,
        _ => 0.12,
    };
    let k = t.num("moodAmount").min(1.0);
    of("calm") + (of(t.word("mood")) - of("calm")) * k
}

/// The third direction of a frame, on the same side as `front`.
fn square(side: V3, up: V3, front: V3) -> V3 {
    let n = side.cross(up).unit();
    if n.dot(front) < 0.0 { -n } else { n }
}

fn legs(t: &Thing, rig: &mut Rig, pose: &str, (thigh, shin, ankle): (f64, f64, f64), (ground, carries): (f64, usize), place: Placed) {
    let (front, side, h) = (rig.front, rig.side, rig.h);
    let stride = t.or(
        "stride",
        match pose {
            "run" => 1.15,
            "walk" => 0.62,
            _ => 0.0,
        },
    ) * (thigh + shin)
        * 0.5;
    for i in 0..2 {
        let q = if i == 0 { -1.0 } else { 1.0 };
        let hip = two(&rig.hip, i);
        let (target, pole, toe) = match pose {
            "sit" => {
                // Thighs lie on the seat; shins hang, or the feet stand if they reach.
                let floor = ground - place.drop;
                let swing = t.or("feetSwing", 7.0) + q * 4.5;
                let knee = hip + (front + side * (q * 0.10)).unit() * thigh + DOWN * (0.015 * h);
                let down = DOWN.turned(front.cross(DOWN).unit_or(side), swing).unit();
                let foot = knee + down * shin;
                let (foot, stands) = if foot.y - ankle <= floor { (v3(foot.x, floor + ankle, foot.z), true) } else { (foot, false) };
                rig.hang = if stands { 0.0 } else { foot.y - ankle - floor };
                let toes = if stands { front } else { (front + DOWN * 0.22).unit() };
                set(&mut rig.knee, i, knee);
                set(&mut rig.foot, i, foot);
                // Feet turned a little in: a small body, not at ease.
                set(&mut rig.toe, i, (toes - side * (q * 0.16)).unit());
                continue;
            }
            "walk" | "run" => {
                let lead = if i == 1 { 1.0 } else { -1.0 };
                let lift = if lead < 0.0 { if pose == "run" { 0.42 } else { 0.10 } } else { 0.0 } * thigh;
                let foot = v3(hip.x, ground + ankle + lift, hip.z) + front * (lead * stride);
                (
                    foot,
                    (front + UP * 0.1).unit(),
                    if lead < 0.0 { (front + DOWN * if pose == "run" { 1.1 } else { 0.45 }).unit() } else { (front + UP * 0.12).unit() },
                )
            }
            "crouch" => (v3(hip.x, ground + ankle, hip.z) + side * (q * 0.05 * h) + front * (0.08 * h), (front + side * (q * 0.5)).unit(), front),
            _ => {
                let apart = if pose == "lean" { 0.07 } else { 0.022 };
                let ease = at_ease(t, pose);
                // The leg with no weight on it stands out and forward, its knee let go.
                let (out, on) = if i == carries { (-0.012 * ease, 0.0) } else { (0.034 * ease, 0.055 * ease) };
                let foot = v3(hip.x, ground + ankle, hip.z) + side * (q * (apart + out) * h) + front * ((q * 0.02 + on) * h);
                (foot, (front + side * (q * 0.35 * ease)).unit(), (front + side * (q * (0.24 + 0.4 * if i == carries { 0.0 } else { ease }))).unit())
            }
        };
        let (knee, foot) = bend(hip, target, thigh, shin, pole);
        set(&mut rig.knee, i, knee);
        set(&mut rig.foot, i, foot);
        set(&mut rig.toe, i, toe);
    }
}

fn set<T>(v: &mut [T; 2], i: usize, to: T) {
    if let Some(s) = v.get_mut(i) {
        *s = to;
    }
}

fn arms(t: &Thing, rig: &mut Rig, pose: &str, load: (f64, Hand, bool, bool)) {
    let (front, side, h) = (rig.front, rig.side, rig.h);
    let arm = rig.shape.arm * h;
    let (upper, fore) = (arm * 0.5, arm * 0.5);
    let holds = t.said("holds").is_some();
    for i in 0..2 {
        let q = if i == 0 { -1.0 } else { 1.0 };
        let sh = two(&rig.shoulder, i);
        let says = t.said(if i == 0 { "leftHand" } else { "rightHand" }).filter(|w| *w != "auto");
        let does = says.unwrap_or_else(|| {
            if holds && load.1.has(i) {
                return if load.2 {
                    "carry"
                } else if load.3 {
                    "shelter"
                } else {
                    "hold"
                };
            }
            match (pose, t.word("mood")) {
                ("sit", "waiting" | "hopeful" | "hesitant") => "bench",
                ("sit", _) => "rest",
                ("crouch", _) => "knee",
                (_, "joyful") => "raise",
                (_, "proud") => "hip",
                (_, "afraid") => "chin",
                ("stand" | "lean", "waiting" | "hesitant") if !holds && i != weight_on(load) => "fold",
                ("stand" | "lean", "curious") if i != weight_on(load) => "chin",
                _ => "hang",
            }
        });
        let knee = two(&rig.knee, i);
        let hip = two(&rig.hip, i);
        let out = side * q;
        let down_back = (DOWN * 0.8 - front * 0.7 + out * 0.55).unit();
        let (target, pole) = match does {
            "rest" => (hip.lerp(knee, 0.62) + UP * (0.058 * h), down_back),
            "knee" => (knee + UP * (0.050 * h), down_back),
            // Flat beside the hip, on the empty place.
            "bench" => {
                (v3(hip.x, rig.pelvis.y - 0.050 * h, hip.z) + out * (0.270 * h) + front * (0.075 * h), (out * 0.45 - front * 0.8 + DOWN * 0.1).unit())
            }
            // Before the body, a little to its own side, where it can be looked at.
            "hold" if rig.sits => (rig.pelvis + front * (0.260 * h) + out * (0.165 * h) + UP * (0.085 * h), down_back),
            "hold" => (rig.chest + front * (0.20 * h) + out * (0.10 * h) - UP * (0.02 * h), down_back),
            // An umbrella's handle is held out to the side, below the chin, where it hides nobody's face.
            "shelter" => (sh + front * (0.135 * h) + out * (0.050 * h) - UP * (0.125 * h), (DOWN + out * 0.55 - front * 0.2).unit()),
            "reach" => (sh + front * (arm * 0.86) + UP * (0.02 * h), down_back),
            "raise" => (sh + UP * (arm * 0.70) + out * (arm * 0.66) + front * (0.02 * h), (out - UP * 0.6).unit()),
            "wave" => (sh + UP * (arm * 0.62) + out * (arm * 0.34), (out - UP * 0.6).unit()),
            "chin" => (rig.neck + front * (0.13 * h) + out * (0.045 * h) + UP * (0.01 * h), (DOWN + out * 0.5).unit()),
            "hip" => (hip + out * (0.075 * h) + UP * (0.10 * h), (out - front * 0.35).unit()),
            "point" => (sh + front * (arm * 0.80) + out * (arm * 0.45) + UP * (0.05 * h), down_back),
            // The fist is up and forward, and stops short.
            "knock" => (sh + front * (arm * 0.60) + UP * (0.085 * h) - out * (0.02 * h), (DOWN + out * 0.4).unit()),
            "carry" => (sh + front * (0.105 * h) - UP * (0.055 * h) - out * (0.01 * h), (DOWN + out * 0.55).unit()),
            // Across the body, holding its own other arm.
            "fold" => {
                (two(&rig.shoulder, 1 - i) + DOWN * (arm * 0.50) + front * (0.075 * h) + out * (0.010 * h), (DOWN + out * 0.35 + front * 0.1).unit())
            }
            _ if i != weight_on(load) && at_ease(t, pose) > 0.2 => {
                (sh + DOWN * (arm * 0.90) + out * (0.030 * h) + front * (0.095 * h), (-front + out * 0.7).unit())
            }
            _ => (sh + DOWN * (arm * 0.965) + out * (0.045 * h) + front * (0.035 * h), (-front + out * 0.4).unit()),
        };
        let (target, pole) = if matches!(pose, "walk" | "run") && matches!(does, "hang") {
            let swing = if pose == "run" { 0.95 } else { 0.62 } * if i == 1 { -1.0 } else { 1.0 };
            let up = if pose == "run" { 0.55 } else { 0.95 };
            (sh + DOWN * (arm * up) + front * (arm * swing * 0.62) + out * (0.03 * h), (-front + DOWN * 0.3).unit())
        } else {
            (target, pole)
        };
        let (elbow, hand) = bend(sh, target, upper, fore, pole);
        set(&mut rig.elbow, i, elbow);
        set(&mut rig.hand, i, hand);
    }
}

/// The centre of mass, from the shares each part of a body weighs.
fn mass(r: &Rig, load: (f64, Hand, bool, bool)) -> V3 {
    let head = if r.shape.robot { 0.22 } else { 0.08 + r.shape.head * 0.35 };
    let mut sum = r.head * head + r.chest * 0.34 + r.pelvis * 0.16;
    let mut w = head + 0.50;
    for i in 0..2 {
        sum = sum + two(&r.elbow, i) * 0.05 + two(&r.knee, i) * 0.12 + two(&r.foot, i) * 0.03;
        w += 0.20;
    }
    let at = if load.2 {
        r.chest - r.front * (0.17 * r.h)
    } else if load.1 == Hand::Left {
        r.hand[0]
    } else {
        r.hand[1]
    };
    sum = sum + at * load.0;
    sum * (1.0 / (w + load.0))
}

fn off_balance(r: &Rig) -> f64 {
    let c = v3(r.mass.x, 0.0, r.mass.z);
    if r.sits {
        // Held by the seat from behind the hips to the thighs.
        let o = c - v3(r.pelvis.x, 0.0, r.pelvis.z);
        let (f, s) = (o.dot(r.front), o.dot(r.side).abs());
        return (-0.09 * r.h - f).max(f - 0.26 * r.h).max(s - 0.12 * r.h).max(0.0);
    }
    let mid = (r.foot[0] + r.foot[1]) * 0.5;
    let o = c - v3(mid.x, 0.0, mid.z);
    let half = (r.foot[0] - r.foot[1]) * 0.5;
    let (f, s) = (o.dot(r.front), o.dot(r.side).abs());
    (f.abs() - half.dot(r.front).abs() - 0.075 * r.h).max(s - half.dot(r.side).abs() - 0.03 * r.h).max(0.0)
}

/// Turn the head: by the mood, or to what it looks at.
fn look(scene: &Scene, t: &Thing, placed: &BTreeMap<String, Placed>, r: &mut Rig, m: &Mood) {
    let (mut turn, mut nod) = (m.turn, m.nod);
    let right_is_side = UP.cross(r.front).dot(r.side) >= 0.0;
    if let Some(p) = t.said("looksAt").and_then(|i| placed.get(i)) {
        let to = if t.said("looksAt") == t.said("holds") { r.hand[usize::from(Hand::of(t) != Hand::Left)] } else { p.middle() };
        let d = (to - r.head).unit();
        if t.given("headTurn").is_none() {
            turn = d.dot(r.side).atan2(d.dot(r.front)).to_degrees().clamp(-68.0, 68.0);
        }
        if t.given("headNod").is_none() {
            nod = (-d.y).asin().to_degrees().clamp(-35.0, 42.0) * 0.85 + m.nod * 0.15;
        }
    } else if t.given("headTurn").is_none() && scene.first("bench").is_some() && r.sits {
        // Alone on a bench, it looks along the empty side of it.
        let along = t.given("along").unwrap_or(0.0);
        turn = if along > 0.05 { -turn.abs() } else { turn };
    }
    let yaw = if right_is_side { turn } else { -turn };
    let f0 = r.front.turned(UP, yaw);
    let s0 = if UP.cross(f0).dot(r.side) >= 0.0 { UP.cross(f0) } else { -UP.cross(f0) };
    let ax = UP.cross(f0);
    let f1 = f0.turned(ax, nod);
    let u1 = UP.turned(ax, nod);
    let roll = if right_is_side { -m.tilt } else { m.tilt };
    r.head_axes = [s0.turned(f1, roll).unit(), u1.turned(f1, roll).unit(), f1.unit()];
    // The skull sits over the neck, and goes forward as the head goes down.
    r.head = r.neck + (r.head - r.neck).len_dir(r.head_axes[1], 0.55) + f0 * ((nod.max(0.0) / 90.0) * r.shape.head * r.h * 0.45);
}

impl V3 {
    /// This vector's length, in a direction part of the way to `to`.
    fn len_dir(self, to: V3, k: f64) -> V3 {
        self.unit().lerp(to, k).unit() * self.len()
    }
}

impl Rig {
    pub fn chest(&self) -> V3 {
        self.chest
    }
    /// The light in a robot's chest, where it has one.
    pub fn lamp(&self, t: &Thing) -> Option<V3> {
        (self.shape.robot && t.flag("glow")).then(|| self.chest + self.trunk_axes[2] * (0.11 * self.h))
    }
    pub const fn tall(&self) -> f64 {
        self.h
    }
    /// What the rain gets to first: the top of the head and both shoulders, as seen left and right.
    pub fn wet_points(&self) -> (V3, V3, V3) {
        (self.head + UP * (self.shape.head * self.h * 0.45), self.shoulder[0], self.shoulder[1])
    }
    /// Where its weight sits, for what must be drawn with it.
    pub const fn middle(&self) -> V3 {
        self.pelvis
    }
    /// Each shoulder with its hand.
    pub fn shoulders(&self) -> [(V3, V3); 2] {
        [(self.shoulder[0], self.hand[0]), (self.shoulder[1], self.hand[1])]
    }
    /// The hand that is about to knock, if one is.
    pub fn knocking(&self, t: &Thing) -> Option<V3> {
        [("leftHand", 0), ("rightHand", 1)].into_iter().find(|(k, _)| t.said(k) == Some("knock")).map(|(_, i)| two(&self.hand, i))
    }
}

/// Where a held thing's foot goes.
pub fn held_at(scene: &Scene, t: &Thing, placed: &BTreeMap<String, Placed>, held: &Thing) -> (V3, f64) {
    let r = solve(scene, t, placed);
    let i = usize::from(Hand::of(t) != Hand::Left);
    let hand = if Hand::of(t) == Hand::Both { (r.hand[0] + r.hand[1]) * 0.5 } else { two(&r.hand, i) };
    let palm = r.h * if r.shape.robot { 0.040 } else { 0.026 };
    match held.kind.id {
        "bag" if held.num("size") > r.h * 0.34 => {
            let s = held.num("size");
            (r.chest - r.front * (s * 0.30 + 0.05 * r.h) - UP * (s * 0.52), r.front.x.atan2(r.front.z).to_degrees())
        }
        "bag" => (hand - UP * (held.num("size") * 1.06), r.front.x.atan2(r.front.z).to_degrees()),
        "umbrella" => (hand, 0.0),
        _ => (hand + UP * palm + r.front * (palm * 0.35), r.front.x.atan2(r.front.z).to_degrees()),
    }
}

pub fn extent(scene: &Scene, t: &Thing, placed: &BTreeMap<String, Placed>) -> Vec<V3> {
    let r = solve(scene, t, placed);
    let k = r.shape.head * r.h * 0.55;
    let mut v = vec![r.head + UP * k, r.head + r.side * k, r.head - r.side * k, r.pelvis];
    v.extend(r.hand);
    v.extend(r.elbow);
    v.extend(r.knee);
    v.extend(r.foot.map(|f| f + DOWN * (0.045 * r.h)));
    v
}

/// Half sizes for placing beside other things.
pub fn size(t: &Thing) -> V3 {
    let h = height(t);
    match t.word("pose") {
        "sit" => v3(0.24 * h, 0.62 * h, 0.12 * h),
        _ => v3(0.15 * h, h, 0.10 * h),
    }
}

/// Several people in one picture don't all wear one colour.
fn main_role(scene: &Scene, t: &Thing) -> &'static str {
    let n = scene.things.iter().filter(|o| o.kind.id == "figure").position(|o| o.id == t.id).unwrap_or(0);
    ["body", "glaze", "stone", "petal", "wood"].get(n % 5).copied().unwrap_or("body")
}

struct Colors {
    main: Color,
    second: Color,
    skin: Color,
}

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let r = solve(ctx.scene, t, ctx.placed);
    let c = Colors { main: ctx.role(t, "color", main_role(ctx.scene, t)), second: ctx.role(t, "color2", "body2"), skin: ctx.palette.role("skin") };
    let far = ctx.depth(r.pelvis);
    let d = |p: V3| ctx.depth(p);
    let key = |s: &str| format!("{}.{s}", t.id);
    // Limbs go before or behind the trunk by where they are; each keeps its own group.
    for i in 0..2 {
        let name = if i == 0 { "Left" } else { "Right" };
        let part = if i == 0 { "leftLeg" } else { "rightLeg" };
        let mid = (two(&r.knee, i) + two(&r.foot, i)) * 0.5;
        let back = !r.sits && d(mid) > far;
        let mut u = Unit::new(
            key(part),
            format!("{name} leg"),
            Plane::Subject,
            if back { far + 1.5 } else { far + if r.sits { -0.6 } else { 0.5 } } + d(mid) * 1e-4,
        );
        if r.shape.robot {
            robot_leg(ctx, &r, i, &c, &mut u)
        } else {
            leg(ctx, t, &r, i, &c, &mut u)
        }
        out.units.push(u);
        let part = if i == 0 { "leftArm" } else { "rightArm" };
        let mid = (two(&r.elbow, i) + two(&r.hand, i)) * 0.5;
        let front = d(mid) < d(r.chest) + 0.02 * r.h;
        let mut u = Unit::new(key(part), format!("{name} arm"), Plane::Subject, if front { far - 3.0 } else { far + 3.0 } + (d(mid) - far) * 1e-2);
        if r.shape.robot {
            robot_arm(ctx, &r, i, &c, &mut u)
        } else {
            arm(ctx, t, &r, i, &c, &mut u)
        }
        out.units.push(u);
        if !r.shape.robot && grips(ctx, t, i) && !load(ctx.scene, t).2 {
            grip(ctx, t, &r, i, &c, out);
        }
    }
    let mut u = Unit::new(key("body"), "Body", Plane::Subject, far);
    if r.shape.robot {
        robot_trunk(ctx, t, &r, &c, &mut u)
    } else {
        trunk(ctx, t, &r, &c, &mut u)
    }
    out.units.push(u);
    let front = d(r.head) <= d(r.neck) + 0.05 * r.h;
    let mut u = Unit::new(key("head"), "Head", Plane::Subject, if front { far - 1.5 } else { far + 0.4 });
    if r.shape.robot {
        robot_head(ctx, t, &r, &c, &mut u)
    } else {
        head(ctx, t, &r, &c, &mut u)
    }
    out.units.push(u);
    shadow(ctx, t, &r, out);
    report(ctx, t, &r, out);
}

fn shadow(ctx: &Ctx, t: &Thing, r: &Rig, out: &mut Out) {
    let k = r.shape.head * r.h;
    ctx.cast_balls(out, &t.id, &[(r.head, k * 0.52)]);
    ctx.cast_balls(out, &t.id, &[(r.neck - r.trunk_axes[1] * (0.06 * r.h), 0.10 * r.h), (r.pelvis, 0.09 * r.h)]);
    let w = r.shape.limb * r.h;
    for i in 0..2 {
        ctx.cast_balls(out, &t.id, &[(two(&r.shoulder, i), w), (two(&r.elbow, i), w), (two(&r.hand, i), w * 1.3)]);
        ctx.cast_balls(out, &t.id, &[(two(&r.hip, i), w * 1.4), (two(&r.knee, i), w * 1.2), (two(&r.foot, i), w * 1.2)]);
    }
}

fn report(ctx: &Ctx, t: &Thing, r: &Rig, out: &mut Out) {
    // The line runs down between the legs of someone standing square, and down the leg that
    // carries the weight of someone at ease.
    let leg = |v: &[V3; 2]| two(v, 0).lerp(two(v, 1), 0.5).lerp(two(v, r.carries), r.leans_on);
    let line: Vec<V3> = vec![r.head + r.head_axes[1] * (r.shape.head * r.h * 0.4), r.neck, r.chest, r.pelvis, leg(&r.knee), leg(&r.foot)];
    out.gesture.push((t.id.clone(), smooth_line(&ctx.seen(&line))));
    for i in 0..2 {
        out.gesture.push((t.id.clone(), smooth_line(&ctx.seen(&[two(&r.shoulder, i), two(&r.elbow, i), two(&r.hand, i)]))));
        if i == 0 {
            out.gesture.push((t.id.clone(), smooth_line(&ctx.seen(&[two(&r.hip, i), two(&r.knee, i), two(&r.foot, i)]))));
        }
    }
    for p in [r.head, r.neck, r.pelvis].into_iter().chain(r.shoulder).chain(r.elbow).chain(r.hand).chain(r.hip).chain(r.knee).chain(r.foot) {
        out.guide(&t.id, curve::round_hull(&[solid::ball_at(ctx, p, 0.018 * r.h)]));
    }
    let ok = r.off < 0.02 * r.h;
    out.note(
        &t.id,
        "balance",
        ok,
        if ok {
            "its weight is over what carries it".to_string()
        } else {
            format!("its weight is {:.0} cm outside what carries it: it looks as if it is falling", r.off)
        },
    );
    if r.sits {
        let on = t.said("on").unwrap_or("its seat");
        out.note(
            &t.id,
            "contact",
            true,
            if r.hang > 0.5 {
                format!("it sits on {on}; its feet hang {:.0} cm above the ground", r.hang)
            } else {
                format!("it sits on {on} with its feet on the ground")
            },
        );
    } else {
        out.note(&t.id, "contact", true, "its feet are on the ground");
    }
}

fn smooth_line(p: &[Point]) -> Vec<Point> {
    // Catmull–Rom through the joints: the line of action, not the bones.
    let n = p.len();
    let at = |i: isize| p.get(i.clamp(0, n as isize - 1) as usize).copied().unwrap_or_default();
    let mut out = vec![];
    for i in 0..n.saturating_sub(1) as isize {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for t in steps(8).take(8) {
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
            };
            out.push(Point::new(f(a.x, b.x, c.x, d.x), f(a.y, b.y, c.y, d.y)));
        }
    }
    out.extend(p.last());
    out
}

// ---- the robot ------------------------------------------------------------------------------

fn joint(ctx: &Ctx, u: &mut Unit, key: &str, p: V3, r: f64, c: Color) {
    ctx.painter().form(u, &solid::ball(ctx, key, "Joint", p, r, c));
}

fn robot_leg(ctx: &Ctx, r: &Rig, i: usize, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let w = r.shape.limb * r.h;
    let (hip, knee, foot, toe) = (two(&r.hip, i), two(&r.knee, i), two(&r.foot, i), two(&r.toe, i));
    p.form(u, &solid::limb(ctx, "thigh", "Thigh", &[(hip, w * 1.05), (knee, w * 0.95)], c.second));
    p.form(u, &solid::limb(ctx, "shin", "Shin", &[(knee, w * 0.9), (foot, w * 0.85)], c.second));
    joint(ctx, u, "knee", knee, w * 1.35, c.main);
    // A heavy boot, flat-soled: too large for the leg, as on something built to stand steady.
    let up = (UP - toe * UP.dot(toe)).unit_or(UP);
    let side = up.cross(toe).unit_or(r.side);
    let b = Block {
        mid: foot + toe * (0.034 * r.h) - up * (0.010 * r.h),
        axes: [side, up, toe],
        half: v3(0.046, 0.034, 0.075) * r.h,
        round: 0.026 * r.h,
        taper: 0.86,
    };
    if ctx.shows(0.4) && ctx.look.family != Family::Minimal {
        let sole = Block { mid: b.mid - up * (0.027 * r.h), half: v3(0.047, 0.008, 0.077) * r.h, round: 0.006 * r.h, taper: 1.0, ..b };
        p.form(u, &solid::block(ctx, "sole", "Sole", &sole, c.second).role(Role::Detail));
    }
    p.form(u, &solid::block(ctx, "boot", "Boot", &b, c.main));
}

fn robot_arm(ctx: &Ctx, r: &Rig, i: usize, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let w = r.shape.limb * r.h;
    let (sh, elbow, hand) = (two(&r.shoulder, i), two(&r.elbow, i), two(&r.hand, i));
    p.form(u, &solid::limb(ctx, "upper", "Upper arm", &[(sh, w * 0.85), (elbow, w * 0.8)], c.second));
    p.form(u, &solid::limb(ctx, "fore", "Forearm", &[(elbow, w * 0.85), (elbow.lerp(hand, 0.45), w * 1.25), (hand, w * 1.12)], c.main));
    joint(ctx, u, "elbow", elbow, w * 1.12, c.second);
    joint(ctx, u, "shoulder", sh, w * 1.65, c.main);
    fingers(ctx, r, elbow, hand, w, c.second, u);
}

/// Three blunt fingers that lie flat on a surface, or cup upwards round what they hold.
fn fingers(ctx: &Ctx, r: &Rig, elbow: V3, hand: V3, w: f64, color: Color, u: &mut Unit) {
    let p = ctx.painter();
    let along = (hand - elbow).unit();
    let up_palm = hand.y > r.pelvis.y + 0.05 * r.h;
    let dir = if up_palm {
        (r.front * 0.9 + UP * 0.25 + along * 0.3).unit()
    } else {
        (along * 0.6 + r.front * 0.7 + (hand - r.pelvis).unit() * 0.4).unit()
    };
    let dir = if up_palm || along.y > -0.5 { dir } else { v3(dir.x, -0.25, dir.z).unit() };
    let span = dir.cross(UP).unit_or(r.side);
    let palm = hand + dir * (w * 0.9);
    p.form(u, &solid::limb(ctx, "palm", "Palm", &[(hand, w * 1.0), (palm, w * 1.15)], color));
    for (n, q) in [-1.0, 0.0, 1.0].into_iter().enumerate() {
        let root = palm + span * (q * w * 0.85);
        let tip = root + (dir + span * (q * 0.30)).unit() * (w * 1.9) + if up_palm { UP * (w * 0.75) } else { DOWN * (w * 0.25) };
        p.form(u, &solid::limb(ctx, &format!("finger{}", n + 1), "Finger", &[(root, w * 0.46), (tip, w * 0.42)], color));
    }
}

/// A shape on the front of a block, in the block's own −1..1 coordinates.
fn on_front(ctx: &Ctx, b: &Block, pts: &[(f64, f64)]) -> Vec<Point> {
    ctx.seen(&pts.iter().map(|(x, y)| b.at(*x, *y, 1.0)).collect::<Vec<_>>())
}

/// An ellipse on the front of a block; `lid` cuts off its top along a line that slopes by `slope`.
fn eye_shape(ctx: &Ctx, b: &Block, (x, y): (f64, f64), (rx, ry): (f64, f64), lid: f64, slope: f64) -> PathData {
    let cut = |px: f64| 1.0 - 2.0 * lid + slope * px;
    let pts: Vec<(f64, f64)> = (0..40)
        .map(|i| {
            let (s, c) = (std::f64::consts::TAU * f64::from(i) / 40.0).sin_cos();
            (x + rx * c, y + ry * s.min(cut(c)))
        })
        .collect();
    curve::ring(&on_front(ctx, b, &pts))
}

fn rounded_rect(ctx: &Ctx, b: &Block, (x0, y0, x1, y1): (f64, f64, f64, f64), r: f64) -> PathData {
    let k = b.half.x / b.half.y;
    let mut v = vec![];
    for (cx, cy, a0) in [(x1 - r, y1 - r * k, 0.0), (x0 + r, y1 - r * k, 90.0), (x0 + r, y0 + r * k, 180.0), (x1 - r, y0 + r * k, 270.0_f64)] {
        for s in steps(8) {
            let (sn, cs) = (a0 + 90.0 * s).to_radians().sin_cos();
            v.push((cx + r * cs, cy + r * k * sn));
        }
    }
    curve::ring(&on_front(ctx, b, &v))
}

fn robot_trunk(ctx: &Ctx, t: &Thing, r: &Rig, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let h = r.h;
    let up = r.trunk_axes[1];
    // Hips under, neck over.
    p.form(u, &solid::limb(ctx, "hips", "Hips", &[(r.hip[0], 0.052 * h), (r.hip[1], 0.052 * h)], c.second));
    p.form(u, &solid::limb(ctx, "neck", "Neck", &[(r.neck - up * (0.04 * h), 0.036 * h), (r.head, 0.032 * h)], c.second));
    let b = Block {
        mid: r.pelvis.lerp(r.neck, 0.52),
        axes: r.trunk_axes,
        half: v3(0.142, r.shape.trunk * 0.47, 0.105) * h,
        round: 0.045 * h,
        taper: 0.90,
    };
    p.form(u, &solid::block(ctx, "shell", "Shell", &b, c.main));
    let outline = b.outline(ctx);
    if !b.sees(ctx, 2, 1.0) {
        // Seen from behind: the lid of its pack.
        if ctx.shows(0.4) {
            u.add(
                "hatchLid",
                "Back panel",
                Role::Detail,
                within(&solid::circle(ctx, b.at(0.0, 0.2, -1.0), -b.axes[2], 0.06 * h), &outline),
                Fill::Flat(p.tone(c.second, 0.25, 0.9, 0.0)),
            );
        }
        return;
    }
    let lit = 0.10 + ctx.lit(b.mid, b.axes[2], 0.0);
    let seam = tone::shift(p.tone(c.main, lit * 0.6, 0.9, 0.0), -0.05, 1.0, 0.0);
    let pen = ctx.look.pen;
    let line = |u: &mut Unit, key: &str, name: &str, pts: &[(f64, f64)], w: f64| {
        u.line(key, name, Role::Detail, &on_front(ctx, &b, pts), seam, pen * w, &[(0.0, 0.7), (0.5, 1.0), (1.0, 0.7)])
    };
    if ctx.shows(0.35) {
        line(u, "seam", "Seam", &[(-0.86, -0.34), (0.0, -0.36), (0.86, -0.34)], 1.0);
    }
    if ctx.shows(0.6) {
        for (n, y) in [-0.52, -0.62, -0.72].into_iter().enumerate() {
            line(u, &format!("vent{}", n + 1), "Vent", &[(0.22, y), (0.40, y - 0.005), (0.60, y)], 0.9);
        }
        for (n, (x, y)) in [(-0.80, 0.80), (0.80, 0.80), (-0.80, -0.20), (0.80, -0.20)].into_iter().enumerate() {
            u.add(
                format!("screw{}", n + 1),
                "Screw",
                Role::Detail,
                eye_shape(ctx, &b, (x, y), (0.035, 0.035 * b.half.x / b.half.y), 0.0, 0.0),
                Fill::Flat(seam),
            );
        }
    }
    if ctx.shows(0.5) {
        // Someone once took the trouble to mend it.
        let patch = rounded_rect(ctx, &b, (-0.66, -0.80, -0.16, -0.48), 0.05);
        u.add(
            "patch",
            "Mended patch",
            Role::Detail,
            within(&patch, &outline),
            Fill::Flat(p.tone(ctx.palette.role("cloth"), lit * 0.9 + 0.05, 0.95, 0.0)),
        );
    }
    if t.flag("glow") {
        chest_light(ctx, &b, h, u);
    }
}

/// The small warm light: a lamp behind glass, and the glow it leaves on the shell round it.
fn chest_light(ctx: &Ctx, b: &Block, h: f64, u: &mut Unit) {
    let glow = ctx.palette.role("glow");
    let at = (0.0, 0.28);
    let k = b.half.x / b.half.y;
    let Some(s) = ctx.cam.see(b.at(at.0, at.1, 1.0)) else { return };
    if ctx.narrative() {
        let halo = within(&eye_shape(ctx, b, at, (0.95, 0.95 * k), 0.0, 0.0), &b.outline(ctx));
        let r = 0.14 * h * s.scale;
        u.add(
            "halo",
            "Glow on the shell",
            Role::Tone,
            halo,
            Fill::Radial { center: s.at, radius: r, flat: 1.0, stops: vec![(0.0, glow, 0.85), (0.35, glow, 0.42), (1.0, glow, 0.0)] },
        );
    }
    let rim = ctx.painter().tone(ctx.palette.role("body2"), 0.3, 0.9, 0.0);
    u.add(
        "lampRim",
        "Lamp rim",
        Role::Detail,
        eye_shape(ctx, b, at, (0.265, 0.265 * k), 0.0, 0.0),
        Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.ink } else { rim }),
    );
    u.add("lamp", "Chest light", Role::Tone, eye_shape(ctx, b, at, (0.20, 0.20 * k), 0.0, 0.0), Fill::Flat(glow));
    if ctx.shows(0.2) {
        u.add(
            "lampCore",
            "Heart of the light",
            Role::Tone,
            eye_shape(ctx, b, (at.0 - 0.02, at.1 + 0.02), (0.11, 0.11 * k), 0.0, 0.0),
            Fill::Flat(tone::mix(glow, Color::WHITE, 0.72)),
        );
    }
}

fn robot_head(ctx: &Ctx, t: &Thing, r: &Rig, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let k = r.shape.head * r.h;
    let b = Block { mid: r.head, axes: r.head_axes, half: v3(0.60, 0.44, 0.46) * k, round: 0.20 * k, taper: 0.94 };
    let [side, up, front] = b.axes;
    // The aerial, bent: it was longer once.
    if t.flag("antenna") {
        let foot = b.at(-0.35, 0.98, -0.1);
        let (knee, tip) = (foot + up * (0.24 * k) - side * (0.03 * k), foot + up * (0.34 * k) - side * (0.17 * k));
        let ink = if ctx.look.family == Family::Ink { ctx.look.ink } else { p.tone(c.second, 0.45, 1.0, 0.0) };
        u.line(
            "aerial",
            "Aerial",
            Role::Mass,
            &ctx.seen(&[foot, foot.lerp(knee, 0.6), knee, knee.lerp(tip, 0.5) + up * (0.015 * k), tip]),
            ink,
            ctx.look.pen * 1.9,
            &[],
        );
        p.form(u, &solid::ball(ctx, "aerialTip", "Aerial tip", tip, 0.055 * k, ctx.palette.role("accent")));
    }
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        if side.dot(ctx.cam.view_dir(r.head)) * q > -0.55 {
            let at = b.at(q * 1.0, 0.0, 0.0);
            p.form(
                u,
                &solid::limb(
                    ctx,
                    &format!("ear{}", n + 1),
                    "Ear cap",
                    &[(at - side * (q * 0.02 * k), 0.13 * k), (at + side * (q * 0.05 * k), 0.12 * k)],
                    c.second,
                ),
            );
        }
    }
    p.form(u, &solid::block(ctx, "skull", "Head", &b, c.main));
    if front.dot(ctx.cam.view_dir(r.head)) < 0.05 {
        return;
    }
    let outline = b.outline(ctx);
    let face = within(&rounded_rect(ctx, &b, (-0.80, -0.58, 0.80, 0.52), 0.26), &outline);
    let glass = tone::mix(ctx.palette.role("ink"), ctx.palette.role("metal"), 0.16);
    let lit = 0.12 + ctx.lit(r.head, front, 0.0) * 0.6;
    u.add(
        "face",
        "Face glass",
        Role::Mass,
        face.clone(),
        Fill::Flat(if ctx.look.family == Family::Ink { ctx.look.ink } else { p.tone(glass, lit.max(0.3), 1.0, 0.0) }),
    );
    if ctx.narrative() && ctx.shows(0.4) {
        // A slant of sky in the glass.
        let slant = curve::polygon(&on_front(ctx, &b, &[(-0.62, 0.62), (-0.26, 0.62), (-0.62, -0.10), (-0.98, -0.10)]));
        if let Some(q) =
            u.add("faceShine", "Sky in the glass", Role::Detail, within(&slant, &face), Fill::Flat(ctx.light.on(ctx.palette.role("sky"), 0.6, 1.1)))
        {
            q.opacity = 0.16;
        }
    }
    // Two round lights for eyes. The lids do the acting; there is no mouth.
    let glow = tone::mix(ctx.palette.role("glow"), ctx.palette.role("paper"), 0.42);
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        let slope = -q * r.brow * 0.34;
        u.add(
            format!("eye{}", n + 1),
            "Eye",
            Role::Mass,
            eye_shape(ctx, &b, (q * 0.36, -0.05), (0.165, 0.165 * b.half.x / b.half.y), r.lids, slope),
            Fill::Flat(glow),
        );
    }
    if ctx.shows(0.55) {
        let seam = p.tone(c.main, lit * 0.55, 0.85, 0.0);
        u.line(
            "brow",
            "Brow seam",
            Role::Detail,
            &on_front(ctx, &b, &[(-0.70, 0.72), (0.0, 0.745), (0.70, 0.72)]),
            seam,
            ctx.look.pen * 0.9,
            &[(0.0, 0.3), (0.5, 1.0), (1.0, 0.3)],
        );
    }
}

// ---- people ---------------------------------------------------------------------------------

fn leg(ctx: &Ctx, t: &Thing, r: &Rig, i: usize, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let w = r.shape.limb * r.h;
    let (hip, knee, foot, toe) = (two(&r.hip, i), two(&r.knee, i), two(&r.foot, i), two(&r.toe, i));
    let bare = t.word("wears") == "dress";
    let cloth = if bare { c.skin } else { c.second };
    // Standing, the top of the leg is inside the coat, not beside it.
    let top = if r.sits { hip } else { hip.lerp(r.pelvis, 0.22) + DOWN * (w * 0.7) };
    p.form(
        u,
        &solid::limb(
            ctx,
            "leg",
            "Leg",
            &[(top, w * if r.sits { 1.45 } else { 1.22 }), (knee, w * if bare { 0.95 } else { 1.12 }), (foot, w * if bare { 0.62 } else { 0.95 })],
            cloth,
        ),
    );
    let up = (UP - toe * UP.dot(toe)).unit_or(UP);
    let shoe = tone::shift(c.second, -0.14, 0.9, 0.0);
    // A child's shoes are large for it.
    let big = if child(t) { 1.22 } else { 1.0 } * r.h;
    let heel = foot - up * (0.018 * r.h) - toe * (0.012 * big);
    let toes = heel + toe * (0.078 * big);
    p.form(
        u,
        &solid::limb(
            ctx,
            "shoe",
            "Shoe",
            &[(heel, 0.026 * big), (heel + toe * (0.040 * big), 0.026 * big), (toes - up * (0.002 * r.h), 0.024 * big)],
            shoe,
        ),
    );
}

fn arm(ctx: &Ctx, t: &Thing, r: &Rig, i: usize, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let w = r.shape.limb * r.h;
    let (sh, elbow, hand) = (two(&r.shoulder, i), two(&r.elbow, i), two(&r.hand, i));
    let sleeve = if t.word("wears") == "coat" { 1.12 } else { 0.98 };
    let along = (hand - elbow).unit();
    if grips(ctx, t, i) || does(t, i) == Some("knock") {
        // A closed hand: the knuckles lead, and the thumb lies across them.
        p.form(u, &solid::limb(ctx, "hand", "Fist", &[(hand - along * (w * 0.1), w * 0.72), (hand + along * (w * 0.40), w * 1.0)], c.skin));
    } else {
        let palm = hand + along * (w * 0.55);
        // The thumb is on the body's side of the hand.
        let inward = (r.chest - hand).unit();
        let thumb = palm + (inward - along * inward.dot(along)).unit_or(r.front) * (w * 0.70) + along * (w * 0.2);
        p.form(u, &solid::limb(ctx, "thumb", "Thumb", &[(hand, w * 0.42), (thumb, w * 0.32)], c.skin));
        p.form(
            u,
            &solid::limb(
                ctx,
                "hand",
                "Hand",
                &[(hand - along * (w * 0.2), w * 0.66), (palm, w * 0.80), (palm + along * (w * 0.80), w * 0.52)],
                c.skin,
            ),
        );
    }
    // The sleeve widens to its cuff, as cloth does that hangs from the elbow.
    let cuff = elbow.lerp(hand, 0.85);
    let wide = w * sleeve;
    p.form(u, &solid::limb(ctx, "sleeve", "Sleeve", &[(sh, wide * 1.06), (elbow, wide * 0.96), (cuff, wide * 1.04)], c.main));
    if t.word("wears") == "coat" && ctx.shows(0.45) && !ctx.minimal() {
        let across = along.cross(ctx.cam.view_dir(cuff)).unit_or(r.side);
        let band = cuff - along * (wide * 0.30);
        let line: Vec<V3> =
            steps(6).map(|q| band + across * (wide * (2.0 * q - 1.0) * 0.93) + along * (wide * 0.32 * (q * (1.0 - q) * 4.0))).collect();
        u.line(
            "cuff",
            "Cuff",
            Role::Detail,
            &ctx.seen(&line),
            p.pen_color(c.main, 0.9, 0.0),
            ctx.look.pen * 0.8,
            &[(0.0, 0.5), (0.5, 1.0), (1.0, 0.5)],
        );
    }
}

fn child(t: &Thing) -> bool {
    t.word("build") == "child"
}

fn does(t: &Thing, i: usize) -> Option<&str> {
    t.said(if i == 0 { "leftHand" } else { "rightHand" })
}

/// Whether a hand is closed round a handle.
fn grips(ctx: &Ctx, t: &Thing, i: usize) -> bool {
    let l = load(ctx.scene, t);
    does(t, i).is_none() && l.1.has(i) && t.said("holds").and_then(|h| ctx.scene.thing(h)).is_some_and(|h| matches!(h.kind.id, "umbrella" | "bag"))
}

/// The fingers that close round a handle, in front of it.
fn grip(ctx: &Ctx, t: &Thing, r: &Rig, i: usize, c: &Colors, out: &mut Out) {
    let w = r.shape.limb * r.h;
    let (elbow, hand) = (two(&r.elbow, i), two(&r.hand, i));
    let along = (hand - elbow).unit();
    let at = hand + along * (w * 0.28);
    let near = ctx.cam.view_dir(at);
    let name = if i == 0 { "leftHand" } else { "rightHand" };
    let mut u = Unit::new(format!("{}.{name}", t.id), "Fingers", Plane::Subject, ctx.depth(at) - 0.12 * r.h);
    let across = ctx.cam.right();
    for n in 0..3 {
        let y = (1.0 - f64::from(n)) * w * 0.52;
        let mid = at + UP * y + near * (w * 0.6);
        let f = solid::limb(
            ctx,
            &format!("finger{}", n + 1),
            "Finger",
            &[(mid - across * (w * 0.52), w * 0.32), (mid + across * (w * 0.50), w * 0.33)],
            c.skin,
        );
        ctx.painter().form(&mut u, &f);
    }
    out.units.push(u);
}

fn trunk(ctx: &Ctx, t: &Thing, r: &Rig, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let h = r.h;
    p.form(u, &solid::limb(ctx, "neck", "Neck", &[(r.neck - r.trunk_axes[1] * (0.03 * h), 0.032 * h), (r.head, 0.030 * h)], c.skin));
    let s = r.shape.shoulder * h;
    let wears = t.word("wears");
    let (hem, flare) = match (wears, r.sits) {
        ("dress", false) => (if child(t) { 0.17 } else { 0.22 }, 0.135),
        ("coat", false) => (if child(t) { 0.085 } else { 0.13 }, 0.118),
        _ => (0.02, 0.098),
    };
    let hang = if r.sits { r.trunk_axes[1] * -1.0 } else { (r.trunk_axes[1] * -0.6 + DOWN).unit() };
    let side = r.trunk_axes[0];
    let front = r.trunk_axes[2];
    let foot = r.pelvis + hang * (hem * h);
    // Half widths and depths from the collar to the hem; the outline is the widest of each ring
    // as the picture sees it, so the body turns with the figure and never thins to a board.
    let rows = [
        (r.neck - r.trunk_axes[1] * (0.020 * h), 0.034 * h, 0.034 * h),
        (r.neck - r.trunk_axes[1] * (0.036 * h), s * 0.74, 0.050 * h),
        (r.neck - r.trunk_axes[1] * (0.060 * h), s * 1.12, 0.062 * h),
        (r.neck - r.trunk_axes[1] * (0.100 * h), s * 1.14, 0.068 * h),
        (r.chest, s * 0.96, 0.076 * h),
        (r.pelvis.lerp(r.chest, 0.25), s * 0.86, 0.076 * h),
        (foot, flare * h, 0.090 * h),
    ];
    let see = ctx.cam.view_dir(r.chest);
    let edge = |(m, w, d): (V3, f64, f64), q: f64| {
        // The ring's silhouette point: where its surface turns away from the eye.
        let across = ctx.cam.right();
        let (a, b) = (side.dot(across) * w, front.dot(across) * d);
        let l = a.hypot(b).max(1e-9);
        m + (side * (w * a / l) + front * (d * b / l)) * q
    };
    let left: Vec<V3> = rows.iter().map(|x| edge(*x, -1.0)).collect();
    let right: Vec<V3> = rows.iter().rev().map(|x| edge(*x, 1.0)).collect();
    let (wide, deep) = (flare * h, 0.090 * h);
    // The hem goes round the body: its near half shows.
    let brim: Vec<V3> = steps(10)
        .map(|q| {
            let (sn, cs) = (std::f64::consts::PI * q).sin_cos();
            let (a, b) = (edge((foot, wide, deep), -1.0), edge((foot, wide, deep), 1.0));
            a.lerp(b, (1.0 - cs) * 0.5) + see * (deep * 0.8 * sn) - UP * (0.010 * h * sn)
        })
        .collect();
    let shape = curve::outline(&[ctx.seen(&left), ctx.seen(&brim), ctx.seen(&right)]);
    let name = match wears {
        "dress" => "Dress",
        "shirt" => "Shirt",
        _ => "Coat",
    };
    let form = Form::new("coat", name, shape.clone(), c.main, 0.8).far(ctx.far(r.chest));
    let mut f = solid::rounded(ctx, form, r.chest, 0.085 * h * ctx.cam.scale_at(r.chest)).edged(solid::away(ctx), 1.0);
    let n = 16;
    for q in steps(n).skip(1).take(n - 1) {
        let c = r.neck.lerp(foot, q);
        let w = 0.085 * h;
        f.flow.push(
            steps(12)
                .filter_map(|k| {
                    let a = (k - 0.5) * 2.6;
                    let nn = (r.front * a.cos() + side * a.sin()).unit();
                    let pt = c + nn * w;
                    Some((ctx.cam.see(pt)?.at, 0.1 + ctx.lit(pt, nn, 0.0)))
                })
                .collect(),
        );
    }
    p.form(u, &f);
    if ctx.minimal() {
        return;
    }
    let seen = front.dot(see) > 0.15;
    let ink = p.pen_color(c.main, 0.9, 0.0);
    let on = |k: f64, x: f64| r.neck.lerp(foot, k) + front * (0.082 * h) + side * (x * h);
    if wears == "coat" && seen && ctx.shows(0.45) {
        u.line(
            "opening",
            "Coat front",
            Role::Detail,
            &ctx.seen(&[on(0.14, 0.004), on(0.5, 0.008), on(0.985, 0.004)]),
            ink,
            ctx.look.pen * 0.8,
            &[(0.0, 0.4), (0.5, 1.0), (1.0, 0.6)],
        );
        for n in 0..3 {
            let at = on(0.30 + 0.20 * f64::from(n), 0.024);
            u.add(format!("button{}", n + 1), "Button", Role::Detail, curve::round_hull(&[solid::ball_at(ctx, at, 0.0085 * h)]), Fill::Flat(ink));
        }
    }
    if wears != "shirt" || ctx.shows(0.4) {
        // The collar closes the coat round the neck, so the head grows out of the clothes.
        let (m, w) = (r.neck - r.trunk_axes[1] * (0.022 * h), if wears == "coat" { 0.050 } else { 0.036 } * h);
        let color = tone::shift(c.main, -0.05, 1.0, 0.0);
        p.form(
            u,
            &solid::limb(
                ctx,
                "collar",
                "Collar",
                &[(m - side * w * 0.72 + front * (0.012 * h), 0.026 * h), (m + side * w * 0.72 + front * (0.012 * h), 0.026 * h)],
                color,
            ),
        );
    }
}

fn head(ctx: &Ctx, t: &Thing, r: &Rig, c: &Colors, u: &mut Unit) {
    let p = ctx.painter();
    let k = r.shape.head * r.h;
    let [side, up, front] = r.head_axes;
    let skull = r.head + up * (0.06 * k);
    let chin = r.head - up * (0.24 * k) + front * (0.07 * k);
    let (rs, rc) = (0.43 * k, 0.27 * k);
    let facing = front.dot(ctx.cam.view_dir(r.head));
    let hair = if ctx.scene.style.is_empty() && t.word("hair") == "none" { "none" } else { t.word("hair") };
    let hair = if hair == "auto" {
        match t.word("build") {
            "elder" => "bun",
            "adult" => "short",
            _ => "bob",
        }
    } else {
        hair
    };
    let hair_color = match t.word("build") {
        "elder" if t.said("hairColor").is_none() => tone::mix(ctx.palette.role("hair"), ctx.palette.role("paper"), 0.72),
        _ => ctx.role(t, "hairColor", "hair"),
    };
    // The mass behind the face; from behind, it is what there is to see.
    let mass = |u: &mut Unit| {
        let low = if hair == "bob" { 0.16 } else { -0.02 };
        let back = [
            (skull - front * (0.08 * k) + up * (0.03 * k), rs * 1.06),
            (r.head - front * (0.12 * k) - up * (low * k) + side * (0.10 * k), rs * 0.86),
            (r.head - front * (0.12 * k) - up * (low * k) - side * (0.10 * k), rs * 0.86),
        ];
        p.form(u, &solid::limb(ctx, "hairBack", "Hair", &back, hair_color));
        if hair == "bun" {
            p.form(u, &solid::ball(ctx, "bun", "Bun", skull - front * (0.30 * k) + up * (0.34 * k), 0.19 * k, hair_color));
        }
    };
    let full = hair == "bob" || hair == "bun";
    if full && facing > -0.15 {
        mass(u);
    }
    // A point on the head, by degrees round and up from straight ahead.
    let at = |yaw: f64, pitch: f64| {
        let d = (front * (yaw.to_radians().cos() * pitch.to_radians().cos())
            + side * (yaw.to_radians().sin() * pitch.to_radians().cos())
            + up * pitch.to_radians().sin())
        .unit();
        (skull + d * rs, d)
    };
    let towards = |yaw: f64, pitch: f64| {
        let (q, d) = at(yaw, pitch);
        d.dot(ctx.cam.view_dir(q))
    };
    let shown = |yaw: f64, pitch: f64| towards(yaw, pitch) > 0.30;
    let mut skin = vec![curve::round_hull(&[solid::ball_at(ctx, skull, rs), solid::ball_at(ctx, chin, rc)])];
    if (-0.40..=0.30).contains(&towards(0.0, -20.0)) {
        // Seen from the side the nose is part of the outline, and the face has a front.
        let (bridge, tip) = (at(0.0, 2.0), at(0.0, -19.0));
        let small = r.shape.head > 0.2;
        skin.push(curve::round_hull(&[
            solid::ball_at(ctx, bridge.0 - bridge.1 * (0.055 * k), 0.05 * k),
            solid::ball_at(ctx, tip.0 + front * (if small { 0.030 } else { 0.055 } * k), 0.040 * k),
            solid::ball_at(ctx, at(0.0, -32.0).0 - front * (0.05 * k), 0.05 * k),
        ]));
    }
    let face = crate::paint::union(&skin);
    let f = solid::rounded(ctx, Form::new("face", "Head", face.clone(), c.skin, 0.8).far(ctx.far(r.head)), r.head, rs * ctx.cam.scale_at(r.head))
        .edged(solid::away(ctx), 1.0);
    p.form(u, &f);
    if full && facing <= -0.15 {
        mass(u);
    }
    if hair != "none" {
        let (top, big) = solid::ball_at(ctx, skull + up * (0.02 * k), rs * 1.07);
        let cap = curve::round_hull(&[(top, big)]);
        // What hair covers beyond a plane through the skull, as it is seen.
        let beyond = |n: V3, drop: f64, wave: f64| {
            let (a, b) = n.basis();
            let ring: Vec<Point> = (0..48)
                .filter_map(|i| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(i) / 48.0).sin_cos();
                    // The hairline is a line someone combed, not a cut.
                    let q = skull
                        + n * (drop + rs * wave * (f64::from(i) * 0.9).sin())
                        + (a * c + b * s) * ((1.07 * rs).powi(2) - drop * drop).max(0.0).sqrt();
                    ctx.cam.see(q).map(|s| s.at)
                })
                .collect();
            let page_n = ctx.cam.see(skull + n * rs).map_or(Point::ZERO, |s| s.at) - ctx.cam.see(skull).map_or(Point::ZERO, |s| s.at);
            if page_n.hypot() < 0.05 * big {
                return if n.dot(ctx.cam.view_dir(skull)) > 0.0 { curve::ring(&ring) } else { PathData::default() };
            }
            // The far side of that ring and the skull over it: the cap less what lies in front of the plane.
            let d = page_n / page_n.hypot();
            let t = vansoncraft_geom::Vec2::new(-d.y, d.x);
            let mid = ctx.cam.see(skull + n * drop).map_or(top, |s| s.at);
            let far = curve::polygon(&[
                mid + t * (big * 3.0),
                mid + t * (big * 3.0) + d * (big * 3.0),
                mid - t * (big * 3.0) + d * (big * 3.0),
                mid - t * (big * 3.0),
            ]);
            let cap = within(&far, &cap);
            let disc = curve::ring(&ring);
            if n.dot(ctx.cam.view_dir(skull)) > 0.0 { crate::paint::union(&[cap, disc]) } else { crate::paint::minus(&cap, &disc) }
        };
        // Over the crown, above a plane that tips back from the brow to the nape; and all behind the ears.
        let n = (up * 0.92 - front * 0.55).unit();
        let crown = beyond(n, (up * (rs * 0.30) + front * (rs * 0.22)).dot(n), 0.03);
        let back = (up * 0.22 - front * 0.97).unit();
        let over = if facing < 0.75 { crate::paint::union(&[crown, beyond(back, rs * 0.12, 0.0)]) } else { crown };
        let f = solid::rounded(ctx, Form::new("hair", "Hair", over, hair_color, 0.8), skull, rs * 0.8 * ctx.cam.scale_at(skull))
            .edged(solid::away(ctx), 0.9);
        p.form(u, &f);
    }
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        if towards(q * 92.0, -12.0) > 0.12 && hair != "bob" {
            let (e, _) = at(q * 92.0, -14.0);
            let ear = [(e + up * (0.030 * k), 0.066 * k), (e - up * (0.045 * k) + front * (0.012 * k), 0.046 * k)];
            p.form(u, &solid::limb(ctx, &format!("ear{}", n + 1), "Ear", &ear, c.skin));
        }
    }
    if facing > -0.2 {
        features(ctx, r, k, c, &at, &shown, u);
    }
}

/// The few marks a face needs: eyes set wide and low, brows, a nose, a small mouth.
fn features(ctx: &Ctx, r: &Rig, k: f64, c: &Colors, at: &dyn Fn(f64, f64) -> (V3, V3), shown: &dyn Fn(f64, f64) -> bool, u: &mut Unit) {
    let p = ctx.painter();
    let ink = tone::mix(ctx.palette.role("ink"), ctx.palette.role("hair"), 0.4);
    let pen = (0.022 * k * ctx.cam.scale_at(r.head)).max(ctx.look.pen * 0.8);
    let small = r.shape.head < 0.2;
    for (n, q) in [-1.0, 1.0].into_iter().enumerate() {
        let yaw = q * 25.0;
        if !shown(yaw, -12.0) {
            continue;
        }
        let (e, _) = at(yaw, -12.0);
        let (c0, rad) = solid::ball_at(ctx, e, if small { 0.046 } else { 0.056 } * k);
        // An eye turned away narrows with the head.
        let narrow = at(yaw, -12.0).1.dot(ctx.cam.view_dir(e)).clamp(0.45, 1.0);
        let lid = |y: f64| -> Vec<Point> {
            steps(6)
                .map(|s| {
                    let x = 2.0 * s - 1.0;
                    Point::new(c0.x + rad * 1.25 * narrow * x, c0.y - rad * (y - 0.35 * x * x))
                })
                .collect()
        };
        if r.lids < 0.5 {
            let ring: Vec<Point> = (0..24)
                .map(|i| {
                    let (s, k) = (std::f64::consts::TAU * f64::from(i) / 24.0).sin_cos();
                    Point::new(c0.x + rad * 0.80 * narrow * k, c0.y - rad * 1.22 * s.min(1.0 - 1.5 * r.lids))
                })
                .collect();
            u.add(format!("eye{}", n + 1), "Eye", Role::Detail, curve::ring(&ring), Fill::Flat(ink));
            if ctx.shows(0.3) && ctx.narrative() && r.lids < 0.35 {
                let spark = Point::new(c0.x + rad * 0.26 * narrow, c0.y - rad * (0.50 - 0.6 * r.lids));
                u.add(
                    format!("spark{}", n + 1),
                    "Light in the eye",
                    Role::Detail,
                    curve::round_hull(&[(spark, rad * 0.24)]),
                    Fill::Flat(ctx.light.haze_color()),
                );
            }
            if r.lids > 0.2 {
                u.line(format!("lid{}", n + 1), "Eyelid", Role::Detail, &lid(1.32 - 1.5 * r.lids), ink, pen, &[(0.0, 0.4), (0.5, 1.0), (1.0, 0.5)]);
            }
        } else {
            u.line(format!("eye{}", n + 1), "Lowered eye", Role::Detail, &lid(-0.35), ink, pen * 1.35, &[(0.0, 0.4), (0.5, 1.0), (1.0, 0.4)]);
        }
        if ctx.shows(0.45) {
            let brow: Vec<V3> =
                [0.0, 0.5, 1.0].iter().map(|s| at(q * (15.0 + 19.0 * s), 8.0 + r.brow * 8.0 * (1.0 - s) - 2.0 * (s - 0.5_f64).powi(2)).0).collect();
            u.line(format!("brow{}", n + 1), "Brow", Role::Detail, &ctx.seen(&brow), ink, pen * 0.9, &[(0.0, 0.9), (1.0, 0.3)]);
        }
        if ctx.shows(0.6) && ctx.narrative() && shown(q * 40.0, -31.0) {
            let (e, _) = at(q * 40.0, -31.0);
            let warm = p.tone(tone::mix(c.skin, Color::rgb(0.86, 0.33, 0.27), 0.45), 0.75, 1.0, 0.0);
            if let Some(s) =
                u.add(format!("cheek{}", n + 1), "Cheek", Role::Detail, curve::round_hull(&[solid::ball_at(ctx, e, 0.070 * k)]), Fill::Flat(warm))
            {
                s.opacity = 0.45;
            }
        }
    }
    if shown(0.0, -20.0) {
        let (tip, d) = at(0.0, -22.0);
        let nose = solid::ball_at(ctx, tip + d * (0.012 * k), if small { 0.050 } else { 0.036 } * k);
        u.add("nose", "Nose", Role::Detail, curve::round_hull(&[nose]), Fill::Flat(p.tone(tone::shift(c.skin, -0.05, 1.25, -6.0), 0.55, 0.9, 0.0)));
    }
    if shown(0.0, -42.0) && ctx.shows(0.3) {
        let wide = 7.0 + 4.0 * r.mouth.max(0.0);
        let line: Vec<V3> = steps(6)
            .map(|s| {
                let x = 2.0 * s - 1.0;
                at(x * wide, -43.0 + 5.0 * r.mouth * (x * x - 0.4)).0
            })
            .collect();
        u.line("mouth", "Mouth", Role::Detail, &ctx.seen(&line), tone::mix(ink, c.skin, 0.25), pen * 0.9, &[(0.0, 0.5), (0.5, 1.0), (1.0, 0.5)]);
    }
}
