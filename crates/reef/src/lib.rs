//! The parts of the `reef` program that are more than a thin command: serving a tank,
//! migrating one and the coral hatchery. They live in a library so that the tests in `tests/` can reach them.

pub mod experiment;
pub mod hatch;
pub mod migrate;
pub mod serve;

/// Test support: the tanks the unit tests run on.
#[cfg(test)]
pub(crate) mod test_world {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    use reef_core::config::Layer;
    use reef_core::{Params, World, WorldConfig};

    /// The smallest tank (150 cells long, 0.3 m deep) of `seed`, its step 0 at `start_unix_s`,
    /// with 40 of its copepods out of their pools (`pool::bring_out`) and no Aiptasia polyp.
    /// Making a tank takes a second or two, so each is made once per test run and cloned.
    pub fn small(seed: u64, start_unix_s: i64) -> World {
        static MADE: OnceLock<Mutex<HashMap<(u64, i64), World>>> = OnceLock::new();
        let made = MADE.get_or_init(Mutex::default);
        if let Some(w) = made.lock().unwrap().get(&(seed, start_unix_s)) {
            return w.clone();
        }
        // made outside the lock, so that tests asking for other tanks need not wait
        // (without the Aiptasia polyps a new tank's rock brings: the tests look at one thing at
        // a time, and those of polyps put in their own)
        let mut w = World::create_without_rock_polyps(
            WorldConfig { length_cells: 75, depth_m: 0.3, seed },
            Params::default_params(),
            start_unix_s,
        )
        .unwrap();
        // a new tank's copepods all hide in pools; 40 come out, for the tests of single animals
        reef_core::animal::pool::bring_out(&mut w, 40);
        made.lock().unwrap().entry((seed, start_unix_s)).or_insert(w).clone()
    }

    /// The first fine cell of `layer`, row by row from the top, where a frag of species
    /// `species` can stand, at least `clear` fine cells to the right of column `after`.
    pub fn frag_site(w: &World, species: usize, layer: Layer, after: usize, clear: usize) -> (usize, usize) {
        let occ = &w.corals.occ[layer as usize];
        (0..occ.w * occ.h)
            .map(|i| (i % occ.w, i / occ.w))
            .find(|(x, y)| {
                *x >= after + clear
                    && w.corals.can_place([&w.grid, &w.front], species, layer, *x, *y, &w.params).is_ok()
            })
            .expect("the small tank has room for a frag")
    }

    /// The first fine cell of `layer`, row by row from the top, where the 5 cm frag a keeper
    /// sets of species `species` can stand.
    pub fn shop_site(w: &World, species: usize, layer: Layer) -> (usize, usize) {
        let occ = &w.corals.occ[layer as usize];
        (0..occ.w * occ.h)
            .map(|i| (i % occ.w, i / occ.w))
            .find(|(x, y)| w.corals.can_place_shop([&w.grid, &w.front], species, layer, *x, *y, &w.params).is_ok())
            .expect("the small tank has room for a shop frag")
    }

    /// The small tank of `seed` at midnight with a naive frag of each species on rock in the
    /// rock layer (colonies 0 and 1: Pocillopora, xenia), and a xenia frag on the front layer's
    /// bed (colony 2), as `reef_core`'s own test tank with corals.
    pub fn corals(seed: u64) -> World {
        let mut w = small(seed, 0);
        let (x, y) = frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
        let (x2, y2) = frag_site(&w, 1, Layer::Rock, x, 12);
        w.add_frag(1, 0, Layer::Rock, x2, y2).unwrap();
        let (x3, y3) = frag_site(&w, 1, Layer::Front, 0, 0);
        w.add_frag(1, 0, Layer::Front, x3, y3).unwrap();
        w
    }
}
