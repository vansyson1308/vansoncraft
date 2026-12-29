//! Embroidery export: the visible art over a region as a stitch design, for embroidery machines.
//!
//! The document is walked as for a plot ([`crate::hpgl::write`]): hidden and non-printing layers,
//! hidden objects, objects at 0% opacity, template layers, guides and placed images are left out,
//! clipping masks cut what they clip, type is its glyph outlines, symbols, blends, envelopes and
//! repeats their art, and the art is cut at the region's edges. Each visible fill and stroke then
//! becomes stitches ([`vansoncraft_stitch::digitize`]): one thread color each, a gradient the
//! average of its stops, at its size on the artboard or scaled to a width in millimeters.
//!
//! Files are written by [`Embroidery::file`]: DST, PES, JEF, EXP, VP3 and XXX.

use std::collections::HashMap;
use std::sync::Arc;

use vansoncraft_doc::Document;
use vansoncraft_geom::{FillRule, Rect};
use vansoncraft_stitch::digitize::{Art, Ink, Options, Rings, digitize};
use vansoncraft_stitch::{Cmd, Point, Rgb};

pub use vansoncraft_stitch::digitize::MAX_THREADS;
pub use vansoncraft_stitch::fabrics::{Fabric, fabrics};
pub use vansoncraft_stitch::formats::Format;

use crate::hpgl::write::painted::{Filled, Mark, Painted, painted};
use crate::hpgl::write::{IMAGES, TEXT_OUTLINES};

const MM_PER_PT: f64 = 25.4 / 72.0;
/// How far a flattened curve may lie from the curve, sewn millimeters.
const TOLERANCE_MM: f64 = 0.03;
/// The narrowest and widest design a width may ask for, mm.
pub const WIDTH_RANGE: std::ops::RangeInclusive<f64> = 5.0..=1000.0;

/// The materials by id, with the names of their presets ([`fabrics`]).
pub const FABRICS: [(&str, &str); 9] = [
    ("woven", "Woven (twill, poplin)"),
    ("pique", "Pique knit (polo shirt)"),
    ("jersey", "Jersey knit (T-shirt)"),
    ("fleece", "Fleece / sweatshirt"),
    ("towel", "Towel / terry"),
    ("denim", "Denim / canvas"),
    ("leather", "Leather / vinyl"),
    ("cap", "Structured cap"),
    ("silk", "Silk / lightweight"),
];

const NO_IMAGES: &str = "placed images are left out: trace them to sew them";

/// The embroidery export settings.
#[derive(Clone, Debug)]
pub struct EmbroideryOptions {
    /// The area sewn (document space): the art is cut at its edges.
    pub region: Rect,
    /// The width of the sewn art, mm ([`WIDTH_RANGE`]); `None`: its size in the document.
    pub width: Option<f64>,
    /// The material's densities, underlay and pull compensation ([`fabrics`]).
    pub fabric: Fabric,
    /// The fabric's own color: art in it isn't sewn, and leaves the fabric bare.
    pub fabric_color: Option<[u8; 3]>,
    /// The most threads used (at least 1).
    pub max_threads: usize,
    /// The label files store.
    pub name: String,
}

impl Default for EmbroideryOptions {
    fn default() -> Self {
        let o = Options::default();
        Self { region: Rect::ZERO, width: None, fabric: o.fabric, fabric_color: None, max_threads: o.max_threads, name: String::new() }
    }
}

/// One thread's stitches, for a picture of the design: polylines in document space.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadLines {
    pub rgb: [u8; 3],
    pub lines: Vec<Vec<vansoncraft_geom::Point>>,
}

/// A stitched design.
#[derive(Clone, Debug)]
pub struct Embroidery {
    pattern: vansoncraft_stitch::Pattern,
    /// Millimeters per document point.
    scale: f64,
    pub stitches: usize,
    /// The thread colors, in sewing order (one sewn twice counts twice).
    pub threads: Vec<[u8; 3]>,
    pub trims: usize,
    pub width_mm: f64,
    pub height_mm: f64,
    /// Estimated sewing time, seconds.
    pub seconds: f64,
    /// Top thread used, meters.
    pub thread_m: f64,
    /// What was approximated or left out.
    pub warnings: Vec<String>,
}

