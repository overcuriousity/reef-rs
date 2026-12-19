//! A colony's network: every patch runs the colony's one network on what it senses itself,
//! every step. The outputs only scale what the body allows (`coral::body`).

use crate::config::Layer;
use crate::coral::body::PatchEnv;
use crate::coral::{Colony, CoralCell, Corals};
use crate::fields::{Field, N_FIELDS};
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::light::LightField;
use crate::net::{BLOCK, N_IN, N_OUT, Net};
use crate::params::Params;

/// What a patch's network asks for, each from 0 to 1. Outputs 7 to 9 are unused.
pub const COUT_EXTEND: usize = 0;
pub const COUT_FEED: usize = 1;
pub const COUT_ATTACK: usize = 2;
pub const COUT_MUCUS: usize = 3;
pub const COUT_EXPEL: usize = 4;
pub const COUT_SPAWN: usize = 5;
pub const COUT_PULSE: usize = 6;

/// The outputs of a coral that has learnt nothing: polyps half out, feeding at half
/// strength, a little mucus, no attack, no expulsion, no spawning, pulsing at half strength.
pub const NAIVE: [f32; N_OUT] = {
    let mut out = [0.0; N_OUT];
    out[COUT_EXTEND] = 0.5;
    out[COUT_FEED] = 0.5;
    out[COUT_MUCUS] = 0.1;
    out[COUT_PULSE] = 0.5;
    out
};

/// The network of a coral without regulation: it answers `NAIVE` whatever it senses.
pub fn naive_net() -> Net {
    Net::flat(NAIVE)
}

/// The level a seeded network holds a behaviour at: nearly full, and near enough to the
/// middle of the output's range that mutation can still move it.
pub const SEEDED_LEVEL: f32 = 0.95;

/// The network a species' hatchery starts from beside the naive one (spec section 7): made
/// by hand to show what the animal does. Polyps out at all hours, and pulsing at all hours if
/// the species pulses (`pulses`; Kremien et al. 2013: over 95 % of the time, night included);
/// a touch draws the polyps in (hidden unit 0 reads the touch and pulls the extension from
/// `SEEDED_LEVEL` down to `1 - SEEDED_LEVEL` at a full touch). Everything else is `NAIVE`.
pub fn seeded_net(pulses: bool) -> Net {
    let mut levels = NAIVE;
    levels[COUT_EXTEND] = SEEDED_LEVEL;
    if pulses {
        levels[COUT_PULSE] = SEEDED_LEVEL;
    }
    let mut net = Net::flat(levels);
    // a full touch drives the unit to 4 / (1 + 4) = 0.8
    net.w1[0][CIN_TOUCH] = 4.0;
    net.w2[COUT_EXTEND][0] = -2.0 * net.b2[COUT_EXTEND] / 0.8;
    net
}

/// What a patch senses, in the order of the network's inputs.
pub const CIN_LIGHT: usize = 0;
pub const CIN_LIGHT_MEAN: usize = 1;
pub const CIN_FLOW: usize = 2;
pub const CIN_FOOD: usize = 3;
pub const CIN_TOUCH: usize = 4;
pub const CIN_FOREIGN: usize = 5;
pub const CIN_EXT: usize = 6;
pub const CIN_SYMBIONTS: usize = 7;
pub const CIN_STRESS: usize = 8;
pub const CIN_RESERVE: usize = 9;
pub const CIN_TEMP: usize = 10;
pub const CIN_ONE: usize = 11;

/// The names of the network's inputs and outputs, in order, for what shows them.
pub const INPUT_NAMES: [&str; N_IN] =
    ["light", "light_mean", "flow", "food", "touch", "foreign", "ext", "symbionts", "stress", "reserve", "temp", "one"];
pub const OUTPUT_NAMES: [&str; N_OUT] =
    ["extend", "feed", "attack", "mucus", "expel", "spawn", "pulse", "unused", "unused", "unused"];

pub(crate) fn log_scaled(value: f64, reference: f64) -> f32 {
    (1.0 + value.max(0.0) / reference).ln() as f32
}

