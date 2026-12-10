//! The starter brains of a forager species, fitted offline (framework design, section 8
//! "Seeds"): its known behaviour written as a plain rule of its senses, recorded on a copy of a
//! tank, and a network fitted to copy it. Nothing here runs in a tank's step; `reef
//! seed-forager` calls it on the desktop, and the nets it gives are the species' stock.

use rayon::prelude::*;

use crate::animal::Forager;
use crate::animal::brain::SOUT_EAT;
use crate::animal::crawl::move_forager;
use crate::animal::forager::*;
use crate::animal::senses::{ScentMap, legacy_forager_senses, sense_forager};
use crate::config::DT_S;
use crate::coral::body::COR_EVERY;
use crate::rng::Rng;
use crate::world::World;

/// The trochus's known behaviour as a rule of its senses (`FIN_*`), giving its outputs
/// (`FOUT_*`). It never runs in a tank. Author's calls, 2026-12-09 (docs/params-changelog.md),
/// each line after the species file's sources:
/// - it always holds on and eats: a trochus grazes as it crawls, and does not let go
///   (Lambrinidis et al. 1997, ACIAR Proc. 79:104; hatchery juveniles graze out the tanks'
///   diatoms, Dwiono et al. 1997, ACIAR Proc. 79:33);
/// - it crawls fast where food is little and slowly where it is rich: speed
///   `max(0.2, 1 / (1 + food_here / 0.5))` on the log-scaled taste (it keeps moving, mostly at
///   night, Jolivet et al. 2015, Movement Ecology 3:26);
/// - it turns up the taste gradient when the gradient's length is above 0.05; otherwise it
///   keeps its heading, and turns 90 degrees to its right when it was blocked;
/// - it crosses frontwards (towards the glass) where the taste there is better by more than
///   0.1, and backwards where the taste behind is.
pub fn trochus_rule(x: &[f32; F_IN]) -> [f32; F_OUT] {
    let mut o = [0.5f32; F_OUT];
    o[FOUT_HOLD] = 1.0;
    o[FOUT_EAT] = 1.0;
    o[FOUT_BREED] = 0.0;
    o[FOUT_SPEED] = (1.0 / (1.0 + x[FIN_FOOD_HERE].max(0.0) / 0.5)).max(0.2);
    let (gx, gy) = (x[FIN_TASTE_RIGHT] - x[FIN_TASTE_LEFT], x[FIN_TASTE_DOWN] - x[FIN_TASTE_UP]);
    let len = (gx * gx + gy * gy).sqrt();
    let (hx, hy) = (x[FIN_HEADING_X], x[FIN_HEADING_Y]);
    let (dx, dy) = if len > 0.05 {
        (gx / len, gy / len)
    } else if x[FIN_BLOCKED] > 0.5 {
        (-hy, hx) // a right turn, with y down
    } else {
        (hx, hy)
    };
    o[FOUT_DIR_X] = (0.5 + 0.5 * dx).clamp(0.0, 1.0);
    o[FOUT_DIR_Y] = (0.5 + 0.5 * dy).clamp(0.0, 1.0);
    o[FOUT_CROSS] = if x[FIN_TASTE_FRONT] > 0.1 {
        1.0
    } else if x[FIN_TASTE_BACK] > 0.1 {
        0.0
    } else {
        0.5
    };
    o
}

/// What the rule did: one run per snail, in time order, each sample its senses and the rule's
/// outputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub runs: Vec<Vec<([f32; F_IN], [f32; F_OUT])>>,
}

