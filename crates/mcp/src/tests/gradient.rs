//! The Gradient tool's annotator through MCP: `pointer_gesture` edits stops and the vector,
//! `press_key` reaches the selected stop.

use serde_json::{Value, json};
use vansoncraft_doc::color::{GradientPaint, Paint};
use vansoncraft_geom::Point;

use crate::{Backend, Headless, call_tool};

fn ok(h: &mut Headless, name: &str, args: Value) -> Value {
    let r = call_tool(h, name, &args);
    assert!(!r.is_error, "{name} {args}: {r:?}");
    serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap_or(Value::Null)
}

/// The fill gradient of the selected object.
fn gradient(h: &Headless) -> GradientPaint {
    let st = h.session.doc().unwrap();
    match st.doc.node(st.selection.objects[0]).unwrap().appearance.fill_paint() {
        Paint::Gradient(g) => *g,
        p => panic!("not a gradient: {p:?}"),
    }
}

fn offsets(g: &GradientPaint) -> Vec<f32> {
    g.gradient.stops.iter().map(|s| (s.offset * 100.0).round()).collect()
}

#[test]
fn gradient_annotator_end_to_end() {
    let mut h = Headless::new();
    h.call("engine.execute", json!({"command": "file.new", "params": {"width": 300, "height": 300}})).unwrap();
    ok(&mut h, "draw_shape", json!({"shape": "rectangle", "x": 100, "y": 100, "width": 100, "height": 100}));
    ok(&mut h, "run_command", json!({"command": "paint.setFill", "params": {"gradient": {"start": [100, 150], "end": [200, 150]}}}));
    // A click on the bar adds a stop at 30 %.
    let click = json!({"tool": "gradient", "events": [{"kind": "down", "x": 130, "y": 150}, {"kind": "up", "x": 130, "y": 150}]});
    ok(&mut h, "pointer_gesture", click);
    assert_eq!(offsets(&gradient(&h)), vec![0.0, 30.0, 100.0]);
    // Drag the new stop (its chip sits 10 px under the bar) to 60 %.
    let drag = json!({"events": [{"kind": "down", "x": 130, "y": 160}, {"kind": "drag", "x": 145, "y": 160}, {"kind": "drag", "x": 160, "y": 160}, {"kind": "up", "x": 160, "y": 160}]});
    ok(&mut h, "pointer_gesture", drag);
    assert_eq!(offsets(&gradient(&h)), vec![0.0, 60.0, 100.0]);
    // The dragged stop stays selected: Delete removes it (and leaves the rectangle).
    let r = ok(&mut h, "press_key", json!({"key": "Delete"}));
    assert_eq!(r["handledBy"], "tool", "{r}");
    assert_eq!(offsets(&gradient(&h)), vec![0.0, 100.0]);
    // The end handle changes only the end.
    let end = json!({"events": [{"kind": "down", "x": 200, "y": 150}, {"kind": "drag", "x": 230, "y": 120}, {"kind": "up", "x": 230, "y": 120}]});
    ok(&mut h, "pointer_gesture", end);
    let g = gradient(&h).geom.unwrap();
    assert_eq!((g.start, g.end), (Point::new(100.0, 150.0), Point::new(230.0, 120.0)));
    // Double-clicking a stop asks for its popover.
    let dbl = ok(&mut h, "pointer_gesture", json!({"events": [{"kind": "doubleclick", "x": 100, "y": 160}]}));
    assert_eq!(dbl["requests"][0]["dialog"], "gradientStop", "{dbl}");
}

