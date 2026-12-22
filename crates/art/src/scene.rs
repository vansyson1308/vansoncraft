//! The scene as it is described: a small JSON document that says what is there and how it relates,
//! and leaves the rest to defaults. Only what was said is kept, so a scene stays readable and a
//! change is a change to one named setting.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use vansoncraft_color::Color;

use crate::Error;
use crate::spec::{self, Holds, Kind, Param};

/// Most things one scene holds.
pub const MAX_THINGS: usize = 60;

/// One thing in the scene.
#[derive(Clone, Debug)]
pub struct Thing {
    pub id: String,
    pub kind: &'static Kind,
    pub params: Map<String, Value>,
    /// What the rest of the scene makes likely and nobody contradicted: someone on a bench sits,
    /// ground in the rain is wet. Never saved with the scene.
    pub implied: Map<String, Value>,
}

fn default_num(tables: &[&'static [Param]], name: &str) -> f64 {
    let q = tables.iter().flat_map(|t| t.iter()).find(|q| q.name == name);
    if let Some(Param { holds: Holds::Num(_, _, d), .. }) = q { *d } else { f64::NAN }
}

impl Thing {
    /// The setting as said, or as the scene implies it.
    fn get(&self, name: &str) -> Option<&Value> {
        self.params.get(name).or_else(|| self.implied.get(name))
    }
    /// The setting, or `None` when it is left for the scene to work out.
    pub fn given(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(Value::as_f64)
    }
    /// The setting, its default, or 0 when it has none (use [`Self::given`] for those).
    pub fn num(&self, name: &str) -> f64 {
        let d = self.given(name).unwrap_or_else(|| default_num(&[self.kind.params, spec::PLACING], name));
        if d.is_nan() { 0.0 } else { d }
    }
    pub fn or(&self, name: &str, auto: f64) -> f64 {
        self.given(name).unwrap_or(auto)
    }
    pub fn said(&self, name: &str) -> Option<&str> {
        self.get(name).and_then(Value::as_str)
    }
    /// The word given, or the table's first.
    pub fn word(&self, name: &str) -> &str {
        self.said(name).unwrap_or_else(|| {
            let q = self.kind.params.iter().chain(spec::PLACING).find(|q| q.name == name);
            if let Some(Param { holds: Holds::Word(of), .. }) = q { of.first().copied().unwrap_or("") } else { "" }
        })
    }
    pub fn words(&self, name: &str) -> Vec<String> {
        self.params.get(name).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
    }
    pub fn flag(&self, name: &str) -> bool {
        self.get(name)
            .and_then(Value::as_bool)
            .unwrap_or_else(|| self.kind.params.iter().any(|q| q.name == name && matches!(q.holds, Holds::Switch(true))))
    }
    pub fn color(&self, name: &str) -> Option<Color> {
        self.said(name).and_then(Color::from_hex)
    }
    pub fn pairs(&self, name: &str) -> Vec<(f64, f64)> {
        let pair = |v: &Value| Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?));
        self.params.get(name).and_then(Value::as_array).map(|a| a.iter().filter_map(pair).collect()).unwrap_or_default()
    }
    /// Member `n` (from 1) as its own settings.
    pub fn member(&self, n: usize) -> Member<'_> {
        Member(self.params.get("members").and_then(|m| m.get(n.to_string())).and_then(Value::as_object))
    }
}

/// What a scene says about one member of a thing (the third flower).
#[derive(Clone, Copy, Debug)]
pub struct Member<'a>(Option<&'a Map<String, Value>>);

impl Member<'_> {
    pub fn given(&self, name: &str) -> Option<f64> {
        self.0.and_then(|m| m.get(name)).and_then(Value::as_f64)
    }
    pub fn said(&self, name: &str) -> Option<&str> {
        self.0.and_then(|m| m.get(name)).and_then(Value::as_str)
    }
    pub fn flag(&self, name: &str) -> bool {
        self.0.and_then(|m| m.get(name)).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn color(&self, name: &str) -> Option<Color> {
        self.said(name).and_then(Color::from_hex)
    }
}

