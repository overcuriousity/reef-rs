//! Small fixtures shared by the unit tests.

use crate::config::WorldConfig;
use crate::fields::{N_DISSOLVED, N_FIELDS, PoreFields, Volumes};
use crate::flow::{Flow, compute_flow, default_pumps};
use crate::grid::{CellKind, Grid};
use crate::params::Params;
use crate::rng::{hash64, unit};

/// A water cell deep inside the rock cup of `pocket_grid`.
pub const POCKET: (usize, usize) = (30, 26);

/// A 60 x 40 tank with a sand floor and a block of rock holding a narrow crack whose only
/// opening is one cell wide. The crack is x 28..=32, y 21..=29: too narrow for the
/// wavemaker to stir.
pub fn pocket_grid() -> Grid {
    let (w, h) = (60, 40);
    let mut kinds = vec![CellKind::Water; w * h];
    for y in 37..h {
        for x in 0..w {
            kinds[y * w + x] = CellKind::Sand;
        }
    }
    for y in 19..=31 {
        for x in 24..=36 {
            let interior = (28..=32).contains(&x) && (21..=29).contains(&y);
            let opening = x == 30 && y < 21;
            if !interior && !opening {
                kinds[y * w + x] = CellKind::Rock;
            }
        }
    }
    Grid::new(w, h, kinds)
}

/// The pocket tank with its flow, volumes (0.3 m deep) and default parameters.
pub struct Fixture {
    pub grid: Grid,
    pub flow: Flow,
    pub vol: Volumes,
    pub p: Params,
}

pub fn fixture() -> Fixture {
    let grid = pocket_grid();
    let p = Params::default_params();
    let cfg = WorldConfig { length_cells: 150, depth_m: 0.3, seed: 1 };
    let flow = compute_flow(&grid, &default_pumps(&grid), p.physics.return_flow, p.physics.mean_flow);
    let vol = Volumes::new(&cfg, &grid, &p, 1.0);
    Fixture { grid, flow, vol, p }
}

/// Pool and pore amounts filled with hashed random concentrations between 0 and 1 mol/m³.
pub fn random_state(fx: &Fixture, seed: u64) -> ([f64; N_FIELDS], PoreFields) {
    let mut pool = [0.0; N_FIELDS];
    let mut pore = PoreFields::new(fx.grid.n_slots());
    for f in 0..N_FIELDS {
        pool[f] = unit(hash64(seed, f as u64, 0, 0)) * fx.vol.pool_m3;
        for slot in 0..fx.grid.n_slots() {
            pore.f[f][slot] = unit(hash64(seed, f as u64, slot as u64, 1)) * fx.vol.pore_water_m3[slot];
        }
    }
    (pool, pore)
}

/// Total amount of every field over pool and pores.
pub fn totals(pool: &[f64; N_FIELDS], pore: &PoreFields) -> [f64; N_FIELDS] {
    std::array::from_fn(|f| pool[f] + pore.f[f].iter().sum::<f64>())
}

/// Pool and pores at the same concentration `c` (mol/m³) for every dissolved field.
pub fn uniform_state(fx: &Fixture, c: f64) -> ([f64; N_FIELDS], PoreFields) {
    let mut pool = [0.0; N_FIELDS];
    let mut pore = PoreFields::new(fx.grid.n_slots());
    for f in 0..N_DISSOLVED {
        pool[f] = c * fx.vol.pool_m3;
        for slot in 0..fx.grid.n_slots() {
            pore.f[f][slot] = c * fx.vol.pore_water_m3[slot];
        }
    }
    (pool, pore)
}

/// A fresh, empty directory for one test. The caller removes it.
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("reef-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The smallest allowed tank of `seed`, new, its step 0 at midnight UTC. Making a tank takes a
/// second or two (the flow field), so each is made once per test run and handed out as clones.
pub fn small_world(seed: u64) -> crate::world::World {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static MADE: OnceLock<Mutex<HashMap<u64, crate::world::World>>> = OnceLock::new();
    let made = MADE.get_or_init(Mutex::default);
    if let Some(w) = made.lock().unwrap().get(&seed) {
        return w.clone();
    }
    // made outside the lock, so that tests asking for other seeds need not wait
    let w = new_small_world(seed);
    made.lock().unwrap().entry(seed).or_insert(w).clone()
}

/// The smallest allowed tank of `seed`, made afresh (for tests about making a world).
pub fn new_small_world(seed: u64) -> crate::world::World {
    let cfg = WorldConfig { length_cells: 150, depth_m: 0.3, seed };
    crate::world::World::create(cfg, Params::default_params(), 0).unwrap()
}
