# Handoff: stage 3, patch 1, first half (Tasks 1 to 7)

Date: 2026-12-07. Branch `stage3` (from master 382a564), pushed. Plan:
`docs/superpowers/plans/2026-12-07-stage3-patch1-framework-and-copepods.md`. Task 8 onward is
the second session's.

## The owner's decisions during this half (read these first)

1. **There are no groups (owner, 2026-12-07).** Every animal, copepods included, is an
   individual with its own place, body and brain: real *Tisbe* do not move as cohesive
   groups. The head count, `group_target`, splitting and `Params.animal.split_factor` are gone.
   Recorded in the design ("Changed to B"), master spec 6.6, `docs/params-changelog.md` and a
   note at the top of the plan. **Wherever the plan's Tasks 8 to 14 say group, read one animal.**
   - Task 8: a patch catches *animals* that touch it: the chance an animal in reach is caught
     in a step is `1 − exp(−catch_rate × extension × dt)`, drawn with `Rng` per animal; the
     plan's `prey_heads: Vec<(u64, u32, f64)>` becomes a list of animal ids, and
     `ColonyOut.caught_heads` a list of caught ids. Test 4 (two colonies cannot catch more than
     there are) becomes: an animal is caught at most once.
   - Task 10: seed *individuals* at `copepods_per_m2_rock`.
   - Task 11: the frame sends one record per animal (no count; the cap of 20,000 now counts
     animals, which may be too few: see open problems).
   - Task 13: draw each animal at its own place (no offsets around a group point).
