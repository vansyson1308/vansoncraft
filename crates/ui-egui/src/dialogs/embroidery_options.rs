//! Embroidery Options (Export As → DST, PES, JEF, EXP, VP3 or XXX): the size sewn, the fabric, the
//! color left bare and the most threads, and Stitch Preview, which draws the stitches on a layer
//! of their own and lists the threads in sewing order.
//!
//! Fields: `document.export` params (`format`, `path?`, the artboard choice and the embroidery
//! options). OK remembers the options for next time, the width for this document only (another
//! one's art has another size), and writes the file(s); bad options keep the dialog open.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use vansoncraft_cad::embroidery::{FABRICS, MAX_THREADS, WIDTH_RANGE};
use vansoncraft_doc::Document;
use vansoncraft_engine::cmd::fileio::{self, ArtboardPick, Format};
use vansoncraft_render::encode::{art_bounds, art_bounds_on};

use super::document_setup::{LABEL, choice};
use super::png_options::color_button;
use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{VansoncraftApp, io, widgets};

pub(super) const KIND: &str = "embroideryOptions";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |d| {
        let label = fileio::format(&d.str("format")).map_or(tl!("Embroidery"), |f| f.label);
        crate::i18n::fmt(tl!("{format} Options"), &[("format", label)])
    },
    body,
    confirm,
    ok: Some("Export"),
    min_width: 420.0,
    max_width: Some(460.0),
    inputs: |_| &["path"],
    ..DialogSpec::FORM
};

const WIDTH: &str = "stitchWidth";
const FABRIC_COLOR: &str = "fabricColor";
/// The width of the art in the document, mm (the dialog's own).
const DRAWN: &str = "__drawnWidth";
/// The last Stitch Preview: the params it was made with and its reply or error.
const SEWN: &str = "__sewn";
/// The fields `document.stitchPreview` takes.
const PREVIEWED: [&str; 6] = ["range", "useArtboards", WIDTH, "fabric", FABRIC_COLOR, "maxThreads"];
/// The fields remembered between exports.
const REMEMBERED: [&str; 3] = ["fabric", FABRIC_COLOR, "maxThreads"];

