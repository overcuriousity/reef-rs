//! Whether a frag fits a place: whether it can stand there, and how the place's light and
//! current compare with what its species needs (`Needs`). The light is judged at the
//! brightest step of the tank's own lamp schedule, whatever the hour now; the stress light of
//! a species sheet holds for its stated conditions, and the fit is judged at the place.

use crate::config::{FINE, HEIGHT_FINE, Layer};
use crate::coral::Corals;
use crate::coral::frag::Frag;
use crate::coral::needs::Needs;
use crate::flow::Flow;
use crate::grid::CellKind;
use crate::light::{LightField, N_BANDS, light_from_profile, row_profile_under};
use crate::world::World;

/// The light of both layers on the fine grid at the brightest step of the tank's own lamp
/// schedule (the lamp's caps applied, no moonlight), through the open water as it is now
/// and with the shapes as they are. In front of the rock it is the light a coral there gets
/// (`World::held_on_face`): no more than the rock's face receives.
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
        let profile = row_profile_under(HEIGHT_FINE, &top, &world.conc_pool(), &world.params, world.cfg.top_m());
        let scatter = world.params.light.scatter;
        let mut front = light_from_profile(&world.fine(Layer::Front), &profile, scatter);
        // a frag in front of the rock lies against the rock's face and gets no more than it
        let w = world.grid.w * FINE;
        for (i, cell) in front.cell.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            if let Some(face) = world.faces.on_face(x, y, &profile[y]) {
                *cell = std::array::from_fn(|b| cell[b].min(face[b]));
            }
        }
        NoonLight { light: [light_from_profile(&world.fine(Layer::Rock), &profile, scatter), front] }
    }

    /// The largest PAR (µmol photons per m² per s, from 400 nm) over the fine cells a frag of
    /// `species` set at (x, y) of `layer` would take (the 5 cm frag, `frag::shop_frag`); `None` if the
    /// frag has no shape there.
    pub fn par_at(&self, world: &World, species: usize, layer: Layer, x: usize, y: usize) -> Option<f64> {
        let sp = world.corals.species.get(species)?;
        let fine = world.fine(layer);
        let behind = (layer == Layer::Front).then_some(&world.grid);
        let cells = Corals::shape_of(&fine, behind, sp, x, y, Frag::Shop).ok()?.cells;
        self.par_of(layer, fine.occ.w, &cells)
    }

    /// The largest PAR over `cells`, fine cells of `layer` (a fine grid `w` wide); `None` for
    /// no cells.
    pub fn par_of(&self, layer: Layer, w: usize, cells: &[(usize, usize)]) -> Option<f64> {
        let field = &self.light[layer as usize];
        cells.iter().map(|(cx, cy)| LightField::par(&field.cell[cy * w + cx])).reduce(f64::max)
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
pub(crate) fn light_level(par: Option<f64>, needs: &Needs) -> Level {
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
pub(crate) fn flow_level(flow_m_s: f64, needs: &Needs) -> Level {
    if needs.flow_min.is_some_and(|least| flow_m_s >= least) { Level::Ok } else { Level::TooLittle }
}

/// The current's speed at the environment cell of fine cell (x, y) of `layer`, m/s, from the
/// layers' speeds (`World::speeds`). 0 outside the tank.
fn speed(world: &World, speeds: &[Flow; 2], layer: Layer, x: usize, y: usize) -> f64 {
    let (ex, ey) = (x / FINE, y / FINE);
    let g = &world.grid;
    if ex >= g.w || ey >= g.h {
        return 0.0;
    }
    speeds[layer as usize].speed[ey * g.w + ex] as f64
}

/// A frag of `species` (whose needs are `needs`) at fine cell (x, y) of `layer`, in the
/// current's speeds `speeds` (`World::speeds`, which a caller asking often keeps). Reads only.
#[allow(clippy::too_many_arguments)]
pub fn fit(
    world: &World,
    noon: &NoonLight,
    speeds: &[Flow; 2],
    needs: &Needs,
    species: usize,
    layer: Layer,
    x: usize,
    y: usize,
) -> Fit {
    let can_place = world.corals.can_place_shop([&world.grid, &world.front], species, layer, x, y, &world.params);
    let par_noon = noon.par_at(world, species, layer, x, y);
    let flow_m_s = speed(world, speeds, layer, x, y);
    Fit { can_place, par_noon, flow_m_s, light: light_level(par_noon, needs), flow: flow_level(flow_m_s, needs) }
}

/// How many places of both layers can take a frag of a species (`standable`), and of those,
/// how many have light enough and not too much (`lit`), current enough (`swept`), and both;
/// and the brightest noon light (`NoonLight::par_at`) and fastest current among them (0
/// without a standable place). `full`: some place was refused only because the tank holds as
/// many coral patches as it may (`coral.max_patches`).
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
    pub full: bool,
}

/// A place where a shop frag of a species can stand: its layer and fine cell, how its noon
/// light and current compare with the species' needs, and, in the front layer, whether the
/// frag there lies over rock of the rock layer (a cell of it has rock behind it: the picture
/// draws such a colony at the rock's depth, against its face). Always false in the rock layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub layer: Layer,
    pub x: u16,
    pub y: u16,
    pub light: Level,
    pub flow: Level,
    pub over_rock: bool,
}