/// A scene, checked.
#[derive(Clone, Debug)]
pub struct Scene {
    pub title: String,
    pub width: f64,
    pub height: f64,
    /// Where its top left corner is in the document.
    pub at: (f64, f64),
    pub seed: u64,
    pub brief: Map<String, Value>,
    pub style: Map<String, Value>,
    pub light: Map<String, Value>,
    pub camera: Map<String, Value>,
    pub palette: Map<String, Value>,
    /// Ids (and selectors) that revisions leave alone.
    pub protect: BTreeSet<String>,
    pub things: Vec<Thing>,
}

fn part(v: &Map<String, Value>, key: &str) -> Result<Map<String, Value>, Error> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(m)) => Ok(m.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect()),
        Some(_) => Err(Error::Scene(format!("`{key}` must be an object"))),
    }
}

/// A part that may be said in one word: `"style": "ink"` is `{"family": "ink"}`.
fn part_or_word(v: &Map<String, Value>, key: &str, word: &str) -> Result<Map<String, Value>, Error> {
    match v.get(key) {
        Some(Value::String(s)) => Ok([(word.to_string(), Value::String(s.clone()))].into_iter().collect()),
        _ => part(v, key),
    }
}

fn thing(v: &Value, taken: &[Thing]) -> Result<Thing, Error> {
    let owned;
    let m = match v {
        // Just a word: a thing with every setting at its default.
        Value::String(s) => {
            owned = [("kind".to_string(), Value::String(s.clone()))].into_iter().collect::<Map<_, _>>();
            &owned
        }
        Value::Object(m) => m,
        _ => return Err(Error::Scene("each of `things` must be an object with a `kind`, or just the kind's name".into())),
    };
    let word = m
        .get("kind")
        .and_then(Value::as_str)
        .or_else(|| m.get("id").and_then(Value::as_str).filter(|i| spec::kind(i).is_some()))
        .ok_or_else(|| Error::Scene("a thing needs a `kind`".into()))?;
    let Some(kind) = spec::kind(word) else {
        let hint = spec::nearest(word, spec::KINDS.iter().map(|k| k.id)).map_or_else(String::new, |n| format!(" Did you mean `{n}`?"));
        return Err(Error::Unknown {
            word: word.to_string(),
            message: format!(
                "the drawing engine has no construction knowledge of `{word}`.{hint} It can draw: {}. For anything else, either use \
                 {{\"kind\": \"solid\", \"shape\": \"box|cylinder|ball|cone\", \"stands\": \"{word}\"}} to get its mass, perspective, light and shadow \
                 right and finish it by hand, or draw it with the lower-level tools (draw_path, svg_insert, study.construct).",
                spec::KINDS.iter().map(|k| k.id).collect::<Vec<_>>().join(", ")
            ),
        });
    };
    let id = match m.get("id") {
        Some(Value::String(s)) => s.trim().to_string(),
        None | Some(Value::Null) => {
            let base = word.to_lowercase();
            let base = if base.chars().all(|c| c.is_ascii_alphanumeric()) && !base.is_empty() { base } else { kind.id.to_string() };
            (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}{n}") }).find(|i| taken.iter().all(|t| t.id != *i)).unwrap_or_default()
        }
        Some(_) => return Err(Error::Scene("a thing's `id` must be text".into())),
    };
    if id.is_empty() || id.len() > 60 || id.contains(['.', '/', ' ']) {
        return Err(Error::Scene(format!("`{id}` can't be an id: use a short word without spaces, dots or slashes")));
    }
    if taken.iter().any(|t| t.id == id) {
        return Err(Error::Scene(format!("two things are called `{id}`: give each its own `id`")));
    }
    let mut params: Map<String, Value> =
        m.iter().filter(|(k, v)| !matches!(k.as_str(), "id" | "kind") && !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Some((k, v)) = spec::implied(word)
        && !params.contains_key(k)
    {
        params.insert(k.into(), v.into());
    }
    spec::tidy(&mut params, &[kind.params, spec::PLACING]);
    let at = format!("things.{id}");
    spec::check(&at, &params, &[kind.params, spec::PLACING], if kind.members.is_empty() { &[] } else { &["members"] })?;
    if let Some(ms) = params.get("members") {
        let ms = ms.as_object().ok_or_else(|| Error::Scene(format!("`{at}.members` must be an object like {{\"2\": {{…}}}}")))?;
        for (n, v) in ms {
            let ok = n
                .parse::<usize>()
                .is_ok_and(|n| (1..=64).contains(&n) && n.to_string() == *ms.get_key_value(&n.to_string()).map_or(&String::new(), |k| k.0));
            let v = v
                .as_object()
                .filter(|_| ok)
                .ok_or_else(|| Error::Scene(format!("`{at}.members` takes numbers from 1 with an object each, not `{n}`")))?;
            spec::check(&format!("{at}.{n}"), v, &[kind.members], &[])?;
        }
    }
    Ok(Thing { id, kind, params, implied: Map::new() })
}

/// Fill in each thing's [`Thing::implied`].
fn imply(things: &mut [Thing], light: &Map<String, Value>) {
    let wet = things.iter().any(|t| t.kind.id == "rain") || matches!(light.get("time").and_then(Value::as_str), Some("rain" | "morningAfterRain"));
    // What bends the tree bends the grass.
    let wind = things.iter().find(|t| t.kind.id == "tree").and_then(|t| t.given("wind"));
    let green = things.iter().any(|t| t.kind.id == "tree");
    let people = things.iter().filter(|t| t.kind.id == "figure").map(crate::things::person_height).reduce(f64::max);
    let seats: Vec<(String, &str)> = things.iter().filter(|t| matches!(t.kind.id, "bench" | "chair")).map(|t| (t.id.clone(), t.kind.id)).collect();
    let seated: Vec<Option<(String, &str)>> =
        things.iter().map(|t| t.said("on").filter(|_| t.kind.id == "figure").and_then(|on| seats.iter().find(|s| s.0 == on)).cloned()).collect();
    for (t, seat) in things.iter_mut().zip(&seated) {
        let mut m = Map::new();
        match (t.kind.id, seat) {
            // Beside someone, an old tree is as large as the picture can hold with both of them in it.
            ("tree", _) => {
                if let Some(h) = people {
                    m.insert("height".into(), json!((h * 3.1).round()));
                }
            }
            ("land", _) => {
                if green {
                    m.insert("is".into(), "grass".into());
                    if t.said("is") != Some("coast") {
                        m.insert("skyline".into(), "hills".into());
                    }
                }
                if wet {
                    m.insert("wet".into(), json!(0.7));
                }
                if let Some(w) = wind {
                    m.insert("wind".into(), json!(w));
                }
            }
            ("boat", _) if wet => {
                m.insert("wet".into(), json!(0.5));
            }
            ("figure", Some((on, kind))) => {
                m.insert("pose".into(), "sit".into());
                let waits = matches!(t.said("mood"), Some("waiting" | "hopeful" | "defeated"));
                let alone = seated.iter().flatten().filter(|s| s.0 == *on).count() == 1;
                if *kind == "bench" && waits && alone {
                    empty_place(t, &mut m);
                }
            }
            _ => {}
        }
        t.implied = m;
    }
}

/// Someone who waits on a bench leaves a place, and the hand that is free is the one near it.
fn empty_place(t: &Thing, m: &mut Map<String, Value>) {
    let along = t.given("along").unwrap_or(-0.5);
    m.insert("along".into(), json!(along));
    if along.abs() < 0.05 || ["leftHand", "rightHand", "holdWith"].iter().any(|k| t.params.contains_key(*k)) {
        return;
    }
    let (near, far) = if along < 0.0 { ("rightHand", "left") } else { ("leftHand", "right") };
    m.insert(near.into(), "bench".into());
    m.insert("holdWith".into(), far.into());
}

impl Scene {
    pub fn new(v: &Value) -> Result<Self, Error> {
        let m = v.as_object().ok_or_else(|| Error::Scene("a scene must be an object".into()))?;
        const KEYS: [&str; 12] = ["version", "title", "size", "at", "seed", "brief", "style", "light", "camera", "palette", "protect", "things"];
        for k in m.keys() {
            if !KEYS.contains(&k.as_str()) {
                return Err(spec::unknown("part of a scene", k, KEYS));
            }
        }
        if let Some(n) = m.get("version").filter(|n| !n.is_null() && n.as_u64() != Some(crate::VERSION)) {
            return Err(Error::Scene(format!(
                "this scene was written for version {n} of the drawing engine; this one reads version {}",
                crate::VERSION
            )));
        }
        let size = match m.get("size") {
            None | Some(Value::Null) => (1000.0, 1200.0),
            Some(v) => {
                let side = |i: usize| v.get(i).and_then(Value::as_f64).filter(|n| (50.0..=8000.0).contains(n));
                match (side(0), side(1)) {
                    (Some(w), Some(h)) => (w, h),
                    _ => return Err(Error::Scene("`size` must be [width, height] in points, each from 50 to 8000".into())),
                }
            }
        };
        let at = match m.get("at") {
            None | Some(Value::Null) => (0.0, 0.0),
            Some(v) => {
                let n = |i: usize| v.get(i).and_then(Value::as_f64).filter(|n| n.abs() <= 100_000.0);
                match (n(0), n(1)) {
                    (Some(x), Some(y)) => (x, y),
                    _ => return Err(Error::Scene("`at` must be [x, y] in points".into())),
                }
            }
        };
        let seed = match m.get("seed") {
            None | Some(Value::Null) => 1,
            Some(v) => v.as_u64().ok_or_else(|| Error::Scene("`seed` must be a whole number from 0".into()))?,
        };
        let (brief, mut style, mut light, mut camera) = (
            part_or_word(m, "brief", "idea")?,
            part_or_word(m, "style", "family")?,
            part_or_word(m, "light", "time")?,
            part_or_word(m, "camera", "view")?,
        );
        let palette = part_or_word(m, "palette", "name")?;
        for (part, table) in [(&mut style, spec::STYLE), (&mut light, spec::LIGHT), (&mut camera, spec::CAMERA)] {
            spec::tidy(part, &[table]);
        }
        spec::check("brief", &brief, &[spec::BRIEF], &[])?;
        spec::check("style", &style, &[spec::STYLE], &[])?;
        spec::check("light", &light, &[spec::LIGHT], &[])?;
        spec::check("camera", &camera, &[spec::CAMERA], &[])?;
        spec::check("palette", &palette, &[spec::PALETTE], &["roles"])?;
        check_roles(&palette)?;
        let mut things: Vec<Thing> = Vec::new();
        match m.get("things") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) if a.len() <= MAX_THINGS => {
                for v in a {
                    let t = thing(v, &things)?;
                    things.push(t);
                }
            }
            _ => return Err(Error::Scene(format!("`things` must be a list of at most {MAX_THINGS} things"))),
        }
        if things.is_empty() {
            return Err(Error::Scene("a scene needs at least one of `things`".into()));
        }
        let protect = match m.get("protect") {
            None | Some(Value::Null) => BTreeSet::new(),
            Some(v) => v
                .as_array()
                .and_then(|a| a.iter().map(|s| s.as_str().map(str::to_string)).collect::<Option<BTreeSet<_>>>())
                .ok_or_else(|| Error::Scene("`protect` must be a list of thing ids".into()))?,
        };
        imply(&mut things, &light);
        let title = m.get("title").and_then(Value::as_str).unwrap_or("Scene").chars().take(120).collect();
        let s = Self { title, width: size.0, height: size.1, at, seed, brief, style, light, camera, palette, protect, things };
        s.check_links()?;
        Ok(s)
    }

    /// Choose what a new picture leaves open and a later change must not touch: its local colours.
    /// They suit the light it is first drawn in, then belong to the things. Where someone sits stays
    /// too: a change of mood is no change of place.
    pub fn choose(&mut self) {
        // A tree with nothing said about where it is stands outdoors.
        let has = |k: &str| self.first(k).is_some();
        if has("tree") && !["land", "wall", "window", "door", "table"].into_iter().any(has) {
            if let Ok(land) = thing(&json!("land"), &self.things) {
                self.things.insert(0, land);
                imply(&mut self.things, &self.light);
            }
        }
        for t in &mut self.things {
            for k in ["pose", "along"] {
                if let (Some(v), false) = (t.implied.get(k), t.params.contains_key(k)) {
                    t.params.insert(k.into(), v.clone());
                }
            }
        }
        if !self.palette.contains_key("name") {
            let grey = matches!(self.light.get("time").and_then(Value::as_str), Some("rain" | "overcast" | "night" | "morningAfterRain"));
            self.palette.insert("name".into(), if grey { "harbour" } else { "clay" }.into());
        }
    }

    /// Every id a setting names is there, and nothing rests on itself by way of others.
    fn check_links(&self) -> Result<(), Error> {
        let named = |at: String, id: &str| {
            let id = id.split('.').next().unwrap_or(id);
            if self.thing(id).is_some() {
                Ok(())
            } else {
                Err(spec::unknown(&format!("thing for `{at}`"), id, self.things.iter().map(|t| t.id.as_str())))
            }
        };
        for t in &self.things {
            for q in t.kind.params.iter().chain(spec::PLACING).filter(|q| matches!(q.holds, Holds::Thing)) {
                if let Some(id) = t.said(q.name) {
                    named(format!("things.{}.{}", t.id, q.name), id)?;
                }
            }
            let mut at = t;
            for _ in 0..=self.things.len() {
                match at.said("on").or_else(|| at.said("near")).and_then(|i| self.thing(i)) {
                    Some(next) => at = next,
                    None => break,
                }
                if at.id == t.id {
                    return Err(Error::Scene(format!("`{}` rests on or stands near itself by way of other things", t.id)));
                }
            }
        }
        if let Some(id) = self.camera.get("subject").and_then(Value::as_str) {
            named("camera.subject".into(), id)?;
        }
        self.protect.iter().try_for_each(|p| named("protect".into(), p))
    }

    pub fn thing(&self, id: &str) -> Option<&Thing> {
        self.things.iter().find(|t| t.id == id)
    }
    /// A thing by its id, or by its kind when there is only one of that kind.
    pub fn named(&self, word: &str) -> Option<&Thing> {
        self.thing(word).or_else(|| {
            let k = spec::kind(word)?.id;
            let mut of = self.things.iter().filter(|t| t.kind.id == k);
            of.next().filter(|_| of.next().is_none())
        })
    }
    /// The first thing of a kind.
    pub fn first(&self, kind: &str) -> Option<&Thing> {
        self.things.iter().find(|t| t.kind.id == kind)
    }

    /// The scene as JSON, with only what was said.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("version".into(), crate::VERSION.into());
        m.insert("title".into(), self.title.clone().into());
        m.insert("size".into(), json!([self.width, self.height]));
        if self.at != (0.0, 0.0) {
            m.insert("at".into(), json!([self.at.0, self.at.1]));
        }
        m.insert("seed".into(), self.seed.into());
        for (k, v) in [("brief", &self.brief), ("style", &self.style), ("light", &self.light), ("camera", &self.camera), ("palette", &self.palette)] {
            if !v.is_empty() {
                m.insert(k.into(), Value::Object(v.clone()));
            }
        }
        if !self.protect.is_empty() {
            m.insert("protect".into(), json!(self.protect));
        }
        let things = self.things.iter().map(|t| {
            let mut o: Map<String, Value> =
                [("id".to_string(), Value::from(t.id.as_str())), ("kind".to_string(), t.kind.id.into())].into_iter().collect();
            o.extend(t.params.clone());
            Value::Object(o)
        });
        m.insert("things".into(), things.collect());
        Value::Object(m)
    }

    /// The scene with `changes` made: `{path: value}` pairs where a path is `light.time`,
    /// `flowers.2.age`, `vase` (an object of settings) or `things.+` (a new thing), and `null` puts a
    /// setting back to its default. Returns the new scene and the ids it touched.
    pub fn with(&self, changes: &Map<String, Value>) -> Result<Self, Error> {
        let mut v = self.to_json();
        for (path, value) in changes {
            self.set(&mut v, path, value)?;
        }
        Self::new(&v)
    }

    fn set(&self, v: &mut Value, path: &str, value: &Value) -> Result<(), Error> {
        let path = path.strip_prefix("things.").unwrap_or(path);
        let mut keys: Vec<&str> = path.split('.').collect();
        let Some(first) = keys.first().copied().filter(|k| !k.is_empty()) else {
            return Err(Error::Scene("a change needs a path like `vase.height`".into()));
        };
        let whole = v.as_object_mut().ok_or_else(|| Error::Scene("a scene must be an object".into()))?;
        if first == "+" {
            let things = whole.entry("things").or_insert_with(|| json!([]));
            if let Some(a) = things.as_array_mut() {
                a.push(value.clone());
            }
            return Ok(());
        }
        if matches!(first, "title" | "size" | "at" | "seed" | "protect" | "brief" | "style" | "light" | "camera" | "palette") {
            // `style: "ink"` keeps the rest of the style; an object is merged in.
            let word = match first {
                "style" => Some("family"),
                "light" => Some("time"),
                "camera" => Some("view"),
                "palette" => Some("name"),
                "brief" => Some("idea"),
                _ => None,
            };
            if let (Some(w), [_], Value::String(_)) = (word, keys.as_slice(), value) {
                keys.push(w);
            }
            return merge_at(whole, &keys, value, path);
        }
        let things = whole.get_mut("things").and_then(Value::as_array_mut).ok_or_else(|| Error::Scene("the scene has no things".into()))?;
        let named = |id: &str| things.iter().position(|t| t.get("id").and_then(Value::as_str) == Some(id));
        // The kind will do for a name when there is only one of it.
        let only = || {
            let k = spec::kind(first)?.id;
            let mut of = things.iter().enumerate().filter(|(_, t)| t.get("kind").and_then(Value::as_str) == Some(k));
            of.next().filter(|_| of.next().is_none()).map(|(i, _)| i)
        };
        let Some(i) = named(first).or_else(only) else {
            let names: Vec<&str> = self.things.iter().map(|t| t.id.as_str()).chain(["style", "light", "camera", "palette", "brief"]).collect();
            return Err(spec::unknown("thing or part of the scene", first, names));
        };
        if keys.len() == 1 && value.is_null() {
            things.remove(i);
            return Ok(());
        }
        let Some(t) = things.get_mut(i).and_then(Value::as_object_mut) else { return Ok(()) };
        let rest = keys.get(1..).unwrap_or_default();
        // `flowers.3.age` is member 3's setting.
        if let Some(n) = rest.first().filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) {
            let mut k = vec!["members", n];
            k.extend(rest.get(1..).unwrap_or_default());
            return merge_at(t, &k, value, path);
        }
        if rest.is_empty() { merge(t, value, path) } else { merge_at(t, rest, value, path) }
    }
}

