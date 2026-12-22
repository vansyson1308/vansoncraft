//! `howto {topic?}` (batch B of the 0.26.0 plan): worked recipes an agent can follow, each a short
//! series of tool calls with why each step is there. Every recipe runs as a test
//! (`tests::howto`), on a fresh document, so one that stops working fails the build.

use serde_json::{Value, json};

/// One recipe: the steps are tool calls, `{tool, arguments, why}`, as JSON.
pub(crate) struct Recipe {
    pub(crate) topic: &'static str,
    pub(crate) title: &'static str,
    pub(crate) summary: &'static str,
    pub(crate) steps: &'static str,
    pub(crate) notes: &'static str,
}

/// `{folder}` in a recipe's arguments stands for a folder the agent may write to.
pub(crate) const FOLDER: &str = "{folder}";

pub(crate) const RECIPES: &[Recipe] = &[
    Recipe {
        topic: "draw-a-scene",
        title: "A picture from a description, and one thing in it changed",
        summary: "A vase of wildflowers by a window drawn from words, then only the flower on the left made older.",
        steps: r##"[
            {"tool": "draw_scene", "arguments": {"things": ["wall", "window", "table", {"kind": "vase", "on": "table"}, {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 7}], "light": "lateAfternoon", "brief": "a quiet late afternoon", "size": [600, 720]}, "why": "say what is there and how it relates; the engine works out construction, balance, contact and light"},
            {"tool": "scene_help", "arguments": {"problem": "make the flower on the left feel heavier and older"}, "why": "a problem in plain words becomes changes for this scene"},
            {"tool": "revise_scene", "arguments": {"changes": {"flowers.leftmost.age": 0.85, "flowers.leftmost.weight": 2.6, "flowers.leftmost.bend": 0.8}, "why": "the left flower should feel heavier and older"}, "why": "only that flower is redrawn; the reply says what changed and why"},
            {"tool": "scene_help", "arguments": {"critique": true}, "why": "measured problems, if any; stop when there is nothing worth changing"}
        ]"##,
        notes: "Vietnamese works too: {\"problem\": \"Cho bức tranh bớt hoàn hảo và gần gũi hơn\"}. Shapes a person changed by hand are never overwritten.",
    },
    Recipe {
        topic: "soft-glow",
        title: "A soft glow that fades out at every edge",
        summary: "An ellipse filled with a radial gradient from a colour to the same colour at opacity 0.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "ellipse", "x": 100, "y": 100, "width": 300, "height": 180, "stroke": "none"}, "why": "the shape the glow fills"},
            {"tool": "run_command", "arguments": {"command": "paint.setFill", "params": {"gradient": {"kind": "radial", "stops": [{"offset": 0, "color": "#ffd27f", "opacity": 1}, {"offset": 1, "color": "#ffd27f", "opacity": 0}]}}}, "why": "the MCP tools fit a radial gradient to the ellipse of the object's bounds, so the last stop reaches the edge all round"}
        ]"##,
        notes: "Same colour at both ends with only the opacity changing: fading to another colour shows that colour at the rim. paint.setFill also becomes the fill of the next shape drawn without one: give that shape its own fill. A desktop app older than 0.26.0 fits the gradient to a circle instead.",
    },
    Recipe {
        topic: "drop-shadow",
        title: "A drop shadow under a card",
        summary: "A rounded rectangle with the Drop Shadow effect, which stays editable.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "rectangle", "x": 80, "y": 80, "width": 240, "height": 140, "radius": 16, "fill": "#ffffff", "stroke": "none"}, "why": "the card"},
            {"tool": "apply_effect", "arguments": {"effect": "stylize.dropShadow", "params": {"opacity": 40, "x": 4, "y": 8, "blur": 18}}, "why": "a live effect: change or remove it later in the Appearance panel"}
        ]"##,
        notes: "apply_effect without an effect lists the catalog and each effect's params.",
    },
    Recipe {
        topic: "outer-glow",
        title: "A coloured glow around an object",
        summary: "The Outer Glow effect on the selection, in a colour that shows on a white artboard.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "star", "cx": 300, "cy": 300, "radius1": 90, "radius2": 40, "points": 5, "fill": "#ffc107", "stroke": "none"}, "why": "the object that glows"},
            {"tool": "apply_effect", "arguments": {"effect": "stylize.outerGlow", "params": {"mode": "normal", "color": "#ff6f00", "opacity": 80, "blur": 18}}, "why": "normal mode shows the glow's colour over white; the default, screen mode, only lightens what is below it, so on white it shows nothing"}
        ]"##,
        notes: "apply_effect without an effect lists each effect's params and defaults.",
    },
    Recipe {
        topic: "center-on-artboard",
        title: "Centre type on the artboard",
        summary: "Point type, aligned to the artboard's centre both ways.",
        steps: r##"[
            {"tool": "add_text", "arguments": {"text": "Xin chào", "x": 10, "y": 40, "size": 48}, "why": "the type, anywhere for now"},
            {"tool": "run_command", "arguments": {"command": "object.align", "params": {"horizontal": "center", "vertical": "center", "to": "artboard"}}, "why": "align the selection to the artboard rather than guessing coordinates"}
        ]"##,
        notes: "",
    },
    Recipe {
        topic: "unite-shapes",
        title: "Unite shapes into one path",
        summary: "Two overlapping circles made in one batch, then united with Pathfinder.",
        steps: r##"[
            {"tool": "command_batch", "arguments": {"steps": [{"id": "shape.ellipse", "params": {"x": 100, "y": 100, "width": 120, "height": 120}}, {"id": "shape.ellipse", "params": {"x": 180, "y": 100, "width": 120, "height": 120}}, {"id": "select.set", "params": {"ids": ["$0.id", "$1.id"]}}], "atomic": true, "label": "Two circles"}, "why": "one undo step; $N.id names what step N made"},
            {"tool": "pathfinder", "arguments": {"operation": "unite"}, "why": "the selected shapes become one path"}
        ]"##,
        notes: "",
    },
    Recipe {
        topic: "clip-art",
        title: "Clip art to a shape",
        summary: "A rectangle shown only inside a circle drawn on top of it, in one undo step.",
        steps: r##"[
            {"tool": "command_batch", "arguments": {"steps": [{"id": "draw_shape", "params": {"shape": "rectangle", "x": 100, "y": 100, "width": 300, "height": 200, "fill": "#1e88e5"}}, {"id": "draw_shape", "params": {"shape": "ellipse", "x": 150, "y": 120, "width": 160, "height": 160}}, {"id": "object.clippingMask.make", "params": {"ids": ["$0.id", "$1.id"]}}], "atomic": true, "label": "Clip to a circle"}, "why": "the art, then the clipping path on top of it, then the mask of those two only: the ids leave the rest of the document out, where select.all would clip everything"}
        ]"##,
        notes: "The clipping path loses its paint; paint it again by its id to show a fill behind the art.",
    },
    Recipe {
        topic: "radial-repeat",
        title: "Repeat a petal around a centre",
        summary: "One small ellipse repeated 12 times around a circle, live.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "ellipse", "x": 290, "y": 120, "width": 20, "height": 70, "fill": "#e53935", "stroke": "none"}, "why": "one petal"},
            {"tool": "run_command", "arguments": {"command": "object.repeat.radial", "params": {"instances": 12}}, "why": "a live repeat: change the count later with object.repeat.options {instances}, or expand it with object.repeat.expand"}
        ]"##,
        notes: "",
    },
    Recipe {
        topic: "atomic-batch",
        title: "Several changes as one undo step",
        summary: "A batch that is one undo step and is taken back whole if a step fails.",
        steps: r##"[
            {"tool": "command_batch", "arguments": {"steps": [{"id": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 50, "height": 50}}, {"id": "paint.setFill", "params": {"ids": ["$0.id"], "color": "#43a047"}}], "atomic": true, "label": "Green square"}, "why": "atomic: one undo step named label; a failed step undoes the ones before it"},
            {"tool": "undo", "arguments": {}, "why": "one undo takes back the whole batch"}
        ]"##,
        notes: "",
    },
    Recipe {
        topic: "check-before-export",
        title: "Look before you export",
        summary: "The document's skeleton, then a preview, then the export.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "rectangle", "x": 50, "y": 50, "width": 200, "height": 100, "fill": "#8e24aa"}, "why": "something to export"},
            {"tool": "doc_inspect", "arguments": {"mode": "summary"}, "why": "the document, its artboards and top layers with counts, a few KB whatever it holds"},
            {"tool": "render_preview", "arguments": {"max_side": 256}, "why": "see what you made"},
            {"tool": "export", "arguments": {"path": "{folder}/art.png", "format": "png", "scale": 2}, "why": "write it, at twice the size"}
        ]"##,
        notes: "Write files only inside the folder you were given; others are refused.",
    },
    Recipe {
        topic: "move-and-copy",
        title: "Move, rotate or copy the selection",
        summary: "transform moves and rotates the selection; copy: true leaves the original.",
        steps: r##"[
            {"tool": "draw_shape", "arguments": {"shape": "polygon", "cx": 150, "cy": 150, "radius": 50, "sides": 6, "fill": "#00897b"}, "why": "a hexagon"},
            {"tool": "transform", "arguments": {"dx": 120, "rotate": 30, "copy": true}, "why": "a copy, moved and rotated; the original stays"}
        ]"##,
        notes: "",
    },
];

/// The recipe for `topic`.
pub(crate) fn find(topic: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.topic == topic)
}

/// `howto {topic?}`: the topics, or one recipe with its steps.
pub(crate) fn howto(topic: Option<&str>) -> Result<Value, String> {
    let Some(topic) = topic else {
        let topics: Vec<Value> = RECIPES.iter().map(|r| json!({"topic": r.topic, "title": r.title, "summary": r.summary})).collect();
        return Ok(json!({"topics": topics, "next": "howto {topic} for its steps"}));
    };
    let r = find(topic).ok_or_else(|| {
        let names: Vec<&str> = RECIPES.iter().map(|r| r.topic).collect();
        format!("no recipe `{topic}` (topics: {})", names.join(", "))
    })?;
    let steps: Value = serde_json::from_str(r.steps).map_err(|e| format!("recipe `{topic}` can't be read: {e} (please report this bug)"))?;
    let mut v = json!({"topic": r.topic, "title": r.title, "summary": r.summary, "steps": steps});
    if !r.notes.is_empty() {
        v["notes"] = json!(r.notes);
    }
    if r.steps.contains(FOLDER) {
        v["folder"] = json!("replace {folder} with a folder you may write to (the server's write root, when it was started with one)");
    }
    Ok(v)
}
