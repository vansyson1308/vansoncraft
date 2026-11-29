//! `artboard.preset` and `artboard.presets` (PLAN.md, batch C): artboards of common sizes in
//! points, and a business card that gives the document its bleed.

use serde_json::{Value, json};

use crate::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

const MM: f64 = 72.0 / 25.4;

/// The rectangle of artboard `index`, as (x, y, width, height).
fn board(s: &Session, index: &Value) -> (f64, f64, f64, f64) {
    let r = s.doc().unwrap().doc.artboards[index.as_u64().unwrap() as usize].rect;
    (r.x0, r.y0, r.width(), r.height())
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn each_preset_makes_an_artboard_of_its_size() {
    let sizes = [
        ("logo", 500.0, 500.0),
        ("icon", 1024.0, 1024.0),
        ("favicon", 32.0, 32.0),
        ("social-square", 1080.0, 1080.0),
        ("social-story", 1080.0, 1920.0),
        ("social-landscape", 1200.0, 630.0),
        ("A4", 210.0 * MM, 297.0 * MM),
        ("A3", 297.0 * MM, 420.0 * MM),
        ("business-card", 90.0 * MM, 54.0 * MM),
    ];
    let mut s = session();
    for (preset, w, h) in sizes {
        let r = s.execute("artboard.preset", &json!({ "preset": preset })).unwrap();
        let (_, _, width, height) = board(&s, &r["index"]);
        assert!(near(width, w) && near(height, h), "{preset}: {width} × {height}");
        assert_eq!(r["preset"], preset);
        assert!(near(r["width"].as_f64().unwrap(), w) && near(r["height"].as_f64().unwrap(), h), "{r}");
    }
    assert_eq!(s.doc().unwrap().doc.artboards.len(), 1 + sizes.len());
    // 90 × 54 mm is 255.12 × 153.07 pt.
    assert!((90.0 * MM - 255.118).abs() < 1e-3 && (54.0 * MM - 153.071).abs() < 1e-3);
}

#[test]
fn the_list_gives_every_preset_and_its_size() {
    let mut s = Session::new();
    let list = s.execute("artboard.presets", &json!({})).unwrap();
    let rows = list["presets"].as_array().unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["logo", "icon", "favicon", "social-square", "social-story", "social-landscape", "A4", "A3", "business-card"]);
    let card = rows.iter().find(|r| r["id"] == "business-card").unwrap();
    assert_eq!(card["mm"], json!([90.0, 54.0]));
    assert!(near(card["bleed"].as_f64().unwrap(), 3.0 * MM));
    let a4 = rows.iter().find(|r| r["id"] == "A4").unwrap();
    // Exactly 210 × 297 mm, as file.new's A4 page is.
    assert_eq!((a4["width"].as_f64(), a4["height"].as_f64()), (Some(210.0 * MM), Some(297.0 * MM)));
    assert!(a4.get("bleed").is_none());
}

/// Bleed is the document's: the card gives a document without one 3 mm on every side, and keeps
/// a bleed already set.
#[test]
fn a_business_card_sets_the_bleed_only_where_there_is_none() {
    let mut s = session();
    let r = s.execute("artboard.preset", &json!({"preset": "business-card"})).unwrap();
    assert_eq!(r["bleedSet"], true);
    let b = 3.0 * MM;
    assert_eq!(s.doc().unwrap().doc.setup.bleed, [b; 4]);
    assert_eq!(r["bleed"], json!([b, b, b, b]));
    // A second card keeps it.
    let r = s.execute("artboard.preset", &json!({"preset": "business-card"})).unwrap();
    assert_eq!(r["bleedSet"], false);
    // A bleed set before is kept.
    let mut s = session();
    s.execute("document.setup", &json!({"bleed": 5})).unwrap();
    let r = s.execute("artboard.preset", &json!({"preset": "businessCard"})).unwrap();
    assert_eq!(r["bleedSet"], false);
    assert_eq!(s.doc().unwrap().doc.setup.bleed, [5.0; 4]);
    assert_eq!(r["bleed"], json!([5.0, 5.0, 5.0, 5.0]));
    // The other presets leave it alone and don't report it.
    let mut s = session();
    let r = s.execute("artboard.preset", &json!({"preset": "a4"})).unwrap();
    assert!(r.get("bleed").is_none() && r.get("bleedSet").is_none(), "{r}");
    assert_eq!(s.doc().unwrap().doc.setup.bleed, [0.0; 4]);
}

#[test]
fn the_artboard_goes_where_artboard_new_puts_one_or_where_it_is_told() {
    let mut s = session();
    let r = s.execute("artboard.preset", &json!({"preset": "logo"})).unwrap();
    assert_eq!(board(&s, &r["index"]), (820.0, 0.0, 500.0, 500.0));
    assert_eq!(r["name"], "Logo");
    let r = s.execute("artboard.preset", &json!({"preset": "logo", "x": -600, "y": 40})).unwrap();
    assert_eq!(board(&s, &r["index"]), (-600.0, 40.0, 500.0, 500.0));
    assert_eq!(r["name"], "Logo 2", "the default name is numbered");
    let r = s.execute("artboard.preset", &json!({"preset": "favicon", "name": "  Tab icon "})).unwrap();
    assert_eq!(r["name"], "Tab icon");
    assert_eq!(s.doc().unwrap().doc.artboards[r["index"].as_u64().unwrap() as usize].name, "Tab icon");
}

#[test]
fn one_undo_step_adds_the_artboard_and_its_bleed() {
    let mut s = session();
    let steps = s.doc().unwrap().history.undo.len();
    s.execute("artboard.preset", &json!({"preset": "business-card"})).unwrap();
    assert_eq!(s.doc().unwrap().history.undo.len(), steps + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    let d = &s.doc().unwrap().doc;
    assert_eq!(d.artboards.len(), 1);
    assert_eq!(d.setup.bleed, [0.0; 4]);
}

#[test]
fn bad_presets_are_refused() {
    let mut s = session();
    let refusal = |s: &mut Session, p: Value| match s.execute("artboard.preset", &p).unwrap_err() {
        EngineError::BadParams { cmd, msg } if cmd == "artboard.preset" => msg,
        e => panic!("{p}: {e:?}"),
    };
    let all = "logo, icon, favicon, social-square, social-story, social-landscape, A4, A3, business-card";
    let m = refusal(&mut s, json!({"preset": "poster"}));
    assert!(m.contains("unknown preset `poster`") && m.contains(all), "{m}");
    assert!(refusal(&mut s, json!({})).contains(all));
    assert!(refusal(&mut s, json!({"preset": 4})).contains("`preset` must be a string"));
    assert!(refusal(&mut s, json!({"preset": "logo", "x": "10"})).contains("`x` must be a number"));
    assert!(refusal(&mut s, json!({"preset": "logo", "x": 4.0e6})).contains("outside the canvas"));
    assert!(refusal(&mut s, json!({"preset": "logo", "name": 3})).contains("`name` must be a string"));
    assert!(refusal(&mut s, json!({"preset": "logo", "width": 30})).contains("unknown parameter `width`"));
    assert_eq!(s.doc().unwrap().doc.artboards.len(), 1);
}
