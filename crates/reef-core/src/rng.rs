//! Randomness without state: every value is a pure function of its inputs.
//!
//! Nothing here remembers a position in a stream, so results cannot depend on the order in
//! which threads ask. That is what keeps a world repeatable.

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64 finaliser.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A well-mixed 64-bit value from a seed and three coordinates.
pub fn hash64(seed: u64, a: u64, b: u64, c: u64) -> u64 {
    let mut h = mix(seed.wrapping_add(GOLDEN));
    h = mix(h ^ a.wrapping_add(GOLDEN));
    h = mix(h ^ b.wrapping_add(GOLDEN.wrapping_mul(2)));
    mix(h ^ c.wrapping_add(GOLDEN.wrapping_mul(3)))
}

/// Maps a hash to `[0, 1)`.
pub fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// A standard normal value (Box–Muller on two independent hashes).
pub fn gauss(seed: u64, a: u64, b: u64, c: u64) -> f64 {
    let u1 = unit(hash64(seed, a, b, c));
    let u2 = unit(hash64(seed ^ 0xD1B5_4A32_D192_ED03, a, b, c));
    // 1 - u1 lies in (0, 1], so the logarithm is finite.
    (-2.0 * (1.0 - u1).ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// A short stream of draws keyed by a seed and two coordinates (for an animal: the world's
/// seed, the step and the group's id). Its state lives only as long as the caller holds it, so
/// the draws of one group never depend on how many another group took.
#[derive(Clone, Debug)]
pub struct Rng {
    seed: u64,
    a: u64,
    b: u64,
    n: u64,
}

impl Rng {
    pub fn new(seed: u64, a: u64, b: u64) -> Rng {
        Rng { seed, a, b, n: 0 }
    }

    /// The next draw: `hash64` of the keys and the draw's number.
    pub fn next_u64(&mut self) -> u64 {
        self.n += 1;
        hash64(self.seed, self.a, self.b, self.n)
    }

    /// The next draw in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        unit(self.next_u64())
    }

    /// The next standard normal draw.
    pub fn gauss(&mut self) -> f64 {
        self.n += 1;
        gauss(self.seed, self.a, self.b, self.n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyed_stream_repeats_and_differs_by_key() {
        let take = |mut r: Rng| (0..5).map(|_| r.next_u64()).collect::<Vec<_>>();
        assert_eq!(take(Rng::new(1, 2, 3)), take(Rng::new(1, 2, 3)));
        assert_ne!(take(Rng::new(1, 2, 3)), take(Rng::new(1, 2, 4)));
        let v = take(Rng::new(1, 2, 3));
        assert!(v.windows(2).all(|w| w[0] != w[1]), "draws in a stream differ");
        let mut r = Rng::new(9, 0, 0);
        let g: Vec<f64> = (0..20000).map(|_| r.gauss()).collect();
        let m = g.iter().sum::<f64>() / 2e4;
        assert!(m.abs() < 0.03, "mean {m}");
        assert!((0..1000).all(|_| (0.0..1.0).contains(&r.unit())));
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(hash64(1, 2, 3, 4), hash64(1, 2, 3, 4));
        assert_ne!(hash64(1, 2, 3, 4), hash64(1, 2, 3, 5));
    }

    #[test]
    fn unit_stays_in_range() {
        for i in 0..10_000 {
            let u = unit(hash64(5, i, 0, 0));
            assert!((0.0..1.0).contains(&u));
        }
    }

    #[test]
    fn gauss_moments() {
        let v: Vec<f64> = (0..20000).map(|i| gauss(9, i, 0, 0)).collect();
        let m = v.iter().sum::<f64>() / 2e4;
        let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 2e4).sqrt();
        assert!(m.abs() < 0.03 && (s - 1.0).abs() < 0.03, "mean {m}, sd {s}");
    }
}
