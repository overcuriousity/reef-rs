//! Light as a spectrum: the lamp, its daily schedule, and how light travels down the tank.
//!
//! Light is a photon flux (µmol photons per m² per s) in 16 wavelength bands of 20 nm from
//! 380 to 700 nm. The same light field feeds photosynthesis and, later, the picture.

use serde::{Deserialize, Serialize};

use crate::config::{DT_S, FINE, FINE_M};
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

/// A bell-shaped spectrum, as its share in each band (not normalised).
pub(crate) fn gaussian_bands(centre_nm: f64, sigma_nm: f64) -> [f64; N_BANDS] {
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
    /// `surface_par` at full power, and a warm channel of amber and deep red LEDs for dawn and
    /// dusk that adds `WARM_SHARE` of it (`warm_channel`).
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
                warm_channel(surface_par),
            ],
        }
    }

    /// Whether this is the four-channel lamp that tanks were made with before the warm channel
    /// (violet, royal blue, blue, white, in that order).
    pub fn is_four_channel_default(&self) -> bool {
        self.channels.iter().map(|c| c.name.as_str()).eq(["violet", "royal blue", "blue", "white"])
    }

    /// The lamp's strength: the photon flux at the water surface of every channel but the warm
    /// one at full power (`equipment.surface_par` for a default lamp), µmol/m²/s.
    pub fn strength(&self) -> f64 {
        self.channels.iter().filter(|c| c.name != WARM_NAME).map(|c| c.max_umol).sum()
    }

    /// Scales every channel alike so that the strength becomes `surface_par`, as a lamp
    /// dimmed or brightened as a whole (or more fixtures of the same kind) would be. A lamp
    /// of no strength stays dark.
    pub fn set_strength(&mut self, surface_par: f64) {
        let now = self.strength();
        if now <= 0.0 {
            return;
        }
        let factor = surface_par / now;
        for ch in &mut self.channels {
            ch.max_umol *= factor;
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

/// The lamp's strength the key holder can set (`Lamp::set_strength`), µmol photons/m²/s at the
/// surface: from a dim fish-only tank's to about the noon sun on a shallow reef flat (owner,
/// 2026-12-08: a slider "between anything sensible").
pub const LAMP_STRENGTH_MIN: f64 = 100.0;
pub const LAMP_STRENGTH_MAX: f64 = 2000.0;

/// The name of the warm channel (`warm_channel`), which a lamp's strength leaves out.
pub const WARM_NAME: &str = "warm";

/// The warm channel's light at full power, as a share of the four other channels' together.
/// Top reef fixtures carry a few warm LEDs among many blue and white ones (Orphek's Atlantik
/// iCon a dawn and dusk channel of 590 nm amber and 730 nm far red, the Radion G6 Pro a few
/// red diodes among 64 and more, AI's Hydra 64 HD one photo red): a small share; the value is
/// an assumption.
pub const WARM_SHARE: f64 = 0.05;

/// The lamp's warm channel: amber LEDs at 595 nm and deep red ones at 660 nm, half of the
/// photons each (the far red beyond 700 nm that some fixtures add lies outside the bands and
/// is left out), giving `WARM_SHARE · surface_par` at full power.
pub fn warm_channel(surface_par: f64) -> Channel {
    let (amber, red) = (normalised(gaussian_bands(595.0, 9.0)), normalised(gaussian_bands(660.0, 10.0)));
    Channel {
        name: WARM_NAME.to_string(),
        spectrum: normalised(std::array::from_fn(|b| 0.5 * amber[b] + 0.5 * red[b])),
        max_umol: WARM_SHARE * surface_par,
    }
}

/// Channel levels over the day: points of (second of day, level per channel), sorted by
/// time, wrapping over midnight. Between two points each level eases out of the one and into
/// the other (a smoothstep: the same at the half-way time as a straight line, but with no
/// kink at the points), as a lamp's programme fades smoothly.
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
        let w = w * w * (3.0 - 2.0 * w);
        a.iter().zip(b).map(|(x, y)| x + (y - x) * w).collect()
    }
}

/// Lights on during a working day, as a sun would rise and set: from eight the warm channel
/// comes up first with a little white, a red-gold dawn; the blues and the white follow, full
/// from ten until half past four; then the white goes first and the warm channel glows once
/// more, a sunset at six, while the blues linger in the blue hour after it, dark at seven. The night's
/// moonlight is not part of the day's programme (`Moonlight`). Channel order as in
/// `default_lamp`: violet, royal blue, blue, white, warm.
pub fn default_schedule() -> Schedule {
    const H: u32 = 3600;
    const M: u32 = 60;
    Schedule {
        points: vec![
            (0, vec![0.0; 5]),
            (8 * H, vec![0.0; 5]),
            (8 * H + 30 * M, vec![0.0, 0.03, 0.03, 0.04, 0.6]),
            (9 * H, vec![0.3, 0.4, 0.4, 0.25, 1.0]),
            (10 * H, vec![1.0; 5]),
            (16 * H + 30 * M, vec![1.0; 5]),
            (18 * H, vec![0.12, 0.18, 0.18, 0.12, 1.0]),
            (18 * H + 30 * M, vec![0.12, 0.15, 0.15, 0.0, 0.2]),
            (19 * H, vec![0.0; 5]),
        ],
    }
}

/// The mean length of a lunation in days, and a mean new moon as Unix seconds: 2000-01-06
/// 14:19:34 UTC, lunation 0 of Meeus, Astronomical Algorithms, chapter 49 (read through the
/// PyMeeus library on 2026-12-05; the book itself was not opened). The true new moon falls
/// up to about 14 hours from the mean one; the lamp's moon follows the mean cycle.
pub const SYNODIC_DAYS: f64 = 29.530588861;
pub const NEW_MOON_UNIX_S: i64 = 947_168_374;

/// Days since the last mean new moon: 0 at new moon, below `SYNODIC_DAYS`, also for times
/// before the epoch.
pub fn moon_age_days(unix_s: i64) -> f64 {
    ((unix_s - NEW_MOON_UNIX_S) as f64 / DAY_S).rem_euclid(SYNODIC_DAYS)
}

/// The lit share of the moon's disc: 0 at new moon, 1 at full moon.
pub fn moon_lit(unix_s: i64) -> f64 {
    (1.0 - (2.0 * std::f64::consts::PI * moon_age_days(unix_s) / SYNODIC_DAYS).cos()) / 2.0
}

/// The lamp's moonlight: the level of each channel at full moon, and the seconds of the local
/// day between which the moon shines. The window may wrap over midnight (`start_s` after
/// `end_s`); equal ends give no window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moonlight {
    /// Whether the level follows the lunar cycle (`moon_lit`); if not, every night is a full
    /// moon's.
    pub lunar: bool,
    pub levels: Vec<f64>,
    pub start_s: u32,
    pub end_s: u32,
}

impl Moonlight {
    /// Whether the moon shines at this second of the local day.
    pub fn shines(&self, second_of_day: u32) -> bool {
        if self.start_s <= self.end_s {
            (self.start_s..self.end_s).contains(&second_of_day)
        } else {
            second_of_day >= self.start_s || second_of_day < self.end_s
        }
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
    /// The real time of a step, as Unix seconds.
    pub fn unix_s(&self, step: u64) -> i64 {
        self.start_unix_s + (step as f64 * DT_S) as i64
    }

    pub fn second_of_day(&self, step: u64) -> u32 {
        let t = self.start_unix_s + (step as f64 * DT_S) as i64 + self.utc_offset_min as i64 * 60;
        t.rem_euclid(86400) as u32
    }
}

/// Photon flux per band in every cell; zero inside rock and sand. `compute_light` gives it on
/// the fine grid (cells of `FINE_M`), `coarsen` on the environment's cells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LightField {
    pub cell: Vec<[f32; N_BANDS]>,
}

/// What stands in the light's way, on the fine grid: `w` by `h` cells of `FINE_M`.
pub trait Opaque {
    fn w(&self) -> usize;
    fn h(&self) -> usize;
    /// Whether the fine cell (x, y) lets no light through.
    fn solid(&self, x: usize, y: usize) -> bool;
}

/// A layer's rock and sand on the fine grid: a fine cell is solid when its environment cell
/// is rock or sand.
pub struct FineOf<'a>(pub &'a Grid);

impl Opaque for FineOf<'_> {
    fn w(&self) -> usize {
        self.0.w * FINE
    }
    fn h(&self) -> usize {
        self.0.h * FINE
    }
    fn solid(&self, x: usize, y: usize) -> bool {
        self.0.kind(x / FINE, y / FINE) != CellKind::Water
    }
}

