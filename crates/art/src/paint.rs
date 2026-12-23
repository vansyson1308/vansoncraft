//! From forms to marks. A generator says what a form is: its outline, its own colour, the shapes
//! its shade makes and the lines that run round it. The style decides which marks show that: tonal
//! shapes, expressive contour, hatching along the form, or one flat shape.

use vansoncraft_color::BlendMode;
use vansoncraft_color::Color;
use vansoncraft_geom::{FillRule, PathData, Point, Shape};
use vansoncraft_pathops::{BoolOp, boolean, unite_all};

use crate::chance::{Chance, Drift};
use crate::curve;
use crate::tone;

/// What a piece is to the picture; stages and reviews pick by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// The shape that says what it is: the silhouette is made of these.
    Mass,
    /// Shade and light on a form.
    Tone,
    /// Secondary information.
    Detail,
    /// Contour and drawn line.
    Line,
    /// Hatching.
    Hatch,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    None,
    Flat(Color),
    /// `(place 0..1, colour, opacity)` from one point to another.
    Linear {
        from: Point,
        to: Point,
        stops: Vec<(f64, Color, f64)>,
    },
    /// Out from a centre; `flat` is height over width.
    Radial {
        center: Point,
        radius: f64,
        flat: f64,
        stops: Vec<(f64, Color, f64)>,
    },
}

/// A drawn line, thick and thin along its length.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub color: Color,
    pub width: f64,
    pub swell: Vec<(f64, f64, f64)>,
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub key: String,
    pub name: String,
    pub path: PathData,
    pub fill: Fill,
    pub mark: Option<Mark>,
    pub opacity: f64,
    pub blend: BlendMode,
    pub role: Role,
}

impl Piece {
    /// The piece somewhere else, gradient and all.
    pub fn moved(&self, by: (f64, f64)) -> Self {
        let mut q = self.clone();
        if by != (0.0, 0.0) {
            let a = vansoncraft_geom::Affine::translate(by);
            q.path.transform(a);
            match &mut q.fill {
                Fill::Linear { from, to, .. } => {
                    *from = a * *from;
                    *to = a * *to;
                }
                Fill::Radial { center, .. } => *center = a * *center,
                _ => {}
            }
        }
        q
    }
}

/// Where a unit belongs front to back, before depth sorts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Plane {
    Far,
    Backdrop,
    Ground,
    Shadows,
    Subject,
    Air,
}

impl Plane {
    pub const ALL: [Plane; 6] = [Plane::Far, Plane::Backdrop, Plane::Ground, Plane::Shadows, Plane::Subject, Plane::Air];
    pub fn name(self) -> &'static str {
        match self {
            Plane::Far => "Distance",
            Plane::Backdrop => "Backdrop",
            Plane::Ground => "Ground",
            Plane::Shadows => "Cast shadows",
            Plane::Subject => "Subjects",
            Plane::Air => "Air",
        }
    }
}

/// A named group of pieces that moves, hides and is edited as one.
#[derive(Clone, Debug)]
pub struct Unit {
    /// `vase`, `flowers.2`, `robot.leftArm`: the thing's id, then the part.
    pub key: String,
    pub name: String,
    pub plane: Plane,
    /// Distance from the eye (cm); larger is painted first.
    pub depth: f64,
    pub pieces: Vec<Piece>,
}

