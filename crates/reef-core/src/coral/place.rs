//! Whether a frag fits a place: whether it can stand there, and how the place's light and
//! current compare with what its species needs (`Needs`). The light is judged at the
//! brightest step of the tank's own lamp schedule, whatever the hour now; the stress light of
//! a species sheet holds for its stated conditions, and the fit is judged at the place.

use crate::config::{FINE, HEIGHT_FINE, Layer};
use crate::coral::Corals;
use crate::coral::needs::Needs;
use crate::flow::row_speed_open;
use crate::light::{LightField, N_BANDS, light_from_profile, row_profile};
use crate::world::World;

/// The light of both layers on the fine grid at the brightest step of the tank's own lamp
/// schedule (the lamp's caps applied, no moonlight), through the open water as it is now
/// and with the shapes as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct NoonLight {
    /// Per layer (`Layer as usize`), photon flux per band in every fine cell.
    pub light: [LightField; 2],
}

/// PAR of a lamp output: the bands from 400 nm.
fn par(top: &[f64; N_BANDS]) -> f64 {
    top[1..].iter().sum()
}

impl NoonLight {
    /// The schedule joins its points with straight lines, so its brightest step is at one of
    /// them. Reads only.
    pub fn of(world: &World) -> NoonLight {
        let e = &world.equip;
        let top = e
            .schedule
            .points
            .iter()
            .map(|(second, _)| {
                let levels: Vec<f64> =
                    e.schedule.levels(*second).iter().zip(&e.lamp_caps).map(|(level, cap)| level * cap).collect();
                e.lamp.output(&levels)
            })
            .max_by(|a, b| par(a).total_cmp(&par(b)))
            .unwrap_or([0.0; N_BANDS]);
        let profile = row_profile(HEIGHT_FINE, &top, &world.conc_pool(), &world.params);
        let scatter = world.params.light.scatter;
        NoonLight {
            light: [
                light_from_profile(&world.fine(Layer::Rock), &profile, scatter),
                light_from_profile(&world.fine(Layer::Front), &profile, scatter),
            ],
        }
    }

    /// The largest PAR (µmol photons per m² per s, from 400 nm) over the fine cells a frag of
    /// `species` set at (x, y) of `layer` would take (`Corals::frag_shape`); `None` if the
    /// frag has no shape there.
    pub fn par_at(&self, world: &World, species: usize, layer: Layer, x: usize, y: usize) -> Option<f64> {
        let sp = world.corals.species.get(species)?;
        let fine = world.fine(layer);
        let behind = (layer == Layer::Front).then_some(&world.grid);
        let (cells, _, _) = Corals::frag_shape(&fine, behind, sp, x, y).ok()?;
        let field = &self.light[layer as usize];
        cells.iter().map(|(cx, cy)| LightField::par(&field.cell[cy * fine.occ.w + cx])).reduce(f64::max)
    }
}

/// How a place's light or current compares with a need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    TooLittle,
    Ok,
    TooMuch,
}

/// A frag at a place: whether it can stand there (`Corals::can_place`, with its reason), the
/// place's noon light (`NoonLight::par_at`) and current, and how they compare with the needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub can_place: Result<(), String>,
    pub par_noon: Option<f64>,
    /// m/s.
    pub flow_m_s: f64,
    pub light: Level,
    pub flow: Level,
}

/// Light is enough from `par_min` to `par_stress` inclusive: never with no `par_min`, with
/// no upper end with no `par_stress`. No shape, no light.
fn light_level(par: Option<f64>, needs: &Needs) -> Level {
    let par = par.unwrap_or(0.0);
    if needs.par_stress.is_some_and(|most| par > most) {
        Level::TooMuch
    } else if needs.par_min.is_some_and(|least| par >= least) {
        Level::Ok
    } else {
        Level::TooLittle
    }
}

/// Current is enough at or above `flow_min`; more is never too much.
fn flow_level(flow_m_s: f64, needs: &Needs) -> Level {
    if needs.flow_min.is_some_and(|least| flow_m_s >= least) { Level::Ok } else { Level::TooLittle }
}

/// The current's speed at the environment cell of fine cell (x, y), m/s; in the front layer
/// its row's (`rows`: `row_speed_open` of the rock layer). 0 outside the tank.
fn speed(world: &World, rows: &[f64], layer: Layer, x: usize, y: usize) -> f64 {
    let (ex, ey) = (x / FINE, y / FINE);
    let g = &world.grid;
    if ex >= g.w || ey >= g.h {
        return 0.0;
    }
    match layer {
        Layer::Rock => world.flow.speed[ey * g.w + ex] as f64,
        Layer::Front => rows[ey],
    }
}

/// A frag of `species` (whose needs are `needs`) at fine cell (x, y) of `layer`. Reads only.
pub fn fit(world: &World, noon: &NoonLight, needs: &Needs, species: usize, layer: Layer, x: usize, y: usize) -> Fit {
    let can_place = world.corals.can_place([&world.grid, &world.front], species, layer, x, y, &world.params);
    let par_noon = noon.par_at(world, species, layer, x, y);
    let rows = match layer {
        Layer::Rock => Vec::new(),
        Layer::Front => row_speed_open(&world.grid, &world.flow, &world.filled(Layer::Rock)),
    };
    let flow_m_s = speed(world, &rows, layer, x, y);
    Fit { can_place, par_noon, flow_m_s, light: light_level(par_noon, needs), flow: flow_level(flow_m_s, needs) }
}

