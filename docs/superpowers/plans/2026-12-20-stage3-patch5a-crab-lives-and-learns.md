# Stage 3, patch 5a: the crab lives and learns, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A rubble crab (*Chlorodiella nigra*) lives in the tank as a forager whose choices come
from a small network that learns in life by reward; it shelters in the rock, grazes, hunts the
swarm species, cracks young trochus and nips corals, every mole booked.

**Architecture:** The crab is a `Forager` of a sixth animal species with `Rule::Crab`. Its
learning state is `Forager::crab: Option<Box<CrabState>>` (format 28). Reflexes and six motor
programs are written code (`animal/crab.rs`); the network and its actor-critic learning are pure
functions in `animal/crab_net.rs`. `World::foragers_turn` asks the crab's network for an option
when its current one ends, turns the option into the usual outputs (`S_OUT`), and after the
moves resolves strikes and bites in order; `forager_body` feeds what the crab caught (its gut)
into its body step and gives the reward to its learning.

**Tech Stack:** Rust workspace (`reef-core`, `reef`), postcard saves with old formats frozen in
`crates/reef-core/src/save/vN.rs`, release builds only.

**Spec:** `docs/superpowers/specs/2026-12-19-stage3-patch5-crab-design.md` (approved by the owner
2026-12-20). Sources: `docs/tasks/2026-12-19-crab-sources.md`. Plans 5b (moults, mating, brood,
zoeae, crabs among crabs) and 5c (arrival pair, format-28 migration's crabs, shop, Remove,
picture, inspector, hatchery stand-in, the 30-day check) follow this one; **patch 5 stays on its
branch until 5c is done** (format 28 is not deployed half-built).

## Global Constraints

- Tests per `CLAUDE.md`: unit tests on tiny worlds, a few steps; no tank day in the normal suite;
  both suites (`cargo test -p reef-core --release`, `cargo test -p reef --release`) under 8
  minutes together. Always build and test in release.
- Every number in a species file is `{ value, unit, source }`; a value without a source is an
  "assumption" or "author's call", frozen before any outcome is seen and entered in
  `docs/params-changelog.md` (at its end) with its reason.
- Repeatability: a crab's draws come from `Rng::new(cfg.seed ^ SALT, step, id)`; a crab changes
  only its own state in parallel code; everything that touches other animals or corals runs
  sequentially in forager order.
- Conservation: every mole a crab takes (animals, pool heads, coral tissue) is in its gut
  (`CrabState::gut_c`, biomass composition) until its next body step eats it; `Animals::elements`
  counts the gut.
- Save format 28 (format 27 frozen in `save/v27.rs`). The animal species are not saved; the coral
  species are, so the corals' scent is `#[serde(skip)]` and filled after load by name.
- Species order (`built_in_animals`): tisbe, trochus, capitella, elasmopus, aiptasia, **crab**
  (index 5).
- No GPU; nothing in this plan trains on anything but the CPU.

## Review Focus

1. A crab whose home shelter vanishes (a coral grows over the slot, sand moves, the rock layout
   of a loaded tank differs): it must adopt a new shelter, not walk to a dead place forever.
   Test in Task 5.
2. Prey that dies, hides or is eaten by a coral in the same step a crab strikes it: no animal
   may be booked twice. Test in Task 7.
3. A coral cell that dies or is removed between the touch and the bite: the bite finds nothing
   and takes nothing. Test in Task 8.
4. Weights going non-finite after a long run of extreme rewards (a crab starving for days, a
   reward spike from a large meal): learning keeps every weight finite and within `W_MAX`.
   Test in Task 2.
5. A tank loaded from format 27 with no crab, then a crab arriving later (shop or test): the
   new crab gets a full `CrabState` from the stock. Test in Task 3.

---

### Task 1: The crab's species file, sheet and definition

