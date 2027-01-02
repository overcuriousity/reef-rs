//! The crab's network and how it learns in life (design
//! `2026-12-19-stage3-patch5-crab-design.md`, sections 3 and 4). Pure functions: no `World`.

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// The numbers a crab learns by and what drives it, inherited with mutation. The species file's
/// `[crab.seed]` holds the first crabs'.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learning {
    /// How far one surprise moves the policy and the value estimate.
    pub lr_policy: f32,
    pub lr_value: f32,
    /// What a reward one day away is worth against one now.
    pub discount_per_day: f32,
    /// How much of a choice's credit is left at the next choice.
    pub trace_decay: f32,
    /// How much it tries what it does not prefer (1: by its preferences, below: less).
    pub temperature: f32,
    /// The drives: what a unit of harm, a day at full stress and a mating are worth, in days of
    /// resting upkeep.
    pub w_harm: f32,
    pub w_stress: f32,
    pub w_mate: f32,
}

/// What the network reads (`animal::crab::CIN_*`), its hidden units and what it chooses among.
pub const N_CIN: usize = 32;
pub const N_CHID: usize = 16;
pub const N_OPT: usize = 6;
/// No weight leaves this range.
pub const W_MAX: f32 = 8.0;
/// The most one surprise counts, in days of upkeep.
const DELTA_MAX: f32 = 10.0;

/// Where the parts lie among the weights: the hidden layer's (a row per unit) and its biases,
/// the policy's (a row per option) and its biases, the value's and its bias.
pub(crate) const B1: usize = N_CHID * N_CIN;
const WP: usize = B1 + N_CHID;
pub const BP: usize = WP + N_OPT * N_CHID;
const WV: usize = BP + N_OPT;
const BV: usize = WV + N_CHID;
/// How many weights a network has.
pub const N_W: usize = BV + 1;

/// What a crab can choose to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opt {
    Shelter = 0,
    Graze = 1,
    Hunt = 2,
    Nip = 3,
    Explore = 4,
    Mate = 5,
}

impl Opt {
    pub const ALL: [Opt; N_OPT] = [Opt::Shelter, Opt::Graze, Opt::Hunt, Opt::Nip, Opt::Explore, Opt::Mate];
}

/// All weights of a network, or one number for each (`N_W` long; `check`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weights(pub Vec<f32>);

impl Weights {
    pub(crate) fn zero() -> Weights {
        Weights(vec![0.0; N_W])
    }

    /// Makes of the input `sense` what `from` makes of it.
    pub(crate) fn take_sense(&mut self, from: &Weights, sense: usize) {
        for i in (sense..B1).step_by(N_CIN) {
            self.0[i] = from.0[i];
        }
    }

    /// `self = by * self + add`.
    fn decay_add(&mut self, by: f32, add: &Weights) {
        for (w, a) in self.0.iter_mut().zip(&add.0) {
            *w = by * *w + a;
        }
    }
}

/// What a crab inherits: the network it starts life with and the numbers it learns by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub start: Weights,
    pub learn: Learning,
    /// How much it likes each food of its species' file, in the file's order, 0 to 1.
    pub diet: Vec<f32>,
}

/// What a crab has learned: its network now, the credit its recent choices still hold, and
/// what it has gained since the last one. Never inherited.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mind {
    pub now: Weights,
    credit_policy: Weights,
    credit_value: Weights,
    /// What it expected at its last choice.
    last_v: f32,
    /// Reward since its last choice, in days of upkeep.
    pub reward: f32,
}

impl Genome {
    /// A network of random weights of spread `scale`, no taste of its own.
    pub fn random(learn: Learning, rng: &mut Rng, scale: f32) -> Genome {
        Genome { start: Weights((0..N_W).map(|_| rng.gauss() as f32 * scale).collect()), learn, diet: Vec::new() }
    }
}

