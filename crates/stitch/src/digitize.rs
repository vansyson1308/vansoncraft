//! Painted art to stitches: which stitch type each shape gets, what is sewn under what, in how
//! many threads and in which order.
//!
//! The choices a digitizer makes by hand, made from the shapes alone:
//!
//! 1. **Shapes.** Each area is cleaned by its fill rule and cut by its clips.
//! 2. **Threads.** Colors no one can tell apart sew in one thread, and past
//!    [`Options::max_threads`] the closest two join until they fit. Shapes of one thread that meet
//!    are sewn as one, so the thread never piles up on itself.
//! 3. **Hidden art.** Thread is opaque and piles up, so what a later shape covers is not sewn,
//!    except a margin ([`UNDERLAP`]) that keeps fabric from showing where the two meet. Small and
//!    thin shapes sit on top of what is under them, but a third layer is not sewn below two.
//! 4. **Stitch types.** Areas up to [`MAX_SATIN`] thick are satin, turned along the shape and cut
//!    where its strokes join; thicker ones are filled in rows. Lines are satin, a triple run or a
//!    single run by their width.
//! 5. **Order.** Shapes that overlap keep their order; among the others, each thread is sewn as
//!    far as it can be before the next, the nearest shape first.

use std::sync::Arc;

use crate::direction::{Guide, auto_fill_angle, auto_guides};
use crate::engine;
use crate::fabrics::{Fabric, fabrics};
use crate::geom::{BBox, Contour, Point, Polygon, Shape, poly, polyline};
use crate::model::{Design, FillKind, FillObject, FillParams, ObjectKind, RunKind, RunObject, RunParams, SatinObject, SatinParams};
use crate::pattern::Pattern;
use crate::sequence::{Item, sequence};
use crate::stats::{PatternStats, pattern_stats};
use crate::threads::{Rgb, Thread, de2000, generic_name};

/// The thickest a satin area may be, mm: longer satin stitches snag.
pub const MAX_SATIN: f64 = 7.0;
/// How far art runs on under what covers it, mm.
pub const UNDERLAP: f64 = 0.6;
/// How far art runs on under two shapes or more that cover it, mm: less, as the threads pile up.
const PILED_UNDERLAP: f64 = 0.3;
/// How far a shape runs on under the same thread, mm.
const SAME_UNDERLAP: f64 = 0.15;
/// Hidden strips thinner than this aren't sewn, mm.
const STRIP: f64 = 0.6;
/// The threads a design may use by default, as many as a large machine has needles.
pub const MAX_THREADS: usize = 15;
/// A line this wide or wider is satin, mm.
const SATIN_LINE: f64 = 1.0;
/// A line this wide or wider, up to [`SATIN_LINE`], is a triple run, mm; a thinner one a single run.
const TRIPLE_RUN: f64 = 0.6;
/// Areas thinner than this are widened to [`WIDENED`], mm: a needle can't sew them.
const TOO_THIN: f64 = 0.5;
const WIDENED: f64 = 0.8;
/// Areas smaller than this are left out, mm².
const SPECK: f64 = 0.3;
/// Lines shorter than this are left out, mm.
const SHORT: f64 = 1.0;
/// Only the parts of a shape at least this large, once shrunk by [`UNDERLAP`], cut what is under
/// them, mm².
const COVER: f64 = 4.0;
/// Strips of hidden art that show less than this wide, mm, don't show: shared edges leave them.
const SLIVER: f64 = 0.1;
/// How far a simplified outline may lie from the shape's, mm: finer than any machine's 0.1 mm steps.
const DETAIL: f64 = 0.02;
/// Colors closer than this (CIEDE2000) sew in one thread.
const SAME_COLOR: f64 = 2.0;
/// The most colors told apart before threads are joined.
const MAX_COLORS: usize = 256;
/// The most shapes a design may hold.
const MAX_SHAPES: usize = 20_000;
/// Shapes of one thread this close are joined, mm: simplifying leaves hairlines between them.
const SEAM: f64 = 0.05;
/// Shapes that overlap by less than this don't, mm².
const TOUCH: f64 = 0.02;
/// The most shapes compared to join those of one thread.
const MAX_JOINED: usize = 5_000;
/// The most shapes put in sewing order: past this they keep their own.
const MAX_SORTED: usize = 1_500;
/// The most area sewn, mm²: a square meter.
const MAX_AREA: f64 = 1_000_000.0;
/// The largest field of a common home machine, mm.
const HOME_HOOP: (f64, f64) = (360.0, 200.0);

