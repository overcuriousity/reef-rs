//! Plumes: the water that has passed a coral, laid over the tank's mixed water.
//!
//! The open water is one mixed pool, and everything taken up or given off is booked against
//! it. Water that has just passed a coral still holds more of what the coral gave off and less
//! of what it took up; a plume is that difference, per substance and place, in mol/m³ over the
//! pool's value. It is worked out once at the end of a tank day in which living corals exist,
//! from what each colony exchanged with the water on average over that day, and holds for the
//! next day. The hatchery's side worlds do without it.
//!
//! How a colony's footprint is found: tracer points are released at the colony's cells and
//! followed through the aquarium's fixed current, with a small random spreading
//! (`plume.spread_m2_s`), until they have travelled one tank length or left through the
//! overflow. The time the points spend in a cell, over the cell's volume, is the excess
//! concentration there that a release of 1 mol/s gives. The footprints, weighted by what each
//! colony exchanged, are added up. The points' random numbers follow from the seed, the
//! colony's id and the point's number alone, and colonies are added in a fixed order, so the
//! result is the same on every run and thread count.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::config::{CELL_M, FRONT_SHARE, Layer, ROCK_SHARE};
use crate::current::{BACK_SLABS, Current, FRONT_SLABS, ROCK_SLABS, is_solid, slab_of};
use crate::fields::{Field, N_FIELDS};
use crate::grid::Grid;
use crate::rng::hash64;

/// The dissolved fields a plume carries, as indices into the pool's fields: everything
/// dissolved a coral exchanges with the water.
pub const PLUME_FIELDS: &[usize] = &[
    Field::O2 as usize,
    Field::Dic as usize,
    Field::Alk as usize,
    Field::Ca as usize,
    Field::Tan as usize,
    Field::No3 as usize,
    Field::Po4 as usize,
    Field::DomLC as usize,
    Field::DomLN as usize,
    Field::DomLP as usize,
];
/// How many fields a plume carries.
pub const N_PLUME: usize = PLUME_FIELDS.len();

/// The bands a plume is kept for: the rock layer's slabs (0) and the front layer's (1). The
/// back layer holds nothing that meets it.
const BANDS: usize = 2;

/// Tracer points released per colony. Source: assumption (enough for a smooth footprint
/// within the time allowed for 50 colonies).
const POINTS: u64 = 128;
/// The longest step of a point, s; a point never moves more than half a cell with the current
/// in one step.
const DT_MAX_S: f64 = 0.5;
/// A point in nearly still water is followed for at most the time it takes to cross the tank
/// at this speed, m/s. Source: assumption (a tenth of the wavemaker's mean speed).
const SLOWEST_M_S: f64 = 0.01;
const SALT: u64 = 0x9_1D3E_0001;

/// The position of a field in `PLUME_FIELDS`, if a plume carries it.
pub fn plume_index(field: usize) -> Option<usize> {
    PLUME_FIELDS.iter().position(|f| *f == field)
}

/// A colony's own share of the plume, at the cells it held when the plume was worked out and
/// their four neighbours: what it subtracts from the plume where it meets the water itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Own {
    pub colony: u32,
    /// (band cell, share per plume field), by band cell; a band cell is `(band * h + y) * w + x`.
    pub cells: Vec<(u32, [f32; N_PLUME])>,
}

/// The plumes of all colonies, mol/m³ over the pool's value. Empty when there is none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Plume {
    pub w: usize,
    pub h: usize,
    /// Per band (0 rock, 1 front), environment cell and plume field:
    /// `((band * h + y) * w + x) * N_PLUME + k`. Empty when there is no plume.
    pub diff: Vec<f32>,
    /// Each colony's own share, by colony id.
    pub own: Vec<Own>,
}

/// What each living, attached colony gave to the water (+) or took (−) per second, mean over
/// the day, per plume field (in the order of `PLUME_FIELDS`).
#[derive(Clone, Debug, PartialEq)]
pub struct Exchange {
    pub colony: u32,
    pub per_s: Vec<f64>,
}