impl Mind {
    /// A newborn's: its inherited network, nothing learned.
    pub fn new(g: &Genome) -> Mind {
        Mind {
            now: g.start.clone(),
            credit_policy: Weights::zero(),
            credit_value: Weights::zero(),
            last_v: 0.0,
            reward: 0.0,
        }
    }
}

/// The hidden units, the chance of each option at `temperature`, and the value: the reward the
/// crab expects from here on.
pub fn forward(w: &Weights, x: &[f32; N_CIN], temperature: f32) -> ([f32; N_CHID], [f32; N_OPT], f32) {
    let w = &w.0;
    let dot = |from: usize, v: &[f32]| v.iter().zip(&w[from..]).map(|(a, b)| a * b).sum::<f32>();
    let h: [f32; N_CHID] = std::array::from_fn(|j| {
        let z = w[B1 + j] + dot(j * N_CIN, x);
        z / (1.0 + z.abs())
    });
    let logits: [f32; N_OPT] = std::array::from_fn(|k| (w[BP + k] + dot(WP + k * N_CHID, &h)) / temperature);
    let top = logits.iter().copied().fold(f32::MIN, f32::max);
    let e = logits.map(|l| (l - top).exp());
    let sum: f32 = e.iter().sum();
    (h, e.map(|e| e / sum), w[BV] + dot(WV, &h))
}

/// The slopes of an output that depends on the hidden units by `d_h`, down to the first layer.
fn backward(g: &mut Weights, x: &[f32; N_CIN], h: &[f32; N_CHID], d_h: &[f32; N_CHID]) {
    for j in 0..N_CHID {
        // the slope of z / (1 + |z|) is (1 - |h|)^2
        let d = d_h[j] * (1.0 - h[j].abs()).powi(2);
        for (gw, xi) in g.0[j * N_CIN..(j + 1) * N_CIN].iter_mut().zip(x) {
            *gw = d * xi;
        }
        g.0[B1 + j] = d;
    }
}

/// The slope of the value in every weight.
fn grad_value(w: &Weights, x: &[f32; N_CIN]) -> Weights {
    let (h, _, _) = forward(w, x, 1.0);
    let mut g = Weights::zero();
    g.0[WV..BV].copy_from_slice(&h);
    g.0[BV] = 1.0;
    backward(&mut g, x, &h, &std::array::from_fn(|j| w.0[WV + j]));
    g
}

/// The slope of the logarithm of the chance of choosing `opt` in every weight.
fn grad_log_choice(w: &Weights, x: &[f32; N_CIN], opt: Opt, temperature: f32) -> Weights {
    let (h, p, _) = forward(w, x, temperature);
    let mut g = Weights::zero();
    let mut d_h = [0.0; N_CHID];
    for k in 0..N_OPT {
        let d = (f32::from(u8::from(k == opt as usize)) - p[k]) / temperature;
        g.0[BP + k] = d;
        for j in 0..N_CHID {
            g.0[WP + k * N_CHID + j] = d * h[j];
            d_h[j] += d * w.0[WP + k * N_CHID + j];
        }
    }
    backward(&mut g, x, &h, &d_h);
    g
}

/// The chances of the options and the slope, in every weight, of the cross-entropy between the
/// chances `want` and them, added to `g` times `by` (`crab_fit`).
pub(crate) fn add_fit_slope(g: &mut Weights, w: &Weights, x: &[f32; N_CIN], want: &[f32; N_OPT], by: f32) {
    let (h, p, _) = forward(w, x, 1.0);
    let mut d_h = [0.0; N_CHID];
    for k in 0..N_OPT {
        let d = by * (p[k] - want[k]);
        g.0[BP + k] += d;
        for j in 0..N_CHID {
            g.0[WP + k * N_CHID + j] += d * h[j];
            d_h[j] += d * w.0[WP + k * N_CHID + j];
        }
    }
    for j in 0..N_CHID {
        let d = d_h[j] * (1.0 - h[j].abs()).powi(2);
        for (gw, xi) in g.0[j * N_CIN..(j + 1) * N_CIN].iter_mut().zip(x) {
            *gw += d * xi;
        }
        g.0[B1 + j] += d;
    }
}