/// Closed rings and how they fill.
#[derive(Clone, Debug, PartialEq)]
pub struct Rings {
    /// Each ring's points, the first not repeated.
    pub rings: Vec<Vec<Point>>,
    /// The even-odd rule instead of the non-zero one.
    pub even_odd: bool,
}

/// What a piece of art paints.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    Area(Rings),
    Line { points: Vec<Point>, closed: bool, width: f64 },
}

/// One painted piece of art, in millimeters, y down.
#[derive(Clone, Debug)]
pub struct Art {
    pub color: Rgb,
    pub ink: Ink,
    /// What it is cut by, each in turn.
    pub clips: Vec<Arc<Rings>>,
}

#[derive(Clone, Debug)]
pub struct Options {
    /// The design's name, stored by formats with a label.
    pub name: String,
    /// The material's densities, underlay and pull compensation.
    pub fabric: Fabric,
    /// The fabric's own color: art in it isn't sewn, and leaves the fabric bare.
    pub bare: Option<Rgb>,
    /// The most threads the design uses (at least 1).
    pub max_threads: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { name: String::new(), fabric: fabrics().into_iter().next().unwrap_or_default(), bare: None, max_threads: MAX_THREADS }
    }
}

/// A sewn design.
#[derive(Clone, Debug)]
pub struct Sewn {
    pub design: Design,
    pub pattern: Pattern,
    pub stats: PatternStats,
    /// What was changed or left out.
    pub warnings: Vec<String>,
}

/// A piece of art ready to be given a stitch type.
struct Piece {
    color: Rgb,
    ink: Cut,
}

#[derive(Clone)]
enum Cut {
    Area(Vec<Polygon>),
    Line { points: Vec<Point>, closed: bool, width: f64 },
}

impl Piece {
    /// How much thread it takes, roughly.
    fn weight(&self) -> f64 {
        match &self.ink {
            Cut::Area(polys) => polys.iter().map(Polygon::area).sum(),
            Cut::Line { points, width, .. } => polyline::length(points) * width.max(0.4),
        }
    }
}

/// Sews `art`, bottom first. `Err` when there is nothing to sew or too much.
pub fn digitize(art: &[Art], opts: &Options) -> Result<Sewn, String> {
    if art.len() > MAX_SHAPES {
        return Err(format!("the art has more than {MAX_SHAPES} shapes: too many to sew"));
    }
    let mut warnings = Vec::new();
    let mut pieces: Vec<Piece> = art.iter().flat_map(cut).collect();
    if pieces.is_empty() {
        return Err("there is no visible art to sew".into());
    }
    hide_covered(&mut pieces);
    if let Some(bare) = opts.bare {
        pieces.retain(|p| p.color.delta_e2000(bare) >= SAME_COLOR);
        if pieces.is_empty() {
            return Err("all the art is in the fabric's color: nothing is left to sew".into());
        }
    }
    if pieces.iter().map(Piece::weight).sum::<f64>() > MAX_AREA {
        return Err("the art covers more than a square meter: give it a smaller width".into());
    }
    join_threads(&mut pieces, opts.max_threads.max(1), &mut warnings);
    let pieces = thin_out(join_shapes(pieces));
    let mut design = stitch_types(pieces, opts, &mut warnings)?;
    order(&mut design, &mut warnings);
    let built = engine::build(&design);
    let stats = pattern_stats(&built.pattern, &design.settings);
    if stats.stitches == 0 {
        return Err("the art is too small to sew: give it a larger width".into());
    }
    let (long, short) = (stats.width_mm.max(stats.height_mm), stats.width_mm.min(stats.height_mm));
    if long > HOME_HOOP.0 || short > HOME_HOOP.1 {
        warnings.push(format!("the design is {:.0} x {:.0} mm, larger than the hoops of most home machines", stats.width_mm, stats.height_mm));
    }
    Ok(Sewn { design, pattern: built.pattern, stats, warnings })
}

