//! A swarm animal's network (design section 3): 24 inputs, 8 hidden units, 7 outputs, with the
//! cheap activation of the microbes' network (`net.rs`). Inherited with mutation; no learning.

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

pub const S_IN: usize = 24;
pub const S_HID: usize = 8;
pub const S_OUT: usize = 7;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwarmNet {
    pub w1: [[f32; S_IN]; S_HID],
    pub b1: [f32; S_HID],
    pub w2: [[f32; S_HID]; S_OUT],
    pub b2: [f32; S_OUT],
}

/// What an animal senses, in the order of the network's inputs (Task 5 fills them).
pub const SIN_LIGHT: usize = 0;
pub const SIN_LIGHT_AHEAD: usize = 1;
pub const SIN_TASTE_UP: usize = 2;
pub const SIN_TASTE_RIGHT: usize = 3;
pub const SIN_TASTE_DOWN: usize = 4;
pub const SIN_TASTE_LEFT: usize = 5;
pub const SIN_FOOD_HERE: usize = 6;
pub const SIN_TOUCH_SOLID: usize = 7;
pub const SIN_TOUCH_CORAL: usize = 8;
pub const SIN_CROWD: usize = 9;
pub const SIN_CURRENT: usize = 10;
pub const SIN_CURRENT_X: usize = 11;
pub const SIN_CURRENT_Y: usize = 12;
pub const SIN_RESERVE: usize = 13;
pub const SIN_HARM: usize = 14;
pub const SIN_O2_STRESS: usize = 15;
pub const SIN_TAN_STRESS: usize = 16;
pub const SIN_SINCE_MEAL: usize = 17;
pub const SIN_STAGE: usize = 18;
/// The first of `SCENT_LEN` scent inputs (19 to 22).
pub const SIN_SCENT: usize = 19;
pub const SIN_ONE: usize = 23;

/// What an animal's network asks for, each from 0 to 1.
pub const SOUT_DIR_X: usize = 0;
pub const SOUT_DIR_Y: usize = 1;
pub const SOUT_SPEED: usize = 2;
pub const SOUT_EAT: usize = 3;
pub const SOUT_HOLD: usize = 4;
pub const SOUT_BREED: usize = 5;
/// Above 0.75 the animal crosses one layer frontwards, below 0.25 one backwards.
pub const SOUT_CROSS: usize = 6;

#[inline(always)]
fn squash(z: f32) -> f32 {
    z / (1.0 + z.abs())
}

impl SwarmNet {
    /// A network without regulation: it answers `levels` whatever it senses.
    pub fn flat(levels: [f32; S_OUT]) -> SwarmNet {
        let bias = |level: f32| {
            // invert out = 0.5 * (squash(z) + 1)
            let s = 2.0 * level.clamp(1e-4, 1.0 - 1e-4) - 1.0;
            s / (1.0 - s.abs())
        };
        SwarmNet { w1: [[0.0; S_IN]; S_HID], b1: [0.0; S_HID], w2: [[0.0; S_HID]; S_OUT], b2: levels.map(bias) }
    }

    /// Outputs in `[0, 1]` for one set of inputs.
    pub fn eval(&self, x: &[f32; S_IN]) -> [f32; S_OUT] {
        let mut hidden = [0.0f32; S_HID];
        for j in 0..S_HID {
            let mut z = self.b1[j];
            for i in 0..S_IN {
                z += self.w1[j][i] * x[i];
            }
            hidden[j] = squash(z);
        }
        let mut out = [0.0f32; S_OUT];
        for k in 0..S_OUT {
            let mut z = self.b2[k];
            for j in 0..S_HID {
                z += self.w2[k][j] * hidden[j];
            }
            out[k] = 0.5 * (squash(z) + 1.0);
        }
        out
    }

