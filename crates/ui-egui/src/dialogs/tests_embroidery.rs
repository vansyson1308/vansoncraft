//! Export As → the embroidery formats, drawn headlessly: listed with the others, written straight
//! away (no options dialog).

use serde_json::json;

use super::tests_export::{app, frame, kind};
use super::*;

#[test]
fn export_as_lists_the_embroidery_formats_and_writes_a_design() {
    let (mut app, written) = app(1);
    for (i, (format, start)) in [("dst", &b"LA:"[..]), ("pes", b"#PES"), ("vp3", b"%vsm%")].into_iter().enumerate() {
        app.run("file.exportAs", json!({"format": format})).unwrap();
        assert_eq!(kind(&app), Some("exportAs"));
        assert_eq!(app.ui.dialog.as_ref().unwrap().str("format"), format);
        frame(&mut app);
        let r = confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none(), "no options dialog follows");
        assert_eq!(r["path"], format!("/out/Untitled-1.{format}"));
        assert!(written.borrow()[i].1.starts_with(start), "{format}");
    }
}
