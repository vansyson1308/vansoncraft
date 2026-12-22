//! Looking the finished picture over, the way several teachers would, each with their own question.
//!
//! What can be measured is measured on the rendered picture and on the construction behind it, and
//! every finding says what shows it and what could be tried. What can't be measured (whether the
//! picture moves anyone, what a stranger takes it for) is handed back as questions for someone who
//! looks. There is no score.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use vansoncraft_geom::Point;

use crate::compile::Drawn;
use crate::paint::{Plane, Role};
use crate::scene::Scene;

/// A rendered page: opaque RGBA, row by row.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

impl Picture<'_> {
    fn at(&self, x: usize, y: usize) -> Option<[u8; 3]> {
        let i = y.checked_mul(self.width)?.checked_add(x)?.checked_mul(4)?;
        match self.rgba.get(i..i + 3) {
            Some([r, g, b]) if x < self.width => Some([*r, *g, *b]),
            _ => None,
        }
    }
}

/// Whose question a finding answers.
pub const LENSES: &[(&str, &str)] = &[
    ("drawing", "does the construction stand, connect and balance?"),
    ("acting", "does the body say what the character is doing and feeling?"),
    ("composition", "is there one place to look first, room around it and no awkward touching?"),
    ("light", "do the darks, middles and lights read, and does the subject part from what is behind it?"),
    ("color", "is the palette limited and its strongest colour where it matters?"),
    ("direction", "does everything serve the idea?"),
    ("technical", "is the file sound and editable?"),
];

#[derive(Clone, Debug)]
pub struct Finding {
    pub lens: &'static str,
    /// 3 breaks the picture, 2 weakens it, 1 is worth a look.
    pub weight: u8,
    /// The thing it is about.
    pub of: String,
    pub says: String,
    /// What was measured.
    pub shows: String,
    /// Changes worth trying, ready for a revision.
    pub try_: Vec<(String, Value)>,
}

impl Finding {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("lens".into(), self.lens.into());
        m.insert("weight".into(), self.weight.into());
        m.insert("of".into(), self.of.clone().into());
        m.insert("problem".into(), self.says.clone().into());
        m.insert("evidence".into(), self.shows.clone().into());
        if !self.try_.is_empty() {
            m.insert("try".into(), Value::Object(self.try_.iter().cloned().collect()));
        }
        m.into()
    }
}

/// What one thing amounts to in the picture.
#[derive(Clone, Debug, Default)]
pub struct Presence {
    pub id: String,
    /// Share of the page it covers.
    pub share: f64,
    /// Left, top, right, bottom as shares of the page.
    pub bounds: [f64; 4],
    /// Mean colour difference across its edge (CIE76).
    pub contrast: f64,
    /// Mean lightness difference across its edge (L*).
    pub tone: f64,
    pub chroma: f64,
    /// How strongly it calls: contrast weighed with size.
    pub pull: f64,
    touches: usize,
}

pub struct Review {
    pub findings: Vec<Finding>,
    /// Subjects, the strongest first.
    pub order: Vec<Presence>,
    /// Shares of dark, middle and light, by thirds of L*.
    pub values: [f64; 3],
    pub questions: Vec<String>,
}