/// Share of each band that survives one fine cell of water (`FINE_M`), weakened by the water
/// itself and by what is dissolved and suspended in it.
fn through_one_cell(pool_conc: &[f64; N_FIELDS], p: &Params) -> [f64; N_BANDS] {
    let lp = &p.light;
    std::array::from_fn(|b| {
        let yellow =
            lp.cdom_a440 * pool_conc[Field::DomRC as usize] * (-lp.cdom_slope * (band_centre_nm(b) - 440.0)).exp();
        let cloud = lp.pom_atten * pool_conc[Field::PomC as usize];
        (-(lp.water_abs[b] + yellow + cloud) * FINE_M).exp()
    })
}

/// The length and depth of the water's top, metres, that `row_profile` takes the fixture to
/// span when no tank is named: the reference tank's, 216 cells of 6 mm by 0.5 m.
pub const REFERENCE_TOP_M: [f64; 2] = [216.0 * crate::config::CELL_M, 0.5];

/// The light a uniform, evenly glowing (Lambertian) rectangle `a` by `b` gives a level surface
/// `z` below its middle, as a share of what it gives right against it: the sum of the four
/// quarter rectangles' view factors, `(2 / π) · (A / √(1 + A²) · atan(B / √(1 + A²)) +
/// B / √(1 + B²) · atan(A / √(1 + B²)))` with `A = a / 2z`, `B = b / 2z`, which is 1 at
/// `z = 0`.
fn rectangle_share(a: f64, b: f64, z: f64) -> f64 {
    if z <= 0.0 {
        return 1.0;
    }
    let (ra, rb) = (a / (2.0 * z), b / (2.0 * z));
    let (sa, sb) = ((1.0 + ra * ra).sqrt(), (1.0 + rb * rb).sqrt());
    std::f64::consts::FRAC_2_PI * (ra / sa * (rb / sa).atan() + rb / sb * (ra / sb).atan())
}

/// How much of the lamp's light at the surface is left, by the spreading of its beams alone,
/// `depth_m` under the water. The fixture is taken as a panel glowing evenly over the whole of
/// the water's top (`top_m`: its length and depth) at `height_m` above it, the light judged
/// under the tank's middle. Under water a beam spreads less than in air, for refraction bends
/// it towards the vertical: a depth `d` counts as `d / WATER_INDEX` of air (the paraxial rule).
/// A wide fixture close above the water thins little with depth, a small one high above much;
/// the glass, which turns most rays back into the tank, is left out, so the share is if
/// anything too low. Never more than 1.
pub fn spread_share(depth_m: f64, height_m: f64, top_m: [f64; 2]) -> f64 {
    let [a, b] = top_m;
    let at = |z: f64| rectangle_share(a, b, z);
    (at(height_m + depth_m / WATER_INDEX) / at(height_m)).min(1.0)
}

/// The light of every row of a tank `h` fine cells high in a column of water only, with
/// nothing shading it, under a fixture spanning the reference tank's top (`row_profile_under`).
pub fn row_profile(h: usize, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> Vec<[f32; N_BANDS]> {
    row_profile_under(h, top, pool_conc, p, REFERENCE_TOP_M)
}

/// The light of every row of a tank `h` fine cells high in a column of water only, with
/// nothing shading it, under a fixture spanning a water top `top_m` long and deep: row `y`
/// gets `top · through^(y + 1) · spread`, where `spread` is `spread_share` at the depth of the
/// row's lower edge for the lamp's height above the water (`equipment.lamp_height_m`): the
/// water takes its share, and the lamp's light thins as its beams spread. It is the light of
/// the open water in front of and behind the rock at that depth, never more than the light at
/// the surface.
pub fn row_profile_under(
    h: usize,
    top: &[f64; N_BANDS],
    pool_conc: &[f64; N_FIELDS],
    p: &Params,
    top_m: [f64; 2],
) -> Vec<[f32; N_BANDS]> {
    let through = through_one_cell(pool_conc, p);
    let height = p.equipment.lamp_height_m;
    let mut beam = *top;
    (0..h)
        .map(|y| {
            for b in 0..N_BANDS {
                beam[b] *= through[b];
            }
            let thinned = spread_share((y + 1) as f64 * FINE_M, height, top_m);
            beam.map(|v| (v * thinned) as f32)
        })
        .collect()
}

/// A profile of fine rows on the environment's rows: the mean of each row's `FINE` fine rows.
pub fn coarse_profile(profile: &[[f32; N_BANDS]]) -> Vec<[f32; N_BANDS]> {
    profile
        .chunks(FINE)
        .map(|rows| std::array::from_fn(|b| (rows.iter().map(|r| r[b] as f64).sum::<f64>() / rows.len() as f64) as f32))
        .collect()
}

/// Refractive index of sea water: rays entering through the surface stay within
/// `asin(1 / WATER_INDEX)` of the vertical (Snell's window), as in `faces`.
const WATER_INDEX: f64 = 1.34;
/// The exponent `m` of the direct beam's weight `cosᵐ θ` within Snell's window, as in `faces`.
const BEAM_EXPONENT: i32 = 2;
/// Slopes the direct light is traced along in the plane of a layer, evenly spaced from
/// `-tan θmax` to `tan θmax` (odd, so that straight down is one of them).
const SLOPES: usize = 25;
/// Rays traced per fine cell of width along each slope. Neighbouring rays of a slope's bin are
/// spread evenly over the bin, so that a half shadow fades in fine steps, not in one step per
/// bin.
const RAYS_PER_CELL: usize = 4;

/// The direct light's slopes in the plane of a layer (fine cells across per fine cell up) and
/// the share of a level surface's direct light each brings. Direct light reaches the water
/// within Snell's window, weighted by `cosᵐ θ` and by the level surface's `cos θ`; a
/// direction (θ, φ) crosses the layer's plane along the slope `tan θ · cos φ`, the share of
/// all directions that cross it along a slope is collected in that slope's bin.
fn direct_slopes() -> [(f64, f64); SLOPES] {
    let max = (1.0 / WATER_INDEX).asin();
    let edge = max.tan();
    let bin = 2.0 * edge / SLOPES as f64;
    let mut weight = [0.0f64; SLOPES];
    let (rings, azimuths) = (64, 128);
    for i in 0..rings {
        let theta = (i as f64 + 0.5) / rings as f64 * max;
        let w = theta.cos().powi(BEAM_EXPONENT) * theta.sin() * theta.cos();
        for j in 0..azimuths {
            let phi = (j as f64 + 0.5) / azimuths as f64 * std::f64::consts::TAU;
            let slope = theta.tan() * phi.cos();
            let k = (((slope + edge) / bin) as usize).min(SLOPES - 1);
            weight[k] += w;
        }
    }
    let total: f64 = weight.iter().sum();
    std::array::from_fn(|k| (-edge + bin * (k as f64 + 0.5), weight[k] / total))
}

/// Where a ray at `x` (in fine cells, may lie outside the tank) meets the water: the glass
/// mirrors it back into the tank, `w` fine cells wide.
fn mirrored(x: f64, w: usize) -> f64 {
    let w = w as f64;
    let m = x.rem_euclid(2.0 * w);
    if m < w { m } else { 2.0 * w - m }
}

/// The direct light's share at every fine cell of a layer: per cell the share of the direct
/// light of a level surface with nothing above that reaches it unblocked, 0 in solid cells.
/// Rays of every slope of `direct_slopes` are traced down from the surface, `RAYS_PER_CELL`
/// per fine cell, through the glass's mirror images; a ray stops at the first solid cell, and
/// a cell's share for a slope is the part of the rays crossing it that are still going. It
/// depends on the shapes alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DirectShares {
    w: usize,
    h: usize,
    /// Per fine cell whether it is solid, as the shares were traced with.
    solid: Vec<bool>,
    share: Vec<f32>,
}

impl DirectShares {
    pub fn trace(opaque: &impl Opaque) -> DirectShares {
        let (w, h) = (opaque.w(), opaque.h());
        let solid: Vec<bool> = (0..w * h).map(|i| opaque.solid(i % w, i / w)).collect();
        DirectShares::from_solid(w, h, solid)
    }

