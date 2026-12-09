//! A forager's brain (framework design, section 3 "Forager brains" and "Learning"): a network
//! with memory, whose 16 hidden units feed back into themselves at the next step, and which
//! learns during the animal's life by reward-gated Hebbian plasticity. Its inherited part
//! (`ForagerNet`: weights, plasticity numbers, learning rate and the weights of the modulating
//! signal) is passed on in patch 2c; the mind it builds in life (`ForagerMind`: learned weights,
//! hidden state, Hebbian trace) is not.

use serde::{Deserialize, Serialize};

use crate::animal::brain::{
    S_OUT, SOUT_BREED, SOUT_CROSS, SOUT_DIR_X, SOUT_DIR_Y, SOUT_EAT, SOUT_HOLD, SOUT_JUMP, SOUT_SPEED,
};

/// Senses, hidden units and outputs of a forager's network (author's calls, 2026-12-09).
pub const F_IN: usize = 32;
pub const F_HID: usize = 16;
pub const F_OUT: usize = 7;

/// What a forager senses, in its network's input order (`senses::sense_forager`). Its own list:
/// the swarm's `SIN_*` are not used. Taste is `ln(1 + food / 0.05 mol C per m³)`, light
/// `ln(1 + PAR / 100)`, both as the swarm's are scaled.
pub const FIN_LIGHT: usize = 0;
/// The light one fine cell along its heading.
pub const FIN_LIGHT_AHEAD: usize = 1;
/// The taste one fine cell up, right, down and left, as differences from here (on the glass,
/// of the glass's film there; 0 where it cannot stand).
pub const FIN_TASTE_UP: usize = 2;
pub const FIN_TASTE_RIGHT: usize = 3;
pub const FIN_TASTE_DOWN: usize = 4;
pub const FIN_TASTE_LEFT: usize = 5;
pub const FIN_FOOD_HERE: usize = 6;
/// The taste at the same fine cell one place frontwards (rock → front → glass) and one place
/// backwards, as differences from here; 0 where there is none.
pub const FIN_TASTE_FRONT: usize = 7;
pub const FIN_TASTE_BACK: usize = 8;
/// 1 where it can hold on (a surface, or an open glass tile), else 0.
pub const FIN_ON_SURFACE: usize = 9;
pub const FIN_ON_GLASS: usize = 10;
pub const FIN_TOUCH_CORAL: usize = 11;
/// `ln(1 + animals)` in its environment cell.
pub const FIN_CROWD: usize = 12;
/// The current's speed `ln(1 + |v| / 0.01 m/s)` and its direction (x along the tank, y down); 0
/// on the glass, where the boundary layer holds it.
pub const FIN_CURRENT: usize = 13;
pub const FIN_CURRENT_X: usize = 14;
pub const FIN_CURRENT_Y: usize = 15;
pub const FIN_RESERVE: usize = 16;
pub const FIN_HARM: usize = 17;
pub const FIN_O2_STRESS: usize = 18;
pub const FIN_TAN_STRESS: usize = 19;
/// `ln(1 + hours)` since its last meal.
pub const FIN_SINCE_MEAL: usize = 20;
pub const FIN_STAGE: usize = 21;
/// The first of `SCENT_LEN` scent inputs (22 to 25).
pub const FIN_SCENT: usize = 22;
pub const FIN_HEADING_X: usize = 26;
pub const FIN_HEADING_Y: usize = 27;
/// The last body step's gain, `ln(1 + assimilated carbon / body carbon per day)`.
pub const FIN_GAIN: usize = 28;
/// 1 when its last move asked for speed and it stayed.
pub const FIN_BLOCKED: usize = 29;
/// Its place in depth: rock layer 0, front layer 0.5, the glass 1, the back layer 0.
pub const FIN_DEPTH: usize = 30;
pub const FIN_ONE: usize = 31;

/// The forager's outputs, in its network's order; `to_outputs` places them by the swarm's names.
pub const FOUT_DIR_X: usize = 0;
pub const FOUT_DIR_Y: usize = 1;
pub const FOUT_SPEED: usize = 2;
pub const FOUT_EAT: usize = 3;
pub const FOUT_HOLD: usize = 4;
pub const FOUT_BREED: usize = 5;
pub const FOUT_CROSS: usize = 6;