/// Where a colony stands: its layer and the distinct environment cells it fills.
#[derive(Clone, Debug, PartialEq)]
pub struct ColonyPlace {
    pub colony: u32,
    pub layer: Layer,
    pub cells: Vec<(usize, usize)>,
}

/// What the tracers need of the tank besides the current: what is solid, how deep the tank
/// is, where the overflow takes water out (environment cell, in the back layer), and the
/// spreading.
pub struct Geometry<'a> {
    pub rock: &'a Grid,
    pub front: &'a Grid,
    pub depth_m: f64,
    pub overflow: Option<(usize, usize)>,
    /// The random spreading of the points, m²/s (`plume.spread_m2_s`).
    pub spread_m2_s: f64,
}

/// What each colony has exchanged with the water so far in the day: mol per plume field, by
/// colony id, and the seconds of the coral steps counted. Saved, so that a tank read from a
/// file ends its day as an unbroken run does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct PlumeDay {
    pub secs: f64,
    pub sums: Vec<(u32, [f64; N_PLUME])>,
}

impl PlumeDay {
    /// Adds what colony `colony` gave to the water (`d_pool`, mol, by pool field).
    pub fn add(&mut self, colony: u32, d_pool: &[f64; N_FIELDS]) {
        let at = match self.sums.binary_search_by_key(&colony, |(id, _)| *id) {
            Ok(i) => i,
            Err(i) => {
                self.sums.insert(i, (colony, [0.0; N_PLUME]));
                i
            }
        };
        for (k, f) in PLUME_FIELDS.iter().enumerate() {
            self.sums[at].1[k] += d_pool[*f];
        }
    }

    /// The day's mean exchange per second of every colony in `colonies`, in that order; a
    /// colony that exchanged nothing today is left out.
    pub fn exchanges(&self, colonies: &[u32]) -> Vec<Exchange> {
        if self.secs <= 0.0 {
            return Vec::new();
        }
        colonies
            .iter()
            .filter_map(|id| {
                let i = self.sums.binary_search_by_key(id, |(c, _)| *c).ok()?;
                Some(Exchange { colony: *id, per_s: self.sums[i].1.iter().map(|v| v / self.secs).collect() })
            })
            .collect()
    }

    pub fn is_finite(&self) -> bool {
        self.secs.is_finite() && self.sums.iter().all(|(_, v)| v.iter().all(|x| x.is_finite()))
    }
}

impl Plume {
    pub fn is_empty(&self) -> bool {
        self.diff.is_empty()
    }

    fn band_cell(&self, layer: Layer, x: usize, y: usize) -> usize {
        let band = match layer {
            Layer::Rock => 0,
            Layer::Front => 1,
        };
        (band * self.h + y) * self.w + x
    }

    /// The plume of all colonies of pool field `field` at environment cell (x, y) of a layer,
    /// mol/m³; 0 for a field a plume does not carry, and where there is no plume.
    pub fn at(&self, layer: Layer, x: usize, y: usize, field: usize) -> f64 {
        match plume_index(field) {
            Some(k) if !self.is_empty() => self.diff[self.band_cell(layer, x, y) * N_PLUME + k] as f64,
            _ => 0.0,
        }
    }

    /// The plume at environment cell (x, y) of a layer per plume field, without the share of
    /// colony `except` (none for `None`).
    pub fn excess(&self, layer: Layer, x: usize, y: usize, except: Option<u32>) -> [f64; N_PLUME] {
        if self.is_empty() {
            return [0.0; N_PLUME];
        }
        let cell = self.band_cell(layer, x, y);
        let mut out: [f64; N_PLUME] = std::array::from_fn(|k| self.diff[cell * N_PLUME + k] as f64);
        if let Some(id) = except
            && let Ok(o) = self.own.binary_search_by_key(&id, |o| o.colony)
            && let Ok(c) = self.own[o].cells.binary_search_by_key(&(cell as u32), |(c, _)| *c)
        {
            let share = &self.own[o].cells[c].1;
            for k in 0..N_PLUME {
                out[k] -= share[k] as f64;
            }
        }
        out
    }