/// The inputs of one patch's network, each of order one: the light on it now (PAR, against
/// 10 µmol photons per m² per s) and as it remembers it (against 100), the flow (against
/// 0.05 m/s), the food in the open water (particles and drifting cells, against 0.05 mol C
/// per m³), its touch, whether another colony stands within reach (`foreign`, 0 or 1), its
/// extension, its symbionts per host tissue (against 0.05), its stress, the colony's
/// reserve per tissue carbon (against 0.1), the warmth above 25 degrees in steps of 5, and 1.
/// Those against a reference enter as `ln(1 + value / reference)`.
pub fn patch_inputs(cell: &CoralCell, colony: &Colony, env: &PatchEnv, food_c_m3: f64, foreign: f32) -> [f32; N_IN] {
    let tissue = colony.tissue_c();
    let mut x = [0.0; N_IN];
    x[CIN_LIGHT] = log_scaled(LightField::par(&env.light), 10.0);
    x[CIN_LIGHT_MEAN] = log_scaled(cell.light_mean as f64, 100.0);
    x[CIN_FLOW] = log_scaled(env.flow_m_s, 0.05);
    x[CIN_FOOD] = log_scaled(food_c_m3, 0.05);
    x[CIN_TOUCH] = cell.touch;
    x[CIN_FOREIGN] = foreign;
    x[CIN_EXT] = cell.ext;
    x[CIN_SYMBIONTS] = if cell.host_c > 0.0 { log_scaled(cell.sym_c / cell.host_c, 0.05) } else { 0.0 };
    x[CIN_STRESS] = cell.stress;
    x[CIN_RESERVE] = if tissue > 0.0 { log_scaled(colony.reserve_c / tissue, 0.1) } else { 0.0 };
    x[CIN_TEMP] = ((env.temp_c - 25.0) / 5.0) as f32;
    x[CIN_ONE] = 1.0;
    x
}

/// The inputs of every patch of a colony. `envs` and `foreign` hold one entry per cell.
pub fn colony_inputs(colony: &Colony, envs: &[PatchEnv], food_c_m3: f64, foreign: &[f32]) -> Vec<[f32; N_IN]> {
    colony
        .cells
        .iter()
        .zip(envs)
        .zip(foreign)
        .map(|((cell, env), foreign)| patch_inputs(cell, colony, env, food_c_m3, *foreign))
        .collect()
}

/// The network's answers to many sets of inputs, the same as `Net::eval` gives for each.
pub fn answers(net: &Net, inputs: &[[f32; N_IN]]) -> Vec<[f32; N_OUT]> {
    let mut all = Vec::with_capacity(inputs.len());
    let mut x = [[0.0f32; BLOCK]; N_IN];
    let mut out = [[0.0f32; BLOCK]; N_OUT];
    for chunk in inputs.chunks(BLOCK) {
        for (k, input) in chunk.iter().enumerate() {
            for i in 0..N_IN {
                x[i][k] = input[i];
            }
        }
        net.eval_block(&x, chunk.len(), &mut out);
        all.extend((0..chunk.len()).map(|k| std::array::from_fn(|o| out[o][k])));
    }
    all
}

/// A patch with a patch of another colony in its reach: (colony index, cell index) of both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Contact {
    pub attacker: (u32, u32),
    pub victim: (u32, u32),
}

impl Corals {
    /// One step of every living colony's patches: each runs its persisted controller on what it
    /// senses; then its polyps move towards the extension asked for (out by at most
    /// `dt / body.extend_s`, in by at most `dt / body.retract_s`), its touch fades with
    /// `coral.touch_fade_s`, and its remembered light follows the light on it with
    /// `coral.light_memory_h`. `envs` and `foreign` hold one list per colony with one entry
    /// per cell. Returns every patch's outputs, per colony (none for a dead one).
    pub fn sense(
        &mut self,
        envs: &[Vec<PatchEnv>],
        foreign: &[Vec<f32>],
        food_c_m3: f64,
        dt_s: f64,
        p: &Params,
    ) -> Vec<Vec<[f32; N_OUT]>> {
        let fade = (-dt_s / p.coral.touch_fade_s).exp() as f32;
        let follow = (1.0 - (-dt_s / (p.coral.light_memory_h * 3600.0)).exp()) as f32;
        let Corals { colonies, species, .. } = self;
        colonies
            .iter_mut()
            .enumerate()
            .map(|(i, colony)| {
                if !colony.alive {
                    return Vec::new();
                }
                let def = &species[colony.species as usize];
                let b = &def.body;
                let inputs = colony_inputs(colony, &envs[i], food_c_m3, &foreign[i]);
                let outs = colony.behaviour.answers(def.rule, b, &inputs, p.coral.touch_close_at as f32);
                let (up, down) = ((dt_s / b.extend_s) as f32, (dt_s / b.retract_s) as f32);
                for ((cell, out), env) in colony.cells.iter_mut().zip(&outs).zip(&envs[i]) {
                    if env.area_m2 <= 0.0 || cell.host_c <= 0.0 {
                        cell.ext = 0.0;
                    } else {
                        let want = out[COUT_EXTEND].clamp(0.0, 1.0);
                        cell.ext = if want > cell.ext { (cell.ext + up).min(want) } else { (cell.ext - down).max(want) };
                    }
                    cell.touch *= fade;
                    cell.light_mean += (LightField::par(&env.light) as f32 - cell.light_mean) * follow;
                }
                outs
            })
            .collect()
    }

