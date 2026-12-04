//! Where each group of strains lives: by depth into the rock and sand, and by light.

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
    pub mean_o2: Option<f64>,
    pub mean_no3: Option<f64>,
    pub mean_tan: Option<f64>,
    pub lit_share: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroupRow {
    pub group: String,
    pub carbon: f64,
    pub open_water_share: f64,
    pub by_depth: Vec<f64>,
    pub mean_depth: Option<f64>,
    pub lit_share: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Strata {
    pub step: u64,
    pub tank_day: f64,
    pub depth_bins: Vec<String>,
    pub bins: Vec<Bin>,
    pub groups: Vec<GroupRow>,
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

pub fn measure(world: &World) -> Strata {
    let grid = &world.grid;
    let n = grid.n_porous();
    let depths = slot_depths(grid);
    let vol = world.volumes();
    let lit: Vec<bool> =
        (0..n).map(|slot| world.light.at_slot(grid, slot, &world.params).iter().any(|v| *v > 0.0)).collect();

    let mut count = [0usize; DEPTH_BINS.len()];
    let mut lit_count = [0usize; DEPTH_BINS.len()];
    let mut sums = [[0.0f64; 3]; DEPTH_BINS.len()];
    for slot in 0..n {
        let b = bin_of(depths[slot]);
        count[b] += 1;
        lit_count[b] += lit[slot] as usize;
        for (i, f) in [Field::O2, Field::No3, Field::Tan].into_iter().enumerate() {
            sums[b][i] += world.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
        }
    }
    let bins = (0..DEPTH_BINS.len())
        .map(|b| Bin {
            slots: count[b],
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
        for (slot, c) in strain.pore_c.iter().enumerate() {
            if *c == 0.0 {
                continue;
            }
            a.by_bin[bin_of(depths[slot])] += c;
            a.depth_c += c * depths[slot] as f64;
            if lit[slot] {
                a.lit_c += c;
            }
            let (x, y) = grid.slot_xy(slot);
            if grid.kind(x, y) == CellKind::Sand {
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
    let mut out = format!("tank day {:.2} (step {})\n\n", s.tank_day, s.step);
    out += "pore water, mean mol/m3:\ndepth   slots      O2     NO3      TAN   lit\n";
    for (name, b) in s.depth_bins.iter().zip(&s.bins) {
        out += &format!(
            "{name:<7} {:>5}  {:>6}  {:>6}  {:>7}  {:>4}\n",
            b.slots,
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
        for g in &s.groups {
            if g.mean_depth.is_some() {
                let sum: f64 = g.by_depth.iter().sum();
                assert!((sum - 1.0).abs() < 1e-9, "{}: {sum}", g.group);
            }
            assert!((0.0..=1.0).contains(&g.open_water_share));
        }
    }

    #[test]
    fn a_group_placed_deep_has_a_large_mean_depth() {
        let mut world = small_world();
        let depths = slot_depths(&world.grid);
        assert!(depths.iter().any(|d| *d >= 5), "the small tank has rock at least 5 cells deep");
        let strain = &mut world.reg.strains[0];
        strain.pool_c = 0.0;
        for (slot, c) in strain.pore_c.iter_mut().enumerate() {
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

    #[test]
    fn oxygen_is_averaged_per_bin() {
        let mut world = small_world();
        let depths = slot_depths(&world.grid);
        let vol = world.volumes();
        for slot in 0..world.grid.n_porous() {
            let conc = if depths[slot] >= 10 { 7.0 } else { depths[slot] as f64 };
            world.pore.f[Field::O2 as usize][slot] = conc * vol.pore_water_m3[slot];
        }
        let s = measure(&world);
        for (b, expect) in [(0usize, 0.0), (1, 1.0), (2, 2.0)] {
            assert!((s.bins[b].mean_o2.unwrap() - expect).abs() < 1e-9, "bin {b}");
        }
        if s.bins[5].slots > 0 {
            assert!((s.bins[5].mean_o2.unwrap() - 7.0).abs() < 1e-9);
        }
        assert_eq!(s.bins.iter().map(|b| b.slots).sum::<usize>(), world.grid.n_porous());
    }
}