**Files:**
- Create: `crates/reef-core/animals/crab/species.toml`, `crates/reef-core/animals/crab/sheet.toml`
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalFile`, `AnimalDef`, new `CrabDef`,
  `check_eaten`, `built_in_animals`), `crates/reef-core/src/animal/rule.rs` (`Rule::Crab`,
  `dial_names`, `decide` → `still()` for the crab; its choices are not a rule's),
  `crates/reef-core/species/*/species.toml` (a `scent` per coral species),
  `crates/reef-core/src/coral/species.rs` (`SpeciesDef::scent`, skipped in serde),
  `docs/params-changelog.md`

**Interfaces:**
- Produces: `AnimalDef::crab: Option<CrabDef>`; `pub struct CrabDef { option_max_s: f64,
  strike_reach_fine: f32, strike_per_s: f64, pool_take_per_day: f64, crack_per_s: f64,
  nip_c: f64, bite_delay_s: (f64, f64), active_resp_mult: f64, seed: Learning }`;
  `pub struct Learning { lr_policy: f32, lr_value: f32, discount_per_day: f32, trace_decay: f32,
  temperature: f32, w_harm: f32, w_stress: f32, w_mate: f32 }` (in `animal/crab_net.rs`, Task 2;
  this task may define it there as a plain struct first). `coral::species::SpeciesDef::scent:
  [f32; 3]`; `coral::species::CORAL_SCENT_LEN = 3`; `Corals::refresh_scents(&mut self)` fills
  each saved species' scent from `built_in()` by name (0 for an unknown name).
- `World::from_bytes` (and every path that loads a tank) calls `refresh_scents`.

- [ ] **Step 1: Write the failing tests** in `species.rs`'s tests:
  - `crab_file_reads`: `built_in_animals()[5]` has `name == "crab"`, `plan == Forager`,
    `rule == Some(Rule::Crab)`, `crab.is_some()`, `touches_anemones`, `eats_animals ==
    ["tisbe", "elasmopus", "capitella", "trochus"]`, `forager.sold == true`,
    `bite_delay_s == (10.0, 30.0)`.
  - `crab_eats_only_young_trochus`: `def.crab_prey_stage("trochus") == Some(Stage::Young)` and
    `None` for no restriction on the others (new `[[prey]]` entries: `species`, optional
    `stage`).
  - `a_forager_without_crab_section_has_none`: trochus `crab.is_none()`.
  - In `coral/species.rs` tests: `every_coral_species_has_a_scent` (built-ins, not all zero,
    pairwise different) and `scent_is_refilled_after_load` (a world saved and loaded has the
    built-in scents).
- [ ] **Step 2: Run** `cargo test -p reef-core --release crab_file_reads` — Expected: FAIL (no file).
- [ ] **Step 3: Write the species file** from the sources note, in the trochus file's layout,
  every number sourced or marked. Body: `c_adult` from a 12 mm crab of about 0.5 g wet, 33 % dry,
  35 % ash of dry, organic carbon share an assumption; `resp_25` and `q10` (1.48) from the
  *Pachygrapsus* model ("abstract only"); `assim`, `graze_rate` assumptions; `speed_crawl`
  assumption; `o2_min` from 2.45 mg/L; tolerances from the note or assumptions; `lifespan_days`
  730; `starve_days` assumption; `shell_mol_per_c` assumption (calcite and ACC, the note's item 3);
  `jump_mm` 0; `sink_speed` derived as the trochus's; `feed_share` author's call. Stages: young
  (to maturity at 9.6 mm, *Leptodius*), adult. Foods: Photo, Shell, Particles, KeeperFood with
  author's-call weights. `[forager]`: `walks_glass = false`, `sold = true`,
  `stocking_l_per_head` (assumption or keepers' page), `rock_chance = 0` (the pair is 5c's).
  `[crab]`: `option_max_s` 600, `strike_reach_fine` 4, `strike_per_s` 0.05, `pool_take_per_day`
  2.0 (heads per day at one head per slot, scaled by the heads present), `crack_per_s` 0.005,
  `nip_c` (author's call from a claw of about 3 mm taking a polyp's tissue: derive and record),
  `bite_delay_s` [10, 30] (framework design), `active_resp_mult` 2.0 (assumption), and the seed's
  learning numbers: `lr_policy` 0.01, `lr_value` 0.05, `discount_per_day` 0.37, `trace_decay`
  0.9, `temperature` 1.0, `w_harm` 5, `w_stress` 1, `w_mate` 2 (all author's calls). No
  `[spawn]` yet (5b). The sheet: summary, origin, care lines as the trochus's, saying keepers
  usually treat these crabs as unwanted hitchhikers (sources note, item 1).
- [ ] **Step 4: Implement** the parsing (`CrabFile` with `plain_keys` as `ForagerFile`), the
  `[[prey]]` table replacing `eats_animals` for the crab (keep `eats_animals` filled from it so
  the predator sense works unchanged), `Rule::Crab` (no dials: `dial_names` empty),
  `validate` (a `Forager` with `Rule::Crab` must have a `[crab]` section and the reverse), the
  sixth entry of `built_in_animals`, coral `scent` (author's calls, three numbers per species,
  recorded in each coral file with source "author's call (a species' fixed scent, as the
  animals')") and `refresh_scents`.
- [ ] **Step 5: Run** `cargo test -p reef-core --release species` — Expected: PASS, and the
  existing species tests still pass (indices 0 to 4 unchanged).
- [ ] **Step 6: Changelog** entry "2026-12-20: the crab (stage 3, patch 5a)" listing every
  author's call and assumption of the file. **Commit** `Patch 5a: the crab's species file`.

### Task 2: The network and its learning (`animal/crab_net.rs`)

**Files:**
- Create: `crates/reef-core/src/animal/crab_net.rs` (pure: no `World`)
- Modify: `crates/reef-core/src/animal/mod.rs` (`pub mod crab_net;`)

**Interfaces:**
- Produces:
  - `pub const N_CIN: usize = 32; pub const N_CHID: usize = 16; pub const N_OPT: usize = 6;
    pub const W_MAX: f32 = 8.0;`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] pub enum Opt {
    Shelter = 0, Graze = 1, Hunt = 2, Nip = 3, Explore = 4, Mate = 5 }`
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct Weights {
    w1: [[f32; N_CIN]; N_CHID], b1: [f32; N_CHID], wp: [[f32; N_CHID]; N_OPT],
    bp: [f32; N_OPT], wv: [f32; N_CHID], bv: f32 }` (fixed arrays; serde via `serde_big_array`
    if the workspace has it, else `Vec<f32>` with a length check in `check()`).
  - `pub struct Genome { start: Weights, learn: Learning }` (inherited);
    `pub struct Mind { now: Weights, e_pol: Weights, e_val: Weights, last_x: [f32; N_CIN],
    last_v: f32, last_opt: Opt, reward: f32, since_s: f64 }` (learned in life).
  - `pub fn forward(w: &Weights, x: &[f32; N_CIN]) -> ([f32; N_CHID], [f32; N_OPT], f32)`
    (hidden, option probabilities at `temperature`, value): hidden = `z / (1 + |z|)` as `net.rs`.
  - `pub fn choose(g: &Genome, m: &Mind, x: &[f32; N_CIN], u: f64) -> Opt` (the option whose
    cumulative probability passes `u`).
  - `pub fn learn(g: &Genome, m: &mut Mind, x: &[f32; N_CIN], dt_days: f64, on: bool)` (below).
  - `pub fn crossover(a: &Genome, b: &Genome, rng: &mut Rng, sigma: f32) -> Genome` (each weight
    and each learning number from either parent by `rng.unit() < 0.5`, then weights + `sigma ×
    gauss × 0.1`, learning numbers × `exp(sigma × gauss)`, all clamped: weights to ±`W_MAX`,
    rates to [0, 1], `temperature` to [0.1, 10]).
  - `pub fn check(g: &Genome, m: &Mind) -> Result<(), String>` (finite, within bounds).

The learning step (actor-critic with eligibility traces; the implementer does not choose this):

```text
learn(g, m, x, dt_days, on):
  (h, p, v) = forward(m.now, x)
  gamma = g.learn.discount_per_day ^ dt_days          # dt_days: time since the last choice
  delta = m.reward + gamma * v - m.last_v
  if on:
    m.now += g.learn.lr_value  * delta * m.e_val      # value part of the weights
    m.now += g.learn.lr_policy * delta * m.e_pol      # policy part
    clamp every weight to ±W_MAX; a non-finite weight is reset to its value in g.start
  # traces for the choice made now (after choose): decay, then add this state's gradients
  m.e_val = gamma * trace_decay * m.e_val + grad_v(m.now, x)
  m.e_pol = gamma * trace_decay * m.e_pol + grad_log_pi(m.now, x, opt_now)
  m.last_x = x; m.last_v = v; m.reward = 0
```

`grad_v` and `grad_log_pi` are backpropagated through the hidden layer (one-hot(opt) − p for the
policy head, divided by `temperature`). With `on == false` the weights never change (the check's
twins); traces still run so switching is clean.

- [ ] **Step 1: Write the failing tests** (in `crab_net.rs`):
  - `forward_gives_probabilities`: probabilities sum to 1 within 1e-6, all in (0, 1).
  - `choose_is_repeatable`: same `u` → same option; `u` 0.0 → the first option with p > 0.
  - `a_rewarded_option_becomes_likelier`: from a fixed genome, 200 rounds of: choose `Hunt` at
    fixed `x`, reward +1; then p(Hunt | x) rose by more than 0.05.
  - `a_punished_option_becomes_rarer`: same with reward −1 for `Nip`, p(Nip) fell.
  - `learning_off_changes_nothing`: `on == false` → `m.now == g.start` after 200 rounds.
  - `weights_stay_bounded_under_extreme_reward` (Review Focus 4): 10,000 rounds of reward ±1e6
    alternating; `check` passes and every |w| ≤ `W_MAX`.
  - `crossover_takes_each_weight_from_a_parent`: with `sigma == 0`, every weight equals one
    parent's; with two equal parents and `sigma == 0`, the child equals them.
  - `child_inherits_start_not_learning`: a parent whose `Mind.now` differs from its `start`
    gives a child whose `start` is built only from the parents' `start`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release crab_net` — Expected: FAIL.
- [ ] **Step 3: Implement** the module as specified.
- [ ] **Step 4: Run** the tests — Expected: PASS.
- [ ] **Step 5: Commit** `Patch 5a: the crab's network and its learning`.

### Task 3: The crab's state on the forager and format 28

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Forager::crab`, `CrabState`,
  `Animals::elements` counts `gut_c`, `Animals::check` runs `crab_net::check`)
- Create: `crates/reef-core/src/save/v27.rs` (format 27 frozen: `Forager` without `crab`, the
  `Animals` holding those, the `World` holding that)
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION = 28`, the doc line, `(27,
  upgrade_v27_to_v28)`)
- Create: `crates/reef-core/animals/crab/stock.bin` (placeholder: one genome from
  `Genome::from_seed_numbers` with small fixed weights until Task 9 fits it)

**Interfaces:**
- Produces:
  - `pub struct CrabState { genome: Genome, mind: Mind, opt: Opt, opt_s: f64,
    home: Option<u32> /* shelter: a surface slot */, hidden: bool, gut_c: f64,
    bite: Option<Bite>, moult_s: f64, soft_s: f64, receptive: bool, broods_left: u8,
    learning: bool /* false only in the check's twins */ }` and
    `pub struct Bite { colony: u64, cell: u32, at_s: f64 }`. The moult and mating fields are
    5b's and stay at their defaults here; they exist now so the format changes once.
  - `Forager { ..., pub crab: Option<Box<CrabState>> }`.
  - `pub fn new_crab_state(def: &AnimalDef, genome: Genome) -> CrabState` (mind from
    `genome.start`, option `Shelter`, no home, learning on).
  - `pub fn crab_stock() -> Vec<Genome>` (decodes `animals/crab/stock.bin`, postcard).
  - `World::add_crab(&mut self, layer: Layer3, x: f32, y: f32, female: bool, stage: Stage,
    genome: Genome) -> u64` (test and arrival helper; booked as `buy_forager` books, from a
    caller-given source: `Source::Imported` or `Source::RockDead`). 5c uses it.
- Upgrading 27 → 28 changes no tank: every forager gets `crab: None` (5c's plan adds the pair to
  this upgrade before any deploy).

- [ ] **Step 1: Write the failing tests:**
  - `save/mod.rs`: `format_27_loads_as_28` (a v27 world from `v27::World::from_world` of a test
    world with a trochus loads; its forager has `crab: None`), `a_crab_round_trips` (a world with
    a crab, after 3 steps, saved and loaded equals itself, `Mind` included).
  - `animal/mod.rs`: `the_gut_is_counted` (`elements()` rises by exactly `gut_c` ×
    biomass composition when `gut_c` is set).
  - `world.rs`: `a_crab_added_to_an_old_tank_gets_its_state` (Review Focus 5: a world upgraded
    from 27 with no crab; `add_crab` with `crab_stock()[0]` gives a forager whose `crab` is
    `Some` and passes `Animals::check`).
- [ ] **Step 2: Run** `cargo test -p reef-core --release format_27_loads_as_28` — Expected: FAIL.
- [ ] **Step 3: Implement** as specified; freeze v27 the way `v26.rs` froze 26 (copy the types
  that change, `from_world`, `upgrade`, `NOTE`).
- [ ] **Step 4: Run** `cargo test -p reef-core --release save` and the new tests — Expected: PASS.
- [ ] **Step 5: Commit** `Patch 5a: the crab's state and format 28`.