/// Where each block of weights starts in the weight vector: inputs→hidden, hidden→hidden (from
/// the previous step), hidden→outputs, then the output biases. The hidden layer's bias is the
/// input `FIN_ONE`.
const W_IN: usize = 0;
const W_REC: usize = W_IN + F_HID * F_IN;
const W_OUT: usize = W_REC + F_HID * F_HID;
const W_BIAS: usize = W_OUT + F_OUT * F_HID;
pub const N_W: usize = W_BIAS + F_OUT;
/// The weights that learn: all but the output biases.
pub const N_PLASTIC: usize = N_W - F_OUT;

/// The most learning can move a weight from what it inherited, either way (author's call,
/// 2026-12-09; relative to the inherited weight, as a stock net's fitted weights may lie
/// beyond it: final review of 2b).
pub const W_LEARN_MAX: f32 = 4.0;

/// What a forager inherits: its network's weights, each connection's plasticity numbers
/// (A, B, C, D of `A·pre·post + B·pre + C·post + D`), the learning rate `eta`, and the weights
/// of the modulating signal on the energy gained, the harm gained and a bias.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerNet {
    /// `N_W` weights.
    pub w: Vec<f32>,
    /// `N_PLASTIC` connections' plasticity numbers.
    pub plast: Vec<[f32; 4]>,
    pub eta: f32,
    /// gain, harm, bias.
    pub modw: [f32; 3],
}

/// What a forager builds in its life: the weights it has learned, its hidden state, and the
/// Hebbian trace summed since its last body step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerMind {
    /// `N_W` weights it acts by: the inherited ones, changed by learning (biases never).
    pub learned: Vec<f32>,
    pub hidden: [f32; F_HID],
    /// `N_PLASTIC` sums of the Hebbian term since the trace was last applied.
    pub trace: Vec<f32>,
    /// Steps summed in `trace`.
    pub traced: u32,
    /// The modulating signal of the last learning step.
    pub last_m: f32,
}

/// A forager's brain: what it inherited, what it has made of it, and which net of its species'
/// stock it came from (`None`: the naive net, or one inherited in the tank).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerBrain {
    pub net: ForagerNet,
    pub mind: ForagerMind,
    pub from_stock: Option<u32>,
}

