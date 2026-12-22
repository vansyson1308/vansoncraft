//! What a scene may say: every kind of thing with its settings, each with a type, limits, a default
//! and one line on what it does. The tables check scenes, fill defaults, answer the capability
//! query and write the reference, so the four can't disagree.

use serde_json::{Map, Value, json};

use crate::Error;

/// What a setting holds.
#[derive(Clone, Copy, Debug)]
pub enum Holds {
    /// A number within limits. A default of NaN means "worked out from the scene".
    Num(f64, f64, f64),
    /// One of a few words; the first is the default.
    Word(&'static [&'static str]),
    /// Several of a few words.
    Words(&'static [&'static str]),
    Switch(bool),
    /// `#rrggbb`; by default the palette's colour for the part.
    Color,
    Text,
    /// Another thing's id.
    Thing,
    /// Pairs of numbers.
    Pairs,
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub name: &'static str,
    pub holds: Holds,
    pub doc: &'static str,
}

pub const AUTO: f64 = f64::NAN;

const fn p(name: &'static str, holds: Holds, doc: &'static str) -> Param {
    Param { name, holds, doc }
}
const fn num(name: &'static str, min: f64, max: f64, default: f64, doc: &'static str) -> Param {
    p(name, Holds::Num(min, max, default), doc)
}
const fn word(name: &'static str, of: &'static [&'static str], doc: &'static str) -> Param {
    p(name, Holds::Word(of), doc)
}

/// A kind of thing a scene can hold.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub id: &'static str,
    pub doc: &'static str,
    /// Other words for it, in English and Vietnamese.
    pub also: &'static [&'static str],
    pub params: &'static [Param],
    /// Settings its numbered members take (`members: {"2": {…}}`), when it has members.
    pub members: &'static [Param],
}

/// Settings every thing takes: where it is, said by relationship first.
pub const PLACING: &[Param] = &[
    p("on", Holds::Thing, "id of what it rests on; its height follows"),
    p("near", Holds::Thing, "id of what it is beside"),
    word("side", &["right", "left", "front", "behind"], "which side of `near`"),
    num("gap", -200.0, 2000.0, 6.0, "cm between it and `near`"),
    num("along", -1.0, 1.0, AUTO, "where along what it rests on: −1 its left end, 0 the middle, 1 its right end"),
    num("x", -5000.0, 5000.0, AUTO, "cm to the right of the scene's middle, instead of a relationship"),
    num("y", -500.0, 5000.0, AUTO, "cm above the ground, instead of `on`"),
    num("z", -20000.0, 2000.0, AUTO, "cm towards the viewer (negative: farther away)"),
    num("emphasis", -1.0, 1.0, 0.0, "how much it asks to be looked at: above 0 parts its colours from what is around it, below 0 lets it sink back"),
    num("turn", -360.0, 360.0, AUTO, "degrees it is turned to the viewer's right (0 faces the viewer)"),
];

pub const FLOWERS: &[&str] = &["daisy", "cosmos", "poppy", "bell", "spike", "umbel", "grass", "bud"];

const FLOWER_MEMBER: &[Param] = &[
    p("species", Holds::Word(FLOWERS), "this one's kind"),
    num("age", 0.0, 1.0, AUTO, "0 just open, 0.5 full, 1 withering: petals droop, curl, darken and drop"),
    num("weight", 0.2, 4.0, AUTO, "how heavy the head is for its stem: more bends it further"),
    num("bend", 0.0, 1.0, AUTO, "how far it gives way towards the table"),
    num("direction", -180.0, 180.0, AUTO, "degrees round the vase it leans (−90 left, 90 right, 0 to the viewer)"),
    num("tilt", 0.0, 80.0, AUTO, "degrees it leans out from upright where it leaves the vase"),
    num("length", 4.0, 200.0, AUTO, "cm of stem above the rim"),
    num("size", 0.3, 3.0, 1.0, "scale of the head"),
    p("color", Holds::Color, "petal colour"),
    p("gone", Holds::Switch(false), "leave it out"),
];

const LIMB: &[&str] = &["auto", "rest", "knee", "bench", "hold", "reach", "raise", "chin", "hip", "point", "knock", "wave", "hang", "carry", "fold"];

