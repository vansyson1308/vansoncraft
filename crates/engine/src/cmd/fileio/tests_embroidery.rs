//! Embroidery machine files through the commands: `document.export` of one artboard, each or the
//! art in every format, its options checked, and `document.stitchPreview`'s layer.

use serde_json::{Value, json};
use vansoncraft_doc::{NodeId, NodeKind};

use super::*;

const FORMATS_WRITTEN: [&str; 6] = ["dst", "pes", "jef", "exp", "vp3", "xxx"];

/// Two 200 pt artboards side by side: a red square on the first, a blue one on the second.
fn two_boards() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 200, "artboards": 2})).unwrap();
    let second = s.doc().unwrap().doc.artboards[1].rect.x0;
    for (x, color) in [(20.0, "#c81e28"), (second + 20.0, "#1e3cc8")] {
        let id = s.execute("shape.rectangle", &json!({"x": x, "y": 20, "width": 120, "height": 90})).unwrap()["id"].clone();
        s.execute("paint.setFill", &json!({"ids": [id], "color": color})).unwrap();
        s.execute("paint.setStroke", &json!({"ids": [id], "none": true})).unwrap();
    }
    s
}

fn bytes(v: &Value) -> Vec<u8> {
    vansoncraft_format::base64_decode(v["dataBase64"].as_str().expect("dataBase64")).unwrap()
}

fn warnings(v: &Value) -> Vec<String> {
    v["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect()
}

#[test]
fn export_writes_every_embroidery_format() {
    let mut s = two_boards();
    for f in FORMATS_WRITTEN {
        let r = s.execute("document.export", &json!({"format": f})).unwrap();
        assert!(bytes(&r).len() > 500, "{f}");
        let w = warnings(&r);
        assert!(w[0].contains(" stitches, 1 thread color, 0 color changes, "), "{f}: {w:?}");
        assert_eq!(writable_format(None, Some(&format!("x/badge.{f}"))).unwrap().id, f);
        assert!(s.execute("document.open", &json!({"name": format!("a.{f}"), "dataBase64": r["dataBase64"]})).is_err(), "{f} isn't read");
    }
    let dst = bytes(&s.execute("document.export", &json!({"format": "dst"})).unwrap());
    assert!(dst.starts_with(b"LA:") && (dst.len() - 512) % 3 == 0);
    assert_eq!(bytes(&s.execute("document.serialize", &json!({"format": "dst"})).unwrap()), dst);
}

#[test]
fn each_artboard_or_the_art_is_a_design() {
    let mut s = two_boards();
    let r = s.execute("document.export", &json!({"format": "dst", "useArtboards": true})).unwrap();
    let files = r["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    let w = warnings(&r);
    assert!(w[0].starts_with("artboard 1: ") && w[1].starts_with("artboard 2: "), "{w:?}");
    // Both squares, in two threads.
    let all = warnings(&s.execute("document.export", &json!({"format": "dst", "useArtboards": false})).unwrap());
    assert!(all[0].contains("2 thread colors, 1 color change, "), "{all:?}");
    // An artboard without art is left out and named; with none, the export fails.
    s.execute("file.new", &json!({"width": 200, "height": 200, "artboards": 2})).unwrap();
    assert!(s.execute("document.export", &json!({"format": "dst", "useArtboards": true})).is_err());
    s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 120, "height": 90})).unwrap();
    let r = s.execute("document.export", &json!({"format": "dst", "useArtboards": true})).unwrap();
    assert!(warnings(&r).iter().any(|w| w == "artboard 2: there is no visible art to sew"), "{r}");
}

#[test]
fn options_change_the_design() {
    let mut s = two_boards();
    let mut first = |p: Value| {
        let mut q = json!({"format": "dst"});
        q.as_object_mut().unwrap().extend(p.as_object().unwrap().clone());
        warnings(&s.execute("document.export", &q).unwrap())[0].clone()
    };
    let plain = first(json!({}));
    assert!(first(json!({"stitchWidth": 100})).contains(", 100."), "{}", first(json!({"stitchWidth": 100})));
    assert_ne!(first(json!({"fabric": "towel"})), plain);
    assert_eq!(first(json!({"fabric": null, "stitchWidth": null, "fabricColor": null, "maxThreads": null})), plain);
}

