//! Animals (stage 3): swarm animals live as groups with a head count, each group one place,
//! one brain and a count (design `2026-12-07-stage3-animal-framework-design.md`, section 1).

pub mod body;
pub mod brain;
pub mod motion;
pub mod senses;
pub mod species;

use serde::{Deserialize, Serialize};

use crate::inventory::{Elements, biomass_elements};
use brain::SwarmNet;
use species::{AnimalDef, SCENT_LEN};

/// A life stage, as an index into `AnimalDef::stages` (`Group::stage` holds it as a number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Young = 0,
    Adult = 1,
}

/// The three layers of depth. `config::Layer` covers the two with cells; the back layer has no
/// grid: an animal there is in open water, its place kept in the rock layer's coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layer3 {
    Front,
    Rock,
    Back,
}

/// Several real animals of one species and life stage with one place, one brain and a count.
/// Matter is per head times the count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub species: u16,
    pub stage: u8,
    pub layer: Layer3,
    /// Place in fine-cell units, continuous: the cell is the integer part.
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub count: u32,
    /// Structural carbon per head, mol C.
    pub c_head: f64,
    /// Reserve carbon per head, mol C.
    pub reserve_head: f64,
    pub age_s: f64,
    pub since_meal_s: f64,
    /// How long the current brood has been carried, s (0 = none).
    pub brood_s: f64,
    pub harm: f32,
    /// The group's inherited individual part of its scent.
    pub signature: [f32; SCENT_LEN],
    pub brain: SwarmNet,
    pub on_surface: bool,
}

/// Every animal in the tank: per-species definitions and one list of groups in booking order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Animals {
    /// The species, in the order `Group::species` counts them. Not saved: filled from
    /// `species::built_in_animals` when a tank is made or loaded.
    #[serde(skip)]
    pub defs: Vec<AnimalDef>,
    pub groups: Vec<Group>,
    pub next_id: u64,
}

impl Group {
    /// Carbon of the whole group (structure and reserve of every head), mol C.
    pub fn carbon(&self) -> f64 {
        self.count as f64 * (self.c_head + self.reserve_head)
    }
}

/// The share of its target above which a group splits (design 1).
pub const SPLIT_FACTOR: f64 = 2.0;

impl Animals {
    /// No groups, the built-in species.
    pub fn new() -> Animals {
        Animals { defs: species::built_in_animals(), groups: Vec::new(), next_id: 0 }
    }

    /// The carbon of every species' groups, mol C, in the order of `defs` (at least as many
    /// entries as `defs`, more if a group names a species beyond them).
    pub fn carbon_by_species(&self) -> Vec<f64> {
        let n = self.groups.iter().map(|g| g.species as usize + 1).max().unwrap_or(0).max(self.defs.len());
        let mut out = vec![0.0; n];
        for g in &self.groups {
            out[g.species as usize] += g.carbon();
        }
        out
    }

    /// The elements held in every animal: all biomass has one composition
    /// (`inventory::biomass_elements`), reserve included.
    pub fn elements(&self) -> Elements {
        let c: f64 = self.groups.iter().map(Group::carbon).sum();
        if c == 0.0 { Elements::default() } else { biomass_elements().scaled(c) }
    }

    /// Splits every group above `SPLIT_FACTOR` times its species' target.
    pub fn split_oversized(&mut self) {
        self.split_oversized_at(SPLIT_FACTOR);
    }

