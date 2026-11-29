//! `artboard.preset` and `artboard.presets`: artboards of the sizes agents ask for most, so a logo,
//! an icon, a social post, a page or a business card starts on an artboard of the right size
//! without the numbers being worked out each time.
//!
//! Sizes are in points (1 mm = 72/25.4 pt). The paper sizes are ISO 216's (A4 210 × 297 mm, A3
//! 297 × 420 mm), portrait; the screen sizes are pixels at 72 ppi, one point a pixel. A business
//! card is 90 × 54 mm with a 3 mm bleed. Bleed is one setting of the whole document (Document
//! Setup, `document.setup {bleed}`, [`vansoncraft_doc::setup::DocSetup::bleed`]), not of one
//! artboard: the business card sets it when the document has none and keeps a bleed already set,
//! which other artboards may rely on.

use serde_json::{Value, json};
use vansoncraft_doc::Artboard;
use vansoncraft_geom::Rect;

use super::super::{CommandSpec, Result, Session, always, bad, cmd, has_doc, number_or, text_param, unique_name};

/// Points in a millimetre.
const MM: f64 = 72.0 / 25.4;

/// How far a new artboard lies right of the last one when `x` and `y` are left out, as
/// `artboard.new` puts one.
const GAP: f64 = 20.0;

/// One artboard preset.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Preset {
    /// The id `artboard.preset` takes.
    pub id: &'static str,
    /// The new artboard's name, unless one is given.
    pub name: &'static str,
    /// Width and height in points.
    pub width: f64,
    pub height: f64,
    /// The size in millimetres, for print sizes.
    pub mm: Option<[f64; 2]>,
    /// The bleed it gives a document that has none, in points on every side (0: none).
    pub bleed: f64,
    /// What it is for.
    pub use_for: &'static str,
}

const fn screen(id: &'static str, name: &'static str, width: f64, height: f64, use_for: &'static str) -> Preset {
    Preset { id, name, width, height, mm: None, bleed: 0.0, use_for }
}

/// The presets, in the order `artboard.presets` lists them.
pub(crate) const PRESETS: [Preset; 9] = [
    screen("logo", "Logo", 500.0, 500.0, "a logo or mark, on a square"),
    screen("icon", "Icon", 1024.0, 1024.0, "an app icon: 1024 × 1024 px"),
    screen("favicon", "Favicon", 32.0, 32.0, "a site icon: 32 × 32 px"),
    screen("social-square", "Social Square", 1080.0, 1080.0, "a square social post: 1080 × 1080 px"),
    screen("social-story", "Social Story", 1080.0, 1920.0, "a full-screen story, 9:16: 1080 × 1920 px"),
    screen("social-landscape", "Social Landscape", 1200.0, 630.0, "a link preview or landscape post: 1200 × 630 px"),
    Preset { id: "A4", name: "A4", width: 210.0 * MM, height: 297.0 * MM, mm: Some([210.0, 297.0]), bleed: 0.0, use_for: "an ISO A4 page, portrait" },
    Preset { id: "A3", name: "A3", width: 297.0 * MM, height: 420.0 * MM, mm: Some([297.0, 420.0]), bleed: 0.0, use_for: "an ISO A3 page, portrait" },
    Preset {
        id: "business-card",
        name: "Business Card",
        width: 90.0 * MM,
        height: 54.0 * MM,
        mm: Some([90.0, 54.0]),
        bleed: 3.0 * MM,
        use_for: "a 90 × 54 mm business card with a 3 mm bleed",
    },
];

/// A preset id as `artboard.preset` compares it: in lower case, without `-`, `_` or spaces, so
/// `"A4"`, `"a4"`, `"business-card"` and `"businessCard"` are found.
fn folded(id: &str) -> String {
    id.chars().filter(|c| !matches!(c, '-' | '_' | ' ')).flat_map(char::to_lowercase).collect()
}

/// The preset `id` names ([`folded`]).
pub(crate) fn find_preset(id: &str) -> Option<&'static Preset> {
    let id = folded(id);
    PRESETS.iter().find(|p| folded(p.id) == id)
}

