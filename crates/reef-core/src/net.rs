//! The small network that stands in for a cell's regulation.
//!
//! It reads the local chemistry and decides how strongly the strain runs each of its
//! abilities, whether it settles or drifts, and whether it goes dormant. One hidden layer;
//! the activation is `z / (1 + |z|)`, which has the shape of `tanh` at a fraction of the cost.

use serde::{Deserialize, Serialize};

use crate::fields::{Field, N_FIELDS};

pub const N_IN: usize = 12;
pub const N_HID: usize = 8;
/// One output per ability, then attach and dormant.
pub const N_OUT: usize = 9;
/// Porous slots are processed in blocks of this many.
pub const BLOCK: usize = 256;
/// Output index: 1 = settle on surfaces, 0 = drift in open water.
pub const OUT_ATTACH: usize = 7;
/// Output index: 1 = fully dormant.
pub const OUT_DORMANT: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Net {
    pub w1: [[f32; N_IN]; N_HID],
    pub b1: [f32; N_HID],
    pub w2: [[f32; N_HID]; N_OUT],
    pub b2: [f32; N_OUT],
}

#[inline(always)]
fn squash(z: f32) -> f32 {
    z / (1.0 + z.abs())
}

impl Net {
    /// A network without regulation: it answers `levels` whatever its inputs are.
    pub fn flat(levels: [f32; N_OUT]) -> Net {
        let bias = |level: f32| {
            // invert out = 0.5 * (squash(z) + 1)
            let s = 2.0 * level.clamp(1e-4, 1.0 - 1e-4) - 1.0;
            s / (1.0 - s.abs())
        };
        Net {
            w1: [[0.0; N_IN]; N_HID],
            b1: [0.0; N_HID],
            w2: [[0.0; N_HID]; N_OUT],
            b2: levels.map(bias),
        }
    }

    /// Outputs in `[0, 1]` for one set of inputs.
    pub fn eval(&self, x: &[f32; N_IN]) -> [f32; N_OUT] {
        let mut hidden = [0.0f32; N_HID];
        for j in 0..N_HID {
            let mut z = self.b1[j];
            for i in 0..N_IN {
                z += self.w1[j][i] * x[i];
            }
            hidden[j] = squash(z);
        }
        let mut out = [0.0f32; N_OUT];
        for k in 0..N_OUT {
            let mut z = self.b2[k];
            for j in 0..N_HID {
                z += self.w2[k][j] * hidden[j];
            }
            out[k] = 0.5 * (squash(z) + 1.0);
        }
        out
    }

    /// The same as `eval` for the first `n` columns of a block, laid out so the compiler
    /// can vectorise it.
    pub fn eval_block(&self, x: &[[f32; BLOCK]; N_IN], n: usize, out: &mut [[f32; BLOCK]; N_OUT]) {
        let mut hidden = [[0.0f32; BLOCK]; N_HID];
        for j in 0..N_HID {
            let h = &mut hidden[j][..n];
            h.fill(self.b1[j]);
            for i in 0..N_IN {
                let w = self.w1[j][i];
                for (hv, xv) in h.iter_mut().zip(&x[i][..n]) {
                    *hv += w * xv;
                }
            }
            for hv in h.iter_mut() {
                *hv = squash(*hv);
            }
        }
        for k in 0..N_OUT {
            let o = &mut out[k][..n];
            o.fill(self.b2[k]);
            for j in 0..N_HID {
                let w = self.w2[k][j];
                for (ov, hv) in o.iter_mut().zip(&hidden[j][..n]) {
                    *ov += w * hv;
                }
            }
            for ov in o.iter_mut() {
                *ov = 0.5 * (squash(*ov) + 1.0);
            }
        }
    }
}

/// What a strain senses in one place, scaled to order one.
///
/// Order: oxygen, ammonia, nitrite, nitrate, phosphate, labile carbon, particulate carbon,
/// light, temperature, its own density, the density of everything, and a constant 1.
/// Concentrations are in mol/m³, `par` in µmol photons per m² per s, densities in mol C/m³.
pub fn inputs(conc: &[f64; N_FIELDS], par: f64, temp_c: f64, own_c_m3: f64, total_c_m3: f64) -> [f32; N_IN] {
    let mut x = shared_inputs(conc, par, temp_c, total_c_m3);
    x[IN_OWN] = own_density_input(own_c_m3);
    x
}

/// Index of the input that carries a strain's own density.
pub const IN_OWN: usize = 9;

/// The one input that differs between the strains of a place.
pub fn own_density_input(own_c_m3: f64) -> f32 {
    (1.0 + own_c_m3.max(0.0) / 10.0).ln() as f32
}