const FIGURE_PARAMS: &[Param] = &[
    word("build", &["child", "robot", "adult", "elder"], "body type and proportions"),
    num("height", 20.0, 400.0, AUTO, "standing height in cm"),
    num("heads", 2.0, 8.5, AUTO, "standing height in heads: fewer is rounder and younger"),
    word("pose", &["stand", "sit", "walk", "run", "crouch", "lean"], "what the body is doing"),
    word(
        "mood",
        &["calm", "waiting", "defeated", "hopeful", "hesitant", "curious", "proud", "tired", "joyful", "afraid"],
        "what the body says: sets spine, head, shoulders and feet together",
    ),
    num("moodAmount", 0.0, 1.5, 1.0, "how strongly the mood shows"),
    num("lean", -45.0, 45.0, AUTO, "degrees the trunk leans forward"),
    num("curl", -30.0, 70.0, AUTO, "degrees the back is rounded"),
    num("sway", -30.0, 30.0, AUTO, "degrees the trunk leans to its own left or right"),
    num("headNod", -45.0, 60.0, AUTO, "degrees the head looks down"),
    num("headTurn", -80.0, 80.0, AUTO, "degrees the head turns (positive: to the picture's right)"),
    num("headTilt", -35.0, 35.0, AUTO, "degrees the head tips to one side"),
    num("shoulders", -1.0, 1.0, AUTO, "how uneven the shoulders are (positive: the picture's left one lower)"),
    p("leftHand", Holds::Word(LIMB), "what the hand on the picture's left does"),
    p("rightHand", Holds::Word(LIMB), "what the hand on the picture's right does"),
    p("holds", Holds::Thing, "id of what a hand holds"),
    p("holdWith", Holds::Word(&["right", "left", "both"]), "the hand that holds it, as seen in the picture"),
    p("looksAt", Holds::Thing, "id of what the head turns to"),
    num("stride", 0.0, 1.6, AUTO, "how far the feet are apart when walking"),
    num("feetSwing", -40.0, 40.0, AUTO, "degrees hanging feet swing forward"),
    p("glow", Holds::Switch(true), "robot: the small light in its chest"),
    p("antenna", Holds::Switch(true), "robot: the bent aerial"),
    word("hair", &["auto", "short", "bob", "bun", "none"], "a person's hair"),
    p("hairColor", Holds::Color, "colour of the hair; an elder's is pale of itself"),
    word("wears", &["coat", "shirt", "dress"], "a person's clothes"),
    p("color", Holds::Color, "main colour (palette role `body`)"),
    p("color2", Holds::Color, "second colour (palette role `body2`)"),
];