    /// Something brushes the corals of `layer` within `radius_cells` fine cells of (x, y):
    /// every patch of a living colony there feels the touch fully and loses the share
    /// `coral.disturb_loss` × its extension of its tissue, host and symbionts alike, as
    /// particles to the open water (`pool`, in mol).
    pub fn disturb(
        &mut self,
        pool: &mut [f64; N_FIELDS],
        layer: Layer,
        x: usize,
        y: usize,
        radius_cells: u8,
        p: &Params,
    ) {
        let r2 = (radius_cells as i64).pow(2);
        let mut lost = 0.0;
        for colony in self.colonies.iter_mut().filter(|c| c.alive && c.layer == layer) {
            for cell in &mut colony.cells {
                let (dx, dy) = (cell.x as i64 - x as i64, cell.y as i64 - y as i64);
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                cell.touch = 1.0;
                let share = (p.coral.disturb_loss * cell.ext as f64).clamp(0.0, 1.0);
                lost += share * (cell.host_c + cell.sym_c);
                cell.host_c -= share * cell.host_c;
                cell.sym_c -= share * cell.sym_c;
            }
        }
        pool[Field::PomC as usize] += lost;
        pool[Field::PomN as usize] += lost * BIOMASS_N_PER_C;
        pool[Field::PomP as usize] += lost * BIOMASS_P_PER_C;
    }

