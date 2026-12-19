//! Small fixtures shared by the unit tests.

use crate::config::WorldConfig;
use crate::current::ROCK_SLABS;
use crate::fields::{N_DISSOLVED, N_FIELDS, PoreFields, Volumes};
use crate::flow::{Flow, default_pumps};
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
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
    let front = crate::layout::front_bed(&grid);
    let input = crate::hydro::FlowInput {
        rock: grid.clone(),
        front: front.clone(),
        depth_m: 0.3,
        height_m: grid.h as f64 * crate::config::CELL_M,
        corals: Vec::new(),
        pumps: default_pumps(&grid, &front, &cfg, &p.hydro),
    };
    // solved once for all tests: the pocket tank's water is the same every time
    static CURRENT: std::sync::OnceLock<crate::current::Current> = std::sync::OnceLock::new();
    let current = CURRENT.get_or_init(|| crate::hydro::solve_flow(&input, &p.hydro, None).0).clone();
    let flow = Flow::of_band(&current, ROCK_SLABS, &grid);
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

/// How many fine cells a branch's disc of radius `r` (fine cells) takes.
pub fn disc_cells(r: f64) -> usize {
    let reach = r.ceil() as i64;
    (-reach..=reach)
        .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| ((dx * dx + dy * dy) as f64) <= r * r)
        .count()
}

/// Pocillopora's branch radius in fine cells, as the built-in species has it.
pub fn pocillopora_radius(w: &crate::world::World) -> f64 {
    w.corals.species[0].stony.as_ref().unwrap().branch_radius_cells
}

/// Gives the tank's Pocillopora the branches it had before 2026-12-08 (radius 2, forking
/// every 8 cells), for tests whose counts were made with that geometry.
pub fn thick_branches(w: &mut crate::world::World) {
    let st = w.corals.species[0].stony.as_mut().unwrap();
    st.branch_radius_cells = 2.0;
    st.fork_every_cells = 8.0;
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

/// The smallest allowed tank of `seed`, made afresh (for tests about making a world). Its live
/// rock brings no Aiptasia polyps (`World::create_without_rock_polyps`): unit tests look at one
/// thing at a time, and the tests of polyps put in their own.
pub fn new_small_world(seed: u64) -> crate::world::World {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    crate::world::World::create_without_rock_polyps(cfg, no_copepods(), 0).unwrap()
}

/// The default parameters without the copepods, bristle worms and amphipods a new tank's rock
/// brings:
/// unit tests on the small world look at one thing at a time, and the tests of animals seed
/// their own.
pub fn no_copepods() -> Params {
    let mut p = Params::default_params();
    p.animal.copepods_per_l_rock = 0.0;
    p.animal.worms_per_l_rock = 0.0;
    p.animal.amphipods_per_l_rock = 0.0;
    p
}

/// The small world as `World::create` makes it with the default parameters, copepods and all.
pub fn small_world_with_copepods(seed: u64) -> crate::world::World {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    crate::world::World::create(cfg, Params::default_params(), 0).unwrap()
}

/// The first fine cell of `layer`, row by row from the top, where a frag of species
/// `species` can stand, at least `clear` fine cells to the right of column `after`.
pub fn frag_site(
    w: &crate::world::World,
    species: usize,
    layer: crate::config::Layer,
    after: usize,
    clear: usize,
) -> (usize, usize) {
    let (fw, fh) = (w.corals.occ[layer as usize].w, w.corals.occ[layer as usize].h);
    (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .find(|(x, y)| {
            *x >= after + clear && w.corals.can_place([&w.grid, &w.front], species, layer, *x, *y, &w.params).is_ok()
        })
        .expect("the small world has room for a frag")
}

/// `frag_site` for the 5 cm frag a keeper sets (`Corals::can_place_shop`).
pub fn shop_site(
    w: &crate::world::World,
    species: usize,
    layer: crate::config::Layer,
    after: usize,
    clear: usize,
) -> (usize, usize) {
    let (fw, fh) = (w.corals.occ[layer as usize].w, w.corals.occ[layer as usize].h);
    (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .find(|(x, y)| {
            *x >= after + clear
                && w.corals.can_place_shop([&w.grid, &w.front], species, layer, *x, *y, &w.params).is_ok()
        })
        .expect("the small world has room for a shop frag")
}

/// The small world with a naive frag of each species on rock in the rock layer (colonies 0
/// and 1: Pocillopora, xenia), and a xenia frag on the front layer's bed (colony 2).
pub fn coral_world(seed: u64) -> crate::world::World {
    use crate::config::Layer;
    let mut w = small_world(seed);
    let (x, y) = frag_site(&w, 0, Layer::Rock, 0, 0);
    w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
    let (x2, y2) = frag_site(&w, 1, Layer::Rock, x, 12);
    w.add_frag(1, 0, Layer::Rock, x2, y2).unwrap();
    let (x3, y3) = frag_site(&w, 1, Layer::Front, 0, 0);
    w.add_frag(1, 0, Layer::Front, x3, y3).unwrap();
    w.check_shape().unwrap();
    w
}

/// The small world with one xenia of two stalks on rock in the rock layer (colony 0): a
/// frag, and a second stalk of two steps on the nearest free foot along the rock.
pub fn two_stalks() -> crate::world::World {
    use crate::config::Layer;
    use crate::coral::soft::{feet_along_surface, start_stalk};
    use crate::coral::{CoralCell, SOFT};
    let mut w = small_world(3);
    let (x, y) = frag_site(&w, 1, Layer::Rock, 0, 0);
    w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
    let so = w.corals.species[1].soft.clone().unwrap();
    let foot = w.corals.colonies[0].stalks[0].foot();
    let own: std::collections::HashSet<(usize, usize)> =
        w.corals.colonies[0].cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
    let occ = &w.corals.occ[0];
    let (stalk, cells) = feet_along_surface(occ, &w.grid, None, (foot.0 as usize, foot.1 as usize), 12)
        .into_iter()
        .find_map(|(cell, angle, _)| start_stalk(cell, angle, &so, occ, &w.grid, &own))
        .expect("a second foot beside the frag");
    let per_cell = w.corals.colonies[0].cells[0].clone();
    for (x, y) in &cells {
        w.corals.occ[0].set(&w.grid, *x, *y, SOFT);
        w.corals.colonies[0].cells.push(CoralCell { x: *x as u16, y: *y as u16, ..per_cell.clone() });
    }
    w.corals.colonies[0].stalks.push(stalk);
    w.shape_changed(Layer::Rock, &cells);
    w.check_shape().unwrap();
    w
}