    fn from_solid(w: usize, h: usize, solid: Vec<bool>) -> DirectShares {
        let mut sum = vec![0.0f64; w * h];
        if w == 0 {
            return DirectShares { w, h, solid, share: Vec::new() };
        }
        let step = 1.0 / RAYS_PER_CELL as f64;
        let mut lit = vec![0.0f64; w];
        let mut count = vec![0.0f64; w];
        let bin = 2.0 * (1.0 / WATER_INDEX).asin().tan() / SLOPES as f64;
        for (slope, weight) in direct_slopes() {
            // a ray is named by where it would cross the top of row 0: it lies at
            // `start + s · (y + 0.5)` in row y, `s` its slope within the bin (going down, x
            // grows by `s` per row); the rays start far enough out that every cell of every
            // row is crossed
            let reach = (slope.abs() + bin) * h as f64;
            let first = -reach.ceil() - 1.0;
            let n = ((w as f64 + 2.0 * reach.ceil() + 2.0) * RAYS_PER_CELL as f64) as usize;
            let mut going = vec![true; n];
            for y in 0..h {
                lit.iter_mut().for_each(|v| *v = 0.0);
                count.iter_mut().for_each(|v| *v = 0.0);
                for (r, go) in going.iter_mut().enumerate() {
                    let spread = ((r % RAYS_PER_CELL) as f64 + 0.5) / RAYS_PER_CELL as f64 - 0.5;
                    let s = slope + spread * bin;
                    let x = mirrored(first + (r as f64 + 0.5) * step + s * (y as f64 + 0.5), w);
                    let cx = (x as usize).min(w - 1);
                    if solid[y * w + cx] {
                        *go = false;
                    }
                    count[cx] += 1.0;
                    if *go {
                        lit[cx] += 1.0;
                    }
                }
                for x in 0..w {
                    if !solid[y * w + x] && count[x] > 0.0 {
                        sum[y * w + x] += weight * lit[x] / count[x];
                    }
                }
            }
        }
        // a cell every ray reaches has the share 1 exactly, whatever the rounding of the sum
        let share = sum.iter().map(|v| if *v > 1.0 - 1e-9 { 1.0 } else { *v as f32 }).collect();
        DirectShares { w, h, solid, share }
    }

    /// Whether these shares were traced for the shapes of `opaque`.
    pub fn fits(&self, opaque: &impl Opaque) -> bool {
        let (w, h) = (opaque.w(), opaque.h());
        w == self.w && h == self.h && (0..w * h).all(|i| opaque.solid(i % w, i / w) == self.solid[i])
    }

    /// The share at the fine cell (x, y).
    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.share[y * self.w + x]
    }
}

/// Light in a layer for a given lamp output at the surface, on the fine grid: the light of
/// `light_from_profile` for the row profile of `row_profile`.
pub fn compute_light(
    opaque: &impl Opaque,
    top: &[f64; N_BANDS],
    pool_conc: &[f64; N_FIELDS],
    p: &Params,
) -> LightField {
    light_from_profile(opaque, &row_profile(opaque.h(), top, pool_conc, p), p.light.scatter)
}

/// The light in a layer, given the unshadowed light of every fine row (`row_profile`). The
/// row's light is made of the direct light, the share `1 − scatter`, which comes from the
/// lamp through Snell's window, and the scattered light, the share `scatter`, which reaches
/// every water cell from the open water in front of and behind the rock. A water cell holds
/// the scattered share and the part of the direct share that reaches it unblocked
/// (`DirectShares`): its row's light with nothing above it, `scatter` of it deep in shadow,
/// and between the two in the half shadow beside an edge. A solid cell holds none. The field
/// holds nothing the profile and the shapes do not, so a world saves the profile alone. Rows
/// the profile lacks are dark.
pub fn light_from_profile(opaque: &impl Opaque, profile: &[[f32; N_BANDS]], scatter: f64) -> LightField {
    light_from_shares(&DirectShares::trace(opaque), profile, scatter)
}

/// `light_from_profile` with the direct shares already traced.
pub fn light_from_shares(direct: &DirectShares, profile: &[[f32; N_BANDS]], scatter: f64) -> LightField {
    let (w, h) = (direct.w, direct.h);
    let mut cell = vec![[0.0f32; N_BANDS]; w * h];
    for y in 0..h.min(profile.len()) {
        for x in 0..w {
            let i = y * w + x;
            if direct.solid[i] {
                continue;
            }
            let f = scatter + (1.0 - scatter) * direct.share[i] as f64;
            cell[i] = if f >= 1.0 { profile[y] } else { profile[y].map(|v| (f * v as f64) as f32) };
        }
    }
    LightField { cell }
}