/// The filled regions of `r`.
fn regions(r: &Rings) -> Vec<Polygon> {
    // Raw, not normalized: the non-zero rule reads each ring's own direction.
    let rings: Vec<Polygon> = r
        .rings
        .iter()
        .filter(|ring| ring.len() >= 3 && ring.iter().all(|p| p.is_finite()))
        .map(|ring| Polygon { outer: ring.clone(), holes: Vec::new() })
        .collect();
    if rings.is_empty() {
        Vec::new()
    } else if r.even_odd {
        poly::clean(&rings)
    } else {
        poly::union(&rings)
    }
}

/// `polys` with no more points than a needle can follow.
fn simplified(polys: Vec<Polygon>) -> Vec<Polygon> {
    let simple = |ring: Vec<Point>| {
        let fewer = polyline::simplify_ring(&ring, DETAIL);
        if fewer.len() >= 3 { fewer } else { ring }
    };
    polys.into_iter().map(|p| Polygon { outer: simple(p.outer), holes: p.holes.into_iter().map(simple).collect() }).collect()
}

/// `a` cleaned and cut by its clips.
fn cut(a: &Art) -> Vec<Piece> {
    let clips = a.clips.iter().map(|c| regions(c));
    match &a.ink {
        Ink::Area(r) => {
            let mut area = regions(r);
            for clip in clips {
                if area.is_empty() {
                    break;
                }
                area = poly::intersection(&area, &clip);
            }
            if area.is_empty() { Vec::new() } else { vec![Piece { color: a.color, ink: Cut::Area(simplified(area)) }] }
        }
        Ink::Line { points, closed, width } => {
            if points.len() < 2 || !width.is_finite() || !points.iter().all(|p| p.is_finite()) {
                return Vec::new();
            }
            if *width > MAX_SATIN {
                // Too wide for satin: the area it covers.
                let area = clips.fold(poly::stroke(&[(points.clone(), *closed)], *width), |area, clip| poly::intersection(&area, &clip));
                return if area.is_empty() { Vec::new() } else { vec![Piece { color: a.color, ink: Cut::Area(area) }] };
            }
            let whole = vec![(points.clone(), *closed)];
            let lines = clips.fold(whole, |lines, clip| lines.into_iter().flat_map(|(p, c)| clip_line(p, c, &clip, true)).collect());
            lines.into_iter().map(|(points, closed)| Piece { color: a.color, ink: Cut::Line { points, closed, width: *width } }).collect()
        }
    }
}

/// The parts of a line inside (or outside) `area`; one that isn't cut stays closed.
fn clip_line(points: Vec<Point>, closed: bool, area: &[Polygon], inside: bool) -> Vec<(Vec<Point>, bool)> {
    let path = if closed { polyline::closed(&points) } else { points.clone() };
    let whole = polyline::length(&path);
    let parts = poly::clip_polyline(&path, area, inside);
    let kept: f64 = parts.iter().map(|p| polyline::length(p)).sum();
    if kept >= whole - 1e-3 {
        return vec![(points, closed)];
    }
    parts.into_iter().map(|p| (p, false)).collect()
}

/// What of `polys` is left under `above`, the shapes over it shrunk by [`UNDERLAP`]: what shows and
/// the margin beside it. Where an edge of `polys` is hidden too there is nothing to run on from,
/// so no strip is left along it.
fn uncovered(polys: &[Polygon], above: &[Polygon]) -> Vec<Polygon> {
    let shows = poly::offset(&poly::difference(polys, &poly::offset(above, UNDERLAP)), -SLIVER / 2.0);
    poly::intersection(&poly::difference(polys, above), &poly::offset_round(&shows, UNDERLAP + SLIVER))
}