/// How many places of both layers can take a frag of a species (`standable`), and of those,
/// how many have light enough and not too much (`lit`), current enough (`swept`), and both;
/// and the brightest noon light (`NoonLight::par_at`) and fastest current among them (0
/// without a standable place).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Places {
    pub standable: u32,
    pub lit: u32,
    pub swept: u32,
    pub both: u32,
    /// µmol photons per m² per s.
    pub par_most: f64,
    /// m/s.
    pub flow_most: f64,
}

/// Counts the places over every fine cell of both layers where `Corals::can_place` is `Ok`.
/// Reads only.
pub fn places(world: &World, noon: &NoonLight, needs: &Needs, species: usize) -> Places {
    let mut out = Places::default();
    let grids = [&world.grid, &world.front];
    let n_patches = world.corals.n_patches();
    let rows = row_speed_open(&world.grid, &world.flow, &world.filled(Layer::Rock));
    for layer in [Layer::Rock, Layer::Front] {
        let fine = world.fine(layer);
        let (w, h) = (fine.occ.w, fine.occ.h);
        for y in 0..h {
            for x in 0..w {
                // a frag takes its own cell: most cells fail here, before its shape is made
                if !fine.is_water(x, y)
                    || world.corals.can_place_beside(grids, species, layer, x, y, &world.params, n_patches).is_err()
                {
                    continue;
                }
                let par = noon.par_at(world, species, layer, x, y);
                let flow_m_s = speed(world, &rows, layer, x, y);
                let lit = light_level(par, needs) == Level::Ok;
                let swept = flow_level(flow_m_s, needs) == Level::Ok;
                out.par_most = out.par_most.max(par.unwrap_or(0.0));
                out.flow_most = out.flow_most.max(flow_m_s);
                out.standable += 1;
                out.lit += u32::from(lit);
                out.swept += u32::from(swept);
                out.both += u32::from(lit && swept);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::CellKind;
    use crate::testutil::{coral_world, frag_site};

    /// Needs with these light bounds and current, as a species' needs read.
    fn needs(par_min: Option<f64>, par_stress: Option<f64>, flow_min: Option<f64>) -> Needs {
        Needs {
            par_min,
            par_stress,
            flow_min,
            temp_max_c: 30.0,
            omega_min: None,
            feeds_on: vec!["particles", "drifting microbes"],
        }
    }

    /// A place of the rock layer where a xenia frag can stand.
    fn standable(w: &World) -> (usize, usize) {
        frag_site(w, 1, Layer::Rock, 0, 0)
    }

    #[test]
    fn a_place_in_rock_cannot_take_a_frag() {
        let w = coral_world(3);
        let noon = NoonLight::of(&w);
        let fw = w.corals.occ[0].w;
        let (x, y) = (0..fw * HEIGHT_FINE)
            .map(|i| (i % fw, i / fw))
            .find(|(x, y)| w.grid.kind(x / FINE, y / FINE) == CellKind::Rock)
            .unwrap();
        let f = fit(&w, &noon, &needs(Some(1.0), None, Some(0.0)), 0, Layer::Rock, x, y);
        let sp = &w.corals.species[0];
        let why = Corals::frag_shape(&w.fine(Layer::Rock), None, sp, x, y).unwrap_err();
        assert_eq!(f.can_place, Err(why));
        assert_eq!(f.par_noon, None);
        assert_eq!(f.light, Level::TooLittle);
    }

    #[test]
    fn a_dark_place_has_too_little_light() {
        let mut w = coral_world(3);
        w.equip.lamp_caps.iter_mut().for_each(|c| *c = 0.0);
        let (x, y) = standable(&w);
        let f = fit(&w, &NoonLight::of(&w), &needs(Some(1.0), None, Some(0.0)), 1, Layer::Rock, x, y);
        assert_eq!(f.can_place, Ok(()));
        assert_eq!(f.par_noon, Some(0.0));
        assert_eq!(f.light, Level::TooLittle);
    }

    #[test]
    fn a_place_brighter_than_the_stress_light_is_too_much() {
        let w = coral_world(3);
        let (x, y) = standable(&w);
        let f = fit(&w, &NoonLight::of(&w), &needs(Some(0.5), Some(1.0), Some(0.0)), 1, Layer::Rock, x, y);
        assert!(f.par_noon.unwrap() > 1.0);
        assert_eq!(f.light, Level::TooMuch);
    }

    #[test]
    fn a_place_between_is_ok() {
        let w = coral_world(3);
        let (x, y) = standable(&w);
        let noon = NoonLight::of(&w);
        let par = noon.par_at(&w, 1, Layer::Rock, x, y).unwrap();
        // both ends are inclusive
        for (least, most) in [(Some(1.0), None), (Some(par), Some(par)), (Some(1.0), Some(1e6))] {
            let f = fit(&w, &noon, &needs(least, most, Some(0.0)), 1, Layer::Rock, x, y);
            assert_eq!((f.light, f.flow), (Level::Ok, Level::Ok), "{least:?} {most:?}");
        }
        // no light is enough for a species without a least light; more current is not too much
        let f = fit(&w, &noon, &needs(None, None, Some(1e6)), 1, Layer::Rock, x, y);
        assert_eq!((f.light, f.flow), (Level::TooLittle, Level::TooLittle));
        let ex = (x / FINE, y / FINE);
        assert_eq!(f.flow_m_s, w.flow.speed[ex.1 * w.grid.w + ex.0] as f64);
        // a front place's current is its row's
        let (fx, fy) = frag_site(&w, 1, Layer::Front, 0, 0);
        let f = fit(&w, &noon, &needs(None, None, None), 1, Layer::Front, fx, fy);
        let rows = row_speed_open(&w.grid, &w.flow, &w.filled(Layer::Rock));
        assert_eq!(f.flow_m_s, rows[fy / FINE]);
    }

    #[test]
    fn noon_light_does_not_depend_on_the_hour() {
        let night = coral_world(3);
        let mut noon = night.clone();
        noon.shift_clock(12 * 3600);
        noon.relight(&noon.lamp_at(noon.step));
        assert!(LightField::par(&noon.light_profile[10]) > LightField::par(&night.light_profile[10]), "the lamp is on");
        let (x, y) = standable(&night);
        let at_night = NoonLight::of(&night).par_at(&night, 1, Layer::Rock, x, y).unwrap();
        assert!(at_night > 0.0);
        assert_eq!(NoonLight::of(&noon).par_at(&noon, 1, Layer::Rock, x, y), Some(at_night));
    }

    #[test]
    fn places_count_only_standable_cells() {
        let w = coral_world(3);
        let noon = NoonLight::of(&w);
        let n = needs(Some(50.0), Some(200.0), Some(0.05));
        for species in 0..2 {
            let p = places(&w, &noon, &n, species);
            let (mut standable, mut par_most, mut flow_most) = (0, 0.0f64, 0.0f64);
            for layer in [Layer::Rock, Layer::Front] {
                let occ = &w.corals.occ[layer as usize];
                for (x, y) in (0..occ.w * occ.h).map(|i| (i % occ.w, i / occ.w)) {
                    if w.corals.can_place([&w.grid, &w.front], species, layer, x, y, &w.params).is_ok() {
                        standable += 1;
                        let f = fit(&w, &noon, &n, species, layer, x, y);
                        par_most = par_most.max(f.par_noon.unwrap());
                        flow_most = flow_most.max(f.flow_m_s);
                    }
                }
            }
            assert!(p.standable > 0);
            assert_eq!(p.standable, standable);
            assert_eq!((p.par_most, p.flow_most), (par_most, flow_most));
            assert!(par_most > 0.0 && flow_most > 0.0);
            assert!(p.both <= p.lit && p.both <= p.swept && p.lit <= p.standable && p.swept <= p.standable, "{p:?}");
        }
        // no place to stand: nothing to be brightest or fastest
        let mut full = w.clone();
        full.params.coral.max_patches = 0;
        assert_eq!(places(&full, &noon, &n, 1), Places::default());
    }

    #[test]
    fn making_the_noon_light_does_not_change_the_world() {
        let w = coral_world(3);
        let before = w.clone();
        let noon = NoonLight::of(&w);
        let n = needs(Some(1.0), None, Some(0.0));
        places(&w, &noon, &n, 0);
        fit(&w, &noon, &n, 1, Layer::Rock, 10, 10);
        assert_eq!(w.to_bytes(), before.to_bytes());
        assert_eq!((&w.light, &w.light_front), (&before.light, &before.light_front));
    }

    /// The time `places` takes on the reference tank, both species (step 4 of the plan).
    #[test]
    #[ignore = "long: makes the reference tank (its flow field takes a quarter of a minute)"]
    fn long_places_on_the_reference_tank_is_timed() {
        let mut w = World::create(crate::config::WorldConfig::reference(7), crate::params::Params::default_params(), 0)
            .unwrap();
        let fs = |w: &World, s, l| frag_site(w, s, l, 0, 0);
        for (s, l) in [(0, Layer::Rock), (1, Layer::Rock), (1, Layer::Front)] {
            let (x, y) = fs(&w, s, l);
            w.add_frag(s, 0, l, x, y).unwrap();
        }
        let start = std::time::Instant::now();
        let noon = NoonLight::of(&w);
        let noon_s = start.elapsed().as_secs_f64();
        for species in 0..2 {
            let start = std::time::Instant::now();
            let n = w.corals.species[species].needs(&w.params);
            let needs_s = start.elapsed().as_secs_f64();
            let start = std::time::Instant::now();
            let p = places(&w, &noon, &n, species);
            let name = &w.corals.species[species].name;
            println!("{name}: {p:?} in {:.3} s; its needs in {needs_s:.3} s", start.elapsed().as_secs_f64());
        }
        println!("noon light: {noon_s:.3} s");
    }
}