impl LightField {
    /// A fine field on the environment's cells: per cell the mean over its fine cells that
    /// are not solid (zeros where all are).
    pub fn coarsen(&self, opaque: &impl Opaque) -> LightField {
        let (fw, fh) = (opaque.w(), opaque.h());
        let (w, h) = (fw / FINE, fh / FINE);
        let mut cell = vec![[0.0f32; N_BANDS]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f64; N_BANDS];
                let mut free = 0.0;
                for (fx, fy) in (0..FINE * FINE).map(|i| (x * FINE + i % FINE, y * FINE + i / FINE)) {
                    if !opaque.solid(fx, fy) {
                        free += 1.0;
                        for b in 0..N_BANDS {
                            sum[b] += self.cell[fy * fw + fx][b] as f64;
                        }
                    }
                }
                if free > 0.0 {
                    cell[y * w + x] = sum.map(|v| (v / free) as f32);
                }
            }
        }
        LightField { cell }
    }

    /// Photon flux summed over the fine cells that are not solid, per band, and their number.
    pub fn sum_free(&self, opaque: &impl Opaque) -> ([f64; N_BANDS], usize) {
        let w = opaque.w();
        let mut sum = [0.0f64; N_BANDS];
        let mut free = 0;
        for (i, cell) in self.cell.iter().enumerate() {
            if !opaque.solid(i % w, i / w) {
                free += 1;
                for b in 0..N_BANDS {
                    sum[b] += cell[b] as f64;
                }
            }
        }
        (sum, free)
    }

    /// Light reaching a porous slot, from a field on the environment's cells (`coarsen`): that
    /// of the water directly above if there is any, otherwise a scattered share of the water
    /// beside or below it. A rock inside or face gets none: it has no water in the slice.
    pub fn at_slot(&self, grid: &Grid, slot: usize, p: &Params) -> [f32; N_BANDS] {
        if grid.is_hidden(slot) {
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

    /// Light reaching the films of a slot, from a field on the environment's cells. A rock
    /// cell's face is lit from the open water in front of the rock: with `faces` (the slice's
    /// `FaceShares`), the face's share of the unshadowed light of its row (`profile`:
    /// `row_profile` on the environment's rows, `coarse_profile`); with none, the scattered
    /// share `scatter` of it. Its back gets the share `light.back_share` of that. Per band
    /// each takes the larger of that and `at_slot` of the back. Sand gets `at_slot` alone, and
    /// a rock inside none.
    pub fn at_surface(
        &self,
        grid: &Grid,
        profile: &[[f32; N_BANDS]],
        faces: Option<&crate::faces::FaceShares>,
        slot: usize,
        p: &Params,
    ) -> [f32; N_BANDS] {
        if grid.is_inside(slot) {
            return [0.0; N_BANDS];
        }
        let back = grid.surface_of(slot);
        let own = self.at_slot(grid, back, p);
        let (x, y) = grid.slot_xy(back);
        if grid.kind(x, y) != CellKind::Rock {
            return own;
        }
        let share = faces.and_then(|f| f.at(x, y)).unwrap_or(p.light.scatter);
        // the face gets the face light; the back, the rest of the outline, mostly between
        // the pieces, only the share `back_share` of it
        let k = if grid.is_face(slot) { share } else { share * p.light.back_share };
        std::array::from_fn(|b| own[b].max((k * profile[y][b] as f64) as f32))
    }

    /// Light reaching the tissue of the taken fine cell (x, y), from the layer's fine field
    /// (`self`) and the unshadowed light of every fine row (`profile`), by the rules of a
    /// rock surface: none if no neighbour is open water; otherwise per band the larger of the
    /// water directly above it (or, with none there, the share `scatter` of the mean of its
    /// water neighbours) and the share `scatter` of its row's unshadowed light, which reaches
    /// it from the open water in front.
    pub fn at_face(
        &self,
        fine: &crate::coral::Fine,
        profile: &[[f32; N_BANDS]],
        x: usize,
        y: usize,
        p: &Params,
    ) -> [f32; N_BANDS] {
        let w = fine.occ.w;
        let water: Vec<(usize, usize)> = [(0i64, -1i64), (-1, 0), (1, 0), (0, 1)]
            .iter()
            .map(|(dx, dy)| (x as i64 + dx, y as i64 + dy))
            .filter(|(nx, ny)| fine.in_bounds(*nx, *ny) && fine.is_water(*nx as usize, *ny as usize))
            .map(|(nx, ny)| (nx as usize, ny as usize))
            .collect();
        if water.is_empty() {
            return [0.0; N_BANDS];
        }
        let scatter = p.light.scatter;
        let own: [f32; N_BANDS] = if water[0] == (x, y.wrapping_sub(1)) {
            self.cell[(y - 1) * w + x]
        } else {
            std::array::from_fn(|b| {
                let sum: f64 = water.iter().map(|(nx, ny)| self.cell[ny * w + nx][b] as f64).sum();
                (sum / water.len() as f64 * scatter) as f32
            })
        };
        let row = profile.get(y).copied().unwrap_or([0.0; N_BANDS]);
        std::array::from_fn(|b| own[b].max((scatter * row[b] as f64) as f32))
    }

    /// Photosynthetically active radiation: the photon flux between 400 and 700 nm.
    pub fn par(v: &[f32; N_BANDS]) -> f64 {
        v[1..].iter().map(|x| *x as f64).sum()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_default_lamps_strength_is_its_surface_par() {
        assert_eq!(Lamp::default_lamp(1000.0).strength(), 1000.0);
        assert_eq!(Lamp::default_lamp(321.0).strength(), 321.0);
    }

    #[test]
    fn setting_the_strength_scales_every_channel_alike() {
        let mut lamp = Lamp::default_lamp(1000.0);
        lamp.set_strength(1500.0);
        assert!((lamp.strength() - 1500.0).abs() < 1e-9);
        let want = Lamp::default_lamp(1500.0);
        for (a, b) in lamp.channels.iter().zip(&want.channels) {
            assert!((a.max_umol - b.max_umol).abs() < 1e-9, "{}: {} against {}", a.name, a.max_umol, b.max_umol);
            assert_eq!(a.spectrum, b.spectrum);
        }
    }

    #[test]
    fn the_strengths_limits_are_sensible() {
        assert_eq!((LAMP_STRENGTH_MIN, LAMP_STRENGTH_MAX), (100.0, 2000.0));
    }

    use super::*;
    use crate::fields::{Field, N_FIELDS};
    use crate::grid::{CellKind, Grid};
    use crate::params::Params;
    use crate::testutil::pocket_grid;

    /// 30 x 90 cells of 6 mm, water above five rows of sand; `shelf` adds a rock ledge at
    /// x 10..=20, y 25..=26.
    fn tank(shelf: bool) -> Grid {
        let (w, h) = (30, 90);
        let mut kinds = vec![CellKind::Water; w * h];
        for y in 85..h {
            for x in 0..w {
                kinds[y * w + x] = CellKind::Sand;
            }
        }
        if shelf {
            for y in 25..=26 {
                for x in 10..=20 {
                    kinds[y * w + x] = CellKind::Rock;
                }
            }
        }
        Grid::new(w, h, kinds)
    }

    const CLEAN: [f64; N_FIELDS] = [0.0; N_FIELDS];
    const TOP: [f64; N_BANDS] = [100.0; N_BANDS];

    /// The fine cell (x, y) of a field over the fine grid of `g`.
    fn fine(l: &LightField, g: &Grid, x: usize, y: usize) -> [f32; N_BANDS] {
        l.cell[y * g.w * FINE + x]
    }

    #[test]
    fn band_centres() {
        assert_eq!(band_centre_nm(0), 390.0);
        assert_eq!(band_centre_nm(3), 450.0);
        assert_eq!(band_centre_nm(15), 690.0);
    }

    #[test]
    fn the_field_is_on_the_fine_grid() {
        let g = tank(true);
        let o = FineOf(&g);
        assert_eq!((o.w(), o.h()), (60, 180));
        assert!(o.solid(20, 50) && o.solid(41, 53) && !o.solid(42, 53) && !o.solid(20, 49));
        let l = compute_light(&o, &TOP, &CLEAN, &Params::default_params());
        assert_eq!(l.cell.len(), 60 * 180);
        // rock and sand cells hold no light themselves
        assert_eq!(fine(&l, &g, 30, 51), [0.0; N_BANDS]);
        assert_eq!(fine(&l, &g, 5, 175), [0.0; N_BANDS]);
    }

    #[test]
    fn the_field_follows_from_the_profile_alone() {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p);
        let profile = row_profile(180, &TOP, &CLEAN, &p);
        assert_eq!(light_from_profile(&FineOf(&g), &profile, p.light.scatter), l);
        // a profile that is too short leaves the rows it lacks dark and does not panic
        let short = light_from_profile(&FineOf(&g), &profile[..100], p.light.scatter);
        assert_eq!(short.cell[..100 * 60], l.cell[..100 * 60]);
        assert!(short.cell[100 * 60..].iter().all(|c| *c == [0.0; N_BANDS]));
    }

    #[test]
    fn water_column_reddens_last() {
        let g = tank(false);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p);
        let bottom = fine(&l, &g, 30, 160);
        // what the water took, with the lamp's thinning over the 161 fine rows taken out
        let height = p.equipment.lamp_height_m;
        let thinned = 100.0 * spread_share(161.0 * FINE_M, height, REFERENCE_TOP_M) as f32;
        assert!(bottom[3] / thinned > 0.97, "450 nm: {}", bottom[3]);
        assert!((0.60..0.90).contains(&(bottom[15] / thinned)), "690 nm: {}", bottom[15]);
        assert!(fine(&l, &g, 30, 10)[15] > bottom[15]);
    }

    #[test]
    fn lit_water_is_unchanged() {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p);
        let profile = row_profile(180, &TOP, &CLEAN, &p);
        // the water above the shelf: the unshadowed light of each row
        for y in 0..50 {
            for x in [0, 5, 30, 59] {
                assert_eq!(fine(&l, &g, x, y), profile[y], "above the shelf, ({x}, {y})");
            }
        }
        // a tank with nothing in the water: every water cell holds its row's light
        let open = tank(false);
        let l = compute_light(&FineOf(&open), &TOP, &CLEAN, &p);
        for y in 0..170 {
            for x in [0, 17, 59] {
                assert_eq!(fine(&l, &open, x, y), profile[y], "open tank, ({x}, {y})");
            }
        }
    }

    /// The share `f` of the row's light, per band, as a field holds it.
    fn share_of(row: &[f32; N_BANDS], f: f64) -> [f32; N_BANDS] {
        row.map(|v| (f * v as f64) as f32)
    }

    #[test]
    fn the_direct_light_comes_through_snells_window() {
        let slopes = direct_slopes();
        let total: f64 = slopes.iter().map(|(_, w)| w).sum();
        assert!((total - 1.0).abs() < 1e-12);
        // symmetric, strongest straight down, and no slope beyond the window's edge
        let edge = (1.0 / WATER_INDEX).asin().tan();
        for k in 0..SLOPES {
            let (s, w) = slopes[k];
            assert!((s + slopes[SLOPES - 1 - k].0).abs() < 1e-12 && (w - slopes[SLOPES - 1 - k].1).abs() < 1e-12);
            assert!(s.abs() < edge && w > 0.0);
        }
        assert_eq!(slopes[SLOPES / 2].0, 0.0);
        assert!(slopes.iter().all(|(_, w)| *w <= slopes[SLOPES / 2].1));
        // the glass mirrors a ray back into the tank
        assert_eq!(mirrored(3.5, 10), 3.5);
        assert_eq!(mirrored(-1.5, 10), 1.5);
        assert_eq!(mirrored(12.0, 10), 8.0);
        assert_eq!(mirrored(23.0, 10), 3.0);
    }

    #[test]
    fn water_under_an_overhang_gets_the_front_share() {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p);
        let profile = row_profile(180, &TOP, &CLEAN, &p);
        let s = p.light.scatter;
        // right under the shelf no ray of the direct light gets through: the front share
        for x in [24, 30, 37] {
            for y in [54, 56] {
                assert_eq!(fine(&l, &g, x, y), share_of(&profile[y], s), "({x}, {y})");
            }
        }
        // the half shadow: from the middle under the shelf out past its edge the light grows,
        // and it never falls below the front share nor rises above the row's light
        let y = 60;
        let along: Vec<f32> = (8..=30).rev().map(|x| fine(&l, &g, x, y)[3]).collect();
        assert!(along.windows(2).all(|p| p[1] >= p[0]), "{along:?}");
        assert_eq!(fine(&l, &g, 30, y), share_of(&profile[y], s));
        assert!(fine(&l, &g, 18, y)[3] > fine(&l, &g, 30, y)[3] && fine(&l, &g, 18, y)[3] < profile[y][3]);
        assert_eq!(fine(&l, &g, 2, y), profile[y], "far from the shelf the window is clear");
        // far below, the light from the sides of the window reaches under the shelf
        let deep = fine(&l, &g, 30, 160)[3];
        assert!(deep > (s * profile[160][3] as f64) as f32 && deep < profile[160][3]);
    }

    #[test]
    fn water_in_a_cave_gets_the_front_share() {
        // the pocket: a cup of rock open at the top; close it with a lid, and add a chamber
        // with no opening at all
        let open = pocket_grid();
        let p = Params::default_params();
        let (w, h) = (open.w, open.h);
        let mut kinds: Vec<CellKind> = (0..w * h).map(|i| open.kind(i % w, i / w)).collect();
        let is_water = |kinds: &[CellKind], x: usize, y: usize| kinds[y * w + x] == CellKind::Water;
        // the cup's opening: the topmost row where a water cell has rock on both sides
        let (ox, oy) = (0..h)
            .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
            .find(|&(x, y)| {
                is_water(&kinds, x, y)
                    && (0..x).any(|i| kinds[y * w + i] == CellKind::Rock)
                    && (x + 1..w).any(|i| kinds[y * w + i] == CellKind::Rock)
            })
            .expect("the pocket has an opening");
        let inside: Vec<(usize, usize)> =
            (oy + 1..h).take_while(|&y| is_water(&kinds, ox, y)).map(|y| (ox, y)).collect();
        assert!(inside.len() >= 2, "the pocket holds water below its opening");
        for x in 0..w {
            if is_water(&kinds, x, oy) && (0..x).any(|i| kinds[oy * w + i] == CellKind::Rock) {
                // lid over the opening (and over nothing else: stop at the cup's far wall)
                if (x + 1..w).any(|i| kinds[oy * w + i] == CellKind::Rock) {
                    kinds[oy * w + x] = CellKind::Rock;
                }
            }
        }
        let closed = Grid::new(w, h, kinds);
        let l = compute_light(&FineOf(&closed), &TOP, &CLEAN, &p);
        let profile = row_profile(h * FINE, &TOP, &CLEAN, &p);
        for &(x, y) in &inside {
            for (fx, fy) in [(2 * x, 2 * y), (2 * x + 1, 2 * y + 1)] {
                let got = fine(&l, &closed, fx, fy);
                for b in 0..N_BANDS {
                    assert_eq!(got[b], (p.light.scatter * profile[fy][b] as f64) as f32, "({fx}, {fy}) band {b}");
                }
            }
        }
        // with the lid off, the water under the opening gets direct light through it
        let l = compute_light(&FineOf(&open), &TOP, &CLEAN, &p);
        let (x, y) = inside[0];
        let (fx, fy) = (2 * x, 2 * y);
        let got = fine(&l, &open, fx, fy)[3];
        assert!(got > (p.light.scatter * profile[fy][3] as f64) as f32 && got <= profile[fy][3], "{got}");
    }

    /// A layer with one more solid fine cell than its grid gives.
    struct Plus<'a>(FineOf<'a>, usize, usize);
    impl Opaque for Plus<'_> {
        fn w(&self) -> usize {
            self.0.w()
        }
        fn h(&self) -> usize {
            self.0.h()
        }
        fn solid(&self, x: usize, y: usize) -> bool {
            (x, y) == (self.1, self.2) || self.0.solid(x, y)
        }
    }

    #[test]
    fn a_solid_fine_cell_casts_a_shadow() {
        let g = tank(false);
        let p = Params::default_params();
        let o = Plus(FineOf(&g), 11, 40);
        let l = compute_light(&o, &TOP, &CLEAN, &p);
        let profile = row_profile(180, &TOP, &CLEAN, &p);
        assert_eq!(fine(&l, &g, 11, 39), profile[39], "lit above it");
        assert_eq!(fine(&l, &g, 11, 40), [0.0; N_BANDS], "dark in it");
        // right below it the steep rays are blocked; farther down the shadow fades out
        let share = |y: usize| fine(&l, &g, 11, y)[3] / profile[y][3];
        assert!(share(41) < 0.9 && share(41) > p.light.scatter as f32, "{}", share(41));
        assert!(share(41) < share(60) && share(60) < share(160) && share(160) > 0.97, "{} {}", share(60), share(160));
        // beside it, a lesser half shadow; a column well away is not shaded
        assert!(fine(&l, &g, 12, 41)[3] < profile[41][3] && fine(&l, &g, 12, 41)[3] > fine(&l, &g, 11, 41)[3]);
        assert_eq!(fine(&l, &g, 40, 41), profile[41]);
    }

    #[test]
    fn coarsening_averages_the_free_fine_cells() {
        let g = tank(true);
        let p = Params::default_params();
        // one solid fine cell in the environment cell (5, 20): fine (11, 40)
        let o = Plus(FineOf(&g), 11, 40);
        let l = compute_light(&o, &TOP, &CLEAN, &p);
        let c = l.coarsen(&o);
        assert_eq!(c.cell.len(), g.w * g.h);
        for b in 0..N_BANDS {
            let three = [fine(&l, &g, 10, 40), fine(&l, &g, 10, 41), fine(&l, &g, 11, 41)];
            let want = (three.iter().map(|v| v[b] as f64).sum::<f64>() / 3.0) as f32;
            assert_eq!(c.cell[20 * g.w + 5][b], want, "band {b}");
            // an open cell: the mean of its four fine cells, which is the mean of its two rows
            let open = ((fine(&l, &g, 40, 40)[b] as f64 + fine(&l, &g, 40, 41)[b] as f64) / 2.0) as f32;
            assert_eq!(c.cell[20 * g.w + 20][b], open, "band {b}");
        }
        // a rock cell and a sand cell: all four fine cells solid
        assert_eq!(c.cell[25 * g.w + 15], [0.0; N_BANDS]);
        assert_eq!(c.cell[88 * g.w + 3], [0.0; N_BANDS]);
        // the profile on the environment's rows is the coarse light of an open column
        let rows = coarse_profile(&row_profile(180, &TOP, &CLEAN, &p));
        assert_eq!(rows.len(), 90);
        for y in 0..20 {
            assert_eq!(c.cell[y * g.w + 25], rows[y], "row {y}");
        }
        // and the sum over free fine cells counts them
        let (sum, free) = l.sum_free(&o);
        assert_eq!(free, 60 * 180 - 4 * (30 * 5 + 11 * 2) - 1);
        assert!(sum[3] > 0.0);
    }

    /// Parameters whose water takes no light at all, with the lamp `height` m above it.
    fn clear_water(height: f64) -> Params {
        let mut p = Params::default_params();
        p.light.water_abs = [0.0; N_BANDS];
        p.light.cdom_a440 = 0.0;
        p.light.pom_atten = 0.0;
        p.equipment.lamp_height_m = height;
        p
    }

    #[test]
    fn the_lamps_light_thins_with_depth() {
        let mut conc = CLEAN;
        conc[Field::DomRC as usize] = 0.2;
        conc[Field::PomC as usize] = 0.3;
        // fine row 165 ends 0.498 m under the surface, under a lamp 0.21 m above it
        let profile = row_profile(180, &TOP, &conc, &clear_water(0.21));
        assert!(((165 + 1) as f64 * FINE_M - 0.498).abs() < 1e-12);
        for b in 0..N_BANDS {
            let (got, want) = (profile[165][b] as f64, TOP[b] * spread_share(0.498, 0.21, REFERENCE_TOP_M));
            assert!((got / want - 1.0).abs() < 1e-6, "band {b}: {got} vs {want}");
        }
    }

    #[test]
    fn light_never_exceeds_the_surface() {
        for (height, water) in [(0.001, true), (0.21, true), (5.0, true), (0.001, false), (0.21, false), (5.0, false)] {
            let mut p = clear_water(height);
            if water {
                p.light = Params::default_params().light;
            }
            // a tank shallower and one deeper than the reference tank's 180 fine rows
            for h in [40, 180, 400] {
                let profile = row_profile(h, &TOP, &CLEAN, &p);
                assert_eq!(profile.len(), h);
                for b in 0..N_BANDS {
                    let mut above = TOP[b];
                    for (y, row) in profile.iter().enumerate() {
                        let v = row[b] as f64;
                        assert!(v.is_finite() && v > 0.0, "height {height}, row {y}, band {b}: {v}");
                        assert!(v < above, "height {height}, row {y}, band {b}: {v} is not under {above}");
                        above = v;
                    }
                }
            }
        }
    }

    /// The moonlight is the lamp's own blue channels at a low level, so it reaches the water
    /// through `row_profile` like the day's light and thins by the same factor.
    #[test]
    fn moonlight_spreads_like_the_lamp() {
        let p = clear_water(0.21);
        let equip = crate::testutil::small_world(1).equip;
        // two in the morning under a full moon: the schedule is dark, the moonlight is on
        let full_moon = NEW_MOON_UNIX_S + (SYNODIC_DAYS * 86400.0 / 2.0) as i64;
        let moon = equip.lamp_output(2 * 3600, full_moon);
        let noon = equip.lamp_output(12 * 3600, full_moon);
        assert!(moon.iter().sum::<f64>() > 0.0 && moon.iter().sum::<f64>() < 0.05 * noon.iter().sum::<f64>());
        let profile = row_profile(180, &moon, &CLEAN, &p);
        for b in (0..N_BANDS).filter(|b| moon[*b] > 1e-6) {
            let (got, want) = (profile[165][b] as f64, moon[b] * spread_share(0.498, 0.21, REFERENCE_TOP_M));
            assert!((got / want - 1.0).abs() < 1e-6, "band {b}: {got} vs {want}");
        }
    }

    #[test]
    fn a_fine_column_matches_two_coarse_rows() {
        // two fine rows weaken the light as one 6 mm row did: exp(-k · 6 mm)
        let p = Params::default_params();
        let mut conc = CLEAN;
        conc[Field::DomRC as usize] = 0.2;
        conc[Field::PomC as usize] = 0.3;
        let profile = row_profile(180, &TOP, &conc, &p);
        let lp = &p.light;
        for b in 0..N_BANDS {
            let yellow = lp.cdom_a440 * 0.2 * (-lp.cdom_slope * (band_centre_nm(b) - 440.0)).exp();
            let k = lp.water_abs[b] + yellow + lp.pom_atten * 0.3;
            for row in [0usize, 9, 89] {
                let depth = crate::config::CELL_M * (row + 1) as f64;
                let height = p.equipment.lamp_height_m;
                let want = 100.0 * (-k * depth).exp() * spread_share(depth, height, REFERENCE_TOP_M);
                let got = profile[2 * row + 1][b] as f64;
                assert!((got / want - 1.0).abs() < 1e-5, "band {b}, 6 mm row {row}: {got} vs {want}");
            }
        }
    }

    #[test]
    fn yellow_water_eats_blue() {
        let g = tank(false);
        let p = Params::default_params();
        let clear = fine(&compute_light(&FineOf(&g), &TOP, &CLEAN, &p), &g, 30, 160);
        let mut conc = CLEAN;
        conc[Field::DomRC as usize] = 0.5;
        let yellow = fine(&compute_light(&FineOf(&g), &TOP, &conc, &p), &g, 30, 160);
        let (blue_loss, red_loss) = (yellow[3] / clear[3], yellow[12] / clear[12]);
        assert!(blue_loss < red_loss && blue_loss < 0.95, "blue {blue_loss}, red {red_loss}");
    }

    #[test]
    fn cloudy_water_dims_every_band() {
        let g = tank(false);
        let p = Params::default_params();
        let clear = fine(&compute_light(&FineOf(&g), &TOP, &CLEAN, &p), &g, 30, 160);
        let mut conc = CLEAN;
        conc[Field::PomC as usize] = 1.0;
        let cloudy = fine(&compute_light(&FineOf(&g), &TOP, &conc, &p), &g, 30, 160);
        assert!((0..N_BANDS).all(|b| cloudy[b] < clear[b]));
    }

    /// The shelf tank lit from above: its light and row profile on the environment's cells.
    fn lit_shelf() -> (Grid, Params, LightField, Vec<[f32; N_BANDS]>) {
        let g = tank(true);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p).coarsen(&FineOf(&g));
        let profile = coarse_profile(&row_profile(180, &TOP, &CLEAN, &p));
        (g, p, l, profile)
    }

    #[test]
    fn surfaces_take_the_light_of_the_water_above() {
        let (g, p, l, profile) = lit_shelf();
        let top_of_shelf = g.slot(15, 25).unwrap();
        assert_eq!(l.at_slot(&g, top_of_shelf, &p), l.cell[g.w * 24 + 15]);
        assert_eq!(l.at_slot(&g, top_of_shelf, &p), profile[24]);
        // the underside sees the shaded water below it: a scattered share of the front share
        let underside = g.slot(15, 26).unwrap();
        let under = l.at_slot(&g, underside, &p);
        for b in 0..N_BANDS {
            let want = p.light.scatter * l.cell[g.w * 27 + 15][b] as f64;
            assert!((under[b] as f64 / want - 1.0).abs() < 1e-6, "band {b}");
        }
        assert!(under[3] > 0.0 && under[3] < l.cell[g.w * 27 + 15][3]);
    }

    #[test]
    fn a_rock_face_gets_scattered_light_from_the_front() {
        // a block three cells thick, so that its middle row touches no water
        let mut g = tank(true);
        let (w, h) = (g.w, g.h);
        let mut kinds: Vec<CellKind> = (0..w * h).map(|i| g.kind(i % w, i / w)).collect();
        for x in 10..=20 {
            kinds[27 * w + x] = CellKind::Rock;
        }
        g = Grid::new(w, h, kinds);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p).coarsen(&FineOf(&g));
        let profile = coarse_profile(&row_profile(180, &TOP, &CLEAN, &p));
        let hidden = g.slot(15, 26).unwrap();
        assert_eq!(g.water_faces(hidden), 0);
        assert_eq!(l.at_slot(&g, hidden, &p), [0.0; N_BANDS]);
        // the face gets the scattered share of the front light, the back its share of that
        let face = g.face_of(hidden).unwrap();
        let (got, back) = (l.at_surface(&g, &profile, None, face, &p), l.at_surface(&g, &profile, None, hidden, &p));
        for b in 0..N_BANDS {
            let want = p.light.scatter * profile[26][b] as f64;
            assert!((got[b] as f64 / want - 1.0).abs() < 1e-6, "band {b}: {} vs {want}", got[b]);
            let want = want * p.light.back_share;
            assert!((back[b] as f64 / want - 1.0).abs() < 1e-6, "back, band {b}: {} vs {want}", back[b]);
        }
        let inside = g.inside_of(hidden).unwrap();
        assert_eq!(l.at_surface(&g, &profile, None, inside, &p), [0.0; N_BANDS]);
    }

    #[test]
    fn a_rock_face_gets_its_face_share_when_the_shares_are_known() {
        let (g, p, l, profile) = lit_shelf();
        let cfg = crate::config::WorldConfig { length_cells: g.w, depth_m: 0.4, seed: 0 };
        let faces = crate::faces::FaceShares::compute(&g, &cfg, p.light.scatter);
        let underside = g.slot(15, 26).unwrap();
        let share = faces.at(15, 26).unwrap();
        let face = g.face_of(underside).unwrap();
        let (own, got) = (l.at_slot(&g, underside, &p), l.at_surface(&g, &profile, Some(&faces), face, &p));
        for b in 0..N_BANDS {
            assert_eq!(got[b], own[b].max((share * profile[26][b] as f64) as f32), "band {b}");
        }
        // the shelf's underside faces down: less than the even scattered share
        assert!(share < p.light.scatter, "{share}");
    }

    #[test]
    fn rock_under_open_water_keeps_the_light_from_above() {
        let (g, p, l, profile) = lit_shelf();
        let top_of_shelf = g.slot(15, 25).unwrap();
        assert_eq!(l.at_surface(&g, &profile, None, top_of_shelf, &p), l.at_slot(&g, top_of_shelf, &p));
        // under the shelf the shaded water below gives less than the front does
        let underside = g.slot(15, 26).unwrap();
        let face = g.face_of(underside).unwrap();
        let (own, got) = (l.at_slot(&g, underside, &p), l.at_surface(&g, &profile, None, face, &p));
        for b in 0..N_BANDS {
            let front = (p.light.scatter * profile[26][b] as f64) as f32;
            assert_eq!(got[b], own[b].max(front), "band {b}");
        }
        assert!(got[3] > own[3]);
    }

    #[test]
    fn an_inside_is_dark() {
        let (g, p, l, profile) = lit_shelf();
        for slot in g.n_porous()..g.n_porous() + g.n_inside() {
            assert_eq!(l.at_surface(&g, &profile, None, slot, &p), [0.0; N_BANDS], "inside {slot}");
        }
        assert!(g.n_inside() > 0);
    }

    #[test]
    fn deep_sand_is_dark() {
        let (g, p, l, profile) = lit_shelf();
        let deep = g.slot(15, 88).unwrap();
        assert_eq!(l.at_surface(&g, &profile, None, deep, &p), [0.0; N_BANDS]);
        // sand at the bed surface keeps the light of the water above, and no more; the shelf
        // high above takes a little of its direct light
        let bed = g.slot(3, 85).unwrap();
        assert_eq!(l.at_surface(&g, &profile, None, bed, &p), l.at_slot(&g, bed, &p));
        assert_eq!(l.at_slot(&g, bed, &p), l.cell[g.w * 84 + 3]);
        let lit = l.at_slot(&g, bed, &p)[3];
        assert!(lit < profile[84][3] && lit > 0.5 * profile[84][3], "{lit}");
        // sand under the shelf's shadow: the light of the water above it. Sixty fine rows
        // under a shelf in a tank this narrow, the shadow and its mirror images in the glass
        // have spread over the whole bed
        let shaded = g.slot(15, 85).unwrap();
        let got = l.at_surface(&g, &profile, None, shaded, &p);
        assert_eq!(got, l.cell[g.w * 84 + 15]);
        assert!(got[3] > (p.light.scatter * profile[84][3] as f64) as f32 && got[3] < profile[84][3], "{}", got[3]);
    }

    /// A block of coral, 4 fine cells wide and 4 high, in open water: fine columns 20..24,
    /// fine rows 60..64 of the open tank.
    fn coral_block(g: &Grid) -> crate::coral::Occupancy {
        let mut occ = crate::coral::Occupancy::new(g.w * FINE, g.h * FINE);
        for y in 60..64 {
            for x in 20..24 {
                occ.set(g, x, y, crate::coral::CORAL);
            }
        }
        occ
    }

    #[test]
    fn a_coral_cell_casts_a_shadow() {
        let g = tank(false);
        let occ = coral_block(&g);
        let fine = crate::coral::Fine { grid: &g, occ: &occ };
        let p = Params::default_params();
        let l = compute_light(&fine, &TOP, &CLEAN, &p);
        let profile = row_profile(g.h * FINE, &TOP, &CLEAN, &p);
        let fw = g.w * FINE;
        let s = p.light.scatter;
        // above the block the beam, in it nothing, right below it the front share, and
        // farther down the shadow fades as the window's slanting rays pass the block
        assert_eq!(l.cell[59 * fw + 21], profile[59]);
        assert_eq!(l.cell[61 * fw + 21], [0.0; N_BANDS]);
        assert_eq!(l.cell[64 * fw + 21], share_of(&profile[64], s));
        let share = |y: usize| l.cell[y * fw + 21][3] / profile[y][3];
        assert!(share(64) < share(100) && share(100) < share(160) && share(160) < 1.0, "{} {}", share(100), share(160));
        // a column well beside the block is lit all the way down
        assert_eq!(l.cell[70 * fw + 50], profile[70]);
        // and the environment cell half under the block... is the mean of its free fine cells
        let coarse = l.coarsen(&fine);
        assert_eq!(coarse.cell[30 * g.w + 10], [0.0; N_BANDS], "a cell full of coral holds no light");
        assert_eq!(coarse.cell[29 * g.w + 10], coarse_profile(&profile)[29]);
        // without the block nothing is shaded
        let empty = crate::coral::Occupancy::new(fw, g.h * FINE);
        let open = compute_light(&crate::coral::Fine { grid: &g, occ: &empty }, &TOP, &CLEAN, &p);
        assert_eq!(open.cell, compute_light(&FineOf(&g), &TOP, &CLEAN, &p).cell);
    }

    #[test]
    fn a_coral_face_is_lit_like_a_rock_face() {
        let g = tank(false);
        let occ = coral_block(&g);
        let fine = crate::coral::Fine { grid: &g, occ: &occ };
        let p = Params::default_params();
        let l = compute_light(&fine, &TOP, &CLEAN, &p);
        let profile = row_profile(g.h * FINE, &TOP, &CLEAN, &p);
        let s = p.light.scatter;
        // a top cell takes the beam of the water above it
        assert_eq!(l.at_face(&fine, &profile, 21, 60, &p), profile[59]);
        // a side cell: its one water neighbour is lit, it takes the scattered share of it,
        // which is the front share of its own row
        let side = l.at_face(&fine, &profile, 20, 61, &p);
        for b in 0..N_BANDS {
            assert_eq!(side[b], (s * profile[61][b] as f64) as f32, "band {b}");
        }
        // a bottom cell: the water below is in shadow (s x row 64), a share s of that is less
        // than the front share of its own row, which it takes
        let under = l.at_face(&fine, &profile, 21, 63, &p);
        for b in 0..N_BANDS {
            assert_eq!(under[b], (s * profile[63][b] as f64) as f32, "band {b}");
            assert!((s * s * profile[64][b] as f64) < under[b] as f64 || under[b] == 0.0);
        }
        // a top corner has water above and beside: the water above wins
        assert_eq!(l.at_face(&fine, &profile, 20, 60, &p), profile[59]);
    }

    #[test]
    fn an_inner_coral_cell_is_dark() {
        let g = tank(false);
        let occ = coral_block(&g);
        let fine = crate::coral::Fine { grid: &g, occ: &occ };
        let p = Params::default_params();
        let l = compute_light(&fine, &TOP, &CLEAN, &p);
        let profile = row_profile(g.h * FINE, &TOP, &CLEAN, &p);
        for (x, y) in [(21, 61), (22, 61), (21, 62), (22, 62)] {
            assert_eq!(l.at_face(&fine, &profile, x, y, &p), [0.0; N_BANDS], "({x}, {y})");
        }
        // a cell at the tank's edge counts only the neighbours that exist
        let mut edge = crate::coral::Occupancy::new(g.w * FINE, g.h * FINE);
        edge.set(&g, 0, 0, crate::coral::CORAL);
        let fine = crate::coral::Fine { grid: &g, occ: &edge };
        let l = compute_light(&fine, &TOP, &CLEAN, &p);
        let got = l.at_face(&fine, &profile, 0, 0, &p);
        assert!(got[3] > 0.0, "lit from beside and below");
    }

    /// The rule's consequence for sand that sees only shaded water beside it: the scattered
    /// share of the front share, about `scatter²` of its row's light.
    #[test]
    fn sand_under_an_overhang_gets_scatter_squared_of_the_row() {
        let base = tank(false);
        let (w, h) = (base.w, base.h);
        let mut kinds: Vec<CellKind> = (0..w * h).map(|i| base.kind(i % w, i / w)).collect();
        // a ledge over columns 10..=20, a mound of sand at (15, 84) with a stone on it
        for x in 10..=20 {
            kinds[80 * w + x] = CellKind::Rock;
        }
        kinds[84 * w + 15] = CellKind::Sand;
        kinds[83 * w + 15] = CellKind::Rock;
        let g = Grid::new(w, h, kinds);
        let p = Params::default_params();
        let l = compute_light(&FineOf(&g), &TOP, &CLEAN, &p).coarsen(&FineOf(&g));
        let rows = coarse_profile(&row_profile(180, &TOP, &CLEAN, &p));
        let mound = g.slot(15, 84).unwrap();
        assert!(!g.open_above(mound) && g.water_faces(mound) == 2);
        let got = l.at_surface(&g, &rows, None, mound, &p);
        let s = p.light.scatter;
        // (and no more than a trace above it: a few of the window's slanting rays reach the
        // water beside the mound past the ledge's ends)
        for b in 0..N_BANDS {
            let want = s * s * rows[84][b] as f64;
            assert!((0.0..0.01).contains(&(got[b] as f64 / want - 1.0)), "band {b}: {} vs {want}", got[b]);
        }
        // sand with shaded water above it gets the front share itself, and the half shadow's
        // direct light where the ledge's end is near
        let bed = g.slot(12, 85).unwrap();
        let got = l.at_surface(&g, &rows, None, bed, &p);
        for b in 0..N_BANDS {
            let want = s * rows[84][b] as f64;
            assert!((0.0..0.3).contains(&(got[b] as f64 / want - 1.0)), "band {b}: {} vs {want}", got[b]);
        }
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
        assert_eq!(s.levels(3 * 3600), vec![0.0; 5]);
        // half-way between two points, half-way between their levels
        let half = s.levels(8 * 3600 + 900);
        assert!((half[4] - 0.3).abs() < 1e-9, "{half:?}"); // the warm channel half-way up
        assert!((s.levels(9 * 3600 + 1800)[3] - 0.625).abs() < 1e-9); // white ramps until ten
        assert_eq!(s.levels(12 * 3600), vec![1.0; 5]);
        // the day's programme ends in darkness: the moonlight is not part of it
        assert_eq!(s.levels(19 * 3600), vec![0.0; 5]);
        assert_eq!(s.levels(20 * 3600), vec![0.0; 5]);
        assert_eq!(s.levels(23 * 3600 + 1800), vec![0.0; 5]);
        assert_eq!(s.levels(0), vec![0.0; 5]);
    }

    #[test]
    fn a_schedule_eases_between_its_points() {
        let s = Schedule { points: vec![(0, vec![0.0]), (1000, vec![1.0]), (2000, vec![1.0]), (3000, vec![0.0])] };
        // a smoothstep: slow near the points, a straight line's value half-way
        assert!((s.levels(100)[0] - 0.028).abs() < 1e-9);
        assert!((s.levels(500)[0] - 0.5).abs() < 1e-9);
        assert!((s.levels(900)[0] - 0.972).abs() < 1e-9);
        assert_eq!(s.levels(1000)[0], 1.0);
        // no step at a point: the level just before and just after it are close
        assert!((s.levels(999)[0] - s.levels(1001)[0]).abs() < 1e-5);
        assert!(s.levels(2600)[0] < 0.5 && s.levels(2600)[0] > s.levels(2700)[0]);
    }

    #[test]
    fn dawn_and_dusk_are_warm_and_the_blue_hour_is_blue() {
        let lamp = Lamp::default_lamp(500.0);
        let s = default_schedule();
        // the red share of the light (600 to 700 nm) against the blue (420 to 500 nm)
        let red_to_blue = |t: u32| {
            let out = lamp.output(&s.levels(t));
            out[11..].iter().sum::<f64>() / out[2..6].iter().sum::<f64>()
        };
        let noon = red_to_blue(12 * 3600);
        let dawn = red_to_blue(8 * 3600 + 30 * 60);
        let sunset = red_to_blue(18 * 3600);
        let blue_hour = red_to_blue(18 * 3600 + 45 * 60);
        assert!(dawn > 3.0 * noon && sunset > 2.0 * noon, "noon {noon}, dawn {dawn}, sunset {sunset}");
        assert!(blue_hour < sunset, "blue hour {blue_hour}, sunset {sunset}");
        // the tone changes smoothly: from one minute to the next (the light's own step) no band
        // changes by more than 5 % of its noon light
        let full = lamp.output(&s.levels(12 * 3600));
        let mut last = lamp.output(&s.levels(7 * 3600));
        for t in (7 * 3600..20 * 3600).step_by(60) {
            let out = lamp.output(&s.levels(t));
            for b in 0..N_BANDS {
                assert!((out[b] - last[b]).abs() < 0.05 * full[b], "second {t}, band {b}");
            }
            last = out;
        }
    }

    const LUNATION_S: f64 = SYNODIC_DAYS * 86400.0;

    #[test]
    fn the_moon_is_new_at_the_epoch_and_full_half_a_month_on() {
        assert_eq!(moon_age_days(NEW_MOON_UNIX_S), 0.0);
        assert!(moon_lit(NEW_MOON_UNIX_S).abs() < 1e-9);
        let full = NEW_MOON_UNIX_S + (LUNATION_S / 2.0).round() as i64;
        assert!((moon_lit(full) - 1.0).abs() < 1e-9);
        // a quarter of a lunation on, half the disc is lit
        let quarter = NEW_MOON_UNIX_S + (LUNATION_S / 4.0).round() as i64;
        assert!((moon_lit(quarter) - 0.5).abs() < 1e-5);
        // the epoch is 2000-01-06 14:19:34 UTC
        assert_eq!(NEW_MOON_UNIX_S, 946_684_800 + 5 * 86400 + 14 * 3600 + 19 * 60 + 34);
    }

    /// The mean cycle only: no published table of moon phases could be opened on 2026-12-05,
    /// so the dates of real new moons are not checked here (open for the owner).
    #[test]
    fn the_mean_cycle_returns_to_new_moon_after_whole_lunations() {
        for n in [1.0, 100.0, 330.0] {
            let new = NEW_MOON_UNIX_S + (n * LUNATION_S).round() as i64;
            // a rounded second is 2e-12 of the disc at new moon
            assert!(moon_lit(new) < 1e-9, "{n} lunations: {}", moon_lit(new));
            let full = NEW_MOON_UNIX_S + ((n + 0.5) * LUNATION_S).round() as i64;
            assert!((moon_lit(full) - 1.0).abs() < 1e-9, "{n} and a half lunations: {}", moon_lit(full));
        }
    }

    #[test]
    fn the_phase_follows_the_clock_backwards() {
        // a time before the epoch has an age like any other
        let before = NEW_MOON_UNIX_S - 10 * 86400;
        let age = moon_age_days(before);
        assert!((age - (SYNODIC_DAYS - 10.0)).abs() < 1e-9, "{age}");
        assert!(moon_age_days(-5_000_000_000) >= 0.0 && moon_age_days(-5_000_000_000) < SYNODIC_DAYS);
        // a clock moved back ten days gives the phase of the earlier date
        let mut clock = TankClock { start_unix_s: NEW_MOON_UNIX_S + 15 * 86400, utc_offset_min: 120 };
        assert_eq!(clock.unix_s(8640), NEW_MOON_UNIX_S + 16 * 86400, "the offset moves the day, not the moon");
        let now = moon_lit(clock.unix_s(0));
        clock.start_unix_s -= 10 * 86400;
        let then = moon_lit(clock.unix_s(0));
        assert!((then - moon_lit(NEW_MOON_UNIX_S + 5 * 86400)).abs() < 1e-12);
        assert!(now > 0.9 && then < 0.3, "{now} {then}");
    }

    #[test]
    fn the_moons_window_may_wrap_over_midnight() {
        let night = Moonlight { lunar: true, levels: vec![0.02; 4], start_s: 19 * 3600, end_s: 6 * 3600 };
        assert!(night.shines(19 * 3600) && night.shines(23 * 3600) && night.shines(0) && night.shines(6 * 3600 - 1));
        assert!(!night.shines(6 * 3600) && !night.shines(12 * 3600) && !night.shines(19 * 3600 - 1));
        let evening = Moonlight { start_s: 20 * 3600, end_s: 22 * 3600, ..night.clone() };
        assert!(evening.shines(21 * 3600) && !evening.shines(22 * 3600) && !evening.shines(3 * 3600));
        let never = Moonlight { start_s: 5, end_s: 5, ..night };
        assert!(!never.shines(5) && !never.shines(0));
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
        assert_eq!(lamp.channels.len(), 5);
        // the four daylight channels give the surface's light, the warm channel adds its share
        let out = lamp.output(&[1.0, 1.0, 1.0, 1.0, 0.0]);
        assert!((out.iter().sum::<f64>() - 300.0).abs() < 1e-9);
        let warm = lamp.output(&[0.0, 0.0, 0.0, 0.0, 1.0]);
        assert!((warm.iter().sum::<f64>() - WARM_SHARE * 300.0).abs() < 1e-9);
        // amber and deep red: nearly all of it from 560 nm up, peaks in 580..600 and 640..680
        assert!(warm[9..].iter().sum::<f64>() > 0.99 * warm.iter().sum::<f64>());
        assert!(warm[10] > warm[12] && warm[13] > warm[12] && warm[14] > warm[12]);
        for ch in &lamp.channels {
            assert!((ch.spectrum.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        // a reef lamp is blue-heavy: more light below 500 nm than above
        assert!(out[..6].iter().sum::<f64>() > out[6..].iter().sum::<f64>());
        assert_eq!(lamp.output(&[0.0; 5]), [0.0; N_BANDS]);
        let royal_only = lamp.output(&[0.0, 1.0, 0.0, 0.0, 0.0]);
        let peak = (0..N_BANDS).max_by(|a, b| royal_only[*a].partial_cmp(&royal_only[*b]).unwrap()).unwrap();
        assert_eq!(peak, 3); // 440..460 nm
    }
}
