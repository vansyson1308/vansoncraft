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

/// Export the active document to SVG at `path` and return the markup.
fn exported(s: &mut Session, path: &str, svg: Value) -> String {
    s.execute("document.export", &json!({"path": path, "format": "svg", "svg": svg})).unwrap();
    std::fs::read_to_string(path).unwrap()
}

/// The family and style of every run of type object `id`.
fn run_faces(s: &Session, id: u64) -> Vec<(String, String)> {
    let st = s.doc().unwrap();
    let NodeKind::Text(t) = &st.doc.node(NodeId(id)).unwrap().kind else { panic!("not type") };
    t.runs.iter().filter(|r| !r.text.trim().is_empty()).map(|r| (r.style.font_family.clone(), r.style.font_style.clone())).collect()
}

#[test]
fn a_run_in_another_face_keeps_it() {
    add_optical_family();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 200})).unwrap();
    let id = s.execute("text.create", &json!({"x": 20, "y": 80, "text": "Old Town Hoi An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "Testka", "style": "Banner Bold", "size": 40})).unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "Testka", "style": "Text Bold", "start": 9, "end": 15})).unwrap();
    let before = run_faces(&s, id);
    assert_eq!(before.len(), 2, "{before:?}");
    round_trip(&mut s, &tmp("runs.svg"));
    let back = texts(&mut s)[0];
    assert_eq!(run_faces(&s, back), before);
}

#[test]
fn a_font_or_weight_changed_elsewhere_wins() {
    add_optical_family();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 100})).unwrap();
    let id = s.execute("text.create", &json!({"x": 10, "y": 60, "text": "Hội An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "Testka", "style": "Banner Bold", "size": 40})).unwrap();
    let svg = exported(&mut s, &tmp("changed.svg"), json!({}));
    assert!(svg.contains("font-weight=\"bold\""), "{svg}");
    let open = |text: &str, name: &str| {
        let path = tmp(name);
        std::fs::write(&path, text).unwrap();
        let mut t = Session::new();
        t.execute("document.open", &json!({"path": path})).unwrap();
        let id = texts(&mut t)[0];
        let (family, style, _) = face_and_width(&t, id);
        (family, style)
    };
    // Another application set the type in another font, or lighter: VansonCraft's face gives way.
    let refonted = svg.replacen("font-family=\"", "font-family=\"'Source Sans 3', ", 1);
    assert_eq!(open(&refonted, "refonted.svg").0, "Source Sans 3");
    let lighter = svg.replace("font-weight=\"bold\"", "font-weight=\"300\"");
    assert_ne!(open(&lighter, "lighter.svg").1, "Banner Bold");
    assert_eq!(open(&svg, "same.svg"), ("Testka".into(), "Banner Bold".into()), "unchanged: the face it went out in");
}

#[test]
fn clean_takes_attributes_out_of_tags_only() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 200, "units": "mm"})).unwrap();
    let said = "Set data-vc-units=\"x\" on the root";
    let t = s.execute("text.create", &json!({"x": 10, "y": 40, "text": said})).unwrap()["id"].as_u64().unwrap();
    let r = s.execute("shape.rectangle", &json!({"x": 10, "y": 80, "width": 50, "height": 30})).unwrap()["id"].as_u64().unwrap();
    s.execute("object.setProps", &json!({"id": r, "name": "Logo data-vc-old", "data": {"note": " data-vc-x=\"1\" kept"}})).unwrap();
    let svg = exported(&mut s, &tmp("clean-tags.svg"), json!({"clean": true}));
    assert!(svg.contains("data-note="), "the user's own data stays: {svg}");
    s.execute("document.open", &json!({"path": tmp("clean-tags.svg")})).unwrap();
    let id = texts(&mut s)[0];
    {
        let st = s.doc().unwrap();
        let NodeKind::Text(text) = &st.doc.node(NodeId(id)).unwrap().kind else { panic!() };
        assert_eq!(text.plain_text(), said, "the text is as written");
    }
    // Written again, the rectangle has its name and its data as they were.
    let again = exported(&mut s, &tmp("clean-again.svg"), json!({}));
    assert!(again.contains("Logo data-vc-old") || again.contains("Logo_data-vc-old"), "{again}");
    assert!(again.contains("data-note=\" data-vc-x=&quot;1&quot; kept\""), "{again}");
    let _ = t;
    // Leaving out the editing data that preserveEditing adds can't be asked for together with it.
    let err = s
        .execute("document.export", &json!({"path": tmp("both.svg"), "format": "svg", "svg": {"clean": true, "preserveEditing": true}}))
        .unwrap_err();
    assert!(err.to_string().contains("preserveEditing"), "{err}");
}

