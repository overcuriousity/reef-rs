//! What viewers are sent: built from a world without changing it.

use std::sync::Arc;

use reef_core::carbonate::solve;
use reef_core::config::{DT_S, STEPS_PER_DAY};
use reef_core::fields::Field;
use reef_core::light::{N_BANDS, band_centre_nm};
use reef_core::strain::{Pigment, pigment_absorption};
use reef_core::{Event, World, WorldConfig};
use serde::Serialize;

use super::wire::PROTOCOL;

/// Films are sent every ten minutes of tank time: when a multiple of this many steps is crossed.
const FILMS_EVERY: u64 = 60;
/// Light is compared with what viewers hold, and sent, at most once a minute of tank time.
const LIGHT_EVERY: u64 = 6;
/// How far one byte of the light must move before the light is sent again (about 1%).
const LIGHT_MOVED: u8 = 2;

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
    /// Channel levels 0..1, after the caps, at `step`: the levels the next step runs with.
    pub lamp: Vec<f64>,
    /// Since the previous frame.
    pub events: Vec<Event>,
    /// Transmission of the film per band, 255 = clear. Slot-major: the 16 bands of slot 0 in
    /// the order of `Hello::band_centres_nm`, then slot 1, and so on; slot `i` is the `i`-th
    /// cell of `Hello::kinds` that is not water (0), counted in row-major order.
    pub films: Option<Arc<Vec<u8>>>,
    /// Photon flux per band, 255 = that band's value at the surface under full lamp; 0 inside
    /// rock and sand. Cell-major: the 16 bands of cell 0, then cell 1, ...; cell `y * width + x`,
    /// with `y` from the surface (0) down.
    pub light: Option<Arc<Vec<u8>>>,
    pub storage_error: Option<String>,
    /// Whole seconds the tank is behind real time while it catches up in mode `Live`; 0 on
    /// pace (less than a step behind) and during a fast forward. Set by the simulation thread.
    pub behind_s: u64,
    /// The tank's local time, minutes east of UTC, at this step.
    pub utc_offset_minutes: i32,
    /// When the light was last compared with what viewers hold, and what they hold: the light
    /// of the last frame that carried it.
    pub light_checked: u64,
    pub light_held: Arc<Vec<u8>>,
    /// What viewers hold of the films: the films of the last frame that carried them, the
    /// same allocation until the next one. Not sent.
    pub films_held: Arc<Vec<u8>>,
}

/// The pictures part of a frame.
struct Pictures {
    films: Option<Arc<Vec<u8>>>,
    films_held: Arc<Vec<u8>>,
    light: Option<Arc<Vec<u8>>>,
    light_checked: u64,
    light_held: Arc<Vec<u8>>,
}

/// Open water readings: `alk` (total alkalinity) in eq/m³, the other dissolved fields in
/// mol/m³, `temp_c` in °C, `ph` on the total scale, `salinity` in PSU.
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
    /// Seconds of tank time per step.
    pub step_s: u32,
    /// Steps per tank day; a tank day number is `step / steps_per_day`.
    pub steps_per_day: u64,
    /// Photon flux per band at the water surface under the full lamp (all channels at level 1,
    /// caps not applied), µmol/m²/s: what a light byte of 255 stands for.
    pub band_full_umol: [f64; N_BANDS],
    /// `params.light.scatter` and `scatter_reach`, as `LightField::at_slot` and the light field
    /// use them for light that reaches around rock.
    pub scatter: f64,
    pub scatter_reach: f64,
    /// The tank's local time, minutes east of UTC, when the server started; the current one is
    /// in every frame.
    pub utc_offset_minutes: i32,
}

impl Frame {
    /// The frame for the world as it is now. `previous` is the last frame built, if any.
    pub fn of(world: &World, previous: Option<&Frame>, mode: Mode, events: Vec<Event>) -> Frame {
        let step = world.step;
        // Frames may come at any step (a fast forward, a catch-up), so films come whenever a
        // multiple of sixty was crossed since the previous frame, and again when the step went
        // back, as after a stopped fast forward.
        let (films, films_held) = match previous {
            Some(p) if step >= p.step && step / FILMS_EVERY == p.step / FILMS_EVERY => (None, p.films_held.clone()),
            _ => {
                let now = Arc::new(films(world));
                (Some(now.clone()), now)
            }
        };
        // The world recomputes its light field only now and then, and a command may change the
        // lamp in between, so the light is judged by what it is, not by the lamp's levels.
        let (light, light_checked, light_held) = match previous {
            // a step before the previous frame's means a different run, as after a rollback
            Some(p) if step >= p.step => {
                if step < p.light_checked + LIGHT_EVERY {
                    (None, p.light_checked, p.light_held.clone())
                } else {
                    let now = light(world);
                    let moved = now.len() != p.light_held.len()
                        || now.iter().zip(p.light_held.iter()).any(|(a, b)| a.abs_diff(*b) >= LIGHT_MOVED);
                    if moved {
                        let now = Arc::new(now);
                        (Some(now.clone()), step, now)
                    } else {
                        (None, step, p.light_held.clone())
                    }
                }
            }
            _ => {
                let now = Arc::new(light(world));
                (Some(now.clone()), step, now)
            }
        };
        Frame::assemble(world, mode, events, Pictures { films, films_held, light, light_checked, light_held })
    }