/// Counts the places over every fine cell of both layers where `Corals::can_place` is `Ok`.
/// Reads only.
pub fn places(world: &World, noon: &NoonLight, needs: &Needs, species: usize) -> Places {
    places_and_spots(world, noon, &world.speeds(), needs, species).0
}

/// `places`, with the places themselves (`Spot`), the rock layer's first, each layer row by
/// row from the top; in the current's speeds `speeds` (`World::speeds`). Reads only.
pub fn places_and_spots(
    world: &World,
    noon: &NoonLight,
    speeds: &[Flow; 2],
    needs: &Needs,
    species: usize,
) -> (Places, Vec<Spot>) {
    let mut out = Places::default();
    let mut spots = Vec::new();
    let grids = [&world.grid, &world.front];
    let n_patches = world.corals.n_patches();
    for layer in [Layer::Rock, Layer::Front] {
        let fine = world.fine(layer);
        let (w, h) = (fine.occ.w, fine.occ.h);
        for y in 0..h {
            for x in 0..w {
                // a frag takes its own cell: most cells fail here, before its shape is made
                if !fine.is_water(x, y) {
                    continue;
                }
                let shape = match world.corals.placeable_shape(
                    grids,
                    species,
                    layer,
                    x,
                    y,
                    &world.params,
                    n_patches,
                    Frag::Shop,
                ) {
                    Ok(shape) => shape,
                    Err(why) => {
                        out.full |= why.starts_with(crate::coral::FULL_TANK);
                        continue;
                    }
                };
                let par = noon.par_of(layer, w, &shape.cells);
                let flow_m_s = speed(world, speeds, layer, x, y);
                let light = light_level(par, needs);
                let flow = flow_level(flow_m_s, needs);
                let over_rock = layer == Layer::Front
                    && shape.cells.iter().any(|(cx, cy)| world.grid.kind(cx / FINE, cy / FINE) == CellKind::Rock);
                spots.push(Spot { layer, x: x as u16, y: y as u16, light, flow, over_rock });
                let lit = light == Level::Ok;
                let swept = flow == Level::Ok;
                out.par_most = out.par_most.max(par.unwrap_or(0.0));
                out.flow_most = out.flow_most.max(flow_m_s);
                out.standable += 1;
                out.lit += u32::from(lit);
                out.swept += u32::from(swept);
                out.both += u32::from(lit && swept);
            }
        }
    }
    (out, spots)
}

/// Frags set for the checks stand at least this far apart, in fine cells (|dx| + |dy|).
pub const CHECK_APART: usize = 16;

