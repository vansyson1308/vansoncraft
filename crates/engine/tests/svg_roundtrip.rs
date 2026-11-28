//! VC-11: a document exported to SVG and opened again comes back as it went out: type keeps its
//! face (an optical-size family's `Banner Bold` stays `Banner Bold`, so its width doesn't change),
//! paths and compound paths keep their count, and the document keeps its units. One test binary of
//! its own, so the fonts it adds to the process-wide font database reach no other test.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use vansoncraft_doc::{NodeId, NodeKind};
use vansoncraft_engine::Session;
use vansoncraft_text::FontDb;
use vansoncraft_text::test_fonts::renamed_font;

/// An optical-size family, as Windows' Sitka is: one typographic family, faces told apart by
/// optical size in their style names, each its own legacy family. Both are `Bold`: a reader that
/// keeps only the weight can't tell them apart. Their widths differ (other glyphs).
fn add_optical_family() {
    static ADDED: std::sync::Once = std::sync::Once::new();
    ADDED.call_once(|| {
        let banner = renamed_font(
            "Inter-SemiBold.ttf",
            &[(1, "Testka Banner"), (2, "Bold"), (4, "Testka Banner Bold"), (6, "Testka-BannerBold"), (16, "Testka"), (17, "Banner Bold")],
        )
        .unwrap();
        let text = renamed_font(
            "SourceSans3-Bold.ttf",
            &[(1, "Testka Text"), (2, "Bold"), (4, "Testka Text Bold"), (6, "Testka-TextBold"), (16, "Testka"), (17, "Text Bold")],
        )
        .unwrap();
        // The text cut loads first: a reader that matches by weight alone picks it.
        FontDb::global().add_font(text);
        FontDb::global().add_font(banner);
    });
}