impl Unit {
    pub fn new(key: impl Into<String>, name: impl Into<String>, plane: Plane, depth: f64) -> Self {
        Self { key: key.into(), name: name.into(), plane, depth, pieces: vec![] }
    }
    /// The id of the thing it is part of.
    pub fn thing(&self) -> &str {
        self.key.split('.').next().unwrap_or(&self.key)
    }
    pub fn add(&mut self, key: impl Into<String>, name: impl Into<String>, role: Role, path: PathData, fill: Fill) -> Option<&mut Piece> {
        if path.is_empty() {
            return None;
        }
        self.pieces.push(Piece { key: key.into(), name: name.into(), path, fill, mark: None, opacity: 1.0, blend: BlendMode::Normal, role });
        self.pieces.last_mut()
    }
    #[expect(clippy::too_many_arguments, reason = "a line is a name, a path and a pen; a struct for each would hide the drawing")]
    /// A line: `swell` holds `(place, width)` with widths as a share of `width`.
    pub fn line(
        &mut self,
        key: impl Into<String>,
        name: impl Into<String>,
        role: Role,
        pts: &[Point],
        color: Color,
        width: f64,
        swell: &[(f64, f64)],
    ) {
        let path = curve::open(pts);
        if let Some(p) = self.add(key, name, role, path, Fill::None) {
            p.mark = Some(Mark { color, width, swell: swell.iter().map(|(t, w)| (*t, *w, *w)).collect() });
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Narrative,
    Ink,
    Minimal,
}

/// How the picture is drawn, from the scene's `style`.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub family: Family,
    pub line: f64,
    pub hatch: f64,
    pub detail: f64,
    pub organic: f64,
    pub ink: Color,
    pub paper: Color,
    /// Points on the page that a normal pen line is wide: a share of the page, so a scene looks
    /// the same at any size.
    pub pen: f64,
}

/// One tonal shape on a form.
#[derive(Clone, Debug)]
pub struct Shade {
    pub key: &'static str,
    pub name: &'static str,
    pub path: PathData,
    /// How much key light reaches it.
    pub lit: f64,
    /// Kept when the style allows one shade shape only.
    pub main: bool,
}

/// A contour run: its points and how heavy a pen would make it (the shadow side is heavier).
#[derive(Clone, Debug)]
pub struct Edge {
    pub pts: Vec<Point>,
    pub weight: f64,
}

/// A solid or a surface, ready to be drawn in any style.
#[derive(Clone, Debug)]
pub struct Form {
    pub key: String,
    pub name: String,
    pub outline: PathData,
    pub color: Color,
    /// Key light on the form's ordinary tone.
    pub lit: f64,
    /// Share of the surroundings it can see (0.5 in a crevice).
    pub open: f64,
    pub shades: Vec<Shade>,
    pub edges: Vec<Edge>,
    /// Lines that run round or along the form, each point with the key light there: hatching
    /// follows them where they are dark.
    pub flow: Vec<Vec<(Point, f64)>>,
    pub role: Role,
    /// Depth behind the subject (cm), for the air between.
    pub far: f64,
    /// The thin edge a low light behind it leaves lit.
    pub rim: Option<PathData>,
}

impl Form {
    pub fn new(key: impl Into<String>, name: impl Into<String>, outline: PathData, color: Color, lit: f64) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            outline,
            color,
            lit,
            open: 1.0,
            shades: vec![],
            edges: vec![],
            flow: vec![],
            role: Role::Mass,
            far: 0.0,
            rim: None,
        }
    }
    pub fn open(mut self, open: f64) -> Self {
        self.open = open;
        self
    }
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
    pub fn far(mut self, far: f64) -> Self {
        self.far = far;
        self
    }
    pub fn edge(mut self, pts: Vec<Point>, weight: f64) -> Self {
        self.edges.push(Edge { pts, weight });
        self
    }
    pub fn shade(mut self, key: &'static str, name: &'static str, path: PathData, lit: f64, main: bool) -> Self {
        if !path.is_empty() {
            self.shades.push(Shade { key, name, path, lit, main });
        }
        self
    }
    /// The outline itself as contour runs, heavier on the side away from the light.
    pub fn edged(mut self, away: vansoncraft_geom::Vec2, weight: f64) -> Self {
        for sp in &self.outline.subpaths {
            let pts = trace(&PathData::single(sp.clone()));
            let turn: f64 = pts.windows(2).map(|w| if let [a, b] = w { a.x * b.y - b.x * a.y } else { 0.0 }).sum();
            for run in at_corners(&pts) {
                self.edges.extend(split_by_light(&run, turn.signum(), away, weight));
            }
        }
        self
    }
}

/// Points along a path's first subpath.
pub fn sample(path: &PathData, n: usize) -> Vec<Point> {
    let arc = vansoncraft_geom::arc::ArcPath::new(path);
    let len = arc.len();
    if !(len.is_finite() && len > 0.0) {
        return vec![];
    }
    curve::steps(n).map(|t| arc.at(t * len).0).collect()
}

/// Points along a path that keep its anchors, so long shapes keep their corners.
fn trace(path: &PathData) -> Vec<Point> {
    use vansoncraft_geom::ParamCurve;
    let mut out: Vec<Point> = vec![];
    for s in path.to_bezpath().segments() {
        out.extend(curve::steps(5).take(5).map(|t| s.eval(t)));
        out.push(s.end());
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-3);
    out
}

/// A closed run cut at its corners; a smooth one comes back whole.
fn at_corners(pts: &[Point]) -> Vec<Vec<Point>> {
    let n = pts.len().saturating_sub(1);
    if n < 4 {
        return vec![pts.to_vec()];
    }
    let get = |i: usize| pts.get(i % n).copied().unwrap_or_default();
    let sharp = |i: usize| {
        let (a, b) = (get(i) - get(i + n - 1), get(i + 1) - get(i));
        a.x * b.x + a.y * b.y < 0.80 * a.hypot() * b.hypot()
    };
    let corners: Vec<usize> = (0..n).filter(|i| sharp(*i)).collect();
    let Some(first) = corners.first().copied() else { return vec![pts.to_vec()] };
    corners.iter().zip(corners.iter().skip(1).copied().chain([first + n])).map(|(a, b)| (*a..=b).map(get).collect()).collect()
}