/// Takes from each piece what the pieces above it cover, but for a margin under their edges.
fn hide_covered(pieces: &mut Vec<Piece>) {
    let mut covers: Vec<(BBox, Vec<Polygon>)> = Vec::new();
    let mut kept = Vec::with_capacity(pieces.len());
    for piece in std::mem::take(pieces).into_iter().rev() {
        // What it covers itself, measured before it is cut.
        let own: Vec<Polygon> = match &piece.ink {
            Cut::Area(polys) => poly::offset(polys, -UNDERLAP).into_iter().filter(|p| p.area() >= COVER).collect(),
            Cut::Line { .. } => Vec::new(),
        };
        let bbox = match &piece.ink {
            Cut::Area(polys) => polys.iter().fold(BBox::EMPTY, |b, p| b.union(p.bbox())),
            Cut::Line { points, .. } => polyline::bbox(points),
        };
        let above: Vec<Polygon> = covers.iter().filter(|(b, _)| b.intersects(&bbox)).flat_map(|(_, c)| c.iter().cloned()).collect();
        if above.is_empty() {
            kept.push(piece);
        } else {
            match piece.ink {
                Cut::Area(polys) => {
                    let left = uncovered(&polys, &above);
                    if !left.is_empty() {
                        kept.push(Piece { color: piece.color, ink: Cut::Area(left) });
                    }
                }
                Cut::Line { points, closed, width } => {
                    let parts = clip_line(points, closed, &poly::union(&above), false);
                    kept.extend(
                        parts.into_iter().rev().map(|(points, closed)| Piece { color: piece.color, ink: Cut::Line { points, closed, width } }),
                    );
                }
            }
        }
        if !own.is_empty() {
            covers.push((own.iter().fold(BBox::EMPTY, |b, p| b.union(p.bbox())), own));
        }
    }
    kept.reverse();
    *pieces = kept;
}

/// Gives pieces whose colors can't be told apart one color, then joins the closest two (into the
/// one more is sewn in) until at most `most` are left.
fn join_threads(pieces: &mut [Piece], most: usize, warnings: &mut Vec<String>) {
    // (color, its Lab, how much is sewn in it, the color it became)
    let mut colors: Vec<(Rgb, [f64; 3], f64)> = Vec::new();
    let mut of_piece = Vec::with_capacity(pieces.len());
    for p in pieces.iter() {
        let i = match colors.iter().position(|c| c.0 == p.color) {
            Some(i) => i,
            None if colors.len() < MAX_COLORS => {
                colors.push((p.color, p.color.to_lab(), 0.0));
                colors.len() - 1
            }
            None => {
                let lab = p.color.to_lab();
                colors.iter().enumerate().min_by(|a, b| de2000(a.1.1, lab).total_cmp(&de2000(b.1.1, lab))).map_or(0, |(i, _)| i)
            }
        };
        if let Some(c) = colors.get_mut(i) {
            c.2 += p.weight();
        }
        of_piece.push(i);
    }
    let found = colors.len();
    let mut into: Vec<usize> = (0..found).collect();
    let mut live: Vec<usize> = (0..found).collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, a) in colors.iter().enumerate() {
        pairs.extend(colors.iter().enumerate().skip(i + 1).map(|(j, b)| (de2000(a.1, b.1), i, j)));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut visible = found;
    for (d, i, j) in pairs {
        if d >= SAME_COLOR && live.len() <= most {
            break;
        }
        if !(live.contains(&i) && live.contains(&j)) {
            continue;
        }
        let weight = |k: usize| colors.get(k).map_or(0.0, |c| c.2);
        let (keep, gone) = if weight(i) >= weight(j) { (i, j) } else { (j, i) };
        let sum = weight(i) + weight(j);
        if let Some(c) = colors.get_mut(keep) {
            c.2 = sum;
        }
        into.iter_mut().filter(|k| **k == gone).for_each(|k| *k = keep);
        live.retain(|k| *k != gone);
        if d < SAME_COLOR {
            visible -= 1;
        }
    }
    if live.len() < visible {
        warnings.push(format!("the art has {visible} colors: the closest were joined, to sew it in {} threads", live.len()));
    }
    for (p, i) in pieces.iter_mut().zip(of_piece) {
        if let Some(c) = into.get(i).and_then(|k| colors.get(*k)) {
            p.color = c.0;
        }
    }
}

/// A piece while the shapes of one thread are joined.
struct Patch {
    piece: Piece,
    /// What it covers.
    foot: Vec<Polygon>,
    /// An area grown by half the seam that joins it to others; empty for a line, which isn't joined.
    grown: Vec<Polygon>,
    bbox: BBox,
}

