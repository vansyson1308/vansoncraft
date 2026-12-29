//! The sewing field a design is hooped in, centred on the design's origin.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HoopShape {
    #[default]
    Rect,
    Oval,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hoop {
    pub name: String,
    /// Sewing field width (mm).
    pub width: f64,
    /// Sewing field height (mm).
    pub height: f64,
    #[serde(default)]
    pub shape: HoopShape,
}

impl Hoop {
    pub fn new(name: &str, width: f64, height: f64, shape: HoopShape) -> Self {
        Hoop { name: name.into(), width, height, shape }
    }

    /// Whether the field is an ellipse rather than a rectangle.
    pub fn is_elliptical(&self) -> bool {
        self.shape == HoopShape::Oval
    }
}