/// A run cut where it turns from the lit side to the shaded side: the lit half gets a
/// lighter line, and may be lost altogether.
fn split_by_light(pts: &[Point], side: f64, away: vansoncraft_geom::Vec2, weight: f64) -> Vec<Edge> {
    let n = pts.len();
    if n < 2 {
        return vec![];
    }
    let closed = pts.first().zip(pts.last()).is_some_and(|(a, b)| a.distance(*b) < 1e-3);
    let dark: Vec<bool> = pts
        .windows(2)
        .map(|w| {
            if let [a, b] = w {
                let d = *b - *a;
                (d.y * side) * away.x - (d.x * side) * away.y > -0.15 * d.hypot()
            } else {
                false
            }
        })
        .collect();
    let turn = (0..dark.len()).find(|i| dark.get(*i) != dark.get((i + dark.len() - 1) % dark.len()));
    let Some(start) = (if closed { turn } else { Some(0) }) else {
        return vec![Edge { pts: pts.to_vec(), weight }];
    };
    let mut out: Vec<Edge> = Vec::new();
    let mut run: Vec<Point> = vec![];
    let mut now = dark.get(start).copied().unwrap_or(true);
    for k in 0..dark.len() {
        let i = (start + k) % dark.len();
        let d = dark.get(i).copied().unwrap_or(now);
        let (a, b) = (pts.get(i).copied().unwrap_or_default(), pts.get(i + 1).copied().unwrap_or_default());
        if d != now {
            out.push(Edge { pts: std::mem::take(&mut run), weight: if now { weight } else { weight * 0.45 } });
            now = d;
        }
        if run.is_empty() {
            run.push(a);
        }
        run.push(b);
    }
    out.push(Edge { pts: run, weight: if now { weight } else { weight * 0.45 } });
    out
}

/// `a` with `b` cut away.
pub fn minus(a: &PathData, b: &PathData) -> PathData {
    boolean(a, FillRule::NonZero, b, FillRule::NonZero, BoolOp::Difference)
}
/// Where `a` and `b` overlap.
pub fn within(a: &PathData, b: &PathData) -> PathData {
    boolean(a, FillRule::NonZero, b, FillRule::NonZero, BoolOp::Intersect)
}
pub fn union(paths: &[PathData]) -> PathData {
    let v: Vec<(&PathData, FillRule)> = paths.iter().filter(|p| !p.is_empty()).map(|p| (p, FillRule::NonZero)).collect();
    if v.is_empty() { PathData::default() } else { unite_all(&v) }
}
pub fn shifted(p: &PathData, dx: f64, dy: f64) -> PathData {
    let mut q = p.clone();
    q.transform(vansoncraft_geom::Affine::translate((dx, dy)));
    q
}
/// Whether each point lies in a path.
pub fn inside(a: &PathData) -> impl Fn(Point) -> bool {
    use vansoncraft_geom::kurbo::Shape as _;
    let b = a.to_bezpath();
    move |p| b.contains(p)
}
pub fn area(p: &PathData) -> f64 {
    p.to_bezpath().area().abs()
}

/// Lays forms down as pieces in the scene's style.
pub struct Painter<'a> {
    pub light: &'a tone::Light,
    pub look: Look,
    pub seed: u64,
}