### Task 4: What the crab senses (`sense_crab`)

**Files:**
- Create: `crates/reef-core/src/animal/crab.rs` (senses, shelter search, options, reflexes)
- Modify: `crates/reef-core/src/animal/mod.rs` (`pub mod crab;`),
  `crates/reef-core/src/animal/senses.rs` (`away_from_eater` skips hidden crabs)

**Interfaces:**
- Consumes: `sense_forager` (for light, taste, touch, stresses, blocked, glass), `w.clock.
  second_of_day(w.step)`, `cache.pool_sites`.
- Produces: `pub fn sense_crab(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) ->
  [f32; N_CIN]` with this order (constants `CIN_*`), every entry finite and in [−1, 1] or [0, 1]:
  0 light (as `SIN_LIGHT`), 1–2 clock sin and cos, 3 reserve share (`reserve / (reserve_max ×
  c)`, capped 1), 4 time since meal (h / 24, capped 1), 5 harm, 6 oxygen stress, 7 ammonia
  stress, 8 hidden, 9 home distance (fine cells / 100, capped 1; 1 with no home), 10 food here,
  11 taste gradient length, 12 prey scent (summed `ScentMap`-free count of prey within 2 ×
  `strike_reach_fine`, / 5, capped 1), 13 coral within `strike_reach_fine`, 14 that coral cell's
  `ext`, 15–17 that coral species' scent, 18 receptive mate near (0 until 5b), 19 soft (0 until
  5b), 20 brooding (0 until 5b), 21 on glass, 22 blocked, 23 current speed (as `SIN_CURRENT`),
  24 adult, 25 constant 1, 26–31 one-hot of the option it is doing.
