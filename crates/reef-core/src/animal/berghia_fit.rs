//! The first slugs' network (design 2026-12-30-berghia-design.md, section 3): slugs on the written
//! behaviour (`berghia::seed_rule`) are watched in a tank and a network is fitted to what they chose, as
//! the crab's (`crab_fit`), with the same gate. Run on demand by `reef seed-berghia`; the program ships the
//! result (`animals/berghia/stock.bin`) and what slugs of another tank met (`samples.bin`), on which
//! the gate is checked. The anemones of that tank and of the learning test are laid out here.

use crate::animal::berghia::{self, *};
use crate::animal::crab::{SEED_DAY_LIGHT, SEED_LAMP_H, hours_past};
use crate::animal::crab_fit::{Kind, Sample};
use crate::animal::crab_net::N_CIN;
use crate::animal::polyp::{STAGE_ADULT, STAGE_YOUNG};
use crate::animal::species::AnimalPlan;
use crate::animal::Layer3;
use crate::config::Layer;
use crate::rng::Rng;
use crate::world::World;

/// The tissue of a small, a middle and a large anemone of the layout, mol C (author's calls: a young one, a third of
/// a grown one, a grown one).
pub const TISSUE_C: [f64; 3] = [3.0e-5, 2.0e-4, 6.3e-4];
/// How far apart they stand at least, fine cells.
const APART: usize = 12;

/// A foot for an anemone: its fine cell of the rock layer and the way its column stands out.
pub type Foot = ((usize, usize), f32);

/// Up to `n` feet all over the rock, `APART` from each other, in an order drawn by the tank's seed.
pub fn feet(w: &World, n: usize) -> Vec<Foot> {
    let mut sites = w.rock_sites();
    let mut rng = Rng::new(w.cfg.seed ^ 0xBE46, 1, 0);
    let mut out: Vec<Foot> = Vec::new();
    while out.len() < n && !sites.is_empty() {
        let (x, y) = sites.swap_remove((rng.unit() * sites.len() as f64) as usize);
        let occ = &w.corals.occ[Layer::Rock as usize];
        let free = out.iter().all(|((a, b), _)| a.abs_diff(x).max(b.abs_diff(y)) >= APART);
        if let Some(normal) = crate::coral::soft::way_out(x as i64, y as i64, occ, &w.grid, None).filter(|_| free) {
            out.push(((x, y), normal));
        }
    }
    out
}

/// Takes every anemone out and puts a fresh one on each of `feet`, small, middle and large in turn, with the
/// symbionts and the reserve one of the live rock has; booked as exported and imported. How many stand.
pub fn lay_out(w: &mut World, feet: &[Foot]) -> usize {
    while let Some(id) = w.corals.colonies.iter().find(|c| w.corals.is_anemone(c)).map(|c| c.id) {
        let (_, _, e) = w.corals.remove([&w.grid, &w.front], id).expect("it is there");
        w.ledger.exported.add(e);
        w.animals.polyps.retain(|p| p.colony != id);
    }
    let sp = w.animals.defs.iter().position(|d| d.plan == AnimalPlan::Polyp).expect("a polyp species");
    let dials = crate::behaviour::starting_dials(&w.animals.defs[sp].dials);
    let tissue_of = w.animals.defs[sp].tissue.clone().expect("its tissue");
    let body = w.corals.species.iter().find(|s| s.name == tissue_of).expect("its colony's species").body.clone();
    let sym_share = body.sym_c_m2 / (body.host_c_m2 + body.sym_c_m2);
    let mut stand = 0;
    for (k, &(foot, normal)) in feet.iter().enumerate() {
        let tissue = TISSUE_C[k % 3];
        let (host, sym, reserve) = (tissue * (1.0 - sym_share), tissue * sym_share, tissue * body.reserve_start);
        let stage = if k % 3 == 2 { STAGE_ADULT } else { STAGE_YOUNG };
        if w.place_polyp(sp as u16, Layer::Rock, foot, normal, host, sym, reserve, dials.clone(), stage).is_ok() {
            w.ledger.imported.add(w.corals.colonies.last().expect("it").elements());
            stand += 1;
        }
    }
    w.shape_changed(Layer::Rock, &[]);
    stand
}

/// Puts `slugs` slugs on the written behaviour all over the rock among fresh anemones (`lay_out`, again every
/// noon), with reserves from little to full, steps the world `steps` steps, and returns what each met and the
/// rule's choice there once a minute.
pub fn record(w: &mut World, slugs: usize, steps: u64) -> Vec<Sample> {
    let sites = w.rock_sites();
    for i in 0..slugs {
        let (x, y) = sites[(2 * i + 1) * sites.len() / (2 * slugs)];
        berghia::add(w, Layer3::Rock, false, x as u16, y as u16).expect("a slug");
        let most = w.animals.defs[w.animals.foragers.last().expect("it").a.species as usize].body.reserve_max;
        let f = w.animals.foragers.last_mut().expect("it");
        let reserve = (i as f64 + 0.5) / slugs as f64 * most * f.a.c;
        w.ledger.imported.add(crate::inventory::biomass_elements().scaled(reserve - f.a.reserve));
        f.a.reserve = reserve;
        f.slug.as_mut().expect("a slug").written = true;
    }
    let feet = feet(w, 9);
    lay_out(w, &feet);
    let mut all = Vec::new();
    for _ in 0..steps {
        w.step();
        if w.clock.second_of_day(w.step) == 12 * 3600 {
            lay_out(w, &feet);
        }
        if w.step.is_multiple_of(6) {
            let cache = w.build_cache();
            let seen = w.animals.foragers.iter().filter_map(|f| berghia::sense(w, &cache, f));
            all.extend(seen.map(|x| (x, seed_rule(&x).opt())));
        }
    }
    all
}

