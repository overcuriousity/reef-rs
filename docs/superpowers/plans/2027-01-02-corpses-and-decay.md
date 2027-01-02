# Corpses and decay: plan

**Goal:** dead foragers become corpses that rot, are eaten and leave bones or shells. **Spec:** `../specs/2027-01-02-corpses-and-decay-design.md`

1. `animal/corpse.rs`: `Corpse`, `World::{die, lay_down, corpses_turn, rot, wear_away, grow_bone}`; `World::forager_body` hands the dead over.
2. `bone_mol_per_c`, `carrion` in `AnimalBody`; `Forager::bone_mol`, `Animals::corpses` in save format 33; fish of older formats get their bones.
3. Scavengers: `Intake::corpses` from `graze_heads`, booked by `corpse::eat_of`; `film_food` tastes them; the crab smells them and walks there when it grazes.
4. `Command::RemoveAnimal` takes a corpse out.
5. All tests, then the early check (`docs/gates-corpses.md`) and its result to the owner.
6. Only after that: pictures, the click and Remove on the page.