/// Records the trochus rule on a copy of `w`: `snails` adult trochus on surfaces of the rock
/// layer drawn by `seed`, each step sensing (`sense_forager`), answered by `trochus_rule` and
/// moved by it (`move_forager`), eating, breathing and growing on the body steps as in a tank;
/// the copy is stepped `steps` times and thrown away. A tank without trochus or without rock
/// gives an empty recording.
pub fn record(w: &World, snails: usize, steps: usize, seed: u64) -> Recording {
    const SALT_RECORD: u64 = 0xA41C_0001;
    let mut w = w.clone();
    let Some(sp) = w.animals.defs.iter().position(|d| d.name == "trochus") else { return Recording::default() };
    let def = w.animals.defs[sp].clone();
    let sites = w.rock_sites();
    if sites.is_empty() || snails == 0 {
        return Recording::default();
    }
    let mut rng = Rng::new(seed ^ SALT_RECORD, 0, 0);
    let mut snail: Vec<Forager> = (0..snails)
        .map(|k| {
            let (fx, fy) = sites[(rng.next_u64() % sites.len() as u64) as usize];
            let mut f = Forager::of(&def, sp as u16, w.animals.next_id + k as u64, ForagerBrain::new(ForagerNet::naive(), None));
            (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
            f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
            f.a.reserve = 0.5 * def.body.reserve_max * def.body.c_adult;
            f
        })
        .collect();
    let mut rec = Recording { runs: vec![Vec::with_capacity(steps); snails] };
    let mut alive = vec![true; snails];
    for _ in 0..steps {
        let cache = match w.cache.take() {
            Some(c) => c,
            None => Box::new(w.build_cache()),
        };
        let scent = ScentMap::build(&w.animals, &w);
        let mut eats = vec![0.0f32; snails];
        for (k, f) in snail.iter_mut().enumerate() {
            if !alive[k] {
                continue;
            }
            let shared = sense_forager(&w, &cache, &scent, &def, f);
            let x = legacy_forager_senses(&shared, f);
            let o = trochus_rule(&x);
            rec.runs[k].push((x, o));
            let out = to_outputs(&o);
            eats[k] = out[SOUT_EAT];
            move_forager(&w, f, &out, DT_S);
            f.a.age_s += DT_S;
            f.a.since_meal_s += DT_S;
        }
        if w.step % COR_EVERY == 2 {
            let dt_s = COR_EVERY as f64 * DT_S;
            for (k, f) in snail.iter_mut().enumerate() {
                if alive[k] {
                    alive[k] = w.forager_body(&cache, f, eats[k], 0.0, 1.0, dt_s);
                }
            }
        }
        w.cache = Some(cache);
        w.step();
    }
    rec
}

/// How well a net copies a recording: the mean squared difference of its outputs from the
/// rule's, and the share of samples where every output is within 0.1 of the rule's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitReport {
    pub mse: f64,
    pub agreement: f64,
}

/// Runs `net`'s inherited weights (no learning) through every run of `rec`, each from a hidden
/// state of 0: the report, and per run the hidden states after each sample.
fn evaluate(net: &ForagerNet, rec: &Recording) -> FitReport {
    let per_run: Vec<(f64, usize, usize)> = rec
        .runs
        .par_iter()
        .map(|run| {
            let mut b = ForagerBrain::new(ForagerNet { plast: Vec::new(), eta: 0.0, ..net.clone() }, None);
            let (mut se, mut agree) = (0.0f64, 0usize);
            for (x, want) in run {
                let o = b.think(x);
                let mut all = true;
                for k in 0..F_OUT {
                    let d = (o[k] - want[k]) as f64;
                    se += d * d;
                    all &= d.abs() <= 0.1;
                }
                agree += usize::from(all);
            }
            (se, agree, run.len())
        })
        .collect();
    let (se, agree, n) = per_run.iter().fold((0.0, 0, 0), |(s, a, n), r| (s + r.0, a + r.1, n + r.2));
    if n == 0 {
        return FitReport { mse: f64::INFINITY, agreement: 0.0 };
    }
    FitReport { mse: se / (n * F_OUT) as f64, agreement: agree as f64 / n as f64 }
}

/// Solves `a · x = b` for a symmetric positive definite `a` (`n` × `n`, row-major) by
/// Cholesky; `None` when it is not.
fn solve_spd(a: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if s <= 0.0 {
                    return None;
                }
                l[i * n + i] = s.sqrt();
            } else {
                l[i * n + j] = s / l[j * n + j];
            }
        }
    }
    let mut y = vec![0.0; n];
    for i in 0..n {
        let s: f64 = (0..i).map(|k| l[i * n + k] * y[k]).sum();
        y[i] = (b[i] - s) / l[i * n + i];
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| l[k * n + i] * x[k]).sum();
        x[i] = (y[i] - s) / l[i * n + i];
    }
    Some(x)
}