/// Where a frag of `species` is set for a check (`tools/place-frags`, and the place the
/// hatchery breeds for, `reef hatch --water`): the highest place of the rock layer that takes
/// one in a current of at least 0.15 m/s (any current if there is none such), among equals the
/// fastest water, at least `CHECK_APART` from every place in `taken`. The current of a place
/// is the fastest at its environment cell or beside it (what a patch there meets). Returns
/// the fine cell and that current in m/s; `None` if no place takes the frag.
pub fn check_place(world: &World, species: usize, taken: &[(usize, usize)]) -> Option<((usize, usize), f64)> {
    let occ = &world.corals.occ[Layer::Rock as usize];
    let (fw, fh) = (occ.w, occ.h);
    let (gw, gh) = (world.grid.w, world.grid.h);
    let speeds = world.speeds();
    let flow_at = |x: usize, y: usize| {
        let (ex, ey) = (x / FINE, y / FINE);
        let mut best = 0.0f32;
        for ny in ey.saturating_sub(1)..=(ey + 1).min(gh - 1) {
            for nx in ex.saturating_sub(1)..=(ex + 1).min(gw - 1) {
                best = best.max(speeds[Layer::Rock as usize].speed[ny * gw + nx]);
            }
        }
        best as f64
    };
    let mut sites: Vec<((usize, usize), f64)> = (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .filter(|(x, y)| taken.iter().all(|(px, py)| px.abs_diff(*x) + py.abs_diff(*y) >= CHECK_APART))
        .filter(|(x, y)| {
            world
                .corals
                .can_place_shop([&world.grid, &world.front], species, Layer::Rock, *x, *y, &world.params)
                .is_ok()
        })
        .map(|(x, y)| ((x, y), flow_at(x, y)))
        .collect();
    if sites.iter().any(|s| s.1 >= 0.15) {
        sites.retain(|s| s.1 >= 0.15);
    }
    sites.sort_by(|p, q| p.0.1.cmp(&q.0.1).then(q.1.total_cmp(&p.1)));
    sites.first().copied()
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
            flow_grow: flow_min,
            temp_max_c: 30.0,
            omega_min: None,
            feeds_on: vec!["particles", "drifting microbes"],
        }
    }

    /// A place of the rock layer where a xenia frag can stand.
    fn standable(w: &World) -> (usize, usize) {
        crate::testutil::shop_site(w, 1, Layer::Rock, 0, 0)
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
        let f = fit(&w, &noon, &w.speeds(), &needs(Some(1.0), None, Some(0.0)), 0, Layer::Rock, x, y);
        let sp = &w.corals.species[0];
        let why = Corals::shape_of(&w.fine(Layer::Rock), None, sp, x, y, Frag::Shop).unwrap_err();
        assert_eq!(f.can_place, Err(why));
        assert_eq!(f.par_noon, None);
        assert_eq!(f.light, Level::TooLittle);
    }

    #[test]
    fn a_dark_place_has_too_little_light() {
        let mut w = coral_world(3);
        w.equip.lamp_caps.iter_mut().for_each(|c| *c = 0.0);
        let (x, y) = standable(&w);
        let f = fit(&w, &NoonLight::of(&w), &w.speeds(), &needs(Some(1.0), None, Some(0.0)), 1, Layer::Rock, x, y);
        assert_eq!(f.can_place, Ok(()));
        assert_eq!(f.par_noon, Some(0.0));
        assert_eq!(f.light, Level::TooLittle);
    }

    #[test]
    fn a_place_brighter_than_the_stress_light_is_too_much() {
        let w = coral_world(3);
        let (x, y) = standable(&w);
        let f = fit(&w, &NoonLight::of(&w), &w.speeds(), &needs(Some(0.5), Some(1.0), Some(0.0)), 1, Layer::Rock, x, y);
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
            let f = fit(&w, &noon, &w.speeds(), &needs(least, most, Some(0.0)), 1, Layer::Rock, x, y);
            assert_eq!((f.light, f.flow), (Level::Ok, Level::Ok), "{least:?} {most:?}");
        }
        // no light is enough for a species without a least light; more current is not too much
        let f = fit(&w, &noon, &w.speeds(), &needs(None, None, Some(1e6)), 1, Layer::Rock, x, y);
        assert_eq!((f.light, f.flow), (Level::TooLittle, Level::TooLittle));
        let ex = (x / FINE, y / FINE);
        assert_eq!(f.flow_m_s, w.speed_rock(ex.0, ex.1) as f64);
        // a front place's current is the front layer's own
        let (fx, fy) = frag_site(&w, 1, Layer::Front, 0, 0);
        let f = fit(&w, &noon, &w.speeds(), &needs(None, None, None), 1, Layer::Front, fx, fy);
        assert_eq!(f.flow_m_s, w.speed_front(fx / FINE, fy / FINE) as f64);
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
                    if w.corals.can_place_shop([&w.grid, &w.front], species, layer, x, y, &w.params).is_ok() {
                        standable += 1;
                        let f = fit(&w, &noon, &w.speeds(), &n, species, layer, x, y);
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
        assert_eq!(places(&full, &noon, &n, 1), Places { full: true, ..Places::default() });
    }

    #[test]
    fn a_full_tank_has_no_place_and_says_it_is_full() {
        let mut w = coral_world(3);
        let noon = NoonLight::of(&w);
        let n = needs(Some(50.0), Some(200.0), Some(0.05));
        let open = places(&w, &noon, &n, 0);
        assert!(open.standable > 0 && !open.full, "{open:?}");
        w.params.coral.max_patches = w.corals.n_patches();
        let full = places(&w, &noon, &n, 0);
        assert_eq!((full.standable, full.full), (0, true));
    }

    #[test]
    fn spots_are_the_standable_cells_with_their_levels() {
        let w = coral_world(3);
        let noon = NoonLight::of(&w);
        let speeds = w.speeds();
        let n = needs(Some(50.0), Some(200.0), Some(0.05));
        for species in 0..2 {
            let (counts, spots) = places_and_spots(&w, &noon, &speeds, &n, species);
            assert_eq!(counts, places(&w, &noon, &n, species));
            assert_eq!(spots.len(), counts.standable as usize);
            let mut want = Vec::new();
            for layer in [Layer::Rock, Layer::Front] {
                let occ = &w.corals.occ[layer as usize];
                for (x, y) in (0..occ.w * occ.h).map(|i| (i % occ.w, i / occ.w)) {
                    if w.corals.can_place_shop([&w.grid, &w.front], species, layer, x, y, &w.params).is_ok() {
                        want.push((layer, x, y));
                    }
                }
            }
            let got: Vec<_> = spots.iter().map(|s| (s.layer, s.x as usize, s.y as usize)).collect();
            assert_eq!(got, want);
            for s in &spots {
                let f = fit(&w, &noon, &speeds, &n, species, s.layer, s.x as usize, s.y as usize);
                assert_eq!((s.light, s.flow), (f.light, f.flow), "{s:?}");
                if s.layer == Layer::Rock {
                    assert!(!s.over_rock);
                }
            }
        }
    }

    #[test]
    fn a_front_spot_against_the_rock_is_over_rock() {
        let w = coral_world(3);
        let noon = NoonLight::of(&w);
        let n = needs(None, None, None);
        let (_, spots) = places_and_spots(&w, &noon, &w.speeds(), &n, 0);
        let over = |s: &Spot| {
            let shape = Corals::shape_of(
                &w.fine(Layer::Front),
                Some(&w.grid),
                &w.corals.species[0],
                s.x as usize,
                s.y as usize,
                Frag::Shop,
            )
            .unwrap();
            shape.cells.iter().any(|(cx, cy)| w.grid.kind(cx / FINE, cy / FINE) == crate::grid::CellKind::Rock)
        };
        let front: Vec<&Spot> = spots.iter().filter(|s| s.layer == Layer::Front).collect();
        assert!(front.iter().any(|s| s.over_rock) && front.iter().any(|s| !s.over_rock));
        assert!(front.iter().all(|s| s.over_rock == over(s)));
    }

    #[test]
    fn making_the_noon_light_does_not_change_the_world() {
        let w = coral_world(3);
        let before = w.clone();
        let noon = NoonLight::of(&w);
        let n = needs(Some(1.0), None, Some(0.0));
        places(&w, &noon, &n, 0);
        fit(&w, &noon, &w.speeds(), &n, 1, Layer::Rock, 10, 10);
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