- Produces: `pub fn nearest_shelter(w: &World, cache: &Cache, layer: Layer3, fx: usize,
  fy: usize, within: usize) -> Option<(u32, usize, usize)>` (a pool site's slot and the fine
  cell beside it, nearest by fine-cell distance, ties by slot).

- [ ] **Step 1: Write the failing tests** (tiny world as the trochus tests build one):
  `crab_senses_are_finite_and_bounded`, `clock_turns_with_the_day` (sin/cos at step 0 and
  at a quarter day differ as the hour), `home_distance_is_one_without_home`,
  `coral_scent_is_the_coral_species_scent` (a crab beside a Pocillopora cell reads its scent),
  `a_hidden_crab_frightens_no_copepod` (a tisbe beside a hidden crab has `SIN_PREDATOR == 0`,
  beside a visible one 1).
- [ ] **Step 2: Run** them — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5: Commit** `Patch 5a: what the crab senses`.

### Task 5: Reflexes and the six motor programs; the crab in `foragers_turn`

**Files:**
- Modify: `crates/reef-core/src/animal/crab.rs`, `crates/reef-core/src/world.rs`
  (`foragers_turn`)

**Interfaces:**
- Produces: `pub fn crab_outputs(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager,
  x: &[f32; N_CIN]) -> [f32; S_OUT]` (reflexes first, then the option's program) and
  `pub fn crab_decide(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, dt_s: f64)
  -> [f32; S_OUT]` (senses; if the option ended or `opt_s ≥ option_max_s`: `learn` then
  `choose` with `Rng::new(seed ^ SALT_CRAB_CHOOSE, step, id).unit()`; then `crab_outputs`).
- An option **ends** when: `Shelter` — never by itself (only by `option_max_s`); `Graze` —
  no food taste for 60 s; `Hunt` — a strike resolved or no prey scent for 60 s; `Nip` — the bite
  resolved or no coral in reach; `Explore` — after it moved 30 fine cells; `Mate` — no mate
  scent (always in 5a).
- Reflexes (in this order, each overriding what follows): blocked for 12 steps → the trochus's
  blocked escape (let go, `SOUT_HOLD` 0); soft (5b) → `Shelter`'s program; harm rose by more
  than 0.05 since the last step → drop the option (it ends now, the network chooses next step).
- Programs: `Shelter` walks by the home way (straight line in fine cells, sliding along surfaces
  as `move_forager` does) and on arrival sets `hidden` and holds (speed 0); with no home, or a
  home that is no longer a pool site (Review Focus 1), it takes `nearest_shelter` within 40 fine
  cells as its home, else explores. `Graze` steers by the taste gradient as the trochus rule
  does, `SOUT_EAT` 1. `Hunt` steers to the prey scent's way, `SOUT_EAT` 0. `Nip` steers to the
  coral cell found in sense 13 and holds beside it. `Explore` keeps a heading with small turns
  (`SIN_TURN`). Leaving the shelter clears `hidden`. Every non-`Shelter` program sets
  `SOUT_EAT` as stated and `SOUT_BREED` 0.
- In `foragers_turn` the crab's branch calls `crab_decide` in place of `Rule::decide`.

- [ ] **Step 1: Write the failing tests:** `a_crab_with_shelter_option_goes_home_and_hides`
  (≤ 60 steps from 10 fine cells away, then `hidden`), `a_crab_adopts_a_new_home_when_its_slot_is_gone`
  (Review Focus 1: home set to a slot that is not a pool site; after `crab_decide` its home is a
  pool site or it explores), `blocked_crab_lets_go_after_12_steps`,
  `a_harmed_crab_drops_its_option`, `the_option_holds_until_it_ends` (a `Graze` with food stays
  `Graze` for 30 steps), `crab_choices_do_not_depend_on_thread_count` (the same 20 steps with
  `RAYON_NUM_THREADS` 1 and 4 through a pool built in the test give equal worlds).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5a: the crab's reflexes and options`.

### Task 6: Reward and learning in the body step

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`forager_body`), `crates/reef-core/src/animal/crab.rs`

