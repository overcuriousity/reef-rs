//! Where each group of strains lives: by depth into the rock and sand, and by light.
//!
//! Units and weights: concentrations are mol per m3 of pore water, a plain mean over the
//! slots of a bin (every slot counts once, whatever its volume). Shares of a group are shares
//! of its carbon (mol C). Depth is in cells.
//!
//! Light is the light at the saved moment: the world's stored `LightField`, read through
//! `LightField::at_slot`, and a slot counts as lit when any band is above 0 (moonlight
//! counts). By construction of `at_slot` a slot can only be lit if water lies above it
//! (depth 0) or beside or below it (a scattered share), so a slot at depth 1 or more is
//! never lit. A world saved at night therefore has almost nothing lit; the result records the
//! time of day and the lamp so that this can be read off.

use std::collections::{BTreeMap, VecDeque};

use reef_core::World;
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::grid::{CellKind, Grid};

use super::group_name;
use serde::{Deserialize, Serialize};

pub const DEPTH_BINS: [&str; 6] = ["0", "1", "2", "3-4", "5-9", "10+"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bin {
    pub slots: usize,
    /// Share of the bin's slots that are sand.
    pub sand_share: Option<f64>,
    pub mean_o2: Option<f64>,
    pub mean_no3: Option<f64>,
    pub mean_tan: Option<f64>,
    /// Share of the bin's slots that receive any light at the saved moment (a fraction, 0 to 1).
    pub lit_share: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroupRow {
    pub group: String,
    pub carbon: f64,
    pub open_water_share: f64,
    pub by_depth: Vec<f64>,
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
    /// Share of all porous slots that are sand; read `rock_vs_sand` against it.
    pub sand_slot_share: f64,
    pub depth_bins: Vec<String>,
    pub bins: Vec<Bin>,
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
    for slot in 0..n {
        if grid.water_faces(slot) > 0 {
            depth[slot] = 0;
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

fn mean(sum: f64, n: usize) -> Option<f64> {
    (n > 0).then(|| sum / n as f64)
}

/// Whether each slot receives any light at the saved moment (any band above 0).
pub fn lit_slots(world: &World) -> Vec<bool> {
    let grid = &world.grid;
    (0..grid.n_porous()).map(|slot| world.light.at_slot(grid, slot, &world.params).iter().any(|v| *v > 0.0)).collect()
}

pub fn measure(world: &World) -> Strata {
    let grid = &world.grid;
    let n = grid.n_porous();
    let depths = slot_depths(grid);
    let vol = world.volumes();
    let lit = lit_slots(world);
    let is_sand = |slot: usize| {
        let (x, y) = grid.slot_xy(slot);
        grid.kind(x, y) == CellKind::Sand
    };
    let second_of_day = world.clock.second_of_day(world.step);
    let lamp_levels: Vec<f64> = world
        .equip
        .schedule
        .levels(second_of_day)
        .iter()
        .zip(&world.equip.lamp_caps)
        .map(|(level, cap)| level * cap)
        .collect();
    let par_surface = world.equip.lamp_output(second_of_day)[1..].iter().sum::<f64>();

    let mut count = [0usize; DEPTH_BINS.len()];
    let mut lit_count = [0usize; DEPTH_BINS.len()];
    let mut sand_count = [0usize; DEPTH_BINS.len()];
    let mut sums = [[0.0f64; 3]; DEPTH_BINS.len()];
    for slot in 0..n {
        let b = bin_of(depths[slot]);
        count[b] += 1;
        lit_count[b] += lit[slot] as usize;
        sand_count[b] += is_sand(slot) as usize;
        for (i, f) in [Field::O2, Field::No3, Field::Tan].into_iter().enumerate() {
            sums[b][i] += world.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
        }
    }
    let bins = (0..DEPTH_BINS.len())
        .map(|b| Bin {
            slots: count[b],
            sand_share: mean(sand_count[b] as f64, count[b]),
            mean_o2: mean(sums[b][0], count[b]),
            mean_no3: mean(sums[b][1], count[b]),
            mean_tan: mean(sums[b][2], count[b]),
            lit_share: mean(lit_count[b] as f64, count[b]),
        })
        .collect();

    #[derive(Default)]
    struct Acc {
        carbon: f64,
        pool: f64,
        by_bin: [f64; DEPTH_BINS.len()],
        depth_c: f64,
        lit_c: f64,
        sand_c: f64,
    }
    let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
    for strain in &world.reg.strains {
        let a = acc.entry(group_name(strain.abilities)).or_default();
        a.carbon += strain.total_c();
        a.pool += strain.pool_c;
        // porous slots only: carbon in rock insides counts in `carbon`, not in the depth table
        for (slot, c) in strain.pore_c[..n].iter().enumerate() {
            if *c == 0.0 {
                continue;
            }
            a.by_bin[bin_of(depths[slot])] += c;
            a.depth_c += c * depths[slot] as f64;
            if lit[slot] {
                a.lit_c += c;
            }
            if is_sand(slot) {
                a.sand_c += c;
            }
        }
    }
    let mut groups = Vec::new();
    let mut rock_vs_sand = BTreeMap::new();
    for (group, a) in acc.into_iter().filter(|(_, a)| a.carbon > 0.0) {
        let attached: f64 = a.by_bin.iter().sum();
        let share = |v: f64| (attached > 0.0).then(|| v / attached);
        rock_vs_sand.insert(group.clone(), share(a.sand_c));
        groups.push(GroupRow {
            group,
            carbon: a.carbon,
            open_water_share: a.pool / a.carbon,
            by_depth: a.by_bin.iter().map(|c| if attached > 0.0 { c / attached } else { 0.0 }).collect(),
            mean_depth: share(a.depth_c),
            lit_share: share(a.lit_c),
        });
    }
    groups.sort_by(|a, b| b.carbon.total_cmp(&a.carbon).then_with(|| a.group.cmp(&b.group)));
    Strata {
        step: world.step,
        tank_day: world.step as f64 / STEPS_PER_DAY as f64,
        second_of_day,
        lamp_levels,
        par_surface,
        sand_slot_share: sand_count.iter().sum::<usize>() as f64 / n.max(1) as f64,
        depth_bins: DEPTH_BINS.iter().map(|b| b.to_string()).collect(),
        bins,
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

/// The terminal table: the water in each depth bin, then one row per group.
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
    out += &format!("sand is {} of all slots\n\n", pct(Some(s.sand_slot_share)));
    out += "pore water, plain mean per slot, mol/m3 (lit = share of the bin's slots with any light; a slot at depth 1 or more can never be lit):\ndepth   slots   sand      O2     NO3      TAN   lit\n";
    for (name, b) in s.depth_bins.iter().zip(&s.bins) {
        out += &format!(
            "{name:<7} {:>5}  {:>4}  {:>6}  {:>6}  {:>7}  {:>4}\n",
            b.slots,
            pct(b.sand_share),
            num(b.mean_o2, 4),
            num(b.mean_no3, 4),
            num(b.mean_tan, 5),
            pct(b.lit_share)
        );
    }
    out.push('\n');
    if s.groups.is_empty() {
        out += "no strains in this tank\n";
        return out;
    }
    out += "share of attached carbon by depth bin; water = share of the group's carbon in open water\n";
    out += &format!("{:<34} {:>9} {:>5} ", "group", "mol C", "water");
    for name in &s.depth_bins {
        out += &format!(" {name:>5}");
    }
    out += "  mean depth   lit  sand\n";
    for g in &s.groups {
        out += &format!("{:<34} {:>9.3e} {:>5} ", g.group, g.carbon, pct(Some(g.open_water_share)));
        for share in &g.by_depth {
            out += &format!(" {:>5}", pct(Some(*share)));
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
        let cfg = WorldConfig { length_cells: 150, depth_m: 0.3, seed: 7 };
        World::create(cfg, Params::default_params(), 0).unwrap()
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
                let sum: f64 = g.by_depth.iter().sum();
                assert!((sum - 1.0).abs() < 1e-9, "{}: {sum}", g.group);
                checked += 1;
            }
            assert!((0.0..=1.0).contains(&g.open_water_share));
        }
        assert!(checked > 0, "at least one group has attached carbon");
    }

    #[test]
    fn a_group_placed_deep_has_a_large_mean_depth() {
        let mut world = small_world();
        let depths = slot_depths(&world.grid);
        assert!(depths.iter().any(|d| *d >= 5), "the small tank has rock at least 5 cells deep");
        let strain = &mut world.reg.strains[0];
        strain.pool_c = 0.0;
        for (slot, c) in strain.pore_c.iter_mut().enumerate().take(depths.len()) {
            *c = if depths[slot] >= 5 { 1e-9 } else { 0.0 };
        }
        let name = crate::experiment::group_name(strain.abilities);
        let s = measure(&world);
        let row = s.groups.iter().find(|g| g.group == name).unwrap();
        assert!(row.mean_depth.unwrap() >= 5.0, "{row:?}");
        assert!((row.by_depth[4] + row.by_depth[5] - 1.0).abs() < 1e-9);
        assert_eq!(row.open_water_share, 0.0);
    }

    #[test]
    fn biomass_in_a_rock_inside_is_left_out_of_the_depth_table() {
        let mut world = small_world();
        let (surface, inside) = world.grid.inside_pairs()[0];
        let strain = &mut world.reg.strains[0];
        strain.pool_c = 0.0;
        strain.pore_c.iter_mut().for_each(|c| *c = 0.0);
        strain.pore_c[surface as usize] = 1e-9;
        strain.pore_c[inside as usize] = 3e-9;
        let name = crate::experiment::group_name(strain.abilities);
        let s = measure(&world);
        let row = s.groups.iter().find(|g| g.group == name).unwrap();
        assert!((row.carbon - 4e-9).abs() < 1e-21, "{row:?}");
        assert!((row.by_depth.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{row:?}");
        assert_eq!(row.mean_depth, Some(slot_depths(&world.grid)[surface as usize] as f64));
    }

    #[test]
    fn a_tank_without_strains_gives_an_empty_table() {
        let mut world = small_world();
        world.reg.strains.clear();
        let s = measure(&world);
        assert!(s.groups.is_empty());
        assert!(s.rock_vs_sand.is_empty());
        assert_eq!(s.bins.len(), DEPTH_BINS.len());
        let text = table(&s);
        assert!(text.contains("no strains"), "{text}");
    }

    /// A tank in which every depth bin has slots: a solid block of rock 30 cells deep.
    fn deep_world() -> World {
        let mut world = small_world();
        let (w, h) = (world.grid.w, world.grid.h);
        let mut kinds = vec![CellKind::Water; w * h];
        for y in 10..h {
            for x in 20..80 {
                kinds[y * w + x] = if y >= h - 3 { CellKind::Sand } else { CellKind::Rock };
            }
        }
        world.grid = Grid::new(w, h, kinds);
        let n = world.grid.n_porous();
        world.pore = reef_core::fields::PoreFields::new(n);
        for strain in &mut world.reg.strains {
            strain.pore_c = vec![0.0; n];
            strain.pool_c = 0.0;
        }
        world
    }

    fn lit_by_noon(world: &mut World) {
        let top = world.equip.lamp_output(12 * 3600);
        world.light = reef_core::light::compute_light(&world.grid, &top, &world.conc_pool(), &world.params);
    }

    #[test]
    fn oxygen_is_averaged_per_bin() {
        let mut world = deep_world();
        let depths = slot_depths(&world.grid);
        let vol = world.volumes();
        for slot in 0..world.grid.n_porous() {
            let conc = if depths[slot] >= 10 { 7.0 } else { depths[slot] as f64 };
            world.pore.f[Field::O2 as usize][slot] = conc * vol.pore_water_m3[slot];
        }
        let s = measure(&world);
        for b in 0..DEPTH_BINS.len() {
            assert!(s.bins[b].slots > 0, "bin {b} has slots");
            let got = s.bins[b].mean_o2.unwrap();
            let want = match b {
                // depths 3 and 4 hold equal numbers of slots in a block: the mean is of 3 and 4
                3 => {
                    let in_bin: Vec<f64> = depths.iter().filter(|d| bin_of(**d) == 3).map(|d| *d as f64).collect();
                    in_bin.iter().sum::<f64>() / in_bin.len() as f64
                }
                4 => {
                    let in_bin: Vec<f64> = depths.iter().filter(|d| bin_of(**d) == 4).map(|d| *d as f64).collect();
                    in_bin.iter().sum::<f64>() / in_bin.len() as f64
                }
                5 => 7.0,
                _ => b as f64,
            };
            assert!((got - want).abs() < 1e-9, "bin {b}: {got} vs {want}");
        }
        assert_eq!(s.bins.iter().map(|b| b.slots).sum::<usize>(), world.grid.n_porous());
    }

    #[test]
    fn lit_share_open_water_share_and_sand_share_are_exact() {
        let mut world = deep_world();
        lit_by_noon(&mut world);
        let lit = lit_slots(&world);
        let depths = slot_depths(&world.grid);
        let sand = |slot: usize| {
            let (x, y) = world.grid.slot_xy(slot);
            world.grid.kind(x, y) == CellKind::Sand
        };
        let lit_slot = (0..lit.len()).find(|s| lit[*s] && !sand(*s)).expect("a lit rock slot");
        let dark_rock = (0..lit.len()).find(|s| !lit[*s] && !sand(*s) && depths[*s] >= 3).expect("a dark rock slot");
        let dark_sand = (0..lit.len()).find(|s| !lit[*s] && sand(*s)).expect("a dark sand slot");
        let strain = &mut world.reg.strains[0];
        strain.pore_c[lit_slot] = 1.0;
        strain.pore_c[dark_rock] = 1.0;
        strain.pore_c[dark_sand] = 2.0;
        strain.pool_c = 4.0;
        let name = crate::experiment::group_name(strain.abilities);
        let s = measure(&world);
        let row = s.groups.iter().find(|g| g.group == name).unwrap();
        assert_eq!(row.carbon, 8.0);
        assert_eq!(row.open_water_share, 0.5);
        assert_eq!(row.lit_share, Some(0.25));
        // lit share (1 of 4 attached) and sand share (2 of 4) differ, so a swap would fail
        assert_eq!(s.rock_vs_sand[&name], Some(0.5));
        assert_eq!(
            row.by_depth[bin_of(depths[dark_rock])],
            0.25 + if bin_of(depths[dark_sand]) == bin_of(depths[dark_rock]) { 0.5 } else { 0.0 }
        );
        let sand_n = (0..lit.len()).filter(|s| sand(*s)).count();
        assert_eq!(s.sand_slot_share, sand_n as f64 / lit.len() as f64);
        // light at noon: slots at depth 1 or more are never lit
        for b in 1..DEPTH_BINS.len() {
            assert_eq!(s.bins[b].lit_share, Some(0.0), "bin {b}");
        }
        assert_eq!(s.bins[0].lit_share, Some(1.0), "every slot touching water is lit at noon in a block tank");
        assert_eq!(s.second_of_day, 0, "the world is saved at step 0");
        assert_eq!(s.lamp_levels, vec![0.0; 4]);
    }

    #[test]
    fn the_saved_moment_is_the_lamps_moment() {
        let mut world = deep_world();
        world.step = 12 * 3600 / 10;
        let s = measure(&world);
        assert_eq!(s.second_of_day, 12 * 3600);
        assert_eq!(s.lamp_levels, vec![1.0; 4]);
        assert!(s.par_surface > 0.0);
        assert!(table(&s).contains("12:00:00"));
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
