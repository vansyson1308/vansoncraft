//! Light and colour. A palette holds the colours things *are* (their local colours, by the part
//! they play in the scene); the light decides how they *look*: local colour times key light plus
//! ambient light, in linear light. One light definition therefore keeps every shadow related, and
//! changing the time of day recolours the picture without touching a shape.

use serde_json::{Map, Value};
use vansoncraft_color::Color;

use crate::space::{V3, light_dir};

type Lin = [f64; 3];

fn to_lin(c: Color) -> Lin {
    c.to_rgb().map(|v| {
        let v = f64::from(v);
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

fn from_lin(c: Lin) -> Color {
    let [r, g, b] = c.map(|v| {
        // A soft shoulder: bright light runs towards white instead of clipping one channel.
        let v = if v > 0.8 { 0.8 + 0.2 * (1.0 - (-(v - 0.8) / 0.2).exp()) } else { v.max(0.0) };
        let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s.clamp(0.0, 1.0) * 255.0).round() as u8
    });
    Color::rgb8(r, g, b)
}

fn mix_lin(a: Lin, b: Lin, t: f64) -> Lin {
    let [ar, ag, ab] = a;
    let [br, bg, bb] = b;
    [ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t]
}

/// `a` towards `b` by `t`, mixed as light.
pub fn mix(a: Color, b: Color, t: f64) -> Color {
    from_lin(mix_lin(to_lin(a), to_lin(b), t.clamp(0.0, 1.0)))
}

/// OKLab lightness 0..1 (Björn Ottosson's published matrices).
fn oklab(c: Lin) -> [f64; 3] {
    let [r, g, b] = c;
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_994_1 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn from_oklab([l, a, b]: [f64; 3]) -> Lin {
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l_ - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l_ + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l_ - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

/// The colour with its lightness changed by `dl` (−1..1), its strength scaled by `chroma` and its
/// hue turned by `hue`°, in OKLab.
pub fn shift(c: Color, dl: f64, chroma: f64, hue: f64) -> Color {
    let [l, a, b] = oklab(to_lin(c));
    let (s, k) = hue.to_radians().sin_cos();
    from_lin(from_oklab([(l + dl).clamp(0.0, 1.0), (a * k - b * s) * chroma, (a * s + b * k) * chroma]))
}

/// How light a colour looks, 0..1.
pub fn lightness(c: Color) -> f64 {
    oklab(to_lin(c))[0]
}

/// A light set-up: a key light with a direction, ambient light from all round, and the air.
#[derive(Clone, Debug)]
pub struct Light {
    pub dir: V3,
    pub azimuth: f64,
    pub elevation: f64,
    key: Lin,
    ambient: Lin,
    haze: Lin,
    /// Share of a colour lost to the air every 100 cm of depth behind the subject.
    pub air: f64,
    /// 0: hard-edged shadows; 1: none to speak of.
    pub soft: f64,
}

/// A named light: `(id, what it is, azimuth, elevation, key, ambient, haze, air, soft)`.
struct Preset {
    id: &'static str,
    what: &'static str,
    azimuth: f64,
    elevation: f64,
    key: Lin,
    ambient: Lin,
    haze: Lin,
    air: f64,
    soft: f64,
}

const PRESETS: &[Preset] = &[
    Preset {
        id: "lateAfternoon",
        what: "low warm sun from the left and a little behind; long shadows, cool shade",
        azimuth: -128.0,
        elevation: 28.0,
        key: [1.12, 0.80, 0.47],
        ambient: [0.33, 0.32, 0.36],
        haze: [0.72, 0.55, 0.38],
        air: 0.02,
        soft: 0.25,
    },
    Preset {
        id: "morning",
        what: "clear low sun from the left front; fresh, light shade",
        azimuth: -58.0,
        elevation: 32.0,
        key: [0.86, 0.77, 0.62],
        ambient: [0.34, 0.37, 0.43],
        haze: [0.72, 0.78, 0.84],
        air: 0.03,
        soft: 0.3,
    },
    Preset {
        id: "noon",
        what: "high neutral sun; short shadows",
        azimuth: -30.0,
        elevation: 66.0,
        key: [0.86, 0.84, 0.78],
        ambient: [0.27, 0.30, 0.36],
        haze: [0.70, 0.79, 0.90],
        air: 0.02,
        soft: 0.15,
    },
    Preset {
        id: "overcast",
        what: "even grey daylight; hardly any shadow",
        azimuth: -40.0,
        elevation: 74.0,
        key: [0.30, 0.31, 0.32],
        ambient: [0.50, 0.53, 0.57],
        haze: [0.66, 0.69, 0.73],
        air: 0.06,
        soft: 0.9,
    },
    Preset {
        id: "rain",
        what: "cold dim daylight under rain; the distance dissolves",
        azimuth: -46.0,
        elevation: 74.0,
        key: [0.36, 0.40, 0.45],
        ambient: [0.14, 0.185, 0.255],
        haze: [0.44, 0.52, 0.60],
        air: 0.10,
        soft: 0.85,
    },
    Preset {
        id: "morningAfterRain",
        what: "first sun after rain: pale gold light on wet surfaces, washed air",
        azimuth: 62.0,
        elevation: 22.0,
        key: [0.92, 0.74, 0.50],
        ambient: [0.37, 0.42, 0.50],
        haze: [0.86, 0.77, 0.66],
        air: 0.08,
        soft: 0.35,
    },
    Preset {
        id: "dusk",
        what: "the sun just gone: violet-blue shade, a little warmth from low down",
        azimuth: 104.0,
        elevation: 16.0,
        key: [0.95, 0.47, 0.25],
        ambient: [0.21, 0.23, 0.38],
        haze: [0.86, 0.47, 0.31],
        air: 0.018,
        soft: 0.42,
    },
    Preset {
        id: "night",
        what: "moonlight: low, blue and flat; lamps carry the picture",
        azimuth: -50.0,
        elevation: 50.0,
        key: [0.17, 0.21, 0.32],
        ambient: [0.095, 0.12, 0.21],
        haze: [0.05, 0.07, 0.13],
        air: 0.08,
        soft: 0.6,
    },
    Preset {
        id: "studio",
        what: "neutral light from the upper left; true colours",
        azimuth: -45.0,
        elevation: 45.0,
        key: [0.66, 0.66, 0.66],
        ambient: [0.40, 0.40, 0.40],
        haze: [0.90, 0.90, 0.90],
        air: 0.0,
        soft: 0.4,
    },
];

/// The named lights with what each is, for the capability list.
pub fn light_names() -> impl Iterator<Item = (&'static str, &'static str)> {
    PRESETS.iter().map(|p| (p.id, p.what))
}

impl Light {
    /// The light a scene's `light` settings describe (checked before: [`crate::spec`]).
    pub fn new(p: &Map<String, Value>) -> Self {
        let name = p.get("time").and_then(Value::as_str).unwrap_or("studio");
        let base = PRESETS.iter().find(|q| q.id == name).or_else(|| PRESETS.last());
        let num = |k: &str, d: f64| p.get(k).and_then(Value::as_f64).unwrap_or(d);
        let Some(b) = base else {
            return Self { dir: V3::default(), azimuth: 0.0, elevation: 45.0, key: [0.7; 3], ambient: [0.4; 3], haze: [0.9; 3], air: 0.0, soft: 0.4 };
        };
        let (azimuth, elevation) = (num("azimuth", b.azimuth), num("elevation", b.elevation));
        let gain = num("strength", 1.0);
        let fill = num("fill", 1.0);
        let tint = |c: Lin, key: &str| match p.get(key).and_then(Value::as_str).and_then(Color::from_hex) {
            // A given colour keeps the preset's strength.
            Some(col) => {
                let t = to_lin(col);
                let level = |c: Lin| c.iter().sum::<f64>() / 3.0;
                let k = level(c) / level(t).max(1e-3);
                t.map(|v| v * k)
            }
            None => c,
        };
        Self {
            dir: light_dir(azimuth, elevation),
            azimuth,
            elevation,
            key: tint(b.key, "color").map(|v| v * gain),
            ambient: tint(b.ambient, "ambient").map(|v| v * fill),
            haze: b.haze,
            air: b.air * num("air", 1.0),
            soft: num("softness", b.soft),
        }
    }

    /// How a surface of local colour `c` looks when `lit` (0..1) of the key light falls on it and
    /// `open` (0..1) of the surroundings can reach it.
    pub fn on(&self, c: Color, lit: f64, open: f64) -> Color {
        let [r, g, b] = to_lin(c);
        let f = |a: f64, k: f64, m: f64| a * (k * lit.max(0.0) + m * open.clamp(0.0, 1.5));
        let ([kr, kg, kb], [mr, mg, mb]) = (self.key, self.ambient);
        from_lin([f(r, kr, mr), f(g, kg, mg), f(b, kb, mb)])
    }
    /// A colour seen through `depth` cm of air beyond the subject.
    pub fn through_air(&self, c: Color, depth: f64) -> Color {
        let t = 1.0 - (-self.air * (depth.max(0.0) / 100.0)).exp();
        from_lin(mix_lin(to_lin(c), self.haze, t.clamp(0.0, 0.95)))
    }
    pub fn haze_color(&self) -> Color {
        from_lin(self.haze)
    }
    /// The colour of the key light itself, as bright as it can show.
    pub fn key_color(&self) -> Color {
        let top = self.key.iter().copied().fold(1e-3, f64::max);
        from_lin(self.key.map(|v| v / top * 0.96))
    }
    /// How strong the key light is against the ambient light: under 1 there is little to cast a
    /// shadow with.
    pub fn contrast(&self) -> f64 {
        self.key.iter().sum::<f64>() / self.ambient.iter().sum::<f64>().max(1e-3)
    }
    /// The multiply colour that turns a lit surface into one in shadow.
    pub fn shadow_multiplier(&self) -> Color {
        let ([kr, kg, kb], [mr, mg, mb]) = (self.key, self.ambient);
        let f = |k: f64, m: f64| (m * 0.92) / (k * 0.8 + m).max(1e-3);
        from_lin([f(kr, mr), f(kg, mg), f(kb, mb)])
    }
}

/// The parts colours play, with what each is for.
pub const ROLES: &[(&str, &str)] = &[
    ("wall", "the wall or the far background"),
    ("ground", "the floor, the pavement or the table top"),
    ("wood", "wooden things"),
    ("metal", "metal things"),
    ("stone", "stone and plaster"),
    ("vessel", "the vase or pot's own clay"),
    ("glaze", "the vase's glaze"),
    ("petal", "most of the flowers"),
    ("petal2", "the second flower colour"),
    ("accent", "the one strongest colour"),
    ("center", "flower centres and small warm notes"),
    ("leaf", "leaves"),
    ("stem", "stems and grass"),
    ("body", "a figure's main colour: shell, coat or fur"),
    ("body2", "a figure's second colour: trousers, joints, belly"),
    ("skin", "a person's skin"),
    ("hair", "a person's hair"),
    ("paper", "paper things"),
    ("cloth", "fabric things: a bag, an umbrella"),
    ("glow", "light that something gives off"),
    ("sky", "the sky or what is seen through a window"),
    ("ink", "lines"),
];

/// A palette: the local colour of each role, in [`ROLES`] order.
const PALETTES: &[(&str, &str, [&str; 22])] = &[
    (
        "clay",
        "warm plaster, celadon glaze, muted reds: a quiet interior",
        [
            "#c6b7a0", "#a27654", "#8c6040", "#6f6a66", "#cdbfa9", "#b98562", "#8fa79a", "#f1e6d6", "#d99a86", "#c2452d", "#d9a13a", "#6d7f52",
            "#7b8a55", "#b9674c", "#5b5148", "#d9a583", "#4a3a30", "#f0e8d8", "#7a4f45", "#ffbf6b", "#e9d9b8", "#2f2a2b",
        ],
    ),
    (
        "harbour",
        "blue-greys and wet stone with one warm light: rain, evening, distance",
        [
            "#8fa0ab", "#7e8b94", "#8a7564", "#6d7a84", "#98a1a6", "#8d97a0", "#5f7f8c", "#e6e4dc", "#b5c0c6", "#e0793a", "#e2b04a", "#5e7a6c",
            "#667f6a", "#e2b88c", "#5a656e", "#d3a88c", "#3c3a40", "#fff6e4", "#a5544a", "#ffb04d", "#b8c4cc", "#20272f",
        ],
    ),
    (
        "meadow",
        "fresh greens, cream and coral under a pale sky",
        [
            "#dfe3cf", "#a7b37a", "#a88a63", "#7f8a83", "#d3d0c0", "#c99f7c", "#7fa6a8", "#fbf6ea", "#f0a48f", "#e2583e", "#f0b93c", "#5f8a4e",
            "#74964f", "#e0a458", "#5c7373", "#dba883", "#5a4232", "#fbf7ec", "#c65f46", "#ffd27a", "#cfe2ea", "#26332c",
        ],
    ),
    (
        "ochre",
        "three earths and a deep blue: close values, a poster's economy",
        [
            "#d8b879", "#a5673a", "#8a5230", "#59606b", "#d9c39a", "#a85c36", "#31506a", "#f4e6c8", "#cf7a4a", "#a8321f", "#e0a33b", "#3f5f58",
            "#567060", "#c46a3c", "#2e4356", "#cf9a72", "#33251f", "#f6ecd4", "#7c2f28", "#ffc561", "#e6d2a0", "#1f2430",
        ],
    ),
    (
        "mono",
        "one warm grey from light to dark: value does the work",
        [
            "#d9d5cd", "#b3ada3", "#8f887d", "#77726a", "#c6c0b6", "#a49c90", "#8b847a", "#f2efe8", "#cfc8bc", "#5a544c", "#a79f92", "#79736a",
            "#87806f", "#aea699", "#6a645b", "#cbc3b6", "#4a453f", "#f4f1ea", "#7e776d", "#fbf3dc", "#e5e1d8", "#26231f",
        ],
    ),
];

/// The palettes with what each is, for the capability list.
pub fn palette_names() -> impl Iterator<Item = (&'static str, &'static str)> {
    PALETTES.iter().map(|p| (p.0, p.1))
}

/// The local colours of a scene.
#[derive(Clone, Debug)]
pub struct Palette {
    name: &'static str,
    given: Map<String, Value>,
}

impl Palette {
    /// The palette a scene's `palette` settings describe: a name and any role colours of its own.
    pub fn new(p: &Map<String, Value>) -> Self {
        let name = p.get("name").and_then(Value::as_str).unwrap_or("clay");
        let name = PALETTES.iter().find(|q| q.0 == name).map_or("clay", |q| q.0);
        Self { name, given: p.get("roles").and_then(Value::as_object).cloned().unwrap_or_default() }
    }
    pub fn role(&self, role: &str) -> Color {
        if let Some(c) = self.given.get(role).and_then(Value::as_str).and_then(Color::from_hex) {
            return c;
        }
        let i = ROLES.iter().position(|r| r.0 == role).unwrap_or(0);
        let hex = PALETTES.iter().find(|q| q.0 == self.name).and_then(|q| q.2.get(i));
        hex.and_then(|h| Color::from_hex(h)).unwrap_or(Color::gray(0.5))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn light(v: Value) -> Light {
        Light::new(v.as_object().unwrap())
    }

    #[test]
    fn oklab_round_trips() {
        let c = Color::from_hex("#7a4f45").unwrap();
        assert_eq!(shift(c, 0.0, 1.0, 0.0).to_hex(), c.to_hex());
        assert!(lightness(shift(c, 0.2, 1.0, 0.0)) > lightness(c) + 0.15);
    }

    #[test]
    fn light_is_warmer_than_shade_late_in_the_day() {
        let l = light(json!({"time": "lateAfternoon"}));
        let white = Color::from_hex("#f0f0f0").unwrap();
        let ([r, _, b], [sr, _, sb]) = (l.on(white, 1.0, 1.0).to_rgb(), l.on(white, 0.0, 1.0).to_rgb());
        assert!(r / b > 1.1 && sr / sb < 1.0, "{r} {b} {sr} {sb}");
        assert!(lightness(l.on(white, 1.0, 1.0)) > lightness(l.on(white, 0.0, 1.0)) + 0.25);
    }

    #[test]
    fn distance_fades_into_the_air() {
        let l = light(json!({"time": "rain"}));
        let c = Color::from_hex("#101010").unwrap();
        assert!(lightness(l.through_air(c, 2000.0)) > lightness(l.through_air(c, 100.0)));
    }

    #[test]
    fn every_palette_fills_every_role() {
        assert_eq!(ROLES.len(), 22);
        for (name, _, colors) in PALETTES {
            for c in colors {
                assert!(Color::from_hex(c).is_some(), "{name} {c}");
            }
        }
        let own = Palette::new(json!({"name": "mono", "roles": {"petal": "#ff0000"}}).as_object().unwrap());
        assert_eq!(own.role("petal").to_hex(), Color::from_hex("#ff0000").unwrap().to_hex());
    }
}