/// Every kind, in the order the capability list shows them.
pub const KINDS: &[Kind] = &[
    Kind {
        id: "vase",
        doc: "A turned vessel built round an axis: foot, body, shoulder, neck and rim from one profile",
        also: &["pot", "jar", "vessel", "bottle", "bowl", "jug", "lọ", "lọ hoa", "bình", "bình hoa", "chậu"],
        params: &[
            word("form", &["shouldered", "round", "bottle", "tall", "bowl", "cup"], "starting profile"),
            num("height", 2.0, 200.0, 21.0, "cm"),
            num("width", 1.0, 200.0, AUTO, "cm across the widest part"),
            num("neck", 0.05, 1.5, AUTO, "neck width as a share of the widest part"),
            num("lip", 0.05, 1.6, AUTO, "rim width as a share of the widest part"),
            num("shoulder", 0.1, 0.95, AUTO, "how high the widest part sits (0 foot, 1 rim)"),
            num("foot", 0.1, 1.0, AUTO, "foot width as a share of the widest part"),
            p("profile", Holds::Pairs, "your own profile instead: [height 0–1, radius 0–1] pairs from foot to rim"),
            word("material", &["ceramic", "porcelain", "earthenware"], "how it takes light: glazed over bare clay, all glazed, or bare"),
            num("glaze", 0.0, 1.0, AUTO, "share of the height the glaze covers, from the rim down"),
            num("rings", 0.0, 1.0, 0.4, "throwing rings left by the potter's hand"),
            p("color", Holds::Color, "glaze colour (palette role `glaze`)"),
            p("clay", Holds::Color, "clay colour (palette role `vessel`)"),
        ],
        members: &[],
    },
    Kind {
        id: "bouquet",
        doc: "Cut flowers standing in a vessel: every stem leaves the rim, leans, and bends under its own head",
        also: &["flowers", "flower", "wildflowers", "hoa", "bó hoa", "bông hoa"],
        params: &[
            p("in", Holds::Thing, "id of the vessel (the first vase when left out)"),
            num("count", 1.0, 24.0, 10.0, "how many stems"),
            p("species", Holds::Words(FLOWERS), "the mix, most important first"),
            num("height", 4.0, 300.0, AUTO, "cm the tallest stands above the rim"),
            num("spread", 0.0, 1.5, 0.7, "how far they fan out"),
            num("lean", -1.0, 1.0, AUTO, "where the group leans (−1 left, 1 right); by itself, towards the light"),
            num("age", 0.0, 1.0, 0.35, "how old the group is on the whole"),
            num("leaves", 0.0, 1.0, 0.6, "how leafy the stems are"),
            num("variety", 0.0, 1.0, 0.6, "how much they differ from each other"),
            p("color", Holds::Color, "the main petals (palette role `petal`)"),
            p("color2", Holds::Color, "the second petals (palette role `petal2`)"),
            p("accent", Holds::Color, "the one strongest flower (palette role `accent`)"),
        ],
        members: FLOWER_MEMBER,
    },
    Kind {
        id: "petals",
        doc: "Petals that have dropped and lie where they fell",
        also: &["petal", "fallen", "cánh hoa", "cánh hoa rơi"],
        params: &[
            num("count", 1.0, 12.0, 2.0, "how many"),
            num("scatter", 0.0, 60.0, 9.0, "cm they lie apart"),
            num("size", 0.3, 5.0, 1.0, "scale"),
            p("color", Holds::Color, "palette role `accent`"),
        ],
        members: &[],
    },
    Kind {
        id: "table",
        doc: "A wooden table top seen from above its edge, in planks with grain",
        also: &["desk", "bàn", "bàn gỗ"],
        params: &[
            num("width", 20.0, 1000.0, 190.0, "cm"),
            num("depth", 20.0, 500.0, 78.0, "cm front to back"),
            num("height", 5.0, 150.0, 74.0, "cm from the floor"),
            num("planks", 1.0, 12.0, 4.0, "boards across the depth"),
            num("wear", 0.0, 1.0, 0.5, "grain, knots and marks of use"),
            p("color", Holds::Color, "palette role `ground`"),
        ],
        members: &[],
    },
    Kind {
        id: "wall",
        doc: "The room's back wall, with a floor below it when nothing hides it",
        also: &["room", "tường", "căn phòng"],
        params: &[
            p("floor", Holds::Switch(true), "draw a floor"),
            p("color", Holds::Color, "palette role `wall`"),
            num("wear", 0.0, 1.0, 0.0, "marks in the plaster"),
        ],
        members: &[],
    },
    Kind {
        id: "window",
        doc: "A window in the back wall; when the sun stands behind it, its light falls across what is in front",
        also: &["cửa sổ", "khung cửa sổ"],
        params: &[
            num("width", 10.0, 500.0, 74.0, "cm"),
            num("height", 10.0, 500.0, 96.0, "cm"),
            num("columns", 1.0, 6.0, 2.0, "panes across"),
            num("rows", 1.0, 6.0, 3.0, "panes down"),
            p("curtain", Holds::Switch(false), "a light curtain at one side"),
            p("beam", Holds::Switch(true), "the patch of sun it throws"),
            word("outlook", &["garden", "light"], "what is outside, simply"),
            p("color", Holds::Color, "frame colour"),
        ],
        members: &[],
    },
    Kind {
        id: "door",
        doc: "A closed door in its frame, with a handle and a line of light under it",
        also: &["cửa", "cánh cửa"],
        params: &[
            num("width", 30.0, 300.0, 86.0, "cm"),
            num("height", 60.0, 500.0, 206.0, "cm"),
            num("ajar", 0.0, 1.0, 0.0, "how far it stands open"),
            p("light", Holds::Switch(true), "light from the room behind it, under the door"),
            p("color", Holds::Color, "palette role `cloth`"),
        ],
        members: &[],
    },
    Kind {
        id: "bench",
        doc: "A long slatted bench that carries whoever sits on it",
        also: &["ghế dài", "ghế băng", "băng ghế"],
        params: &[
            num("length", 40.0, 800.0, 230.0, "cm"),
            num("height", 10.0, 100.0, 46.0, "cm to the seat"),
            num("depth", 15.0, 120.0, 44.0, "cm"),
            p("back", Holds::Switch(true), "a back rest"),
            num("wear", 0.0, 1.0, 0.4, "grain and marks of use"),
            p("color", Holds::Color, "palette role `wood`"),
        ],
        members: &[],
    },
    Kind {
        id: "chair",
        doc: "A wooden chair; age makes it lean, wear and lose what it had",
        also: &["ghế", "cái ghế"],
        params: &[
            num("seat", 15.0, 90.0, 45.0, "cm to the seat"),
            num("width", 20.0, 150.0, 44.0, "cm"),
            num("back", 0.0, 150.0, 48.0, "cm the back rises over the seat"),
            num("age", 0.0, 1.0, 0.5, "0 new, 1 very old: worn seat, a slat out of line, a leg that has given"),
            p("cushion", Holds::Switch(false), "a cushion that keeps the dent of whoever sat there"),
            p("color", Holds::Color, "palette role `wood`"),
        ],
        members: &[],
    },
    Kind {
        id: "figure",
        doc: "Someone: a small robot or a person, posed as one gesture, balanced over what carries them",
        also: &["person", "character", "robot", "child", "man", "woman", "người", "nhân vật", "rô bốt", "đứa trẻ", "em bé", "cậu bé", "cô bé"],
        params: FIGURE_PARAMS,
        members: &[],
    },
    Kind {
        id: "cat",
        doc: "A cat: crouched to jump, or sitting",
        also: &["mèo", "con mèo"],
        params: &[
            word("pose", &["sit", "crouch"], "`crouch` gathers the haunches to jump"),
            num("height", 8.0, 80.0, 25.0, "cm at the shoulder"),
            num("tension", 0.0, 1.0, 0.7, "how far the crouch is wound up"),
            p("faces", Holds::Word(&["right", "left"]), "which way it looks"),
            p("looksAt", Holds::Thing, "id of what it has its eye on"),
            p("color", Holds::Color, "palette role `body`"),
        ],
        members: &[],
    },
    Kind {
        id: "boat",
        doc: "A folded paper boat",
        also: &["paperBoat", "thuyền giấy", "chiếc thuyền giấy"],
        params: &[
            num("size", 2.0, 200.0, 20.0, "cm long"),
            num("wet", 0.0, 1.0, 0.0, "how soaked: the paper sags and darkens from below"),
            p("color", Holds::Color, "palette role `paper`"),
        ],
        members: &[],
    },
    Kind {
        id: "umbrella",
        doc: "An open umbrella; a figure `holds` it, and it covers a dry patch and leaves the rest to the rain",
        also: &["ô", "dù", "cái ô", "chiếc ô", "cây dù"],
        params: &[
            num("size", 20.0, 300.0, 104.0, "cm across"),
            p("over", Holds::Thing, "id of whom it shelters most: it leans to them, and whoever holds it may get wet"),
            num("tilt", -60.0, 60.0, AUTO, "degrees it leans (positive: to the right)"),
            num("ribs", 5.0, 12.0, 8.0, "panels"),
            p("color", Holds::Color, "palette role `cloth`"),
        ],
        members: &[],
    },
    Kind {
        id: "bag",
        doc: "A soft bag that sags with what is in it",
        also: &["sack", "backpack", "suitcase", "túi", "ba lô", "bao"],
        params: &[
            num("size", 5.0, 300.0, 60.0, "cm tall"),
            num("weight", 0.0, 1.0, 0.7, "how heavy: it bulges low and pulls its strap tight"),
            p("color", Holds::Color, "palette role `cloth`"),
        ],
        members: &[],
    },
    Kind {
        id: "tree",
        doc: "A tree grown from its trunk outward: branches fork, taper and answer the wind",
        also: &["cây", "cái cây"],
        params: &[
            num("height", 20.0, 3000.0, 420.0, "cm"),
            num("wind", -1.0, 1.0, 0.0, "the wind it has grown up in and stands in now (negative: blowing left)"),
            num("leaves", 0.0, 1.0, 0.7, "how much leaf it carries"),
            num("age", 0.0, 1.0, 0.6, "a thicker, more twisted trunk"),
            p("color", Holds::Color, "leaves (palette role `leaf`)"),
            p("bark", Holds::Color, "palette role `wood`"),
        ],
        members: &[],
    },
    Kind {
        id: "land",
        doc: "Open ground to the horizon, with grass, a cliff edge, the sea or wet paving",
        also: &["ground", "floor", "street", "coast", "field", "mặt đất", "đường phố", "bờ biển", "cánh đồng"],
        params: &[
            word("is", &["paving", "grass", "coast", "plain"], "what the ground is"),
            num("wet", 0.0, 1.0, 0.0, "standing water: things are mirrored in it"),
            num("grass", 0.0, 1.0, 0.5, "how much grass stands up from it"),
            p("skyline", Holds::Word(&["none", "town", "hills", "trees"]), "what stands far off"),
            num("wind", -1.0, 1.0, 0.0, "how the grass is blown"),
            p("color", Holds::Color, "palette role `ground`"),
        ],
        members: &[],
    },
    Kind {
        id: "rain",
        doc: "Falling rain in depth, with splashes where it lands; it stays off what an umbrella covers",
        also: &["mưa", "cơn mưa"],
        params: &[num("amount", 0.0, 1.0, 0.5, "how hard"), num("wind", -1.0, 1.0, -0.2, "slant (negative: blown to the left)")],
        members: &[],
    },
    Kind {
        id: "solid",
        doc: "A plain solid to stand in for a thing the engine has no drawing knowledge of: finish it with the drawing tools",
        also: &["box", "cylinder", "ball", "cone", "sphere", "cube", "hộp", "khối"],
        params: &[
            word("shape", &["box", "cylinder", "ball", "cone"], "which"),
            num("width", 0.5, 3000.0, 20.0, "cm"),
            num("height", 0.5, 3000.0, 20.0, "cm"),
            num("depth", 0.5, 3000.0, AUTO, "cm (as wide as it is by default)"),
            num("round", 0.0, 1.0, 0.1, "how rounded a box's edges are"),
            p("stands", Holds::Text, "what it stands in for"),
            p("color", Holds::Color, "palette role `stone`"),
        ],
        members: &[],
    },
    Kind {
        id: "mark",
        doc: "An exact geometric mark on a grid: true circles and straight lines, never roughened",
        also: &["logo", "biểu tượng"],
        params: &[
            word("idea", &["orbit", "leaf", "peak", "link", "wave", "sunrise"], "the construction"),
            num("size", 4.0, 2000.0, 100.0, "cm across"),
            num("weight", 0.05, 0.4, 0.16, "line weight as a share of the size"),
            num("parts", 2.0, 12.0, 3.0, "how many repeats, where the construction has them"),
            p("color", Holds::Color, "palette role `ink`"),
            p("color2", Holds::Color, "palette role `accent`"),
        ],
        members: &[],
    },
];

