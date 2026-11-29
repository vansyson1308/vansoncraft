//! What an agent can learn about a font before it sets type (VC-07, batch C): whether a family is
//! variable and where it comes from (`text.fontList`), and which characters it can't draw
//! (`font.coverage`, Vietnamese by default).

use serde_json::json;

use crate::*;

#[test]
fn the_font_list_says_whether_a_family_is_variable_and_where_it_comes_from() {
    let mut s = Session::new();
    let bundled = s.execute("text.fontList", &json!({"family": "Source Sans 3"})).unwrap();
    assert_eq!((bundled["variable"].clone(), bundled["source"].clone()), (json!(false), json!("bundled")), "{bundled}");
    let db = vansoncraft_text::FontDb::global();
    if !db.has_family(vansoncraft_text::test_fonts::VARIABLE_FAMILY) {
        db.add_font(vansoncraft_text::test_fonts::variable_font().expect("the test's variable font builds"));
    }
    let variable = s.execute("text.fontList", &json!({"family": vansoncraft_text::test_fonts::VARIABLE_FAMILY})).unwrap();
    assert_eq!(variable["variable"], true, "{variable}");
    assert_eq!(variable["source"], "added", "given as bytes: {variable}");
    assert!(variable["axes"].as_array().is_some_and(|a| a.iter().any(|x| x["tag"] == "wght")), "{variable}");
}

#[test]
fn coverage_names_the_characters_a_face_cannot_draw() {
    let mut s = Session::new();
    let vi = s.execute("font.coverage", &json!({"family": "Source Sans 3"})).unwrap();
    assert_eq!(vi["language"], "vi");
    // Every letter, lower and upper case: 93 lower-case letters, and the capital of each.
    assert_eq!(vi["checked"], 186, "{vi}");
    assert_eq!(vi["covered"], true, "the bundled sans draws Vietnamese: {vi}");
    assert_eq!((vi["truncated"].clone(), vi["styleMatched"].clone()), (json!(false), json!(true)), "{vi}");
    // Characters it has no glyph for are listed, each once.
    let mixed = s.execute("font.coverage", &json!({"family": "Source Sans 3", "text": "Xin chào 字字 ⿰"})).unwrap();
    assert_eq!(mixed["covered"], false, "{mixed}");
    assert_eq!(mixed["missing"], json!(["字", "⿰"]), "{mixed}");
    assert_eq!(mixed["missingCount"], 2);
    // A joiner or variation selector needs no glyph of its own: only the heart is checked.
    let heart = s.execute("font.coverage", &json!({"family": "Source Sans 3", "text": "\u{2764}\u{FE0F}\u{200D}"})).unwrap();
    assert_eq!(heart["checked"], 1, "{heart}");
    // A style the family lacks: the face checked is named, and said to stand in.
    let wide = s.execute("font.coverage", &json!({"family": "source sans 3", "style": "Ultra Wide"})).unwrap();
    assert_eq!(wide["styleMatched"], false, "{wide}");
    assert_ne!(wide["style"], "Ultra Wide", "{wide}");
    assert_eq!(wide["family"], "Source Sans 3", "as the font spells it: {wide}");
    // Past the cap, the reply says it checked part of the text, and lists at most 200.
    let many: String = (0..10_050u32).filter_map(|i| char::from_u32(0x4E00 + i)).collect();
    let capped = s.execute("font.coverage", &json!({"family": "Source Sans 3", "text": many})).unwrap();
    assert_eq!(
        (capped["checked"].clone(), capped["truncated"].clone(), capped["covered"].clone()),
        (json!(10_000), json!(true), json!(false)),
        "{capped}"
    );
    assert_eq!(capped["missing"].as_array().unwrap().len(), 200);
    for bad in [
        json!({}),
        json!({"family": "No Such Font"}),
        json!({"family": "Source Sans 3", "language": "xx"}),
        json!({"family": "Source Sans 3", "language": "vi", "text": "a"}),
        json!({"family": "Source Sans 3", "text": 5}),
        json!({"family": "Source Sans 3", "language": 5}),
        json!({"family": 3}),
    ] {
        assert!(s.execute("font.coverage", &bad).is_err(), "{bad}");
    }
}
