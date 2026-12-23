//! Saying which one: `flowers.leftmost` instead of having to know it is flower 1.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use vansoncraft_geom::{Point, Shape as _};

use crate::Error;
use crate::compile::{Drawn, View, compile};
use crate::paint::{Piece, Role};
use crate::scene::Scene;
use crate::spec;

/// The words that pick a member by where it is in the picture, with their other names.
pub const PICKS: &[(&str, &[&str], &str)] = &[
    ("leftmost", &["left", "trái", "bên trái"], "farthest to the left"),
    ("rightmost", &["right", "phải", "bên phải"], "farthest to the right"),
    ("highest", &["top", "tallest", "cao nhất"], "highest in the picture"),
    ("lowest", &["bottom", "shortest", "thấp nhất"], "lowest in the picture"),
    ("largest", &["biggest", "lớn nhất", "to nhất"], "covers the most"),
    ("smallest", &["nhỏ nhất"], "covers the least"),
    ("middle", &["centre", "center", "giữa"], "nearest the group's middle"),
];

/// Where one member of a thing is.
struct Seen {
    n: String,
    at: Point,
    area: f64,
}

fn members(d: &Drawn, thing: &str) -> Vec<Seen> {
    let mut out: BTreeMap<&str, Seen> = BTreeMap::new();
    for u in &d.units {
        let Some((id, n)) = u.key.split_once('.') else { continue };
        if id != thing || n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // What anyone calls the flower is its head. (A nodding one's stem ends behind it.)
        let mass = || u.pieces.iter().filter(|p| p.role == Role::Mass);
        let green = |p: &&Piece| p.key.starts_with("stem") || p.key.starts_with("leaf");
        let head: Vec<&Piece> = if mass().any(|p| !green(&p)) { mass().filter(|p| !green(p)).collect() } else { mass().collect() };
        let area = head.iter().map(|p| crate::paint::area(&p.path)).sum();
        let Some(all) = head.iter().map(|p| p.path.to_bezpath().bounding_box()).reduce(|a, b| a.union(b)) else { continue };
        let at = all.center();
        out.insert(n, Seen { n: n.to_string(), at, area });
    }
    out.into_values().collect()
}

fn pick(word: &str, of: &[Seen]) -> Option<String> {
    let low = word.to_lowercase();
    let (name, _, _) = PICKS.iter().find(|(n, also, _)| *n == low || also.contains(&low.as_str()))?;
    let best = |by: &dyn Fn(&Seen) -> f64| of.iter().min_by(|a, b| by(a).total_cmp(&by(b))).map(|s| s.n.clone());
    let n = of.len().max(1) as f64;
    let mid = Point::new(of.iter().map(|s| s.at.x).sum::<f64>() / n, of.iter().map(|s| s.at.y).sum::<f64>() / n);
    match *name {
        "leftmost" => best(&|s| s.at.x),
        "rightmost" => best(&|s| -s.at.x),
        "highest" => best(&|s| s.at.y),
        "lowest" => best(&|s| -s.at.y),
        "largest" => best(&|s| -s.area),
        "smallest" => best(&|s| s.area),
        _ => best(&|s| s.at.distance(mid)),
    }
}

/// Changes with real members in their paths, and what each place-word stood for.
pub type Meant = (Map<String, Value>, BTreeMap<String, String>);

