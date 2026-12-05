//! Light as a spectrum: the lamp, its daily schedule, and how light travels down the tank.
//!
//! Light is a photon flux (µmol photons per m² per s) in 16 wavelength bands of 20 nm from
//! 380 to 700 nm. The same light field feeds photosynthesis and, later, the picture.

use serde::{Deserialize, Serialize};

use crate::config::{CELL_M, DT_S};
use crate::fields::{Field, N_FIELDS};
use crate::grid::{CellKind, Grid};
use crate::params::Params;

pub const N_BANDS: usize = 16;
const BAND_NM: f64 = 20.0;
const FIRST_NM: f64 = 380.0;

/// Centre wavelength of a band: 390 nm for band 0, 690 nm for band 15.
pub fn band_centre_nm(b: usize) -> f64 {
    FIRST_NM + BAND_NM * (b as f64 + 0.5)
}

/// A bell-shaped emission spectrum, as its share in each band (not normalised).
fn gaussian_bands(centre_nm: f64, sigma_nm: f64) -> [f64; N_BANDS] {
    std::array::from_fn(|b| {
        // sample the band at 1 nm steps
        (0..BAND_NM as usize)
            .map(|i| {
                let nm = FIRST_NM + BAND_NM * b as f64 + i as f64 + 0.5;
                (-0.5 * ((nm - centre_nm) / sigma_nm).powi(2)).exp()
            })
            .sum()
    })
}

fn normalised(mut s: [f64; N_BANDS]) -> [f64; N_BANDS] {
    let total: f64 = s.iter().sum();
    for v in &mut s {
        *v /= total;
    }
    s
}

/// One colour channel of the lamp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub name: String,
    /// Share of the channel's light in each band; sums to 1.
    pub spectrum: [f64; N_BANDS],
    /// Photon flux at the water surface at full power.
    pub max_umol: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lamp {
    pub channels: Vec<Channel>,
}

impl Lamp {
    /// A reef LED fixture with violet, royal blue, blue and white channels that together give
    /// `surface_par` at full power.
    pub fn default_lamp(surface_par: f64) -> Lamp {
        let white = {
            let (blue, hump) = (normalised(gaussian_bands(450.0, 12.0)), normalised(gaussian_bands(570.0, 60.0)));
            std::array::from_fn(|b| 0.35 * blue[b] + 0.65 * hump[b])
        };
        let channel = |name: &str, spectrum: [f64; N_BANDS], share: f64| Channel {
            name: name.to_string(),
            spectrum: normalised(spectrum),
            max_umol: share * surface_par,
        };
        Lamp {
            channels: vec![
                channel("violet", gaussian_bands(420.0, 10.0), 0.10),
                channel("royal blue", gaussian_bands(450.0, 12.0), 0.40),
                channel("blue", gaussian_bands(470.0, 12.0), 0.15),
                channel("white", white, 0.35),
            ],
        }
    }

    /// Photon flux per band at the water surface for the given channel levels (0 to 1).
    pub fn output(&self, levels: &[f64]) -> [f64; N_BANDS] {
        let mut out = [0.0; N_BANDS];
        for (ch, level) in self.channels.iter().zip(levels) {
            for b in 0..N_BANDS {
                out[b] += level * ch.max_umol * ch.spectrum[b];
            }
        }
        out
    }
}

/// Channel levels over the day: points of (second of day, level per channel), sorted by
/// time, joined by straight lines and wrapping over midnight.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    pub points: Vec<(u32, Vec<f64>)>,
}

const DAY_S: f64 = 86400.0;

impl Schedule {
    pub fn levels(&self, second_of_day: u32) -> Vec<f64> {
        let n = self.points.len();
        if n == 0 {
            return Vec::new();
        }
        let s = second_of_day as f64;
        // the first point later than now, and the one before it, wrapping at the ends
        let next = self.points.iter().position(|(t, _)| *t as f64 > s).unwrap_or(0);
        let prev = (next + n - 1) % n;
        let (mut t0, mut t1) = (self.points[prev].0 as f64, self.points[next].0 as f64);
        if t0 > s {
            t0 -= DAY_S;
        }
        if t1 <= s {
            t1 += DAY_S;
        }
        let (a, b) = (&self.points[prev].1, &self.points[next].1);
        let w = if t1 > t0 { (s - t0) / (t1 - t0) } else { 0.0 };
        a.iter().zip(b).map(|(x, y)| x + (y - x) * w).collect()
    }
}