impl Patch {
    fn new(piece: Piece) -> Patch {
        let foot = footprint(&piece.ink);
        let grown = match &piece.ink {
            Cut::Area(polys) => poly::offset(polys, SEAM),
            Cut::Line { .. } => Vec::new(),
        };
        let bbox = foot.iter().fold(BBox::EMPTY, |b, p| b.union(p.bbox())).expanded(SEAM);
        Patch { piece, foot, grown, bbox }
    }

    /// Whether `o` is an area of the same thread that meets this one.
    fn meets(&self, o: &Patch) -> bool {
        self.piece.color == o.piece.color && self.bbox.intersects(&o.bbox) && !poly::intersection(&self.grown, &o.grown).is_empty()
    }

    /// Whether `o` is sewn in another thread and lies on this one.
    fn crosses(&self, o: &Patch) -> bool {
        self.piece.color != o.piece.color
            && self.bbox.intersects(&o.bbox)
            && poly::intersection(&self.foot, &o.foot).iter().map(Polygon::area).sum::<f64>() > TOUCH
    }
}

/// Joins the areas of one thread that meet, where no other thread between them in the order would
/// come out differently: the upper one goes down to the lower, or the lower up to it.
fn join_shapes(pieces: Vec<Piece>) -> Vec<Piece> {
    if pieces.len() > MAX_JOINED {
        return pieces;
    }
    let patches: Vec<Patch> = pieces.into_iter().map(Patch::new).collect();
    // The shapes sewn as one at each place in the order.
    let mut places: Vec<Vec<&Patch>> = Vec::with_capacity(patches.len());
    for patch in &patches {
        let mut group = vec![patch];
        let mut at = places.len();
        for k in (0..places.len()).rev() {
            let Some(below) = places.get(k).filter(|p| p.iter().any(|o| patch.meets(o))) else { continue };
            let between = places.get(k + 1..at).unwrap_or_default();
            let crossed = |group: &[&Patch]| group.iter().any(|s| between.iter().flatten().any(|o| s.crosses(o)));
            if !crossed(&group) {
                at = k;
            } else if crossed(below) {
                continue;
            }
            if let Some(joined) = places.get_mut(k) {
                group.append(joined);
            }
        }
        match places.get_mut(at) {
            Some(place) => *place = group,
            None => places.push(group),
        }
    }
    let one = |group: Vec<&Patch>| {
        let first = group.first()?;
        if group.len() == 1 {
            return Some(Piece { color: first.piece.color, ink: first.piece.ink.clone() });
        }
        let grown: Vec<Polygon> = group.iter().flat_map(|s| s.grown.iter().cloned()).collect();
        let area = simplified(poly::offset(&poly::union(&grown), -SEAM));
        Some(Piece { color: first.piece.color, ink: Cut::Area(area) })
    };
    places.into_iter().filter_map(one).collect()
}

/// What is sewn above a piece, or where that is two layers.
struct Layer {
    color: Rgb,
    bbox: BBox,
    area: Vec<Polygon>,
}

impl Layer {
    fn new(color: Rgb, area: Vec<Polygon>) -> Layer {
        Layer { color, bbox: area.iter().fold(BBox::EMPTY, |b, p| b.union(p.bbox())), area }
    }
}

/// Keeps thread from piling up where many pieces lie on each other. From each piece it takes what
/// the same thread covers from above, and what two or more pieces above cover but for a narrower
/// margin beside what shows: one of the two always runs on over the cut, so no fabric shows there.
fn thin_out(pieces: Vec<Piece>) -> Vec<Piece> {
    if pieces.len() > MAX_JOINED {
        return pieces;
    }
    let (mut above, mut twice): (Vec<Layer>, Vec<Layer>) = (Vec::new(), Vec::new());
    let mut kept = Vec::with_capacity(pieces.len());
    for piece in pieces.into_iter().rev() {
        let color = piece.color;
        let whole = Layer::new(color, footprint(&piece.ink));
        let near = |layers: &[Layer], same: bool| -> Vec<Polygon> {
            let on = layers.iter().filter(|l| (!same || l.color == color) && l.bbox.intersects(&whole.bbox));
            on.flat_map(|l| l.area.iter().cloned()).collect()
        };
        let over = near(&above, false);
        let mut hidden = poly::offset(&poly::union(&near(&above, true)), -SAME_UNDERLAP);
        hidden.extend(near(&twice, false));
        let parts = if hidden.is_empty() { vec![piece] } else { unpiled(piece, &over, &hidden) };
        for piece in parts.into_iter().rev() {
            let foot = footprint(&piece.ink);
            let both = poly::intersection(&foot, &over);
            if !both.is_empty() {
                twice.push(Layer::new(color, both));
            }
            above.push(Layer::new(color, foot));
            kept.push(piece);
        }
    }
    kept.reverse();
    kept
}