fn lab([r, g, b]: [u8; 3]) -> [f64; 3] {
    let lin = |v: u8| {
        let c = f64::from(v) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let f = |t: f64| if t > 0.008_856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505);
    let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// The picture as measured: which thing and what colour each cell shows.
struct Map2 {
    w: usize,
    h: usize,
    who: Vec<usize>,
    lab: Vec<[f64; 3]>,
    names: Vec<String>,
}

const NOBODY: usize = usize::MAX;

impl Map2 {
    fn new(picture: &Picture, mask: &Picture, keys: &[(String, [u8; 3])]) -> Self {
        let (w, h) = (picture.width.min(mask.width), picture.height.min(mask.height));
        let mut who = Vec::with_capacity(w * h);
        let mut colors = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let m = mask.at(x, y).unwrap_or_default();
                who.push(keys.iter().position(|(_, c)| c.iter().zip(m).all(|(a, b)| a.abs_diff(b) < 6)).unwrap_or(NOBODY));
                colors.push(lab(picture.at(x, y).unwrap_or_default()));
            }
        }
        Self { w, h, who, lab: colors, names: keys.iter().map(|k| k.0.clone()).collect() }
    }
    fn get(&self, x: usize, y: usize) -> Option<(usize, [f64; 3])> {
        // Neighbours are asked for by wrapping subtraction: off the page there is nobody.
        if x >= self.w || y >= self.h {
            return None;
        }
        let i = y * self.w + x;
        Some((*self.who.get(i)?, *self.lab.get(i)?))
    }

    /// Every thing's presence, and how long each two run along each other (cells).
    fn measure(&self) -> (Vec<Presence>, BTreeMap<(usize, usize), usize>) {
        let n = self.names.len();
        let mut p: Vec<Presence> =
            self.names.iter().map(|id| Presence { id: id.clone(), bounds: [1.0, 1.0, 0.0, 0.0], ..Presence::default() }).collect();
        let mut edge = vec![(0.0, 0.0, 0usize); n];
        let mut chroma = vec![0.0; n];
        let mut near: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let step = 3;
        for y in 0..self.h {
            for x in 0..self.w {
                let Some((me, mine)) = self.get(x, y) else { continue };
                let Some(q) = p.get_mut(me) else { continue };
                q.share += 1.0;
                let (fx, fy) = (x as f64 / self.w as f64, y as f64 / self.h as f64);
                let [l, t, r, b] = q.bounds;
                q.bounds = [l.min(fx), t.min(fy), r.max(fx), b.max(fy)];
                if x == 0 || y == 0 || x + 1 == self.w || y + 1 == self.h {
                    q.touches += 1;
                }
                if let Some(c) = chroma.get_mut(me) {
                    *c += mine[1].hypot(mine[2]);
                }
                for (nx, ny) in [(x + step, y), (x.wrapping_sub(step), y), (x, y + step), (x, y.wrapping_sub(step))] {
                    let Some((other, theirs)) = self.get(nx, ny) else { continue };
                    if other == me {
                        continue;
                    }
                    if let Some(e) = edge.get_mut(me) {
                        let d = [mine[0] - theirs[0], mine[1] - theirs[1], mine[2] - theirs[2]];
                        e.0 += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                        e.1 += d[0].abs();
                        e.2 += 1;
                    }
                    if other != NOBODY {
                        *near.entry((me.min(other), me.max(other))).or_default() += 1;
                    }
                }
            }
        }
        let all = (self.w * self.h).max(1) as f64;
        for ((q, e), c) in p.iter_mut().zip(&edge).zip(&chroma) {
            q.chroma = if q.share > 0.0 { c / q.share } else { 0.0 };
            q.share /= all;
            if e.2 > 0 {
                q.contrast = e.0 / e.2 as f64;
                q.tone = e.1 / e.2 as f64;
            }
            q.pull = q.contrast * q.share.sqrt();
        }
        (p, near)
    }
    fn values(&self) -> ([f64; 3], f64) {
        let mut l: Vec<f64> = self.lab.iter().map(|c| c[0]).collect();
        l.sort_by(f64::total_cmp);
        let n = l.len().max(1);
        let share = |lo: f64, hi: f64| l.iter().filter(|v| **v >= lo && **v < hi).count() as f64 / n as f64;
        let at = |q: f64| l.get(((n - 1) as f64 * q) as usize).copied().unwrap_or(0.0);
        ([share(-1.0, 33.3), share(33.3, 66.7), share(66.7, 101.0)], at(0.97) - at(0.03))
    }
}

/// Things that make the place rather than play in it.
fn is_setting(kind: &str) -> bool {
    matches!(kind, "wall" | "window" | "table" | "land" | "rain" | "petals")
}

struct Critic<'a> {
    scene: &'a Scene,
    d: &'a Drawn,
    out: Vec<Finding>,
}

