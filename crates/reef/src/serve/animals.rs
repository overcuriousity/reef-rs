//! The animals picture (tag 7): where every animal is, for the viewers to draw.

use reef_core::World;
use reef_core::animal::{Animal, Animals, Layer3};

/// The most animals a picture holds; beyond it the animals with the highest ids are left out.
pub const MAX_ANIMALS_SENT: usize = 20_000;

/// Bytes per animal in the picture.
pub const ANIMAL_BYTES: usize = 12;

/// The animals picture of the world (see `wire`).
pub fn picture(world: &World) -> Vec<u8> {
    picture_of(&world.animals, MAX_ANIMALS_SENT)
}

/// The animals picture of `animals`, at most `cap` of them: `u32 n`, then per animal `id: u32`
/// (its low 32 bits), `x: u16`, `y: u16` (tenths of a fine cell, clamped to the u16 range),
/// `species: u8`, `layer: u8` (0 rock, 1 front, 2 back), `stage: u8`, `flags: u8` (bit 0: on a
/// surface), all little-endian, in the order of the tank's list.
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
    let n = list.len().min(cap);
    let mut out = Vec::with_capacity(4 + n * ANIMAL_BYTES);
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for a in kept {
        put(&mut out, a);
    }
    out
}

fn put(out: &mut Vec<u8>, a: &Animal) {
    let tenths = |v: f32| (v * 10.0).round().clamp(0.0, f32::from(u16::MAX)) as u16;
    out.extend_from_slice(&(a.id as u32).to_le_bytes());
    out.extend_from_slice(&tenths(a.x).to_le_bytes());
    out.extend_from_slice(&tenths(a.y).to_le_bytes());
    out.push(a.species.min(u16::from(u8::MAX)) as u8);
    out.push(match a.layer {
        Layer3::Rock => 0,
        Layer3::Front => 1,
        Layer3::Back => 2,
    });
    out.push(a.stage);
    out.push(u8::from(a.on_surface));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank() -> World {
        crate::test_world::small(3, 0)
    }

    fn read(bytes: &[u8]) -> Vec<(u32, u16, u16, u8, u8, u8, u8)> {
        let n = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 4 + n * ANIMAL_BYTES);
        bytes[4..]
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
            assert_eq!((g.3, g.4, g.5, g.6), (a.species as u8, 0, a.stage, u8::from(a.on_surface)));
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
        assert_eq!(picture(&w), vec![0, 0, 0, 0]);
    }
}