pub const STYLE: &[Param] = &[
    word(
        "family",
        &["narrative", "ink", "minimal"],
        "narrative: painted shapes in warm light; ink: expressive line and hatching; minimal: few exact shapes",
    ),
    num("line", 0.0, 1.0, AUTO, "how much contour line there is"),
    num("hatch", 0.0, 1.0, AUTO, "how much shade is hatched along the form"),
    num("detail", 0.0, 1.0, 0.7, "how much secondary detail: lowering it drops the least important first"),
    num("organic", 0.0, 1.0, 0.6, "how much living things and hand-drawn lines vary; 0 is exact"),
];

pub const LIGHT: &[Param] = &[
    p(
        "time",
        Holds::Word(&["studio", "lateAfternoon", "morning", "noon", "overcast", "rain", "morningAfterRain", "dusk", "night"]),
        "a named light: direction, colours and air together",
    ),
    num("azimuth", -180.0, 180.0, AUTO, "degrees round to the light (−90 left, 0 behind the viewer, 90 right, ±180 behind the scene)"),
    num("elevation", 2.0, 90.0, AUTO, "degrees up"),
    num("strength", 0.0, 3.0, 1.0, "scale of the key light"),
    num("fill", 0.0, 3.0, 1.0, "scale of the light in the shadows"),
    p("color", Holds::Color, "colour of the key light"),
    p("ambient", Holds::Color, "colour of the light in the shadows"),
    num("air", 0.0, 10.0, 1.0, "scale of the haze that parts near from far"),
    num("softness", 0.0, 1.0, AUTO, "0 hard-edged shadows, 1 hardly any edge"),
];