impl Critic<'_> {
    fn say(&mut self, lens: &'static str, weight: u8, of: &str, says: impl Into<String>, shows: impl Into<String>, try_: Vec<(String, Value)>) {
        self.out.push(Finding { lens, weight, of: of.into(), says: says.into(), shows: shows.into(), try_ });
    }

    fn drawing(&mut self) {
        for n in self.d.notes.iter().filter(|n| !n.ok) {
            self.out.push(Finding {
                lens: "drawing",
                weight: 3,
                of: n.unit.clone(),
                says: n.says.clone(),
                shows: format!("the construction's own check of {}", n.what),
                try_: vec![],
            });
        }
    }

    fn acting(&mut self) {
        let figures: Vec<_> = self
            .scene
            .things
            .iter()
            .filter(|t| t.kind.id == "figure")
            .map(|t| (t.id.clone(), t.said("mood").is_some(), t.word("mood").to_string()))
            .collect();
        for (id, said, mood) in figures {
            let lines: Vec<&Vec<Point>> = self.d.gesture.iter().filter(|(k, _)| *k == id).map(|(_, l)| l).collect();
            if !said {
                self.say(
                    "acting",
                    2,
                    &id,
                    "nobody has said what the character feels, so the body says nothing in particular",
                    "no `mood` is set",
                    vec![(format!("{id}.mood"), "waiting".into())],
                );
            }
            if let Some(bow) = lines.first().and_then(|l| bow(l))
                && bow < 0.015
                && mood != "proud"
            {
                self.say(
                    "acting",
                    2,
                    &id,
                    "stiff: head, trunk and legs stand on one straight line",
                    format!("the line of action bows by {:.1} % of its length", bow * 100.0),
                    vec![(format!("{id}.sway"), 7.into()), (format!("{id}.headTilt"), (-8).into()), (format!("{id}.shoulders"), 0.4.into())],
                );
            }
            // Main line, one arm, one leg, the other arm: in the order the rig gives them.
            if let (Some(a), Some(b)) = (lines.get(1).and_then(|l| reach(l)), lines.get(3).and_then(|l| reach(l))) {
                let size = a.hypot().max(b.hypot()).max(1.0);
                if (a.x + b.x).abs() < 0.10 * size && (a.y - b.y).abs() < 0.10 * size && !matches!(mood.as_str(), "proud" | "joyful") {
                    self.say(
                        "acting",
                        2,
                        &id,
                        "both arms do the same thing, which reads as a doll rather than someone in the middle of something",
                        "the arms mirror each other to within a tenth of their length",
                        vec![(format!("{id}.rightHand"), "chin".into()), (format!("{id}.shoulders"), 0.4.into())],
                    );
                }
            }
        }
    }

    fn composition(&mut self, all: &[Presence], near: &BTreeMap<(usize, usize), usize>, short: usize) {
        let Some(s) = crate::things::subject(self.scene).map(|t| t.id.clone()) else { return };
        let mark = self.scene.thing(&s).is_some_and(|t| t.kind.id == "mark");
        if let Some(p) = all.iter().find(|p| p.id == s) {
            let [l, t, r, b] = p.bounds;
            if p.touches > short / 60 {
                self.say(
                    "composition",
                    2,
                    &s,
                    "the subject is cut by the edge of the page",
                    format!("it covers {} of the page's border cells", p.touches),
                    vec![("camera.fill".into(), json!(round((b - t) * 0.82)))],
                );
            } else if (b - t).max(r - l) < 0.18 {
                self.say(
                    "composition",
                    1,
                    &s,
                    "the subject is very small on the page; that can be the point, or an accident",
                    format!("its longer side is {:.0} % of the page", (b - t).max(r - l) * 100.0),
                    vec![("camera.fill".into(), json!(0.4))],
                );
            }
            if !mark && ((l + r) * 0.5 - 0.5).abs() < 0.02 && self.scene.things.len() > 1 {
                let x = if self.d.view.azimuth >= 0.0 { 0.40 } else { 0.60 };
                self.say(
                    "composition",
                    1,
                    &s,
                    "the subject stands exactly in the middle, which is calm but static",
                    format!("its middle is {:.1} % from the page's", ((l + r) * 0.5 - 0.5).abs() * 100.0),
                    vec![("camera.placeX".into(), json!(x))],
                );
            }
        }
        for ((a, b), n) in near {
            let (Some(p), Some(q)) = (all.get(*a), all.get(*b)) else { continue };
            // A hair of contact between two things that have nothing to do with each other.
            if *n > 0 && *n < short / 14 && p.share > 0.004 && q.share > 0.004 && !self.related(&p.id, &q.id) {
                self.say(
                    "composition",
                    2,
                    &p.id,
                    format!("`{}` and `{}` just touch in the picture: the eye sticks there and depth goes flat", p.id, q.id),
                    format!("their outlines meet over {n} cells only"),
                    vec![("camera.azimuth".into(), json!(round(self.d.view.azimuth + 6.0)))],
                );
            }
        }
    }

    fn related(&self, a: &str, b: &str) -> bool {
        let names = |t: &str, o: &str| {
            self.scene.thing(t).is_some_and(|t| ["on", "in", "near", "holds", "over", "looksAt"].iter().any(|k| t.said(k) == Some(o)))
        };
        let setting = |i: &str| self.scene.thing(i).is_none_or(|t| is_setting(t.kind.id) && t.kind.id != "window");
        names(a, b) || names(b, a) || setting(a) || setting(b)
    }

    fn light(&mut self, all: &[Presence], span: f64, values: [f64; 3]) {
        if self.scene.first("mark").is_some() {
            return;
        }
        if span < 38.0 {
            self.say(
                "light",
                2,
                "scene",
                "the picture lives in one narrow band of grey and looks faint from across a room",
                format!("97 % of it lies within {span:.0} of 100 steps of lightness"),
                vec![("light.strength".into(), json!(1.35)), ("light.fill".into(), json!(0.75))],
            );
        }
        if let Some(most) = values.iter().copied().max_by(f64::total_cmp).filter(|m| *m > 0.88) {
            self.say(
                "light",
                1,
                "scene",
                "nearly everything is one value, so nothing leads",
                format!("{:.0} % of the page is in one third of the range", most * 100.0),
                vec![],
            );
        }
        let Some(s) = crate::things::subject(self.scene).map(|t| t.id.clone()) else { return };
        if let Some(p) = all.iter().find(|p| p.id == s && p.share > 0.0 && p.tone < 9.0) {
            self.say(
                "light",
                2,
                &s,
                "in grey the subject sinks into what is behind it",
                format!("its edge differs by {:.0} of 100 steps of lightness", p.tone),
                vec![(format!("{s}.emphasis"), json!(0.6))],
            );
        }
    }

    fn color(&mut self, map: &Map2) {
        let mut hues = [0usize; 12];
        for c in &map.lab {
            let k = c[1].hypot(c[2]);
            if k > 14.0 {
                let h = c[2].atan2(c[1]).to_degrees().rem_euclid(360.0);
                if let Some(b) = hues.get_mut((h / 30.0) as usize) {
                    *b += 1;
                }
            }
        }
        let floor = map.lab.len() / 25;
        let used = hues.iter().filter(|n| **n > floor).count();
        if used > 5 {
            self.say(
                "color",
                1,
                "scene",
                "many different hues each ask for attention",
                format!("{used} of 12 hue families each cover more than 4 % of the page"),
                vec![("palette".into(), "clay".into())],
            );
        }
    }

    fn direction(&mut self, order: &[Presence]) {
        let want = |k: &str| self.scene.brief.get(k).and_then(Value::as_str).unwrap_or("").to_lowercase();
        let focus = want("focus");
        if want("premise").is_empty() && want("idea").is_empty() {
            self.say(
                "direction",
                1,
                "scene",
                "the scene doesn't say what it is about, so nothing can be judged against it",
                "`brief` is empty",
                vec![("brief.premise".into(), "one sentence: who wants what, and what is in the way".into())],
            );
        }
        // The first thing the brief's focus names.
        let named = self
            .scene
            .things
            .iter()
            .filter(|_| !focus.is_empty())
            .filter_map(|t| {
                std::iter::once(t.id.as_str()).chain([t.kind.id]).filter_map(|w| focus.find(&w.to_lowercase())).min().map(|at| (at, t.id.clone()))
            })
            .min();
        if let (Some((_, id)), Some(first)) = (named, order.first())
            && first.id != id
            && let Some(at) = order.iter().position(|p| p.id == id)
        {
            self.say(
                "direction",
                2,
                &id,
                format!("the brief wants `{id}` seen first, but `{}` calls louder", first.id),
                format!("by size and edge contrast `{id}` comes {} of {}", at + 1, order.len()),
                vec![(format!("{id}.emphasis"), json!(0.7)), (format!("{}.emphasis", first.id), json!(-0.3))],
            );
        }
        let small = |plane: bool| {
            let u = self.d.units.iter().filter(|u| (u.plane == Plane::Subject) == plane && !matches!(u.plane, Plane::Air | Plane::Shadows));
            u.flat_map(|u| &u.pieces).filter(|p| matches!(p.role, Role::Detail | Role::Hatch)).count()
        };
        let (on, off) = (small(true), small(false));
        if off > 60 && off > on * 2 {
            self.say(
                "direction",
                1,
                "scene",
                "there is more fine detail in the surroundings than on what matters",
                format!("{off} small pieces around, {on} on the subjects"),
                vec![("style.detail".into(), json!(0.45))],
            );
        }
    }

    fn technical(&mut self) {
        let points: usize = self.d.units.iter().flat_map(|u| &u.pieces).flat_map(|p| &p.path.subpaths).map(|s| s.anchors.len()).sum();
        if points > 60_000 {
            self.say(
                "technical",
                1,
                "scene",
                "the drawing is heavy to edit",
                format!("{points} anchor points"),
                vec![("style.detail".into(), json!(0.4))],
            );
        }
        let empty = self.d.units.iter().flat_map(|u| &u.pieces).filter(|p| p.path.subpaths.iter().all(|s| s.anchors.len() < 2)).count();
        if empty > 0 {
            self.say("technical", 2, "scene", "some pieces have no shape", format!("{empty} pieces with fewer than two points"), vec![]);
        }
    }
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// How far a line strays from straight, as a share of its length.
fn bow(l: &[Point]) -> Option<f64> {
    let (a, b) = (l.first()?, l.last()?);
    let d = *b - *a;
    let len = d.hypot();
    (len > 1.0).then(|| l.iter().map(|p| ((*p - *a).cross(d) / len).abs()).fold(0.0, f64::max) / len)
}