/// The preset ids, for messages.
fn preset_ids() -> String {
    PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "artboard.preset",
            "New Artboard from Preset",
            [],
            None,
            "{preset: logo|icon|favicon|social-square|social-story|social-landscape|A4|A3|business-card (any case; artboard.presets lists their sizes), x?, y? (pt: its top-left corner; default 20 pt right of the last artboard, level with its top, where artboard.new puts one), name? (default the preset's name, numbered when an artboard has it: \"Logo\", \"Logo 2\"…)} a new artboard of the preset's size, in points, in one undo step: logo 500 × 500, icon 1024 × 1024, favicon 32 × 32, social-square 1080 × 1080, social-story 1080 × 1920, social-landscape 1200 × 630, A4 210 × 297 mm (595.28 × 841.89), A3 297 × 420 mm (841.89 × 1190.55), business-card 90 × 54 mm (255.12 × 153.07); business-card also gives the document a bleed of 3 mm (8.5 pt) on every side when it has none: bleed is one setting of the whole document (document.setup), so a bleed already set is kept → {index, preset, name, width, height (pt), bleed?: [top, bottom, left, right] (business-card: the document's bleed after the call, pt), bleedSet?: bool (business-card: whether this call set it)}",
            has_doc,
            preset
        ),
        cmd!(
            query "artboard.presets",
            "Artboard Presets",
            [],
            None,
            "{} the presets artboard.preset takes → {presets: [{id, name, width, height (pt), mm?: [width, height] (print sizes), bleed?: pt (on every side; business-card's, given to a document that has none), use}]}",
            always,
            list
        ),
    ]
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let rows: Vec<Value> = PRESETS
        .iter()
        .map(|p| {
            let mut row = json!({"id": p.id, "name": p.name, "width": p.width, "height": p.height, "use": p.use_for});
            if let Some(mm) = p.mm {
                row["mm"] = json!(mm);
            }
            if p.bleed > 0.0 {
                row["bleed"] = json!(p.bleed);
            }
            row
        })
        .collect();
    Ok(json!({ "presets": rows }))
}

fn preset(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "artboard.preset";
    let id = text_param(p, "preset", C)?.ok_or_else(|| bad(C, format!("missing `preset`: {}", preset_ids())))?;
    let preset = find_preset(id)
        .ok_or_else(|| bad(C, format!("unknown preset `{id}`; the presets are {} (artboard.presets lists their sizes)", preset_ids())))?;
    let given = text_param(p, "name", C)?.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let d = &s.doc()?.doc;
    // Where artboard.new puts one: right of the last artboard, level with its top.
    let (x0, y0) = d.artboards.last().map_or((0.0, 0.0), |a| (a.rect.abs().x1 + GAP, a.rect.abs().y0));
    let (x, y) = (number_or(p, "x", x0, C)?, number_or(p, "y", y0, C)?);
    let rect = Rect::new(x, y, x + preset.width, y + preset.height);
    if ![rect.x0, rect.y0, rect.x1, rect.y1].iter().all(|v| v.is_finite() && v.abs() <= crate::MAX_COORD) {
        return Err(bad(C, format!("the artboard would lie outside the canvas (±{} pt)", crate::MAX_COORD)));
    }
    let (index, name, bleed, set) = s.edit("New Artboard", |d, _| {
        let id = d.next_artboard_id();
        let name = given.unwrap_or_else(|| unique_name(preset.name, |n| d.artboards.iter().any(|a| a.name == n)));
        d.artboards.push(Artboard {
            id,
            name: name.clone(),
            rect,
            locked: false,
            show_center_mark: false,
            show_cross_hairs: false,
            show_video_safe_areas: false,
            video_ruler_pixel_aspect_ratio: 1.0,
            color: None,
            guide_label: None,
        });
        // The document's bleed, for every artboard: set only where there is none yet.
        let set = preset.bleed > 0.0 && d.setup.bleed.iter().all(|b| *b == 0.0);
        if set {
            d.setup.bleed = [preset.bleed; 4];
        }
        Ok((d.artboards.len().saturating_sub(1), name, d.setup.bleed, set))
    })?;
    let mut out = json!({"index": index, "preset": preset.id, "name": name, "width": preset.width, "height": preset.height});
    if preset.bleed > 0.0 {
        out["bleed"] = json!(bleed);
        out["bleedSet"] = json!(set);
    }
    Ok(out)
}