/// Fits a net to copy `rec`, deterministic for a given `seed`, in two stages:
/// 1. The inputs→hidden and hidden→hidden weights are drawn from `N(0, 1/√fan_in)`, the
///    recurrent block scaled to a spectral radius of 0.9; the output layer is solved by ridge
///    regression (λ = 1e-3) on the logit of the rule's outputs clamped to [0.02, 0.98], with
///    the hidden state run through each run from 0.
/// 2. A (1+1) evolution strategy, step 0.02 kept by the 1/5 rule, `tries` times over all
///    inherited weights, keeping whichever is better by mean squared difference.
///
/// The plasticity numbers are drawn from `N(0, 0.01)`, `eta` is 0.05 and `modw` [1, −1, 0]
/// (author's calls, 2026-12-09).
pub fn fit(rec: &Recording, seed: u64, tries: usize) -> (ForagerNet, FitReport) {
    const SALT_FIT: u64 = 0xA41C_0002;
    let mut rng = Rng::new(seed ^ SALT_FIT, 0, 0);
    let mut net = ForagerNet::naive();
    let (w_in, w_rec, w_out, w_bias) = (0, F_HID * F_IN, F_HID * F_IN + F_HID * F_HID, N_W - F_OUT);
    for i in 0..F_HID * F_IN {
        net.w[w_in + i] = (rng.gauss() / (F_IN as f64).sqrt()) as f32;
    }
    for i in 0..F_HID * F_HID {
        net.w[w_rec + i] = (rng.gauss() / (F_HID as f64).sqrt()) as f32;
    }
    // the recurrent block's spectral radius, by the power method on |W| (an upper estimate
    // of the largest eigenvalue's size), then scaled to 0.9
    let rec_block: Vec<f64> = net.w[w_rec..w_out].iter().map(|v| *v as f64).collect();
    let mut v = vec![1.0f64; F_HID];
    let mut radius = 0.0;
    for _ in 0..100 {
        let mut nv = vec![0.0; F_HID];
        for i in 0..F_HID {
            for j in 0..F_HID {
                nv[i] += rec_block[i * F_HID + j].abs() * v[j];
            }
        }
        let norm = nv.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm == 0.0 {
            break;
        }
        radius = norm / v.iter().map(|x| x * x).sum::<f64>().sqrt();
        v = nv.iter().map(|x| x / norm).collect();
    }
    if radius > 0.0 {
        let k = 0.9 / radius;
        net.w[w_rec..w_out].iter_mut().for_each(|w| *w = (*w as f64 * k) as f32);
    }
    // the hidden states the drawn layers give, through every run from 0
    let m = F_HID + 1;
    let mut hth = vec![0.0f64; m * m];
    let mut htt = vec![vec![0.0f64; m]; F_OUT];
    {
        let mut b = ForagerBrain::new(net.clone(), None);
        for run in &rec.runs {
            b.mind.hidden = [0.0; F_HID];
            for (x, want) in run {
                b.think(x);
                let mut h = [1.0f64; F_HID + 1];
                for i in 0..F_HID {
                    h[i] = b.mind.hidden[i] as f64;
                }
                for i in 0..m {
                    for j in 0..m {
                        hth[i * m + j] += h[i] * h[j];
                    }
                }
                for k in 0..F_OUT {
                    let t = (want[k] as f64).clamp(0.02, 0.98);
                    let logit = (t / (1.0 - t)).ln();
                    for i in 0..m {
                        htt[k][i] += h[i] * logit;
                    }
                }
            }
        }
    }
    for i in 0..m {
        hth[i * m + i] += 1e-3;
    }
    for k in 0..F_OUT {
        if let Some(x) = solve_spd(&hth, &htt[k], m) {
            for i in 0..F_HID {
                net.w[w_out + k * F_HID + i] = x[i] as f32;
            }
            net.w[w_bias + k] = x[F_HID] as f32;
        }
    }
    // the evolution strategy over every inherited weight
    let mut best = evaluate(&net, rec);
    let mut step = 0.02f64;
    let (mut tried, mut better) = (0usize, 0usize);
    for _ in 0..tries {
        let mut trial = net.clone();
        for w in &mut trial.w {
            *w += (step * rng.gauss()) as f32;
        }
        let r = evaluate(&trial, rec);
        tried += 1;
        if r.mse < best.mse {
            (net, best) = (trial, r);
            better += 1;
        }
        if tried == 20 {
            // the 1/5 rule: widen when more than a fifth of the tries succeed, narrow otherwise
            step *= if better * 5 > tried { 1.5 } else { 0.82 };
            (tried, better) = (0, 0);
        }
    }
    net.plast = (0..N_PLASTIC)
        .map(|_| std::array::from_fn(|_| (0.01 * rng.gauss()) as f32))
        .collect();
    net.eta = 0.05;
    net.modw = [1.0, -1.0, 0.0];
    (net, best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::brain::{SOUT_EAT, SOUT_HOLD, SOUT_SPEED};
    use crate::animal::forager::{F_OUT, FIN_ON_SURFACE, to_outputs};

    /// A recording of `runs` runs of `len` samples of senses that wander slowly (as a snail's
    /// do from step to step), answered by a simple smooth rule: each output the sigmoid of its
    /// own mix of the same three senses.
    fn synthetic_recording(runs: usize, len: usize, seed: u64) -> Recording {
        let mut rng = crate::rng::Rng::new(seed, 0, 0);
        let runs = (0..runs)
            .map(|_| {
                let mut x = [0.0f32; F_IN];
                x.iter_mut().for_each(|v| *v = rng.unit() as f32);
                (0..len)
                    .map(|_| {
                        x.iter_mut().for_each(|v| *v = (*v + 0.05 * rng.gauss() as f32).clamp(0.0, 1.0));
                        x[crate::animal::forager::FIN_ONE] = 1.0;
                        let o: [f32; F_OUT] = std::array::from_fn(|k| {
                            let k = k as f32;
                            let s = (1.0 + 0.3 * k) * x[0] - (2.0 - 0.2 * k) * x[1] + 0.5 * x[2] + 0.1 * k - 0.3;
                            1.0 / (1.0 + (-s).exp())
                        });
                        (x, o)
                    })
                    .collect()
            })
            .collect();
        Recording { runs }
    }

    #[test]
    fn the_rule_holds_eats_and_keeps_moving() {
        let mut x = [0.0; F_IN];
        x[FIN_ON_SURFACE] = 1.0;
        let o = to_outputs(&trochus_rule(&x));
        assert_eq!((o[SOUT_HOLD], o[SOUT_EAT]), (1.0, 1.0));
        assert!(o[SOUT_SPEED] >= 0.2);
    }

    #[test]
    fn the_rule_turns_up_the_taste_and_away_when_blocked() {
        use crate::animal::forager::*;
        let mut x = [0.0; F_IN];
        x[FIN_HEADING_X] = 1.0;
        x[FIN_TASTE_DOWN] = 0.3;
        let o = trochus_rule(&x);
        assert!(o[FOUT_DIR_Y] > 0.9 && (o[FOUT_DIR_X] - 0.5).abs() < 0.05, "down the taste: {o:?}");
        let mut flat = [0.0; F_IN];
        flat[FIN_HEADING_X] = 1.0;
        assert!(trochus_rule(&flat)[FOUT_DIR_X] > 0.9, "keeps its heading");
        flat[FIN_BLOCKED] = 1.0;
        let turned = trochus_rule(&flat);
        assert!(turned[FOUT_DIR_Y] > 0.9, "a right turn, y down: {turned:?}");
        let mut rich = flat;
        (rich[FIN_BLOCKED], rich[FIN_FOOD_HERE]) = (0.0, 5.0);
        assert!(trochus_rule(&rich)[FOUT_SPEED] < trochus_rule(&flat)[FOUT_SPEED], "slower where food is rich");
        let mut ahead = [0.0; F_IN];
        ahead[FIN_TASTE_FRONT] = 0.2;
        assert_eq!(trochus_rule(&ahead)[FOUT_CROSS], 1.0);
        ahead[FIN_TASTE_FRONT] = 0.0;
        ahead[FIN_TASTE_BACK] = 0.2;
        assert_eq!(trochus_rule(&ahead)[FOUT_CROSS], 0.0);
    }

    #[test]
    fn the_fit_copies_a_simple_rule() {
        let rec = synthetic_recording(4, 200, 7);
        let (net, rep) = fit(&rec, 1, 300);
        assert!(net.is_valid());
        assert!(rep.agreement > 0.8, "{rep:?}");
        assert_eq!(fit(&rec, 1, 300).1, rep, "deterministic");
        assert!(net.plast.iter().flatten().any(|p| *p != 0.0) && net.eta == 0.05 && net.modw == [1.0, -1.0, 0.0]);
    }

    #[test]
    fn a_recording_follows_each_snail_on_a_tiny_tank() {
        let w = crate::testutil::small_world(3);
        let start = w.clone();
        let rec = record(&w, 2, 3, 1);
        assert_eq!(rec.runs.len(), 2);
        assert!(rec.runs.iter().all(|r| r.len() == 3));
        assert!(rec.runs.iter().flatten().all(|(x, o)| x.iter().chain(o).all(|v| v.is_finite())));
        assert!(w.animals.foragers.is_empty() && w.step == start.step, "the tank given is not changed");
    }
}