**Interfaces:**
- Produces: `pub fn crab_reward(def: &AnimalDef, before_c: f64, after_c: f64, d_harm: f32,
  stress: f32, dt_s: f64, c_adult: f64) -> f32` = (`after_c − before_c`) / (`resp_25 × c_adult`
  a day) − `w_harm × max(d_harm, 0)` − `w_stress × stress × dt_days`, where `before_c` and
  `after_c` are the crab's structure plus reserve around the body step. `w_mate` is 5b's.
- In `forager_body`, for a crab: the body step uses a copy of the body with `resp_25 ×
  active_resp_mult` when its option is not `Shelter` (moving costs); the gut is eaten (Task 7);
  the reward is added to `mind.reward`; `opt_s += dt_s`.

- [ ] **Step 1: Write the failing tests:** `a_meal_is_rewarded` (gut 1e-5 mol C → reward > 0),
  `being_out_costs_more_than_sheltering` (same crab, option `Graze` without food against
  `Shelter`: lower reserve after 12 body steps), `harm_is_punished`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5a: the crab's reward`.

### Task 7: Predation: strikes, the shelter's pools, young trochus

**Files:**
- Modify: `crates/reef-core/src/world.rs` (new `crab_hunts(&mut self, cache: &Cache)`, called
  in `foragers_turn` after the moves, every step, in forager order),
  `crates/reef-core/src/animal/body.rs` (`Intake::prey_c: f64`, eaten like particles with
  biomass N and P), `crates/reef-core/src/animal/pool.rs` (`pub fn take_heads(p: &mut Pool, n:
  f64) -> f64` returning carbon, young first)