/// What of `piece` is sewn under `over`, less what is `hidden` well enough without it.
fn unpiled(piece: Piece, over: &[Polygon], hidden: &[Polygon]) -> Vec<Piece> {
    let color = piece.color;
    match piece.ink {
        Cut::Area(polys) => {
            let shows = poly::offset(&poly::difference(&polys, over), -SLIVER / 2.0);
            let margin = poly::intersection(&polys, &poly::offset_round(&shows, PILED_UNDERLAP + SLIVER / 2.0));
            // No strips too thin to be of use under other art.
            let mut left = poly::offset(&poly::offset(&poly::difference(&polys, hidden), -STRIP / 2.0), STRIP / 2.0);
            left.extend(margin);
            let mut left = poly::union(&left);
            left.retain(|p| poly::intersection(std::slice::from_ref(p), &shows).iter().map(Polygon::area).sum::<f64>() > SPECK / 2.0);
            if left.is_empty() { Vec::new() } else { vec![Piece { color, ink: Cut::Area(simplified(left)) }] }
        }
        Cut::Line { points, closed, width } => clip_line(points, closed, &poly::union(hidden), false)
            .into_iter()
            .map(|(points, closed)| Piece { color, ink: Cut::Line { points, closed, width } })
            .collect(),
    }
}

/// What a piece covers.
fn footprint(ink: &Cut) -> Vec<Polygon> {
    match ink {
        Cut::Area(polys) => polys.clone(),
        Cut::Line { points, closed, width } => poly::stroke(&[(points.clone(), *closed)], width.max(0.4)),
    }
}

/// The design's objects, each with its stitch type, in the pieces' order.
fn stitch_types(pieces: Vec<Piece>, opts: &Options, warnings: &mut Vec<String>) -> Result<Design, String> {
    let mut design = Design { name: opts.name.clone(), palette: Vec::new(), fabric: opts.fabric.name.clone(), ..Design::new() };
    let (mut specks, mut thin) = (0usize, 0usize);
    for piece in pieces {
        let color = match design.palette.iter().position(|t| t.color == piece.color) {
            Some(i) => i,
            None => {
                design.palette.push(Thread::new(piece.color, generic_name(piece.color)));
                design.palette.len() - 1
            }
        };
        match piece.ink {
            Cut::Area(polys) => {
                for region in polys {
                    if region.area() < SPECK {
                        specks += 1;
                        continue;
                    }
                    let thickness = region.thickness();
                    let (regions, thickness) = if thickness < TOO_THIN {
                        thin += 1;
                        (poly::offset_round(std::slice::from_ref(&region), (WIDENED - thickness) / 2.0), WIDENED)
                    } else {
                        (vec![region], thickness)
                    };
                    for region in regions {
                        if thickness <= MAX_SATIN {
                            for column in poly::split_holes(&region).iter().flat_map(poly::split_branches).filter(|p| p.area() >= SPECK / 3.0) {
                                design.add(satin_area(&column, &opts.fabric), color);
                            }
                        } else {
                            design.add(filled_area(&region, &opts.fabric), color);
                        }
                    }
                }
            }
            Cut::Line { points, closed, width } => {
                let length = polyline::length(&points);
                if length < SHORT {
                    specks += 1;
                    continue;
                }
                design.add(line(&points, closed, width, &opts.fabric), color);
            }
        }
        if design.objects.len() > MAX_SHAPES {
            return Err(format!("the art makes more than {MAX_SHAPES} stitched shapes: too many to sew"));
        }
    }
    if specks > 0 {
        warnings.push(format!("{specks} {} too small to sew {} left out", plural(specks, "detail"), if specks == 1 { "was" } else { "were" }));
    }
    if thin > 0 {
        warnings.push(format!("{thin} {} thinner than {TOO_THIN} mm {} widened", plural(thin, "detail"), if thin == 1 { "was" } else { "were" }));
    }
    Ok(design)
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 { word.to_string() } else { format!("{word}s") }
}