/// Open the options of embroidery format `f` for an export whose params (path, artboard choice,
/// any embroidery option) are `params`, over the options used last.
pub fn open(app: &mut VansoncraftApp, f: &Format, params: &Value) {
    let mut fields = Map::new();
    fields.extend([
        (WIDTH.into(), Value::Null),
        ("fabric".into(), json!(FABRICS[0].0)),
        (FABRIC_COLOR.into(), Value::Null),
        ("maxThreads".into(), json!(MAX_THREADS)),
    ]);
    if let Some(st) = app.session.active() {
        if let Some((_, w)) = app.ui.embroidery_width.filter(|(uid, _)| *uid == st.uid) {
            fields.insert(WIDTH.into(), json!(w));
        }
        fields.insert(DRAWN.into(), json!(drawn_width(&st.doc, params)));
    }
    for given in [&app.ui.embroidery_options, params] {
        if let Some(o) = given.as_object() {
            fields.extend(o.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
    }
    fields.insert("format".into(), json!(f.id));
    app.ui.dialog = Some(Dialog::new(KIND, Value::Object(fields)));
}

/// How wide the art the export sews first is in the document, mm.
fn drawn_width(doc: &Document, params: &Value) -> Option<f64> {
    let art = if params["useArtboards"].as_bool() == Some(true) {
        let picked = ArtboardPick::deserialize(params).ok()?.resolve(doc.artboards.len()).ok()?;
        let board = doc.artboards.get(picked.and_then(|p| p.first().copied()).unwrap_or(0))?.rect;
        art_bounds_on(doc, board)?.intersect(board)
    } else {
        art_bounds(doc)?
    };
    let mm = art.width() * 25.4 / 72.0;
    Some((mm * 10.0).round() / 10.0).filter(|w| WIDTH_RANGE.contains(w))
}

/// A fabric's name in the UI language.
fn fabric_label(id: &str) -> &'static str {
    match id {
        "pique" => tl!("Pique Knit (Polo Shirt)"),
        "jersey" => tl!("Jersey Knit (T-Shirt)"),
        "fleece" => tl!("Fleece (Sweatshirt)"),
        "towel" => tl!("Towel (Terry)"),
        "denim" => tl!("Denim or Canvas"),
        "leather" => tl!("Leather or Vinyl"),
        "cap" => tl!("Structured Cap"),
        "silk" => tl!("Silk (Lightweight)"),
        _ => tl!("Woven (Twill, Poplin)"),
    }
}

fn body(app: &mut VansoncraftApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    width_row(ui, d);
    ui.add_space(4.0);
    let fabrics = FABRICS.map(|(id, _)| (id, fabric_label(id)));
    choice(ui, d, "fabric", tl!("Fabric:"), &fabrics);
    ui.add_space(4.0);
    widgets::label_row(ui, tl!("Fabric Color:"), LABEL, |ui| {
        let bare = d.fields.get(FABRIC_COLOR).is_some_and(|v| !v.is_null());
        if widgets::check(ui, tl!("Leave Art in This Color Unsewn"), bare, true) {
            d.fields.insert(FABRIC_COLOR.into(), if bare { Value::Null } else { json!("#ffffff") });
        } else if bare {
            color_button(ui, d, FABRIC_COLOR);
        }
    });
    ui.add_space(4.0);
    widgets::label_row(ui, tl!("Maximum Threads:"), LABEL, |ui| {
        if let Some(n) = widgets::range_field(ui, "emb-threads", d.f64("maxThreads", MAX_THREADS as f64), 1.0..=64.0, "", 0, 80.0) {
            d.fields.insert("maxThreads".into(), json!(n as u32));
        }
    });
    ui.add_space(10.0);
    if widgets::secondary_button(ui, tl!("Stitch Preview")).clicked() {
        preview(app, d);
    }
    ui.add_space(4.0);
    sewn(ui, d);
    false
}

/// Size: as in the document, or a width in millimeters.
fn width_row(ui: &mut egui::Ui, d: &mut Dialog) {
    widgets::label_row(ui, tl!("Size:"), LABEL, |ui| {
        let width = d.fields.get(WIDTH).and_then(Value::as_f64);
        let shown = width.unwrap_or_else(|| d.f64(DRAWN, 100.0));
        if widgets::radio(ui, tl!("Document Size"), width.is_none(), true) {
            d.fields.insert(WIDTH.into(), Value::Null);
        }
        ui.add_space(8.0);
        if widgets::radio(ui, tl!("Width:"), width.is_some(), true) {
            d.fields.insert(WIDTH.into(), json!(shown));
        }
        ui.add_enabled_ui(width.is_some(), |ui| {
            if let Some(v) = widgets::range_field_named(ui, "emb-width", Some(tl!("Width:")), shown, WIDTH_RANGE, " mm", 1, 80.0) {
                d.fields.insert(WIDTH.into(), json!(v));
            }
        });
    });
}

/// The fields among `keys`, as params.
fn picked(d: &Dialog, keys: &[&str]) -> Value {
    Value::Object(d.fields.iter().filter(|(k, _)| keys.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Draw the stitches the fields give on the preview layer, and keep what they come to.
pub(super) fn preview(app: &mut VansoncraftApp, d: &mut Dialog) {
    let params = picked(d, &PREVIEWED);
    let made = match app.run("document.stitchPreview", params.clone()) {
        Ok(reply) => json!({ "params": params, "reply": reply }),
        Err(e) => json!({ "params": params, "error": e }),
    };
    d.fields.insert(SEWN.into(), made);
}

/// What the last preview came to, while the fields are still those it was made with.
fn sewn(ui: &mut egui::Ui, d: &Dialog) {
    let made = d.fields.get(SEWN).filter(|m| m["params"] == picked(d, &PREVIEWED));
    let Some(made) = made else {
        form::caption(ui, tl!("Draws the stitches on a layer of their own that is not exported, and counts them."));
        return;
    };
    if let Some(e) = made["error"].as_str() {
        form::caption(ui, e);
        return;
    }
    let r = &made["reply"];
    let mm = |k: &str| format!("{:.1}", r[k].as_f64().unwrap_or(0.0));
    let minutes = format!("{:.0}", (r["seconds"].as_f64().unwrap_or(0.0) / 60.0).ceil().max(1.0));
    let (stitches, width, height) = (r["stitches"].to_string(), mm("width"), mm("height"));
    let args = [("stitches", stitches.as_str()), ("width", width.as_str()), ("height", height.as_str()), ("minutes", minutes.as_str())];
    form::caption(ui, &crate::i18n::fmt(tl!("{stitches} stitches, {width} × {height} mm, about {minutes} min of sewing."), &args));
    for w in r["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        form::caption(ui, w);
    }
    let threads: Vec<&str> = r["threads"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    ui.add_space(6.0);
    form::caption(ui, tl!("Threads in sewing order (DST and EXP files hold no colors):"));
    ui.horizontal_wrapped(|ui| {
        for (i, hex) in threads.iter().enumerate() {
            thread(ui, i + 1, hex);
        }
    });
    if widgets::secondary_button(ui, tl!("Copy Thread List")).clicked() {
        ui.ctx().copy_text(thread_list(&threads));
    }
}

/// The threads as text, a numbered line each, for the person at the machine.
pub(super) fn thread_list(threads: &[&str]) -> String {
    threads.iter().enumerate().map(|(i, hex)| format!("{}. {hex}\n", i + 1)).collect()
}

/// A thread's place in the sewing order and its color.
fn thread(ui: &mut egui::Ui, place: usize, hex: &str) {
    let t = Tokens::get(ui.ctx());
    let [r, g, b, _] = vansoncraft_color::Color::from_hex(hex).map_or([128, 128, 128, 255], |c| c.to_rgba8(1.0));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 18.0), egui::Sense::hover());
    let swatch = egui::Rect::from_min_size(egui::pos2(rect.right() - 16.0, rect.top() + 2.0), egui::vec2(14.0, 14.0));
    ui.painter().rect_filled(swatch, 2.0, egui::Color32::from_rgb(r, g, b));
    ui.painter().rect_stroke(swatch, 2.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let at = egui::pos2(swatch.left() - 3.0, rect.center().y);
    ui.painter().text(at, egui::Align2::RIGHT_CENTER, place.to_string(), egui::FontId::proportional(11.0), t.text_dim);
    let name = format!("{place}. {hex}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    resp.on_hover_text(&name);
}

/// Check the options, remember them, and write the file(s).
fn confirm(app: &mut VansoncraftApp, d: &Dialog) -> Result<Value, String> {
    let params = form::params(d);
    fileio::embroidery::check(&params)?;
    app.ui.embroidery_options = picked(d, &REMEMBERED);
    let uid = app.session.active().map(|st| st.uid);
    app.ui.embroidery_width = uid.zip(d.fields.get(WIDTH).and_then(Value::as_f64));
    app.ui.dialog = None;
    let path = d.fields.get("path").and_then(Value::as_str).map(str::to_string);
    io::export(app, Some(&d.str("format")), path, &params)
}