**Interfaces:**
- `crab_hunts`: for each crab with option `Hunt`, in forager order: the swarm animals of a
  species in its prey list within `strike_reach_fine` in its layer, nearest first; with chance
  `1 − exp(−strike_per_s × DT_S)` (draw `Rng::new(seed ^ SALT_CRAB_STRIKE, step, crab id)`) the
  nearest is caught: removed from `animals.list`, its carbon into `gut_c`, booked as eaten
  (`today.eaten_by_animals` new counter, `species_today_mut(prey).caught`). A young trochus
  (stage `Young`) in reach is cracked with `crack_per_s`: removed from `foragers` (its shell to
  `shells` where it was), carbon into the gut. One catch a crab a step; the option ends.
  For each **hidden** crab: from the pools of its home slot and the slots adjacent in the pool
  graph, of its prey species, `take_heads` of `pool_take_per_day × heads / (heads + 1) × dt_days`
  heads each, carbon into the gut.
- `forager_body` for a crab puts `gut_c` into `Intake::prey_c` and zeroes the gut.

- [ ] **Step 1: Write the failing tests:** `a_strike_books_the_prey_to_the_mole` (inventory
  before and after a step with a forced catch equal within 1e-15 relative),
  `prey_is_never_booked_twice` (Review Focus 2: a tisbe in reach of both a crab and a Pocillopora
  patch with certain capture: it ends in exactly one of them; run the step and check the counts
  and inventory), `a_hidden_crab_eats_from_its_pools`, `an_adult_trochus_is_safe` and
  `a_young_trochus_can_be_cracked` (leaves an empty shell), `the_gut_is_eaten_at_the_body_step`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5a: the crab hunts`.

### Task 8: The nip

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`crab_nips(&mut self)`, after `crab_hunts`),
  `crates/reef-core/src/dynamics.rs` (`Event::CoralNipped { crab: u64, colony: u64, step: u64,
  lost_c: f64 }`, appended last)

**Interfaces:**
- A crab with option `Nip` beside a coral cell and no pending bite touches it (sets the cell's
  `touch` to 1, as `touch_polyps` does) and sets `bite = Some(Bite { colony, cell, at_s })`
  with `at_s` drawn uniformly in `bite_delay_s`. Each step `at_s −= DT_S`; at ≤ 0 the bite takes
  from that cell and its living neighbours in the colony (4-neighbourhood) `nip_c × ext` of
  host carbon in all, shared by their `ext`, and symbionts in the same share of each cell's
  symbionts, keeping `sym_remnant` as the sting does; the carbon goes to `gut_c`; an
  `Event::CoralNipped` is pushed; the option ends. If the colony or cell is gone or dead
  (Review Focus 3) the bite takes nothing and the option ends.

- [ ] **Step 1: Write the failing tests:** `the_bite_comes_after_the_delay` (no loss before
  `at_s`, loss after), `a_closed_coral_loses_little` (same crab, cell `ext` 1.0 against 0.1:
  loss ratio 10 within 1e-9), `the_nip_is_conserved`, `a_bite_on_a_dead_cell_takes_nothing`
  (Review Focus 3), `a_coral_pulls_in_when_touched` (the touched Pocillopora cell's `ext` falls
  in the next coral step).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5a: the crab's nip`.

