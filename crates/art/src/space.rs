//! The scene's space: points in centimetres (x right, y up, z towards the viewer) and the camera
//! that turns them into points on the artboard.
//!
//! This is a light 2.5D construction for drawing, not a renderer: solids are projected as outlines
//! and sorted back to front, so a view can only show surfaces a generator knows how to build.

use vansoncraft_geom::Point;

/// A point or direction in the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

pub const UP: V3 = v3(0.0, 1.0, 0.0);
pub const DOWN: V3 = v3(0.0, -1.0, 0.0);
pub const RIGHT: V3 = v3(1.0, 0.0, 0.0);
pub const FRONT: V3 = v3(0.0, 0.0, 1.0);

impl std::ops::Add for V3 {
    type Output = V3;
    fn add(self, b: V3) -> V3 {
        v3(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl std::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, b: V3) -> V3 {
        v3(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl std::ops::Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl std::ops::Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        self * -1.0
    }
}

impl V3 {
    pub fn dot(self, b: V3) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }
    pub fn cross(self, b: V3) -> V3 {
        v3(self.y * b.z - self.z * b.y, self.z * b.x - self.x * b.z, self.x * b.y - self.y * b.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Length 1 in this direction; `or` when there is none.
    pub fn unit_or(self, or: V3) -> V3 {
        let l = self.len();
        if l > 1e-9 && l.is_finite() { self * (1.0 / l) } else { or }
    }
    pub fn unit(self) -> V3 {
        self.unit_or(UP)
    }
    pub fn lerp(self, b: V3, t: f64) -> V3 {
        self + (b - self) * t
    }
    pub fn dist(self, b: V3) -> f64 {
        (self - b).len()
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// Turned by `deg` about the unit axis `k` (Rodrigues' formula).
    pub fn turned(self, k: V3, deg: f64) -> V3 {
        let (s, c) = deg.to_radians().sin_cos();
        self * c + k.cross(self) * s + k * (k.dot(self) * (1.0 - c))
    }
    /// Turned towards the unit direction `to` by at most `rad`.
    pub fn bent_towards(self, to: V3, rad: f64) -> V3 {
        let axis = self.cross(to);
        let s = axis.len();
        if s < 1e-9 {
            return self;
        }
        let whole = s.atan2(self.dot(to));
        self.turned(axis * (1.0 / s), rad.min(whole).to_degrees())
    }
    /// Two unit directions square to this unit one and to each other.
    pub fn basis(self) -> (V3, V3) {
        let helper = if self.y.abs() < 0.9 { UP } else { RIGHT };
        let u = helper.cross(self).unit_or(RIGHT);
        (u, self.cross(u).unit_or(FRONT))
    }
}

/// A point of the scene as it appears.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// Where it is on the artboard (pt).
    pub at: Point,
    /// How far in front of the eye it is (cm): larger is farther away.
    pub depth: f64,
    /// Points on the artboard per centimetre there.
    pub scale: f64,
}

/// Where the projected picture sits on the artboard: solved once for the subject, then kept, so a
/// later change to one thing doesn't move the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Points per unit of the picture plane at distance 1.
    pub k: f64,
    pub ox: f64,
    pub oy: f64,
}

impl Default for Frame {
    fn default() -> Self {
        Self { k: 1.0, ox: 0.0, oy: 0.0 }
    }
}

/// The nearest a point may come to the eye (cm).
const NEAR: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: V3,
    right: V3,
    up: V3,
    fwd: V3,
    /// Parallel projection (no vanishing points): everything is drawn at this distance.
    parallel: Option<f64>,
    pub frame: Frame,
    /// The height of a level mirror (standing water) that everything is seen in.
    mirror: Option<f64>,
}

impl Camera {
    /// An eye `distance` from `target`, turned `azimuth`° round it (positive: seen from the right)
    /// and `height` above it, looking down by `pitch`° (0 keeps upright lines upright).
    pub fn new(target: V3, distance: f64, azimuth: f64, height: f64, pitch: f64, parallel: bool) -> Self {
        let back = FRONT.turned(UP, azimuth);
        let eye = target + back * distance + UP * height;
        let level = -back;
        let right = level.cross(UP).unit_or(RIGHT);
        let fwd = level.turned(right, -pitch);
        Self { eye, right, up: right.cross(fwd).unit_or(UP), fwd, parallel: parallel.then_some(distance), frame: Frame::default(), mirror: None }
    }
    /// The same view, looking at the reflection in water at height `y`.
    pub fn mirrored(mut self, y: f64) -> Self {
        self.mirror = Some(y);
        self
    }
    fn image(&self, p: V3) -> V3 {
        self.mirror.map_or(p, |y| v3(p.x, 2.0 * y - p.y, p.z))
    }
    /// The point as it appears, or `None` behind the eye.
    pub fn see(&self, p: V3) -> Option<Seen> {
        let d = self.image(p) - self.eye;
        let depth = d.dot(self.fwd);
        let by = self.parallel.unwrap_or(depth);
        if !(depth > NEAR && by.is_finite()) {
            return None;
        }
        let scale = self.frame.k / by;
        let at = Point::new(self.frame.ox + d.dot(self.right) * scale, self.frame.oy - d.dot(self.up) * scale);
        (at.x.is_finite() && at.y.is_finite()).then_some(Seen { at, depth, scale })
    }
    /// The unit direction from `p` to the eye.
    pub fn view_dir(&self, p: V3) -> V3 {
        let d = if self.parallel.is_some() { -self.fwd } else { (self.eye - self.image(p)).unit_or(-self.fwd) };
        // Seen in a mirror, a thing is looked at from below it.
        if self.mirror.is_some() { v3(d.x, -d.y, d.z) } else { d }
    }
    pub fn right(&self) -> V3 {
        self.right
    }
    pub fn up(&self) -> V3 {
        self.up
    }
    /// The level direction towards the viewer.
    pub fn toward(&self) -> V3 {
        v3(-self.fwd.x, 0.0, -self.fwd.z).unit_or(FRONT)
    }
    /// Points per centimetre at `p`.
    pub fn scale_at(&self, p: V3) -> f64 {
        self.see(p).map_or(0.0, |s| s.scale)
    }
    pub fn depth(&self, p: V3) -> f64 {
        (self.image(p) - self.eye).dot(self.fwd)
    }
    /// The points as they appear, leaving out any behind the eye.
    pub fn line(&self, pts: &[V3]) -> Vec<Point> {
        pts.iter().filter_map(|p| self.see(*p)).map(|s| s.at).collect()
    }
    /// A flat polygon as it appears, cut at the near plane so a floor can run past the viewer.
    pub fn polygon(&self, pts: &[V3]) -> Vec<Point> {
        let limit = NEAR * 4.0;
        let mut out = Vec::with_capacity(pts.len() + 2);
        for (i, a) in pts.iter().enumerate() {
            let Some(b) = pts.get((i + 1) % pts.len().max(1)) else { continue };
            let (da, db) = (self.depth(*a) - limit, self.depth(*b) - limit);
            if da >= 0.0 {
                out.push(*a);
            }
            if (da >= 0.0) != (db >= 0.0) && (da - db).abs() > 1e-9 {
                out.push(a.lerp(*b, da / (da - db)) + self.fwd * 1e-6);
            }
        }
        self.line(&out)
    }
}

/// The direction to a light `azimuth`° round from the viewer (positive: from the right, ±180:
/// from behind the scene) and `elevation`° up.
pub fn light_dir(azimuth: f64, elevation: f64) -> V3 {
    let (se, ce) = elevation.to_radians().sin_cos();
    let (sa, ca) = azimuth.to_radians().sin_cos();
    v3(ce * sa, se, ce * ca)
}

/// Where light coming from `dir` throws the point `p` on the level plane at height `y`.
pub fn cast(p: V3, dir: V3, y: f64) -> V3 {
    let h = p.y - y;
    // Below a grazing angle a shadow would run off for ever: it is kept to eight times the height.
    let up = dir.y.max((dir.x.hypot(dir.z) / 8.0).max(0.05));
    v3(p.x - dir.x / up * h, y, p.z - dir.z / up * h)
}

/// `v` within `a` and `b`. Unlike `clamp`, limits that came out crossed or not a number don't panic.
pub fn between(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_looks_at_its_target_and_keeps_uprights_upright() {
        let mut c = Camera::new(v3(0.0, 10.0, 0.0), 100.0, 0.0, 30.0, 0.0, false);
        c.frame = Frame { k: 100.0, ox: 0.0, oy: 0.0 };
        let (a, b) = (c.see(v3(5.0, 0.0, 0.0)).unwrap(), c.see(v3(5.0, 30.0, 0.0)).unwrap());
        assert!((a.at.x - b.at.x).abs() < 1e-9 && a.at.y > b.at.y);
        // Nearer is larger, and the right of the scene is the right of the picture.
        assert!(c.see(v3(5.0, 0.0, 20.0)).unwrap().at.x > a.at.x);
        assert!(c.see(v3(0.0, 0.0, 200.0)).is_none(), "behind the eye");
    }

    #[test]
    fn a_floor_that_passes_under_the_viewer_is_cut_not_lost() {
        let c = Camera::new(V3::default(), 100.0, 0.0, 40.0, 0.0, false);
        let floor = [v3(-50.0, 0.0, -50.0), v3(50.0, 0.0, -50.0), v3(50.0, 0.0, 500.0), v3(-50.0, 0.0, 500.0)];
        assert_eq!(c.polygon(&floor).len(), 4);
    }

    #[test]
    fn shadows_fall_away_from_the_light() {
        let l = light_dir(-90.0, 45.0);
        let s = cast(v3(0.0, 10.0, 0.0), l, 0.0);
        assert!((s.x - 10.0).abs() < 1e-9 && s.y == 0.0 && s.z.abs() < 1e-9);
        assert!(cast(v3(0.0, 1.0, 0.0), light_dir(0.0, 0.0), 0.0).is_finite());
    }

    #[test]
    fn bending_stops_at_its_goal() {
        let d = RIGHT.bent_towards(UP, 10.0);
        assert!(d.dist(UP) < 1e-9);
        let (u, v) = v3(0.3, 0.9, -0.1).unit().basis();
        assert!(u.dot(v).abs() < 1e-9);
    }
}
