//! Seeds for the animal hatchery (design section 8): a species' known behaviour written as a
//! plain rule of the senses, and a network fitted offline to copy it. The rule runs nowhere in
//! the tank: the fitted network is put into the hatchery's first generation beside the flat
//! network, and selection decides what is kept (master spec 7).

use crate::animal::brain::*;
use crate::rng::Rng;

/// Light below which a copepod takes it for night: `ln(1 + PAR / 100)` of 0.05 is a PAR of about
/// 5 µmol photons/m²/s, the moon and the dark (author's call).
const NIGHT_LIGHT: f32 = 0.05;
/// A taste difference that counts as a way to go (author's call).
const TASTE_STEP: f32 = 0.01;
/// The reserve share at which an adult breeds (author's call; the body also checks its own
/// `brood_reserve`).
const BREED_RESERVE: f32 = 0.5;

/// Tisbe's behaviour as a rule of what it senses (outputs as `SwarmNet::eval` gives them,
/// each from 0 to 1, a direction's 0.5 being none):
/// - By day it holds surfaces and grazes their films (Bergmans 1981, J. Mar. Biol. Ass. U.K.
///   61:691, read 2026-12-07: Tisbe feeds on the bacteria and algae of surface films), crawling
///   toward where the taste of food is stronger (author's call: the gradient is followed, faster
///   the steeper it is).
/// - By day in open water it swims down to settle again (author's call: harpacticoids are
///   bottom-living, Bergmans 1981).
/// - At night it lets go of the surface and swims up into the water, where it eats what
///   drifts (demersal zooplankton leave the reef's surfaces at night: Alldredge & King 1977,
///   Mar. Biol. 41:317; cited from memory, not checked in this session).
/// - It lets go and swims up away from a coral it touches (author's call: the polyps catch it;
///   Hoogenboom et al. 2015, J. Exp. Biol. 218:3866, read 2026-12-06).
/// - It breeds when its reserve allows (author's call; the body checks the rest).
/// - It stays in its layer.
pub fn scripted_tisbe(x: &[f32; S_IN]) -> [f32; S_OUT] {
    let mut o = [0.5f32; S_OUT];
    o[SOUT_EAT] = 1.0;
    o[SOUT_CROSS] = 0.5;
    o[SOUT_BREED] = if x[SIN_RESERVE] >= BREED_RESERVE { 1.0 } else { 0.0 };
    let night = x[SIN_LIGHT] < NIGHT_LIGHT;
    let on_surface = x[SIN_TOUCH_SOLID] > 0.5;
    if x[SIN_TOUCH_CORAL] > 0.5 || night {
        // up into the water, holding nothing
        o[SOUT_HOLD] = 0.0;
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 0.0;
        o[SOUT_SPEED] = if x[SIN_TOUCH_CORAL] > 0.5 { 1.0 } else { 0.3 };
        return o;
    }
    o[SOUT_HOLD] = 1.0;
    if !on_surface {
        // down to a surface
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 1.0;
        o[SOUT_SPEED] = 1.0;
        return o;
    }
    // up the taste of food, on the surface
    let gx = x[SIN_TASTE_RIGHT] - x[SIN_TASTE_LEFT];
    let gy = x[SIN_TASTE_DOWN] - x[SIN_TASTE_UP];
    let len = (gx * gx + gy * gy).sqrt();
    if len > TASTE_STEP {
        o[SOUT_DIR_X] = 0.5 + 0.5 * gx / len;
        o[SOUT_DIR_Y] = 0.5 + 0.5 * gy / len;
        o[SOUT_SPEED] = (len / (10.0 * TASTE_STEP)).clamp(0.2, 1.0);
    } else {
        o[SOUT_SPEED] = 0.0;
    }
    o
}

/// Recorded senses widened to the situations a fit must see: each sample as recorded, by
/// night (no light), by day (the light of a lit rock face), touching a coral, and with a low
/// and a high reserve, from `seed`.
pub fn widen(samples: &[[f32; S_IN]], seed: u64) -> Vec<[f32; S_IN]> {
    let mut out = Vec::with_capacity(samples.len() * 4);
    for (k, s) in samples.iter().enumerate() {
        let mut rng = Rng::new(seed, k as u64, 0);
        let reserve = rng.unit() as f32;
        out.push(*s);
        let mut night = *s;
        night[SIN_LIGHT] = 0.0;
        night[SIN_LIGHT_AHEAD] = 0.0;
        night[SIN_RESERVE] = reserve;
        out.push(night);
        let mut day = *s;
        day[SIN_LIGHT] = day[SIN_LIGHT].max(1.0);
        day[SIN_LIGHT_AHEAD] = day[SIN_LIGHT_AHEAD].max(1.0);
        day[SIN_RESERVE] = 1.0 - reserve;
        out.push(day);
        if rng.unit() < 0.25 {
            let mut touch = day;
            touch[SIN_TOUCH_CORAL] = 1.0;
            out.push(touch);
        }
    }
    out
}

