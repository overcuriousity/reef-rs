//! Where each group of strains lives: on the rock's drawn face, on its hidden back, in its
//! inside, and in the sand by depth; and by light.
//!
//! Places. Every slot is in exactly one of these: `"rock face"` (the drawn face of a rock cell),
//! `"rock back"` (the rest of its outline, never drawn), `"rock inside"` (the inside slot of a
//! rock cell), or `"sand D"` for a sand cell D cells from the nearest water (bins 0, 1, 2, 3-4,
//! 5-9, 10+). `"rock inside behind films"` is a part of `"rock inside"`, counted again: the
//! insides whose back and face together hold at least `FILM_C_M3` mol C of living strains (all
//! strains together) per m3 of the cell's pore water (`crowd_m3` of back and face together).
//!
//! Units and weights: concentrations are mol per m3 of the slot's own pore water (a rock
//! face's, back's or inside's share of the cell's water, as the simulation keeps them), a plain mean
//! over the slots of a place (every slot counts once, whatever its volume). Shares of a group are
//! shares of its carbon (mol C). Depth is in cells; an inside counts at the depth of its cell.
//!
//! Light is the light at the saved moment, as the films receive it: `World::surface_light`
//! (a rock face is lit from the water in front of it as well, its back by `light.back_share` of
//! that; sand from water beside or above it). A slot counts as lit when any band is above 0 (moonlight counts). An inside is never lit,
//! nor is sand with no water beside or above it. A world saved at night therefore has almost
//! nothing lit; the result records the time of day and the lamp so that this can be read off.

use std::collections::{BTreeMap, VecDeque};

use reef_core::World;
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::grid::{CellKind, Grid};

use super::group_name;
use serde::{Deserialize, Serialize};

