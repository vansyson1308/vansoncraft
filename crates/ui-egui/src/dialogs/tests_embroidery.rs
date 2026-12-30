//! Export As → the embroidery formats and their options, drawn headlessly.

use serde_json::json;

use super::tests_export::{app, frame, kind, names, set};
use super::*;

/// Export As in `format` up to its options dialog.
fn options(app: &mut VansoncraftApp, format: &str) {
    app.run("file.exportAs", json!({"format": format})).unwrap();
    assert_eq!(kind(app), Some("exportAs"));
    frame(app);
    confirm(app).unwrap();
    assert_eq!(kind(app), Some("embroideryOptions"), "{format}");
    frame(app);
}

#[test]
fn export_as_shows_the_options_then_writes_a_design() {
    let (mut app, written) = app(1);
    for (i, (format, start)) in [("dst", &b"LA:"[..]), ("pes", b"#PES"), ("vp3", b"%vsm%")].into_iter().enumerate() {
        options(&mut app, format);
        let r = confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none());
        assert_eq!(r["path"], format!("/out/Untitled-1.{format}"));
        assert!(written.borrow()[i].1.starts_with(start), "{format}");
    }
}

#[test]
fn the_options_size_the_design_and_are_remembered() {
    let (mut app, written) = app(1);
    options(&mut app, "dst");
    let d = app.ui.dialog.as_ref().unwrap();
    assert_eq!(
        (d.str("fabric"), d.str("stitchWidth"), d.str("fabricColor"), d.str("maxThreads")),
        ("woven".into(), "null".into(), "null".into(), "15".into())
    );
    assert_eq!(d.f64("__drawnWidth", 0.0), 10.6, "30 pt of art");
    set(&mut app, "stitchWidth", json!(60.0));
    set(&mut app, "fabric", json!("towel"));
    set(&mut app, "fabricColor", json!("#00ff00"));
    frame(&mut app);
    let r = confirm(&mut app).unwrap();
    let first = r["warnings"][0].as_str().unwrap().to_string();
    assert!(first.contains(", 60.") || first.contains(", 59.") || first.contains(", 61."), "{first}");
    assert_eq!(names(&written), ["/out/Untitled-1.dst"]);
    // The next export of this document starts from them, another document's from its own size.
    options(&mut app, "pes");
    let d = app.ui.dialog.as_ref().unwrap();
    assert_eq!((d.str("fabric"), d.f64("stitchWidth", 0.0), d.str("fabricColor")), ("towel".into(), 60.0, "#00ff00".into()));
    assert_eq!(d.str("path"), "/out/Untitled-1.pes");
    app.ui.dialog = None;
    app.run("file.new", json!({"width": 60, "height": 40})).unwrap();
    app.run("shape.ellipse", json!({"x": 5, "y": 4, "width": 30, "height": 20})).unwrap();
    options(&mut app, "dst");
    let d = app.ui.dialog.as_ref().unwrap();
    assert_eq!((d.str("fabric"), d.str("stitchWidth")), ("towel".into(), "null".into()));
    // A bad option keeps the dialog open.
    set(&mut app, "fabric", json!("paper"));
    assert!(confirm(&mut app).unwrap_err().contains("woven, pique, jersey"));
    assert_eq!(kind(&app), Some("embroideryOptions"));
}

#[test]
fn stitch_preview_draws_the_stitches_and_lists_the_threads() {
    let (mut app, _) = app(2);
    app.run("paint.setFill", json!({"color": "#c81e28"})).unwrap();
    options(&mut app, "dst");
    let layers = app.session.active().unwrap().doc.layers.len();
    let preview = |app: &mut VansoncraftApp| {
        let mut d = app.ui.dialog.clone().unwrap();
        embroidery_options::preview(app, &mut d);
        app.ui.dialog = Some(d);
        frame(app);
        app.ui.dialog.as_ref().unwrap().fields["__sewn"].clone()
    };
    set(&mut app, "stitchWidth", json!(50));
    let made = preview(&mut app);
    assert!(made["reply"]["stitches"].as_u64().unwrap() > 100, "{made}");
    assert_eq!(made["reply"]["threads"], json!(["#c81e28"]));
    assert_eq!(app.session.active().unwrap().doc.layers.len(), layers + 1);
    assert_eq!(kind(&app), Some("embroideryOptions"), "still open");
    // The file has the stitches the preview drew.
    let r = confirm(&mut app).unwrap();
    assert!(r["warnings"][0].as_str().unwrap().starts_with(&format!("{} stitches, ", made["reply"]["stitches"])), "{r}");
    // Art all in the fabric's color sews nothing: the dialog says so.
    options(&mut app, "dst");
    set(&mut app, "fabricColor", json!("#c81e28"));
    let made = preview(&mut app);
    assert!(made["error"].as_str().unwrap().contains("fabric's color"), "{made}");
    assert_eq!(embroidery_options::thread_list(&["#c81e28", "#1e3cc8"]), "1. #c81e28\n2. #1e3cc8\n");
}