/// Sets what a network expects to nothing: a first crab has no experience.
pub(crate) fn expect_nothing(w: &mut Weights) {
    w.0[WV..].fill(0.0);
}

/// The option the draw `u` (from 0 to 1) falls on, by the chances the network gives them.
pub fn choose(g: &Genome, m: &Mind, x: &[f32; N_CIN], u: f64) -> Opt {
    let (_, p, _) = forward(&m.now, x, g.learn.temperature);
    let mut sum = 0.0;
    for (opt, p) in Opt::ALL.into_iter().zip(p) {
        sum += f64::from(p);
        if u < sum {
            return opt;
        }
    }
    Opt::Mate
}

/// Learns from what came since the last choice (an actor-critic with eligibility traces): the
/// surprise is the reward plus what the crab expects from here (`x`), less what it expected
/// then; it moves the value estimate and the policy along the credit of the recent choices.
/// `dt_days` is the time since that choice. With `on` false the weights stay (the comparison
/// crabs of the 30-day check). Call it before `choose`, and `note_choice` after.
pub fn learn(g: &Genome, m: &mut Mind, x: &[f32; N_CIN], dt_days: f64, on: bool) {
    let reward = std::mem::take(&mut m.reward);
    if !on {
        return;
    }
    let (_, _, v) = forward(&m.now, x, g.learn.temperature);
    let delta = reward + discount(g, dt_days) * v - m.last_v;
    if delta.is_nan() {
        return;
    }
    let delta = delta.clamp(-DELTA_MAX, DELTA_MAX);
    let rate = |lr: f32, credit: &Weights, kappa: f32| {
        // a step that would overshoot its own surprise is cut (Elsayed, Vasan and Mahmood 2024,
        // arXiv 2410.14606, recalled, not opened)
        let size: f32 = credit.0.iter().map(|c| c.abs()).sum();
        lr / (kappa * lr * delta.abs().max(1.0) * size).max(1.0)
    };
    let (a_v, a_p) = (rate(g.learn.lr_value, &m.credit_value, 2.0), rate(g.learn.lr_policy, &m.credit_policy, 3.0));
    for (i, w) in m.now.0.iter_mut().enumerate() {
        let to = *w + delta * (a_v * m.credit_value.0[i] + a_p * m.credit_policy.0[i]);
        *w = if to.is_finite() { to.clamp(-W_MAX, W_MAX) } else { g.start.0[i] };
    }
}

/// Remembers the choice `opt` made at `x`, `dt_days` after the one before, for the credit of
/// what comes.
pub fn note_choice(g: &Genome, m: &mut Mind, x: &[f32; N_CIN], opt: Opt, dt_days: f64) {
    let by = discount(g, dt_days) * g.learn.trace_decay;
    m.credit_value.decay_add(by, &grad_value(&m.now, x));
    m.credit_policy.decay_add(by, &grad_log_choice(&m.now, x, opt, g.learn.temperature));
    m.last_v = forward(&m.now, x, g.learn.temperature).2;
}

/// What a reward `dt_days` away is worth now.
fn discount(g: &Genome, dt_days: f64) -> f32 {
    g.learn.discount_per_day.powf(dt_days as f32)
}