/// The places, in the order of `Strata::places` and `GroupRow::by_place`.
pub const PLACES: [&str; 10] = [
    "rock face",
    "rock back",
    "rock inside",
    "rock inside behind films",
    "sand 0",
    "sand 1",
    "sand 2",
    "sand 3-4",
    "sand 5-9",
    "sand 10+",
];
pub const ROCK_FACE: usize = 0;
pub const ROCK_BACK: usize = 1;
pub const ROCK_INSIDE: usize = 2;
/// A part of `ROCK_INSIDE`, counted again.
pub const BEHIND_FILMS: usize = 3;
/// The first sand place; the sand places follow in depth order.
pub const SAND: usize = 4;
/// Living carbon on a rock cell's back and face, mol C per m3 of the cell's pore water, from
/// which its inside counts as behind films.
pub const FILM_C_M3: f64 = 20.0;
/// Oxygen below which a slot counts as below 10% of saturation, mol/m3.
pub const LOW_O2: f64 = 0.021;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub place: String,
    pub slots: usize,
    pub mean_o2: Option<f64>,
    pub mean_no3: Option<f64>,
    pub mean_tan: Option<f64>,
    /// Share of the place's slots that receive any light at the saved moment (a fraction, 0 to 1).
    pub lit_share: Option<f64>,
    /// Share of the place's slots with O2 below `LOW_O2` (a fraction, 0 to 1).
    pub below_10pct_o2: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroupRow {
    pub group: String,
    pub carbon: f64,
    pub open_water_share: f64,
    /// Share of the group's attached carbon in each place, in the order of `PLACES`. The shares
    /// of all places but `"rock inside behind films"` sum to 1.
    pub by_place: Vec<f64>,
    /// Mean depth of the attached carbon, in cells; an inside counts at its cell's depth.
    pub mean_depth: Option<f64>,
    /// Share of the group's attached carbon (mol C) that sits on slots receiving any light at the
    /// saved moment (a fraction, 0 to 1); `None` if nothing is attached.
    pub lit_share: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Strata {
    pub step: u64,
    pub tank_day: f64,
    /// Seconds into the tank day at the saved step, with the UTC offset as the lamp sees it.
    pub second_of_day: u32,
    /// The lamp's channel levels at that moment (schedule times the caps).
    pub lamp_levels: Vec<f64>,
    /// Photon flux at the water surface between 400 and 700 nm at that moment.
    pub par_surface: f64,
    /// Share of all slots (rock faces, backs and insides, and sand) that are sand; read
    /// `rock_vs_sand` against it.
    pub sand_slot_share: f64,
    pub places: Vec<Place>,
    pub groups: Vec<GroupRow>,
    /// Per group, the share of its attached carbon on sand slots.
    pub rock_vs_sand: BTreeMap<String, Option<f64>>,
}

/// Cells from the nearest water cell for every porous slot; 0 for a cell touching water.
/// Distance is counted over rock and sand cells in steps to the four neighbours; the edge
/// of the tank is not water.
pub fn slot_depths(grid: &Grid) -> Vec<u32> {
    let n = grid.n_porous();
    let mut depth = vec![u32::MAX; n];
    let mut queue = VecDeque::new();
    for (slot, d) in depth.iter_mut().enumerate() {
        if grid.water_faces(slot) > 0 {
            *d = 0;
            queue.push_back(slot);
        }
    }
    while let Some(slot) = queue.pop_front() {
        let (x, y) = grid.slot_xy(slot);
        for (nx, ny) in grid.neighbours(x, y) {
            if let Some(other) = grid.slot(nx, ny)
                && depth[other] == u32::MAX
            {
                depth[other] = depth[slot] + 1;
                queue.push_back(other);
            }
        }
    }
    // a porous cell with no way to water (cannot happen in a tank with a surface) counts as deepest
    depth.iter().map(|d| if *d == u32::MAX { u32::MAX - 1 } else { *d }).collect()
}

/// The depth bin of a sand cell: 0, 1, 2, 3-4, 5-9, 10+.
pub fn bin_of(depth: u32) -> usize {
    match depth {
        0 => 0,
        1 => 1,
        2 => 2,
        3..=4 => 3,
        5..=9 => 4,
        _ => 5,
    }
}

/// The place of every slot (`n_slots` entries), never `BEHIND_FILMS`.
pub fn slot_places(grid: &Grid, depths: &[u32]) -> Vec<usize> {
    (0..grid.n_slots())
        .map(|slot| {
            let (x, y) = grid.cell_of(slot);
            if grid.is_inside(slot) {
                ROCK_INSIDE
            } else if grid.is_face(slot) {
                ROCK_FACE
            } else if grid.kind(x, y) == CellKind::Rock {
                ROCK_BACK
            } else {
                SAND + bin_of(depths[slot])
            }
        })
        .collect()
}

/// Whether each slot is behind films (`n_slots` entries): an inside whose back and face hold
/// at least `FILM_C_M3` mol C of living strains per m3 of the cell's pore water.
pub fn behind_films(world: &World) -> Vec<bool> {
    let grid = &world.grid;
    let vol = world.volumes();
    let c_of = |slot: usize| world.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>();
    (0..grid.n_slots())
        .map(|slot| {
            if !grid.is_inside(slot) {
                return false;
            }
            let back = grid.surface_of(slot);
            let face = grid.face_of(back).expect("a rock cell has a face");
            c_of(back) + c_of(face) >= FILM_C_M3 * (vol.crowd_m3[back] + vol.crowd_m3[face])
        })
        .collect()
}

fn mean(sum: f64, n: usize) -> Option<f64> {
    (n > 0).then(|| sum / n as f64)
}

/// Whether each slot receives any light at the saved moment (any band above 0), from
/// `World::surface_light`; `n_slots` entries, insides never lit.
pub fn lit_slots(world: &World) -> Vec<bool> {
    let mut lit: Vec<bool> = world.surface_light().iter().map(|v| v.iter().any(|b| *b > 0.0)).collect();
    lit.resize(world.grid.n_slots(), false);
    lit
}

pub fn measure(world: &World) -> Strata {
    let grid = &world.grid;
    let n = grid.n_slots();
    let depths = slot_depths(grid);
    let depth_of = |slot: usize| depths[grid.surface_of(slot)];
    let places = slot_places(grid, &depths);
    let behind = behind_films(world);
    let vol = world.volumes();
    let lit = lit_slots(world);
    let second_of_day = world.clock.second_of_day(world.step);
    let lamp_levels = world.equip.lamp_levels(second_of_day, world.clock.unix_s(world.step));
    let par_surface = world.lamp_at(world.step)[1..].iter().sum::<f64>();

    let mut count = [0usize; PLACES.len()];
    let mut lit_count = [0usize; PLACES.len()];
    let mut low_count = [0usize; PLACES.len()];
    let mut sums = [[0.0f64; 3]; PLACES.len()];
    for slot in 0..n {
        let conc =
            [Field::O2, Field::No3, Field::Tan].map(|f| world.pore.f[f as usize][slot] / vol.pore_water_m3[slot]);
        let mut add = |p: usize| {
            count[p] += 1;
            lit_count[p] += lit[slot] as usize;
            low_count[p] += (conc[0] < LOW_O2) as usize;
            for i in 0..3 {
                sums[p][i] += conc[i];
            }
        };
        add(places[slot]);
        if behind[slot] {
            add(BEHIND_FILMS);
        }
    }
    let place_rows = (0..PLACES.len())
        .map(|p| Place {
            place: PLACES[p].to_string(),
            slots: count[p],
            mean_o2: mean(sums[p][0], count[p]),
            mean_no3: mean(sums[p][1], count[p]),
            mean_tan: mean(sums[p][2], count[p]),
            lit_share: mean(lit_count[p] as f64, count[p]),
            below_10pct_o2: mean(low_count[p] as f64, count[p]),
        })
        .collect();

    #[derive(Default)]
    struct Acc {
        carbon: f64,
        pool: f64,
        attached: f64,
        by_place: [f64; PLACES.len()],
        depth_c: f64,
        lit_c: f64,
        sand_c: f64,
    }
    let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
    for strain in &world.reg.strains {
        let a = acc.entry(group_name(strain.abilities)).or_default();
        a.carbon += strain.total_c();
        a.pool += strain.pool_c;
        // the slice only: the front layer's sand bed is not part of the strata (its films
        // still count in the strain's total carbon)
        for (slot, c) in strain.pore_c[..world.grid.n_slots()].iter().enumerate() {
            if *c == 0.0 {
                continue;
            }
            a.attached += c;
            a.by_place[places[slot]] += c;
            if behind[slot] {
                a.by_place[BEHIND_FILMS] += c;
            }
            a.depth_c += c * depth_of(slot) as f64;
            if lit[slot] {
                a.lit_c += c;
            }
            if places[slot] >= SAND {
                a.sand_c += c;
            }
        }
    }
    let mut groups = Vec::new();
    let mut rock_vs_sand = BTreeMap::new();
    for (group, a) in acc.into_iter().filter(|(_, a)| a.carbon > 0.0) {
        let attached = a.attached;
        let share = |v: f64| (attached > 0.0).then(|| v / attached);
        rock_vs_sand.insert(group.clone(), share(a.sand_c));
        groups.push(GroupRow {
            group,
            carbon: a.carbon,
            open_water_share: a.pool / a.carbon,
            by_place: a.by_place.iter().map(|c| share(*c).unwrap_or(0.0)).collect(),
            mean_depth: share(a.depth_c),
            lit_share: share(a.lit_c),
        });
    }
    groups.sort_by(|a, b| b.carbon.total_cmp(&a.carbon).then_with(|| a.group.cmp(&b.group)));
    let sand_slots: usize = count[SAND..].iter().sum();
    Strata {
        step: world.step,
        tank_day: world.step as f64 / STEPS_PER_DAY as f64,
        second_of_day,
        lamp_levels,
        par_surface,
        sand_slot_share: sand_slots as f64 / n.max(1) as f64,
        places: place_rows,
        groups,
        rock_vs_sand,
    }
}

fn pct(v: Option<f64>) -> String {
    v.map_or("no data".to_string(), |v| format!("{:.0}%", v * 100.0))
}

fn num(v: Option<f64>, digits: usize) -> String {
    v.map_or("-".to_string(), |v| format!("{v:.digits$}"))
}

/// Short names of the places for the columns of the group table, in the order of `PLACES`.
const PLACE_COLUMNS: [&str; 10] = ["face", "back", "in", "behind", "s0", "s1", "s2", "s3-4", "s5-9", "s10+"];

/// The terminal table: the water in each place, then one row per group.
pub fn table(s: &Strata) -> String {
    let mut out = format!("tank day {:.2} (step {})\n", s.tank_day, s.step);
    let levels: Vec<String> = s.lamp_levels.iter().map(|l| format!("{l:.2}")).collect();
    out += &format!(
        "light at the saved moment, {:02}:{:02}:{:02} of the tank day (lamp channels {}, surface PAR {:.3e}); any band above 0 counts as lit\n",
        s.second_of_day / 3600,
        s.second_of_day / 60 % 60,
        s.second_of_day % 60,
        levels.join(" "),
        s.par_surface
    );
    out +=
        &format!("sand is {} of all slots (rock faces, backs and insides, and sand)\n\n", pct(Some(s.sand_slot_share)));
    out += &format!(
        "pore water, plain mean per slot, mol/m3 of the slot's own water; lit = share of the place's slots with any light; \
         low O2 = share below {LOW_O2} mol/m3 (10% of saturation); behind films = insides whose back and face hold at least \
         {FILM_C_M3} mol C per m3 of the cell's pore water (a part of \"rock inside\"); sand by cells from the water:\n"
    );
    out += &format!(
        "{:<24} {:>6}  {:>6}  {:>6}  {:>7}  {:>7}  {:>7}\n",
        "place", "slots", "O2", "NO3", "TAN", "lit", "low O2"
    );
    for p in &s.places {
        out += &format!(
            "{:<24} {:>6}  {:>6}  {:>6}  {:>7}  {:>7}  {:>7}\n",
            p.place,
            p.slots,
            num(p.mean_o2, 4),
            num(p.mean_no3, 4),
            num(p.mean_tan, 5),
            pct(p.lit_share),
            pct(p.below_10pct_o2)
        );
    }
    out.push('\n');
    if s.groups.is_empty() {
        out += "no strains in this tank\n";
        return out;
    }
    out += "share of attached carbon by place (face = rock face, back = rock back, in = rock inside, behind = the part of in behind films, \
            sN = sand N cells from the water); water = share of the group's carbon in open water\n";
    out += &format!("{:<34} {:>9} {:>5} ", "group", "mol C", "water");
    for name in PLACE_COLUMNS {
        out += &format!(" {name:>6}");
    }
    out += "  mean depth   lit  sand\n";
    for g in &s.groups {
        out += &format!("{:<34} {:>9.3e} {:>5} ", g.group, g.carbon, pct(Some(g.open_water_share)));
        for share in &g.by_place {
            out += &format!(" {:>6}", pct(Some(*share)));
        }
        out += &format!(
            "  {:>10}  {:>4}  {:>4}\n",
            num(g.mean_depth, 1),
            pct(g.lit_share),
            pct(s.rock_vs_sand.get(&g.group).copied().flatten())
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::{Params, WorldConfig};

    fn small_world() -> World {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 };
        World::create(cfg, Params::default_params(), 0).unwrap()
    }

    /// The small world with nothing living in its rock and sand: tests set the amounts themselves.
    fn bare_world() -> World {
        let mut world = small_world();
        for strain in &mut world.reg.strains {
            strain.pore_c.iter_mut().for_each(|c| *c = 0.0);
            strain.pool_c = 0.0;
        }
        world
    }

    /// Puts `mol_c_m3` mol C per m3 of the cell's pore water of strain `i` on the back of rock
    /// cell `surface` (its back slot).
    fn film(world: &mut World, i: usize, surface: usize, mol_c_m3: f64) {
        let vol = world.volumes();
        let cell = vol.crowd_m3[surface] + vol.crowd_m3[world.grid.face_of(surface).unwrap()];
        world.reg.strains[i].pore_c[surface] = mol_c_m3 * cell;
    }

    fn row<'a>(s: &'a Strata, world: &World, i: usize) -> &'a GroupRow {
        let name = crate::experiment::group_name(world.reg.strains[i].abilities);
        s.groups.iter().find(|g| g.group == name).unwrap()
    }

    #[test]
    fn depth_is_counted_from_the_nearest_water() {
        use CellKind::*;
        // a column of rock three cells thick under the water, sand beside it
        let (w, h) = (3, 5);
        let mut kinds = vec![Water; w * h];
        for y in 1..h {
            kinds[y * w + 1] = Rock;
        }
        kinds[(h - 1) * w] = Sand;
        let grid = Grid::new(w, h, kinds);
        let depths = slot_depths(&grid);
        let at = |x, y| depths[grid.slot(x, y).unwrap()];
        assert_eq!(at(1, 1), 0, "the surface cell touches water");
        assert_eq!(at(1, 2), 0, "its sides are water too");
        assert_eq!(at(0, 4), 0);
        // a block two cells wide: the middle is one cell from water
        let mut kinds = vec![Water; 5 * 4];
        for y in 1..4 {
            for x in 1..4 {
                kinds[y * 5 + x] = Rock;
            }
        }
        let grid = Grid::new(5, 4, kinds);
        let depths = slot_depths(&grid);
        assert_eq!(depths[grid.slot(2, 2).unwrap()], 1);
        assert_eq!(depths[grid.slot(2, 1).unwrap()], 0);
        assert_eq!(depths[grid.slot(1, 3).unwrap()], 0);
    }

    #[test]
    fn the_surface_cell_is_zero_and_the_one_behind_it_is_one() {
        use CellKind::*;
        // water only above; a solid block fills the rest, so depth grows downward
        let (w, h) = (1, 4);
        // tank edge counts as no water: only the cell above is water
        let kinds = vec![Water, Rock, Rock, Rock];
        let grid = Grid::new(w, h, kinds);
        let depths = slot_depths(&grid);
        assert_eq!(depths, vec![0, 1, 2]);
    }

    #[test]
    fn bins_are_as_named() {
        let bins: Vec<usize> = [0, 1, 2, 3, 4, 5, 9, 10, 50].iter().map(|d| bin_of(*d)).collect();
        assert_eq!(bins, vec![0, 1, 2, 3, 3, 4, 4, 5, 5]);
        let sand: Vec<&str> = bins.iter().map(|b| PLACES[SAND + b]).collect();
        assert_eq!(
            sand,
            ["sand 0", "sand 1", "sand 2", "sand 3-4", "sand 3-4", "sand 5-9", "sand 5-9", "sand 10+", "sand 10+"]
        );
        assert_eq!(PLACES[ROCK_FACE], "rock face");
        assert_eq!(PLACES[ROCK_BACK], "rock back");
        assert!(!PLACES.contains(&"rock surface"));
        assert_eq!(PLACES[ROCK_INSIDE], "rock inside");
        assert_eq!(PLACES[BEHIND_FILMS], "rock inside behind films");
    }

    #[test]
    fn places_cover_every_slot_once() {
        let mut world = bare_world();
        let pairs = world.grid.inside_pairs();
        // one film above the line, one below it: only the first inside is behind films
        film(&mut world, 0, pairs[0].0 as usize, 25.0);
        film(&mut world, 0, pairs[1].0 as usize, 15.0);
        let s = measure(&world);
        let g = &world.grid;
        let names: Vec<&str> = s.places.iter().map(|p| p.place.as_str()).collect();
        assert_eq!(names, PLACES);
        let total: usize = s.places.iter().map(|p| p.slots).sum();
        assert_eq!(total - s.places[BEHIND_FILMS].slots, g.n_slots());
        assert_eq!(s.places[ROCK_FACE].slots, g.n_face());
        assert_eq!(s.places[ROCK_BACK].slots, g.n_inside());
        assert_eq!(s.places[ROCK_INSIDE].slots, g.n_inside());
        assert_eq!(s.places[BEHIND_FILMS].slots, 1);
        let sand: usize = s.places[SAND..].iter().map(|p| p.slots).sum();
        assert_eq!(sand, g.n_porous() - g.n_inside());
        assert_eq!(s.sand_slot_share, sand as f64 / g.n_slots() as f64);
        // the place of every slot, and the behind-films subset
        let places = slot_places(g, &slot_depths(g));
        let behind = behind_films(&world);
        assert_eq!(places.len(), g.n_slots());
        assert!(places.iter().all(|p| *p != BEHIND_FILMS));
        assert_eq!(behind.iter().filter(|b| **b).count(), 1);
        assert!(behind[pairs[0].1 as usize]);
    }

    #[test]
    fn films_on_a_surface_count_against_the_cells_pore_water() {
        let mut world = bare_world();
        let (surface, inside) = world.grid.inside_pairs()[0];
        let (surface, inside) = (surface as usize, inside as usize);
        let vol = world.volumes();
        // just at the line, from two strains together, on back and face
        let face = world.grid.face_of(surface).unwrap();
        let at_line = FILM_C_M3 * (vol.crowd_m3[surface] + vol.crowd_m3[face]);
        world.reg.strains[0].pore_c[surface] = 0.5 * at_line;
        world.reg.strains[1].pore_c[face] = 0.5 * at_line;
        assert!(behind_films(&world)[inside]);
        // per m3 of the surface's own water this would be five times as dense: not the measure
        world.reg.strains[1].pore_c[face] = 0.49 * at_line;
        assert!(!behind_films(&world)[inside]);
        assert!(vol.crowd_m3[surface] > vol.pore_water_m3[surface]);
    }

    #[test]
    fn an_anoxic_inside_counts_below_ten_percent() {
        let mut world = bare_world();
        let vol = world.volumes();
        let g = &world.grid;
        for slot in 0..g.n_slots() {
            world.pore.f[Field::O2 as usize][slot] = 0.2 * vol.pore_water_m3[slot];
        }
        let pairs = g.inside_pairs();
        let (surface, inside) = (pairs[3].0 as usize, pairs[3].1 as usize);
        let n_inside = g.n_inside();
        // per m3 of the inside's own water: 0.02 is below 10% of saturation
        world.pore.f[Field::O2 as usize][inside] = 0.02 * vol.pore_water_m3[inside];
        film(&mut world, 0, surface, 30.0);
        let s = measure(&world);
        let ins = &s.places[ROCK_INSIDE];
        assert_eq!(ins.below_10pct_o2, Some(1.0 / n_inside as f64));
        let want = (0.2 * (n_inside - 1) as f64 + 0.02) / n_inside as f64;
        assert!((ins.mean_o2.unwrap() - want).abs() < 1e-12, "{ins:?}");
        let behind = &s.places[BEHIND_FILMS];
        assert_eq!(behind.slots, 1);
        assert_eq!(behind.below_10pct_o2, Some(1.0));
        assert!((behind.mean_o2.unwrap() - 0.02).abs() < 1e-12);
        assert_eq!(s.places[ROCK_BACK].below_10pct_o2, Some(0.0));
        assert!(s.places[SAND..].iter().all(|p| p.below_10pct_o2.is_none_or(|v| v == 0.0)));
        assert_eq!(ins.lit_share, Some(0.0), "an inside is never lit");
    }

    #[test]
    fn a_group_placed_inside_has_its_share_there() {
        let mut world = bare_world();
        let (surface, inside) = world.grid.inside_pairs()[0];
        let (surface, inside) = (surface as usize, inside as usize);
        world.reg.strains[0].pore_c[surface] = 1e-9;
        world.reg.strains[0].pore_c[inside] = 3e-9;
        let s = measure(&world);
        let r = row(&s, &world, 0);
        assert!((r.carbon - 4e-9).abs() < 1e-21, "{r:?}");
        assert!((r.by_place[ROCK_INSIDE] - 0.75).abs() < 1e-12, "{r:?}");
        assert!((r.by_place[ROCK_BACK] - 0.25).abs() < 1e-12, "{r:?}");
        assert_eq!(r.by_place[BEHIND_FILMS], 0.0, "a thin film does not make its inside behind films");
        assert_eq!(s.rock_vs_sand[&r.group], Some(0.0));
        let depth = slot_depths(&world.grid)[surface] as f64;
        assert!((r.mean_depth.unwrap() - depth).abs() < 1e-12, "an inside counts at its cell's depth");
        // a dense film of a strain of another group on the surface: the inside is behind films
        let other = world.reg.strains.iter().position(|s| s.abilities != world.reg.strains[0].abilities).unwrap();
        film(&mut world, other, surface, 25.0);
        let s = measure(&world);
        let r = row(&s, &world, 0);
        assert!((r.by_place[BEHIND_FILMS] - 0.75).abs() < 1e-12, "{r:?}");
        let sum: f64 = r.by_place.iter().enumerate().filter(|(p, _)| *p != BEHIND_FILMS).map(|(_, v)| v).sum();
        assert!((sum - 1.0).abs() < 1e-12);
    }

    #[test]
    fn shares_of_a_group_sum_to_one() {
        let mut world = small_world();
        // some strain carbon in the open water as well
        world.reg.strains[0].pool_c = 1e-6;
        let s = measure(&world);
        assert!(!s.groups.is_empty());
        let mut checked = 0;
        for g in &s.groups {
            if g.mean_depth.is_some() {
                let sum: f64 = g.by_place.iter().enumerate().filter(|(p, _)| *p != BEHIND_FILMS).map(|(_, v)| v).sum();
                assert!((sum - 1.0).abs() < 1e-9, "{}: {sum}", g.group);
                assert!(g.by_place[BEHIND_FILMS] <= g.by_place[ROCK_INSIDE] + 1e-12);
                checked += 1;
            }
            assert!((0.0..=1.0).contains(&g.open_water_share));
        }
        assert!(checked > 0, "at least one group has attached carbon");
    }

    #[test]
    fn a_group_placed_deep_has_a_large_mean_depth() {
        let mut world = bare_world();
        let depths = slot_depths(&world.grid);
        assert!(depths.iter().any(|d| *d >= 5), "the small tank has rock at least 5 cells deep");
        let n_porous = world.grid.n_porous();
        let strain = &mut world.reg.strains[0];
        for (slot, c) in strain.pore_c.iter_mut().enumerate().take(n_porous) {
            *c = if depths[slot] >= 5 { 1e-9 } else { 0.0 };
        }
        let s = measure(&world);
        let r = row(&s, &world, 0);
        assert!(r.mean_depth.unwrap() >= 5.0, "{r:?}");
        assert_eq!(r.open_water_share, 0.0);
        let deep_sand = r.by_place[SAND + 4] + r.by_place[SAND + 5];
        assert!((r.by_place[ROCK_BACK] + deep_sand - 1.0).abs() < 1e-9, "{r:?}");
    }

    #[test]
    fn a_tank_without_strains_gives_an_empty_table() {
        let mut world = small_world();
        world.reg.strains.clear();
        let s = measure(&world);
        assert!(s.groups.is_empty());
        assert!(s.rock_vs_sand.is_empty());
        assert_eq!(s.places.len(), PLACES.len());
        assert_eq!(s.places[BEHIND_FILMS].slots, 0);
        let text = table(&s);
        assert!(text.contains("no strains"), "{text}");
    }

    /// A tank in which every sand place has slots: a solid block of rock on a sand bed three
    /// cells thick.
    fn deep_world() -> World {
        let mut world = small_world();
        let (w, h) = (world.grid.w, world.grid.h);
        let mut kinds = vec![CellKind::Water; w * h];
        for y in 10..h {
            for x in 10..40 {
                kinds[y * w + x] = if y >= h - 3 { CellKind::Sand } else { CellKind::Rock };
            }
        }
        world.grid = Grid::new(w, h, kinds);
        let n = world.grid.n_slots();
        world.pore = reef_core::fields::PoreFields::new(n);
        for strain in &mut world.reg.strains {
            strain.pore_c = vec![0.0; n];
            strain.pool_c = 0.0;
        }
        world
    }

    /// The light, and the row profile with it, as the step computes them for the lamp at noon.
    fn lit_by_noon(world: &mut World) {
        let top = world.equip.lamp_output(12 * 3600, 0);
        world.relight(&top);
    }

    #[test]
    fn oxygen_is_averaged_per_place() {
        let mut world = deep_world();
        let depths = slot_depths(&world.grid);
        let vol = world.volumes();
        let g = &world.grid;
        for slot in 0..g.n_slots() {
            let conc = if g.is_inside(slot) {
                0.5
            } else if g.is_face(slot) {
                0.75
            } else if g.inside_of(slot).is_some() {
                0.25
            } else if depths[slot] >= 10 {
                7.0
            } else {
                depths[slot] as f64
            };
            world.pore.f[Field::O2 as usize][slot] = conc * vol.pore_water_m3[slot];
        }
        let s = measure(&world);
        let sand_depths: Vec<u32> =
            (0..g.n_porous()).filter(|&s| g.inside_of(s).is_none()).map(|s| depths[s]).collect();
        assert!((s.places[ROCK_FACE].mean_o2.unwrap() - 0.75).abs() < 1e-12);
        assert!((s.places[ROCK_BACK].mean_o2.unwrap() - 0.25).abs() < 1e-12);
        assert!((s.places[ROCK_INSIDE].mean_o2.unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(s.places[BEHIND_FILMS].mean_o2, None, "no films, no insides behind them");
        for b in 0..6 {
            let p = &s.places[SAND + b];
            assert!(p.slots > 0, "{} has slots", p.place);
            let in_bin: Vec<f64> = sand_depths
                .iter()
                .filter(|d| bin_of(**d) == b)
                .map(|d| if *d >= 10 { 7.0 } else { *d as f64 })
                .collect();
            assert_eq!(p.slots, in_bin.len());
            let want = in_bin.iter().sum::<f64>() / in_bin.len() as f64;
            assert!((p.mean_o2.unwrap() - want).abs() < 1e-9, "{}: {:?} vs {want}", p.place, p.mean_o2);
        }
    }

    #[test]
    fn lit_share_open_water_share_and_sand_share_are_exact() {
        let mut world = deep_world();
        lit_by_noon(&mut world);
        let lit = lit_slots(&world);
        let g = &world.grid;
        assert_eq!(lit.len(), g.n_slots());
        let rock_surface = |s: usize| g.inside_of(s).is_some();
        let sand = |s: usize| !g.is_inside(s) && !rock_surface(s);
        let lit_slot = (0..g.n_porous()).find(|s| rock_surface(*s) && g.water_faces(*s) == 0).expect("hidden rock");
        assert!(lit[lit_slot], "a rock surface is lit from the front at noon");
        let dark_inside = g.inside_of(lit_slot).unwrap();
        let dark_sand = (0..g.n_porous()).find(|s| sand(*s) && !lit[*s]).expect("a dark sand slot");
        let strain = &mut world.reg.strains[0];
        strain.pore_c[lit_slot] = 1.0;
        strain.pore_c[dark_inside] = 1.0;
        strain.pore_c[dark_sand] = 2.0;
        strain.pool_c = 4.0;
        let name = crate::experiment::group_name(strain.abilities);
        let s = measure(&world);
        let r = s.groups.iter().find(|g| g.group == name).unwrap();
        assert_eq!(r.carbon, 8.0);
        assert_eq!(r.open_water_share, 0.5);
        assert_eq!(r.lit_share, Some(0.25));
        // lit share (1 of 4 attached) and sand share (2 of 4) differ, so a swap would fail
        assert_eq!(s.rock_vs_sand[&name], Some(0.5));
        assert_eq!(r.by_place[ROCK_BACK], 0.25);
        assert_eq!(r.by_place[ROCK_INSIDE], 0.25);
        let depths = slot_depths(g);
        assert_eq!(r.by_place[SAND + bin_of(depths[dark_sand])], 0.5);
        let sand_n = (0..g.n_porous()).filter(|s| sand(*s)).count();
        assert_eq!(s.sand_slot_share, sand_n as f64 / g.n_slots() as f64);
        // light at noon: every rock surface is lit, no inside, sand only where water touches it
        assert_eq!(s.places[ROCK_FACE].lit_share, Some(1.0));
        assert_eq!(s.places[ROCK_BACK].lit_share, Some(1.0));
        assert_eq!(s.places[ROCK_INSIDE].lit_share, Some(0.0));
        assert_eq!(s.places[SAND].lit_share, Some(1.0), "sand touching water is lit at noon in a block tank");
        for b in 1..6 {
            assert_eq!(s.places[SAND + b].lit_share, Some(0.0), "{}", s.places[SAND + b].place);
        }
        assert_eq!(s.second_of_day, 0, "the world is saved at step 0");
        // midnight: the day's programme is off, the moon gives what its phase allows
        let moon = 0.02 * reef_core::light::moon_lit(world.clock.unix_s(0));
        assert_eq!(s.lamp_levels, vec![moon, moon, moon, 0.0, 0.0]);
        assert!(moon > 0.0 && moon < 0.02);
    }

    #[test]
    fn the_saved_moment_is_the_lamps_moment() {
        let mut world = deep_world();
        world.step = 12 * 3600 / 10;
        let s = measure(&world);
        assert_eq!(s.second_of_day, 12 * 3600);
        assert_eq!(s.lamp_levels, vec![1.0; 5]);
        assert!(s.par_surface > 0.0);
        assert!(table(&s).contains("12:00:00"));
    }

    #[test]
    fn the_table_has_a_row_per_place() {
        let mut world = bare_world();
        let surface = world.grid.inside_pairs()[0].0 as usize;
        film(&mut world, 0, surface, 25.0);
        let text = table(&measure(&world));
        for p in PLACES {
            assert!(text.lines().any(|l| l.starts_with(p)), "no row for {p}:\n{text}");
        }
        assert!(text.contains("behind"), "{text}");
    }

    #[test]
    fn groups_are_sorted_by_carbon_largest_first() {
        let mut world = deep_world();
        for (i, strain) in world.reg.strains.iter_mut().enumerate() {
            strain.pool_c = (i as f64 + 1.0) * 1e-3;
        }
        let s = measure(&world);
        assert!(s.groups.len() >= 2);
        assert!(s.groups.windows(2).all(|w| w[0].carbon >= w[1].carbon));
        let first = &s.groups[0];
        let max = world.reg.strains.iter().map(|s| s.total_c()).fold(0.0, f64::max);
        assert_eq!(first.carbon, max);
    }
}
