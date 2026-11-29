//! `effect.preset`: tuned combinations of the live Stylize effects (Outer Glow, Inner Glow, Drop
//! Shadow), added to objects' appearance in one undo step, so an agent gets a good-looking glow,
//! shadow or rim light without choosing each value. The values are this project's own choice:
//!
//! - `glow`: two Outer Glows in Normal mode, a tight bright core (blur 4 pt, opacity 90 %) under a
//!   wide halo (blur 16 pt, opacity 60 %), warm light yellow by default. Normal, not Screen: Screen
//!   only lightens what is below, so a glow over white art or a white artboard would show nothing;
//! - `softShadow`: one Drop Shadow in Multiply mode, straight down (x 0, y 6 pt), with a large blur
//!   (18 pt) and a low opacity (30 %), black by default;
//! - `rimLight`: one Inner Glow in Screen mode from the edge (blur 3 pt, opacity 80 %), white by
//!   default.
//!
//! `strength` scales every blur and offset, and every opacity (up to 100 %). The effects stay
//! ordinary live effects: `effect.setParams` and the Appearance panel edit them afterwards.

use serde_json::{Value, json};
use vansoncraft_doc::{Effect, NodeId};
use vansoncraft_render::effects;

use super::super::appearance::subject_roots;
use super::super::params::check_effect_color;
use super::super::{CommandSpec, EngineError, Result, Session, bad, checked_ids_or_selection, cmd, has_doc, number_or};

/// The strengths `effect.preset` takes.
pub(crate) const STRENGTHS: std::ops::RangeInclusive<f64> = 0.1..=5.0;

/// One effect preset: its id, the undo step's label and its default colour.
pub(crate) struct EffectPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub color: &'static str,
}

/// The presets, in the order errors list them.
pub(crate) const PRESETS: [EffectPreset; 3] = [
    EffectPreset { id: "glow", label: "Glow", color: "#ffd966" },
    EffectPreset { id: "softShadow", label: "Soft Shadow", color: "#000000" },
    EffectPreset { id: "rimLight", label: "Rim Light", color: "#ffffff" },
];

const C: &str = "effect.preset";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "effect.preset",
        "Apply Effect Preset",
        [],
        None,
        "{preset: \"glow\"|\"softShadow\"|\"rimLight\" (any case), ids?: [id…] (default the selection; groups and layers take the effects as one piece, as effect.apply does), color?: \"#rrggbb\" (the effects' color; default glow #ffd966, softShadow #000000, rimLight #ffffff), strength?: 0.1–5 (default 1: scales every blur and offset, and every opacity up to 100 %)} add a tuned set of live effects to each object's own appearance (the whole object, not one fill or stroke), after its other effects, in one undo step: glow is two stylize.outerGlow in normal mode (screen would show nothing over white), {opacity: 90, blur: 4} and {opacity: 60, blur: 16}; softShadow is one stylize.dropShadow in multiply mode, {opacity: 30, x: 0, y: 6, blur: 18}; rimLight is one stylize.innerGlow in screen mode from the edge, {opacity: 80, blur: 3}; edit them afterwards with effect.setParams → {ids: [id…], preset, effects: [{id, params}…] (the effects added to each object)}",
        has_doc,
        apply_preset
    )]
}

/// The preset `id` names: in any case, without `-`, `_` or spaces (`"soft-shadow"` too).
pub(crate) fn find_preset(id: &str) -> Option<&'static EffectPreset> {
    let fold = |s: &str| s.chars().filter(|c| !matches!(c, '-' | '_' | ' ')).flat_map(char::to_lowercase).collect::<String>();
    let id = fold(id);
    PRESETS.iter().find(|p| fold(p.id) == id)
}

/// The effects (id and params) of preset `id` with `color` and `strength` `k`.
pub(crate) fn recipe(id: &str, color: &Value, k: f64) -> Vec<(&'static str, Value)> {
    let opacity = |o: f64| (o * k).min(100.0);
    match id {
        "glow" => vec![
            ("stylize.outerGlow", json!({"mode": "normal", "opacity": opacity(90.0), "blur": 4.0 * k, "color": color})),
            ("stylize.outerGlow", json!({"mode": "normal", "opacity": opacity(60.0), "blur": 16.0 * k, "color": color})),
        ],
        "softShadow" => vec![(
            "stylize.dropShadow",
            json!({"mode": "multiply", "opacity": opacity(30.0), "x": 0.0, "y": 6.0 * k, "blur": 18.0 * k, "shade": "color", "color": color}),
        )],
        "rimLight" => {
            vec![("stylize.innerGlow", json!({"mode": "screen", "opacity": opacity(80.0), "blur": 3.0 * k, "color": color, "source": "edge"}))]
        }
        _ => vec![],
    }
}

fn apply_preset(s: &mut Session, p: &Value) -> Result<Value> {
    let ids_list = PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ");
    let name = match p.get("preset") {
        None | Some(Value::Null) => return Err(bad(C, format!("missing `preset`: {ids_list}"))),
        Some(Value::String(v)) => v.as_str(),
        Some(v) => return Err(bad(C, format!("`preset` must be one of {ids_list}, not {v}"))),
    };
    let preset = find_preset(name).ok_or_else(|| bad(C, format!("unknown preset `{name}`; the presets are {ids_list}")))?;
    let strength = number_or(p, "strength", 1.0, C)?;
    if !STRENGTHS.contains(&strength) {
        return Err(bad(C, format!("`strength` must be a number from 0.1 to 5, not {strength}")));
    }
    let color = p.get("color").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!(preset.color));
    let recipe = recipe(preset.id, &color, strength);
    let mut added: Vec<Effect> = Vec::with_capacity(recipe.len());
    for (effect, params) in &recipe {
        check_effect_color(C, effect, params)?;
        added.push(effects::new_effect(effect, params).ok_or_else(|| EngineError::Other(format!("no effect {effect}")))?);
    }
    let mut targets: Vec<NodeId> = if p.get("ids").is_some_and(|v| !v.is_null()) { checked_ids_or_selection(s, p, C)? } else { subject_roots(s)? };
    // An object named twice takes the preset once.
    let mut seen = std::collections::HashSet::new();
    targets.retain(|id| seen.insert(*id));
    if targets.is_empty() {
        return Err(bad(C, "select objects or give ids"));
    }
    s.edit(preset.label, |d, _| {
        for id in &targets {
            let n = d.node_mut(*id).ok_or(EngineError::NoNode(*id))?;
            n.appearance.effects.extend(added.iter().cloned());
        }
        Ok(())
    })?;
    // As stored: with the defaults of the keys the recipe leaves out.
    let shown: Vec<Value> = added.iter().map(|e| json!({"id": e.id, "params": e.params})).collect();
    Ok(json!({"ids": targets.iter().map(|id| id.0).collect::<Vec<_>>(), "preset": preset.id, "effects": shown}))
}