/// Where the choice matters most: an anemone in reach or smelled in the dark, and the light coming or going.
pub const HARD: [(&str, Kind); 5] = [
    ("can lay", |x| x[BIN_RIPE] > 0.5 && x[BIN_LIGHT] <= SEED_DAY_LIGHT),
    ("partner near", |x| x[BIN_PARTNER] > 0.0 && x[BIN_LIGHT] <= SEED_DAY_LIGHT),
    ("anemone in reach", |x| x[BIN_REACH] > 0.5 && x[BIN_LIGHT] <= SEED_DAY_LIGHT),
    ("anemone smelled", |x| x[BIN_SMELL] > 0.0 && x[BIN_LIGHT] <= SEED_DAY_LIGHT),
    // (the crab reads the hour at the same two inputs)
    ("dusk or dawn", |x| hours_past(x, SEED_LAMP_H.0).abs() <= 1.0 || hours_past(x, SEED_LAMP_H.1).abs() <= 1.0),
];

/// Whether the choice at `x` matters most (`HARD`).
pub fn hard(x: &[f32; N_CIN]) -> bool {
    HARD.iter().any(|(_, is)| is(x))
}

/// `samples`, each followed by the same place met with another reserve, gut and time without food, at another
/// thing, one in three each with an anemone of another size and memory in reach or another smell, one in ten
/// after a hard sting, one in four with a partner near, one in six able to lay, and the rule's choice then: the slugs watched seldom starve and seldom are at an anemone.
pub fn varied(samples: &[Sample]) -> Vec<Sample> {
    let mut rng = Rng::new(0xBE46, 1, 0);
    let mut out = Vec::with_capacity(2 * samples.len());
    for &(x, opt) in samples {
        out.push((x, opt));
        let mut y = x;
        let mut u = || rng.unit() as f32;
        (y[BIN_RESERVE], y[BIN_GUT], y[BIN_SINCE_MEAL]) = (u(), u(), u());
        if u() < 1.0 / 3.0 {
            y[BIN_REACH] = 1.0;
            y[BIN_SIZE] = (u() * 3.0).floor().min(2.0) / 2.0;
            (y[BIN_HURT], y[BIN_KNOWN]) = (u(), u());
        }
        if u() < 1.0 / 3.0 {
            y[BIN_SMELL] = if u() < 0.3 { 0.0 } else { u() };
        }
        y[BIN_PARTNER] = if u() < 0.25 { u().max(0.01) } else { 0.0 };
        y[BIN_SPERM] = if u() < 0.5 { u() } else { 0.0 };
        y[BIN_RIPE] = f32::from(u8::from(u() < 1.0 / 6.0));
        if y[BIN_RIPE] > 0.5 {
            // (it can lay only with sperm and from two thirds of its reserve on)
            (y[BIN_RESERVE], y[BIN_SPERM]) = (1.0 - u() / 3.0, u().max(0.05));
        }
        y[BIN_WARY] = f32::from(u8::from(u() < 0.1));
        if y[BIN_WARY] > 0.5 {
            y[BIN_REACH..=BIN_KNOWN].fill(0.0);
            y[BIN_SMELL] = 0.0;
        }
        y[BIN_DOING..BIN_DOING + Doing::ALL.len()].fill(0.0);
        y[BIN_DOING + (u() * Doing::ALL.len() as f32) as usize % Doing::ALL.len()] = 1.0;
        out.push((y, seed_rule(&y).opt()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::crab_fit::{AGREE, AGREE_HARD, agreement};

    #[test]
    fn watched_slugs_follow_the_rule() {
        let mut w = crate::testutil::small_world(3);
        let start = w.inventory();
        let all = record(&mut w, 2, 12);
        assert_eq!(all.len(), 4, "two slugs, two minutes");
        assert!(w.drift_since(start) < 1e-9, "{}", w.drift_since(start));
        let more = varied(&[all[0]; 100]);
        assert_eq!(more.len(), 200);
        assert!(more.iter().all(|(x, opt)| seed_rule(x).opt() == *opt));
        assert!(more.iter().filter(|(x, _)| x[BIN_REACH] > 0.5).count() > 15);
    }

    /// The gate of the shipped network, on slugs it was not fitted to.
    #[test]
    fn the_shipped_network_agrees_with_the_written_behaviour() {
        let samples: Vec<Sample> = postcard::from_bytes(include_bytes!("../../animals/berghia/samples.bin")).unwrap();
        assert!(samples.len() >= 2_000 && samples.iter().all(|(x, opt)| seed_rule(x).opt() == *opt), "{}", samples.len());
        let def = &crate::animal::species::built_in_animals()[7];
        let g = starting_genome(def, def.berghia.as_ref().unwrap().seed);
        let of_hard: Vec<Sample> = samples.iter().copied().filter(|(x, _)| hard(x)).collect();
        assert!(of_hard.len() >= 200, "{}", of_hard.len());
        let (all, hard) = (agreement(&g, &samples), agreement(&g, &of_hard));
        assert!(all >= AGREE && hard >= AGREE_HARD, "{all:.3} of all, {hard:.3} of the hard ones");
    }
}
