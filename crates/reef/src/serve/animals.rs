//! The animals picture (tag 7): where every animal is, for the viewers to draw.

use reef_core::World;
use reef_core::animal::{Animal, Animals, Layer3, berghia};

/// The most swarm animals a picture holds; beyond it those with the highest ids are left out.
/// Foragers are always sent.
pub const MAX_ANIMALS_SENT: usize = 20_000;

/// Bytes per animal in the picture.
pub const ANIMAL_BYTES: usize = 12;

/// The animals picture of the world (see `wire`).
pub fn picture(world: &World) -> Vec<u8> {
    picture_of(&world.animals, MAX_ANIMALS_SENT)
}

/// The animals picture of `animals`, at most `cap` of the swarm's and every forager after them:
/// `u32 n`, then per animal `id: u32` (its low 32 bits), `x: u16`, `y: u16` (tenths of a fine
/// cell, clamped to the u16 range), `species: u8`, `layer: u8` (0 rock, 1 front, 2 back, 3 a
/// forager on the front glass, 4 an animal on the rock's front face), `stage: u8`, `flags: u8` (bit 0: on a surface; bits 1 to 4: the
/// heading in 16 steps, `round(heading / 2π · 16) mod 16`), all little-endian, in the order of
/// the tank's lists. Then the crabs: `u32 m`, and per crab, in forager order, `id: u32` and
/// `state: u8` (`crab_state`). Then the fish the same way: `u32 k`, and per fish `id: u32`, `state: u8`
/// (`fish_state`) and `length: u8`, mm. Then the slugs: `u32 s`, and per slug `id: u32`, `state: u8` (`slug_state`),
/// `length: u8`, mm, and `brown: u8` (255 just fed, 0 two and a half days after). Last their egg spirals: `u32 e`, and
/// per spiral `x: u16`, `y: u16`, `layer: u8` as above and `across: u8`, mm.
pub fn picture_of(animals: &Animals, cap: usize) -> Vec<u8> {
    let list = &animals.list;
    // over the cap: the lowest ids, kept in list order
    let limit = if list.len() > cap {
        let mut ids: Vec<u64> = list.iter().map(|a| a.id).collect();
        ids.select_nth_unstable(cap - 1);
        Some(ids[cap - 1])
    } else {
        None
    };
    let kept = list.iter().filter(|a| limit.is_none_or(|l| a.id <= l));
    let n = list.len().min(cap) + animals.foragers.len();
    let mut out = Vec::with_capacity(4 + n * ANIMAL_BYTES);
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for a in kept {
        put(&mut out, a);
    }
    for f in &animals.foragers {
        put(&mut out, &f.a);
    }
    let crabs: Vec<_> = animals.foragers.iter().filter_map(|f| Some((f.a.id, f.crab.as_deref()?))).collect();
    out.extend_from_slice(&(crabs.len() as u32).to_le_bytes());
    for (id, crab) in crabs {
        out.extend_from_slice(&(id as u32).to_le_bytes());
        out.push(crab_state(crab));
    }
    let fish: Vec<_> = animals.foragers.iter().filter_map(|f| Some((&f.a, f.fish.as_deref()?))).collect();
    out.extend_from_slice(&(fish.len() as u32).to_le_bytes());
    for (a, state) in fish {
        let mm = animals.defs.get(usize::from(a.species)).map_or(0.0, |d| reef_core::animal::gramma::length_mm(d, a.c));
        out.extend_from_slice(&(a.id as u32).to_le_bytes());
        out.extend_from_slice(&[fish_state(state), mm.round().clamp(0.0, 255.0) as u8]);
    }
    let slugs: Vec<_> = animals.foragers.iter().filter_map(|f| Some((&f.a, f.slug.as_deref()?))).collect();
    out.extend_from_slice(&(slugs.len() as u32).to_le_bytes());
    for (a, state) in slugs {
        let mm = animals.defs.get(usize::from(a.species)).map_or(0.0, |d| berghia::length_mm(d, a.c));
        out.extend_from_slice(&(a.id as u32).to_le_bytes());
        let brown = (255.0 * berghia::brown(a.since_meal_s)).round() as u8;
        out.extend_from_slice(&[slug_state(state), mm.round().clamp(0.0, 255.0) as u8, brown]);
    }
    out.extend_from_slice(&(animals.nursery.spirals.len() as u32).to_le_bytes());
    for s in &animals.nursery.spirals {
        out.extend_from_slice(&tenths(f32::from(s.at.x) + 0.5).to_le_bytes());
        out.extend_from_slice(&tenths(f32::from(s.at.y) + 0.5).to_le_bytes());
        out.extend_from_slice(&[layer_byte(s.at.layer, s.at.on_face), spiral_mm(s.eggs)]);
    }
    out
}

