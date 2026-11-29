//! `find_command` (VC-14, ADR 0006): a command found from what an agent wants, in plain English or
//! Vietnamese, with or without diacritics, misspelt a little.

use serde_json::{Value, json};

use super::{call, server, text_of};
use crate::{Headless, Server, tool_definitions};

/// What an agent asks for in English, and the command it means. Each id must come back in the top 3.
const EVAL_EN: &[(&str, &str)] = &[
    ("blur", "effect.apply"),
    ("gaussian blur", "effect.apply"),
    ("drop shadow", "effect.apply"),
    ("round corners", "object.setLiveShape"),
    ("flip horizontally", "object.reflect"),
    ("mirror the selection", "object.reflect"),
    ("group", "object.group"),
    ("group the selected objects", "object.group"),
    ("ungroup", "object.ungroup"),
    ("align left", "object.align"),
    ("distribute evenly", "object.distribute"),
    ("gradient", "paint.editGradient"),
    ("outline text", "type.createOutlines"),
    ("convert text to outlines", "type.createOutlines"),
    ("export as png", "document.export"),
    ("duplicate", "edit.duplicate"),
    ("draw a rectangle", "shape.rectangle"),
    ("draw a circle", "shape.ellipse"),
    ("rotate", "object.rotate"),
    ("bring to front", "object.arrange.bringToFront"),
    ("send to back", "object.arrange.sendToBack"),
    ("undo", "edit.undo"),
    ("new document", "file.new"),
    ("select all", "select.all"),
    ("make clipping mask", "object.clippingMask.make"),
    ("merge shapes", "object.pathfinder.unite"),
    ("offset path", "object.path.offsetPath"),
    ("simplify path", "object.path.simplify"),
    ("set fill color", "paint.setFill"),
    ("stroke width", "stroke.set"),
    ("opacity", "transparency.set"),
    ("new layer", "layer.new"),
    ("add text", "text.create"),
    ("zoom in", "view.zoomIn"),
    ("lock objects", "object.lock"),
    ("save the document", "document.save"),
    ("radial repeat", "object.repeat.radial"),
    ("addAnchorPoints", "object.path.addAnchorPoints"),
    ("make text bigger", "type.size.increase"),
    ("rename layer", "layer.setProps"),
    // English, misspelt.
    ("gruop", "object.group"),
    ("rectangel", "shape.rectangle"),
    ("dupliate", "edit.duplicate"),
    ("transparancy", "transparency.set"),
    ("allign left", "object.align"),
];

/// The same in Vietnamese.
const EVAL_VI: &[(&str, &str)] = &[
    ("làm mờ", "effect.apply"),
    ("đổ bóng", "effect.apply"),
    ("bo tròn góc", "object.setLiveShape"),
    ("lật ngang", "object.reflect"),
    ("nhóm", "object.group"),
    ("nhóm các đối tượng", "object.group"),
    ("bỏ nhóm", "object.ungroup"),
    ("căn trái", "object.align"),
    ("chuyển sắc", "paint.editGradient"),
    ("chuyển chữ thành đường viền", "type.createOutlines"),
    ("xuất ảnh png", "document.export"),
    ("nhân bản", "edit.duplicate"),
    ("vẽ hình chữ nhật", "shape.rectangle"),
    ("xoay", "object.rotate"),
    ("đưa lên trên cùng", "object.arrange.bringToFront"),
    ("hoàn tác", "edit.undo"),
    ("tạo tài liệu mới", "file.new"),
    ("chọn tất cả", "select.all"),
    ("tạo mặt nạ cắt", "object.clippingMask.make"),
    ("hợp nhất hình", "object.pathfinder.unite"),
    ("đơn giản hóa đường dẫn", "object.path.simplify"),
    ("màu tô", "paint.setFill"),
    ("độ dày nét", "stroke.set"),
    ("độ trong suốt", "transparency.set"),
    ("lớp mới", "layer.new"),
    ("thêm chữ", "text.create"),
    ("phóng to", "view.zoomIn"),
    ("khóa đối tượng", "object.lock"),
    ("lưu tài liệu", "document.save"),
    ("Đường dẫn lệch", "object.path.offsetPath"),
    ("ẩn đối tượng", "object.hide"),
    ("tô màu", "paint.setFill"),
    ("in chồng", "object.setOverprint"),
    ("in tài liệu", "file.print"),
    ("đóng tài liệu", "file.close"),
    ("LÀM MỜ", "effect.apply"),
    // Vietnamese without diacritics.
    ("lam mo", "effect.apply"),
    ("do bong", "effect.apply"),
    ("bo goc", "object.setLiveShape"),
    ("lat ngang", "object.reflect"),
    ("can giua", "object.align"),
    ("chuyen sac", "paint.editGradient"),
    ("nhan ban", "edit.duplicate"),
    ("xuat file svg", "document.export"),
    ("ve hinh tron", "shape.ellipse"),
    ("bo nhom", "object.ungroup"),
    // Vietnamese with the wrong diacritics.
    ("chuyễn sắc", "paint.editGradient"),
    ("đổ bống", "effect.apply"),
    ("trong suôt", "transparency.set"),
    ("nhân bãn", "edit.duplicate"),
];

