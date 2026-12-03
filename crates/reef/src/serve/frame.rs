//! What viewers are sent: built from a world without changing it.

use std::sync::Arc;

use reef_core::carbonate::solve;
use reef_core::config::DT_S;
use reef_core::fields::Field;
use reef_core::light::{N_BANDS, band_centre_nm};
use reef_core::strain::{Pigment, pigment_absorption};
use reef_core::{Event, World, WorldConfig};
use serde::Serialize;

use super::wire::PROTOCOL;

/// Films are sent every ten minutes of tank time.
const FILMS_EVERY: u64 = 60;
/// Light is sent at most once a minute of tank time.
const LIGHT_EVERY: u64 = 6;
/// How far a lamp channel must move before the light is sent again.
const LAMP_MOVED: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Mode {
    Live,
    FastForward { done: u32, total: u32 },
}

/// The state of the tank after one step, as viewers see it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub step: u64,
    /// Tank time of the step.
    pub unix_s: i64,
    pub mode: Mode,
    pub readings: Readings,
    pub strains: Vec<StrainRow>,
    /// Channel levels 0..1, after the caps.
    pub lamp: Vec<f64>,
    /// Since the previous frame.
    pub events: Vec<Event>,
    /// `n_porous * 16`: transmission of the film per band, 255 = clear.
    pub films: Option<Arc<Vec<u8>>>,
    /// `n_cells * 16`: photon flux per band, 255 = that band's value at the surface under full lamp.
    pub light: Option<Arc<Vec<u8>>>,
    pub storage_error: Option<String>,
    /// Step and lamp levels of the last frame that carried light, this one included.
    pub light_step: u64,
    pub light_lamp: Vec<f64>,
}

/// Open water readings, mol/m³ except temperature, pH and salinity.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Readings {
    pub temp_c: f64,
    pub ph: f64,
    pub o2: f64,
    pub tan: f64,
    pub no2: f64,
    pub no3: f64,
    pub po4: f64,
    pub si: f64,
    pub alk: f64,
    pub ca: f64,
    pub mg: f64,
    pub salinity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StrainRow {
    pub id: u32,
    pub parent: Option<u32>,
    pub abilities: u8,
    pub pigment: Pigment,
    /// mol C.
    pub total_c: f64,
    pub born_step: u64,
}

/// What a viewer is told once, on connecting.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hello {
    pub protocol: u32,
    pub cfg: WorldConfig,
    pub width: usize,
    pub height: usize,
    /// One byte per cell, row-major: 0 water, 1 rock, 2 sand.
    pub kinds: Vec<u8>,
    pub band_centres_nm: [f64; N_BANDS],
    pub lamp_channels: Vec<String>,
    pub max_viewers: usize,
}

impl Frame {
    /// The frame for the world as it is now. `previous` is the last frame built, if any.
    pub fn of(world: &World, previous: Option<&Frame>, mode: Mode, events: Vec<Event>) -> Frame {
        let step = world.step;
        let equip = &world.equip;
        let lamp: Vec<f64> = equip
            .schedule
            .levels(world.clock.second_of_day(step))
            .iter()
            .zip(&equip.lamp_caps)
            .map(|(level, cap)| level * cap)
            .collect();
        let films = match previous {
            Some(_) if !step.is_multiple_of(FILMS_EVERY) => None,
            _ => Some(Arc::new(films(world))),
        };
        let send_light = match previous {
            None => true,
            Some(p) => {
                let moved = lamp.len() != p.light_lamp.len()
                    || lamp.iter().zip(&p.light_lamp).any(|(a, b)| (a - b).abs() > LAMP_MOVED);
                // a step before the last light means a different run: send it again
                moved && step.checked_sub(p.light_step).is_none_or(|d| d >= LIGHT_EVERY)
            }
        };
        let (light, light_step, light_lamp) = match previous {
            Some(p) if !send_light => (None, p.light_step, p.light_lamp.clone()),
            _ => (Some(Arc::new(light(world))), step, lamp.clone()),
        };
        Frame {
            step,
            unix_s: world.clock.start_unix_s + step as i64 * DT_S as i64,
            mode,
            readings: readings(world),
            strains: world
                .reg
                .strains
                .iter()
                .map(|s| StrainRow {
                    id: s.id,
                    parent: s.parent,
                    abilities: s.abilities,
                    pigment: s.pigment,
                    total_c: s.total_c(),
                    born_step: s.born_step,
                })
                .collect(),
            lamp,
            events,
            films,
            light,
            storage_error: None,
            light_step,
            light_lamp,
        }
    }
}