fn sigmoid(v: f32) -> f32 {
    1.0 / (1.0 + (-v).exp())
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

impl ForagerNet {
    /// The net that knows nothing: every weight 0, except the output biases of holding and
    /// eating, +3, so that it holds on, eats and stands still. No plasticity, `eta` 0.
    pub fn naive() -> ForagerNet {
        let mut w = vec![0.0; N_W];
        w[W_BIAS + FOUT_HOLD] = 3.0;
        w[W_BIAS + FOUT_EAT] = 3.0;
        ForagerNet { w, plast: vec![[0.0; 4]; N_PLASTIC], eta: 0.0, modw: [0.0; 3] }
    }

    /// This net with `sigma × gauss` added to every weight, plasticity number, the learning rate
    /// and the modulating weights: what a cohort of young inherits from its mother (patch 2c).
    pub fn mutated(&self, rng: &mut crate::rng::Rng, sigma: f32) -> ForagerNet {
        let mut d = || sigma * rng.gauss() as f32;
        ForagerNet {
            w: self.w.iter().map(|v| v + d()).collect(),
            plast: self.plast.iter().map(|p| p.map(|v| v + d())).collect(),
            eta: self.eta + d(),
            modw: self.modw.map(|v| v + d()),
        }
    }

    /// Whether its vectors have their lengths and every number is finite.
    pub fn is_valid(&self) -> bool {
        self.w.len() == N_W
            && self.plast.len() == N_PLASTIC
            && self.w.iter().all(|v| v.is_finite())
            && self.plast.iter().flatten().all(|v| v.is_finite())
            && self.eta.is_finite()
            && self.modw.iter().all(|v| v.is_finite())
    }
}

impl ForagerBrain {
    /// A brain at the start of its life: it acts by its inherited weights, remembers nothing.
    pub fn new(net: ForagerNet, from_stock: Option<u32>) -> ForagerBrain {
        let mind = ForagerMind {
            learned: net.w.clone(),
            hidden: [0.0; F_HID],
            trace: vec![0.0; N_PLASTIC],
            traced: 0,
            last_m: 0.0,
        };
        ForagerBrain { net, mind, from_stock }
    }

    /// One step: `h' = tanh(W_in·x + W_rec·h)`, `o = sigmoid(W_out·h' + b)` by the learned
    /// weights. A sense that is no number counts as 0. Each plastic connection adds
    /// `A·pre·post + B·pre + C·post + D` to the trace: (x_j, h'_i) for inputs, (h_j, h'_i) for
    /// the recurrent connections, (h'_j, o_i) for the outputs. The new hidden state is kept.
    pub fn think(&mut self, x: &[f32; F_IN]) -> [f32; F_OUT] {
        let x: [f32; F_IN] = std::array::from_fn(|j| finite_or_zero(x[j]));
        let l = &self.mind.learned;
        let h = self.mind.hidden;
        let hn: [f32; F_HID] = std::array::from_fn(|i| {
            let mut s = 0.0;
            for j in 0..F_IN {
                s += l[W_IN + i * F_IN + j] * x[j];
            }
            for j in 0..F_HID {
                s += l[W_REC + i * F_HID + j] * h[j];
            }
            finite_or_zero(s.tanh())
        });
        let o: [f32; F_OUT] = std::array::from_fn(|k| {
            let mut s = l[W_BIAS + k];
            for i in 0..F_HID {
                s += l[W_OUT + k * F_HID + i] * hn[i];
            }
            let v = sigmoid(s);
            if v.is_finite() { v } else { 0.5 }
        });
        if self.net.eta != 0.0 {
            let (p, t) = (&self.net.plast, &mut self.mind.trace);
            let mut add = |n: usize, pre: f32, post: f32| {
                let [a, b, c, d] = p[n];
                t[n] += a * pre * post + b * pre + c * post + d;
            };
            for i in 0..F_HID {
                for j in 0..F_IN {
                    add(W_IN + i * F_IN + j, x[j], hn[i]);
                }
                for j in 0..F_HID {
                    add(W_REC + i * F_HID + j, h[j], hn[i]);
                }
            }
            for k in 0..F_OUT {
                for i in 0..F_HID {
                    add(W_OUT + k * F_HID + i, hn[i], o[k]);
                }
            }
        }
        self.mind.hidden = hn;
        self.mind.traced = self.mind.traced.saturating_add(1);
        o
    }

    /// Applies the trace by the modulating signal `m = tanh(modw·[gain, harm_gained, 1])`
    /// (a value that is no number counts as 0): each learned weight moves by
    /// `eta · m · trace / traced`, kept within ±`W_LEARN_MAX` of its inherited value; a move to no number is not
    /// taken. The trace starts again. With nothing traced nothing changes.
    pub fn learn(&mut self, gain: f32, harm_gained: f32) {
        if self.mind.traced == 0 {
            return;
        }
        let (g, h) = (finite_or_zero(gain), finite_or_zero(harm_gained));
        let [kg, kh, kb] = self.net.modw;
        let m = finite_or_zero((kg * g + kh * h + kb).tanh());
        let k = self.net.eta * m / self.mind.traced as f32;
        if k != 0.0 {
            for ((w, t), born) in self.mind.learned.iter_mut().zip(&self.mind.trace).zip(&self.net.w) {
                let moved = *w + k * t;
                if moved.is_finite() {
                    *w = moved.clamp(born - W_LEARN_MAX, born + W_LEARN_MAX);
                }
            }
        }
        self.mind.trace.iter_mut().for_each(|t| *t = 0.0);
        self.mind.traced = 0;
        self.mind.last_m = m;
    }

    /// How far learning has moved its weights: the mean of |learned − inherited|.
    pub fn learned_change(&self) -> f32 {
        let n = self.net.w.len().max(1) as f32;
        self.mind.learned.iter().zip(&self.net.w).map(|(l, w)| (l - w).abs()).sum::<f32>() / n
    }

    /// Whether its net is valid and every number of its mind is finite and of its length.
    pub fn is_finite(&self) -> bool {
        let m = &self.mind;
        self.net.is_valid()
            && m.learned.len() == N_W
            && m.trace.len() == N_PLASTIC
            && m.learned.iter().chain(&m.hidden).chain(&m.trace).all(|v| v.is_finite())
            && m.last_m.is_finite()
    }
}

/// The forager's outputs placed by the swarm's `SOUT_*` names; an output the swarm has and the
/// forager lacks is 0.5 (none asked). Breeding is its spawning output (patch 2c).
pub fn to_outputs(o: &[f32; F_OUT]) -> [f32; S_OUT] {
    let mut out = [0.5; S_OUT];
    out[SOUT_DIR_X] = o[FOUT_DIR_X];
    out[SOUT_DIR_Y] = o[FOUT_DIR_Y];
    out[SOUT_SPEED] = o[FOUT_SPEED];
    out[SOUT_EAT] = o[FOUT_EAT];
    out[SOUT_HOLD] = o[FOUT_HOLD];
    out[SOUT_BREED] = o[FOUT_BREED];
    out[SOUT_CROSS] = o[FOUT_CROSS];
    // a forager does not jump
    out[SOUT_JUMP] = 0.0;
    out
}

const STOCK_MAGIC: &[u8; 4] = b"RFST";
const STOCK_VERSION: u32 = 1;

/// A species' stock of starter nets from its `stock.bin`: the magic `RFST`, a `u32` version 1
/// (little-endian), then the nets in postcard. A damaged file, a net of the wrong length or a
/// number that is no number is refused, named by the species.
pub fn read_forager_stock(name: &str, bytes: &[u8]) -> Result<Vec<ForagerNet>, String> {
    if bytes.len() < 8 || &bytes[..4] != STOCK_MAGIC {
        return Err(format!("{name}: stock.bin is not a stock of forager nets"));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != STOCK_VERSION {
        return Err(format!("{name}: stock.bin is of version {version}; this program reads {STOCK_VERSION}"));
    }
    let nets: Vec<ForagerNet> =
        postcard::from_bytes(&bytes[8..]).map_err(|e| format!("{name}: stock.bin cannot be read: {e}"))?;
    if let Some(k) = nets.iter().position(|n| !n.is_valid()) {
        return Err(format!("{name}: stock net {k} has the wrong length or a number that is no number"));
    }
    Ok(nets)
}

/// The bytes of a `stock.bin` holding `nets` (`read_forager_stock`).
pub fn write_forager_stock(nets: &[ForagerNet]) -> Vec<u8> {
    let mut out = STOCK_MAGIC.to_vec();
    out.extend_from_slice(&STOCK_VERSION.to_le_bytes());
    out.extend(postcard::to_allocvec(&nets.to_vec()).expect("nets serialise"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_naive_net_holds_and_eats_and_stands_still() {
        let mut b = ForagerBrain::new(ForagerNet::naive(), None);
        let o = to_outputs(&b.think(&[0.0; F_IN]));
        assert!(o[SOUT_HOLD] > 0.9 && o[SOUT_EAT] > 0.9);
        assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-6 && (o[SOUT_DIR_X] - 0.5).abs() < 1e-6);
        assert!(ForagerNet::naive().is_valid());
        assert_eq!(to_outputs(&[1.0; F_OUT])[SOUT_JUMP], 0.0, "a forager never jumps");
    }

    #[test]
    fn memory_carries_from_step_to_step() {
        let mut net = ForagerNet::naive();
        net.w[F_HID * F_IN] = 2.0; // hidden 0 feeds itself
        net.w[0] = 3.0; // input 0 drives hidden 0
        let mut b = ForagerBrain::new(net, None);
        let mut x = [0.0; F_IN];
        x[0] = 1.0;
        b.think(&x);
        let kept = b.think(&[0.0; F_IN]);
        assert!(b.mind.hidden[0] > 0.5, "the pulse is remembered: {:?}", kept);
    }

    #[test]
    fn learning_needs_the_modulating_signal_and_stays_bounded() {
        let mut net = ForagerNet::naive();
        // (the inputs drive the hidden units a little, so that both ends of a connection fire)
        net.w[..F_HID * F_IN].iter_mut().for_each(|w| *w = 0.1);
        net.plast.iter_mut().for_each(|p| *p = [1.0, 0.0, 0.0, 0.0]);
        net.eta = 1.0;
        net.modw = [0.0, 0.0, 0.0]; // m = 0: no learning
        let mut b = ForagerBrain::new(net.clone(), None);
        let x = [1.0; F_IN];
        b.think(&x);
        b.learn(1.0, 0.0);
        assert_eq!(b.learned_change(), 0.0);
        net.modw = [5.0, 0.0, 0.0];
        let mut b = ForagerBrain::new(net, None);
        for _ in 0..10_000 {
            b.think(&x);
            b.learn(1.0, 0.0);
        }
        assert!(b.learned_change() > 0.0);
        assert!(b.mind.learned.iter().zip(&b.net.w).all(|(l, w)| l.is_finite() && (l - w).abs() <= W_LEARN_MAX + 1e-4));
        assert_eq!((b.mind.traced, b.mind.trace.iter().all(|t| *t == 0.0)), (0, true));
    }

    #[test]
    fn a_fitted_net_keeps_its_large_weights_when_it_learns_a_little() {
        // a stock net's weights may lie beyond W_LEARN_MAX (the fit is not bounded)
        let mut net = ForagerNet::naive();
        net.w.iter_mut().take(N_PLASTIC).for_each(|w| *w = 10.0);
        net.plast.iter_mut().for_each(|p| *p = [0.0, 0.0, 0.0, 1e-3]);
        (net.eta, net.modw) = (0.05, [1.0, -1.0, 0.0]);
        let mut b = ForagerBrain::new(net, None);
        b.think(&[0.5; F_IN]);
        b.learn(1.0, 0.0);
        assert!(b.mind.learned[..N_PLASTIC].iter().all(|w| (w - 10.0).abs() < 1e-3), "barely moved");
        assert!(b.learned_change() > 0.0 && b.learned_change() < 1e-3);
        // and learning never moves a weight more than W_LEARN_MAX from what it inherited
        for _ in 0..100_000 {
            b.think(&[0.5; F_IN]);
            b.learn(1.0, 0.0);
        }
        assert!(b.mind.learned.iter().zip(&b.net.w).all(|(l, w)| (l - w).abs() <= W_LEARN_MAX + 1e-4));
    }

    #[test]
    fn a_nan_sense_does_not_poison_the_learned_weights() {
        let mut net = ForagerNet::naive();
        net.plast.iter_mut().for_each(|p| *p = [1.0, 1.0, 1.0, 1.0]);
        (net.eta, net.modw) = (1.0, [1.0, 0.0, 1.0]);
        let mut b = ForagerBrain::new(net, None);
        let mut x = [0.0; F_IN];
        x[3] = f32::NAN;
        b.think(&x);
        b.learn(f32::NAN, 0.0);
        assert!(b.is_finite());
    }

    #[test]
    fn a_stock_reads_back_and_refuses_damage() {
        let nets = vec![ForagerNet::naive(), ForagerNet::naive()];
        let bytes = write_forager_stock(&nets);
        assert_eq!(read_forager_stock("trochus", &bytes).unwrap(), nets);
        assert!(read_forager_stock("trochus", &bytes[..bytes.len() - 3]).unwrap_err().contains("trochus"));
        assert_eq!(read_forager_stock("trochus", &write_forager_stock(&[])).unwrap(), vec![]);
        let mut bad = ForagerNet::naive();
        bad.w.pop();
        assert!(read_forager_stock("trochus", &write_forager_stock(&[bad])).unwrap_err().contains("trochus"));
        let mut nan = ForagerNet::naive();
        nan.eta = f32::NAN;
        assert!(read_forager_stock("trochus", &write_forager_stock(&[nan])).is_err());
    }

    #[test]
    fn the_built_in_stock_file_is_what_it_should_be() {
        let bytes = include_bytes!("../../animals/trochus/stock.bin");
        let stock = read_forager_stock("trochus", bytes).unwrap();
        assert!(stock.iter().all(ForagerNet::is_valid));
        assert_eq!(write_forager_stock(&stock), bytes.to_vec(), "the file is what writing its nets gives");
        assert_eq!(crate::animal::species::built_in_animals()[1].forager.as_ref().unwrap().stock, stock);
    }

    #[test]
    fn breed_reaches_the_swarm_outputs() {
        let mut o = [0.5; F_OUT];
        o[FOUT_BREED] = 0.8;
        assert_eq!(to_outputs(&o)[SOUT_BREED], 0.8);
        o[FOUT_BREED] = 0.1;
        assert_eq!(to_outputs(&o)[SOUT_BREED], 0.1);
    }

}