#[test]
fn bad_options_are_refused() {
    let mut s = two_boards();
    for (p, why) in [
        (json!({"stitchWidth": 2}), "from 5 to 1000 mm"),
        (json!({"stitchWidth": "80"}), "`stitchWidth` must be a number"),
        (json!({"fabric": "paper"}), "woven, pique, jersey"),
        (json!({"fabricColor": "white"}), "`fabricColor` must be a #rrggbb color"),
        (json!({"maxThreads": 0}), "whole number from 1 to 64"),
        (json!({"maxThreads": 2.5}), "whole number from 1 to 64"),
        (json!({"artboard": 5}), "no artboard 5"),
        (json!({"fabricColor": "#c81e28"}), "fabric's color"),
    ] {
        for command in ["document.export", "document.stitchPreview"] {
            let mut q = p.clone();
            if command == "document.export" {
                q["format"] = json!("dst");
            }
            let e = s.execute(command, &q).expect_err("refused").to_string();
            assert!(e.contains(why), "{command} {q}: {e}");
        }
    }
}

#[test]
fn the_preview_draws_the_stitches_on_a_layer_no_export_sews() {
    let mut s = two_boards();
    let before = s.execute("document.export", &json!({"format": "dst"})).unwrap();
    let layers = s.doc().unwrap().doc.layers.len();
    let r = s.execute("document.stitchPreview", &json!({})).unwrap();
    assert_eq!(r["threads"], json!(["#c81e28"]));
    assert!(r["stitches"].as_u64().unwrap() > 200 && r["seconds"].as_f64().unwrap() > 0.0, "{r}");
    let layer = NodeId(r["layer"].as_u64().unwrap());
    {
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.layers.len(), layers + 1);
        let n = d.node(layer).unwrap();
        assert_eq!(n.name.as_deref(), Some("Stitch Preview"));
        assert!(n.locked);
        let NodeKind::Layer { printable, children, .. } = &n.kind else { panic!("not a layer") };
        assert!(!*printable);
        assert_eq!(children.len(), 1);
        let b = children[0].geometric_bounds().unwrap();
        assert!((b.x0 - 20.0).abs() < 2.0 && (b.x1 - 140.0).abs() < 2.0, "{b:?}");
    }
    // The stitches drawn are not sewn over the art again, and a new preview takes their place.
    assert_eq!(s.execute("document.export", &json!({"format": "dst"})).unwrap()["dataBase64"], before["dataBase64"]);
    let again = s.execute("document.stitchPreview", &json!({"stitchWidth": 90})).unwrap();
    assert_eq!(again["layer"], r["layer"]);
    assert_ne!(again["stitches"], r["stitches"]);
    assert_eq!(s.doc().unwrap().doc.layers.len(), layers + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().doc.layers.len(), layers);
}

#[test]
fn the_preview_sews_what_the_export_with_the_same_artboard_choice_sews() {
    for choice in [json!({"useArtboards": false}), json!({"useArtboards": true}), json!({"useArtboards": true, "range": "2"}), json!({"artboard": 1})]
    {
        let mut s = two_boards();
        let r = s.execute("document.stitchPreview", &choice).unwrap();
        let mut q = choice.clone();
        q["format"] = json!("dst");
        let warnings = s.execute("document.export", &q).unwrap()["warnings"].to_string();
        assert!(warnings.contains(&format!("{} stitches, ", r["stitches"])), "{choice}: {r} and {warnings}");
    }
    let e = two_boards().execute("document.stitchPreview", &json!({"useArtboards": "no"})).expect_err("refused").to_string();
    assert!(e.contains("useArtboards must be true or false"), "{e}");
}