/// A young crab's genome: every weight, learning number and taste from one parent or the other by
/// chance, then mutated by `sigma`: weights by a tenth of it, learning numbers by a factor.
/// Only what the parents inherited counts, never what they learned.
pub fn crossover(a: &Genome, b: &Genome, rng: &mut Rng, sigma: f32) -> Genome {
    let mut pick = |a: f32, b: f32| if rng.unit() < 0.5 { a } else { b };
    let mut start = Weights(a.start.0.iter().zip(&b.start.0).map(|(&a, &b)| pick(a, b)).collect());
    let mut l = Learning {
        lr_policy: pick(a.learn.lr_policy, b.learn.lr_policy),
        lr_value: pick(a.learn.lr_value, b.learn.lr_value),
        discount_per_day: pick(a.learn.discount_per_day, b.learn.discount_per_day),
        trace_decay: pick(a.learn.trace_decay, b.learn.trace_decay),
        temperature: pick(a.learn.temperature, b.learn.temperature),
        w_harm: pick(a.learn.w_harm, b.learn.w_harm),
        w_stress: pick(a.learn.w_stress, b.learn.w_stress),
        w_mate: pick(a.learn.w_mate, b.learn.w_mate),
    };
    let mut diet: Vec<f32> = a.diet.iter().zip(&b.diet).map(|(&a, &b)| pick(a, b)).collect();
    for w in &mut start.0 {
        *w = (*w + 0.1 * sigma * rng.gauss() as f32).clamp(-W_MAX, W_MAX);
    }
    for v in [&mut l.lr_policy, &mut l.lr_value, &mut l.discount_per_day, &mut l.trace_decay] {
        *v = (*v * (sigma * rng.gauss() as f32).exp()).clamp(0.0, 1.0);
    }
    l.temperature = (l.temperature * (sigma * rng.gauss() as f32).exp()).clamp(0.1, 10.0);
    for v in [&mut l.w_harm, &mut l.w_stress, &mut l.w_mate] {
        *v = (*v * (sigma * rng.gauss() as f32).exp()).clamp(0.0, 100.0);
    }
    for v in &mut diet {
        *v = (*v * (sigma * rng.gauss() as f32).exp()).clamp(0.0, 1.0);
    }
    Genome { start, learn: l, diet }
}

/// Whether a network is complete and its weights within their range.
fn check_weights(what: &str, w: &Weights) -> Result<(), String> {
    if w.0.len() != N_W || !w.0.iter().all(|v| v.abs() <= W_MAX) {
        return Err(format!("a crab's {what} network has a weight missing or out of range"));
    }
    Ok(())
}

/// Checks a crab's networks and what it inherited (`check_genome`): complete, finite, within
/// their ranges. Names the first fault.
pub fn check(g: &Genome, m: &Mind, foods: usize) -> Result<(), String> {
    check_genome(g, foods)?;
    check_weights("learned", &m.now)?;
    for w in [&m.credit_policy, &m.credit_value] {
        if w.0.len() != N_W || !w.0.iter().all(|v| v.is_finite()) {
            return Err("a crab's credit has a weight missing or no number".into());
        }
    }
    if !m.last_v.is_finite() || !m.reward.is_finite() {
        return Err("a crab's reward or expectation is no number".into());
    }
    Ok(())
}