/// VC-08: an agent's radial gradient without a vector fits the ellipse of the object's bounds
/// (the MCP tools give it `fit: "ellipse"`), whichever tool paints it; the engine's own default,
/// which an explicit `fit: "circle"` asks for, stays the circle.
#[test]
fn an_agents_radial_gradient_fits_the_ellipse_of_its_object() {
    let fading = json!({"kind": "radial", "stops": [{"offset": 0, "color": "#ff0000"}, {"offset": 1, "color": "#ff0000", "opacity": 0}]});
    let tall = |g: &GradientPaint| {
        let geom = g.geom.expect("placed on the ellipse when painted");
        (geom.start, geom.end, (geom.aspect * 1e6).round() / 1e6)
    };
    let expected = (Point::new(170.0, 265.0), Point::new(240.0, 265.0), (330.0f64 / 140.0 * 1e6).round() / 1e6);
    let mut h = Headless::new();
    h.call("engine.execute", json!({"command": "file.new", "params": {"width": 400, "height": 600}})).unwrap();
    // draw_shape with the fill, as the trial drew its glow.
    ok(&mut h, "draw_shape", json!({"shape": "ellipse", "x": 100, "y": 100, "width": 140, "height": 330, "fill": {"gradient": fading}}));
    assert_eq!(tall(&gradient(&h)), expected);
    // command_run and run_command.
    ok(&mut h, "command_run", json!({"id": "paint.setFill", "params": {"gradient": fading}}));
    assert_eq!(tall(&gradient(&h)), expected);
    // A step of command_batch.
    ok(&mut h, "command_batch", json!({"steps": [{"id": "paint.setFill", "params": {"gradient": fading}}]}));
    assert_eq!(tall(&gradient(&h)), expected);
    // `fit: "circle"` keeps the engine's circle, fitted afresh each time it draws.
    let mut circle = fading.clone();
    circle["fit"] = json!("circle");
    ok(&mut h, "command_run", json!({"id": "paint.setFill", "params": {"gradient": circle}}));
    assert!(gradient(&h).geom.is_none());
    // Switching a linear gradient to radial with paint.editGradient fits the ellipse too.
    let mut linear = fading.clone();
    linear["kind"] = json!("linear");
    ok(&mut h, "command_run", json!({"id": "paint.setFill", "params": {"gradient": linear}}));
    ok(&mut h, "command_run", json!({"id": "paint.editGradient", "params": {"kind": "radial"}}));
    assert_eq!(tall(&gradient(&h)), expected);
}

#[test]
fn the_agents_defaults_leave_what_a_call_gives_alone() {
    use crate::backend::agent_defaults;
    let mut p = json!({"gradient": {"kind": "radial", "start": [0, 0], "end": [1, 0]}});
    agent_defaults("paint.setFill", &mut p);
    assert!(p["gradient"].get("fit").is_none(), "a vector places it");
    let mut p = json!({"swatch": "Glow", "gradient": {"kind": "radial"}});
    agent_defaults("paint.setFill", &mut p);
    assert!(p["gradient"].get("fit").is_none(), "a swatch keeps its own placement");
    let mut p = json!({"gradient": {"kind": "linear"}});
    agent_defaults("paint.setStroke", &mut p);
    assert!(p["gradient"].get("fit").is_none());
    let mut p = json!({"stops": [{"offset": 0, "color": "#000000"}, {"offset": 1, "color": "#ffffff"}]});
    agent_defaults("paint.editGradient", &mut p);
    assert!(p.get("fit").is_none(), "an edit of the stops alone places nothing");
    let mut p = json!({"commands": [{"command": "appearance.setItem", "params": {"index": 0, "gradient": {"kind": "radial"}}}]});
    agent_defaults("command.batch", &mut p);
    assert_eq!(p["commands"][0]["params"]["gradient"]["fit"], "ellipse");
}

/// An app whose `app.identity` doesn't name `radialFit` (older than 0.26.0) gets the params as
/// given; one that names it, and the headless session, get the agents' defaults.
#[test]
fn only_an_app_that_names_radial_fit_takes_the_agents_defaults() {
    struct App(Value, Vec<Value>);
    impl Backend for App {
        fn call(&mut self, _: &str, params: Value) -> Result<Value, String> {
            self.1.push(params);
            Ok(json!({"objects": 1}))
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "remote".into()
        }
        fn app(&self) -> Option<Value> {
            Some(self.0.clone())
        }
    }
    let radial = json!({"id": "paint.setFill", "params": {"gradient": {"kind": "radial"}}});
    for (features, fit) in [(json!(["radialFit"]), Some("ellipse")), (json!([]), None)] {
        let mut app = App(json!({"name": "VansonCraft", "features": features}), vec![]);
        call_tool(&mut app, "command_run", &radial);
        assert_eq!(app.1[0]["params"]["gradient"].get("fit").and_then(Value::as_str), fit, "{features}");
    }
}