pub const CAMERA: &[Param] = &[
    p("subject", Holds::Thing, "id of the thing the picture is about (the first figure, vase… when left out)"),
    word("view", &["eye", "low", "high", "top"], "eye level, looking up, looking down, or steeply down"),
    num("height", -500.0, 3000.0, AUTO, "cm the eye is above the subject's middle, instead of `view`"),
    num("distance", 10.0, 20000.0, AUTO, "cm to the subject: nearer is more dramatic"),
    num("azimuth", -80.0, 80.0, 0.0, "degrees the view goes round to the right"),
    num("pitch", -30.0, 60.0, 0.0, "degrees the camera itself is tipped down (0 keeps uprights upright)"),
    num("placeX", 0.05, 0.95, AUTO, "where the subject's middle sits across the picture (0 left, 1 right)"),
    num("placeY", 0.05, 0.95, AUTO, "where it sits down the picture (0 top, 1 bottom)"),
    num("fill", 0.03, 1.5, AUTO, "how much of the picture's height the subject takes"),
    word("projection", &["perspective", "parallel"], "parallel has no vanishing points"),
];

pub const BRIEF: &[Param] = &[
    p("idea", Holds::Text, "what was asked for"),
    p("premise", Holds::Text, "the story in one sentence"),
    p("before", Holds::Text, "what just happened"),
    p("after", Holds::Text, "what may happen next"),
    p("feeling", Holds::Text, "what a viewer should feel"),
    p("focus", Holds::Text, "what is seen first"),
    p("leaveOut", Holds::Text, "what is left out on purpose"),
];

/// The palette's settings besides `roles`.
pub const PALETTE: &[Param] = &[p("name", Holds::Word(&["clay", "harbour", "meadow", "ochre", "mono"]), "a named palette")];

/// Things that sound like a kind, or are one.
pub fn kind(word: &str) -> Option<&'static Kind> {
    let w = word.trim();
    KINDS.iter().find(|k| k.id.eq_ignore_ascii_case(w)).or_else(|| {
        let low = w.to_lowercase();
        KINDS.iter().find(|k| k.also.iter().any(|a| a.to_lowercase() == low))
    })
}

/// What an alias also says about the thing: `robot` is a figure of that build.
pub fn implied(word: &str) -> Option<(&'static str, &'static str)> {
    Some(match word.trim().to_lowercase().as_str() {
        "robot" | "rô bốt" => ("build", "robot"),
        "person" | "man" | "woman" | "người" => ("build", "adult"),
        "bottle" => ("form", "bottle"),
        "bowl" => ("form", "bowl"),
        "box" | "cube" | "hộp" => ("shape", "box"),
        "cylinder" => ("shape", "cylinder"),
        "ball" | "sphere" => ("shape", "ball"),
        "cone" => ("shape", "cone"),
        "coast" | "bờ biển" => ("is", "coast"),
        "field" | "cánh đồng" => ("is", "grass"),
        "street" | "đường phố" => ("is", "paving"),
        _ => return None,
    })
}

/// Edit distance, for "did you mean".
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().take(40).collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().take(40).enumerate() {
        let mut before = i;
        let mut left = i + 1;
        if let Some(r) = row.first_mut() {
            *r = left;
        }
        for (y, r) in b.iter().zip(row.iter_mut().skip(1)) {
            let v = (*r + 1).min(left + 1).min(before + usize::from(x != *y));
            before = *r;
            left = v;
            *r = v;
        }
    }
    row.last().copied().unwrap_or(0)
}

/// The nearest of `of` to `word`, when it is near enough to be what was meant.
pub fn nearest<'a>(word: &str, of: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let w = word.to_lowercase();
    of.into_iter()
        .map(|o| (distance(&w, &o.to_lowercase()), o))
        .min_by_key(|(d, _)| *d)
        .filter(|(d, o)| *d <= (o.chars().count() / 3).max(1) + 1)
        .map(|(_, o)| o)
}

pub fn unknown<'a>(what: &str, word: &str, of: impl IntoIterator<Item = &'a str> + Clone) -> Error {
    let all: Vec<&str> = of.clone().into_iter().collect();
    let hint = nearest(word, of).map_or_else(String::new, |n| format!(" Did you mean `{n}`?"));
    Error::Scene(format!("no {what} `{word}`.{hint} There are: {}.", all.join(", ")))
}