impl Painter<'_> {
    pub fn tone(&self, c: Color, lit: f64, open: f64, far: f64) -> Color {
        let seen = self.light.through_air(self.light.on(c, lit, open), far);
        match self.look.family {
            Family::Narrative => seen,
            // Flat, a little lighter and purer than life.
            Family::Minimal => tone::shift(seen, 0.02, 1.08, 0.0),
            // A thin wash on paper: shade is left to the line.
            Family::Ink => {
                let wash = self.light.on(c, 0.55 + lit * 0.35, 1.2);
                let v = tone::lightness(wash);
                tone::mix(self.look.paper, wash, 0.34 + 0.40 * (1.0 - v)).to_owned()
            }
        }
    }

    pub fn form(&self, unit: &mut Unit, f: &Form) {
        let key = |s: &str| if f.key.is_empty() { s.to_string() } else { format!("{}.{s}", f.key) };
        let base = self.tone(f.color, f.lit, f.open, f.far);
        unit.add(key("shape"), f.name.clone(), f.role, f.outline.clone(), Fill::Flat(base));
        for s in &f.shades {
            let keep = match self.look.family {
                Family::Narrative => true,
                Family::Minimal => s.main,
                Family::Ink => s.main && self.look.hatch < 0.95,
            };
            if !keep {
                continue;
            }
            let c = match self.look.family {
                Family::Ink => tone::mix(base, self.look.ink, 0.16 * (1.0 - s.lit).max(0.0)),
                _ => self.tone(f.color, s.lit, f.open, f.far),
            };
            unit.add(key(s.key), format!("{} {}", f.name, s.name), Role::Tone, s.path.clone(), Fill::Flat(c));
        }
        if let (Some(rim), Family::Narrative) = (&f.rim, self.look.family) {
            let c = tone::mix(self.tone(f.color, 1.7, 1.1, f.far), self.light.through_air(self.light.key_color(), f.far), 0.30);
            unit.add(key("rim"), format!("{} edge light", f.name), Role::Tone, rim.clone(), Fill::Flat(c));
        }
        self.hatch(unit, f, &key("hatch"));
        self.edges(unit, f, &key("line"));
    }

    /// The pen's colour on something of colour `c`: ink, or a deep version of the thing's own
    /// colour where the picture is painted.
    pub fn pen_color(&self, c: Color, open: f64, far: f64) -> Color {
        match self.look.family {
            Family::Ink => self.light.through_air(self.look.ink, far * 0.7),
            _ => self.light.through_air(tone::mix(self.look.ink, self.light.on(c, 0.05, open * 0.6), 0.55), far),
        }
    }

    fn edges(&self, unit: &mut Unit, f: &Form, key: &str) {
        let line = self.look.line;
        if line <= 0.01 {
            return;
        }
        let color = self.pen_color(f.color, f.open, f.far);
        for (i, e) in f.edges.iter().enumerate() {
            // Edges in full light are the first to be lost.
            if e.pts.len() < 2 || e.weight * (0.4 + line) < 0.42 {
                continue;
            }
            let w = self.look.pen * e.weight * (0.5 + line);
            self.pen(unit, &format!("{key}{}", i + 1), &format!("{} line", f.name), &e.pts, color, w);
        }
    }

    /// One pen line: it swells and thins slowly along its length and tapers where the pen lands and
    /// lifts. With `organic` 0 it is even.
    pub fn pen(&self, unit: &mut Unit, key: &str, name: &str, pts: &[Point], color: Color, width: f64) {
        let len: f64 = pts.windows(2).map(|w| if let [a, b] = w { a.distance(*b) } else { 0.0 }).sum();
        if len.is_nan() || len <= width {
            return;
        }
        let o = self.look.organic.clamp(0.0, 1.0);
        let swell = pressure(self.seed, &format!("{}/{key}", unit.key), len / (width * 40.0).max(1.0), o);
        unit.line(key, name, Role::Line, pts, color, width, &swell);
    }

    fn hatch(&self, unit: &mut Unit, f: &Form, key: &str) {
        let h = self.look.hatch;
        if h <= 0.01 || f.flow.is_empty() {
            return;
        }
        let color = self.pen_color(f.color, f.open, f.far);
        let mut chance = Chance::new(self.seed, &format!("{}/{key}", unit.key));
        let mut n = 0;
        // Even a form that stands wholly in shade keeps its lighter side open.
        let brightest = f.flow.iter().flatten().map(|q| q.1).fold(0.0, f64::max);
        let level = 0.42_f64.min(brightest * 0.62);
        for (li, line) in f.flow.iter().enumerate() {
            // Every line starts and stops at its own place near the edge of the shade, so the shade
            // has a hand's edge rather than a ruled one.
            let limit = level * (1.0 + 0.24 * chance.lean() - if li % 2 == 1 { 0.38 } else { 0.0 });
            let mut run: Vec<Point> = vec![];
            for (p, lit) in line.iter().chain([&(Point::ZERO, f64::INFINITY)]) {
                if *lit < limit {
                    run.push(*p);
                    continue;
                }
                if run.len() > 2 {
                    n += 1;
                    let w = self.look.pen * (0.34 + 0.22 * h);
                    let name = format!("{} hatching", f.name);
                    unit.line(format!("{key}{n}"), name, Role::Hatch, &run, color, w, &[(0.0, 0.25), (0.25, 1.0), (0.75, 0.85), (1.0, 0.1)]);
                }
                run.clear();
            }
        }
    }
}

/// Widths along a line `turns` pen-swings long: heavier through the middle, tapering at its ends.
pub fn pressure(seed: u64, name: &str, turns: f64, organic: f64) -> Vec<(f64, f64)> {
    if organic <= 0.01 {
        return vec![];
    }
    let d = Drift::new(seed, name);
    let turns = turns.clamp(1.0, 12.0);
    let n = (4.0 + turns * 2.0).round() as usize;
    curve::steps(n)
        .map(|t| {
            let ends = curve::ease(0.0, 0.16, t).min(curve::ease(0.0, 0.22, 1.0 - t));
            let w = 0.95 + 0.30 * d.at(t * turns);
            (t, (w * (1.0 - organic * (1.0 - (0.18 + 0.82 * ends)))).max(0.05))
        })
        .collect()
}
