//! Repeatable variation. Every choice a generator makes draws from a stream named after the thing
//! and the purpose it is for, so changing one thing never reshuffles another, and the same scene
//! gives the same drawing on every machine.

/// A named stream of numbers (FNV-1a for the name, SplitMix64 for the stream).
#[derive(Clone, Debug)]
pub struct Chance(u64);

/// FNV-1a over `bytes`, carried on from `h`.
pub fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

pub const FNV_START: u64 = 0xCBF2_9CE4_8422_2325;

impl Chance {
    pub fn new(seed: u64, name: &str) -> Self {
        Self(fnv(fnv(FNV_START, &seed.to_le_bytes()), name.as_bytes()))
    }
    /// A number from 0 (included) to 1 (left out).
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    /// Between −1 and 1, more often near 0.
    pub fn lean(&mut self) -> f64 {
        self.unit() + self.unit() - 1.0
    }
    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        of.get(((self.unit() * of.len() as f64) as usize).min(of.len().saturating_sub(1)))
    }
}

/// A slow wave between −1 and 1 along `t`, about one swing per unit: neighbouring places vary
/// together, as a hand's pressure or a leaf's edge does, where separate random numbers would shake.
#[derive(Clone, Copy, Debug)]
pub struct Drift {
    phase: [f64; 3],
}

impl Drift {
    pub fn new(seed: u64, name: &str) -> Self {
        let mut c = Chance::new(seed, name);
        Self { phase: [c.unit() * std::f64::consts::TAU, c.unit() * std::f64::consts::TAU, c.unit() * std::f64::consts::TAU] }
    }
    pub fn at(&self, t: f64) -> f64 {
        let [a, b, c] = self.phase;
        // Periods without a common measure, so it doesn't visibly repeat.
        ((t * 2.399 + a).sin() + (t * 3.883 + b).sin() * 0.6 + (t * 6.41 + c).sin() * 0.3) / 1.9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_repeat_and_do_not_share() {
        let take = |seed, name: &str| {
            let mut c = Chance::new(seed, name);
            [c.unit(), c.unit(), c.unit()]
        };
        assert_eq!(take(7, "flower.1"), take(7, "flower.1"));
        assert_ne!(take(7, "flower.1"), take(7, "flower.2"));
        assert_ne!(take(7, "flower.1"), take(8, "flower.1"));
    }

    #[test]
    fn drift_is_smooth_and_bounded() {
        let d = Drift::new(3, "edge");
        let mut last = d.at(0.0);
        for i in 1..2000 {
            let v = d.at(f64::from(i) * 0.01);
            assert!(v.abs() <= 1.0 && (v - last).abs() < 0.08);
            last = v;
        }
    }
}