fn satin_params(f: &Fabric) -> SatinParams {
    let mut p = SatinParams { spacing: f.satin_spacing, pull_comp: f.pull_comp, push_comp: f.push_comp, ..SatinParams::default() };
    f.satin_underlay.apply(&mut p.underlay);
    p
}

/// Satin across `region`, turning along it.
fn satin_area(region: &Polygon, f: &Fabric) -> ObjectKind {
    let column = satin_params(f);
    let mut params = FillParams { spacing: f.satin_spacing, pull_comp: f.pull_comp, split_length: column.split_length, ..FillParams::satin() };
    params.satin_column = Some(column);
    let guides = turned(region, true);
    if guides.is_empty() {
        params.angle = auto_fill_angle(region, params.spacing.max(0.8));
    }
    ObjectKind::Fill(FillObject { guides, ..FillObject::new(Shape::from_polygon(region), params) })
}

/// Rows of stitches over `region`: straight ones, turning only along a long thin shape.
fn filled_area(region: &Polygon, f: &Fabric) -> ObjectKind {
    let mut params = FillParams {
        kind: FillKind::Tatami,
        spacing: f.fill_spacing,
        stitch_length: f.fill_stitch_length,
        pull_comp: f.pull_comp,
        push_comp: f.push_comp,
        ..FillParams::default()
    };
    params.underlay.tatami = f.fill_underlay;
    params.underlay.edge_run = f.fill_edge_run;
    params.underlay.spacing = f.underlay_spacing;
    let guides = turned(region, false);
    if guides.is_empty() {
        params.angle = auto_fill_angle(region, params.spacing.max(0.8));
    }
    ObjectKind::Fill(FillObject { guides, ..FillObject::new(Shape::from_polygon(region), params) })
}

/// The directions stitches turn through along `region`; none for one with holes, or (rows) one
/// that isn't long and thin.
fn turned(region: &Polygon, satin: bool) -> Vec<Guide> {
    if !region.holes.is_empty() {
        return Vec::new();
    }
    let (area, half) = (region.area(), region.perimeter() / 2.0);
    // (half perimeter)² / area: 4 for a square, about 7 for a 5:1 bar.
    if !satin && (area <= 1e-9 || half * half / area <= 6.5) {
        return Vec::new();
    }
    auto_guides(&region.outer).unwrap_or_default()
}

/// A line by its width: satin, a triple run or a single run.
fn line(points: &[Point], closed: bool, width: f64, f: &Fabric) -> ObjectKind {
    if width >= SATIN_LINE {
        let params = satin_params(f);
        let profile = crate::brush::WidthProfile::Constant;
        if let Some(column) = crate::satin_line::satin_line(points, closed, width, &profile, 0.6, params.corners) {
            return ObjectKind::Satin(SatinObject { column, params });
        }
    }
    let kind = if width >= TRIPLE_RUN { RunKind::Triple } else { RunKind::Single };
    ObjectKind::Run(RunObject { path: Contour::from_points(points, closed), params: RunParams { kind, ..RunParams::default() } })
}

/// Puts the objects in an order with few thread changes and little travel.
fn order(design: &mut Design, warnings: &mut Vec<String>) {
    if design.objects.len() > MAX_SORTED {
        warnings.push(format!("the design has more than {MAX_SORTED} shapes: they are sewn in paint order, with more thread changes"));
        return;
    }
    let items: Vec<Item> = design.objects.iter().map(|o| Item { color: o.color, area: engine::object_polygons(o), bbox: o.bbox() }).collect();
    if items.is_empty() {
        return;
    }
    let mut held: Vec<_> = std::mem::take(&mut design.objects).into_iter().map(Some).collect();
    design.objects = sequence(&items, None).into_iter().filter_map(|i| held.get_mut(i).and_then(Option::take)).collect();
}

#[cfg(test)]
mod tests;