    /// A copy with every number moved by a normal draw of spread `sigma`, from `rng`.
    pub fn mutated(&self, rng: &mut Rng, sigma: f32) -> SwarmNet {
        let mut n = self.clone();
        let mut nudge = |v: &mut f32| *v += sigma * rng.gauss() as f32;
        n.w1.iter_mut().flatten().for_each(&mut nudge);
        n.b1.iter_mut().for_each(&mut nudge);
        n.w2.iter_mut().flatten().for_each(&mut nudge);
        n.b2.iter_mut().for_each(&mut nudge);
        n
    }

    /// Whether every weight is a number.
    pub fn is_finite(&self) -> bool {
        self.w1.iter().flatten().chain(&self.b1).chain(self.w2.iter().flatten()).chain(&self.b2).all(|v| v.is_finite())
    }
}

/// The stock of an animal species from the bytes of its `stock.bin`: exactly the networks
/// `write_swarm_stock` wrote, every weight a number. Anything else is refused by the name.
pub fn read_swarm_stock(name: &str, bytes: &[u8]) -> Result<Vec<SwarmNet>, String> {
    let refused = || format!("{name}: stock.bin is damaged or made for another program");
    let (nets, rest) = postcard::take_from_bytes::<Vec<SwarmNet>>(bytes).map_err(|_| refused())?;
    if !rest.is_empty() || !nets.iter().all(SwarmNet::is_finite) {
        return Err(refused());
    }
    Ok(nets)
}

/// The bytes of a `stock.bin` holding these networks, in this order.
pub fn write_swarm_stock(nets: &[SwarmNet]) -> Vec<u8> {
    postcard::to_allocvec(nets).expect("serialising to memory cannot fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{hash64, unit};

    fn random_input(seed: u64) -> [f32; S_IN] {
        std::array::from_fn(|k| (unit(hash64(seed, k as u64, 0, 3)) * 6.0 - 3.0) as f32)
    }

    fn weights(n: &SwarmNet) -> Vec<f32> {
        n.w1.iter().flatten().chain(&n.b1).chain(n.w2.iter().flatten()).chain(&n.b2).copied().collect()
    }

    #[test]
    fn flat_answers_its_levels_whatever_the_inputs() {
        let levels = [0.1, 0.9, 0.5, 0.3, 0.7, 0.02, 0.98];
        let n = SwarmNet::flat(levels);
        for seed in [1, 2] {
            for (o, l) in n.eval(&random_input(seed)).iter().zip(levels) {
                assert!((o - l).abs() < 1e-4, "{o} vs {l}");
            }
        }
    }

    #[test]
    fn mutation_is_deterministic_and_small() {
        let parent = SwarmNet::flat([0.5; S_OUT]);
        let sigma = 0.05;
        let a = parent.mutated(&mut Rng::new(7, 1, 2), sigma);
        let b = parent.mutated(&mut Rng::new(7, 1, 2), sigma);
        assert_eq!(a, b);
        let c = parent.mutated(&mut Rng::new(7, 1, 3), sigma);
        assert_ne!(a, c, "another key gives another mutant");
        let (pw, aw) = (weights(&parent), weights(&a));
        let mean = pw.iter().zip(&aw).map(|(p, q)| (p - q).abs()).sum::<f32>() / pw.len() as f32;
        assert!(mean > 0.0 && mean < 2.0 * sigma, "mean change {mean}");
        assert!(a.is_finite());
    }

    #[test]
    fn stock_round_trips() {
        let nets =
            vec![SwarmNet::flat([0.5; S_OUT]), SwarmNet::flat([0.2; S_OUT]).mutated(&mut Rng::new(1, 2, 3), 0.1)];
        assert_eq!(read_swarm_stock("x", &write_swarm_stock(&nets)).unwrap(), nets);
        let mut nan = nets[0].clone();
        nan.w1[3][5] = f32::NAN;
        assert!(!nan.is_finite());
        let err = read_swarm_stock("x", &write_swarm_stock(&[nan])).unwrap_err();
        assert!(err.contains("x: stock.bin"), "{err}");
        let mut long = write_swarm_stock(&nets);
        long.push(0);
        assert!(read_swarm_stock("x", &long).is_err());
        assert!(read_swarm_stock("x", &[]).is_err());
    }
}