fn reach(l: &[Point]) -> Option<vansoncraft_geom::Vec2> {
    Some(*l.last()? - *l.first()?)
}

/// Look a drawing over. `mask` is [`crate::stage::who_is_where`] rendered at the picture's size.
pub fn review(scene: &Scene, d: &Drawn, picture: &Picture, mask: &Picture, keys: &[(String, [u8; 3])]) -> Review {
    let map = Map2::new(picture, mask, keys);
    let (all, near) = map.measure();
    let (values, span) = map.values();
    let mut order: Vec<Presence> =
        all.iter().filter(|p| p.share > 0.0 && scene.thing(&p.id).is_some_and(|t| !is_setting(t.kind.id))).cloned().collect();
    order.sort_by(|a, b| b.pull.total_cmp(&a.pull));
    let mut c = Critic { scene, d, out: vec![] };
    c.drawing();
    c.acting();
    c.composition(&all, &near, map.w.min(map.h));
    c.light(&all, span, values);
    c.color(&map);
    c.direction(&order);
    c.technical();
    let mut findings = c.out;
    findings.sort_by_key(|f| std::cmp::Reverse(f.weight));
    findings.truncate(12);
    Review { findings, order, values, questions: questions(scene) }
}

/// What only someone looking can answer.
fn questions(scene: &Scene) -> Vec<String> {
    let mut q = vec![
        "Before reading the brief: what is happening here, and what do you look at first, second and third?".to_string(),
        "Seen as a thumbnail or with half-closed eyes, is it still the same picture?".into(),
        "What could be left out without anyone missing it?".into(),
    ];
    if scene.first("figure").is_some() || scene.first("cat").is_some() {
        q.push("With the face covered, does the body still tell the same story? What does the character want?".into());
    }
    if let Some(f) = scene.brief.get("feeling").and_then(Value::as_str) {
        q.push(format!("The brief wants the viewer to feel: \"{f}\". Do you? What in the picture does it, and what works against it?"));
    }
    q
}