fn readings(world: &World) -> Readings {
    let c = world.conc_pool();
    let p = &world.params.physics;
    let at = |f: Field| c[f as usize];
    Readings {
        temp_c: world.temp_c,
        ph: solve(at(Field::Dic), at(Field::Alk), at(Field::Ca), world.temp_c, p.salinity, p.rho_sw).ph_total,
        o2: at(Field::O2),
        tan: at(Field::Tan),
        no2: at(Field::No2),
        no3: at(Field::No3),
        po4: at(Field::Po4),
        si: at(Field::Si),
        alk: at(Field::Alk),
        ca: at(Field::Ca),
        mg: at(Field::Mg),
        salinity: p.salinity,
    }
}

/// Transmission of the film in every porous slot, per band: `exp(-a C / A)` summed over the
/// strains there, with `A` the slot's face area.
fn films(world: &World) -> Vec<u8> {
    let n = world.grid.n_porous();
    let area = world.volumes().face_m2;
    let mut depth = vec![[0.0f64; N_BANDS]; n];
    for s in world.reg.strains.iter().filter(|s| s.pigment != Pigment::None) {
        let a = pigment_absorption(s.pigment, &world.params);
        for (d, c) in depth.iter_mut().zip(&s.pore_c) {
            if *c > 0.0 {
                for b in 0..N_BANDS {
                    d[b] += a[b] as f64 * c;
                }
            }
        }
    }
    depth.iter().flat_map(|d| d.map(|v| to_byte((-v / area).exp()))).collect()
}

/// Light in every cell, per band, relative to that band at the surface under the full lamp.
fn light(world: &World) -> Vec<u8> {
    let full = world.equip.lamp.output(&vec![1.0; world.equip.lamp.channels.len()]);
    let scale = full.map(|v| if v > 0.0 { 1.0 / v } else { 0.0 });
    world
        .light
        .cell
        .iter()
        .flat_map(|c| std::array::from_fn::<u8, N_BANDS, _>(|b| to_byte(c[b] as f64 * scale[b])))
        .collect()
}