    /// Splits every group whose count is above `factor` times its species' target into two
    /// halves with the same brain (the parent keeps the larger half), again until every part
    /// fits. A species whose target is 1 lives as individuals: its groups split down to single
    /// heads. The new group takes the next id and stands right after its parent. Groups never
    /// merge.
    pub fn split_oversized_at(&mut self, factor: f64) {
        let mut i = 0;
        while i < self.groups.len() {
            let g = &self.groups[i];
            let target = self.defs.get(g.species as usize).map_or(u32::MAX, |d| d.group_target);
            let limit = if target <= 1 { 1.0 } else { factor * target as f64 };
            if (g.count as f64) > limit {
                let mut child = g.clone();
                child.count = g.count / 2;
                child.id = self.next_id;
                self.next_id += 1;
                self.groups[i].count -= child.count;
                self.groups.insert(i + 1, child);
            } else {
                i += 1;
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::inventory::biomass_elements;

    /// A young-free adult group of the first built-in species at fine cell (x, y).
    pub(crate) fn group(id: u64, count: u32, x: f32, y: f32) -> Group {
        let def = &species::built_in_animals()[0];
        Group {
            id,
            species: 0,
            stage: Stage::Adult as u8,
            layer: Layer3::Rock,
            x,
            y,
            heading: 0.0,
            count,
            c_head: def.body.c_adult,
            reserve_head: 0.2 * def.body.c_adult,
            age_s: 0.0,
            since_meal_s: 0.0,
            brood_s: 0.0,
            harm: 0.0,
            signature: [0.0; SCENT_LEN],
            brain: SwarmNet::flat([0.5; brain::S_OUT]),
            on_surface: false,
        }
    }

    pub(crate) fn animals(groups: Vec<Group>) -> Animals {
        let next_id = groups.iter().map(|g| g.id + 1).max().unwrap_or(0);
        Animals { defs: species::built_in_animals(), groups, next_id }
    }

    /// As `animals`, with the species' target set to 50 heads (the splitting of real groups).
    fn animals_of_50(groups: Vec<Group>) -> Animals {
        let mut a = animals(groups);
        a.defs[0].group_target = 50;
        a
    }

    #[test]
    fn a_species_of_individuals_splits_into_single_heads() {
        let mut a = animals(vec![group(0, 1, 1.0, 1.0), group(1, 25, 2.0, 2.0), group(2, 2, 3.0, 3.0)]);
        a.split_oversized();
        assert_eq!(a.groups.len(), 28);
        assert!(a.groups.iter().all(|g| g.count == 1));
        assert_eq!(a.groups[0].id, 0);
        assert_eq!((a.groups[26].id, a.groups[27].id), (2, 27), "order kept: the young follow their parent");
    }

    #[test]
    fn a_group_above_twice_its_target_splits_in_two_with_the_same_brain() {
        let mut a = animals_of_50(vec![group(0, 3, 1.0, 1.0), group(1, 101, 2.0, 2.0), group(2, 7, 3.0, 3.0)]);
        a.groups[1].brain = a.groups[1].brain.mutated(&mut crate::rng::Rng::new(1, 2, 3), 0.3);
        let before = a.elements();
        a.split_oversized();
        assert_eq!(a.groups.len(), 4);
        let ids: Vec<u64> = a.groups.iter().map(|g| g.id).collect();
        assert_eq!(ids, [0, 1, 3, 2], "the new group comes right after its parent, with a new id");
        let (p, c) = (&a.groups[1], &a.groups[2]);
        assert_eq!(p.count + c.count, 101);
        assert!(p.count.abs_diff(c.count) <= 1 && p.count <= 51 && c.count <= 51);
        assert_eq!(p.brain, c.brain);
        assert_eq!((p.x, p.y, p.layer, p.stage), (c.x, c.y, c.layer, c.stage));
        assert_eq!(a.next_id, 4);
        assert!(a.elements().rel_diff(before) < 1e-12);
    }

    #[test]
    fn a_very_large_group_splits_until_every_part_fits() {
        let mut a = animals_of_50(vec![group(0, 450, 1.0, 1.0)]);
        a.split_oversized();
        assert!(a.groups.iter().all(|g| g.count <= 100), "{:?}", a.groups.iter().map(|g| g.count).collect::<Vec<_>>());
        assert_eq!(a.groups.iter().map(|g| g.count).sum::<u32>(), 450);
    }

    #[test]
    fn groups_never_merge() {
        let mut a = animals_of_50(vec![group(0, 10, 5.0, 5.0), group(1, 10, 5.0, 5.0)]);
        a.split_oversized();
        assert_eq!(a.groups.len(), 2);
    }

    #[test]
    fn elements_scale_with_count() {
        let one = animals(vec![group(0, 1, 1.0, 1.0)]);
        let many = animals(vec![group(0, 40, 1.0, 1.0)]);
        let g = &one.groups[0];
        let per_head = biomass_elements().scaled(g.c_head + g.reserve_head);
        assert!(one.elements().rel_diff(per_head) < 1e-12);
        assert!(many.elements().rel_diff(per_head.scaled(40.0)) < 1e-12);
        assert!((many.carbon_by_species()[0] - 40.0 * (g.c_head + g.reserve_head)).abs() < 1e-18);
        assert_eq!(Animals::default().elements(), Elements::default());
    }
}