#[test]
fn a_stand_in_for_a_missing_font_is_never_named() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 100})).unwrap();
    let id = s.execute("text.create", &json!({"x": 10, "y": 60, "text": "An"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [id], "font": "No Such Family Vc", "style": "Semibold"})).unwrap();
    let svg = exported(&mut s, &tmp("missing.svg"), json!({}));
    let family = svg.split("font-family=\"").nth(1).and_then(|f| f.split('"').next()).unwrap().replace("&apos;", "'");
    assert!(family.starts_with("'No Such Family Vc'"), "the type's own family first: {family}");
    assert!(!svg.contains("data-vc-psname"), "{svg}");
    s.execute("document.open", &json!({"path": tmp("missing.svg")})).unwrap();
    let back = texts(&mut s)[0];
    assert_eq!(face_and_width(&s, back).0, "No Such Family Vc", "reopened in its own family, reported missing");
}

/// The kinds of the objects inside the first group of the first layer.
fn group_kinds(s: &mut Session) -> Vec<String> {
    let r = s.execute("document.inspect", &json!({"depth": 3})).unwrap();
    let children = r["layers"][0]["children"].as_array().unwrap();
    let group = children.iter().find(|c| c["kind"] == "Group").unwrap_or_else(|| panic!("no group: {children:?}"));
    group["children"].as_array().unwrap().iter().map(|c| c["kind"].as_str().unwrap().to_string()).collect()
}

#[test]
fn compound_paths_with_several_fills_and_the_outlines_of_painted_type_stay_compound() {
    add_optical_family();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
    let a = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("shape.rectangle", &json!({"x": 30, "y": 30, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
    let c = s.execute("object.compoundPath.make", &json!({"ids": [a, b]})).unwrap()["id"].as_u64().unwrap();
    s.execute("appearance.addFill", &json!({"ids": [c]})).unwrap();
    round_trip(&mut s, &tmp("two-fills.svg"));
    assert!(group_kinds(&mut s).iter().all(|k| k == "Compound Path"), "{:?}", group_kinds(&mut s));
    // Type with a fill of its own: its glyph outlines come back as compound paths, as before.
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 300, "height": 120})).unwrap();
    let t = s.execute("text.create", &json!({"x": 10, "y": 80, "text": "Ao"})).unwrap()["id"].as_u64().unwrap();
    s.execute("text.setStyle", &json!({"ids": [t], "font": "Testka", "style": "Banner Bold", "size": 60})).unwrap();
    s.execute("appearance.addFill", &json!({"ids": [t]})).unwrap();
    round_trip(&mut s, &tmp("painted-type.svg"));
    let kinds = group_kinds(&mut s);
    assert!(kinds.iter().any(|k| k == "Compound Path") && !kinds.iter().any(|k| k == "Path"), "{kinds:?}");
}

#[test]
fn a_face_is_kept_where_its_font_is_not_installed() {
    // As VansonCraft writes type in an optical-size face, from a computer that has the font.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100" data-vc-units="points"><text x="10" y="60" font-family="'Nowhere Banner', Nowhere, serif" font-weight="bold" font-size="40" data-vc-family="Nowhere" data-vc-style="Banner Bold">Hội An</text></svg>"#;
    let path = tmp("not-installed.svg");
    std::fs::write(&path, svg).unwrap();
    let mut s = Session::new();
    s.execute("document.open", &json!({"path": path})).unwrap();
    let id = texts(&mut s)[0];
    let (family, style, _) = face_and_width(&s, id);
    assert_eq!((family.as_str(), style.as_str()), ("Nowhere", "Banner Bold"));
}