impl Review {
    pub fn to_json(&self) -> Value {
        let order: Vec<Value> = self
            .order
            .iter()
            .map(|p| json!({"id": p.id, "share": round(p.share), "edgeContrast": p.contrast.round(), "bounds": p.bounds.map(round)}))
            .collect();
        json!({
            "findings": self.findings.iter().map(Finding::to_json).collect::<Vec<_>>(),
            "seenInOrder": order,
            "values": {"dark": round(self.values[0]), "middle": round(self.values[1]), "light": round(self.values[2])},
            "askSomeoneLooking": self.questions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;

    fn blank(w: usize, h: usize, v: u8) -> Vec<u8> {
        vec![v; w * h * 4]
    }
    fn paint(px: &mut [u8], w: usize, [x0, y0, x1, y1]: [usize; 4], c: [u8; 3]) {
        for y in y0..y1 {
            for x in x0..x1 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 3].copy_from_slice(&c);
            }
        }
    }

    #[test]
    fn a_grey_subject_on_grey_is_found_and_a_clear_one_is_not() {
        let s = Scene::new(&json!({"brief": "a chair", "things": ["chair"]})).unwrap();
        let d = compile(&s, None).unwrap();
        let keys = vec![("chair".to_string(), [50, 0, 40])];
        let (w, h) = (100, 100);
        let mut mask = blank(w, h, 0);
        paint(&mut mask, w, [20, 20, 50, 80], [50, 0, 40]);
        let mut faint = blank(w, h, 200);
        paint(&mut faint, w, [20, 20, 50, 80], [190, 190, 190]);
        paint(&mut faint, w, [80, 0, 100, 100], [20, 20, 20]);
        let mut clear = faint.clone();
        paint(&mut clear, w, [20, 20, 50, 80], [30, 30, 30]);
        let look = |px: &[u8]| {
            let p = Picture { width: w, height: h, rgba: px };
            review(&s, &d, &p, &Picture { width: w, height: h, rgba: &mask }, &keys)
        };
        let sinks = |r: &Review| r.findings.iter().any(|f| f.lens == "light" && f.of == "chair");
        assert!(sinks(&look(&faint)));
        assert!(!sinks(&look(&clear)));
        assert!((look(&clear).order[0].share - 0.18).abs() < 0.01);
    }

    #[test]
    fn a_soldier_is_called_stiff_and_a_waiting_child_is_not() {
        let run = |t: Value| {
            let s = Scene::new(&json!({"things": [t]})).unwrap();
            let d = compile(&s, None).unwrap();
            let mut c = Critic { scene: &s, d: &d, out: vec![] };
            c.acting();
            c.out.iter().any(|f| f.says.starts_with("stiff"))
        };
        assert!(run(
            json!({"kind": "child", "mood": "afraid", "leftHand": "hang", "rightHand": "hang", "sway": 0, "curl": 0, "lean": 0, "headTilt": 0, "headTurn": 0, "shoulders": 0})
        ));
        for mood in ["calm", "waiting", "defeated", "hopeful", "hesitant", "curious", "tired"] {
            assert!(!run(json!({"kind": "child", "mood": mood})), "{mood}");
        }
    }
}