/// Lights on during a working day: blue from eight, white from eight to ten, full until five,
/// fading to dim blue moonlight that goes out at eleven. Channel order as in `default_lamp`.
pub fn default_schedule() -> Schedule {
    const H: u32 = 3600;
    let moon = 0.02;
    Schedule {
        points: vec![
            (0, vec![0.0; 4]),
            (8 * H, vec![0.0; 4]),
            (9 * H, vec![1.0, 1.0, 1.0, 0.5]),
            (10 * H, vec![1.0; 4]),
            (17 * H, vec![1.0; 4]),
            (18 * H, vec![1.0, 1.0, 1.0, 0.0]),
            (19 * H, vec![moon, moon, moon, 0.0]),
            (23 * H, vec![moon, moon, moon, 0.0]),
            (23 * H + 60, vec![0.0; 4]),
        ],
    }
}

/// Ties tank time to the real clock and a time zone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TankClock {
    /// Unix time of step 0.
    pub start_unix_s: i64,
    pub utc_offset_min: i32,
}

impl TankClock {
    pub fn second_of_day(&self, step: u64) -> u32 {
        let t = self.start_unix_s + (step as f64 * DT_S) as i64 + self.utc_offset_min as i64 * 60;
        t.rem_euclid(86400) as u32
    }
}

/// Photon flux per band in every cell; zero inside rock and sand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightField {
    pub cell: Vec<[f32; N_BANDS]>,
}

/// Share of each band that survives one cell of water, weakened by the water itself and by
/// what is dissolved and suspended in it.
fn through_one_cell(pool_conc: &[f64; N_FIELDS], p: &Params) -> [f64; N_BANDS] {
    let lp = &p.light;
    std::array::from_fn(|b| {
        let yellow =
            lp.cdom_a440 * pool_conc[Field::DomRC as usize] * (-lp.cdom_slope * (band_centre_nm(b) - 440.0)).exp();
        let cloud = lp.pom_atten * pool_conc[Field::PomC as usize];
        (-(lp.water_abs[b] + yellow + cloud) * CELL_M).exp()
    })
}