/// 0..1 as 0..255.
fn to_byte(v: f64) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn hello(world: &World, max_viewers: usize) -> Hello {
    Hello {
        protocol: PROTOCOL,
        cfg: world.cfg.clone(),
        width: world.grid.w,
        height: world.grid.h,
        kinds: world.grid.kinds_bytes().to_vec(),
        band_centres_nm: std::array::from_fn(band_centre_nm),
        lamp_channels: world.equip.lamp.channels.iter().map(|c| c.name.clone()).collect(),
        max_viewers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::Params;

    fn world() -> World {
        World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 }, Params::default_params(), 0).unwrap()
    }

    /// Frames for `steps` in order, each built on the one before.
    fn chain(world: &mut World, steps: impl IntoIterator<Item = u64>) -> Vec<Frame> {
        let mut frames: Vec<Frame> = Vec::new();
        for s in steps {
            world.step = s;
            let f = Frame::of(world, frames.last(), Mode::Live, Vec::new());
            frames.push(f);
        }
        frames
    }

    #[test]
    fn frames_can_be_shared_between_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<Frame>();
        shared::<Hello>();
    }

    #[test]
    fn building_a_frame_does_not_change_the_world() {
        let mut w = world();
        w.step();
        let before = w.to_bytes();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        let _ = Frame::of(&w, Some(&first), Mode::FastForward { done: 1, total: 2 }, Vec::new());
        assert_eq!(w.to_bytes(), before);
    }

    #[test]
    fn a_frame_reads_the_tank() {
        let w = world();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(f.step, 0);
        assert_eq!(f.unix_s, 0);
        assert_eq!(f.strains.len(), w.reg.strains.len());
        assert_eq!(f.strains[0].id, w.reg.strains[0].id);
        assert_eq!(f.strains[0].total_c, w.reg.strains[0].total_c());
        assert_eq!(f.lamp.len(), w.equip.lamp.channels.len());
        let r = &f.readings;
        assert!(r.ph > 7.5 && r.ph < 8.6, "pH {}", r.ph);
        assert_eq!(r.salinity, w.params.physics.salinity);
        assert_eq!(r.o2, w.conc_pool()[Field::O2 as usize]);
        assert_eq!(r.temp_c, w.temp_c);
    }

    #[test]
    fn films_come_with_the_first_frame_and_every_sixty_steps() {
        let mut w = world();
        let frames = chain(&mut w, 5..=130);
        let with: Vec<u64> = frames.iter().filter(|f| f.films.is_some()).map(|f| f.step).collect();
        assert_eq!(with, vec![5, 60, 120]);
        assert_eq!(frames[0].films.as_ref().unwrap().len(), w.grid.n_porous() * N_BANDS);
    }

    #[test]
    fn light_is_resent_only_when_the_lamp_moves() {
        let mut w = world();
        // dawn: the lamp ramps up from eight to ten
        let dawn = chain(&mut w, 2880..=3600);
        let lit: Vec<u64> = dawn.iter().filter(|f| f.light.is_some()).map(|f| f.step).collect();
        assert!(lit.len() > 10, "{lit:?}");
        assert!(lit.windows(2).all(|p| p[1] - p[0] >= LIGHT_EVERY), "{lit:?}");
        assert_eq!(dawn[0].light.as_ref().unwrap().len(), w.grid.w * w.grid.h * N_BANDS);
        // steady noon: only the first frame
        let noon = chain(&mut w, 4320..=4500);
        let lit: Vec<u64> = noon.iter().filter(|f| f.light.is_some()).map(|f| f.step).collect();
        assert_eq!(lit, vec![4320]);
        // a frame from before the last light starts over
        w.step = 100;
        assert!(Frame::of(&w, noon.last(), Mode::Live, Vec::new()).light.is_some());
    }

    #[test]
    fn light_is_scaled_to_the_full_lamp_at_the_surface() {
        let mut w = world();
        let noon = chain(&mut w, [4320]);
        let light = noon[0].light.as_ref().unwrap();
        // the light field is still that of midnight
        assert!(light.iter().all(|b| *b == 0));
        w.light = reef_core::light::compute_light(&w.grid, &w.equip.lamp.output(&[1.0; 4]), &w.conc_pool(), &w.params);
        let full = Frame::of(&w, None, Mode::Live, Vec::new());
        let light = full.light.as_ref().unwrap();
        // top row of water: one cell below the surface, nearly all of it
        let top = &light[..N_BANDS];
        assert!(top[5..].iter().all(|b| *b > 240), "{top:?}");
        assert!(light.iter().any(|b| *b < 128));
    }

    #[test]
    fn a_dense_phototroph_film_darkens_its_band() {
        let mut w = world();
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        let a = pigment_absorption(w.reg.strains[i].pigment, &w.params);
        let peak = (0..N_BANDS).max_by(|x, y| a[*x].total_cmp(&a[*y])).unwrap();
        let low = (0..N_BANDS).min_by(|x, y| a[*x].total_cmp(&a[*y])).unwrap();
        // dense enough to stop most of the peak band
        let slot = 7;
        w.reg.strains[i].pore_c[slot] = 3.0 * w.cfg.face_m2() / a[peak] as f64;
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let films = f.films.as_ref().unwrap();
        let px = &films[slot * N_BANDS..(slot + 1) * N_BANDS];
        assert!(px[peak] < 20 && px[peak] < px[low], "{px:?}");
        assert!(px[low] > 200, "{px:?}");
        for (s, other) in films.chunks(N_BANDS).enumerate() {
            if s != slot {
                assert!(other.iter().all(|b| *b == 255), "slot {s}: {other:?}");
            }
        }
    }

    #[test]
    fn hello_describes_the_tank() {
        let w = world();
        let h = hello(&w, 20);
        assert_eq!((h.width, h.height), (150, 180));
        assert_eq!(h.kinds.len(), 27000);
        assert_eq!(h.kinds, w.grid.kinds_bytes());
        assert_eq!(h.band_centres_nm[0], 390.0);
        assert_eq!(h.lamp_channels, vec!["violet", "royal blue", "blue", "white"]);
        assert_eq!(h.max_viewers, 20);
        assert_eq!(h.cfg, w.cfg);
    }
}