/// Everyday words, in English and Vietnamese, for the words settings take.
const SAME: &[(&str, &[&str])] = &[
    ("elder", &["old", "elderly", "senior", "aged", "grandmother", "grandma", "grandfather", "grandpa", "già", "lớn tuổi", "ông", "bà"]),
    ("adult", &["grown", "grown-up", "middle-aged", "người lớn", "trưởng thành"]),
    ("defeated", &["sad", "lonely", "depressed", "dejected", "sorrowful", "heartbroken", "melancholy", "buồn", "buồn bã", "cô đơn", "thất vọng"]),
    ("waiting", &["wait", "patient", "longing", "expecting", "đợi", "chờ", "chờ đợi", "đang đợi", "mong chờ"]),
    ("hopeful", &["hope", "expectant", "optimistic", "hy vọng", "hi vọng"]),
    ("calm", &["neutral", "peaceful", "relaxed", "serene", "content", "tender", "gentle", "quiet", "bình yên", "bình thản", "thư thái", "dịu dàng"]),
    ("hesitant", &["nervous", "unsure", "shy", "anxious", "uncertain", "worried", "do dự", "ngập ngừng", "lo lắng", "ngại ngùng"]),
    ("curious", &["interested", "wondering", "thoughtful", "searching", "looking", "seeking", "tò mò", "tìm kiếm", "đang tìm"]),
    ("proud", &["confident", "brave", "determined", "tự hào", "tự tin", "kiêu hãnh"]),
    ("tired", &["exhausted", "weary", "sleepy", "mệt", "mệt mỏi", "kiệt sức"]),
    ("joyful", &["happy", "excited", "cheerful", "playful", "vui", "vui vẻ", "hạnh phúc", "phấn khích"]),
    ("afraid", &["scared", "frightened", "fearful", "sợ", "sợ hãi"]),
    ("sit", &["sitting", "seated", "ngồi"]),
    ("stand", &["standing", "đứng"]),
    ("walk", &["walking", "đi", "đi bộ", "bước đi"]),
    ("run", &["running", "chạy"]),
    ("crouch", &["crouching", "crouched", "jump", "jumping", "cúi", "khom"]),
    ("lean", &["leaning", "dựa", "tựa"]),
    ("lateAfternoon", &["afternoon", "late afternoon", "sunset", "golden hour", "goldenhour", "chiều", "chiều muộn", "buổi chiều", "hoàng hôn"]),
    ("morning", &["sunrise", "dawn", "early morning", "sáng", "buổi sáng", "bình minh"]),
    ("noon", &["midday", "day", "daylight", "sunny", "trưa", "buổi trưa", "nắng"]),
    ("overcast", &["cloudy", "grey", "gray", "foggy", "nhiều mây", "âm u"]),
    ("rain", &["rainy", "raining", "storm", "mưa", "trời mưa"]),
    ("morningAfterRain", &["after rain", "after the rain", "morning after rain", "sau mưa", "sáng sau mưa", "sau cơn mưa"]),
    ("dusk", &["evening", "early evening", "nightfall", "twilight", "chạng vạng", "chập tối"]),
    ("night", &["midnight", "moonlight", "đêm", "ban đêm", "buổi tối"]),
    ("ink", &["pen", "sketch", "line", "pen and ink", "mực", "bút mực", "nét mực"]),
    ("minimal", &["minimalist", "flat", "simple", "tối giản"]),
    ("narrative", &["storybook", "illustration", "painterly", "minh họa", "kể chuyện"]),
];

/// Other names people give a setting, and the setting. One counts only where a thing has the
/// setting and none under the other name.
const NAMED: &[(&str, &[&str])] = &[
    ("near", &["under", "beneath", "below", "beside", "by", "nextTo", "next to", "with", "around", "dưới", "cạnh", "bên cạnh", "gần"]),
    ("on", &["onTop", "onTopOf", "sitsOn", "standsOn", "restsOn", "trên"]),
    ("holds", &["holding", "carries", "carrying", "hold", "carry", "cầm", "mang"]),
    ("looksAt", &["lookingAt", "looks", "looking", "lookAt", "watches", "watching", "faces", "facing", "gaze", "nhìn"]),
    ("mood", &["feeling", "feels", "emotion", "expression", "cảm xúc", "tâm trạng"]),
    ("pose", &["posture", "action", "doing", "stance", "tư thế", "dáng"]),
    ("color", &["colour", "fill", "màu"]),
    ("wind", &["bent", "bend", "lean", "windswept", "windblown", "leaning"]),
    ("build", &["age", "body", "tuổi"]),
    ("age", &["old", "aged", "weathered", "già", "cũ"]),
];

/// `behind: x` and its like: beside x, on that side.
const SIDES: &[(&str, &[&str])] = &[
    ("behind", &["behind", "phía sau"]),
    ("front", &["inFrontOf", "in front of", "phía trước"]),
    ("left", &["leftOf", "left of", "toTheLeftOf", "bên trái"]),
    ("right", &["rightOf", "right of", "toTheRightOf", "bên phải"]),
];

/// Colours by name, as paint rather than as light: a "red" umbrella is not a warning sign.
const PAINTS: &[(&str, &[&str])] = &[
    ("#b5382f", &["red", "đỏ"]),
    ("#cf7336", &["orange", "cam"]),
    ("#dcae45", &["yellow", "gold", "golden", "vàng"]),
    ("#5f8048", &["green", "xanh lá"]),
    ("#3f7f7c", &["teal", "turquoise", "xanh ngọc"]),
    ("#3f6590", &["blue", "xanh", "xanh dương"]),
    ("#2c3b57", &["navy", "dark blue", "xanh đậm"]),
    ("#8db2cc", &["light blue", "sky blue", "xanh nhạt"]),
    ("#74588c", &["purple", "violet", "tím"]),
    ("#d58c98", &["pink", "hồng"]),
    ("#7b5438", &["brown", "nâu"]),
    ("#d8c4a0", &["beige", "tan", "cream", "kem", "be"]),
    ("#f0ece2", &["white", "trắng"]),
    ("#8b8c8a", &["gray", "grey", "xám"]),
    ("#2b2a2c", &["black", "đen"]),
];