/// The light of every row of a tank `h` cells high in a column of water only, with nothing
/// shading it: row `y` gets `top · through^(y + 1)`. It is the light of the open water in front
/// of and behind the rock at that depth, which the slice does not hold.
pub fn row_profile(h: usize, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> Vec<[f32; N_BANDS]> {
    let through = through_one_cell(pool_conc, p);
    let mut beam = *top;
    (0..h)
        .map(|_| {
            for b in 0..N_BANDS {
                beam[b] *= through[b];
            }
            beam.map(|v| v as f32)
        })
        .collect()
}

/// Light in the tank for a given lamp output at the surface.
///
/// Direct light goes straight down, weakened by the water and by what is dissolved and
/// suspended in it, and stops at the first rock or sand. Water in shadow receives a share of
/// the light of its row that fades with distance from the nearest lit water.
pub fn compute_light(grid: &Grid, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> LightField {
    let (w, h) = (grid.w, grid.h);
    let lp = &p.light;
    let through = through_one_cell(pool_conc, p);
    let is_water = |x: usize, y: usize| grid.kind(x, y) == CellKind::Water;
    let mut cell = vec![[0.0f32; N_BANDS]; w * h];
    let mut lit = vec![false; w * h];
    for x in 0..w {
        let mut beam = *top;
        for y in 0..h {
            if !is_water(x, y) {
                break;
            }
            for b in 0..N_BANDS {
                beam[b] *= through[b];
            }
            cell[y * w + x] = beam.map(|v| v as f32);
            lit[y * w + x] = true;
        }
    }
    for y in 0..h {
        let row = y * w;
        let n_lit = (0..w).filter(|x| lit[row + x]).count();
        if n_lit == 0 {
            continue;
        }
        let mut mean = [0.0f64; N_BANDS];
        for x in (0..w).filter(|x| lit[row + x]) {
            for b in 0..N_BANDS {
                mean[b] += cell[row + x][b] as f64 / n_lit as f64;
            }
        }
        for x in 0..w {
            if lit[row + x] || !is_water(x, y) {
                continue;
            }
            // distance to the nearest lit water, looking both ways through water only
            let left = (0..x).rev().take_while(|&i| is_water(i, y)).position(|i| lit[row + i]);
            let right = (x + 1..w).take_while(|&i| is_water(i, y)).position(|i| lit[row + i]);
            let Some(d) = left.into_iter().chain(right).min() else { continue };
            let share = lp.scatter * (-((d + 1) as f64) / lp.scatter_reach).exp();
            cell[row + x] = mean.map(|v| (v * share) as f32);
        }
    }
    LightField { cell }
}

impl LightField {
    /// Light reaching a porous slot: that of the water directly above if there is any,
    /// otherwise a scattered share of the water beside or below it. A rock inside gets none.
    pub fn at_slot(&self, grid: &Grid, slot: usize, p: &Params) -> [f32; N_BANDS] {
        if grid.is_inside(slot) {
            return [0.0; N_BANDS];
        }
        let (x, y) = grid.slot_xy(slot);
        if grid.open_above(slot) {
            return self.cell[(y - 1) * grid.w + x];
        }
        let mut sum = [0.0f64; N_BANDS];
        let mut count = 0.0;
        for (nx, ny) in grid.neighbours(x, y) {
            if grid.kind(nx, ny) == CellKind::Water {
                for b in 0..N_BANDS {
                    sum[b] += self.cell[ny * grid.w + nx][b] as f64;
                }
                count += 1.0;
            }
        }
        if count == 0.0 {
            return [0.0; N_BANDS];
        }
        sum.map(|v| (v / count * p.light.scatter) as f32)
    }

    /// Light reaching the films of a slot. A rock surface also faces the open water in front
    /// of and behind the rock, which sends it the scattered share `scatter` of the unshadowed
    /// light of its row (`profile`, from `row_profile`); per band it takes the larger of that
    /// and `at_slot`. Sand gets `at_slot` alone, and a rock inside none.
    pub fn at_surface(&self, grid: &Grid, profile: &[[f32; N_BANDS]], slot: usize, p: &Params) -> [f32; N_BANDS] {
        if grid.is_inside(slot) {
            return [0.0; N_BANDS];
        }
        let own = self.at_slot(grid, slot, p);
        let (x, y) = grid.slot_xy(slot);
        if grid.kind(x, y) != CellKind::Rock {
            return own;
        }
        std::array::from_fn(|b| own[b].max((p.light.scatter * profile[y][b] as f64) as f32))
    }

    /// Photosynthetically active radiation: the photon flux between 400 and 700 nm.
    pub fn par(v: &[f32; N_BANDS]) -> f64 {
        v[1..].iter().map(|x| *x as f64).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{Field, N_FIELDS};
    use crate::grid::{CellKind, Grid};
    use crate::params::Params;
    use crate::testutil::pocket_grid;

    /// 60 x 180, water above ten rows of sand; `shelf` adds a rock ledge at x 20..=40, y 50..=52.
    fn tank(shelf: bool) -> Grid {
        let (w, h) = (60, 180);
        let mut kinds = vec![CellKind::Water; w * h];
        for y in 170..h {
            for x in 0..w {
                kinds[y * w + x] = CellKind::Sand;
            }
        }
        if shelf {
            for y in 50..=52 {
                for x in 20..=40 {
                    kinds[y * w + x] = CellKind::Rock;
                }
            }
        }
        Grid::new(w, h, kinds)
    }

    const CLEAN: [f64; N_FIELDS] = [0.0; N_FIELDS];

    #[test]
    fn band_centres() {
        assert_eq!(band_centre_nm(0), 390.0);
        assert_eq!(band_centre_nm(3), 450.0);
        assert_eq!(band_centre_nm(15), 690.0);
    }

    #[test]
    fn water_column_reddens_last() {
        let g = tank(false);
        let p = Params::default_params();
        let l = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p);
        let bottom = l.cell[g.w * 160 + 30];
        assert!(bottom[3] / 100.0 > 0.97, "450 nm: {}", bottom[3]);
        assert!((0.60..0.90).contains(&(bottom[15] / 100.0)), "690 nm: {}", bottom[15]);
        assert!(l.cell[g.w * 10 + 30][15] > bottom[15]);
    }

    #[test]
    fn overhang_casts_a_soft_shadow() {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p);
        let shaded = l.cell[g.w * 60 + 30][3];
        let open = l.cell[g.w * 60 + 5][3];
        assert!(shaded > 0.0 && shaded < 0.4 * open, "shaded {shaded}, open {open}");
        // deeper into the shadow is darker than its edge
        assert!(l.cell[g.w * 60 + 21][3] > shaded);
        // rock and sand cells hold no light themselves
        assert_eq!(l.cell[g.w * 51 + 30], [0.0; N_BANDS]);
    }

    #[test]
    fn a_cave_is_lit_only_through_its_opening() {
        let g = pocket_grid();
        let p = Params::default_params();
        let l = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p);
        let under_opening = l.cell[g.w * 25 + 30][3];
        let beside = l.cell[g.w * 25 + 28][3];
        assert!(under_opening > 90.0);
        assert!(beside > 0.0 && beside < 0.3 * under_opening);
    }

    #[test]
    fn yellow_water_eats_blue() {
        let g = tank(false);
        let p = Params::default_params();
        let clear = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p).cell[g.w * 160 + 30];
        let mut conc = CLEAN;
        conc[Field::DomRC as usize] = 0.5;
        let yellow = compute_light(&g, &[100.0; N_BANDS], &conc, &p).cell[g.w * 160 + 30];
        let (blue_loss, red_loss) = (yellow[3] / clear[3], yellow[12] / clear[12]);
        assert!(blue_loss < red_loss && blue_loss < 0.95, "blue {blue_loss}, red {red_loss}");
    }

    #[test]
    fn cloudy_water_dims_every_band() {
        let g = tank(false);
        let p = Params::default_params();
        let clear = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p).cell[g.w * 160 + 30];
        let mut conc = CLEAN;
        conc[Field::PomC as usize] = 1.0;
        let cloudy = compute_light(&g, &[100.0; N_BANDS], &conc, &p).cell[g.w * 160 + 30];
        assert!((0..N_BANDS).all(|b| cloudy[b] < clear[b]));
    }

    #[test]
    fn surfaces_take_the_light_of_the_water_above() {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p);
        let top_of_shelf = g.slot(30, 50).unwrap();
        assert_eq!(l.at_slot(&g, top_of_shelf, &p), l.cell[g.w * 49 + 30]);
        let underside = g.slot(30, 52).unwrap();
        let under = l.at_slot(&g, underside, &p)[3];
        assert!(under > 0.0 && under < l.cell[g.w * 53 + 30][3]);
        let buried = g.slot(30, 51).unwrap();
        assert_eq!(l.at_slot(&g, buried, &p), [0.0; N_BANDS]);
    }

    #[test]
    fn the_profile_is_the_light_of_an_open_column() {
        let g = tank(false);
        let p = Params::default_params();
        let mut conc = CLEAN;
        conc[Field::DomRC as usize] = 0.2;
        conc[Field::PomC as usize] = 0.3;
        let top: [f64; N_BANDS] = std::array::from_fn(|b| 50.0 + 10.0 * b as f64);
        let l = compute_light(&g, &top, &conc, &p);
        let profile = row_profile(g.h, &top, &conc, &p);
        assert_eq!(profile.len(), g.h);
        for y in 0..170 {
            let column = l.cell[y * g.w + 30];
            for b in 0..N_BANDS {
                assert!((profile[y][b] / column[b] - 1.0).abs() < 1e-6, "row {y} band {b}");
            }
        }
        // the profile goes on below the sand as if the water did
        assert!((0..N_BANDS).all(|b| profile[175][b] > 0.0 && profile[175][b] < profile[169][b]));
    }

    /// The shelf tank lit from above with its light and row profile.
    fn lit_shelf() -> (Grid, Params, LightField, Vec<[f32; N_BANDS]>) {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&g, &[100.0; N_BANDS], &CLEAN, &p);
        let profile = row_profile(g.h, &[100.0; N_BANDS], &CLEAN, &p);
        (g, p, l, profile)
    }

    #[test]
    fn a_rock_face_gets_scattered_light_from_the_front() {
        let (g, p, l, profile) = lit_shelf();
        let hidden = g.slot(30, 51).unwrap();
        assert_eq!(g.water_faces(hidden), 0);
        assert_eq!(l.at_slot(&g, hidden, &p), [0.0; N_BANDS]);
        let got = l.at_surface(&g, &profile, hidden, &p);
        for b in 0..N_BANDS {
            let want = p.light.scatter * profile[51][b] as f64;
            assert!((got[b] as f64 / want - 1.0).abs() < 1e-6, "band {b}: {} vs {want}", got[b]);
        }
    }

    #[test]
    fn rock_under_open_water_keeps_the_light_from_above() {
        let (g, p, l, profile) = lit_shelf();
        let top_of_shelf = g.slot(30, 50).unwrap();
        assert_eq!(l.at_surface(&g, &profile, top_of_shelf, &p), l.at_slot(&g, top_of_shelf, &p));
        // under the shelf the shaded water beside it gives less than the front does
        let underside = g.slot(30, 52).unwrap();
        let (own, got) = (l.at_slot(&g, underside, &p), l.at_surface(&g, &profile, underside, &p));
        for b in 0..N_BANDS {
            let front = (p.light.scatter * profile[52][b] as f64) as f32;
            assert_eq!(got[b], own[b].max(front), "band {b}");
        }
        assert!(got[3] > own[3]);
    }

    #[test]
    fn an_inside_is_dark() {
        let (g, p, l, profile) = lit_shelf();
        for slot in g.n_porous()..g.n_slots() {
            assert_eq!(l.at_surface(&g, &profile, slot, &p), [0.0; N_BANDS], "inside {slot}");
        }
        assert!(g.n_inside() > 0);
    }

    #[test]
    fn deep_sand_is_dark() {
        let (g, p, l, profile) = lit_shelf();
        let deep = g.slot(30, 175).unwrap();
        assert_eq!(l.at_surface(&g, &profile, deep, &p), [0.0; N_BANDS]);
        // sand at the bed surface keeps the light of the water above, and no more
        let bed = g.slot(5, 170).unwrap();
        assert_eq!(l.at_surface(&g, &profile, bed, &p), l.at_slot(&g, bed, &p));
        assert!(l.at_slot(&g, bed, &p)[3] > 0.0);
    }

    #[test]
    fn par_counts_400_to_700_nm() {
        let mut v = [1.0f32; N_BANDS];
        v[0] = 50.0; // 380..400 nm is not photosynthetically active
        assert_eq!(LightField::par(&v), 15.0);
    }

    #[test]
    fn schedule_interpolates_and_wraps() {
        let s = default_schedule();
        assert_eq!(s.levels(3 * 3600), vec![0.0; 4]);
        assert!((s.levels(8 * 3600 + 1800)[1] - 0.5).abs() < 1e-9); // royal blue half-way up
        assert!((s.levels(9 * 3600)[3] - 0.5).abs() < 1e-9); // white ramps until ten
        assert_eq!(s.levels(12 * 3600), vec![1.0; 4]);
        assert!((s.levels(17 * 3600 + 1800)[3] - 0.5).abs() < 1e-9); // white fading
        assert!((s.levels(20 * 3600)[1] - 0.02).abs() < 1e-9); // moonlight
        assert_eq!(s.levels(20 * 3600)[3], 0.0);
        assert_eq!(s.levels(23 * 3600 + 1800), vec![0.0; 4]);
        assert_eq!(s.levels(0), vec![0.0; 4]);
    }

    #[test]
    fn schedule_wraps_between_last_and_first_point() {
        let s = Schedule { points: vec![(6 * 3600, vec![1.0]), (18 * 3600, vec![0.0])] };
        // from 18:00 (0) over midnight to 06:00 (1): midnight is half-way
        assert!((s.levels(0)[0] - 0.5).abs() < 1e-9);
        assert!((s.levels(12 * 3600)[0] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn clock_respects_offset() {
        let c = TankClock { start_unix_s: 0, utc_offset_min: 60 };
        assert_eq!(c.second_of_day(0), 3600);
        assert_eq!(c.second_of_day(8640), 3600);
        assert_eq!(c.second_of_day(360), 7200);
        let west = TankClock { start_unix_s: 0, utc_offset_min: -60 };
        assert_eq!(west.second_of_day(0), 82800);
    }

    #[test]
    fn lamp_at_full_gives_surface_par() {
        let lamp = Lamp::default_lamp(300.0);
        assert_eq!(lamp.channels.len(), 4);
        let out = lamp.output(&[1.0; 4]);
        assert!((out.iter().sum::<f64>() - 300.0).abs() < 1e-9);
        for ch in &lamp.channels {
            assert!((ch.spectrum.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        // a reef lamp is blue-heavy: more light below 500 nm than above
        assert!(out[..6].iter().sum::<f64>() > out[6..].iter().sum::<f64>());
        assert_eq!(lamp.output(&[0.0; 4]), [0.0; N_BANDS]);
        let royal_only = lamp.output(&[0.0, 1.0, 0.0, 0.0]);
        let peak = (0..N_BANDS).max_by(|a, b| royal_only[*a].partial_cmp(&royal_only[*b]).unwrap()).unwrap();
        assert_eq!(peak, 3); // 440..460 nm
    }
}