/// Mean squared difference of `net` from `rule` over `samples`, per output.
pub fn mismatch(net: &SwarmNet, rule: fn(&[f32; S_IN]) -> [f32; S_OUT], samples: &[[f32; S_IN]]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|x| {
            let (a, b) = (net.eval(x), rule(x));
            a.iter().zip(&b).map(|(p, q)| f64::from(p - q).powi(2)).sum::<f64>()
        })
        .sum();
    sum / (samples.len() * S_OUT) as f64
}

/// The hidden units' answers to `x`, and the constant 1.
fn hidden_of(net: &SwarmNet, x: &[f32; S_IN]) -> [f64; S_HID + 1] {
    let mut h = [1.0f64; S_HID + 1];
    for j in 0..S_HID {
        let mut z = net.b1[j];
        for i in 0..S_IN {
            z += net.w1[j][i] * x[i];
        }
        h[j] = f64::from(z / (1.0 + z.abs()));
    }
    h
}

/// Sets `net`'s output layer to the ridge least-squares fit of the rule's outputs, taken back
/// through the output's squashing (levels held within 0.02 to 0.98 first), on the hidden units'
/// answers to `samples`.
fn solve_outputs(net: &mut SwarmNet, rule: fn(&[f32; S_IN]) -> [f32; S_OUT], samples: &[[f32; S_IN]]) {
    const N: usize = S_HID + 1;
    const RIDGE: f64 = 1.0e-3;
    let mut a = [[0.0f64; N]; N];
    let mut b = [[0.0f64; N]; S_OUT];
    for x in samples {
        let h = hidden_of(net, x);
        let want = rule(x);
        for i in 0..N {
            for j in 0..N {
                a[i][j] += h[i] * h[j];
            }
        }
        for k in 0..S_OUT {
            let s = 2.0 * f64::from(want[k]).clamp(0.02, 0.98) - 1.0;
            let z = s / (1.0 - s.abs());
            for i in 0..N {
                b[k][i] += h[i] * z;
            }
        }
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += RIDGE * samples.len().max(1) as f64;
    }
    for k in 0..S_OUT {
        let w = solve(a, b[k]);
        for j in 0..S_HID {
            net.w2[k][j] = w[j] as f32;
        }
        net.b2[k] = w[S_HID] as f32;
    }
}