fn find(s: &mut Server, args: Value) -> Value {
    let r = call(s, 1, "find_command", args);
    assert_eq!(r["isError"], false, "{r}");
    serde_json::from_str(&text_of(&r)).unwrap()
}

fn ids(found: &Value) -> Vec<String> {
    found["results"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()
}

fn error(s: &mut Server, args: Value) -> String {
    let r = call(s, 1, "find_command", args);
    assert_eq!(r["isError"], true, "{r}");
    text_of(&r)
}

#[test]
fn find_command_is_listed_and_changes_nothing() {
    let tools = tool_definitions();
    let t = tools.iter().find(|t| t["name"] == "find_command").expect("find_command in tools/list");
    assert_eq!(t["annotations"]["readOnlyHint"], true, "{t}");
    assert_eq!(t["annotations"]["destructiveHint"], false, "{t}");
    let schema = &t["inputSchema"];
    assert_eq!(schema["required"], json!(["intent"]), "{t}");
    assert_eq!(schema["properties"]["limit"]["minimum"], 1, "{t}");
    assert_eq!(schema["properties"]["limit"]["maximum"], 20, "{t}");
    assert_eq!(schema["properties"]["enabled_only"]["type"], "boolean", "{t}");
    // Over the protocol too.
    let mut s = server();
    let listed = super::rpc(&mut s, 1, "tools/list", json!({}));
    let listed = listed["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "find_command").cloned().unwrap();
    assert_eq!(listed["annotations"]["readOnlyHint"], true);
}

/// The eval set: every phrase finds its command in the top 3, English and Vietnamese, with and
/// without diacritics, and misspelt.
#[test]
fn an_intent_finds_its_command_in_the_top_3() {
    let mut s = server();
    assert!(EVAL_EN.len() >= 25 && EVAL_VI.len() >= 25, "{} and {} intents", EVAL_EN.len(), EVAL_VI.len());
    let mut misses = vec![];
    let all = || EVAL_EN.iter().chain(EVAL_VI);
    for (intent, want) in all() {
        let found = find(&mut s, json!({"intent": intent, "limit": 3}));
        let got = ids(&found);
        if !got.iter().any(|id| id == want) {
            misses.push(format!("{intent:?}: want {want}, got {got:?}"));
        }
    }
    assert!(misses.is_empty(), "{} of {} intents missed the top 3:\n{}", misses.len(), all().count(), misses.join("\n"));
}

#[test]
fn results_come_best_first_up_to_the_limit() {
    let mut s = server();
    let found = find(&mut s, json!({"intent": "path"}));
    assert_eq!(found["intent"], "path");
    let results = found["results"].as_array().unwrap();
    assert_eq!(results.len(), 5, "the default limit is 5: {found}");
    for c in results {
        for key in ["id", "label", "menu", "score", "enabled"] {
            assert!(c.get(key).is_some(), "{key} in {c}");
        }
        assert!(c["menu"].is_array(), "{c}");
    }
    for limit in [1, 3, 20] {
        let found = find(&mut s, json!({"intent": "path", "limit": limit}));
        let results = found["results"].as_array().unwrap();
        assert_eq!(results.len(), limit, "{found}");
        // Best first; equal scores in id order.
        for w in results.windows(2) {
            let (a, b) = (w[0]["score"].as_f64().unwrap(), w[1]["score"].as_f64().unwrap());
            assert!(a > b || (a == b && w[0]["id"].as_str() < w[1]["id"].as_str()), "{} then {}", w[0], w[1]);
        }
    }
    // The same question gets the same answer.
    assert_eq!(find(&mut s, json!({"intent": "path", "limit": 20})), find(&mut s, json!({"intent": "path", "limit": 20})));
    // A longer list starts with the shorter one.
    let five = ids(&find(&mut s, json!({"intent": "align objects"})));
    let twenty = ids(&find(&mut s, json!({"intent": "align objects", "limit": 20})));
    assert_eq!(twenty[..5], five[..]);
    for bad in [json!(0), json!(21), json!(2.5), json!("3"), json!(-1)] {
        let e = error(&mut s, json!({"intent": "group", "limit": bad}));
        assert!(e.contains("limit"), "{e}");
    }
}

#[test]
fn an_empty_intent_is_an_error() {
    let mut s = server();
    for intent in [json!(""), json!("   "), json!("?!—…"), json!(null), json!(5), json!(["group"])] {
        let e = error(&mut s, json!({"intent": intent}));
        assert!(e.contains("intent"), "{intent}: {e}");
    }
    let e = error(&mut s, json!({}));
    assert!(e.contains("intent"), "{e}");
    // Only the words of the intent count, so a very long one is refused rather than cut.
    let e = error(&mut s, json!({"intent": "group ".repeat(200)}));
    assert!(e.contains("intent"), "{e}");
}

#[test]
fn a_command_carries_what_is_needed_to_run_it() {
    let mut s = server();
    let found = find(&mut s, json!({"intent": "nhóm", "limit": 1}));
    let group = &found["results"][0];
    assert_eq!(group["id"], "object.group", "{found}");
    assert_eq!(group["label"], "Group");
    // The Vietnamese label is the desktop app's (crates/ui-egui/src/i18n/vi.tsv).
    assert_eq!(group["labelVi"], "Nhóm");
    assert_eq!(group["menu"], json!(["Object"]));
    assert!(group["params"].is_string(), "{group}");
    // A long params text is cut short; command_list has all of it.
    let found = find(&mut s, json!({"intent": "export document", "limit": 5}));
    let export = found["results"].as_array().unwrap().iter().find(|c| c["id"] == "document.export").unwrap();
    let params = export["params"].as_str().unwrap();
    assert!(params.chars().count() <= 241 && params.ends_with('…'), "{params}");
    // An intent a synonym answers with an effect says which.
    let found = find(&mut s, json!({"intent": "làm mờ", "limit": 3}));
    let apply = found["results"].as_array().unwrap().iter().find(|c| c["id"] == "effect.apply").unwrap();
    assert_eq!(apply["effect"], "blur.gaussian", "{found}");
    // A desktop menu command says it needs the app.
    let found = find(&mut s, json!({"intent": "zoom in", "limit": 3}));
    let zoom = found["results"].as_array().unwrap().iter().find(|c| c["id"] == "view.zoomIn").unwrap();
    assert_eq!(zoom["ui"], true, "{zoom}");
}

/// Vietnamese typed with its marks apart from the letters (decomposed) or with invisible
/// characters inside a word finds what it finds typed whole, and "mờ" (blur) is still not "mở"
/// (open).
#[test]
fn decomposed_or_invisible_characters_find_the_same_commands() {
    let mut s = server();
    let pairs = [
        ("làm mờ", "la\u{0300}m mo\u{031b}\u{0300}"),
        ("mở tệp", "mo\u{031b}\u{0309} te\u{0323}\u{0302}p"),
        ("đổ bóng", "\u{0111}o\u{0302}\u{0309} bo\u{0301}ng"),
        ("group", "gr\u{200b}oup"),
        ("nhân bản", "nh\u{00e2}\u{200d}n ba\u{0309}n"),
    ];
    for (whole, apart) in pairs {
        let want = find(&mut s, json!({"intent": whole, "limit": 5}));
        let got = find(&mut s, json!({"intent": apart, "limit": 5}));
        assert_eq!(got["results"], want["results"], "{whole:?} written {apart:?}");
    }
    let blur = ids(&find(&mut s, json!({"intent": "la\u{0300}m mo\u{031b}\u{0300}", "limit": 3})));
    let open = ids(&find(&mut s, json!({"intent": "mo\u{031b}\u{0309}", "limit": 3})));
    assert!(blur.iter().any(|id| id == "effect.apply"), "{blur:?}");
    assert_ne!(blur, open);
}

#[test]
fn enabled_only_leaves_out_what_cannot_run_now() {
    // Nothing is selected: Group can't run.
    let mut s = server();
    let all = find(&mut s, json!({"intent": "group", "limit": 20}));
    let group = all["results"].as_array().unwrap().iter().find(|c| c["id"] == "object.group").cloned().unwrap();
    assert_eq!(group["enabled"], false, "{group}");
    let enabled = find(&mut s, json!({"intent": "group", "limit": 20, "enabled_only": true}));
    let results = enabled["results"].as_array().unwrap();
    assert!(!results.is_empty(), "{enabled}");
    assert!(results.iter().all(|c| c["enabled"] == true), "{enabled}");
    assert!(!ids(&enabled).contains(&"object.group".to_string()), "{enabled}");
    // Two objects selected: it can.
    for x in [10, 100] {
        let r = call(&mut s, 2, "draw_shape", json!({"shape": "rectangle", "x": x, "y": 10, "width": 50, "height": 50}));
        assert_eq!(r["isError"], false, "{r}");
    }
    let r = call(&mut s, 3, "command_run", json!({"id": "select.all"}));
    assert_eq!(r["isError"], false, "{r}");
    let enabled = find(&mut s, json!({"intent": "group", "limit": 3, "enabled_only": true}));
    assert_eq!(ids(&enabled).first().map(String::as_str), Some("object.group"), "{enabled}");
    let e = error(&mut s, json!({"intent": "group", "enabled_only": "yes"}));
    assert!(e.contains("enabled_only"), "{e}");
}

#[test]
fn every_synonym_names_a_command_and_an_effect_that_exist() {
    let mut h = Headless::with_document();
    let catalogue = crate::Backend::call(&mut h, "engine.commands", json!({})).unwrap();
    let known: std::collections::HashSet<&str> = catalogue.as_array().unwrap().iter().filter_map(|c| c["id"].as_str()).collect();
    let effects = crate::Backend::call(&mut h, "engine.execute", json!({"command": "effect.list", "params": {}})).unwrap();
    let effects: std::collections::HashSet<&str> = effects["catalog"].as_array().unwrap().iter().filter_map(|e| e["id"].as_str()).collect();
    for syn in crate::find::SYNONYMS {
        assert!(known.contains(syn.id), "synonym of unknown command {}", syn.id);
        assert!(!syn.words.is_empty(), "{}", syn.id);
        if let Some(effect) = syn.effect {
            assert_eq!(syn.id, "effect.apply", "{effect}");
            assert!(effects.contains(effect), "unknown effect {effect}");
        }
    }
}

/// The Vietnamese labels the generator keeps (`cargo xtask ui-commands`) are every label and menu
/// name of the catalogue that the desktop app translates, as it translates them.
#[test]
fn every_label_the_app_translates_has_its_vietnamese() {
    let vi_tsv = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui-egui/src/i18n/vi.tsv")).unwrap();
    let mut app = std::collections::HashMap::new();
    for line in vi_tsv.lines().filter(|l| !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('\t').collect();
        if let [ctx, en, vi] = cols[..]
            && ctx.is_empty()
        {
            app.insert(en.to_string(), vi.to_string());
        }
    }
    let mut h = Headless::with_document();
    let catalogue = crate::Backend::call(&mut h, "engine.commands", json!({})).unwrap();
    let mut wanted = std::collections::BTreeSet::new();
    for c in catalogue.as_array().unwrap() {
        wanted.insert(c["label"].as_str().unwrap().to_string());
        for m in c["menu"].as_array().unwrap() {
            wanted.insert(m.as_str().unwrap().to_string());
        }
    }
    let mut missing = vec![];
    let mut kept = 0;
    for en in &wanted {
        let Some(vi) = app.get(en) else { continue };
        match crate::find::vietnamese(en) {
            Some(got) if got == vi => kept += 1,
            got => missing.push(format!("{en:?}: app {vi:?}, kept {got:?}")),
        }
    }
    assert!(kept > 1000, "{kept}");
    assert!(missing.is_empty(), "{} labels:\n{}", missing.len(), missing.join("\n"));
}

/// The index is built once per catalogue; a search is quick.
#[test]
fn a_search_is_quick() {
    let mut h = Headless::with_document();
    let catalogue = crate::Backend::call(&mut h, "engine.commands", json!({})).unwrap();
    crate::find::search(&catalogue, "warm up", 5, false).unwrap();
    let start = std::time::Instant::now();
    let n = 50;
    for (intent, _) in EVAL_EN.iter().chain(EVAL_VI).take(n) {
        crate::find::search(&catalogue, intent, 5, false).unwrap();
    }
    let each = start.elapsed() / n as u32;
    // Generous: a test build took about 1.4 ms a search when this was written.
    assert!(each < std::time::Duration::from_millis(40), "{each:?} a search");
}