/// What a crab does and shows: bits 0 to 2 its choice (`Opt`'s order), bit 3 hidden in its
/// shelter, bit 4 soft after a moult, bit 5 carrying a brood.
fn crab_state(c: &reef_core::animal::crab::CrabState) -> u8 {
    c.opt as u8 | u8::from(c.hidden) << 3 | u8::from(c.soft_s > 0.0) << 4 | u8::from(c.brood.is_some()) << 5
}

/// What a fish does: bits 0 to 2 its choice (`gramma::Doing`'s order), bit 3 hidden in its hole, bit 4
/// startled, bits 5 and 6 what it does about a rival (`contest::Stance`'s order).
fn fish_state(c: &reef_core::animal::gramma::FishState) -> u8 {
    c.doing as u8 | u8::from(c.hidden) << 3 | u8::from(c.startled_s > 0.0) << 4 | (c.contest.stance as u8) << 5
}

/// What a slug does: bits 0 to 2 its choice (`berghia::Doing`'s order), bit 3 hidden in its shelter.
fn slug_state(c: &berghia::SlugState) -> u8 {
    c.doing as u8 | u8::from(c.hidden) << 3
}

/// How far across a spiral of `eggs` is drawn, mm: a full one of 1,500 is 8 mm (author's call), a smaller one of a
/// share of its area.
fn spiral_mm(eggs: f64) -> u8 {
    (8.0 * (eggs / 1500.0).max(0.0).sqrt()).round().clamp(1.0, 255.0) as u8
}

/// The food picture (tag 10): `ring: u16` (tenths of a fine cell from the left), `u32 n`, then per morsel,
/// `x: u16`, `y: u16` (tenths of a fine cell), little-endian, the oldest first.
pub fn food_picture(world: &World) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + 4 * world.food.morsels.len());
    out.extend_from_slice(&tenths(f32::from(world.food.ring)).to_le_bytes());
    out.extend_from_slice(&(world.food.morsels.len() as u32).to_le_bytes());
    for m in &world.food.morsels {
        out.extend_from_slice(&tenths(m.x).to_le_bytes());
        out.extend_from_slice(&tenths(m.y).to_le_bytes());
    }
    out
}