/// `x` with `a x = b`, by Gaussian elimination with partial pivoting (`a` is positive definite).
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> [f64; N] {
    for c in 0..N {
        let p = (c..N).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).expect("a row");
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..N {
            let f = a[r][c] / a[c][c];
            for k in c..N {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = [0.0; N];
    for c in (0..N).rev() {
        let s: f64 = (c + 1..N).map(|k| a[c][k] * x[k]).sum();
        x[c] = (b[c] - s) / a[c][c];
    }
    x
}

/// A network fitted to copy `rule` over `samples` (author's call): a (1+16) evolution
/// strategy over the hidden layer, from small random weights, each child the parent's hidden
/// layer moved by a normal draw of spread sigma (from 0.3; half as large again after a better
/// child, at most 2; halved after ten rounds without one, at least 0.001); every candidate's
/// output layer is solved by least squares (`solve_outputs`), and the best child replaces the
/// parent when it copies the rule better by the mean squared difference. Deterministic for a
/// seed.
pub fn fit_seed(rule: fn(&[f32; S_IN]) -> [f32; S_OUT], samples: &[[f32; S_IN]], seed: u64, iters: u32) -> SwarmNet {
    const LAMBDA: u64 = 16;
    const STALL: u32 = 10;
    let finish = |mut n: SwarmNet| {
        solve_outputs(&mut n, rule, samples);
        if !n.is_finite() {
            n = SwarmNet::flat([0.5; S_OUT]);
        }
        let m = mismatch(&n, rule, samples);
        (m, n)
    };
    let hidden_moved = |n: &SwarmNet, rng: &mut Rng, sigma: f32| {
        let mut c = n.clone();
        let mut nudge = |v: &mut f32| *v += sigma * rng.gauss() as f32;
        c.w1.iter_mut().flatten().for_each(&mut nudge);
        c.b1.iter_mut().for_each(&mut nudge);
        c
    };
    let start = hidden_moved(&SwarmNet::flat([0.5; S_OUT]), &mut Rng::new(seed, u64::MAX, 0), 0.5);
    let (mut best, mut parent) = finish(start);
    let mut sigma = 0.3f32;
    let mut stalled = 0;
    for i in 0..iters {
        let child = (0..LAMBDA)
            .map(|k| finish(hidden_moved(&parent, &mut Rng::new(seed, u64::from(i), k), sigma)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("sixteen children");
        if child.0 < best {
            (best, parent) = child;
            stalled = 0;
            sigma = (sigma * 1.5).min(2.0);
        } else {
            stalled += 1;
            if stalled >= STALL {
                sigma = (sigma * 0.5).max(1.0e-3);
                stalled = 0;
            }
        }
    }
    parent
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant(_: &[f32; S_IN]) -> [f32; S_OUT] {
        [0.2, 0.8, 0.5, 0.9, 0.1, 0.6, 0.5]
    }

    fn samples(n: usize) -> Vec<[f32; S_IN]> {
        (0..n)
            .map(|k| {
                let mut rng = Rng::new(9, k as u64, 0);
                let mut x: [f32; S_IN] = std::array::from_fn(|_| rng.unit() as f32);
                x[SIN_ONE] = 1.0;
                x
            })
            .collect()
    }

    #[test]
    fn the_fit_copies_a_simple_rule() {
        let s = samples(32);
        let net = fit_seed(constant, &s, 1, 200);
        for x in &s {
            for (a, b) in net.eval(x).iter().zip(constant(x)) {
                assert!((a - b).abs() < 0.05, "{a} against {b}");
            }
        }
    }

    #[test]
    fn the_fit_is_deterministic() {
        let s = samples(16);
        assert_eq!(fit_seed(scripted_tisbe, &s, 4, 20), fit_seed(scripted_tisbe, &s, 4, 20));
        assert_ne!(fit_seed(scripted_tisbe, &s, 4, 20), fit_seed(scripted_tisbe, &s, 5, 20));
    }

    #[test]
    fn the_rule_grazes_by_day_and_rises_at_night() {
        let mut day = [0.0f32; S_IN];
        day[SIN_ONE] = 1.0;
        day[SIN_LIGHT] = 1.0;
        day[SIN_TOUCH_SOLID] = 1.0;
        day[SIN_TASTE_RIGHT] = 0.5;
        let o = scripted_tisbe(&day);
        assert_eq!((o[SOUT_HOLD], o[SOUT_EAT], o[SOUT_DIR_X], o[SOUT_DIR_Y]), (1.0, 1.0, 1.0, 0.5));
        assert!(o[SOUT_SPEED] > 0.0);
        let mut night = day;
        night[SIN_LIGHT] = 0.0;
        let o = scripted_tisbe(&night);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y]), (0.0, 0.0));
        // in open water by day: down to a surface
        let mut water = day;
        water[SIN_TOUCH_SOLID] = 0.0;
        assert_eq!(scripted_tisbe(&water)[SOUT_DIR_Y], 1.0);
        // a coral touched: away, whatever the time
        let mut coral = day;
        coral[SIN_TOUCH_CORAL] = 1.0;
        assert_eq!((scripted_tisbe(&coral)[SOUT_HOLD], scripted_tisbe(&coral)[SOUT_SPEED]), (0.0, 1.0));
        // the reserve opens breeding
        day[SIN_RESERVE] = 0.9;
        assert_eq!(scripted_tisbe(&day)[SOUT_BREED], 1.0);
    }

    #[test]
    fn widened_samples_hold_nights_and_days() {
        let w = crate::testutil::small_world_with_copepods(3);
        let rec = w.animal_senses();
        assert_eq!(rec.len(), w.animals.list.len());
        assert!(rec.iter().all(|x| x.iter().all(|v| v.is_finite()) && x[SIN_ONE] == 1.0));
        let wide = widen(&rec[..50], 2);
        assert!(wide.len() >= 150);
        assert!(wide.iter().any(|x| x[SIN_LIGHT] == 0.0) && wide.iter().any(|x| x[SIN_LIGHT] >= 1.0));
        assert_eq!(widen(&rec[..50], 2), wide);
    }
}