fn check_roles(palette: &Map<String, Value>) -> Result<(), Error> {
    let Some(r) = palette.get("roles") else { return Ok(()) };
    let r = r.as_object().ok_or_else(|| Error::Scene("`palette.roles` must be an object of role: \"#rrggbb\"".into()))?;
    for (k, v) in r {
        if !crate::tone::ROLES.iter().any(|q| q.0 == k) {
            return Err(spec::unknown("palette role", k, crate::tone::ROLES.iter().map(|q| q.0)));
        }
        if v.as_str().and_then(Color::from_hex).is_none() {
            return Err(Error::Scene(format!("`palette.roles.{k}` must be a colour as \"#rrggbb\"")));
        }
    }
    Ok(())
}

fn merge(into: &mut Map<String, Value>, value: &Value, path: &str) -> Result<(), Error> {
    let m = value.as_object().ok_or_else(|| Error::Scene(format!("`{path}` takes an object of settings")))?;
    for (k, v) in m {
        merge_at(into, &[k], v, path)?;
    }
    Ok(())
}

fn merge_at(into: &mut Map<String, Value>, keys: &[&str], value: &Value, path: &str) -> Result<(), Error> {
    let [first, rest @ ..] = keys else { return Ok(()) };
    if rest.is_empty() {
        match (into.get_mut(*first), value) {
            (_, Value::Null) => {
                into.remove(*first);
            }
            (Some(Value::Object(old)), Value::Object(_)) => merge(old, value, path)?,
            _ => {
                into.insert((*first).to_string(), value.clone());
            }
        }
        return Ok(());
    }
    let inner = into.entry((*first).to_string()).or_insert_with(|| Value::Object(Map::new()));
    let inner = inner.as_object_mut().ok_or_else(|| Error::Scene(format!("`{path}`: `{first}` has no settings of its own")))?;
    merge_at(inner, rest, value, path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_seat_is_sat_on_and_rain_wets_the_ground() {
        let mut s = Scene::new(&json!({"light": "mưa", "things": ["land", "bench", {"kind": "robot", "on": "bench", "mood": "Lonely", "holds": "boat"}, "boat", "rain"]}))
            .unwrap();
        let r = s.thing("robot").unwrap();
        assert_eq!((r.word("pose"), r.word("mood"), r.said("rightHand"), r.given("along")), ("sit", "defeated", Some("bench"), Some(-0.5)));
        assert_eq!(s.thing("land").unwrap().num("wet"), 0.7);
        assert!(!s.to_json().to_string().contains("along"), "what is only implied is not saved as said");
        s.choose();
        let after = s.with(&json!({"robot.mood": "proud", "light": "morning"}).as_object().unwrap().clone()).unwrap();
        assert_eq!(after.thing("robot").unwrap().given("along"), Some(-0.5), "a change of mood moves nobody");
        assert_eq!(after.palette["name"], "harbour", "a change of light repaints nothing");
        let told = Scene::new(&json!({"things": ["bench", {"kind": "robot", "on": "bench", "pose": "stand"}]})).unwrap();
        assert_eq!(told.thing("robot").unwrap().word("pose"), "stand", "what is said wins");
    }

    use super::*;

    fn vase() -> Scene {
        Scene::new(&json!({"things": ["table", {"kind": "vase", "on": "table"}, {"id": "flowers", "kind": "bouquet", "in": "vase"}]})).unwrap()
    }

    #[test]
    fn a_few_words_make_a_scene() {
        let s = vase();
        assert_eq!(s.things.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["table", "vase", "flowers"]);
        assert_eq!(s.thing("vase").unwrap().num("height"), 21.0);
        let again = Scene::new(&s.to_json()).unwrap();
        assert_eq!(again.to_json(), s.to_json());
    }

    #[test]
    fn changes_reach_one_setting_and_null_undoes_it() {
        let s = vase();
        let c = json!({"flowers.2.age": 0.9, "vase": {"height": 30}, "style": "ink", "light.time": "morning"});
        let t = s.with(c.as_object().unwrap()).unwrap();
        assert_eq!(t.thing("flowers").unwrap().member(2).given("age"), Some(0.9));
        assert_eq!(t.thing("vase").unwrap().num("height"), 30.0);
        assert_eq!(t.style.get("family").unwrap(), "ink");
        let back = t.with(json!({"vase.height": null}).as_object().unwrap()).unwrap();
        assert_eq!(back.thing("vase").unwrap().num("height"), 21.0);
        assert!(back.with(json!({"vaze.height": 3}).as_object().unwrap()).unwrap_err().to_string().contains("vase"));
    }

    #[test]
    fn unknown_things_are_said_to_be_unknown() {
        let e = Scene::new(&json!({"things": [{"kind": "helicopter"}]})).unwrap_err();
        assert!(matches!(&e, Error::Unknown { word, .. } if word == "helicopter"));
        assert!(e.to_string().contains("solid"));
    }

    #[test]
    fn broken_links_and_circles_are_refused() {
        assert!(Scene::new(&json!({"things": [{"kind": "vase", "on": "shelf"}]})).is_err());
        assert!(Scene::new(&json!({"things": [{"id": "a", "kind": "vase", "on": "b"}, {"id": "b", "kind": "vase", "on": "a"}]})).is_err());
    }
}