fn tenths(v: f32) -> u16 {
    (v * 10.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
}

fn layer_byte(layer: Layer3, on_face: bool) -> u8 {
    match layer {
        _ if on_face => 4,
        Layer3::Rock => 0,
        Layer3::Front => 1,
        Layer3::Back => 2,
    }
}

fn put(out: &mut Vec<u8>, a: &Animal) {
    out.extend_from_slice(&(a.id as u32).to_le_bytes());
    out.extend_from_slice(&tenths(a.x).to_le_bytes());
    out.extend_from_slice(&tenths(a.y).to_le_bytes());
    out.push(a.species.min(u16::from(u8::MAX)) as u8);
    out.push(match a.layer {
        _ if a.on_glass => 3,
        layer => layer_byte(layer, a.on_face),
    });
    out.push(a.stage);
    let turn = a.heading as f64 / std::f64::consts::TAU * 16.0;
    let heading = if turn.is_finite() { (turn.round() as i64).rem_euclid(16) as u8 } else { 0 };
    out.push(u8::from(a.on_surface) | heading << 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank() -> World {
        crate::test_world::small(3, 0)
    }

    fn read(bytes: &[u8]) -> Vec<(u32, u16, u16, u8, u8, u8, u8)> {
        let n = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let end = 4 + n * ANIMAL_BYTES;
        let count = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let fish = end + 4 + 5 * count(end);
        let slugs = fish + 4 + 6 * count(fish);
        let spirals = slugs + 4 + 7 * count(slugs);
        assert_eq!(bytes.len(), spirals + 4 + 6 * count(spirals));
        bytes[4..end]
            .chunks(ANIMAL_BYTES)
            .map(|b| {
                let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
                (u32::from_le_bytes(b[0..4].try_into().unwrap()), u16_at(4), u16_at(6), b[8], b[9], b[10], b[11])
            })
            .collect()
    }

    #[test]
    fn the_picture_holds_every_animal_in_list_order() {
        let w = tank();
        assert!(!w.animals.list.is_empty(), "a new tank holds copepods");
        let got = read(&picture(&w));
        assert_eq!(got.len(), w.animals.list.len());
        for (a, g) in w.animals.list.iter().zip(&got) {
            assert_eq!(g.0, a.id as u32);
            assert_eq!((g.1, g.2), ((a.x * 10.0).round() as u16, (a.y * 10.0).round() as u16));
            assert_eq!((g.3, g.4, g.5, g.6 & 1), (a.species as u8, 0, a.stage, u8::from(a.on_surface)));
        }
    }

    #[test]
    fn over_the_cap_the_highest_ids_are_left_out() {
        let w = tank();
        let mut animals = w.animals.clone();
        let one = animals.list[0].clone();
        animals.list.clear();
        // 25 animals, ids out of order: 24, 23, ..., 0
        for id in (0..25u64).rev() {
            animals.list.push(Animal { id, ..one.clone() });
        }
        let got = read(&picture_of(&animals, 20));
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), (0..20u32).rev().collect::<Vec<_>>());
        assert_eq!(read(&picture_of(&animals, 25)).len(), 25);
    }

    #[test]
    fn a_tank_without_animals_sends_a_count_of_none() {
        let mut w = tank();
        w.animals.list.clear();
        assert_eq!(picture(&w), vec![0; 20], "no animal, no crab, no fish, no slug, no spiral");
    }

    #[test]
    fn a_picture_without_crabs_ends_with_a_count_of_none() {
        let mut w = tank();
        w.animals.foragers.push(forager(9_999, 10.0, 10.0));
        assert_eq!(picture(&w)[4 + ANIMAL_BYTES * (w.animals.list.len() + 1)..], [0; 16]);
    }

    #[test]
    fn the_picture_tells_what_a_fish_does_and_the_food_where_it_is() {
        use reef_core::animal::gramma::{self, Doing};
        let mut w = tank();
        let hole = gramma::holes(&w)[0].0;
        let id = gramma::add(&mut w, hole).unwrap() as u32;
        let tail = |w: &World| picture(w)[picture(w).len() - 18..picture(w).len() - 8].to_vec();
        let mut want = vec![1, 0, 0, 0];
        want.extend_from_slice(&id.to_le_bytes());
        assert_eq!(tail(&w), [want.clone(), vec![8, 50]].concat(), "in its hole, 5 cm long");
        let c = w.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap();
        (c.doing, c.hidden, c.startled_s) = (Doing::Wait, false, 10.0);
        assert_eq!(tail(&w), [want.clone(), vec![3 | 16, 50]].concat());
        let c = w.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap();
        (c.startled_s, c.contest.stance) = (0.0, reef_core::animal::contest::Stance::Attack);
        assert_eq!(tail(&w), [want, vec![3 | 2 << 5, 50]].concat());
        assert_eq!(food_picture(&w)[2..], [0; 4]);
        w.food.ring = 40;
        w.food.morsels.push(reef_core::food::Morsel { x: 1.5, y: 30.0, afloat_s: 0.0, left: [1e-6; 3] });
        assert_eq!(food_picture(&w), [144, 1, 1, 0, 0, 0, 15, 0, 44, 1]);
    }

    #[test]
    fn the_picture_tells_what_crabs_do() {
        use reef_core::animal::crab_net::Opt;
        let mut w = tank();
        w.animals.list.clear();
        let mut f = reef_core::animal::Forager::of(&w.animals.defs[5], 5, 0x1_0000_0007);
        let c = f.crab.as_mut().unwrap();
        (c.opt, c.hidden) = (Opt::Shelter, true);
        w.animals.foragers = vec![forager(3, 1.0, 1.0), f];
        let state = |w: &World| {
            let bytes = picture(w);
            let tail = &bytes[4 + 2 * ANIMAL_BYTES..];
            assert_eq!(tail[..8], [1, 0, 0, 0, 7, 0, 0, 0], "one crab, its id's low bits");
            tail[8]
        };
        assert_eq!(state(&w), 0b1000);
        fn crab(w: &mut World) -> &mut reef_core::animal::crab::CrabState {
            w.animals.foragers[1].crab.as_mut().unwrap()
        }
        (crab(&mut w).opt, crab(&mut w).hidden) = (Opt::Mate, false);
        assert_eq!(state(&w), 5);
        crab(&mut w).soft_s = 60.0;
        assert_eq!(state(&w), 0b1_0101);
        let father = Box::new(crab(&mut w).genome.clone());
        crab(&mut w).brood = Some(reef_core::animal::crab::Brood { eggs: 9.0, c_each: 1e-7, left_s: 60.0, father });
        (crab(&mut w).opt, crab(&mut w).soft_s) = (Opt::Hunt, 0.0);
        assert_eq!(state(&w), 0b10_0010);
    }

    #[test]
    fn the_picture_ends_with_the_slugs_and_their_spirals() {
        use reef_core::animal::nursery::{Spiral, Spot};
        let mut w = tank();
        w.animals.list.clear();
        w.animals.foragers.clear();
        berghia::add(&mut w, Layer3::Rock, false, 10, 20).unwrap();
        let f = w.animals.foragers.last_mut().unwrap();
        let id = f.a.id as u32;
        f.a.since_meal_s = 1.25 * 86_400.0;
        let c = f.slug.as_mut().unwrap();
        (c.doing, c.hidden) = (berghia::Doing::Lay, true);
        let genome = c.genome.clone();
        let at = Spot { layer: Layer3::Front, on_face: false, x: 10, y: 20 };
        let parents = Box::new((genome.clone(), genome));
        w.animals.nursery.spirals =
            vec![Spiral { id: 9, species: 7, mother: u64::from(id), at, eggs: 375.0, c_each: 2.7e-8, left_s: 60.0, parents }];
        let bytes = picture(&w);
        read(&bytes);
        let mut tail = vec![1, 0, 0, 0];
        tail.extend_from_slice(&id.to_le_bytes());
        tail.extend_from_slice(&[0b1101, 12, 128, 1, 0, 0, 0, 105, 0, 205, 0, 1, 4]);
        assert_eq!(bytes[bytes.len() - tail.len()..], tail);
    }

    /// A trochus at fine cell (x, y) of the rock layer, with starting dials and default state.
    pub(crate) fn forager(id: u64, x: f32, y: f32) -> reef_core::animal::Forager {
        let def = &reef_core::animal::species::built_in_animals()[1];
        reef_core::animal::Forager {
            a: Animal {
                id,
                species: 1,
                stage: 1,
                layer: Layer3::Rock,
                x,
                y,
                heading: 0.0,
                c: def.body.c_adult,
                reserve: 0.0,
                age_s: 0.0,
                since_meal_s: 0.0,
                brood_s: 0.0,
                harm: 0.0,
                signature: [0.0; reef_core::animal::species::SCENT_LEN],
                dials: reef_core::animal::rule::starting_dials(&def.dials),
                on_surface: true,
                on_face: false,
                female: true,
                mated_broods: 0,
                on_glass: false,
                hiding: Default::default(),
            },
            state: reef_core::animal::rule::RuleState::default(),
            blocked: false,
            shell_mol: def.body.c_adult * def.body.shell_mol_per_c,
            crab: None,
            fish: None,
            slug: None, prey: Default::default(),
        }
    }

    #[test]
    fn the_wire_sends_a_copepod_on_the_glass_as_glass() {
        let mut w = tank();
        w.animals.list.clear();
        let mut a = forager(9_998, 10.0, 10.0).a;
        (a.species, a.layer, a.on_glass) = (0, Layer3::Front, true);
        w.animals.list.push(a);
        let got = read(&picture_of(&w.animals, 1));
        assert_eq!(got[0].4, 3, "layer byte 3: the glass");
    }

    #[test]
    fn foragers_follow_the_swarm_and_are_never_capped() {
        let mut w = tank();
        let mut f = forager(9_999, 10.0, 10.0);
        (f.a.layer, f.a.on_glass) = (Layer3::Front, true);
        f.a.heading = std::f32::consts::FRAC_PI_2;
        w.animals.foragers.push(f);
        let got = read(&picture_of(&w.animals, 1));
        assert_eq!(got.len(), 2);
        let last = got[1];
        assert_eq!((last.0, last.4, (last.6 >> 1) & 15, last.6 & 1), (9_999, 3, 4, 1));
        // a heading just below a full turn rounds to step 0
        w.animals.foragers[0].a.heading = -0.01;
        assert_eq!((read(&picture_of(&w.animals, 1))[1].6 >> 1) & 15, 0);
    }

    #[test]
    fn an_animal_on_the_face_is_layer_4_in_the_picture() {
        let mut w = tank();
        w.animals.list.truncate(1);
        let a = &mut w.animals.list[0];
        (a.layer, a.on_face) = (Layer3::Rock, true);
        let mut f = forager(9_998, 10.0, 10.0);
        f.a.on_face = true;
        w.animals.foragers.push(f);
        let got = read(&picture_of(&w.animals, 10));
        assert_eq!((got[0].4, got[1].4), (4, 4));
    }
}