2. **Scripted behaviour for the smallest animals stays open (owner's note).** The owner would
   accept a simple scripted behaviour for very small organisms, to be compared with the networks
   later. Nothing is changed; recorded in the design (section 3).

## What each task built

| Task | Built | Commit(s) |
|---|---|---|
| 1 | Master spec carries the design: 6.6 (framework, individuals), 7 (seed of a moving animal fitted offline), 8 (animal hatchery), 12 (pointer to the design and the speed gate). | c180464 |
| 2 | `animal/species.rs`: TOML reader for animal species; `animals/tisbe/species.toml` with every number sourced or "assumption" and frozen; `animals/tisbe/sheet.toml`; changelog "stage 3: copepod parameters frozen". | d50589e, 24aa307 |
| 3 | `animal/brain.rs`: `SwarmNet` 24 → 8 → 7, flat, eval, mutated, stock files; `rng::Rng` (keyed stream). | db37f73 |
| 4 | `animal/mod.rs`: `Animal`, `Animals`, `Stage`, `Layer3`; `World.animals`; `Params.animal`. | 7f2de1a; 67dba29 and d52f580 (no groups) |
| 5 | `animal/senses.rs` (where_is, ScentMap, sense), `animal/motion.rs` (move_animal), `body::reachable_c`. | eebcf03 |
| 6 | `animal/body.rs`: `Intake`, `AnimalEnv`, `AnimalOut`, `intake`, `body_step`, diet weights, stresses; `anoxia_hours` added to tisbe. | 4a1f90f |
| 7 | `animal/breed.rs`: `breed` (stages by age, broods, young as single animals). | 8f1d3f7 (+ the clippy fix in the handoff commit) |

`git log --oneline master..stage3` lists them in order.

## Public types and functions as built (exact signatures)

`crates/reef-core/src/rng.rs`

```rust
pub struct Rng { /* seed, a, b, n */ }
impl Rng {
    pub fn new(seed: u64, a: u64, b: u64) -> Rng;   // key: world seed (with a salt), step, animal id
    pub fn next_u64(&mut self) -> u64;
    pub fn unit(&mut self) -> f64;                  // [0, 1)
    pub fn gauss(&mut self) -> f64;
}
```

`crates/reef-core/src/animal/species.rs`

```rust
pub const SCENT_LEN: usize = 4;
pub enum AnimalPlan { Swarm, Forager }             // Forager refused by from_toml in patch 1
pub enum Food { Strains { ability: Ability }, Particles, DriftingCells, KeeperFood, Species(String) }
pub struct Diet { pub foods: Vec<(Food, f64)> }
pub struct AnimalBody {
    pub c_adult: f64, pub c_egg: f64, pub reserve_max: f64, pub resp_25: f64, pub q10: f64,
    pub assim: f64, pub clearance: f64, pub graze_rate: f64, pub speed_swim: f64,
    pub speed_crawl: f64, pub tan_tol: f64, pub no2_tol: f64, pub o2_min: f64,
    pub temp_min: f64, pub temp_max: f64, pub lifespan_days: f64, pub starve_days: f64,
    pub anoxia_hours: f64, pub harm_per_day: f64, pub heal_per_day: f64, pub feed_share: f64,
    pub brood_size: f64, pub brood_reserve: f64, pub brood_days: f64,
}
pub struct StageDef { pub name: String, pub days: f64, pub c_share: f64, pub breeds: bool }
pub struct AnimalDef {
    pub name: String, pub latin: String, pub origin: String, pub plan: AnimalPlan,
    pub scent: [f32; SCENT_LEN], pub body: AnimalBody, pub stages: Vec<StageDef>,
    pub diet: Diet, pub stock: Vec<SwarmNet>, pub sheet: Sheet,
}
impl AnimalDef {
    pub fn from_toml(s: &str) -> Result<AnimalDef, String>;
    pub fn validate(&self) -> Result<(), String>;
}
pub fn built_in_animals() -> Vec<AnimalDef>;       // tisbe; stock empty until stock.bin exists
```

`crates/reef-core/src/animal/brain.rs`

```rust
pub const S_IN: usize = 24; pub const S_HID: usize = 8; pub const S_OUT: usize = 7;
pub struct SwarmNet { pub w1: [[f32; S_IN]; S_HID], pub b1: [f32; S_HID],
                      pub w2: [[f32; S_HID]; S_OUT], pub b2: [f32; S_OUT] }
impl SwarmNet {
    pub fn flat(levels: [f32; S_OUT]) -> SwarmNet;
    pub fn eval(&self, x: &[f32; S_IN]) -> [f32; S_OUT];
    pub fn mutated(&self, rng: &mut Rng, sigma: f32) -> SwarmNet;   // every weight + sigma·N(0,1)
    pub fn is_finite(&self) -> bool;
}
pub fn read_swarm_stock(name: &str, bytes: &[u8]) -> Result<Vec<SwarmNet>, String>;
pub fn write_swarm_stock(nets: &[SwarmNet]) -> Vec<u8>;
// inputs, exactly as the plan: SIN_LIGHT 0, SIN_LIGHT_AHEAD 1, SIN_TASTE_UP 2, SIN_TASTE_RIGHT 3,
// SIN_TASTE_DOWN 4, SIN_TASTE_LEFT 5, SIN_FOOD_HERE 6, SIN_TOUCH_SOLID 7, SIN_TOUCH_CORAL 8,
// SIN_CROWD 9, SIN_CURRENT 10, SIN_CURRENT_X 11, SIN_CURRENT_Y 12, SIN_RESERVE 13, SIN_HARM 14,
// SIN_O2_STRESS 15, SIN_TAN_STRESS 16, SIN_SINCE_MEAL 17, SIN_STAGE 18, SIN_SCENT 19 (..=22),
// SIN_ONE 23.
// outputs: SOUT_DIR_X 0, SOUT_DIR_Y 1, SOUT_SPEED 2, SOUT_EAT 3, SOUT_HOLD 4, SOUT_BREED 5,
// SOUT_CROSS 6 (> 0.75 frontwards, < 0.25 backwards).
```

`crates/reef-core/src/animal/mod.rs`

```rust
pub enum Stage { Young = 0, Adult = 1 }
pub enum Layer3 { Front, Rock, Back }               // `as usize`: 0, 1, 2
pub struct Animal {
    pub id: u64, pub species: u16, pub stage: u8, pub layer: Layer3,
    pub x: f32, pub y: f32,                         // fine-cell units, continuous
    pub heading: f32, pub c: f64, pub reserve: f64, pub age_s: f64, pub since_meal_s: f64,
    pub brood_s: f64, pub harm: f32, pub signature: [f32; SCENT_LEN], pub brain: SwarmNet,
    pub on_surface: bool,
}
impl Animal { pub fn carbon(&self) -> f64; }        // c + reserve
pub struct Animals { #[serde(skip)] pub defs: Vec<AnimalDef>, pub list: Vec<Animal>, pub next_id: u64 }
impl Animals {
    pub fn new() -> Animals;                        // built-in defs, no animals
    pub fn carbon_by_species(&self) -> Vec<f64>;
    pub fn elements(&self) -> Elements;             // biomass_elements × total carbon
}
```

`World.animals: Animals` is saved right after `corals`; `World::from_bytes` refills `defs`.
`Params.animal: AnimalParams { mutation_sigma: 0.05, scent_reach_cells: 2.0, scent_individual: 0.05 }`
(last section of `Params`, in `params/default.toml` with sources).

`crates/reef-core/src/animal/senses.rs`

```rust
pub enum Spot { Water, Surface { slot: usize }, Solid, Coral, Outside }
pub struct ScentMap { pub w: usize, pub h: usize,
                      pub scent: [Vec<[f32; SCENT_LEN]>; 3], pub crowd: [Vec<f32>; 3] }
impl ScentMap {
    pub fn build(animals: &Animals, w: &World) -> ScentMap;
    pub fn at(&self, layer: Layer3, ex: usize, ey: usize) -> [f32; SCENT_LEN];
    pub fn crowd_at(&self, layer: Layer3, ex: usize, ey: usize) -> f32;
}
pub fn where_is(w: &World, layer: Layer3, fx: usize, fy: usize) -> Spot;
pub(crate) fn sense(w: &World, cache: &Cache, g: &Animal, scent: &ScentMap) -> [f32; S_IN];
pub(crate) fn fine_cell(w: &World, x: f32, y: f32) -> (usize, usize);
pub(crate) fn cell_layer(w: &World, layer: Layer3) -> Option<(Layer, &Grid)>;
pub(crate) fn current_of(w: &World, layer: Layer3, ex: usize, ey: usize) -> [f32; 3];
```

`crates/reef-core/src/animal/motion.rs`

```rust
pub enum Moved { Stayed, Moved, Exported }
pub fn move_animal(w: &World, g: &mut Animal, out: &[f32; S_OUT], dt_s: f64) -> Moved;
```

`crates/reef-core/src/animal/body.rs`

```rust
pub struct Intake { pub films: Vec<(usize, usize, f64)>,          // strain, slot, mol C
                    pub cells: Vec<(usize, f64)>,                  // strain, mol C (open water)
                    pub particles: Vec<(Option<usize>, [f64; 3])> } // where, [C, N, P]
pub struct AnimalEnv { pub temp_c: f64, pub conc: [f64; N_FIELDS], pub slot: Option<usize> }
pub struct AnimalOut {
    pub d_pool: [f64; N_FIELDS], pub d_pore: Vec<(usize, [f64; N_FIELDS])>,
    pub d_strains: Vec<(usize, Option<usize>, f64)>, pub o2_asked: f64, pub d_h2o: f64,
    pub d_c: f64, pub d_reserve: f64, pub d_harm: f32, pub ate_c: f64,
    pub died: bool, pub dead_c: f64,
}
pub fn body_step(def: &AnimalDef, g: &Animal, ate: &Intake, env: &AnimalEnv,
                 o2_share: f64, draw: f64, dt_s: f64) -> AnimalOut;
pub(crate) fn intake(w: &World, cache: &Cache, def: &AnimalDef, a: &Animal, eat: f32, dt_s: f64) -> Intake;
pub(crate) fn reachable_c(w: &World, cache: &Cache, slot: usize, diet: &Diet) -> Vec<(usize, f64)>;
pub fn film_weight(diet: &Diet, strain: &Strain) -> f64;
pub fn drift_weight(diet: &Diet, strain: &Strain) -> f64;
pub fn particle_weight(diet: &Diet) -> f64;
pub fn o2_stress(def: &AnimalDef, o2: f64) -> f64;
pub fn tan_stress(def: &AnimalDef, tan: f64) -> f64;
```

`crates/reef-core/src/animal/breed.rs`

```rust
pub fn breed(def: &AnimalDef, a: &mut Animal, out: &[f32; S_OUT], dt_s: f64, rng: &mut Rng,
             next_id: &mut u64, sigma: f32, scent_sigma: f32) -> Vec<Animal>;
```

`world.rs`: `Cache` fields `vol` and `attach_slot` and `World::build_cache` are now `pub(crate)`.

## Deviations from the plan's Interfaces (old → new, why)

| Old (plan) | New (built) | Why |
|---|---|---|
| `Group` with `count`, `c_head`, `reserve_head` | `Animal` with `c`, `reserve`, no count | Owner: no groups |
| `Animals.groups`, `split_oversized`, `group_target`, `Params.animal.split_factor` | `Animals.list`; the rest removed | Owner: no groups |
| `move_group(w, g, out, dt_s)` | `move_animal(w, g, out, dt_s)` | Owner: no groups |
| `ScentMap { per layer scent }` with `count.sqrt()` weighting | `ScentMap { scent, crowd }`, each animal weight 1 | Individuals; `crowd` feeds `SIN_CROWD` |
| `sense(w, g, scent)` | `sense(w, cache, g, scent)`, `pub(crate)` | `World.cache` is taken out during `step()`; sense needs the attach wishes and volumes of the step's cache. `Cache` is crate-private. |
| `reachable_c` in Task 6 | Built in Task 5 (sense uses it), `pub(crate)` | `Cache` is crate-private |
| `Cache::attach_slot` "the strains' attach output per slot" | Read as `cache.attach_slot[strain][slot]`; NaN or a missing table counts as firm (spared) | The table is cleared at the end of creep steps and rebuilt NaN at the next step's start |
| `body_step(def, g, ate, env, o2_share, dt_s)` | adds `draw: f64` | The death roll; the function stays pure. Draw it from `Rng::new(seed ^ salt, step, id).unit()` |
| `AnimalOut { d_count, d_c_head, d_reserve_head, ... }` | `{ died, d_c, d_reserve, d_harm, d_h2o, ate_c, ... }` | Individuals; `d_h2o` is needed for `ledger.water_o` (respiration forms water); `d_harm`, `ate_c` so the caller updates harm and `since_meal_s` |
| `Intake`, `AnimalEnv` named but not defined | Defined as above, plus `intake(...)` | Eating needs a world-side function |
| `breed(..., sigma) -> Option<Group>` | `breed(..., sigma, scent_sigma) -> Vec<Animal>` | Young are single animals; the signature's noise is `Params.animal.scent_individual` |
| `AnimalBody` field list | adds `c_egg`, `anoxia_hours`, `harm_per_day`, `heal_per_day`; brood numbers inside `AnimalBody` | Needed by body and breeding |
| N and P "at the species' ratios" | Redfield (`inventory::biomass_elements`), reserve included | Every organism in the model is Redfield; books close without ratio bookkeeping |

## Where the hooks are called from `World::step` (for Task 9)

`animals_turn(&mut self, cache: &Cache, pool_m3: f64)` right after `corals_turn`, while `cache`
is out of `self.cache`:

1. **Every step:** `let scent = ScentMap::build(&self.animals, self);`
   then take the list out (`std::mem::take(&mut self.animals.list)`; `where_is`, `sense` and
   `move_animal` read only `self.animals.defs` from `self.animals`), and for each animal in list
   order: `let x = sense(self, cache, &a, &scent); let out = a.brain.eval(&x);` keep `out` for
   the body step; `match move_animal(self, &mut a, &out, DT_S)`: `Exported` removes the animal
   and adds `biomass_elements().scaled(a.carbon())` to `ledger.exported`. Add `DT_S` to `age_s`
   and `since_meal_s`. Put the list back.
2. **On `step % COR_EVERY == 2`**, in list order, applying each animal's result before the next
   animal is looked at (each intake takes at most half of what it finds, so only booking in
   order keeps everything non-negative):
   - `let ate = intake(self, cache, def, &a, out[SOUT_EAT], COR_EVERY as f64 * DT_S);`
   - `let env = AnimalEnv { temp_c: self.temp_c, conc: <pool concentration, with the plume where a.layer has one>, slot: None };`
     (copepods breathe the open water in open water and on surfaces; `slot: Some` is for
     burrowers in patch 3)
   - `o2_share`: from the shared oxygen limit: corals and animals together within
     `coral.uptake_share`, upkeep first (`AnimalOut.o2_asked` is the animal's demand; design 5).
   - `let r = body_step(def, &a, &ate, &env, o2_share, Rng::new(seed ^ SALT_BODY, step, a.id).unit(), COR_EVERY as f64 * DT_S);`
   - book: `pool += r.d_pool`; `pore[slot] += d` for `r.d_pore`; strain biomass `+= c` at
     `pore_c[slot]` or `pool_c` for `r.d_strains`; `ledger.water_o += r.d_h2o`; `a.c += r.d_c`,
     `a.reserve += r.d_reserve`, `a.harm += r.d_harm`; `if r.ate_c > 0.0 { a.since_meal_s = 0.0 }`;
     `if r.died` remove it (its matter is already in `d_pool`).
   - `let young = breed(def, &mut a, &out, COR_EVERY as f64 * DT_S, &mut Rng::new(seed ^ SALT_BREED, step, a.id), &mut self.animals.next_id, p.animal.mutation_sigma as f32, p.animal.scent_individual as f32);`
     and insert `young` right after the parent.
3. `World::inventory` and `drift_since`: add `self.animals.elements()`. `check_finite`: every
   animal's numbers and its brain (`is_finite`).

`#[allow(dead_code)]` sits on `sense`, `reachable_c` and `intake` until Task 9 calls them:
remove it then.

## Open problems

1. **A new tank's films are all below the grazing refuge.** In the small world at creation every
   surface slot holds about 2e-6 mol C against a refuge of `graze_refuge × crowd_m3` ≈ 1.1e-4,
   so `reachable_c` is 0 everywhere and copepods can graze no film until films grow past the
   refuge. Whether they do in the run-in, and whether copepods starve meanwhile on drifting
   cells and particles alone, is for the multi-day check (Task 14) to show.
2. **Memory and save size of individuals.** Each animal carries its own `SwarmNet`, about 1 KB.
   At 1e5 copepods that is about 100 MB in memory and in every save and daily copy. Siblings of
   a brood share one mutated brain, so a brain table (`Animals.brains: Vec<SwarmNet>` with
   `Animal.brain: u32`, dropping unused entries at the day's end) would shrink it by about the
   brood size. This changes `Animal.brain`; worth deciding before Task 10 freezes format 9.
3. **Cost of `sense` per animal.** `food_at` is evaluated 5 times per animal per step and each
   call sums over every strain (open water) or runs `reachable_c` (films). With individuals this
   is the hot spot; a per-step table of water food per layer cell and film food per slot (built
   once, only for cells with animals) would make it a lookup. Measure first in Task 9/14.
4. **The wire cap.** `MAX_GROUPS_SENT = 20,000` (Task 11) now counts animals, which may be fewer
   than the tank holds.
5. **Tisbe has no stock yet.** `built_in_animals()[0].stock` is empty until Task 12 writes
   `animals/tisbe/stock.bin` (and adds it to `built_in_animals`'s file list, the third tuple
   element). Seeding before then needs a fallback brain.
6. **The sheet's Pocillopora statement.** `animals/tisbe/sheet.toml` does not say Pocillopora
   catches copepods, because it does not yet; Task 8 should add that statement (Hoogenboom et
   al. 2015).
7. **The front pane is not a surface** in patch 1 (only side panes and the bottom count as
   glass, with no film: `Surface { slot: usize::MAX }`); the back layer has nothing to stand
   on. Patch 2 brings front-glass films.
8. **Stage change is by age only.** A starving young becomes an adult at its stage's time
   whatever its size.
9. **Owner's note on scripted behaviour** (above): open, not decided.
10. Commit 67dba29 (the target-1 step, since superseded) accidentally also carried the Task 5
    stubs with their tests still failing; later commits fixed that forward. Every commit from
    Task 5's own commit on is green.

## Sources still missing in the Tisbe file

Opened 2026-12-07: Bergmans 1981, Johnson & Olson 1948, Zhang & Uhlig 1993, Rieper & Flotow 1981,
Herman & Heip 1983 (abstract), Ribeiro & Souza-Santos 2011 (abstract), Ribeiro 2014 (thesis),
Gangur & Marshall 2020 (abstract), WoRMS. Not found or not opened, so the values are
assumptions:

- Anything on *T. battagliai* (Williams & Jones 1994, 1999 not opened).
- Any development, brood or life time at 25 °C (values at 17 to 21 °C are scaled with q10 = 2).
- Tisbe respiration and its q10 (Gaudy & Guérin 1978 on *T. holothuriae* not opened; the value
  is from Herman & Heip's small harpacticoids).
- Assimilation efficiency; clearance of the open water; ingestion of diatoms or film in cells.
- Swimming and crawling speeds.
- Ammonia and nitrite tolerance (the *T. tenuimana* ammonia test, Arch. Environ. Contam.
  Toxicol. 2011, doi 10.1007/s00244-011-9646-2, not opened); hypoxia and anoxia tolerance.
- Temperature limits; adult starvation time.
- Densities on live rock or reef rubble (needed for Task 10's `copepods_per_m2_rock`).
- The young's size at the moult to adult; the reserve's size.

## Suite times (release, this machine)

- `cargo test -p reef-core --release`: 578 passed, 10 ignored; wall 31 s (tests 21 s).
- `cargo test -p reef --release`: 338 + 98 passed, 13 ignored; wall 61 s with its build.
- Together about 1.5 minutes, well under the 8-minute limit. No multi-day run was made.