/// `changes` with every place-word in their paths replaced by the member it means now, and what
/// each stood for.
pub fn resolve(scene: &Scene, view: Option<View>, changes: &Map<String, Value>) -> Result<Meant, Error> {
    let mut out = Map::new();
    let mut meant = BTreeMap::new();
    let mut drawn: Option<Drawn> = None;
    for (path, v) in changes {
        let bare = path.strip_prefix("things.").unwrap_or(path);
        let mut parts: Vec<&str> = bare.split('.').collect();
        let word = parts.get(1).copied().filter(|w| !w.chars().all(|c| c.is_ascii_digit()));
        let of_members = parts.first().and_then(|t| scene.named(t)).filter(|t| !t.kind.members.is_empty());
        let (Some(word), Some(t)) = (word, of_members) else {
            out.insert(path.clone(), v.clone());
            continue;
        };
        if t.kind.params.iter().chain(spec::PLACING).any(|p| p.name == word) || word == "members" {
            out.insert(path.clone(), v.clone());
            continue;
        }
        if drawn.is_none() {
            drawn = Some(compile(scene, view)?);
        }
        let seen = drawn.as_ref().map(|d| members(d, &t.id)).unwrap_or_default();
        if seen.is_empty() && PICKS.iter().any(|p| p.0 == word || p.1.contains(&word)) {
            return Err(Error::Scene(format!(
                "no telling which of `{}` is the {word} one: none of it is in the picture. Name it by number (`{}.1`) or bring it into the frame (`camera.subject`).",
                t.id, t.id
            )));
        }
        let Some(n) = pick(word, &seen) else {
            let all = t.kind.params.iter().map(|p| p.name).chain(PICKS.iter().map(|p| p.0));
            return Err(spec::unknown(&format!("setting of `{}`, nor a way to pick one of them,", t.id), word, all.collect::<Vec<_>>()));
        };
        meant.insert(format!("{}.{word}", t.id), format!("{}.{n}", t.id));
        let key = std::iter::once(t.id.as_str()).chain([n.as_str()]).chain(parts.drain(2..)).collect::<Vec<_>>().join(".");
        // Two ways to name one flower in one call add up.
        match (out.get_mut(&key), v) {
            (Some(Value::Object(a)), Value::Object(b)) => a.extend(b.clone()),
            _ => {
                out.insert(key, v.clone());
            }
        }
    }
    Ok((out, meant))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_place_in_the_picture_names_a_flower() {
        let s = Scene::new(&json!({"things": ["table", {"kind": "vase", "on": "table"}, {"id": "flowers", "kind": "bouquet", "count": 6}]})).unwrap();
        let d = compile(&s, None).unwrap();
        let seen = members(&d, "flowers");
        assert_eq!(seen.len(), 6);
        let c = json!({"flowers.leftmost": {"age": 0.9}, "flowers.count": 6, "flowers.trái.weight": 2.0, "vase.height": 20});
        let (r, meant) = resolve(&s, None, c.as_object().unwrap()).unwrap();
        let left = seen.iter().min_by(|a, b| a.at.x.total_cmp(&b.at.x)).unwrap();
        assert_eq!(meant["flowers.leftmost"], format!("flowers.{}", left.n));
        assert_eq!(r[&format!("flowers.{}", left.n)]["age"], 0.9);
        assert_eq!(r[&format!("flowers.{}.weight", left.n)], 2.0);
        assert_eq!(r["flowers.count"], 6);
        let e = resolve(&s, None, json!({"flowers.leftmots.age": 1}).as_object().unwrap()).unwrap_err().to_string();
        assert!(e.contains("leftmost"), "{e}");
    }

    /// A big nodding poppy reaches farthest to the left, though its stem ends behind it, further in
    /// than a small flower's.
    #[test]
    fn the_flower_on_the_left_is_the_one_whose_head_is() {
        let s = json!({"size": [1000, 1200], "seed": 3, "light": "lateAfternoon", "things": ["window", "table", {"kind": "vase", "on": "table"},
            {"id": "flowers", "kind": "bouquet", "in": "vase", "count": 8},
            {"kind": "petals", "on": "table", "near": "vase", "side": "front", "gap": 3, "count": 2}]});
        let s = Scene::new(&s).unwrap();
        let (_, meant) = resolve(&s, None, json!({"flowers.leftmost.age": 1}).as_object().unwrap()).unwrap();
        assert_eq!(meant["flowers.leftmost"], "flowers.1");
    }
}
