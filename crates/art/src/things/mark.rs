//! A geometric mark. Everything here is exact: true circles and straight lines on one grid, a few
//! flat shapes, the same on every run and at every size. No light, no texture, no hand.

use vansoncraft_geom::{PathData, Point, Rect, shapes};

use crate::compile::{Ctx, Out};
use crate::curve;
use crate::paint::{Fill, Plane, Role, Unit, minus, union, within};
use crate::scene::Thing;

fn disc(c: Point, r: f64) -> PathData {
    shapes::ellipse(Rect::new(c.x - r, c.y - r, c.x + r, c.y + r))
}

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    let place = ctx.at(&t.id);
    // The mark stands square to the page: only its middle and its scale come from the scene.
    let Some(s) = ctx.cam.see(place.at + crate::space::UP * (t.num("size") * 0.5)) else { return };
    let r = t.num("size") * 0.5 * s.scale;
    let c = s.at;
    let w = t.num("weight") * 2.0;
    let n = t.num("parts").round().clamp(2.0, 12.0) as usize;
    let at = |x: f64, y: f64| Point::new(c.x + x * r, c.y - y * r);
    let circle = |x: f64, y: f64, k: f64| disc(at(x, y), k * r);
    let ring = |x: f64, y: f64, k: f64| minus(&circle(x, y, k), &circle(x, y, k - w));
    let poly = |v: &[(f64, f64)]| curve::polygon(&v.iter().map(|(x, y)| at(*x, *y)).collect::<Vec<_>>());
    let mut main: Vec<(&str, PathData)> = vec![];
    let mut second: Vec<(&str, PathData)> = vec![];
    match t.word("idea") {
        "leaf" => {
            // Two equal circles cross; the lens is the leaf, one straight cut is its vein.
            let k = 1.0 / 2.0_f64.sqrt();
            let lens = |f: f64| within(&circle(-k * 0.5 * f, k * 0.5 * f, 1.0), &circle(k * 0.5 * f, -k * 0.5 * f, 1.0));
            let cut = poly(&[(-1.2, -1.2 - w * 0.35), (-1.2 - w * 0.35, -1.2), (0.30 - w * 0.35, 0.30), (0.30, 0.30 - w * 0.35)]);
            main.push(("Leaf", minus(&lens(1.0), &cut)));
            second.push(("Seed", circle(0.62, -0.62, w * 0.9)));
        }
        "peak" => {
            let h = 3.0_f64.sqrt() * 0.5;
            let big = poly(&[(-1.0, -0.7), (1.0, -0.7), (0.0, 2.0 * h - 0.7)]);
            let small = poly(&[(0.0 + w * 0.6, -0.7), (1.0 + w * 0.6, -0.7), (0.5 + w * 0.6, h - 0.7)]);
            let gap = poly(&[(w * 0.6 - w, -0.75), (0.5 + w * 0.6, h - 0.7 + w * 1.9), (1.0 + w * 1.6 + 0.2, -0.75)]);
            main.push(("Peak", minus(&big, &gap)));
            main.push(("Foothill", small));
            second.push(("Sun", circle(-0.70, 0.62, w * 0.95)));
        }
        "link" => {
            let w = w * 0.62;
            let ring = |x: f64, y: f64, k: f64| minus(&circle(x, y, k), &circle(x, y, k - w));
            let (a, b) = (ring(-0.37, 0.0, 0.63), ring(0.37, 0.0, 0.63));
            // The rings pass over and under: one crossing is opened on each side.
            let gap = w * 0.30;
            let over = |x: f64, y0: f64, y1: f64| poly(&[(x - 0.5, y0), (x + 0.5, y0), (x + 0.5, y1), (x - 0.5, y1)]);
            let wide = |x: f64| minus(&circle(x, 0.0, 0.63 + gap), &circle(x, 0.0, 0.63 - w - gap));
            main.push(("Left ring", minus(&a, &within(&wide(0.37), &over(0.0, 0.0, 1.0)))));
            second.push(("Right ring", minus(&b, &within(&wide(-0.37), &over(0.0, -1.0, 0.0)))));
        }
        "wave" => {
            for i in 0..n {
                let y = 0.62 - 1.24 * i as f64 / (n - 1).max(1) as f64;
                // Arcs of 120 degrees, cut along the radius they share: they meet at one slope, end to end.
                let k = 1.0 / 3.0;
                let (r, down) = (k / 0.75_f64.sqrt(), k / 3.0_f64.sqrt());
                let bow = |x: f64, up: bool| {
                    let s = if up { 1.0 } else { -1.0 };
                    let c = y - s * down;
                    let half = poly(&[(x, c), (x + 4.0 * k, c + 4.0 * s * down), (x - 4.0 * k, c + 4.0 * s * down)]);
                    within(&minus(&circle(x, c, r + w * 0.35), &circle(x, c, r - w * 0.35)), &half)
                };
                let line = union(&[bow(-2.0 * k, true), bow(0.0, false), bow(2.0 * k, true)]);
                if i == 0 { second.push(("Wave", line)) } else { main.push(("Wave", line)) }
            }
        }
        "sunrise" => {
            let top = poly(&[(-2.0, 0.0), (2.0, 0.0), (2.0, 2.0), (-2.0, 2.0)]);
            second.push(("Sun", within(&circle(0.0, 0.0, 0.46), &top)));
            for i in 0..n.min(4) {
                let k = 0.46 + (w * 1.0 + 0.02) * (i as f64 + 1.0) * 1.35;
                if k <= 1.02 {
                    main.push(("Ray ring", within(&minus(&circle(0.0, 0.0, k), &circle(0.0, 0.0, k - w * 0.8)), &top)));
                }
            }
            main.push(("Horizon", poly(&[(-1.0, -0.10), (1.0, -0.10), (1.0, -0.10 - w * 0.8), (-1.0, -0.10 - w * 0.8)])));
        }
        _ => {
            // Orbit: a ring opened where a disc of its own weight class sits on it.
            let (sn, cs) = 45.0_f64.to_radians().sin_cos();
            let k = 1.0 - w * 0.5;
            main.push(("Ring", minus(&ring(0.0, 0.0, 1.0), &circle(cs * k, sn * k, w * 1.55))));
            second.push(("Satellite", circle(cs * k, sn * k, w * 1.05)));
            main.push(("Core", circle(0.0, 0.0, 1.0 - w * 2.6)));
        }
    }
    let mut u = Unit::new(t.id.clone(), "Mark", Plane::Subject, 0.0);
    let (a, b) = (ctx.role(t, "color", "ink"), ctx.role(t, "color2", "accent"));
    for (i, ((name, path), color)) in main.into_iter().map(|p| (p, a)).chain(second.into_iter().map(|p| (p, b))).enumerate() {
        u.add(format!("part{}", i + 1), name, Role::Mass, path, Fill::Flat(color));
    }
    let box_ = Rect::new(c.x - r, c.y - r, c.x + r, c.y + r);
    out.guide(&t.id, shapes::rectangle(box_));
    out.guide(&t.id, disc(c, r));
    out.note(&t.id, "exact", true, "built from true circles and straight lines; nothing in it varies with the seed");
    out.units.push(u);
}

/// Plain paper.
pub fn ground(ctx: &Ctx, out: &mut Out) {
    let mut u = Unit::new("paper", "Paper", Plane::Far, 1e6);
    u.add("paper", "Paper", Role::Mass, ctx.page(), Fill::Flat(ctx.palette.role("paper")));
    out.units.push(u);
}