### Task 9: The seed: the written behaviour, its recording and the fit

**Files:**
- Modify: `crates/reef-core/src/animal/crab.rs` (`pub fn seed_rule(x: &[f32; N_CIN]) -> Opt`)
- Create: `crates/reef-core/src/animal/crab_fit.rs` (`pub fn fit(samples: &[([f32; N_CIN],
  Opt)], learn: Learning, epochs: usize) -> Genome`, deterministic full-batch gradient descent
  on cross-entropy, start weights from `Rng::new(0xC4AB, 0, 0)` gauss × 0.1;
  `pub fn agreement(g: &Genome, samples) -> f64` by most likely option;
  `pub fn hard(x: &[f32; N_CIN]) -> bool`: the clock within 1 h of the lamp's on or off time
  (`CIN_CLOCK_*` against the tank's photoperiod, passed in), prey scent > 0.2, or a coral near)
- Create: `crates/reef/src/seed_crab.rs` and a `reef seed-crab --out PATH --days N` command:
  runs a side world (`hatch::side_world::side_world_with_copepods` plus amphipods and worms at
  their seeding densities) with 8 crabs whose choices are `seed_rule`, records `(x, opt)` once a
  minute per crab, writes `crates/reef-core/animals/crab/samples.bin` (every 10th sample, at most
  20,000, for the test) and fits; writes `stock.bin` (one genome; the young of 5b recombine it).
  **Run once (on demand, a few side-world days)**, commit both files.
- The written behaviour (`seed_rule`, each line's source in its doc comment): soft → Shelter;
  lit (`CIN_LIGHT` > `SEED_DAY_LIGHT`, a constant: the light input at a tenth of the lamp's
  noon) and reserve share above 0.2 → Shelter; dark: receptive mate near →
  Mate (adults); prey scent > 0.3 → Hunt; coral near and since-meal > 0.5 and reserve < 0.4 →
  Nip; food here > 0.2 → Graze; clock within 1 h before lights on → Shelter; else Explore with
  home distance > 0.5 → Shelter, else Graze.

- [ ] **Step 1: Write the failing tests:** `seed_rule_hides_by_day` and
  `seed_rule_forages_by_night` (fixed inputs), `fit_learns_a_simple_rule` (synthetic samples of a
  2-option rule on one input: agreement > 0.98 in 500 epochs), and **the gate**
  `the_shipped_seed_agrees_with_the_rule`: on `samples.bin`'s held-out half (odd indices),
  `agreement(crab_stock()[0], …) ≥ 0.90` and on its `hard` samples `≥ 0.80`.
- [ ] **Step 2: Run** — Expected: FAIL (no samples, placeholder stock).
- [ ] **Step 3: Implement** `seed_rule`, `crab_fit`, the command.
- [ ] **Step 4: Run** `cargo run --release -p reef -- seed-crab --out crates/reef-core/animals/crab
  --days 3` once; then `cargo test -p reef-core --release the_shipped_seed_agrees_with_the_rule`
  — Expected: PASS. If the gate fails: raise the hidden size within 12 to 24 or the epochs,
  never lower the gate; after three failed fits stop and report to the owner.
- [ ] **Step 5: Commit** `Patch 5a: the crab's seed, fitted to its written behaviour`
  (with the fit's agreement in the message).

### Task 10: Speed, suites and records

**Files:**
- Modify: `docs/gates-stage3.md` ("Patch 5a: speed (date)"), `docs/params-changelog.md`,
  `docs/handoff-stage3-patch5.md` (create: what 5a built, what 5b and 5c do next)

- [ ] **Step 1:** Measure a tank day's wall time on 2 cores with 2 crabs added to the default tank
  (`reef bench` as patch 4 did; one tank day is a benchmark, not a test) against patch 4's 144 s;
  record.
- [ ] **Step 2:** Run both suites in release, timed: `time cargo test -p reef-core --release` and
  `time cargo test -p reef --release` — Expected: all pass, together under 8 minutes.
- [ ] **Step 3:** Write the records and the handoff. **Commit** `Patch 5a: speed and records`.
