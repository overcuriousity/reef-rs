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

    use reef_core::{Params, World, WorldConfig};

    /// The smallest tank (150 cells long, 0.3 m deep) of `seed`, its step 0 at `start_unix_s`.
    /// Making a tank takes a second or two, so each is made once per test run and cloned.
    pub fn small(seed: u64, start_unix_s: i64) -> World {
        static MADE: OnceLock<Mutex<HashMap<(u64, i64), World>>> = OnceLock::new();
        let made = MADE.get_or_init(Mutex::default);
        if let Some(w) = made.lock().unwrap().get(&(seed, start_unix_s)) {
            return w.clone();
        }
        // made outside the lock, so that tests asking for other tanks need not wait
        let w =
            World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed }, Params::default_params(), start_unix_s)
                .unwrap();
        made.lock().unwrap().entry((seed, start_unix_s)).or_insert(w).clone()
    }
}