fn listed(of: &[(&'static str, &[&str])], word: &str) -> Option<&'static str> {
    let low = word.trim().to_lowercase();
    of.iter().find(|(_, also)| also.iter().any(|w| w.to_lowercase() == low)).map(|s| s.0)
}

/// The one setting that has `w` among its words, and its own word for it; `None` where two do.
fn only_taker(tables: &[&[Param]], w: &str) -> Option<(&'static str, &'static str)> {
    let mut takes = tables.iter().flat_map(|t| t.iter()).filter_map(|o| match o.holds {
        Holds::Word(of) => own_word(of, w).map(|w| (o.name, w)),
        _ => None,
    });
    takes.next().filter(|_| takes.next().is_none())
}

/// The table's own word for `w`, if it has one.
fn own_word(of: &[&'static str], w: &str) -> Option<&'static str> {
    let low = w.trim().to_lowercase();
    let same = || SAME.iter().filter(|(o, _)| of.contains(o)).find(|(_, also)| also.contains(&low.as_str())).map(|s| s.0);
    of.iter().copied().find(|o| o.to_lowercase() == low).or_else(same)
}

/// What was plainly meant, put the way the tables have it: other names of a setting, everyday
/// words for a choice, colours by name, `true` for an amount, and a word given to the setting
/// beside its own (a cat's `mood: "sitting"` is its pose).
pub fn tidy(given: &mut Map<String, Value>, tables: &[&[Param]]) {
    let find = |name: &str| tables.iter().flat_map(|t| t.iter()).find(|q| q.name == name);
    let strange: Vec<String> = given.keys().filter(|k| find(k).is_none()).cloned().collect();
    for k in strange {
        let side = listed(SIDES, &k).filter(|_| find("side").is_some());
        let Some(name) = side.map(|_| "near").or_else(|| listed(NAMED, &k)).filter(|n| find(n).is_some()) else {
            // A cat has no `mood`, but "sitting" given as one is a pose it knows.
            let known = listed(NAMED, &k).is_some() || NAMED.iter().any(|(n, _)| *n == k);
            let word = given.get(&k).and_then(Value::as_str).map(str::to_string);
            let to = word.filter(|_| known).and_then(|w| only_taker(tables, &w));
            if let Some((to, word)) = to.filter(|(to, _)| !given.contains_key(*to)) {
                given.remove(&k);
                given.insert(to.into(), word.into());
            }
            continue;
        };
        let Some(mut v) = given.remove(&k) else { continue };
        if let (true, Some(years)) = (name == "build", v.as_f64()) {
            v = if years < 14.0 {
                "child"
            } else if years > 62.0 {
                "elder"
            } else {
                "adult"
            }
            .into();
        }
        given.insert(name.into(), v);
        if let Some(side) = side {
            given.insert("side".into(), side.into());
        }
    }
    // "Grey" is a colour of hair, not a cut.
    if let Some(c) = given.get("hair").and_then(Value::as_str).and_then(|w| listed(PAINTS, w)).filter(|_| find("hairColor").is_some()) {
        given.remove("hair");
        given.entry("hairColor").or_insert_with(|| c.into());
    }
    let mut moves: Vec<(&str, &str, &str)> = Vec::new();
    for q in tables.iter().flat_map(|t| t.iter()) {
        let Some(v) = given.get_mut(q.name) else { continue };
        match (q.holds, &*v) {
            (Holds::Word(of), Value::String(w)) if !of.contains(&w.as_str()) => match own_word(of, w) {
                Some(o) => *v = o.into(),
                None => {
                    // Only where one other setting takes it: which hand knocks has to be said.
                    if let Some((to, word)) = only_taker(tables, w) {
                        moves.push((q.name, to, word));
                    }
                }
            },
            (Holds::Color, Value::String(w)) => {
                if let Some(c) = listed(PAINTS, w) {
                    *v = c.into();
                }
            }
            (Holds::Num(lo, hi, _), Value::Bool(b)) if lo <= 0.0 && hi <= 1.0 => *v = if *b { 0.7.into() } else { 0.0.into() },
            _ => {}
        }
    }
    for (from, to, word) in moves {
        if !given.contains_key(to) {
            given.remove(from);
            given.insert(to.into(), word.into());
        }
    }
}

/// Check `given` against a table; `at` says where it stands ("things.vase").
pub fn check(at: &str, given: &Map<String, Value>, tables: &[&[Param]], also: &[&str]) -> Result<(), Error> {
    for (k, v) in given {
        if also.contains(&k.as_str()) {
            continue;
        }
        let Some(q) = tables.iter().flat_map(|t| t.iter()).find(|q| q.name == k) else {
            let names: Vec<&str> = tables.iter().flat_map(|t| t.iter()).map(|q| q.name).chain(also.iter().copied()).collect();
            return Err(elsewhere(unknown(&format!("setting of {at}"), k, names), k, v, tables));
        };
        if !v.is_null() {
            check_value(&format!("{at}.{k}"), v, q.holds).map_err(|e| elsewhere(e, k, v, tables))?;
        }
    }
    Ok(())
}

/// A word that is no choice here may be one of another setting: `pose: "knock"` is a hand's.
fn elsewhere(e: Error, k: &str, v: &Value, tables: &[&[Param]]) -> Error {
    let takes = |q: &&Param| q.name != k && matches!(q.holds, Holds::Word(of) if v.as_str().is_some_and(|w| of.contains(&w)));
    match (e, tables.iter().flat_map(|t| t.iter()).find(takes)) {
        (Error::Scene(m), Some(q)) => Error::Scene(format!("{m} {v} is a choice of `{}`.", q.name)),
        (e, _) => e,
    }
}

fn check_value(at: &str, v: &Value, holds: Holds) -> Result<(), Error> {
    let bad = |what: String| Err(Error::Scene(format!("`{at}` must be {what}, not {}", short(v))));
    match holds {
        Holds::Num(lo, hi, _) => match v.as_f64() {
            Some(n) if n >= lo && n <= hi => Ok(()),
            _ => bad(format!("a number from {lo} to {hi}")),
        },
        Holds::Word(of) => match v.as_str() {
            Some(w) if of.contains(&w) => Ok(()),
            Some(w) => Err(unknown(&format!("choice for `{at}`"), w, of.iter().copied())),
            None => bad(format!("one of {}", of.join(", "))),
        },
        Holds::Words(of) => match v.as_array() {
            Some(a) if a.len() <= 24 => {
                for w in a {
                    check_value(at, w, Holds::Word(of))?;
                }
                Ok(())
            }
            _ => bad(format!("a list of: {}", of.join(", "))),
        },
        Holds::Switch(_) if v.is_boolean() => Ok(()),
        Holds::Switch(_) => bad("true or false".into()),
        Holds::Color => match v.as_str().and_then(vansoncraft_color::Color::from_hex) {
            Some(_) => Ok(()),
            None => bad("a colour as \"#rrggbb\"".into()),
        },
        Holds::Text | Holds::Thing => match v.as_str() {
            Some(s) if s.len() <= 2000 => Ok(()),
            _ => bad("text".into()),
        },
        Holds::Pairs => {
            let pair =
                |q: &Value| q.as_array().is_some_and(|a| a.len() == 2 && a.iter().all(|n| n.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n))));
            match v.as_array() {
                Some(a) if (2..=40).contains(&a.len()) && a.iter().all(pair) => Ok(()),
                _ => bad("2 to 40 pairs of numbers from 0 to 1".into()),
            }
        }
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 60 { s.chars().take(57).chain("...".chars()).collect() } else { s }
}

/// A table as JSON, for the capability query.
pub fn describe(table: &[Param]) -> Value {
    let one = |q: &Param| {
        let mut o = match q.holds {
            Holds::Num(lo, hi, d) if d.is_nan() => json!({"number": [lo, hi], "default": "auto"}),
            Holds::Num(lo, hi, d) => json!({"number": [lo, hi], "default": d}),
            Holds::Word(of) => json!({"oneOf": of, "default": of.first()}),
            Holds::Words(of) => json!({"listOf": of}),
            Holds::Switch(d) => json!({"switch": true, "default": d}),
            Holds::Color => json!({"color": "#rrggbb"}),
            Holds::Text => json!({"text": true}),
            Holds::Thing => json!({"thingId": true}),
            Holds::Pairs => json!({"pairs": "[[0–1, 0–1], …]"}),
        };
        if let Some(m) = o.as_object_mut() {
            m.insert("does".into(), q.doc.into());
        }
        (q.name.to_string(), o)
    };
    Value::Object(table.iter().map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_find_their_settings() {
        let read = |kind: &str, v: serde_json::Value| {
            let mut m = v.as_object().unwrap().clone();
            let k = super::kind(kind).unwrap();
            tidy(&mut m, &[k.params, PLACING]);
            check(kind, &m, &[k.params, PLACING], &[]).unwrap();
            Value::Object(m)
        };
        use serde_json::json;
        assert_eq!(read("tree", json!({"bent": true})), json!({"wind": 0.7}));
        assert_eq!(read("figure", json!({"age": "old", "hair": "grey"})), json!({"build": "elder", "hairColor": "#8b8c8a"}));
        assert_eq!(read("figure", json!({"age": 8})), json!({"build": "child"}));
        assert_eq!(read("umbrella", json!({"color": "Red"})), json!({"color": "#b5382f"}));
        assert_eq!(read("cat", json!({"behind": "tree", "mood": "sitting"})), json!({"near": "tree", "side": "behind", "pose": "sit"}));
        assert_eq!(
            read("figure", json!({"under": "tree", "holding": "umbrella", "feeling": "buồn"})),
            json!({"near": "tree", "holds": "umbrella", "mood": "defeated"})
        );
    }

    #[test]
    fn aliases_find_their_kind_in_two_languages() {
        assert_eq!(kind("robot").unwrap().id, "figure");
        assert_eq!(kind("Thuyền giấy").unwrap().id, "boat");
        assert!(kind("helicopter").is_none());
        let mut seen = std::collections::HashSet::new();
        for k in KINDS {
            for a in k.also.iter().chain([&k.id]) {
                assert!(seen.insert(a.to_lowercase()), "{a} means two things");
            }
        }
    }

    #[test]
    fn mistakes_get_a_suggestion() {
        let given = json!({"heigth": 3}).as_object().unwrap().clone();
        let e = check("things.vase", &given, &[kind("vase").unwrap().params], &[]).unwrap_err().to_string();
        assert!(e.contains("Did you mean `height`?"), "{e}");
        let given = json!({"height": 9000}).as_object().unwrap().clone();
        assert!(check("things.vase", &given, &[kind("vase").unwrap().params], &[]).is_err());
    }
}