    /// Whether the plume fits a tank `w` x `h` and holds only finite numbers.
    pub fn fits(&self, w: usize, h: usize) -> bool {
        if self.is_empty() {
            return self.own.is_empty();
        }
        let cells = BANDS * w * h;
        self.w == w
            && self.h == h
            && self.diff.len() == cells * N_PLUME
            && self.diff.iter().all(|v| v.is_finite())
            && self
                .own
                .iter()
                .all(|o| o.cells.iter().all(|(c, v)| (*c as usize) < cells && v.iter().all(|x| x.is_finite())))
    }
}

/// Adds `excess` (per plume field) to the concentrations `conc` (per pool field), never below 0.
pub fn over_pool(conc: &[f64; N_FIELDS], excess: &[f64; N_PLUME]) -> [f64; N_FIELDS] {
    let mut out = *conc;
    for (k, f) in PLUME_FIELDS.iter().enumerate() {
        out[*f] = (conc[*f] + excess[k]).max(0.0);
    }
    out
}

#[cfg(test)]
thread_local! {
    /// How often `compute_plume` ran on this thread: tests show where it does not.
    pub(crate) static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The plumes of the colonies `colonies` from what they exchanged (`exchange`, matched by
/// colony id; a colony without an exchange, or an exchange without a place, adds nothing).
pub fn compute_plume(
    current: &Current,
    world_geometry: &Geometry,
    colonies: &[ColonyPlace],
    exchange: &[Exchange],
    seed: u64,
) -> Plume {
    #[cfg(test)]
    CALLS.with(|c| c.set(c.get() + 1));
    let (w, h) = (current.w, current.h);
    let cells = BANDS * w * h;
    let pairs: Vec<(&ColonyPlace, &Exchange)> = colonies
        .iter()
        .filter_map(|p| exchange.iter().find(|e| e.colony == p.colony && e.per_s.len() == N_PLUME).map(|e| (p, e)))
        .filter(|(p, _)| !p.cells.is_empty())
        .collect();
    let footprints: Vec<Vec<f64>> =
        pairs.par_iter().map(|(place, _)| footprint(current, world_geometry, place, seed)).collect();
    let mut diff = vec![0.0f64; cells * N_PLUME];
    let mut own = Vec::with_capacity(pairs.len());
    for ((place, ex), fp) in pairs.iter().zip(&footprints) {
        for (cell, share) in fp.iter().enumerate() {
            if *share != 0.0 {
                for k in 0..N_PLUME {
                    diff[cell * N_PLUME + k] += share * ex.per_s[k];
                }
            }
        }
        // its own share where it may meet the water: its cells and their four neighbours
        let band = if place.layer == Layer::Rock { 0 } else { 1 };
        let mut near: Vec<u32> = Vec::new();
        for &(x, y) in &place.cells {
            let around = [(0i64, 0i64), (1, 0), (-1, 0), (0, 1), (0, -1)];
            for (dx, dy) in around {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    near.push(((band * h + ny as usize) * w + nx as usize) as u32);
                }
            }
        }
        near.sort_unstable();
        near.dedup();
        own.push(Own {
            colony: place.colony,
            cells: near
                .into_iter()
                .map(|c| (c, std::array::from_fn(|k| (fp[c as usize] * ex.per_s[k]) as f32)))
                .collect(),
        });
    }
    own.sort_by_key(|o| o.colony);
    Plume { w, h, diff: diff.into_iter().map(|v| v as f32).collect(), own }
}

/// A small stream of random numbers for one point, from its seed.
struct Stream(u64);

impl Stream {
    /// SplitMix64.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform with mean 0 and variance 1.
    fn spread(&mut self) -> f64 {
        (2.0 * self.unit() - 1.0) * 3f64.sqrt()
    }
}

/// The footprint of a colony: per band cell, the excess concentration (mol/m³) a release of
/// 1 mol/s at its cells gives there.
fn footprint(current: &Current, g: &Geometry, place: &ColonyPlace, seed: u64) -> Vec<f64> {
    let (w, h) = (current.w, current.h);
    let mut time = vec![0.0f64; BANDS * w * h];
    let length_m = w as f64 * CELL_M;
    let longest_s = length_m / SLOWEST_M_S;
    let (d0, d1) = match place.layer {
        Layer::Front => (0.0, FRONT_SHARE),
        Layer::Rock => (FRONT_SHARE, FRONT_SHARE + ROCK_SHARE),
    };
    let open = |x: f64, y: f64, d: f64| {
        (0.0..w as f64).contains(&x)
            && (0.0..h as f64).contains(&y)
            && (0.0..1.0).contains(&d)
            && !is_solid(g.rock, g.front, slab_of(d as f32), x as usize, y as usize)
    };
    for point in 0..POINTS {
        let mut rng = Stream(hash64(seed ^ SALT, place.colony as u64, point, 0));
        let (cx, cy) = place.cells[point as usize % place.cells.len()];
        let mut x = cx as f64 + rng.unit();
        let mut y = cy as f64 + rng.unit();
        let mut d = d0 + (d1 - d0) * rng.unit();
        let (mut travelled, mut t) = (0.0, 0.0);
        while travelled < length_m && t < longest_s {
            let v = current.at_point(x as f32, y as f32, d as f32);
            let speed = ((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) as f64).sqrt();
            let dt = if speed > 0.0 { (0.5 * CELL_M / speed).min(DT_MAX_S) } else { DT_MAX_S };
            // the time spent where the point is
            let slab = slab_of(d as f32);
            let band = if ROCK_SLABS.contains(&slab) {
                Some(0)
            } else if FRONT_SLABS.contains(&slab) {
                Some(1)
            } else {
                None
            };
            if let Some(b) = band {
                time[(b * h + y as usize) * w + x as usize] += dt;
            }
            if let Some((ox, oy)) = g.overflow
                && BACK_SLABS.contains(&slab)
                && (x - (ox as f64 + 0.5)).abs() <= 1.0
                && (y - (oy as f64 + 0.5)).abs() <= 1.0
            {
                break;
            }
            let sigma = (2.0 * g.spread_m2_s * dt).sqrt();
            let dx = (v[0] as f64 * dt + sigma * rng.spread()) / CELL_M;
            let dy = (v[1] as f64 * dt + sigma * rng.spread()) / CELL_M;
            let dd = (v[2] as f64 * dt + sigma * rng.spread()) / g.depth_m;
            if open(x + dx, y + dy, d + dd) {
                (x, y, d) = (x + dx, y + dy, d + dd);
            } else {
                if open(x + dx, y, d) {
                    x += dx;
                }
                if open(x, y + dy, d) {
                    y += dy;
                }
                if open(x, y, d + dd) {
                    d += dd;
                }
            }
            travelled += speed * dt;
            t += dt;
        }
    }
    // each point carries 1/POINTS of the release; the excess is time over volume
    let volume = |band: usize| CELL_M * CELL_M * g.depth_m * if band == 0 { ROCK_SHARE } else { FRONT_SHARE };
    let per = 1.0 / POINTS as f64;
    for (cell, t) in time.iter_mut().enumerate() {
        *t *= per / volume(cell / (w * h));
    }
    time
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::current::SLABS;
    use crate::grid::CellKind;

    const W: usize = 40;
    const H: usize = 20;

    fn water() -> Grid {
        Grid::new(W, H, vec![CellKind::Water; W * H])
    }

    /// Water moving along +x at `u` m/s everywhere.
    fn along_x(u: f32) -> Current {
        Current { w: W, h: H, v: vec![[u, 0.0, 0.0]; SLABS * W * H], nu_t: vec![0.0; SLABS * W * H] }
    }

    fn geometry<'a>(rock: &'a Grid, front: &'a Grid) -> Geometry<'a> {
        Geometry { rock, front, depth_m: 0.3, overflow: None, spread_m2_s: 1e-4 }
    }

    fn colony(id: u32, x: usize, y: usize) -> ColonyPlace {
        ColonyPlace { colony: id, layer: Layer::Rock, cells: vec![(x, y), (x, y + 1)] }
    }

    /// A colony that gives off oxygen at `o2` mol/s and takes up phosphate at `po4` mol/s.
    fn giving(id: u32, o2: f64, po4: f64) -> Exchange {
        let mut per_s = vec![0.0; N_PLUME];
        per_s[plume_index(Field::O2 as usize).unwrap()] = o2;
        per_s[plume_index(Field::Po4 as usize).unwrap()] = -po4;
        Exchange { colony: id, per_s }
    }

    fn o2() -> usize {
        Field::O2 as usize
    }

    #[test]
    fn water_downstream_of_a_coral_differs_from_water_upstream() {
        let g = water();
        let p = compute_plume(&along_x(0.05), &geometry(&g, &g), &[colony(1, 10, 10)], &[giving(1, 1e-7, 0.0)], 1);
        let down = p.at(Layer::Rock, 16, 10, o2());
        let up = p.at(Layer::Rock, 4, 10, o2());
        let side = p.at(Layer::Rock, 16, 1, o2());
        assert!(down > 0.0, "downstream {down}");
        assert!(up.abs() < down * 1e-3, "upstream {up} vs {down}");
        assert!(side.abs() < down * 1e-3, "far to the side {side} vs {down}");
        // the front layer's water is not where this colony stands and lies upstream of nothing
        assert!(p.at(Layer::Front, 4, 10, o2()).abs() < down * 1e-3);
    }

    #[test]
    fn the_plume_scales_with_what_the_coral_gave() {
        let g = water();
        let c = [colony(1, 10, 10)];
        let one = compute_plume(&along_x(0.05), &geometry(&g, &g), &c, &[giving(1, 1e-7, 2e-9)], 1);
        let two = compute_plume(&along_x(0.05), &geometry(&g, &g), &c, &[giving(1, 2e-7, 4e-9)], 1);
        for (a, b) in one.diff.iter().zip(&two.diff) {
            assert!((2.0 * a - b).abs() <= 1e-6 * b.abs().max(1e-30), "{a} {b}");
        }
        assert!(one.diff.iter().any(|v| *v != 0.0));
    }

    #[test]
    fn a_colony_does_not_meet_its_own_plume() {
        let g = water();
        let places = [colony(1, 10, 10), colony(2, 14, 10)];
        let p = compute_plume(&along_x(0.05), &geometry(&g, &g), &places, &[giving(1, 1e-7, 0.0)], 1);
        let k = plume_index(o2()).unwrap();
        for (x, y) in [(10, 10), (10, 11)] {
            assert!(p.at(Layer::Rock, x, y, o2()) > 0.0, "the plume starts at the colony");
            assert_eq!(p.excess(Layer::Rock, x, y, Some(1))[k], 0.0, "colony 1 at its own cell ({x}, {y})");
            // another colony at the same place would meet it
            assert!(p.excess(Layer::Rock, x, y, Some(2))[k] > 0.0);
        }
        // colony 2 downstream meets colony 1's plume
        assert!(p.excess(Layer::Rock, 14, 10, Some(2))[k] > 0.0);
    }

    #[test]
    fn it_never_makes_a_concentration_negative() {
        let g = water();
        let p = compute_plume(&along_x(0.05), &geometry(&g, &g), &[colony(1, 10, 10)], &[giving(1, 0.0, 1.0)], 1);
        let po4 = Field::Po4 as usize;
        assert!(p.at(Layer::Rock, 12, 10, po4) < -1.0, "a strong uptake");
        let mut pool = [1e-3; N_FIELDS];
        pool[po4] = 1e-4;
        let met = over_pool(&pool, &p.excess(Layer::Rock, 12, 10, None));
        assert_eq!(met[po4], 0.0);
        assert!(met.iter().all(|c| *c >= 0.0));
    }

    #[test]
    fn it_is_the_same_every_time() {
        let g = water();
        let places = [colony(1, 10, 10), colony(2, 20, 5)];
        let ex = [giving(1, 1e-7, 1e-9), giving(2, 3e-7, 0.0)];
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| compute_plume(&along_x(0.05), &geometry(&g, &g), &places, &ex, 7))
        };
        let a = run(1);
        assert_eq!(a, run(4));
        assert_eq!(a, run(1));
        assert_ne!(a, compute_plume(&along_x(0.05), &geometry(&g, &g), &places, &ex, 8), "the seed matters");
    }

    #[test]
    fn points_leave_through_the_overflow() {
        let g = water();
        let mut geo = geometry(&g, &g);
        // water running to the back layer and back again, the overflow right behind the colony
        let mut current = Current { w: W, h: H, v: vec![[0.0, 0.0, 0.05]; SLABS * W * H], nu_t: vec![0.0; SLABS * W * H] };
        for v in &mut current.v[BACK_SLABS.start * W * H..] {
            *v = [0.0, 0.0, -0.05];
        }
        let open = compute_plume(&current, &geo, &[colony(1, 10, 10)], &[giving(1, 1e-7, 0.0)], 1);
        geo.overflow = Some((10, 10));
        let out = compute_plume(&current, &geo, &[colony(1, 10, 10)], &[giving(1, 1e-7, 0.0)], 1);
        let sum = |p: &Plume| p.diff.iter().map(|v| *v as f64).sum::<f64>();
        assert!(sum(&out) < sum(&open), "{} vs {}", sum(&out), sum(&open));
    }

    #[test]
    fn the_day_sums_give_the_mean_per_second() {
        let mut day = PlumeDay::default();
        let mut d = [0.0; N_FIELDS];
        d[Field::O2 as usize] = 6.0;
        d[Field::Mg as usize] = 5.0; // not a plume field
        day.add(3, &d);
        day.add(1, &d);
        day.add(3, &d);
        day.secs = 2.0;
        let ex = day.exchanges(&[3, 1, 9]);
        assert_eq!(ex.len(), 2);
        assert_eq!((ex[0].colony, ex[0].per_s[0]), (3, 6.0));
        assert_eq!((ex[1].colony, ex[1].per_s[0]), (1, 3.0));
        assert!(PlumeDay::default().exchanges(&[1]).is_empty());
    }

    /// The cost of the reference tank's plumes with 50 colonies spread over its rock:
    /// `cargo test -p reef-core --release long_plume_of_the_reference_tank_is_timed -- --ignored --nocapture`.
    /// Must print under 1,000 ms (spec 4.5).
    #[test]
    #[ignore]
    fn long_plume_of_the_reference_tank_is_timed() {
        let cfg = crate::config::WorldConfig::reference(7);
        let rock = crate::layout::generate_layout(&cfg);
        let front = crate::layout::front_bed(&rock);
        let p = crate::params::Params::default_params();
        let pumps = crate::flow::default_pumps(&rock, &front, &cfg, &p.hydro);
        let input = crate::hydro::FlowInput {
            rock: rock.clone(),
            front: front.clone(),
            depth_m: cfg.depth_m,
            height_m: rock.h as f64 * crate::config::CELL_M,
            corals: Vec::new(),
            pumps: pumps.clone(),
        };
        let (current, _, _) = crate::hydro::solve_flow(&input, &p.hydro, None);
        // 50 places on the rock's top surface, spread along the tank
        let mut places = Vec::new();
        for i in 0..50 {
            let x = 2 + i * (rock.w - 4) / 50;
            let Some(y) = (1..rock.h).find(|y| rock.kind(x, *y) != CellKind::Water) else { continue };
            places.push(ColonyPlace { colony: i as u32 + 1, layer: Layer::Rock, cells: vec![(x, y - 1), (x, y - 2)] });
        }
        let ex: Vec<Exchange> = places.iter().map(|c| giving(c.colony, 1e-7, 1e-9)).collect();
        let overflow = crate::flow::overflow_of(&pumps);
        let geo = Geometry { rock: &rock, front: &front, depth_m: cfg.depth_m, overflow, spread_m2_s: 1e-4 };
        let t = std::time::Instant::now();
        let plume = compute_plume(&current, &geo, &places, &ex, 7);
        let ms = t.elapsed().as_millis();
        println!("plume of {} colonies on the reference tank: {ms} ms", places.len());
        assert!(plume.fits(rock.w, rock.h));
        assert!(ms < 1000, "{ms} ms");
    }
}
