//! Pictures of a scene: its stages, side-by-side sheets, and the renders a critique measures.

use serde_json::{Value, json};
use vansoncraft_art::compile::{Drawn, View, compile};
use vansoncraft_art::critic::{self, Picture, Review};
use vansoncraft_art::scene::Scene;
use vansoncraft_art::stage::{self, STAGES, Stage};
use vansoncraft_doc::Document;
use vansoncraft_geom::{Affine, Rect, Shape as _};
use vansoncraft_render::Rendered;
use vansoncraft_render::encode::{RasterExportOptions, RasterFormat};

use super::{bad, kept, name_of, no};
use crate::cmd::str_param;
use crate::cmd::study::whole;
use crate::{EngineError, Result, Session};

/// The side a picture sent back is fitted to, unless asked for otherwise.
pub(super) const REPLY: f64 = 720.0;
/// The side a critique measures at.
const MEASURE: f64 = 420.0;
const GAP: usize = 10;

/// A picture in RGBA, opaque.
pub(super) struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Image {
    fn new(w: usize, h: usize, [r, g, b]: [u8; 3]) -> Self {
        Self { w, h, px: [r, g, b, 255].repeat(w * h) }
    }
    pub fn base64(self) -> Result<String> {
        let (width, height) = (u32::try_from(self.w).unwrap_or(0), u32::try_from(self.h).unwrap_or(0));
        let png = Rendered { width, height, pixels: self.px }.to_png().map_err(EngineError::Other)?;
        Ok(vansoncraft_format::base64_encode(&png))
    }
    fn paste(&mut self, i: &Image, x: usize, y: usize) {
        for (row, line) in i.px.chunks_exact(i.w.max(1) * 4).enumerate() {
            let from = ((y + row) * self.w + x) * 4;
            if let Some(to) = self.px.get_mut(from..from + line.len()) {
                to.copy_from_slice(line);
            }
        }
    }
    /// `n` dots in a row: which one this is, without needing a font.
    fn dots(&mut self, n: usize, x: usize, y: usize) {
        for k in 0..n {
            for dy in 0..7 {
                for dx in 0..7 {
                    let at = ((y + dy) * self.w + x + k * 11 + dx) * 4;
                    let round = (dx as i32 - 3).pow(2) + (dy as i32 - 3).pow(2) <= 10;
                    if let Some(p) = self.px.get_mut(at..at + 3).filter(|_| round) {
                        p.copy_from_slice(&[40, 40, 44]);
                    }
                }
            }
        }
    }
    /// L* as grey, in three steps when `steps`.
    fn grey(mut self, steps: bool) -> Self {
        for p in self.px.chunks_exact_mut(4) {
            if let [r, g, b, _] = p {
                let lin = |v: u8| (f64::from(v) / 255.0).powf(2.2);
                let y = 0.2126 * lin(*r) + 0.7152 * lin(*g) + 0.0722 * lin(*b);
                let l = if y > 0.008_856 { 116.0 * y.cbrt() - 16.0 } else { 903.3 * y };
                let l = match steps {
                    true if l < 36.0 => 18.0,
                    true if l < 66.0 => 52.0,
                    true => 88.0,
                    false => l,
                };
                let f = (l + 16.0) / 116.0;
                let v = (f.powi(3).max(0.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
                (*r, *g, *b) = (v, v, v);
            }
        }
        self
    }
}

/// `region` of a document on white, its longer side `side` pixels.
pub(super) fn shot(d: &Document, region: Rect, side: f64) -> Result<Image> {
    let scale = side / region.width().max(region.height()).max(1.0);
    let (w, h) = vansoncraft_render::raster_size(region, scale).map_err(EngineError::Other)?;
    let opts = RasterExportOptions { background: Some([255; 3]), ..Default::default() }.render_options(RasterFormat::Png);
    let (full, _) = crate::cmd::place::document::full_documents(d);
    let view = Affine::scale(scale) * Affine::translate((-region.x0, -region.y0));
    let img = vansoncraft_render::Renderer::new().render(&full, w, h, view, &opts);
    vansoncraft_doc::cancel::check()?;
    Ok(Image { w: img.width as usize, h: img.height as usize, px: img.to_straight() })
}

/// Pictures side by side in rows of `cols`, each with its number in dots when `numbered`.
pub(super) fn sheet(all: &[Image], cols: usize, numbered: bool) -> Image {
    let cols = cols.max(1);
    let top = if numbered { 16 } else { 0 };
    let row_h: Vec<usize> = all.chunks(cols).map(|r| r.iter().map(|i| i.h).max().unwrap_or(0) + top).collect();
    let w = all.chunks(cols).map(|r| r.iter().map(|i| i.w + GAP).sum::<usize>()).max().unwrap_or(0) + GAP;
    let h = row_h.iter().map(|h| h + GAP).sum::<usize>() + GAP;
    let mut out = Image::new(w, h, [246, 245, 242]);
    let mut y = GAP;
    for (r, row) in all.chunks(cols).enumerate() {
        let mut x = GAP;
        for (c, i) in row.iter().enumerate() {
            if numbered {
                out.dots(r * cols + c + 1, x, y);
            }
            out.paste(i, x, y + top);
            x += i.w + GAP;
        }
        y += row_h.get(r).copied().unwrap_or(0) + GAP;
    }
    out
}

/// How many pictures of a shape go side by side so that the sheet is not a ribbon.
pub(super) fn columns(n: usize, wide: f64) -> usize {
    (1..=n.max(1)).min_by(|a, b| off(n, *a, wide).total_cmp(&off(n, *b, wide))).unwrap_or(1)
}
fn off(n: usize, cols: usize, wide: f64) -> f64 {
    let rows = n.div_ceil(cols);
    ((cols as f64 * wide / rows as f64) / 1.35).ln().abs() + (rows * cols - n) as f64 * 0.08
}

/// The scene drawn at the page's own origin.
pub(super) fn drawn(scene: &Scene, view: Option<View>) -> std::result::Result<Drawn, vansoncraft_art::Error> {
    let mut s = scene.clone();
    s.at = (0.0, 0.0);
    compile(&s, view)
}

pub(super) fn page(scene: &Scene) -> Rect {
    Rect::new(scene.at.0, scene.at.1, scene.at.0 + scene.width, scene.at.1 + scene.height)
}

/// What a stage shows, as a picture of a scene that need not be in a document. `doc`: the
/// document to show for the finished stages, so that they include what was done by hand.
pub(super) fn at_stage(scene: &Scene, d: &Drawn, doc: Option<&Document>, word: &str, region: Rect, side: f64) -> Result<Image> {
    let whole = matches!(word, "color" | "gray" | "values");
    if let Some(doc) = doc.filter(|_| whole) {
        let i = shot(doc, region + vansoncraft_geom::Vec2::new(scene.at.0, scene.at.1), side)?;
        return Ok(if word == "color" { i } else { i.grey(word == "values") });
    }
    let s = STAGES.iter().find(|q| q.0 == word).map_or(Stage::Whole, |q| q.1);
    let i = shot(&stage::document(scene, d, s), region, side)?;
    Ok(if matches!(word, "gray" | "values") { i.grey(word == "values") } else { i })
}

/// The scene looked over as it stands in the document.
pub(super) fn review(doc: &Document, scene: &Scene, d: &Drawn) -> Result<Review> {
    let (mask, keys) = stage::who_is_where(scene, d);
    let whole = Rect::new(0.0, 0.0, scene.width, scene.height);
    let (a, b) = (shot(doc, page(scene), MEASURE)?, shot(&mask, whole, MEASURE)?);
    let p = |i: &Image| -> (usize, usize) { (i.w, i.h) };
    let ((w, h), (mw, mh)) = (p(&a), p(&b));
    Ok(critic::review(scene, d, &Picture { width: w, height: h, rgba: &a.px }, &Picture { width: mw, height: mh, rgba: &b.px }, &keys))
}

/// Everything a stage can be, with what to ask of it.
pub(super) const WORDS: &[(&str, &str)] = &[
    ("gesture", "do the lines of action alone say what is happening?"),
    ("silhouette", "in one dark tone, is it still clear who and what?"),
    ("construction", "do axes, ellipses, joints and solids stand and connect?"),
    ("shapes", "do the main flat shapes already work, before shade and detail?"),
    ("values", "do three tones hold the picture together, with the subject on an edge between two?"),
    ("gray", "does it still read without colour?"),
    ("color", "what is seen first, and what is it doing?"),
];

/// `art.look`.
pub(super) fn look(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.look";
    let name = name_of(p, C)?;
    let word = str_param(p, "stage").unwrap_or("color");
    let asks = match word {
        "sheet" => "left to right, top to bottom: gesture, silhouette, construction, shapes, values, color. Where does it first go wrong?",
        w => WORDS
            .iter()
            .find(|q| q.0 == w)
            .map(|q| q.1)
            .ok_or_else(|| bad(C, format!("`stage` must be one of {}, sheet", WORDS.iter().map(|q| q.0).collect::<Vec<_>>().join(", "))))?,
    };
    let side = whole(p, "maxSide", 900, 64, 2400, C)? as f64;
    let doc = s.doc()?.doc.clone();
    let (k, scene) = kept(&doc, &name, C)?;
    let d = drawn(&scene, k.view).map_err(no(C))?;
    let all = Rect::new(0.0, 0.0, scene.width, scene.height);
    let region = match str_param(p, "of") {
        None => all,
        Some(id) => close_up(&scene, &d, id).ok_or_else(|| {
            bad(
                C,
                format!(
                    "nothing called `{id}` is drawn: the scene has {}",
                    scene.things.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ")
                ),
            )
        })?,
    };
    let img = if word == "sheet" {
        let each: Vec<&str> = WORDS.iter().map(|q| q.0).filter(|w| *w != "gray").collect();
        let cols = columns(each.len(), region.width() / region.height().max(1.0));
        let one = side / each.len().div_ceil(cols).max(cols) as f64 * if cols > 1 { 1.0 } else { 0.9 };
        let shots: Vec<Image> = each.iter().map(|w| at_stage(&scene, &d, Some(&doc), w, region, one.max(64.0))).collect::<Result<_>>()?;
        sheet(&shots, cols, false)
    } else {
        at_stage(&scene, &d, Some(&doc), word, region, side)?
    };
    let (w, h) = (img.w, img.h);
    Ok(json!({"stage": word, "asks": asks, "width": w, "height": h, "pngBase64": img.base64()?}))
}

/// One thing with some room round it, inside the page.
fn close_up(scene: &Scene, d: &Drawn, id: &str) -> Option<Rect> {
    let t = scene.named(id)?;
    let b = d
        .units
        .iter()
        .filter(|u| u.thing() == t.id && !matches!(u.plane, vansoncraft_art::paint::Plane::Shadows))
        .flat_map(|u| &u.pieces)
        .filter(|p| !p.path.is_empty())
        .map(|p| p.path.to_bezpath().bounding_box())
        .reduce(|a, b| a.union(b))?;
    let room = b.width().max(b.height()) * 0.12 + 4.0;
    let b = b.inflate(room, room).intersect(Rect::new(0.0, 0.0, scene.width, scene.height));
    (b.width() > 1.0 && b.height() > 1.0).then_some(b)
}