    /// For every cell of every colony: 1 if a living cell (`host_c > 0`) of another living
    /// colony stands in the same layer within the species' `body.reach_cells`, else 0. Bare
    /// interior cells (`host_c <= 0`) neither sense nor trigger foreign contact, and an
    /// anemone's polyp does not feel another polyp (design, section 4).
    pub fn foreign(&self) -> Vec<Vec<f32>> {
        let anemone: Vec<bool> = self.colonies.iter().map(|c| self.is_anemone(c)).collect();
        // who stands where: the colony's index + 1, per layer
        let mut owner: [Vec<u32>; 2] = [0, 1].map(|l| vec![0; self.occ[l].w * self.occ[l].h]);
        for (i, c) in self.colonies.iter().enumerate().filter(|(_, c)| c.alive) {
            let w = self.occ[c.layer as usize].w;
            for cell in &c.cells {
                if cell.host_c > 0.0 {
                    owner[c.layer as usize][cell.y as usize * w + cell.x as usize] = i as u32 + 1;
                }
            }
        }
        self.colonies
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let (w, h) = (self.occ[c.layer as usize].w as i64, self.occ[c.layer as usize].h as i64);
                let owner = &owner[c.layer as usize];
                let reach = self.species[c.species as usize].body.reach_cells;
                if !c.alive || reach <= 0.0 {
                    return vec![0.0; c.cells.len()];
                }
                // whether the colony of `o` (index + 1) is felt: not itself, not a polyp by a polyp
                let felt = |o: u32| o != 0 && o != i as u32 + 1 && !(anemone[i] && anemone[o as usize - 1]);
                let far = reach.floor() as i64;
                c.cells
                    .iter()
                    .map(|cell| {
                        if cell.host_c <= 0.0 {
                            return 0.0;
                        }
                        let (cx, cy) = (cell.x as i64, cell.y as i64);
                        let mut found = false;
                        for y in (cy - far).max(0)..=(cy + far).min(h - 1) {
                            for x in (cx - far).max(0)..=(cx + far).min(w - 1) {
                                let o = owner[(y * w + x) as usize];
                                let d2 = ((x - cx).pow(2) + (y - cy).pow(2)) as f64;
                                found |= felt(o) && d2 <= reach * reach;
                            }
                        }
                        if found { 1.0 } else { 0.0 }
                    })
                    .collect()
            })
            .collect()
    }

    /// Whether any living cell of colony `i` has another colony's living cell within its
    /// reach: what `foreign` gives the colony's cells, worked out for this one colony alone
    /// (for an anemone's polyp, `World::polyp_senses`). False for a dead colony.
    pub fn reaches_another(&self, i: usize) -> bool {
        let c = &self.colonies[i];
        let reach = self.species[c.species as usize].body.reach_cells;
        if !c.alive || reach <= 0.0 {
            return false;
        }
        let anemone = self.is_anemone(c);
        let far = reach.floor() as i64;
        let mine: Vec<(i64, i64)> =
            c.cells.iter().filter(|k| k.host_c > 0.0).map(|k| (k.x as i64, k.y as i64)).collect();
        self.colonies.iter().enumerate().any(|(o, other)| {
            o != i
                && other.alive
                && other.layer == c.layer
                && !(anemone && self.is_anemone(other))
                && other.cells.iter().filter(|k| k.host_c > 0.0).any(|k| {
                    let (x, y) = (k.x as i64, k.y as i64);
                    mine.iter().any(|&(cx, cy)| {
                        (x - cx).abs() <= far
                            && (y - cy).abs() <= far
                            && ((x - cx).pow(2) + (y - cy).pow(2)) as f64 <= reach * reach
                    })
                })
        })
    }

    /// Every pair of living patches (`host_c > 0`) of two living colonies of one layer where
    /// the victim stands within the attacker's species' `reach_cells` (Euclidean, in fine
    /// cells), sorted. Two anemones' polyps are never a pair: polyps do not sting polyps
    /// (design, section 4).
    pub fn contacts(&self) -> Vec<Contact> {
        let anemone: Vec<bool> = self.colonies.iter().map(|c| self.is_anemone(c)).collect();
        // who stands where: the colony's index + 1 and the cell's index, per layer
        let mut owner: [Vec<(u32, u32)>; 2] = [0, 1].map(|l| vec![(0, 0); self.occ[l].w * self.occ[l].h]);
        for (i, c) in self.colonies.iter().enumerate().filter(|(_, c)| c.alive) {
            let w = self.occ[c.layer as usize].w;
            for (k, cell) in c.cells.iter().enumerate() {
                if cell.host_c > 0.0 {
                    owner[c.layer as usize][cell.y as usize * w + cell.x as usize] = (i as u32 + 1, k as u32);
                }
            }
        }
        let mut contacts = Vec::new();
        for (i, c) in self.colonies.iter().enumerate().filter(|(_, c)| c.alive) {
            let (w, h) = (self.occ[c.layer as usize].w as i64, self.occ[c.layer as usize].h as i64);
            let owner = &owner[c.layer as usize];
            let reach = self.species[c.species as usize].body.reach_cells;
            if reach <= 0.0 {
                continue;
            }
            let far = reach.floor() as i64;
            for (k, cell) in c.cells.iter().enumerate() {
                if cell.host_c <= 0.0 {
                    continue;
                }
                let (cx, cy) = (cell.x as i64, cell.y as i64);
                for y in (cy - far).max(0)..=(cy + far).min(h - 1) {
                    for x in (cx - far).max(0)..=(cx + far).min(w - 1) {
                        let (o, victim) = owner[(y * w + x) as usize];
                        let d2 = ((x - cx).pow(2) + (y - cy).pow(2)) as f64;
                        let polyps = o != 0 && anemone[i] && anemone[o as usize - 1];
                        if o != 0 && o != i as u32 + 1 && !polyps && d2 <= reach * reach {
                            contacts.push(Contact { attacker: (i as u32, k as u32), victim: (o - 1, victim) });
                        }
                    }
                }
            }
        }
        contacts.sort();
        contacts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coral::Occupancy;
    use crate::coral::species::built_in;
    use crate::coral::testutil::{bare_colony, cell};
    use crate::inventory::amounts_elements;
    use crate::light::N_BANDS;
    use crate::rng::{hash64, unit};

    #[test]
    fn a_seeded_network_holds_its_polyps_out_and_draws_them_in_on_touch() {
        let mut x = [0.0f32; N_IN];
        x[CIN_ONE] = 1.0;
        for light in [0.0, 3.0] {
            x[CIN_LIGHT] = light;
            x[CIN_TOUCH] = 0.0;
            let (pulsing, still) = (seeded_net(true).eval(&x), seeded_net(false).eval(&x));
            assert!((pulsing[COUT_EXTEND] - SEEDED_LEVEL).abs() < 1e-4, "{pulsing:?}");
            assert!((pulsing[COUT_PULSE] - SEEDED_LEVEL).abs() < 1e-4);
            assert!((still[COUT_EXTEND] - SEEDED_LEVEL).abs() < 1e-4);
            assert!((still[COUT_PULSE] - NAIVE[COUT_PULSE]).abs() < 1e-4);
            assert!((pulsing[COUT_FEED] - NAIVE[COUT_FEED]).abs() < 1e-4);
            x[CIN_TOUCH] = 1.0;
            let touched = seeded_net(true).eval(&x);
            assert!((touched[COUT_EXTEND] - (1.0 - SEEDED_LEVEL)).abs() < 1e-3, "{touched:?}");
            assert!((touched[COUT_PULSE] - SEEDED_LEVEL).abs() < 1e-4, "the touch moves the extension only");
        }
    }

    fn corals() -> Corals {
        Corals {
            species: built_in(),
            colonies: vec![],
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(40, 40), Occupancy::new(40, 40)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    fn env() -> PatchEnv {
        PatchEnv {
            light: [0.0; N_BANDS],
            flow_m_s: 0.0,
            conc: [0.0; N_FIELDS],
            drift_c: 0.0,
            temp_c: 25.0,
            omega: 3.0,
            area_m2: 1e-4,
            crown_m2: 0.0,
            in_reach: false,
            prey_c: 0.0,
        }
    }

    /// A colony of `n` cells in a row from (x, 10), with tissue, at rest.
    fn colony(corals: &mut Corals, layer: Layer, x: usize, n: usize) -> Colony {
        let mut c = bare_colony(corals, layer);
        c.cells = (0..n).map(|k| cell(x + k, 10, 1e-6, 1e-7)).collect();
        c
    }

    #[test]
    fn inputs_are_in_the_documented_order() {
        let mut cs = corals();
        let mut col = colony(&mut cs, Layer::Rock, 5, 1);
        col.cells[0].sym_c = 0.0;
        let rest = patch_inputs(&col.cells[0], &col, &env(), 0.0, 0.0);
        let mut expected = [0.0; N_IN];
        expected[CIN_ONE] = 1.0;
        assert_eq!(rest, expected, "at rest only the constant is set");
        let moved = |x: [f32; N_IN]| -> Vec<usize> { (0..N_IN).filter(|i| x[*i] != rest[*i]).collect() };
        let with_cell = |f: &dyn Fn(&mut CoralCell)| {
            let mut c = col.clone();
            f(&mut c.cells[0]);
            patch_inputs(&c.cells[0], &c, &env(), 0.0, 0.0)
        };
        let with_env = |f: &dyn Fn(&mut PatchEnv)| {
            let mut e = env();
            f(&mut e);
            patch_inputs(&col.cells[0], &col, &e, 0.0, 0.0)
        };
        assert_eq!(moved(with_env(&|e| e.light = [5.0; N_BANDS])), vec![0]);
        assert_eq!(moved(with_cell(&|c| c.light_mean = 50.0)), vec![1]);
        assert_eq!(moved(with_env(&|e| e.flow_m_s = 0.1)), vec![2]);
        assert_eq!(moved(patch_inputs(&col.cells[0], &col, &env(), 0.02, 0.0)), vec![3]);
        assert_eq!(moved(with_cell(&|c| c.touch = 0.5)), vec![4]);
        assert_eq!(moved(patch_inputs(&col.cells[0], &col, &env(), 0.0, 1.0)), vec![5]);
        assert_eq!(moved(with_cell(&|c| c.ext = 0.5)), vec![6]);
        assert_eq!(moved(with_cell(&|c| c.sym_c = 1e-7)), vec![7]);
        assert_eq!(moved(with_cell(&|c| c.stress = 0.5)), vec![8]);
        let mut fed = col.clone();
        fed.reserve_c = 1e-7;
        assert_eq!(moved(patch_inputs(&fed.cells[0], &fed, &env(), 0.0, 0.0)), vec![9]);
        assert_eq!(moved(with_env(&|e| e.temp_c = 30.0)), vec![10]);
        // the scales: ln(1 + value / reference), or plain
        let par = LightField::par(&[5.0; N_BANDS]);
        assert_eq!(with_env(&|e| e.light = [5.0; N_BANDS])[0], (1.0 + par / 10.0).ln() as f32);
        assert_eq!(with_cell(&|c| c.light_mean = 50.0)[1], 1.5f64.ln() as f32);
        assert_eq!(with_env(&|e| e.flow_m_s = 0.1)[2], 3f64.ln() as f32);
        assert_eq!(patch_inputs(&col.cells[0], &col, &env(), 0.05, 0.0)[3], 2f64.ln() as f32);
        assert_eq!(with_cell(&|c| c.sym_c = 1e-7)[7], 3f64.ln() as f32, "a tenth of the host, against 0.05");
        assert_eq!(patch_inputs(&fed.cells[0], &fed, &env(), 0.0, 0.0)[9], 2f64.ln() as f32);
        assert_eq!(with_env(&|e| e.temp_c = 30.0)[10], 1.0);
        assert_eq!(with_env(&|e| e.temp_c = 20.0)[10], -1.0);
    }

    #[test]
    fn many_answers_are_the_single_ones() {
        let mut net = naive_net();
        for (k, v) in net.w1.iter_mut().flatten().enumerate() {
            *v = unit(hash64(1, k as u64, 0, 0)) as f32 - 0.5;
        }
        for (k, v) in net.w2.iter_mut().flatten().enumerate() {
            *v = 4.0 * unit(hash64(2, k as u64, 0, 0)) as f32 - 2.0;
        }
        let inputs: Vec<[f32; N_IN]> =
            (0..600).map(|n| std::array::from_fn(|i| 3.0 * unit(hash64(3, n, i as u64, 0)) as f32)).collect();
        let all = answers(&net, &inputs);
        assert_eq!(all.len(), 600);
        for (x, out) in inputs.iter().zip(&all) {
            assert_eq!(*out, net.eval(x));
        }
        // the naive network answers NAIVE; a level of 0 comes out as 1e-4 (`Net::flat`)
        let naive = answers(&naive_net(), &inputs[..1])[0];
        for o in 0..N_OUT {
            assert!((naive[o] - NAIVE[o].max(1e-4)).abs() < 1e-6, "output {o}: {}", naive[o]);
        }
        assert!(answers(&net, &[]).is_empty());
    }

    /// One colony of one cell whose network answers `extend` whatever it senses.
    fn asking(extend: f32, ext: f32) -> Corals {
        let mut cs = corals();
        let mut col = colony(&mut cs, Layer::Rock, 5, 1);
        let mut levels = NAIVE;
        levels[COUT_EXTEND] = extend;
        col.behaviour = crate::coral::controller::CoralBehaviour::Network(Net::flat(levels));
        col.cells[0].ext = ext;
        cs.colonies.push(col);
        cs
    }

    fn sense_once(cs: &mut Corals, dt_s: f64) -> Vec<Vec<[f32; N_OUT]>> {
        let envs: Vec<Vec<PatchEnv>> = cs.colonies.iter().map(|c| vec![env(); c.cells.len()]).collect();
        let foreign = cs.foreign();
        cs.sense(&envs, &foreign, 0.0, dt_s, &Params::default_params())
    }

    #[test]
    fn extension_rises_slowly_and_falls_fast() {
        let mut cs = asking(1.0, 0.0);
        cs.species[0].body.extend_s = 600.0;
        cs.species[0].body.retract_s = 20.0;
        for _ in 0..6 {
            sense_once(&mut cs, 10.0);
        }
        assert!((cs.colonies[0].cells[0].ext - 0.1).abs() < 1e-6, "a tenth out after 60 of 600 s");
        let mut cs = asking(0.0, 1.0);
        cs.species[0].body.extend_s = 600.0;
        cs.species[0].body.retract_s = 20.0;
        sense_once(&mut cs, 10.0);
        assert!((cs.colonies[0].cells[0].ext - 0.5).abs() < 1e-3);
        sense_once(&mut cs, 10.0);
        assert!(cs.colonies[0].cells[0].ext < 1e-3, "in after 20 s");
        // it stops at what is asked for (Net::flat answers 0.3 to 1e-4)
        let mut cs = asking(0.3, 0.29);
        sense_once(&mut cs, 10.0);
        sense_once(&mut cs, 10.0);
        assert!((cs.colonies[0].cells[0].ext - 0.3).abs() < 1e-4);
        // a dead colony senses nothing and answers nothing
        let mut cs = asking(1.0, 0.0);
        cs.colonies[0].alive = false;
        assert_eq!(sense_once(&mut cs, 10.0), vec![Vec::<[f32; N_OUT]>::new()]);
        assert_eq!(cs.colonies[0].cells[0].ext, 0.0);
    }

    #[test]
    fn touch_fades_with_its_time() {
        let p = Params::default_params();
        let mut cs = asking(0.5, 0.5);
        cs.colonies[0].cells[0].touch = 1.0;
        let steps = (p.coral.touch_fade_s / 10.0).round() as usize;
        assert_eq!(steps as f64 * 10.0, p.coral.touch_fade_s, "a whole number of steps");
        for _ in 0..steps {
            sense_once(&mut cs, 10.0);
        }
        assert!((cs.colonies[0].cells[0].touch - (-1.0f32).exp()).abs() < 1e-6);
    }

    #[test]
    fn remembered_light_follows_the_light() {
        let p = Params::default_params();
        let mut cs = asking(0.5, 0.5);
        let mut lit = env();
        lit.light = [10.0; N_BANDS];
        let par = LightField::par(&lit.light) as f32;
        let dt = p.coral.light_memory_h * 3600.0 / 4.0;
        for _ in 0..4 {
            cs.sense(&[vec![lit.clone()]], &[vec![0.0]], 0.0, dt, &p);
        }
        // after its memory's time it is 1 - 1/e of the way
        assert!((cs.colonies[0].cells[0].light_mean / par - (1.0 - (-1.0f32).exp())).abs() < 1e-5);
    }

    #[test]
    fn a_disturbance_costs_extended_tissue() {
        let p = Params::default_params();
        let mut cs = corals();
        let mut near = colony(&mut cs, Layer::Rock, 10, 3); // cells at x 10, 11, 12
        near.cells[0].ext = 1.0;
        near.cells[1].ext = 0.5;
        near.cells[2].ext = 0.0;
        let far = colony(&mut cs, Layer::Rock, 30, 1);
        let mut front = colony(&mut cs, Layer::Front, 11, 1);
        front.cells[0].ext = 1.0;
        let mut dead = colony(&mut cs, Layer::Rock, 11, 1);
        dead.cells[0].y = 12;
        dead.cells[0].ext = 1.0;
        dead.alive = false;
        cs.colonies = vec![near, far, front, dead];
        let before = cs.clone();
        let total = |cs: &Corals, pool: &[f64; N_FIELDS]| {
            let mut e = amounts_elements(pool);
            e.add(cs.elements());
            e
        };
        let mut pool = [0.0; N_FIELDS];
        let start = total(&cs, &pool);
        cs.disturb(&mut pool, Layer::Rock, 11, 10, 3, &p);
        let loss = |k: usize| 1.0 - cs.colonies[0].cells[k].host_c / before.colonies[0].cells[k].host_c;
        assert!((loss(0) - p.coral.disturb_loss).abs() < 1e-12, "fully out: the full loss");
        assert!((loss(1) - 0.5 * p.coral.disturb_loss).abs() < 1e-12, "half out: half of it");
        assert_eq!(loss(2), 0.0, "a withdrawn patch loses nothing");
        // symbionts in the same share
        let sym = 1.0 - cs.colonies[0].cells[0].sym_c / before.colonies[0].cells[0].sym_c;
        assert!((sym - p.coral.disturb_loss).abs() < 1e-12);
        assert!(cs.colonies[0].cells.iter().all(|c| c.touch == 1.0), "all three feel it");
        // out of reach, in the other layer, or dead: untouched
        assert_eq!(cs.colonies[1..], before.colonies[1..]);
        // what was lost drifts as particles
        assert!(pool[Field::PomC as usize] > 0.0);
        assert!(start.rel_diff(total(&cs, &pool)) < 1e-12);
        // the radius is a circle: a touch 4 cells off the row's end misses it
        let mut cs = before.clone();
        cs.disturb(&mut pool, Layer::Rock, 16, 10, 3, &p);
        assert_eq!(cs, before);
    }

    #[test]
    fn a_naive_colony_ignores_touch_and_a_wired_one_withdraws() {
        let p = Params::default_params();
        let run = |wired: bool| {
            let mut cs = asking(0.5, 0.5);
            cs.species[0].body.retract_s = 20.0;
            if wired {
                // touch drives one hidden unit, which pulls the extension down hard
                let net = cs.colonies[0].behaviour.network_mut().unwrap();
                net.w1[0][CIN_TOUCH] = 8.0;
                net.w2[COUT_EXTEND][0] = -8.0;
            }
            let mut pool = [0.0; N_FIELDS];
            cs.disturb(&mut pool, Layer::Rock, 5, 10, 2, &p);
            for _ in 0..3 {
                sense_once(&mut cs, 10.0);
            }
            cs.colonies[0].cells[0].ext
        };
        assert!((run(false) - 0.5).abs() < 1e-4, "the naive coral stays as it was: {}", run(false));
        assert!(run(true) < 0.1, "the wired one is in within 3 steps: {}", run(true));
    }

    #[test]
    fn another_colony_within_reach_is_felt() {
        let mut cs = corals();
        let reach = cs.species[0].body.reach_cells;
        assert!((1.0..10.0).contains(&reach));
        let gap = reach.floor() as usize;
        let a = colony(&mut cs, Layer::Rock, 5, 2); // x 5, 6
        let b = colony(&mut cs, Layer::Rock, 6 + gap, 1); // just within reach of x 6
        let c = colony(&mut cs, Layer::Front, 7, 1); // in the other layer
        cs.colonies = vec![a, b, c];
        let f = cs.foreign();
        assert_eq!(f[0], vec![if gap < reach as usize { 1.0 } else { 0.0 }, 1.0]);
        assert_eq!(f[1], vec![1.0]);
        assert_eq!(f[2], vec![0.0], "layers do not meet");
        // a colony does not feel itself, nor the dead
        cs.colonies[1].alive = false;
        let f = cs.foreign();
        assert_eq!(f[0], vec![0.0, 0.0]);
        assert_eq!(f[1], vec![0.0]);
    }

    #[test]
    fn contacts_are_the_patches_in_reach() {
        let mut cs = corals();
        for sp in &mut cs.species {
            sp.body.reach_cells = 3.0;
        }
        let at = |a: (u32, u32), v: (u32, u32)| Contact { attacker: a, victim: v };
        // two cells apart: each reaches the other; a colony's own cells are no contact
        let a = colony(&mut cs, Layer::Rock, 5, 2); // x 5, 6
        let b = colony(&mut cs, Layer::Rock, 8, 1); // 2 from x 6, 3 from x 5
        cs.colonies = vec![a, b];
        assert_eq!(cs.contacts(), vec![at((0, 0), (1, 0)), at((0, 1), (1, 0)), at((1, 0), (0, 0)), at((1, 0), (0, 1))]);
        // the attacker's reach counts: with a short one only the other colony reaches
        cs.species[0].body.reach_cells = 1.0;
        cs.colonies[1].species = 1;
        assert_eq!(cs.contacts(), vec![at((1, 0), (0, 0)), at((1, 0), (0, 1))]);
        cs.species[0].body.reach_cells = 3.0;
        // five apart: none
        let far = colony(&mut cs, Layer::Rock, 11, 1);
        cs.colonies[1] = far;
        assert_eq!(cs.contacts(), vec![]);
        // in the other layer: none
        let front = colony(&mut cs, Layer::Front, 7, 1);
        cs.colonies[1] = front;
        assert_eq!(cs.contacts(), vec![]);
        // the dead neither attack nor are attacked
        let near = colony(&mut cs, Layer::Rock, 8, 1);
        cs.colonies[1] = near;
        assert_eq!(cs.contacts().len(), 4);
        cs.colonies[1].alive = false;
        assert_eq!(cs.contacts(), vec![]);
    }

    #[test]
    fn polyps_neither_feel_nor_sting_polyps() {
        let mut cs = corals();
        let species = |cs: &Corals, plan: crate::coral::BodyPlan| cs.species.iter().position(|d| d.plan == plan).unwrap() as u16;
        let (anemone, xenia, montipora) = (
            species(&cs, crate::coral::BodyPlan::Anemone),
            species(&cs, crate::coral::BodyPlan::SoftStalked),
            species(&cs, crate::coral::BodyPlan::StonyPlating),
        );
        assert!(cs.species[anemone as usize].body.reach_cells >= 1.0);
        assert_eq!(cs.species[montipora as usize].body.reach_cells, 0.0);
        // two polyps side by side: nothing felt, no sting
        let mut a = colony(&mut cs, Layer::Rock, 5, 2); // x 5, 6
        let mut b = colony(&mut cs, Layer::Rock, 7, 2); // x 7, 8
        a.species = anemone;
        b.species = anemone;
        cs.colonies = vec![a, b];
        assert_eq!(cs.foreign(), vec![vec![0.0, 0.0], vec![0.0, 0.0]]);
        assert_eq!(cs.contacts(), vec![]);
        // a polyp beside a xenia: both ways once both reach
        cs.species[xenia as usize].body.reach_cells = 1.0;
        cs.colonies[1].species = xenia;
        let at = |a: (u32, u32), v: (u32, u32)| Contact { attacker: a, victim: v };
        assert_eq!(cs.contacts(), vec![at((0, 1), (1, 0)), at((1, 0), (0, 1))]);
        assert_eq!(cs.foreign(), vec![vec![0.0, 1.0], vec![1.0, 0.0]]);
        // a polyp beside a Montipora, which has no reach: the polyp stings, the Montipora not
        cs.colonies[1].species = montipora;
        assert_eq!(cs.contacts(), vec![at((0, 1), (1, 0))]);
        assert_eq!(cs.foreign(), vec![vec![0.0, 1.0], vec![0.0, 0.0]]);
    }
}