/// Turn the visible art of `doc` over `opts.region` into stitches.
pub fn stitch(doc: &Document, opts: &EmbroideryOptions) -> Result<Embroidery, String> {
    let r = opts.region.abs();
    if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) || r.width() <= 0.0 || r.height() <= 0.0 {
        return Err("the export region is empty".into());
    }
    if let Some(w) = opts.width
        && !WIDTH_RANGE.contains(&w)
    {
        return Err(format!("the width must be from {} to {} mm", WIDTH_RANGE.start(), WIDTH_RANGE.end()));
    }
    let mut scale = MM_PER_PT;
    let (mut marks, mut left_out) = painted(doc, r, TOLERANCE_MM / scale);
    if let Some(w) = opts.width {
        let art = bounds(&marks, r).filter(|b| b.width() > 0.0).ok_or("there is no visible art to sew")?;
        scale = w / art.width();
        // Curves flattened for a smaller size would show their corners.
        if scale > MM_PER_PT * 1.5 {
            (marks, left_out) = painted(doc, r, TOLERANCE_MM / scale);
        }
    }
    let mut rings: HashMap<*const Filled, Arc<Rings>> = HashMap::new();
    let place = |p: &vansoncraft_geom::Point| Point::new(p.x * scale, p.y * scale);
    let filled = |f: &Filled| Rings { rings: f.0.iter().map(|r| r.iter().map(place).collect()).collect(), even_odd: f.1 == FillRule::EvenOdd };
    let art: Vec<Art> = marks
        .iter()
        .map(|m| Art {
            color: rgb(m.rgb),
            ink: match &m.mark {
                Mark::Area(f) => Ink::Area(filled(f)),
                Mark::Line { points, closed, width } => {
                    Ink::Line { points: points.iter().map(place).collect(), closed: *closed, width: width * scale }
                }
            },
            clips: m.clips.iter().map(|c| rings.entry(Arc::as_ptr(c)).or_insert_with(|| Arc::new(filled(c))).clone()).collect(),
        })
        .collect();
    let mut warnings: Vec<String> =
        left_out.into_iter().filter(|w| w != TEXT_OUTLINES).map(|w| if w == IMAGES { NO_IMAGES.to_string() } else { w }).collect();
    let sewn = digitize(
        &art,
        &Options { name: opts.name.clone(), fabric: opts.fabric.clone(), bare: opts.fabric_color.map(rgb), max_threads: opts.max_threads },
    )?;
    warnings.extend(sewn.warnings);
    Ok(Embroidery {
        scale,
        stitches: sewn.stats.stitches,
        threads: sewn.pattern.threads.iter().map(|t| [t.color.r, t.color.g, t.color.b]).collect(),
        trims: sewn.stats.trims,
        width_mm: sewn.stats.width_mm,
        height_mm: sewn.stats.height_mm,
        seconds: sewn.stats.seconds,
        thread_m: sewn.stats.thread_m,
        warnings,
        pattern: sewn.pattern,
    })
}

/// A material's preset by its id in [`FABRICS`], any case.
pub fn fabric(id: &str) -> Option<Fabric> {
    let (_, name) = FABRICS.iter().find(|(f, _)| f.eq_ignore_ascii_case(id.trim()))?;
    fabrics().into_iter().find(|f| f.name == *name)
}

impl Embroidery {
    /// Sewn millimeters per document point.
    pub fn mm_per_point(&self) -> f64 {
        self.scale
    }

    /// The design as a machine file.
    pub fn file(&self, format: Format) -> Result<Vec<u8>, String> {
        vansoncraft_stitch::formats::write(format, &self.pattern, &Default::default()).map_err(|e| format!("{format}: {e}"))
    }

    /// The stitches where they lie on the art, thread by thread in sewing order.
    pub fn lines(&self) -> Vec<ThreadLines> {
        let at = |p: Point| vansoncraft_geom::Point::new(p.x / self.scale, p.y / self.scale);
        let mut out: Vec<ThreadLines> = self.threads.iter().map(|rgb| ThreadLines { rgb: *rgb, lines: vec![] }).collect();
        let (mut block, mut down) = (0, false);
        for s in &self.pattern.stitches {
            match s.cmd {
                Cmd::Stitch => {
                    let Some(t) = out.get_mut(block) else { break };
                    match t.lines.last_mut() {
                        Some(l) if down => l.push(at(s.pos())),
                        _ => t.lines.push(vec![at(s.pos())]),
                    }
                    down = true;
                }
                Cmd::ColorChange => (block, down) = (block + 1, false),
                _ => down = false,
            }
        }
        for t in &mut out {
            t.lines.retain(|l| l.len() >= 2);
        }
        out
    }

    /// The design in a line: its stitches, threads, size and sewing time.
    pub fn summary(&self) -> String {
        let colors: std::collections::HashSet<&[u8; 3]> = self.threads.iter().collect();
        let minutes = (self.seconds / 60.0).ceil().max(1.0);
        format!(
            "{} stitches, {} thread {}, {} {}, {:.1} x {:.1} mm, about {minutes:.0} min of sewing",
            self.stitches,
            colors.len(),
            if colors.len() == 1 { "color" } else { "colors" },
            self.threads.len().saturating_sub(1),
            if self.threads.len() == 2 { "color change" } else { "color changes" },
            self.width_mm,
            self.height_mm
        )
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Rgb {
    Rgb::new(r, g, b)
}

/// The box round what `marks` cover inside `region`, lines at their width.
fn bounds(marks: &[Painted], region: Rect) -> Option<Rect> {
    marks
        .iter()
        .filter_map(|m| {
            let (points, grow): (Vec<_>, f64) = match &m.mark {
                Mark::Area((rings, _)) => (rings.iter().flatten().collect(), 0.0),
                Mark::Line { points, width, .. } => (points.iter().collect(), width / 2.0),
            };
            let first = **points.first()?;
            let b = points.iter().fold(Rect::from_points(first, first), |b, p| b.union_pt(**p)).inflate(grow, grow);
            // Cut by the boxes of its clips: close enough to size the design by.
            let b = m.clips.iter().fold(b, |b, c| {
                let mut p = c.0.iter().flatten();
                p.next().map_or(b, |f| b.intersect(p.fold(Rect::from_points(*f, *f), |b, p| b.union_pt(*p))))
            });
            let b = b.intersect(region);
            (b.width() > 0.0 || b.height() > 0.0).then_some(b)
        })
        .reduce(|a, b| a.union(b))
}

#[cfg(test)]
mod tests;