/// Checks a genome: its network, its learning numbers and its taste for each of the `foods` of
/// its species.
pub fn check_genome(g: &Genome, foods: usize) -> Result<(), String> {
    check_weights("inherited", &g.start)?;
    if g.diet.len() != foods || !g.diet.iter().all(|v| (0.0..=1.0).contains(v)) {
        return Err(format!("a crab's taste is not {foods} numbers from 0 to 1"));
    }
    let l = &g.learn;
    for (what, v, least, most) in [
        ("lr_policy", l.lr_policy, 0.0, 1.0),
        ("lr_value", l.lr_value, 0.0, 1.0),
        ("discount_per_day", l.discount_per_day, 0.0, 1.0),
        ("trace_decay", l.trace_decay, 0.0, 1.0),
        ("temperature", l.temperature, 0.1, 10.0),
        ("w_harm", l.w_harm, 0.0, 100.0),
        ("w_stress", l.w_stress, 0.0, 100.0),
        ("w_mate", l.w_mate, 0.0, 100.0),
    ] {
        if !(least..=most).contains(&v) {
            return Err(format!("a crab's {what} is {v}, out of {least} to {most}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEARN: Learning = Learning {
        lr_policy: 0.01,
        lr_value: 0.05,
        discount_per_day: 0.37,
        trace_decay: 0.9,
        temperature: 1.0,
        w_harm: 5.0,
        w_stress: 1.0,
        w_mate: 2.0,
    };
    /// Ten minutes, in days.
    const DT: f64 = 600.0 / 86_400.0;

    fn genome(key: u64) -> Genome {
        Genome::random(LEARN, &mut Rng::new(key, 0, 0), 0.3)
    }

    fn sense() -> [f32; N_CIN] {
        std::array::from_fn(|i| [0.2, -0.5, 0.8, 0.0][i % 4])
    }

    /// `n` choices at one unchanging place, each rewarded by `pay(option)`.
    fn live(g: &Genome, m: &mut Mind, n: u64, on: bool, pay: impl Fn(Opt) -> f32) {
        let x = sense();
        for k in 0..n {
            learn(g, m, &x, DT, on);
            let opt = choose(g, m, &x, Rng::new(9, k, 0).unit());
            note_choice(g, m, &x, opt, DT);
            m.reward += pay(opt);
        }
    }

    fn p(g: &Genome, m: &Mind, opt: Opt) -> f32 {
        forward(&m.now, &sense(), g.learn.temperature).1[opt as usize]
    }

    #[test]
    fn forward_gives_probabilities() {
        let g = genome(1);
        let (_, p, v) = forward(&g.start, &sense(), 1.0);
        assert!((p.iter().sum::<f32>() - 1.0).abs() < 1e-6 && p.iter().all(|p| *p > 0.0 && *p < 1.0), "{p:?}");
        assert!(v.is_finite());
        // a hot crab tries more evenly, a cold one keeps to its best
        let most = |t: f32| forward(&g.start, &sense(), t).1.into_iter().fold(0.0, f32::max);
        assert!(most(0.1) > most(1.0) && most(1.0) > most(10.0));
    }

    #[test]
    fn a_draw_picks_the_option_it_falls_on() {
        let g = genome(1);
        let m = Mind::new(&g);
        let x = sense();
        let p = forward(&m.now, &x, 1.0).1;
        assert_eq!(choose(&g, &m, &x, 0.0), Opt::Shelter);
        assert_eq!(choose(&g, &m, &x, f64::from(p[0]) + 1e-4), Opt::Graze);
        assert_eq!(choose(&g, &m, &x, 1.0 - 1e-9), Opt::Mate);
    }

    /// The gradients against finite differences: learning is only as right as they are.
    #[test]
    fn the_gradients_are_the_slopes() {
        let g = genome(3);
        let x = sense();
        let (gv, gp) = (grad_value(&g.start, &x), grad_log_choice(&g.start, &x, Opt::Nip, 0.7));
        for i in (0..N_W).step_by(7) {
            let at = |d: f32| {
                let mut w = g.start.clone();
                w.0[i] += d;
                let (_, p, v) = forward(&w, &x, 0.7);
                (v, p[Opt::Nip as usize].ln())
            };
            let e = 1e-2;
            let ((v1, l1), (v0, l0)) = (at(e), at(-e));
            assert!(((v1 - v0) / (2.0 * e) - gv.0[i]).abs() < 2e-3, "value, weight {i}");
            assert!(((l1 - l0) / (2.0 * e) - gp.0[i]).abs() < 5e-3, "choice, weight {i}");
        }
    }

    #[test]
    fn a_rewarded_option_becomes_likelier() {
        let g = genome(1);
        let mut m = Mind::new(&g);
        live(&g, &mut m, 400, true, |o| if o == Opt::Hunt { 1.0 } else { 0.0 });
        assert!(p(&g, &m, Opt::Hunt) > p(&g, &Mind::new(&g), Opt::Hunt) + 0.05);
    }

    #[test]
    fn a_punished_option_becomes_rarer() {
        let g = genome(1);
        let mut m = Mind::new(&g);
        let before = p(&g, &m, Opt::Nip);
        live(&g, &mut m, 200, true, |o| if o == Opt::Nip { -1.0 } else { 0.0 });
        assert!(p(&g, &m, Opt::Nip) < before - 0.03, "{before} to {}", p(&g, &m, Opt::Nip));
    }

    #[test]
    fn learning_off_changes_nothing() {
        let g = genome(1);
        let mut m = Mind::new(&g);
        live(&g, &mut m, 200, false, |_| 1.0);
        assert_eq!(m.now, g.start);
    }

    #[test]
    fn weights_stay_bounded_under_extreme_reward() {
        let g = genome(2);
        let mut m = Mind::new(&g);
        let x = sense();
        for k in 0..10_000u64 {
            learn(&g, &mut m, &x, DT, true);
            let opt = choose(&g, &m, &x, Rng::new(4, k, 0).unit());
            note_choice(&g, &mut m, &x, opt, DT);
            m.reward = match k % 100 {
                0 => f32::INFINITY,
                1 => f32::NAN,
                _ if k % 2 == 0 => 1.0e6,
                _ => -1.0e6,
            };
        }
        m.reward = 0.0;
        check(&g, &m, 0).unwrap();
    }

    #[test]
    fn broken_numbers_are_named() {
        let g = genome(2);
        let mut m = Mind::new(&g);
        m.now.0[5] = f32::NAN;
        assert!(check(&g, &m, 0).unwrap_err().contains("weight"));
        let mut m = Mind::new(&g);
        m.now.0.pop();
        assert!(check(&g, &m, 0).is_err(), "a weight is missing");
        let mut bad = genome(2);
        bad.learn.temperature = 0.0;
        assert!(check(&bad, &Mind::new(&bad), 0).unwrap_err().contains("temperature"));
    }

    #[test]
    fn crossover_takes_each_weight_from_a_parent() {
        let (a, mut b) = (genome(1), genome(2));
        b.learn.lr_policy = 0.02;
        let child = crossover(&a, &b, &mut Rng::new(5, 0, 0), 0.0);
        let from_a = (0..N_W).filter(|&i| child.start.0[i] == a.start.0[i]).count();
        assert!((0..N_W).all(|i| child.start.0[i] == a.start.0[i] || child.start.0[i] == b.start.0[i]));
        assert!(from_a > N_W / 3 && from_a < 2 * N_W / 3, "{from_a} of {N_W}");
        assert_eq!(crossover(&a, &a, &mut Rng::new(5, 0, 0), 0.0), a);
        let moved = crossover(&a, &a, &mut Rng::new(5, 0, 0), 0.1);
        assert_ne!(moved, a);
        check(&moved, &Mind::new(&moved), 0).unwrap();
    }

    #[test]
    fn a_young_crab_inherits_its_taste() {
        let (mut a, mut b) = (genome(1), genome(2));
        (a.diet, b.diet) = (vec![0.0, 0.1, 0.2, 0.3], vec![1.0, 0.9, 0.8, 0.7]);
        let mut from_a = 0;
        for k in 0..50 {
            let child = crossover(&a, &b, &mut Rng::new(k, 0, 0), 0.0);
            assert_eq!(child.diet.len(), 4);
            assert!((0..4).all(|i| child.diet[i] == a.diet[i] || child.diet[i] == b.diet[i]));
            from_a += (0..4).filter(|&i| child.diet[i] == a.diet[i]).count();
        }
        assert!((60..140).contains(&from_a), "{from_a} of 200");
        let moved = crossover(&b, &b, &mut Rng::new(1, 0, 0), 0.5);
        assert!(moved.diet != b.diet && moved.diet.iter().all(|v| (0.0..=1.0).contains(v)), "{:?}", moved.diet);
        assert!(check(&moved, &Mind::new(&moved), 3).unwrap_err().contains("taste"), "one too many");
    }

    #[test]
    fn a_child_inherits_the_start_not_the_learning() {
        let g = genome(1);
        let mut m = Mind::new(&g);
        live(&g, &mut m, 200, true, |_| 1.0);
        assert_ne!(m.now, g.start, "the parent learned");
        let child = crossover(&g, &g, &mut Rng::new(5, 0, 0), 0.0);
        assert_eq!(Mind::new(&child).now, g.start);
    }
}
