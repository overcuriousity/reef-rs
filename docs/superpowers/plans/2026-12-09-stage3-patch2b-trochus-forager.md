# Stage 3, patch 2b: the trochus, the first forager — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A keeper can buy trochus snails in the shop, and now and then a new tank's live rock brings a young one. Each simulated snail stands for 3 real ones and is run by a network with memory that learns during its life by reward-gated Hebbian plasticity. It crawls on rock, sand and the front glass and grazes their films, cleaning the glass's haze where it goes. It is drawn and inspected singly and can be removed.

**Architecture:** Foragers are kept in their own list, `Animals::foragers`. Each is an `Animal` (the swarm's body, place and booking, reused unchanged) plus a `ForagerBrain` (the inherited network with its plasticity numbers, and the mind it builds in life: learned weights, hidden state, Hebbian trace) and a flag `on_glass`. A forager in the front layer with `on_glass` set stands on the inside of the pane in front of its cell (owner, 2026-12-09: a flag, not a fourth place of depth). Its own motion wrapper, `move_forager`, handles the glass and sinking, and leaves everything else to `move_animal`. On the glass it grazes the tile's slot through the same grazing as any film (`graze_slot`, taken out of `intake`). A forager's starter network is fitted offline to a written trochus rule (`reef seed-forager`). The rule never runs in a tank.

**Tech Stack:** Rust (reef-core, reef), the page's plain JS modules (`crates/reef/client/js`), node tests.

**Spec:** `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` (sections 1, 2, 3 "Forager brains" and "Learning", 4, 5, 8 "Seeds", 9, 10, 11 item 2) and `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` (section 1 "Film grazer", section 4 "The keeper can add animals"). Section 4 of the cast design is amended in Task 9 by the owner's ruling of 2026-12-09: a new tank's live rock brings young trochus by chance. The owner's other directions of 2026-12-09 are the glass as a flag and the snails' numbers scaled down for the simulation by representation. Patch 2 is three plans: 2a glass films (done), **2b this one**, 2c sexes, spawning, drifting larvae and the forager hatchery (selection of the seeded stock). The forager hatchery's offline seed fit is built here, because a trochus needs a starter brain to behave at all. Selection waits for 2c.

## Global Constraints

- Release builds and tests only. Both normal suites (`cargo test -p reef-core --release`, `cargo test -p reef --release`) together under 8 minutes; normal tests are unit tests on tiny worlds, a few steps at most; no tank-day runs; `reef seed-forager` is never run by a normal test except on a tiny world for a few steps (`CLAUDE.md`).
- Every mole booked: `World::drift_since` below 1e-12 in unit tests across every new path (a forager's eating on rock and glass, its death, buying, removing, export).
- Save format stays **14** (stage 3's, unpublished: owner's ruling of 2026-12-08, `save/mod.rs`). `Animals` gains `foragers`; formats 13 and older upgrade with none. The format notes in `save/mod.rs` get one line.
- Wire protocol **9 → 10** (`crates/reef/src/serve/wire.rs` `PROTOCOL`, `crates/reef/client/js/protocol.js` `PROTOCOL`): the animals picture carries foragers, the layer value 3 (a forager on the glass; no animal's `layer` is ever Glass in the core) and a heading in `flags` bits 1 to 4; hello's `animal_species` gains `sold` and `suggested`; new commands `AddAnimal`, `RemoveAnimal`; `GET api/animal/{id}` answers foragers with their brain.
- **Branch:** `stage3-trochus` in the worktree `../reef-rs-trochus`, off `stage3` at b55ec18. The Tisbe behaviour change (`2026-12-09-tisbe-behaviour-design.md`) is being built at the same time by another agent on `stage3`. To keep the merge small, this plan:
  - does not edit `animals/tisbe/species.toml` (every new body field is `#[serde(default)]`);
  - does not use the swarm's sense indices `SIN_*`: foragers get their own `FIN_*`;
  - reaches `move_animal` and `body_step` only through their existing signatures and the `SOUT_*` names;
  - changes `intake` only by taking its surface branch out into `graze_slot`;
  - adds no variant to `Layer3`.

  Before the last task, `stage3-trochus` is rebased on `stage3` as it then stands, and the suites are run again.
- **Author's calls of this plan.** Each is recorded in `docs/params-changelog.md` under one dated entry, "2026-12-09: the trochus forager (stage 3, patch 2b)", written in Task 1 before any outcome is seen:
  - network sizes `F_IN = 32`, `F_HID = 16` (recurrent), outputs the swarm's 7;
  - learned weights bounded at `W_LEARN_MAX = 4.0`;
  - the modulating signal `m = tanh(k_gain·gain + k_harm·harm_gained + k_bias)`;
  - the Hebbian trace is summed every step and applied on body steps (every `COR_EVERY` steps);
  - the starting plasticity numbers are drawn from a normal of spread 0.01, and `eta` starts at 0.05;
  - the seed rule's form (Task 8) and its fit: ridge regression on the output layer, then a (1+1) evolution strategy of 2,000 tries over all inherited weights;
  - stock size 8;
  - a simulated trochus stands for **3 real snails**, its per-head numbers multiplied by 3 through `AnimalBody::per_representative` as Tisbe's are. The reason: a face cell's film runs through its layer's whole depth (`WorldConfig::face_m2_of`: 6 mm × 32.5 cm in the rock layer), so the films are the full tank's. A keeper's real stocking (about one snail per 10 to 20 L, to be sourced in Task 1) is then grazed as in a real tank, while a third as many are drawn: about as many as a viewer would see in a real tank, where most sit behind and under the rock. The known cost: on the glass, a 24 mm tile under one simulated snail is grazed as by 3. The total glass grazing stays right, but the tracks are fewer and cleaner;
  - the shop suggests `round(tank litres / (stocking_l_per_head × represents))` simulated snails (`stocking_l_per_head` is a species number with its source);
  - a new tank's live rock brings one young simulated trochus (3 real) with chance `rock_chance = 1/3`, and none otherwise (owner, 2026-12-09: a small number by chance). The chance is an author's call; keepers report small trochids among wild live rock's hitchhikers, to be sourced in Task 1 or marked assumption. Its matter is taken from the rock's dead material, as the copepods' is;
  - `max_foragers = 200` per tank;
  - the shop places a snail on the nearest surface within 4 fine cells;
  - the glass's grazers lose their stand-in death while at least one living animal of a species with `walks_glass` is in the tank;
  - a crawler that lets go off the glass or a surface sinks at its species' `sink_speed`.
- Species numbers (Task 1) come from sources opened when the file is written, each with its read date, or are marked "assumption" or "author's call", as `animals/tisbe/species.toml` does. The species name is checked against WoRMS (the trade's "trochus" are *Trochus* and *Tectus* spp.).
- Wording style of the repository: comments and docs as full sentences saying what is, no "TODO". Commits end with the session's attribution lines.

## Review Focus

- **A snail on the glass where the tile is closed** (front sand or front rock grew behind the pane, or a coral filled the front cells under it). On its next move `on_glass` is cleared and it drops into the front layer's water and sinks. It never stands on a closed tile, never grazes slot `usize::MAX`, and never panics on the tile lookup. Test in Task 4 and Task 5.
- **A tank made from every seed.** The rock brings at most one young trochus. The same seed always gives the same answer. Organic matter is the same with and without it. A migrated or upgraded tank gets none. Test in Task 9.
- **The last trochus dies, is removed or leaves through the overflow.** The cache is rebuilt and the glass's grazers get their stand-in death back. The reverse happens when one is bought. Test in Task 5.
- **Buying where nothing can be stood on** (open water far from any surface, inside rock, on coral, beyond the tank, a species that is not sold such as Tisbe, the 201st forager). Each is refused with a reason (422), and the world and its ledger are unchanged. Test in Task 10.
- **Learning drives weights to extremes or NaN** (a modulating signal saturated for days, a NaN sense from a dry slot). The learned weights stay within ±`W_LEARN_MAX` and finite, and `Animals::check` names a non-finite weight. Test in Task 2 and Task 3.
- **An old tank, or one saved before foragers** (format 13, or a format-14 file from 2a). Format 13 loads with no foragers. A 2a format-14 file no longer loads: format 14 is unpublished, and the owner's ruling of 2026-12-08 allows this. The refusal names the format and does not panic. Test in Task 3.

---

### Task 1: The forager plan read from a species file, and the trochus species

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalPlan::Forager` read; `ForagerDef`; `AnimalBody::sink_speed`; `rule` optional for foragers; `built_in_animals` gains trochus)
- Create: `crates/reef-core/animals/trochus/species.toml`, `crates/reef-core/animals/trochus/sheet.toml`
- Modify: `docs/params-changelog.md` (the dated entry of this plan's author's calls and the trochus numbers, before any run)
- Test: unit tests in `species.rs`

**Interfaces:**
- Produces:
  - `AnimalBody::sink_speed: f64`, m/s, `#[serde(default)]` (0 for Tisbe, whose file is not touched).
  - `pub struct ForagerDef { pub walks_glass: bool, pub sold: bool, pub stocking_l_per_head: f64, pub rock_chance: f64, pub stock: Vec<ForagerNet> }`, read from the file's `[forager]` table. `walks_glass` and `sold` are plain booleans. The two numbers are `{ value, unit, source }` and are checked: `stocking_l_per_head > 0`, `rock_chance` a share. `stock` comes from `animals/<name>/stock.bin` (Task 2's `read_forager_stock`), not from the file.
  - `AnimalDef::forager: Option<ForagerDef>`: `Some` exactly when `plan == Forager`.
  - `AnimalDef::rule: Option<Rule>`: `Some` for swarm species, `None` for foragers. Swarm-only checks (dial names) are applied only when `rule` is `Some`. `represents` is read and applied to the body as for swarm species. A forager file with `rule` or `[[dial]]` is refused, and so is a swarm file with `[forager]`.
  - `built_in_animals()` returns `[tisbe, trochus]`, in that order (the picture's species byte and hello's `animal_species` follow it).
  - Every caller of `def.rule` (`World::animals_turn`, `senses::sense_rule`, `inspect::animal`) is changed to `if let Some(rule)`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn trochus_loads_as_a_forager() {
    let all = built_in_animals();
    assert_eq!(all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["tisbe", "trochus"]);
    let t = &all[1];
    assert_eq!((t.plan, t.represents, t.rule), (AnimalPlan::Forager, 3, None));
    let f = t.forager.as_ref().unwrap();
    assert!(f.walks_glass && f.sold);
    assert!(f.stocking_l_per_head > 0.0 && (f.rock_chance - 1.0 / 3.0).abs() < 1e-9);
    assert!(t.body.speed_crawl > 0.0 && t.body.sink_speed > 0.0);
    assert!(t.diet.foods.iter().all(|(f, _)| !matches!(f, Food::KeeperFood)), "trochus grazes films only");
    assert_eq!(t.body.feed_share, 0.0);
    t.validate().unwrap();
}

#[test]
fn plans_refuse_each_others_parts() {
    let troch = include_str!("../../animals/trochus/species.toml");
    let e = AnimalDef::from_toml(&format!("rule = \"Tisbe\"\n{troch}")).unwrap_err();
    assert!(e.contains("rule"), "{e}");
    let e = AnimalDef::from_toml(&format!("{TISBE}\n[forager]\nwalks_glass = true\nsold = true\n")).unwrap_err();
    assert!(e.contains("forager"), "{e}");
    assert_eq!(built_in_animals()[0].body.sink_speed, 0.0);
}
```

Remove `forager_plan_is_refused_in_patch_one`.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p reef-core --release animal::species`
Expected: FAIL (no file `animals/trochus/species.toml`).

- [ ] **Step 3: Write the species file with its sources**

Look up and read, recording each read date, as Tisbe's file does:
- shell size and the soft tissue's dry mass and carbon of a trade-sized trochid (2 to 4 cm);
- its grazing rate on microalgal films (studies on *Trochus niloticus* and *Tectus* grazing);
- gastropod respiration at about 25 °C and its Q10;
- the crawling speed of trochids;
- its tolerances (ammonia, nitrite, low oxygen, temperature);
- its lifespan and starvation time.

- keepers' stocking rules for trochus (snails per litre), and reports of trochids arriving on wild live rock.

A value that has no source is marked "assumption". Then:
- `diet`: phototroph and diatom films, bacterial films, particles in the film, with weights as author's calls;
- `represents = 3` (owner's direction of 2026-12-09, with this plan's reason), `feed_share = 0`, `sink_speed` (a snail that lets go sinks; assumption if no source);
- `[forager] walks_glass = true, sold = true, stocking_l_per_head`, and `rock_chance = 0.333…` (author's call);
- two stages, `young` (not breeding) and `adult` (breeding, which 2c makes use of). `young.c_share` is the size of a snail a few millimetres long, as arrives with rock;
- `brood_size`, `brood_reserve` and `brood_days`, which `validate` requires, given values and marked as read from 2c on;
- a `sheet.toml` in the shape of Tisbe's.

Write the changelog entry (this plan's author's calls and the frozen trochus numbers) in the same commit.

- [ ] **Step 4: Implement the reading and the checks; run the tests**

Run: `cargo test -p reef-core --release animal::species`
Expected: PASS. `stock` is empty until Task 2 adds `stock.bin`, so `ForagerDef::stock` is `Vec::new()` here.

- [ ] **Step 5: Run the core suite and commit**

Run: `cargo test -p reef-core --release`
Expected: PASS. A new tank still holds only copepods: a trochus is never seeded with rock (cast design, section 4).

```bash
git add crates/reef-core/animals/trochus crates/reef-core/src docs/params-changelog.md
git commit -m "The trochus is read as the first forager species, its numbers frozen with their sources."
```

---

### Task 2: The forager's brain: a network with memory and reward-gated Hebbian learning

**Files:**
- Create: `crates/reef-core/src/animal/forager.rs` (register in `animal/mod.rs`)
- Create: `crates/reef-core/animals/trochus/stock.bin` (an empty stock, `write_forager_stock(&[])`, until Task 8 fits one)
- Test: unit tests in `forager.rs`

**Interfaces:**
- Produces (in `forager.rs`):
  - `pub const F_IN: usize = 32; pub const F_HID: usize = 16; pub const F_OUT: usize = 7;`
  - `pub const N_W: usize = F_HID * F_IN + F_HID * F_HID + F_OUT * F_HID + F_OUT;`
    - The weight vector holds, in order: inputs→hidden, hidden→hidden (from the previous step), hidden→outputs, then the output biases. The bias of the hidden layer is the input `FIN_ONE`.
    - `pub const N_PLASTIC: usize = N_W - F_OUT;` (the biases do not learn).
  - `pub const W_LEARN_MAX: f32 = 4.0;`
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct ForagerNet { pub w: Vec<f32> /* N_W */, pub plast: Vec<[f32; 4]> /* N_PLASTIC: A, B, C, D */, pub eta: f32, pub modw: [f32; 3] /* gain, harm, bias */ }`
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct ForagerMind { pub learned: Vec<f32> /* N_W */, pub hidden: [f32; F_HID], pub trace: Vec<f32> /* N_PLASTIC */, pub traced: u32, pub last_m: f32 }`
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct ForagerBrain { pub net: ForagerNet, pub mind: ForagerMind, pub from_stock: Option<u32> }`
  - `impl ForagerNet { pub fn naive() -> ForagerNet; pub fn is_valid(&self) -> bool }`. `naive`: every weight 0, except the output biases of `SOUT_HOLD` and `SOUT_EAT`, which are +3 (it holds, eats and stands still). Its plasticity is 0 and `eta` is 0.
  - `impl ForagerBrain { pub fn new(net: ForagerNet, from_stock: Option<u32>) -> ForagerBrain; pub fn think(&mut self, x: &[f32; F_IN]) -> [f32; F_OUT]; pub fn learn(&mut self, gain: f32, harm_gained: f32); pub fn learned_change(&self) -> f32; pub fn is_finite(&self) -> bool }`
    - `think`: `h' = tanh(W_in·x + W_rec·h)`, `o = sigmoid(W_out·h' + b)`, using `mind.learned`. It adds to the trace, per connection, `A·pre·post + B·pre + C·post + D`. The pre and post values are `x_j` and `h'_i` (input connections), `h_j` (old) and `h'_i` (recurrent connections), `h'_j` and `o_i` (output connections). It stores `h'` and counts `traced += 1`.
    - `learn`: `m = tanh(modw[0]·gain + modw[1]·harm_gained + modw[2])`; each learned weight `+= eta·m·trace/traced`, clamped to ±`W_LEARN_MAX` (a non-finite result stays at the old value); the trace is zeroed and `traced` set to 0; `last_m = m`. With `traced == 0` nothing changes.
    - `learned_change`: the mean of `|learned − net.w|`.
  - `pub fn to_outputs(o: &[f32; F_OUT]) -> [f32; S_OUT]`: the forager's outputs placed by the swarm's `SOUT_*` names. The forager output order is `SOUT_DIR_X, SOUT_DIR_Y, SOUT_SPEED, SOUT_EAT, SOUT_HOLD, SOUT_BREED, SOUT_CROSS`, named `FOUT_*` here. An output the swarm has and the forager lacks is 0.5. `FOUT_BREED` is passed as 0 until 2c.
  - `pub fn read_forager_stock(name: &str, bytes: &[u8]) -> Result<Vec<ForagerNet>, String>` and `pub fn write_forager_stock(nets: &[ForagerNet]) -> Vec<u8>`. The format is the magic `b"RFST"`, a `u32` version 1, then the postcard bytes. A net of the wrong length or a non-finite number is refused by the species' name.
  - `built_in_animals` fills `ForagerDef::stock` from `include_bytes!("../../animals/trochus/stock.bin")`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_naive_net_holds_and_eats_and_stands_still() {
    let mut b = ForagerBrain::new(ForagerNet::naive(), None);
    let o = to_outputs(&b.think(&[0.0; F_IN]));
    assert!(o[SOUT_HOLD] > 0.9 && o[SOUT_EAT] > 0.9);
    assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-6 && (o[SOUT_DIR_X] - 0.5).abs() < 1e-6);
}

#[test]
fn memory_carries_from_step_to_step() {
    let mut net = ForagerNet::naive();
    net.w[F_HID * F_IN] = 2.0; // hidden 0 feeds itself
    net.w[0] = 3.0; // input 0 drives hidden 0
    let mut b = ForagerBrain::new(net, None);
    let mut x = [0.0; F_IN];
    x[0] = 1.0;
    b.think(&x);
    let kept = b.think(&[0.0; F_IN]);
    assert!(b.mind.hidden[0] > 0.5, "the pulse is remembered: {:?}", kept);
}

#[test]
fn learning_needs_the_modulating_signal_and_stays_bounded() {
    let mut net = ForagerNet::naive();
    net.plast.iter_mut().for_each(|p| *p = [1.0, 0.0, 0.0, 0.0]);
    net.eta = 1.0;
    net.modw = [0.0, 0.0, 0.0]; // m = 0: no learning
    let mut b = ForagerBrain::new(net.clone(), None);
    let x = [1.0; F_IN];
    b.think(&x);
    b.learn(1.0, 0.0);
    assert_eq!(b.learned_change(), 0.0);
    net.modw = [5.0, 0.0, 0.0];
    let mut b = ForagerBrain::new(net, None);
    for _ in 0..10_000 {
        b.think(&x);
        b.learn(1.0, 0.0);
    }
    assert!(b.learned_change() > 0.0);
    assert!(b.mind.learned.iter().all(|w| w.is_finite() && w.abs() <= W_LEARN_MAX));
    assert_eq!((b.mind.traced, b.mind.trace.iter().all(|t| *t == 0.0)), (0, true));
}

#[test]
fn a_nan_sense_does_not_poison_the_learned_weights() {
    let mut net = ForagerNet::naive();
    net.plast.iter_mut().for_each(|p| *p = [1.0, 1.0, 1.0, 1.0]);
    (net.eta, net.modw) = (1.0, [1.0, 0.0, 1.0]);
    let mut b = ForagerBrain::new(net, None);
    let mut x = [0.0; F_IN];
    x[3] = f32::NAN;
    b.think(&x);
    b.learn(f32::NAN, 0.0);
    assert!(b.is_finite());
}

#[test]
fn a_stock_reads_back_and_refuses_damage() {
    let nets = vec![ForagerNet::naive(), ForagerNet::naive()];
    let bytes = write_forager_stock(&nets);
    assert_eq!(read_forager_stock("trochus", &bytes).unwrap(), nets);
    assert!(read_forager_stock("trochus", &bytes[..bytes.len() - 3]).unwrap_err().contains("trochus"));
    assert_eq!(read_forager_stock("trochus", &write_forager_stock(&[])).unwrap(), vec![]);
}
```

`think` sets a non-finite input to 0 before use. `learn` treats a non-finite `gain` or `harm_gained` as 0.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p reef-core --release animal::forager`
Expected: FAIL (module missing).

- [ ] **Step 3: Implement `forager.rs` and write the empty `stock.bin`**

Write the empty stock with a one-off `#[test] #[ignore]` helper. Better: a `const` byte string checked by a test against `write_forager_stock(&[])`. The second needs no ignored test.

- [ ] **Step 4: Run them and see them pass**

Run: `cargo test -p reef-core --release animal::forager animal::species`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal crates/reef-core/animals/trochus/stock.bin
git commit -m "A forager's network remembers its last step and learns in life where a signal from its body allows."
```

---

### Task 3: Foragers in the tank's records: the list, conservation, the check and the file

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Forager`, `Animals::foragers`, `carbon_by_species`, `elements`, `check`)
- Modify: `crates/reef-core/src/save/mod.rs` (format note), `crates/reef-core/src/save/v13.rs` (upgrade: no foragers)
- Modify: `crates/reef-core/src/world.rs` (the pinned byte tests near 3616 that build the file's tail from `w.animals`, if their expected bytes change)
- Test: unit tests in `animal/mod.rs`, `save`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct Forager { pub a: Animal, pub brain: ForagerBrain }`
  - `Animals::foragers: Vec<Forager>`, saved after `list`, in booking order.
  - `Animals::elements`, `carbon_by_species` and `check` cover foragers. `check` also refuses a forager of a swarm species, and a forager whose brain is not `is_finite` or has vectors of the wrong length.
  - `pub fn Animals::forager_count(&self, walks_glass: bool) -> usize`: living foragers, or only those whose species walks the glass.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn foragers_are_counted_in_the_elements_and_checked() {
    let mut animals = animals(vec![animal(0, 1.0, 1.0)]);
    let snail = tests::forager(1, 4.0, 4.0); // a trochus adult with the naive brain
    let c = snail.a.carbon();
    animals.foragers.push(snail);
    assert!(animals.elements().rel_diff(biomass_elements().scaled(animals.list[0].carbon() + c)) < 1e-12);
    assert!((animals.carbon_by_species()[1] - c).abs() < 1e-18);
    animals.check().unwrap();
    animals.foragers[0].brain.mind.learned[5] = f32::NAN;
    assert!(animals.check().unwrap_err().contains("animal 1"));
}

// save
#[test]
fn a_format_13_tank_loads_with_no_foragers() { /* through the existing v13 fixture path */ }
#[test]
fn foragers_survive_a_save_and_load() { /* a small world with one forager, saved and read, equal */ }
```

`tests::forager(id, x, y) -> Forager` is a test helper next to `tests::animal`, and is used by later tasks.

- [ ] **Step 2: Run them and see them fail; implement; run them and see them pass**

Run: `cargo test -p reef-core --release animal:: save::`
Expected: PASS after the implementation. If the file's bytes change, the pinned save tests are re-pinned, each with its "Re-pinned on 2026-12-09" line in the shape of the existing ones.

- [ ] **Step 3: Commit**

```bash
git commit -am "The tank keeps its foragers in a list of their own, counted, checked and saved in format 14."
```

---

### Task 4: The front glass as a place to stand, and what a forager senses

**Files:**
- Modify: `crates/reef-core/src/animal/senses.rs` (new `glass_slot`, `sense_forager`; `ScentMap::build` counts foragers)
- Modify: `crates/reef-core/src/animal/forager.rs` (the `FIN_*` constants)
- Test: unit tests in `senses.rs`

**Interfaces:**
- Produces:
  - `pub fn glass_slot(w: &World, fx: usize, fy: usize) -> Option<usize>`: the slot of the glass tile in front of the front layer's fine cell (fx, fy), `glass_base + glass::tile_of(fx / FINE, fy / FINE, w.grid.w)`. It is `None` where the front cell is not water, a coral fills that fine cell, or (fx, fy) lies beyond the tank. A tile with open share 0 is therefore never stood on.
  - The glass as a forager meets it:
    - its light is the front layer's light at that cell times `faces::vertical_share`, as the glass film's own light is;
    - its current is 0, because the boundary layer holds it;
    - its scent and crowd are those of the front layer's cell.
  - `ScentMap::build(animals, w)` also counts every forager (a forager on the glass in the front layer's cell), weighted by its species' `represents`, as the swarm's are.
  - Forager senses in `forager.rs`, as constants `FIN_*` (no `SIN_*` reused):
    - 0 `FIN_LIGHT`, 1 `FIN_LIGHT_AHEAD` (one fine cell along the heading);
    - 2 to 5 `FIN_TASTE_UP`, `FIN_TASTE_RIGHT`, `FIN_TASTE_DOWN`, `FIN_TASTE_LEFT` (on the glass: the glass tiles' food at those fine cells);
    - 6 `FIN_FOOD_HERE`;
    - 7 `FIN_TASTE_FRONT` and 8 `FIN_TASTE_BACK`: the food at the same fine cell one place frontwards (Rock→Front→glass) or backwards, as a difference from here; 0 where there is none (frontwards from the glass, backwards from the rock layer);
    - 9 `FIN_ON_SURFACE`, 10 `FIN_ON_GLASS`, 11 `FIN_TOUCH_CORAL`;
    - 12 `FIN_CROWD` (the scent map's count in its environment cell, log-scaled);
    - 13 to 15 `FIN_CURRENT`, `FIN_CURRENT_X`, `FIN_CURRENT_Y`;
    - 16 `FIN_RESERVE`, 17 `FIN_HARM`, 18 `FIN_O2_STRESS`, 19 `FIN_TAN_STRESS`;
    - 20 `FIN_SINCE_MEAL` (log of hours), 21 `FIN_STAGE`;
    - 22 to 25 `FIN_SCENT`;
    - 26 `FIN_HEADING_X`, 27 `FIN_HEADING_Y`;
    - 28 `FIN_GAIN` (the last body step's gain, Task 5);
    - 29 `FIN_BLOCKED` (1 when its last move asked for speed and stayed);
    - 30 `FIN_DEPTH` (Rock 0, Front 0.5, glass 1, Back 0);
    - 31 `FIN_ONE`.

    Taste and light are log-scaled with the swarm's references (`log_scaled(_, 0.05)` and `(_, 100.0)`).
  - `pub(crate) fn sense_forager(w: &World, cache: &Cache, scent: &ScentMap, def: &AnimalDef, f: &Forager) -> [f32; F_IN]`. Every entry is finite.
  - `Forager` gains `pub on_glass: bool`, `pub gain: f32` and `pub blocked: bool` (all saved; default false, 0, false). `on_glass` is only ever set with `a.layer == Layer3::Front`, and `Animals::check` refuses anything else.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_glass_is_stood_on_where_water_lies_behind_it() {
    let w = testutil::small_world(7);
    let (fx, fy) = open_front_cell(&w); // a front water fine cell with no coral
    let tile = crate::glass::tile_of(fx / FINE, fy / FINE, w.grid.w);
    assert_eq!(glass_slot(&w, fx, fy), Some(w.glass_base() + tile));
    let (sx, sy) = front_sand_cell(&w);
    assert_eq!(glass_slot(&w, sx, sy), None);
    assert_eq!(glass_slot(&w, usize::MAX / 4, 0), None);
}

#[test]
fn a_forager_on_glass_tastes_the_glass_film_and_senses_the_front_behind() {
    let mut w = testutil::small_world(7);
    let (fx, fy) = open_front_cell(&w);
    let slot = glass_slot(&w, fx, fy).unwrap();
    put_phototroph_film(&mut w, slot, 1e-6);
    let mut f = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
    (f.a.layer, f.on_glass) = (Layer3::Front, true);
    let cache = w.build_cache();
    let scent = ScentMap::build(&w.animals, &w);
    let x = sense_forager(&w, &cache, &scent, &w.animals.defs[1], &f);
    assert_eq!((x[FIN_ON_GLASS], x[FIN_DEPTH], x[FIN_ONE]), (1.0, 1.0, 1.0));
    assert!(x[FIN_FOOD_HERE] > 0.0 && x[FIN_TASTE_BACK] < 0.0, "the glass is richer than the water behind");
    assert_eq!((x[FIN_CURRENT], x[FIN_TASTE_FRONT]), (0.0, 0.0));
    assert!(x.iter().all(|v| v.is_finite()));
}

#[test]
fn senses_on_a_closed_tile_are_finite() {
    // a forager with on_glass in front of sand: no food, FIN_ON_SURFACE 0, every entry finite
}
```

`open_front_cell`, `front_sand_cell` and `put_phototroph_film` are test helpers in `senses::tests`.

- [ ] **Step 2: Run them and see them fail; implement; run the core suite**

Run: `cargo test -p reef-core --release`
Expected: PASS, with the swarm's tests unchanged.

- [ ] **Step 3: Commit**

```bash
git commit -am "A forager can stand on the inside of the front pane; it senses its world in 32 numbers."
```

---

### Task 5: Foragers live: moving, crawling onto the glass, eating, learning, dying

**Files:**
- Create: `crates/reef-core/src/animal/crawl.rs` (`move_forager`), registered in `animal/mod.rs`
- Modify: `crates/reef-core/src/animal/body.rs` (`graze_slot` taken out of `intake`'s surface branch; `intake` calls it, behaving exactly as before)
- Modify: `crates/reef-core/src/world.rs` (`animals_turn` steps foragers; `build_cache` lifts the glass's stand-in; the cache is dropped when the count of glass walkers goes to or from 0)
- Test: unit tests in `crawl.rs`, `body.rs`, `world.rs`

**Interfaces:**
- Consumes: `ForagerBrain::think/learn` (Task 2), `glass_slot` and `sense_forager` (Task 4), `move_animal` and `body_step` (unchanged).
- Produces:
  - `pub(crate) fn graze_slot(w: &World, cache: &Cache, def: &AnimalDef, slot: usize, eat: f32, dt_s: f64) -> Intake`: the surface branch of `intake` as it is today, for any slot.
  - `pub fn move_forager(w: &World, f: &mut Forager, out: &[f32; S_OUT], dt_s: f64) -> Moved`, in this order:
    1. **On the glass** (`on_glass`):
       - When the tile under it is closed, or `SOUT_HOLD ≤ 0.5`, `on_glass` is cleared and it continues as an animal in the front layer's water.
       - When `SOUT_CROSS < 0.25` and the front cell behind it is water or a surface, `on_glass` is cleared, and it stands in the front layer, holding.
       - Otherwise it crawls on the pane at `SOUT_SPEED × speed_crawl` along `SOUT_DIR_X/Y`, in parts of at most half a fine cell, stopping before a fine cell with no `glass_slot`, with no current. It returns.
    2. **Onto the glass:** in the front layer, holding a surface or in water, with `SOUT_CROSS > 0.75` and `SOUT_HOLD > 0.5`, where `glass_slot` at its cell is `Some`, it sets `on_glass` and returns.
    3. **Between rock and front, holding:** with `SOUT_CROSS` asking for it, where the target layer's fine cell at its place is a `Surface` (front rock or sand continuing the rock layer's face), it changes layer and stays holding.
    4. **Otherwise** `move_animal`. Afterwards, an animal that holds no surface and has `speed_swim == 0` moves down by `sink_speed × dt_s`, in parts, stopping on the first solid or surface it meets (a snail that lets go sinks).
    5. `blocked` is set when `SOUT_SPEED > 0.1` and the place did not change.
  - In `animals_turn`, after the swarm's moves:
    - Each step: a `ScentMap` is built when any forager lives. Each forager senses, thinks (`to_outputs`) and moves (`move_forager`), side by side as the swarm does.
    - On body steps, in forager order after the swarm, each forager eats. On the glass that is `graze_slot` of its tile with `SOUT_EAT`; elsewhere `intake`. Then `body_step`, booked as the swarm's are; on the glass it breathes the open water. Then:
      - `gain = (r.ate_c · assim / a.c) / dt_days`, log-scaled as `ln(1 + gain)`;
      - `harm_gained = max(r.d_harm, 0) / dt_days`;
      - `brain.learn(gain, harm_gained)`;
      - the gain is stored for `FIN_GAIN`.
    - A dead forager becomes particles where it is, through `body_step`'s booking. One that reaches the overflow is exported. Both are counted by `represents` in `today.died` and `today.exported`.
    - Foragers do not breed in 2b: `SOUT_BREED` is passed to nothing.
  - `build_cache`: the glass slots of open tiles get `stand_in = false` when `self.animals.forager_count(true) > 0`. `self.cache = None` is set wherever that count crosses 0: death or export in `animals_turn`, and Task 10's commands.

- [ ] **Step 1: Write the failing tests**

```rust
// body.rs
#[test]
fn intake_on_a_surface_is_graze_slot_of_its_slot() { /* the same Intake from both, on above_rock's slot */ }

// crawl.rs
#[test]
fn a_crawler_climbs_from_the_front_onto_the_glass_and_back() { /* holds, SOUT_CROSS 1 → on_glass; 0 → off, in Front, holding */ }
#[test]
fn a_crawler_on_a_closed_tile_drops_into_the_front_water() { /* front sand put behind its tile: next move clears on_glass */ }
#[test]
fn a_crawler_on_the_glass_stops_at_a_closed_tile() { /* crawling toward front sand: stays on the last open fine cell, blocked */ }
#[test]
fn a_snail_that_lets_go_sinks() { /* open water, holding nothing, no current: y grows by sink_speed·dt/FINE_M */ }
#[test]
fn a_crawler_crosses_from_rock_to_front_where_the_face_continues() { /* holding, SOUT_CROSS 1, front surface at its place */ }

// world.rs
#[test]
fn a_trochus_grazes_the_glass_and_every_mole_is_kept() {
    let mut w = small_world_with_glass_film(7); // 2a's helper: a film on a glass tile
    let start = w.inventory();
    let (snail, slot) = on_glass_over_the_film(&w); // a Forager with on_glass, naive brain (holds, eats)
    let tile_c = |w: &World| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>();
    w.animals.foragers.push(snail);
    let before = tile_c(&w);
    for _ in 0..COR_EVERY { w.step(); }
    assert!(tile_c(&w) < before, "the film is grazed");
    assert!(w.animals.today.eaten_c_of(1) > 0.0);
    assert!(w.drift_since(&start) < 1e-12);
}

#[test]
fn the_glass_loses_its_stand_in_only_while_a_glass_walker_lives() {
    let mut w = testutil::small_world(7);
    let g = w.glass_base();
    let open = first_open_tile(&w);
    assert!(w.build_cache().stand_in[g + open]);
    w.animals.foragers.push(crate::animal::tests::forager(0, 4.0, 4.0));
    assert!(!w.build_cache().stand_in[g + open]);
    // killed by old age: the cache is dropped and rebuilt with the stand-in back
    w.animals.foragers[0].a.age_s = 1e12;
    run_until_body_step(&mut w);
    assert!(w.animals.foragers.is_empty() && w.cache_stand_in(g + open));
}

#[test]
fn a_forager_learns_from_what_it_eats() {
    // a forager with plasticity on, over a rich rock film, for 3 body steps: learned_change > 0
}
```

- [ ] **Step 2: Run them and see them fail; implement; run the core suite**

Run: `cargo test -p reef-core --release`
Expected: PASS, with the suite's time near 2a's (103 s together with reef's).

- [ ] **Step 3: Commit**

```bash
git commit -am "Foragers sense, think, crawl onto the glass, graze, learn from their meals and die; the glass's grazers lose their stand-in while a snail lives."
```

---

### Task 6: The animals picture carries foragers (protocol 10)

**Files:**
- Modify: `crates/reef/src/serve/animals.rs` (foragers after the swarm, never left out by the cap; layer 3; heading in `flags`)
- Modify: `crates/reef/src/serve/wire.rs` (`PROTOCOL = 10`, the doc block "What changed from protocol 9"), `crates/reef/client/js/protocol.js`
- Modify: `crates/reef/client/js/animals.js` (`parseAnimals` reads the heading; `GLASS = 3`; `ANIMAL_DEPTH[3]` = the glass's depth)
- Test: `serve/animals.rs` tests; node tests for `animals.js`

**Interfaces:**
- Produces:
  - The picture's per-animal bytes are unchanged in size (12). `layer` 3 means a forager with `on_glass`. `flags` bit 0 is on a surface (as before); bits 1 to 4 are the heading in 16 steps, `round(heading / (2π) · 16) mod 16`.
  - The cap `MAX_ANIMALS_SENT` applies to swarm animals only. Foragers are always sent, after them.
  - JS `parseAnimals` returns `heading: Float32Array` in radians. `export const GLASS = 3;`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn foragers_follow_the_swarm_and_are_never_capped() {
    let mut w = tank();
    let mut f = reef_core::animal::testing::forager(9_999, 10.0, 10.0);
    (f.a.layer, f.on_glass) = (Layer3::Front, true);
    f.a.heading = std::f32::consts::FRAC_PI_2;
    w.animals.foragers.push(f);
    let got = read(&picture_of(&w.animals, 1));
    assert_eq!(got.len(), 2);
    let last = got[1];
    assert_eq!((last.0, last.4, (last.6 >> 1) & 15), (9_999, 3, 4));
}
```

(`reef_core::animal::testing` is a `#[cfg(any(test, feature = "testing"))]` module exposing Task 3's `forager` helper to the reef crate. If the crate has no such feature, the test builds the `Forager` from `Animal` and `ForagerBrain::new(ForagerNet::naive(), None)` directly.)

```js
test("parseAnimals reads the glass layer and the heading", () => {
  const a = parseAnimals(bytesOf([{ id: 1, x: 2, y: 3, species: 1, layer: 3, stage: 1, flags: 1 | (4 << 1) }]));
  assert.equal(a.layer[0], GLASS);
  assert.ok(Math.abs(a.heading[0] - Math.PI / 2) < 1e-6);
});
```

- [ ] **Step 2: Run them and see them fail; implement; run them and see them pass**

Run: `cargo test -p reef --release serve::animals && node --test crates/reef/client/test/`
Expected: PASS (the node test folder as the repository has it; check the 2a plan's Task 4 for the exact command).

- [ ] **Step 3: Commit**

```bash
git commit -am "The animals picture carries the foragers, the glass and a heading (protocol 10)."
```

---

### Task 7: The trochus drawn, on rock and on the glass

**Files:**
- Create: `crates/reef/client/js/trochus.js` (pure: the snail's pixel art from heading, place of depth and light)
- Modify: `crates/reef/client/js/animals.js` (draws species by name from hello's `animal_species`: Tisbe as today, trochus by `trochus.js`)
- Test: node tests for `trochus.js`

**Interfaces:**
- Produces:
  - `export function trochusSprite(view, headingRad)`. `view` is `"side"` on rock and sand, `"foot"` on the glass. It returns `{ w, h, px: Uint8Array /* palette indices, 0 = clear */, ax, ay }`, the anchor being the foot's middle.
  - The snail is about 2.5 cm, 17 art pixels (1.5 mm each) across. The side view is a conical shell with oblique mottled bands, mirrored for headings pointing left. The foot view, seen through the pane, is an oval foot with the shell's rim behind it, rotated by the heading in 16 steps.
  - The palette is the real animal's look. Colours are lit as `animals.js` lights the copepod (the light at its place) and hazed by depth. Its `alpha` is never above the glass haze's.

- [ ] **Step 1: Write the failing tests**

```js
test("the side view faces where the snail crawls", () => {
  const r = trochusSprite("side", 0), l = trochusSprite("side", Math.PI);
  assert.deepEqual(mirror(r), l);
  assert.ok(r.w >= 15 && r.w <= 19);
});
test("the foot view turns with the heading", () => {
  assert.notDeepEqual(trochusSprite("foot", 0).px, trochusSprite("foot", Math.PI / 2).px);
});
```

- [ ] **Step 2: Run them and see them fail; implement; run them and see them pass**

- [ ] **Step 3: Render a screenshot for the owner**

Try `tools/screenshots` or the browser extension on a served scratch tank with a few snails. If neither is available here (as in 2a), say so in the handoff. The owner's look closes this task's acceptance (framework design, section 10), but it does not hold up the next tasks.

- [ ] **Step 4: Commit**

```bash
git commit -am "The trochus is drawn as pixel art: its shell from the side on rock, its foot through the glass."
```

---

### Task 8: The trochus's starter brains, fitted offline to a written rule

**Files:**
- Create: `crates/reef-core/src/animal/seed.rs` (the offline rule, recording, the fit; never called in a step)
- Modify: `crates/reef/src/main.rs` (subcommand `reef seed-forager <species> --tank FILE --snails N --steps S --out PATH`)
- Modify: `crates/reef-core/animals/trochus/stock.bin` (written by the on-demand run), `docs/gates-stage3.md` (the fit's record)
- Test: unit tests in `seed.rs`; one `reef` test running `seed-forager` on a tiny world for a few steps

**Interfaces:**
- Produces:
  - `pub fn trochus_rule(x: &[f32; F_IN]) -> [f32; F_OUT]`. It never runs in a tank (framework design, section 8). Its form is an author's call, each line citing the species file's sources:
    - it always holds and eats;
    - it crawls fast where food is little and slowly where food is rich: speed `= max(0.2, 1 / (1 + food_here / 0.5))` on the log-scaled taste;
    - it turns up the taste gradient when the gradient's length is above 0.05; otherwise it keeps its heading, and turns 90° to its right when blocked;
    - it crosses frontwards when `FIN_TASTE_FRONT > 0.1` and backwards when `FIN_TASTE_BACK > 0.1`.
  - `pub struct Recording { pub runs: Vec<Vec<([f32; F_IN], [f32; F_OUT])>> }`, one run per snail, in time order.
  - `pub fn record(w: &mut World, snails: usize, steps: usize, seed: u64) -> Recording`. It places `snails` foragers on random surfaces with a stand-in brain that answers by `trochus_rule`, steps the world `steps` times and records each snail's senses and the rule's outputs. The world is a copy and is thrown away.
  - `pub struct FitReport { pub mse: f64, pub agreement: f64 /* share of samples where every output is within 0.1 of the rule's */ }`
  - `pub fn fit(rec: &Recording, seed: u64, tries: usize) -> (ForagerNet, FitReport)`, in two stages:
    1. Inputs→hidden and hidden→hidden weights are drawn from `N(0, 1/√fan_in)`, the recurrent block scaled to spectral radius 0.9. The output layer is solved by ridge regression (λ = 1e-3) on the logit of the rule's outputs clamped to [0.02, 0.98], with the hidden state run through each recorded run from 0.
    2. A (1+1) evolution strategy, step 0.02 with the 1/5 rule, `tries` times over all inherited weights, keeping whichever is better by MSE.

    Plasticity is set to `N(0, 0.01)` per number, `eta = 0.05` and `modw = [1, -1, 0]`, all drawn from `seed`. The result is deterministic for a given seed.
  - `reef seed-forager` writes 8 nets (seeds 1 to 8, best MSE first) with `write_forager_stock` and prints each `FitReport`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_rule_holds_eats_and_keeps_moving() {
    let mut x = [0.0; F_IN];
    x[FIN_ON_SURFACE] = 1.0;
    let o = to_outputs(&trochus_rule(&x));
    assert_eq!((o[SOUT_HOLD], o[SOUT_EAT]), (1.0, 1.0));
    assert!(o[SOUT_SPEED] >= 0.2);
}

#[test]
fn the_fit_copies_a_simple_rule() {
    // a recording made from synthetic senses (no world): 4 runs of 200 samples
    let rec = synthetic_recording(4, 200, 7);
    let (net, rep) = fit(&rec, 1, 300);
    assert!(net.is_valid());
    assert!(rep.agreement > 0.8, "{rep:?}");
    assert_eq!(fit(&rec, 1, 300).1, rep, "deterministic");
}

// reef crate
#[test]
fn seed_forager_runs_on_a_tiny_tank() {
    // `reef seed-forager trochus --tank tiny.reef --snails 2 --steps 5 --out stock.bin`: a stock of 8 that reads back
}
```

- [ ] **Step 2: Run them and see them fail; implement; run them and see them pass**

Run: `cargo test -p reef-core --release animal::seed && cargo test -p reef --release seed_forager`
Expected: PASS.

- [ ] **Step 3: The on-demand fit (once, not in the suite)**

Run: `reef new --seed 7 --out $SCRATCH/seed.reef` (the session's scratchpad), then `reef seed-forager trochus --tank $SCRATCH/seed.reef --snails 40 --steps 2000 --out crates/reef-core/animals/trochus/stock.bin`.
Expected: 8 nets, with each net's MSE and agreement printed. These go in `docs/gates-stage3.md` under "Patch 2b: the trochus seed" as they come out. They are a record, not a gate: whether the stock keeps the seeded behaviour is a finding of 2c's hatchery (framework design, section 12).

- [ ] **Step 4: Commit**

```bash
git add crates/reef-core/src/animal/seed.rs crates/reef/src/main.rs crates/reef-core/animals/trochus/stock.bin docs/gates-stage3.md
git commit -m "The trochus's starter brains are fitted offline to its known behaviour (reef seed-forager)."
```

---

### Task 9: Live rock brings a young trochus now and then

**Files:**
- Modify: `crates/reef-core/src/world.rs` (beside the copepods' seeding near 545: `seed_rock_trochus`, called from `create_with` after the copepods)
- Modify: `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` (section 4, the first bullet: amended by the owner's ruling of 2026-12-09)
- Test: unit tests in `world.rs`

**Interfaces:**
- Consumes: `ForagerDef::rock_chance`, `ForagerDef::stock` (Task 8's fitted stock, or empty), `ForagerBrain::new`.
- Produces:
  - `fn seed_rock_trochus(&mut self)`. For each forager species with `rock_chance > 0`, in species order, it draws `Rng::new(seed ^ SALT_ROCK_FORAGER, 0, species)`. With `unit() < rock_chance` it places one young simulated animal. That animal:
    - is of stage 0, with `c = young.c_share × c_adult × 0.5` (a snail halfway through its young stage) and no reserve;
    - stands on a rock-layer surface fine cell drawn from the same generator among those `where_is` calls `Surface`;
    - has a brain from `stock[k]` with `k` drawn, or `ForagerNet::naive()` when the stock is empty;
    - has its signature drawn as the copepods' are.
  - Its carbon, nitrogen and phosphorus are taken from the rock's dead material in the same way as the copepods' (`live_rock.dead_c` and its N and P), so the tank's organic load is unchanged.
  - Only `create_with` calls it: an upgraded, migrated or imported tank gets none.
  - The cast design's section 4 now reads that live rock carries the whole cast and, by chance (`rock_chance`), one young trochus. The trade-sized snails are still bought.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn live_rock_brings_a_young_trochus_for_some_seeds_only() {
    let made: Vec<usize> = (0..30).map(|s| testutil::small_world(s).animals.foragers.len()).collect();
    assert!(made.iter().all(|&n| n <= 1));
    let with = made.iter().filter(|&&n| n == 1).count();
    assert!((3..=18).contains(&with), "about a third of 30 seeds: {with}");
    assert_eq!(testutil::small_world(4).animals.foragers, testutil::small_world(4).animals.foragers, "same seed, same rock");
}

#[test]
fn the_rock_trochus_is_young_on_rock_and_paid_for_by_the_dead_material() {
    let seed = (0..60).find(|&s| testutil::small_world(s).animals.foragers.len() == 1).unwrap();
    let w = testutil::small_world(seed);
    let f = &w.animals.foragers[0];
    assert_eq!((f.a.stage, f.on_glass, f.a.layer), (0, false, Layer3::Rock));
    assert!(matches!(where_is(&w, Layer3::Rock, f.a.x as usize, f.a.y as usize), Spot::Surface { .. }));
    // the organic load of a tank with the snail equals one made with rock_chance = 0, same seed
    assert!((organic_c(&w) - organic_c(&small_world_without_rock_trochus(seed))).abs() < 1e-12);
}
```

- [ ] **Step 2: Run them and see them fail; implement; run the core suite**

Run: `cargo test -p reef-core --release`
Expected: PASS. Tests that count a new tank's animals or pin a new tank's bytes are checked. A test that assumed no foragers in a new tank builds its world with `rock_chance = 0`, or picks a seed without a snail and says so.

- [ ] **Step 3: Commit**

```bash
git add crates/reef-core/src/world.rs docs/superpowers/specs/2026-12-07-stage3-cast-design.md
git commit -m "A new tank's live rock brings a young trochus with a chance of one in three (owner, 2026-12-09)."
```

---

### Task 10: The keeper buys and removes snails

**Files:**
- Modify: `crates/reef-core/src/equipment.rs` (`Command::AddAnimal`, `Command::RemoveAnimal`)
- Modify: `crates/reef-core/src/world.rs` (`apply`, `Event::AnimalAdded`, `Event::AnimalRemoved`)
- Modify: `crates/reef-core/src/params.rs` (`AnimalParams::max_foragers`, default 200, with the parameter file's entry and source line)
- Modify: `crates/reef/src/serve/wire.rs` (docs of both commands; hello's `animal_species[*].sold`, `stock`, `represents` and `suggested`)
- Modify: `crates/reef/client/js/shop.js` (an animal card per sold species; dragging places it), `crates/reef/client/js/controls.js` (both commands), `crates/reef/client/js/inspector.js` (Remove for a forager)
- Test: `world.rs` unit tests; node tests for `shop.js` (`animalCardsOf`, `addAnimalOf`)

**Interfaces:**
- Produces:
  - `Command::AddAnimal { species: String, brain: BrainChoice, layer: Layer3, glass: bool, x: usize, y: usize }` (`glass` only with `layer: Front`; refused otherwise) and `Command::RemoveAnimal { id: u64 }`. `BrainChoice::Stock(n)` indexes `ForagerDef::stock`, and `Naive` gives `ForagerNet::naive()`.
  - `AddAnimal` places one simulated adult (3 real snails) at the nearest fine cell within 4 fine cells of (x, y) where it can stand: a `Surface` of that layer, or with `glass` a cell where `glass_slot` is `Some`. The adult has `c = c_adult`, a reserve of half of `reserve_max`, and a signature drawn from the world's seed, the step and the new id. Its carbon, nitrogen and phosphorus are booked as imported in the ledger, as a shop frag's are (`add_shop_frag_with`).
  - `AddAnimal` is refused with a reason for:
    - an unknown species;
    - a species that is not `sold`, or not a forager;
    - no surface in reach;
    - the tank holding `max_foragers` foragers;
    - a stock net that does not exist.
  - `RemoveAnimal` takes a forager out, booked as exported. A swarm animal's id, or an unknown id, is refused.
  - Both drop the cache when the count of glass walkers crosses 0, and push their event beside `Event::Command`.
  - JS: `export function animalCardsOf(hello)` gives one card per `animal_species` entry with `sold`. `export function addAnimalOf(card, place, brain)` gives `{ AddAnimal: { species, brain, layer: "Rock" | "Front", glass, x, y } }`. The card reads "3 snails" (from `represents`) and "suggested for this tank: n" (hello's `suggested`, `round(tank litres / (stocking_l_per_head × represents))`). Glass is chosen when the drop lands over the front pane in the front layer's open water: `placeUnder` gains `{ layer: "glass" }` for the snail cards only.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_bought_snail_stands_on_the_nearest_surface_and_its_matter_is_booked() {
    let mut w = testutil::small_world(7);
    let start = w.inventory();
    let ((fx, fy), _) = above_rock(&w);
    w.apply(Command::AddAnimal { species: "trochus".into(), brain: BrainChoice::Naive, layer: Layer3::Rock, glass: false, x: fx, y: fy - 2 }).unwrap();
    let f = &w.animals.foragers[0];
    assert!(matches!(where_is(&w, Layer3::Rock, f.a.x as usize, f.a.y as usize), Spot::Surface { .. }));
    assert!(w.drift_since(&start) < 1e-12, "imported, not made");
}

#[test]
fn buying_is_refused_where_it_cannot_be() {
    let mut w = testutil::small_world(7);
    let ledger = w.ledger.clone();
    for (species, layer, x, y, why) in [
        ("tisbe", Layer3::Rock, 4, 4, "not sold"),
        ("trochus", Layer3::Back, 4, 4, "surface"),
        ("trochus", Layer3::Rock, 100_000, 4, "surface"),
        ("nobody", Layer3::Rock, 4, 4, "no animal species"),
    ] {
        let e = w.apply(Command::AddAnimal { species: species.into(), brain: BrainChoice::Naive, layer, glass: false, x, y }).unwrap_err();
        assert!(e.to_string().contains(why), "{e}");
    }
    assert!(w.animals.foragers.is_empty() && w.ledger == ledger);
    // the 201st forager; glass: true with layer Rock
}

#[test]
fn removing_takes_a_forager_out_and_refuses_a_copepod() { /* exported booked; a copepod's id refused */ }
```

```js
test("only sold species get a card, and a drop on the pane goes on the glass", () => { /* animalCardsOf, addAnimalOf */ });
```

- [ ] **Step 2: Run them and see them fail; implement; run both suites**

Run: `cargo test -p reef-core --release && cargo test -p reef --release && node --test …`
Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git commit -am "The keeper buys trochus in the shop and can remove one; both are logged."
```

---

### Task 11: A forager in the inspector

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs` (`animal` finds foragers too; the layer `animals` counts foragers in their species' heads)
- Modify: `crates/reef/src/serve/wire.rs` (the answer's doc), `crates/reef/client/js/inspector.js` (the forager's lines and its Remove button)
- Test: `inspect.rs` unit test; node test for the inspector's text

**Interfaces:**
- Produces:
  - `GET api/animal/{id}` for a forager has every field the swarm animal's answer has, except `dials`. It adds:
    - `"layer": "glass"` where it stands on the glass;
    - `"brain": { "from_stock": n | null, "learned_change": f, "last_signal": m }`.
  - `represents` is 1.
  - Clicking a snail selects it as clicking a copepod does. The inspector shows its body, "learned: x since it was bought" and a Remove button (`RemoveAnimal`, asked to confirm as `RemoveCoral` is).

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn a_forager_answer_tells_its_brain() {
    let mut w = crate::test_world::small(3, 0);
    w.animals.foragers.push(forager(77, 10.0, 10.0));
    let v = animal(&w, 77).unwrap();
    assert_eq!((v["species"].as_str(), v["represents"].as_u64()), (Some("trochus"), Some(1)));
    assert_eq!(v["brain"]["learned_change"].as_f64(), Some(0.0));
    assert!(v.get("dials").is_none());
}
```

- [ ] **Step 2: Run it and see it fail; implement; run the reef suite and the node tests**

- [ ] **Step 3: Commit**

```bash
git commit -am "The inspector answers a snail: its body, its stock and what it has learnt; it can be removed from there."
```

---

### Task 12: Cost, rebase on stage 3, and the handoff

**Files:**
- Modify: `docs/gates-stage3.md` ("Patch 2b: speed"), `docs/handoff-stage3-patch2.md` (2b done; 2c starts from), `docs/params-changelog.md` (only if a number moved, with its reason)

- [ ] **Step 1: Rebase on stage 3**

Run: `git fetch . stage3 && git rebase stage3`. Resolve conflicts with the Tisbe work: keep both. The swarm's senses and rule are theirs, the forager's are this plan's. Then run both suites.
Expected: PASS, together under 8 minutes (2a measured 103 s).

- [ ] **Step 2: Measure the cost**

Run the 2a measurement (default tank `reef new --seed 7`, 2 threads, `reef bench --steps 780`, each file twice) on the tank as made, and again with 20 simulated trochus (60 real) bought on rock and glass through `AddAnimal`.
Expected: both numbers are recorded. The goal is the snails costing well under the copepods' share. Over +5 % is reported to the owner, not tuned silently.

- [ ] **Step 3: Write the handoff and commit**

The handoff covers:
- what 2b built;
- what is open for the owner: the snail's screenshot, the haze, and the seed's agreement;
- where 2c starts:
  - sexes on `Forager`;
  - `FOUT_BREED` as the spawn output;
  - gametes in the pool and the sperm-limitation curve;
  - trochus larvae as swarm-plan animals with larval data;
  - settling into a forager with the parents' mutated brain (`ForagerNet` mutation, `mutation_sigma`);
  - the forager hatchery selecting from `stock.bin`;
- that patch 2's multi-day side-world check runs once after 2c.

```bash
git commit -am "Patch 2b's cost, the trochus seed's record and the handoff for 2c."
```