    /// The frame for the world as it is now, carrying no pictures and computing none: viewers
    /// keep what `held` says they hold (its `films_held`, `light_held` and `light_checked`).
    /// The next frame with pictures is to be built against `held`, so that a films boundary
    /// crossed meanwhile is still sent.
    pub fn without_pictures(world: &World, mode: Mode, events: Vec<Event>, held: &Frame) -> Frame {
        let pictures = Pictures {
            films: None,
            films_held: held.films_held.clone(),
            light: None,
            light_checked: held.light_checked,
            light_held: held.light_held.clone(),
        };
        Frame::assemble(world, mode, events, pictures)
    }

    fn assemble(world: &World, mode: Mode, events: Vec<Event>, pictures: Pictures) -> Frame {
        let step = world.step;
        let equip = &world.equip;
        let lamp: Vec<f64> = equip
            .schedule
            .levels(world.clock.second_of_day(step))
            .iter()
            .zip(&equip.lamp_caps)
            .map(|(level, cap)| level * cap)
            .collect();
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
            films: pictures.films,
            light: pictures.light,
            storage_error: None,
            behind_s: 0,
            utc_offset_minutes: world.clock.utc_offset_min,
            light_checked: pictures.light_checked,
            light_held: pictures.light_held,
            films_held: pictures.films_held,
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
    let area = world.cfg.face_m2();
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

/// Photon flux per band at the surface with every channel at level 1, caps not applied.
fn full_lamp(world: &World) -> [f64; N_BANDS] {
    world.equip.lamp.output(&vec![1.0; world.equip.lamp.channels.len()])
}

/// Light in every cell, per band, relative to that band at the surface under the full lamp.
fn light(world: &World) -> Vec<u8> {
    let full = full_lamp(world);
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
        step_s: DT_S as u32,
        steps_per_day: STEPS_PER_DAY,
        band_full_umol: full_lamp(world),
        scatter: world.params.light.scatter,
        scatter_reach: world.params.light.scatter_reach,
        utc_offset_minutes: world.clock.utc_offset_min,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::Params;
    use reef_core::light::compute_light;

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

    /// As `chain`, with the light field recomputed as the world's step does: every sixth step,
    /// for the lamp at that step. Much faster than stepping.
    fn chain_lit(world: &mut World, steps: impl IntoIterator<Item = u64>) -> Vec<Frame> {
        let mut frames: Vec<Frame> = Vec::new();
        for s in steps {
            if s > 0 && (s - 1).is_multiple_of(6) {
                let top = world.equip.lamp_output(world.clock.second_of_day(s - 1));
                world.light = compute_light(&world.grid, &top, &world.conc_pool(), &world.params);
            }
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

    fn with_films(frames: &[Frame]) -> Vec<u64> {
        frames.iter().filter(|f| f.films.is_some()).map(|f| f.step).collect()
    }

    #[test]
    fn films_come_where_a_multiple_of_sixty_is_crossed_between_frames() {
        // frames at arbitrary steps, as in a fast forward or a catch-up
        let mut w = world();
        let frames = chain(&mut w, [0, 59, 61, 100, 400, 410, 410]);
        assert_eq!(with_films(&frames), vec![0, 61, 400]);
        // what viewers hold is the films of the last frame that carried them
        for f in &frames {
            let last = frames.iter().filter(|g| g.step <= f.step && g.films.is_some()).last().unwrap();
            assert!(Arc::ptr_eq(&f.films_held, last.films.as_ref().unwrap()), "step {}", f.step);
        }
    }

    #[test]
    fn films_are_resent_when_the_step_goes_back() {
        let mut w = world();
        let mut frames = chain(&mut w, [0, 61, 100]);
        // within the same sixty steps, but earlier: as after a stopped fast forward
        w.step = 70;
        frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        assert_eq!(with_films(&frames), vec![0, 61, 70]);
        assert!(Arc::ptr_eq(&frames[3].films_held, frames[3].films.as_ref().unwrap()));
    }

    #[test]
    fn light_is_resent_only_when_the_lamp_moves() {
        let mut w = world();
        // dawn: the lamp ramps up from eight to ten
        let dawn = chain_lit(&mut w, 2880..=3600);
        let lit: Vec<u64> = dawn.iter().filter(|f| f.light.is_some()).map(|f| f.step).collect();
        assert!(lit.len() > 10, "{lit:?}");
        assert!(lit.windows(2).all(|p| p[1] - p[0] >= LIGHT_EVERY), "{lit:?}");
        assert_eq!(dawn[0].light.as_ref().unwrap().len(), w.grid.w * w.grid.h * N_BANDS);
        // steady noon, once the light field has caught up with the full lamp: only the first frame
        chain_lit(&mut w, 4300..4320);
        let noon = chain_lit(&mut w, 4320..=4500);
        let lit: Vec<u64> = noon.iter().filter(|f| f.light.is_some()).map(|f| f.step).collect();
        assert_eq!(lit, vec![4320]);
    }

    #[test]
    fn light_is_resent_when_the_step_goes_back() {
        let mut w = world();
        let noon = chain_lit(&mut w, 4320..=4400);
        // the same lamp, earlier: as after a rollback
        let back = chain_lit(&mut w, [4390]);
        let f = Frame::of(&w, noon.last(), Mode::Live, Vec::new());
        assert!(f.light.is_some());
        assert_eq!(f.light, back[0].light);
        assert_eq!(f.light_checked, 4390);
    }

    /// The light a viewer holds after these frames: the last one sent.
    fn held(frames: &[Frame]) -> Arc<Vec<u8>> {
        frames.iter().rev().find_map(|f| f.light.clone()).expect("the first frame carries light")
    }

    #[test]
    fn a_lamp_change_between_recomputes_reaches_the_viewer() {
        // noon, lamp steady
        let mut w = World::create(
            WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 },
            Params::default_params(),
            12 * 3600,
        )
        .unwrap();
        let mut frames = vec![Frame::of(&w, None, Mode::Live, Vec::new())];
        for _ in 0..9 {
            w.step();
            frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        }
        // mid interval: the light field is still the one computed at step 6
        assert_eq!(w.step % 6, 3);
        for channel in 0..4 {
            w.apply(reef_core::Command::SetLampLevelCap { channel, cap: 0.5 }).unwrap();
        }
        let changed = w.step;
        for _ in 0..12 {
            w.step();
            frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        }
        let new_light: Vec<&Frame> = frames.iter().filter(|f| f.light.is_some() && f.step > changed + 3).collect();
        assert!(!new_light.is_empty(), "no light sent after the next recompute");
        // what the viewer holds is the light as it is now
        assert_eq!(*held(&frames), light(&w));
    }

    #[test]
    fn light_is_scaled_to_the_full_lamp_at_the_surface() {
        let mut w = world();
        let noon = chain(&mut w, [4320]);
        let light = noon[0].light.as_ref().unwrap();
        // the light field is still that of midnight
        assert!(light.iter().all(|b| *b == 0));
        w.light = compute_light(&w.grid, &w.equip.lamp.output(&[1.0; 4]), &w.conc_pool(), &w.params);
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

    #[test]
    fn a_frame_carries_the_current_utc_offset() {
        let mut w = world();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(first.utc_offset_minutes, 0);
        w.apply(reef_core::Command::SetUtcOffset { minutes: -330 }).unwrap();
        let next = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        assert_eq!(next.utc_offset_minutes, -330);
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &first);
        assert_eq!(bare.utc_offset_minutes, -330);
    }

    #[test]
    fn hello_tells_the_view_what_full_light_is() {
        let mut w = world();
        // caps do not change what full light is: the light picture is scaled to all levels 1
        w.apply(reef_core::Command::SetLampLevelCap { channel: 3, cap: 0.25 }).unwrap();
        w.apply(reef_core::Command::SetUtcOffset { minutes: 90 }).unwrap();
        let h = hello(&w, 20);
        assert_eq!(h.band_full_umol, w.equip.lamp.output(&[1.0; 4]));
        assert!(h.band_full_umol.iter().all(|v| *v >= 0.0) && h.band_full_umol.iter().any(|v| *v > 0.0));
        assert_eq!(h.scatter, w.params.light.scatter);
        assert_eq!(h.scatter_reach, w.params.light.scatter_reach);
        assert_eq!(h.utc_offset_minutes, 90);
    }
}