/// The inputs that are the same for every strain in a place; the own-density input is 0.
pub fn shared_inputs(conc: &[f64; N_FIELDS], par: f64, temp_c: f64, total_c_m3: f64) -> [f32; N_IN] {
    let log = |value: f64, reference: f64| (1.0 + value.max(0.0) / reference).ln() as f32;
    [
        log(conc[Field::O2 as usize], 0.2),
        log(conc[Field::Tan as usize], 0.01),
        log(conc[Field::No2 as usize], 0.01),
        log(conc[Field::No3 as usize], 0.1),
        log(conc[Field::Po4 as usize], 0.005),
        log(conc[Field::DomLC as usize], 0.05),
        log(conc[Field::PomC as usize], 0.05),
        log(par, 100.0),
        ((temp_c - 25.0) / 5.0) as f32,
        0.0,
        log(total_c_m3, 10.0),
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{Field, N_FIELDS};
    use crate::rng::{hash64, unit};

    fn random_net(seed: u64, scale: f32) -> Net {
        let mut k = 0u64;
        let mut r = || {
            k += 1;
            (unit(hash64(seed, k, 0, 0)) as f32 * 2.0 - 1.0) * scale
        };
        Net {
            w1: std::array::from_fn(|_| std::array::from_fn(|_| r())),
            b1: std::array::from_fn(|_| r()),
            w2: std::array::from_fn(|_| std::array::from_fn(|_| r())),
            b2: std::array::from_fn(|_| r()),
        }
    }

    fn random_input(seed: u64, i: u64) -> [f32; N_IN] {
        std::array::from_fn(|k| (unit(hash64(seed, i, k as u64, 7)) * 8.0 - 4.0) as f32)
    }

    #[test]
    fn flat_net_ignores_its_inputs() {
        let levels = [0.5, 0.02, 0.9, 0.1, 0.5, 0.5, 0.5, 0.8, 0.02];
        let n = Net::flat(levels);
        for i in 0..200 {
            for (o, l) in n.eval(&random_input(3, i)).iter().zip(levels) {
                assert!((o - l).abs() < 1e-6, "{o} vs {l}");
            }
        }
        assert!(n.w1.iter().flatten().all(|w| *w == 0.0));
        assert!(n.w2.iter().flatten().all(|w| *w == 0.0));
    }

    #[test]
    fn a_net_with_weights_does_respond() {
        let n = random_net(11, 1.0);
        assert_ne!(n.eval(&random_input(3, 1)), n.eval(&random_input(3, 2)));
    }

    #[test]
    fn block_eval_equals_scalar_eval() {
        let n = random_net(5, 2.0);
        let mut x = [[0.0f32; BLOCK]; N_IN];
        for c in 0..BLOCK {
            let v = random_input(9, c as u64);
            for i in 0..N_IN {
                x[i][c] = v[i];
            }
        }
        let mut out = [[0.0f32; BLOCK]; N_OUT];
        n.eval_block(&x, BLOCK, &mut out);
        for c in 0..BLOCK {
            let one = n.eval(&std::array::from_fn(|i| x[i][c]));
            for k in 0..N_OUT {
                assert!((out[k][c] - one[k]).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn outputs_stay_in_unit_interval() {
        for seed in 0..50 {
            let n = random_net(seed, 50.0);
            for i in 0..20 {
                for o in n.eval(&random_input(seed, i)) {
                    assert!((0.0..=1.0).contains(&o) && o.is_finite());
                }
            }
        }
    }

    #[test]
    fn shared_inputs_plus_own_density_equal_inputs() {
        let mut conc = [0.3; N_FIELDS];
        conc[Field::Tan as usize] = 0.02;
        let all = inputs(&conc, 80.0, 27.0, 3.0, 40.0);
        let mut shared = shared_inputs(&conc, 80.0, 27.0, 40.0);
        assert_eq!(shared[IN_OWN], 0.0);
        shared[IN_OWN] = own_density_input(3.0);
        assert_eq!(all, shared);
    }

    #[test]
    fn inputs_are_scaled_and_ordered() {
        let mut conc = [0.0; N_FIELDS];
        let zero = inputs(&conc, 0.0, 25.0, 0.0, 0.0);
        assert_eq!(zero[..11], [0.0; 11]);
        assert_eq!(zero[11], 1.0);
        conc[Field::O2 as usize] = 0.2;
        conc[Field::Tan as usize] = 0.01;
        conc[Field::PomC as usize] = 0.05;
        let x = inputs(&conc, 100.0, 30.0, 10.0, 10.0);
        let ln2 = std::f32::consts::LN_2;
        assert!((x[0] - ln2).abs() < 1e-6); // oxygen at its reference
        assert!((x[1] - ln2).abs() < 1e-6); // ammonia at its reference
        assert_eq!(x[2], 0.0); // nitrite absent
        assert!((x[6] - ln2).abs() < 1e-6); // particulate carbon
        assert!((x[7] - ln2).abs() < 1e-6); // light
        assert!((x[8] - 1.0).abs() < 1e-6); // five degrees above 25
        assert!((x[9] - ln2).abs() < 1e-6 && (x[10] - ln2).abs() < 1e-6);
    }
}