fn tmp(name: &str) -> String {
    let dir = vansoncraft_testkit::temp_dir("svg-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().to_string()
}

/// The type object `id` of the active document: its family, style and drawn width.
fn face_and_width(s: &Session, id: u64) -> (String, String, f64) {
    let st = s.doc().unwrap();
    let n = st.doc.node(NodeId(id)).unwrap();
    let NodeKind::Text(t) = &n.kind else { panic!("not type: {id}") };
    let style = &t.runs[0].style;
    (style.font_family.clone(), style.font_style.clone(), n.geometric_bounds().unwrap().width())
}

/// The type objects of the active document, in paint order.
fn texts(s: &mut Session) -> Vec<u64> {
    let r = s.execute("document.inspect", &json!({"kind": "Type"})).unwrap();
    r["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_u64().unwrap()).collect()
}

/// Export the active document to SVG at `path` and open it as a new document.
fn round_trip(s: &mut Session, path: &str) -> Value {
    s.execute("document.export", &json!({"path": path, "format": "svg"})).unwrap();
    s.execute("document.open", &json!({"path": path})).unwrap()
}

#[test]
fn type_in_an_optical_size_face_keeps_its_face_and_width() {
    add_optical_family();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 300})).unwrap();
    let id = s.execute("text.create", &json!({"x": 20, "y": 80, "text": "Phố cổ Hội An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "Testka", "style": "Banner Bold", "size": 48})).unwrap();
    let before = face_and_width(&s, id);
    assert_eq!((before.0.as_str(), before.1.as_str()), ("Testka", "Banner Bold"));
    let path = tmp("optical.svg");
    round_trip(&mut s, &path);
    let svg = std::fs::read_to_string(&path).unwrap();
    // Other readers find the face by its legacy family, listed first.
    assert!(svg.contains("Testka Banner"), "{svg}");
    let back = texts(&mut s);
    assert_eq!(back.len(), 1);
    let after = face_and_width(&s, back[0]);
    assert_eq!((after.0.as_str(), after.1.as_str()), ("Testka", "Banner Bold"), "the face it went out in");
    assert!((after.2 - before.2).abs() < 0.5, "width {} pt before, {} pt after", before.2, after.2);
}

#[test]
fn an_svg_from_elsewhere_naming_the_legacy_family_finds_its_face() {
    add_optical_family();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100"><text x="10" y="60" font-family="'Testka Banner', Testka, serif" font-weight="bold" font-size="40">Hội An</text></svg>"#;
    let path = tmp("elsewhere.svg");
    std::fs::write(&path, svg).unwrap();
    let mut s = Session::new();
    s.execute("document.open", &json!({"path": path})).unwrap();
    let id = texts(&mut s)[0];
    let (family, style, _) = face_and_width(&s, id);
    assert_eq!((family.as_str(), style.as_str()), ("Testka", "Banner Bold"));
}

#[test]
fn paths_compound_paths_and_units_come_back_as_they_went_out() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 210, "height": 297, "units": "mm"})).unwrap();
    // One path of two subpaths, and a compound path of two members.
    s.execute("path.create", &json!({"d": "M 10 10 L 60 10 L 60 60 Z M 80 10 L 130 10 L 130 60 Z"})).unwrap();
    let a = s.execute("shape.rectangle", &json!({"x": 10, "y": 100, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("shape.rectangle", &json!({"x": 30, "y": 120, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
    s.execute("object.compoundPath.make", &json!({"ids": [a, b]})).unwrap();
    let count = |s: &Session| s.doc().unwrap().doc.node_count();
    let (n, k) = (count(&s), layer_kinds(&mut s));
    round_trip(&mut s, &tmp("paths.svg"));
    assert_eq!(layer_kinds(&mut s), k, "a path stays a path, a compound path a compound path");
    assert_eq!(count(&s), n);
    assert_eq!(s.doc().unwrap().doc.units.label(), "Millimeters");
}

#[test]
fn clean_leaves_out_vansoncraft_s_own_attributes() {
    add_optical_family();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 100, "units": "mm"})).unwrap();
    let id = s.execute("text.create", &json!({"x": 10, "y": 50, "text": "An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "Testka", "style": "Banner Bold"})).unwrap();
    let path = tmp("clean.svg");
    s.execute("document.export", &json!({"path": path, "format": "svg", "svg": {"clean": true}})).unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(!svg.contains("data-vc-"), "{svg}");
    // The font is still named for other readers.
    assert!(svg.contains("Testka Banner"));
}

/// The kinds of the first layer's objects, in paint order.
fn layer_kinds(s: &mut Session) -> Vec<String> {
    let r = s.execute("document.inspect", &json!({"depth": 1})).unwrap();
    r["layers"][0]["children"].as_array().unwrap().iter().map(|c| c["kind"].as_str().unwrap().to_string()).collect()
}

/// A document of each kind VC-11 lost: a path of two subpaths, a compound path and type in an
/// optical-size face, in millimetres. Returns the type object's id.
fn poster(s: &mut Session) -> u64 {
    add_optical_family();
    s.execute("file.new", &json!({"width": 210, "height": 297, "units": "mm"})).unwrap();
    s.execute("path.create", &json!({"d": "M 10 10 L 60 10 L 60 60 Z M 80 10 L 130 10 L 130 60 Z"})).unwrap();
    let a = s.execute("shape.rectangle", &json!({"x": 10, "y": 100, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("shape.rectangle", &json!({"x": 30, "y": 120, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
    s.execute("object.compoundPath.make", &json!({"ids": [a, b]})).unwrap();
    let t = s.execute("text.create", &json!({"x": 20, "y": 220, "text": "Hội An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [t], "font": "Testka", "style": "Banner Bold", "size": 30})).unwrap();
    t
}

/// Checks that the active document of `s` has the `kinds`, units and type `face` of [`poster`].
fn same_as_poster(s: &mut Session, kinds: &[String], face: &(String, String, f64), what: &str) {
    assert_eq!(layer_kinds(s), kinds, "{what}: a path stays a path, a compound path a compound path");
    assert_eq!(s.doc().unwrap().doc.units.label(), "Millimeters", "{what}");
    let id = texts(s)[0];
    let back = face_and_width(s, id);
    assert_eq!((back.0.as_str(), back.1.as_str()), (face.0.as_str(), face.1.as_str()), "{what}");
    assert!((back.2 - face.2).abs() < 0.5, "{what}: width {} pt before, {} pt after", face.2, back.2);
}

#[test]
fn a_document_saved_in_any_native_version_comes_back_from_svg_as_it_went_out() {
    let mut s = Session::new();
    let t = poster(&mut s);
    let kinds = layer_kinds(&mut s);
    let face = face_and_width(&s, t);
    for version in 1..=4 {
        let native = tmp(&format!("v{version}.vansoncraft"));
        s.execute("file.saveCopy", &json!({"path": native, "version": version})).unwrap();
        let mut old = Session::new();
        old.execute("document.open", &json!({"path": native})).unwrap();
        assert_eq!(layer_kinds(&mut old), kinds, "v{version} opens as saved");
        round_trip(&mut old, &tmp(&format!("v{version}.svg")));
        same_as_poster(&mut old, &kinds, &face, &format!("v{version} through SVG"));
    }
}

#[test]
fn pdf_and_ai_files_come_back_as_they_went_out() {
    let mut s = Session::new();
    let t = poster(&mut s);
    let kinds = layer_kinds(&mut s);
    let face = face_and_width(&s, t);
    for ext in ["pdf", "ai"] {
        let path = tmp(&format!("poster.{ext}"));
        s.execute("file.saveCopy", &json!({"path": path})).unwrap();
        let mut back = Session::new();
        back.execute("document.open", &json!({"path": path})).unwrap();
        same_as_poster(&mut back, &kinds, &face, ext);
    }
}
