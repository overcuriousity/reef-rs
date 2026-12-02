# Stage 1, Plan 1: Simulation Core and Headless Warm-up — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A deterministic Rust simulation of the tank's water, light, rock and microbial strains, runnable headless and fast, that passes the stage 1 gates (conservation, the ammonia → nitrite → nitrate sequence, speed, repeatability).

**Architecture:** One library crate `reef-core` holds all state and the fixed-step update; one binary crate `reef` creates worlds, fast-forwards them and writes world files and measurement logs. All amounts are stored in moles as `f64`; strain networks are evaluated in `f32`. Open water is one mixed pool; rock and sand cells carry their own pore-water chemistry and strain densities.

**Tech Stack:** Rust (edition 2024), `rayon`, `serde`, `postcard`, `crc32fast`, `toml`, `serde_json`, `clap` (derive), `png`. Dev: `approx`. Python with `PyCO2SYS` once, to generate reference vectors.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`

**This is plan 1 of 4 for stage 1.** Plan 2: server, stream, controls, daily copies. Plan 3: browser view. Plan 4: experiments for the findings (twin test, stratification, day/night swing) and the stage 1 report. Those are written after this one is built.

## Global Constraints

- One cell is 3 mm (`CELL_M = 0.003`). Height is fixed at 180 cells. Length and depth are set at creation and never change.
- Reference tank: 432 cells long, 0.65 m deep, 454.9 litres gross.
- Fixed time step: 10 s of tank time (`DT_S = 10.0`), 8640 steps per tank day.
- Same build + same CPU architecture + same seed + same inputs ⇒ byte-identical world, **independent of thread count**. No iteration over hash maps, no thread-order-dependent sums.
- Carbon, nitrogen, phosphorus, oxygen and calcium are conserved. Every reaction uses fixed stoichiometry. Tolerance: relative inventory drift below 1e-9 over 30 tank days.
- Networks never use `tanh`. Activation is `x / (1 + |x|)`.
- At most 200 living strains.
- Seed strains have flat networks (constant output, zero input weights).
- No gradient-based training anywhere.
- Every parameter lives in `crates/reef-core/params/default.toml` with a `source`. After Task 3 is committed, any change to a value is recorded in `docs/params-changelog.md` with date and reason.
- State is `f64` amounts in mol. Concentrations (mol/m³) are derived.
- The whole application ships as one executable, `reef` (crate `crates/reef`). This plan gives it the subcommands `layouts`, `new`, `run`, `info` and `bench`; plan 2 adds `serve` to the same binary. Parameters are embedded with `include_str!`; nothing is read from beside the binary except world files and logs.
- Every public type that is part of a world's state derives `Clone`, `Serialize` and `Deserialize`.

## Review Focus

Conditions the spec implies but does not spell out, most likely first. Each has a test in the task named.

1. A key holder sends an absurd command (feed a tonne, change 500% of the water, negative dosing): rejected with an error, world unchanged. → Task 14
2. A world file is truncated, corrupted, or from a newer version: a clear error, never a panic or a silently wrong world. → Task 16
3. Every strain dies: the simulation keeps running the chemistry without panicking. → Task 15
4. The smallest and largest allowed tanks and extreme seeds (0, `u64::MAX`): creation and stepping work. → Tasks 2, 15
5. The log directory is unwritable or the disk is full during a run: the run stops with an error and the input world file is intact. → Task 17

## File Structure

```
Cargo.toml                              workspace
crates/reef-core/
  Cargo.toml
  params/default.toml                   every tunable value, with sources
  src/lib.rs                            module list, re-exports
  src/config.rs                         WorldConfig, constants
  src/grid.rs                           CellKind, Grid, porous slots
  src/rng.rs                            stateless hashing RNG
  src/layout.rs                         rock and sand generation, PNG preview
  src/params.rs                         Params, loading
  src/fields.rs                         Field, PoreFields, Volumes
  src/inventory.rs                      Elements, Ledger
  src/carbonate.rs                      carbonate equilibrium
  src/pool.rs                           gas exchange, temperature, evaporation
  src/flow.rs                           potential-flow field
  src/transport.rs                      pore diffusion, surface exchange, settling, hydrolysis
  src/light.rs                          bands, lamp, schedule, light field
  src/net.rs                            network evaluation
  src/strain.rs                         Ability, Strain, Registry, seeds
  src/reactions.rs                      reaction table
  src/metabolism.rs                     demand bounds and budgets
  src/dynamics.rs                       movement, mortality, mutation, cap
  src/equipment.rs                      devices, Command
  src/world.rs                          World, step
  src/save.rs                           world file
  src/measure.rs                        measurement log
  tests/gates.rs                        stage 1 gates
  tests/data/carbonate_vectors.csv      reference vectors
crates/reef/
  Cargo.toml
  src/main.rs                           CLI
  tests/cli.rs
tools/gen_carbonate_vectors.py
docs/params-changelog.md
docs/gates-stage1.md                    recorded gate results
```

Coordinates: `x` runs left to right, `y` runs top (0, the water surface) to bottom (179). Cell index is `y * w + x`.

---

### Task 1: Workspace, configuration, grid

**Files:**
- Create: `Cargo.toml`, `crates/reef-core/Cargo.toml`, `crates/reef-core/src/lib.rs`, `src/config.rs`, `src/grid.rs`
- Modify: `.gitignore` (add `target/`)

**Interfaces:**
- Produces:
```rust
// config.rs
pub const CELL_M: f64 = 0.003;
pub const HEIGHT_CELLS: usize = 180;
pub const DT_S: f64 = 10.0;
pub const STEPS_PER_DAY: u64 = 8640;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldConfig { pub length_cells: usize, pub depth_m: f64, pub seed: u64 }
pub enum ConfigError { Length { got: usize }, Depth { got: f64 } }
impl WorldConfig {
    pub fn reference(seed: u64) -> Self;            // 432, 0.65
    pub fn validate(&self) -> Result<(), ConfigError>; // length 150..=834, depth 0.30..=0.70
    pub fn cell_m3(&self) -> f64;                   // CELL_M * CELL_M * depth_m
    pub fn face_m2(&self) -> f64;                   // CELL_M * depth_m
    pub fn gross_litres(&self) -> f64;
}
// grid.rs
#[repr(u8)] pub enum CellKind { Water = 0, Rock = 1, Sand = 2 }
pub struct Grid { pub w: usize, pub h: usize, /* private: kinds, slot_of_cell, cell_of_slot */ }
impl Grid {
    pub fn new(w: usize, h: usize, kinds: Vec<CellKind>) -> Grid;
    pub fn kind(&self, x: usize, y: usize) -> CellKind;
    pub fn n_porous(&self) -> usize;
    pub fn n_water(&self) -> usize;
    pub fn slot(&self, x: usize, y: usize) -> Option<usize>;   // porous slot, row-major order
    pub fn slot_xy(&self, slot: usize) -> (usize, usize);
    pub fn water_faces(&self, slot: usize) -> u8;              // 0..=4 neighbouring water cells
    pub fn open_above(&self, slot: usize) -> bool;             // cell directly above is water
}
```

- [ ] **Step 1: Write the failing tests** in `config.rs` and `grid.rs`

```rust
#[test] fn reference_volume() {
    let c = WorldConfig::reference(1);
    assert!((c.gross_litres() - 454.896).abs() < 1e-6);
}
#[test] fn limits() {
    let mut c = WorldConfig::reference(1);
    for (len, ok) in [(149, false), (150, true), (834, true), (835, false)] {
        c.length_cells = len; assert_eq!(c.validate().is_ok(), ok);
    }
    c.length_cells = 432;
    for (d, ok) in [(0.29, false), (0.30, true), (0.70, true), (0.71, false)] {
        c.depth_m = d; assert_eq!(c.validate().is_ok(), ok);
    }
}
#[test] fn slots_are_row_major_and_faces_counted() {
    // 3 x 3: bottom row sand, centre rock, rest water
    use CellKind::*;
    let g = Grid::new(3, 3, vec![Water, Water, Water, Water, Rock, Water, Sand, Sand, Sand]);
    assert_eq!(g.n_porous(), 4); assert_eq!(g.n_water(), 5);
    assert_eq!(g.slot(1, 1), Some(0)); assert_eq!(g.slot(0, 2), Some(1));
    assert_eq!(g.slot_xy(3), (2, 2));
    assert_eq!(g.water_faces(0), 3); assert!(g.open_above(0));
    assert_eq!(g.water_faces(2), 0); assert!(!g.open_above(2));
}
```

- [ ] **Step 2: Run** `cargo test -p reef-core` — expected: does not compile (types missing).
- [ ] **Step 3: Implement** the workspace, both modules, and serde derives on all public types.
- [ ] **Step 4: Run** `cargo test -p reef-core` — expected: 3 passed.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): world config and grid"`

---

### Task 2: Stateless RNG and rock layout

**Files:**
- Create: `src/rng.rs`, `src/layout.rs`

**Interfaces:**
- Consumes: `WorldConfig`, `Grid`, `CellKind`.
- Produces:
```rust
// rng.rs — no state; the same inputs always give the same output
pub fn hash64(seed: u64, a: u64, b: u64, c: u64) -> u64;   // SplitMix64 finaliser over the four words
pub fn unit(h: u64) -> f64;                                // [0, 1)
pub fn gauss(seed: u64, a: u64, b: u64, c: u64) -> f64;    // standard normal, Box–Muller on two hashes
// layout.rs
pub fn generate_layout(cfg: &WorldConfig) -> Grid;
pub fn write_layout_png(grid: &Grid, path: &std::path::Path) -> std::io::Result<()>;  // 1 px per cell
```

Layout rules (the tests pin them): a sand bed 10 to 16 cells thick along the whole bottom; rock mounds standing on the sand; rows 0..36 always water; rock is 8% to 25% of all cells; every rock cell is connected to the sand through rock cells.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn hash_is_stable() { assert_eq!(hash64(1, 2, 3, 4), hash64(1, 2, 3, 4)); assert_ne!(hash64(1, 2, 3, 4), hash64(1, 2, 3, 5)); }
#[test] fn gauss_moments() {
    let v: Vec<f64> = (0..20000).map(|i| gauss(9, i, 0, 0)).collect();
    let m = v.iter().sum::<f64>() / 2e4; let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 2e4).sqrt();
    assert!(m.abs() < 0.03 && (s - 1.0).abs() < 0.03);
}
#[test] fn layout_rules_hold_for_many_seeds_and_sizes() {
    for seed in [0u64, 1, 7, 42, u64::MAX] { for len in [150usize, 432, 834] {
        let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
        let g = generate_layout(&cfg);
        assert_eq!((g.w, g.h), (len, 180));
        for x in 0..len { assert_eq!(g.kind(x, 179), CellKind::Sand);
            for y in 0..36 { assert_eq!(g.kind(x, y), CellKind::Water); } }
        let rock = (0..len * 180).filter(|i| g.kind(i % len, i / len) == CellKind::Rock).count() as f64;
        let frac = rock / (len * 180) as f64; assert!((0.08..=0.25).contains(&frac), "{frac}");
        assert!(all_rock_reaches_sand(&g));      // helper in the test module: flood fill from sand
        assert!(sand_thickness_in(&g, 10, 16));  // helper: per column, contiguous sand from the bottom
    } }
}
#[test] fn layout_is_deterministic() {
    let c = WorldConfig::reference(7);
    assert_eq!(generate_layout(&c).kinds_bytes(), generate_layout(&c).kinds_bytes());
    assert_ne!(generate_layout(&c).kinds_bytes(), generate_layout(&WorldConfig::reference(8)).kinds_bytes());
}
```
Add `pub fn kinds_bytes(&self) -> &[u8]` to `Grid`.

- [ ] **Step 2: Run** `cargo test -p reef-core layout rng` — expected: FAIL, functions missing.
- [ ] **Step 3: Implement.** Mounds: place `round(length_cells / 110)` + 1 mounds at hashed positions; mound profile `h * (1 - d²)^0.8` plus two octaves of value noise built from `hash64`; carve 1 to 3 elliptical caves per mound that keep the mound connected (re-run the flood fill and drop any cave that breaks it).
- [ ] **Step 4: Run** the tests — expected: PASS.
- [ ] **Step 5: Commit** `git commit -am "feat(core): deterministic rock layout"` (after `git add -A`)

---

### Task 3: Parameters with sources

**Files:**
- Create: `crates/reef-core/params/default.toml`, `src/params.rs`, `docs/params-changelog.md`

**Interfaces:**
- Produces: `pub struct Params { /* one pub f64 field per key below (max_strains is usize), grouped in sub-structs physics, organic, microbe, light, equipment; ability kinetics as microbe.kin: [AbilityKin; 7] */ }`, `pub struct AbilityKin { pub vmax: f64, pub k: [f64; 3], pub ki_o2: f64 }`, `impl Params { pub fn default_params() -> Params /* parses the embedded file */; pub fn from_toml(s: &str) -> Result<Params, String> }`.

Every entry in the file is a table `{ value = …, unit = "…", source = "…" }`. `source` is a citation or the literal word `assumption`.

| Key | Value | Unit | Source |
|---|---|---|---|
| physics.rho_sw | 1025.0 | kg/m³ | assumption |
| physics.salinity | 35.0 | PSU | assumption |
| physics.porosity_rock | 0.40 | – | assumption |
| physics.porosity_sand | 0.45 | – | assumption |
| physics.d_solute | 2.0e-9 | m²/s | assumption (single value for all solutes) |
| physics.bl_delta0 | 5.0e-4 | m at 0.1 m/s | assumption |
| physics.bl_min / bl_max | 1.0e-4 / 5.0e-3 | m | assumption |
| physics.mean_flow | 0.10 | m/s | assumption |
| physics.k_gas | 1.0e-4 | m/s | assumption |
| physics.pco2_room | 500e-6 | atm | assumption |
| physics.room_temp | 21.0 | °C | assumption |
| physics.thermal_tau_h | 12.0 | h | assumption |
| physics.evap_per_day | 0.01 | fraction of volume | assumption |
| organic.k_hyd_pom | 0.10 | 1/day | assumption |
| organic.k_domr | 0.002 | 1/day | assumption |
| organic.lysis_split | 0.85 / 0.10 / 0.05 | POM / labile / refractory | assumption |
| organic.v_settle | 5.0e-5 | m/s | assumption |
| organic.u_settle | 0.05 | m/s | assumption |
| microbe.maint | 4.5 | kJ per C-mol per h at 25 °C | Tijhuis, van Loosdrecht, Heijnen 1993 |
| microbe.q10 | 2.0 | – | assumption |
| microbe.carry_frac | 0.10 | of maintenance, per carried ability | assumption |
| microbe.run_frac | 0.20 | of maintenance, per ability at full expression | assumption |
| microbe.dormant_maint | 0.10 | of maintenance | assumption |
| microbe.cost_het | 450.0 | kJ per C-mol biomass | Heijnen & van Dijken 1992 |
| microbe.cost_auto | 3500.0 | kJ per C-mol biomass | Heijnen & van Dijken 1992 |
| microbe.cost_no3 | 400.0 | kJ per mol N | assumption (349 thermodynamic + overhead) |
| microbe.cost_nfix | 720.0 | kJ per mol N | assumption (317 thermodynamic + 16 ATP per N₂) |
| microbe.mortality | 0.05 | 1/day | assumption |
| microbe.b_max | 500.0 | mol C per m³ pore water | assumption |
| microbe.k_tan_assim / k_no3_assim / k_po4 | 5e-4 / 1e-3 / 1e-4 | mol/m³ | assumption |
| microbe.k_attach / k_detach | 1.0 / 0.2 | 1/day | assumption |
| microbe.d_bio | 1.0e-12 | m²/s | assumption |
| microbe.seed_c | 1.0e-6 | mol C per m³ of pool, per seed | assumption |
| microbe.mut_rate | 2.0 | mutants per mol C of new biomass | assumption |
| microbe.mut_sigma / mut_frac | 0.10 / 0.20 | weight noise / share of weights changed | assumption |
| microbe.p_gain / p_loss | 0.02 / 0.02 | per mutant | assumption |
| microbe.mutant_share | 1.0e-3 | of parent biomass in that cell | assumption |
| microbe.extinct_c | 1.0e-12 | mol C | assumption |
| microbe.max_strains | 200 | – | spec |
| light.scatter | 0.30 | – | assumption |
| light.scatter_reach | 10.0 | cells | assumption |
| light.pigment_peak | 5.0 | m² per mol C | assumption |
| light.rock_depth_k | 2000.0 | 1/m | assumption (light dies within ~1 cell of rock) |
| light.cdom_a440 | 0.5 | 1/m per mol C/m³ refractory | assumption |
| light.cdom_slope | 0.014 | 1/nm | Bricaud, Morel, Prieur 1981 |
| light.pom_atten | 0.3 | 1/m per mol C/m³ | assumption |
| light.water_abs | 16 values | 1/m per band | Pope & Fry 1997, band means |
| light.quantum_yield | 0.10 | mol C per mol photons | assumption (max ≈ 0.125) |
| light.photoinhib_beta | 0.02 | relative to alpha | Platt, Gallegos, Harrison 1980 form |
| equipment.surface_par | 300.0 | µmol m⁻² s⁻¹ at full | assumption |
| equipment.skim_pom / skim_dom / skim_cells | 0.5 / 0.05 / 0.2 | 1/day | assumption |
| equipment.alk_target | 2.5 | eq/m³ | assumption (7 dKH) |
| equipment.ca_target | 10.5 | mol/m³ | assumption (420 ppm) |
| equipment.temp_target | 25.0 | °C | assumption |
| equipment.feed_g_per_100l_day | 0.5 | g | assumption |
| equipment.food_c / food_n / food_p | 0.0375 / 0.0057 / 0.00032 | mol per g | assumption |

Ability kinetics (`vmax` in mol substrate per C-mol biomass per day; `k` half-saturation in mol/m³):

| Ability | vmax | k | Other | Source |
|---|---|---|---|---|
| AerobicHet | 10 (C) | labile C 0.01, O₂ 0.001 | | assumption |
| AmmOx | 12 (N) | ammonia 1.3e-4, O₂ 0.004 | | Martens-Habbena et al. 2009 for k |
| NitOx | 30 (N) | nitrite 0.01, O₂ 0.005 | | assumption |
| Denit | 8 (C) | labile C 0.01, nitrate 0.02 | O₂ inhibition 0.005 | assumption |
| Photo | 3 (C) | – | | assumption |
| NFix | 0.1 (N) | – | | assumption |
| Graze | 5 (prey C) | prey 1.0 (mol C/m³ pore water) | assimilated 0.3, egested 0.3 | assumption |

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn defaults_load_and_every_entry_has_a_source() {
    let raw: toml::Value = include_str!("../params/default.toml").parse().unwrap();
    assert!(count_leaf_entries(&raw) >= 55);              // helper: tables with a `value` key
    assert!(all_entries_have_nonempty(&raw, "source") && all_entries_have_nonempty(&raw, "unit"));
    let p = Params::default_params();
    assert_eq!(p.microbe.cost_auto, 3500.0); assert_eq!(p.microbe.max_strains, 200);
}
#[test] fn water_absorbs_red_far_more_than_blue() {
    let a = Params::default_params().light.water_abs;     // band b is centred at 390 + 20 b nm
    assert!((0.004..=0.012).contains(&a[3]));             // 450 nm
    assert!((0.40..=0.65).contains(&a[15]));              // 690 nm
    assert!(a[15] > 40.0 * a[3]);
}
#[test] fn unknown_key_is_an_error() { assert!(Params::from_toml("[physics]\nbogus = { value = 1, unit = \"\", source = \"x\" }").is_err()); }
```

- [ ] **Step 2: Run** `cargo test -p reef-core params` — expected: FAIL.
- [ ] **Step 3: Write `default.toml` and `params.rs`.** For every entry whose source is a citation, open the source, confirm the value and unit, and correct the file if it differs. Fill `light.water_abs` from Pope & Fry 1997, Table 3, averaged over each 20 nm band.
- [ ] **Step 4: Write `docs/params-changelog.md`** with the heading, one line stating that values were frozen at this commit before any simulation outcome was seen, and a list of every value that Step 3 corrected against its source.
- [ ] **Step 5: Run** the tests — expected: PASS. **Commit** `git add -A && git commit -m "feat(core): parameters with sources"`

---

### Task 4: Fields, volumes, elements, ledger

**Files:**
- Create: `src/fields.rs`, `src/inventory.rs`

**Interfaces:**
- Produces:
```rust
// fields.rs
#[repr(usize)] #[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field { O2, Dic, Alk, Ca, Mg, Tan, No2, No3, Po4, N2,
                 DomLC, DomLN, DomLP, DomRC, DomRN, DomRP, PomC, PomN, PomP }
pub const N_FIELDS: usize = 19;
pub const N_DISSOLVED: usize = 16;                 // fields 0..16 move with water; POM does not
pub struct PoreFields { pub f: [Vec<f64>; N_FIELDS] }   // mol per porous slot
pub struct Volumes { pub cell_m3: f64, pub face_m2: f64, pub pool_m3: f64, pub pore_water_m3: Vec<f64> }
impl Volumes { pub fn new(cfg: &WorldConfig, grid: &Grid, p: &Params, volume_factor: f64) -> Volumes }
// inventory.rs
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Elements { pub c: f64, pub n: f64, pub p: f64, pub o: f64, pub ca: f64 }
impl Elements { pub fn scaled(self, k: f64) -> Elements; pub fn add(&mut self, e: Elements); pub fn rel_diff(self, other: Elements) -> f64 /* max over elements */ }
pub fn field_elements(f: Field) -> Elements;       // per mol of the field
pub const BIOMASS_N_PER_C: f64 = 16.0 / 106.0;
pub const BIOMASS_P_PER_C: f64 = 1.0 / 106.0;
pub fn biomass_elements() -> Elements;             // per mol biomass C: c 1, n 16/106, p 1/106, o 1 + 4/106
pub struct Ledger { pub imported: Elements, pub exported: Elements, pub water_o: f64 }
```

Element convention (pins `field_elements`): O₂ = 2 O; Dic = CO₂ = 1 C, 2 O; Alk, Mg = none; Ca = 1 Ca; Tan = 1 N; No2 = 1 N, 2 O; No3 = 1 N, 3 O; Po4 = 1 P, 4 O; N2 = 2 N; organic C = CH₂O = 1 C, 1 O; organic N = 1 N; organic P = 1 P, 4 O. Oxygen that enters or leaves water molecules is tracked in `Ledger::water_o`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn element_table() {
    assert_eq!(field_elements(Field::No3), Elements { n: 1.0, o: 3.0, ..Default::default() });
    assert_eq!(field_elements(Field::Dic), Elements { c: 1.0, o: 2.0, ..Default::default() });
    assert_eq!(field_elements(Field::PomP), Elements { p: 1.0, o: 4.0, ..Default::default() });
    assert_eq!(field_elements(Field::Alk), Elements::default());
    assert!((biomass_elements().o - (1.0 + 4.0 / 106.0)).abs() < 1e-15);
}
#[test] fn volumes_of_reference_tank() {
    let cfg = WorldConfig::reference(7); let g = generate_layout(&cfg); let p = Params::default_params();
    let v = Volumes::new(&cfg, &g, &p, 1.0);
    assert!((v.cell_m3 - 5.85e-6).abs() < 1e-12);
    assert!((v.pool_m3 - g.n_water() as f64 * 5.85e-6).abs() < 1e-9);
    assert_eq!(v.pore_water_m3.len(), g.n_porous());
    // a sand slot holds 0.45 of a cell, a rock slot 0.40
}
```

- [ ] **Step 2: Run** — expected: FAIL. **Step 3: Implement.** **Step 4: Run** — expected: PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): fields, volumes and element accounting"`

---

### Task 5: Carbonate equilibrium

**Files:**
- Create: `src/carbonate.rs`, `tools/gen_carbonate_vectors.py`, `crates/reef-core/tests/data/carbonate_vectors.csv`

**Interfaces:**
- Produces:
```rust
pub struct CarbState { pub ph_total: f64, pub co2: f64, pub hco3: f64, pub co3: f64, pub omega_arag: f64, pub pco2_atm: f64 }
pub fn solve(dic: f64, alk: f64, ca: f64, temp_c: f64, sal: f64, rho: f64) -> CarbState;  // mol/m³ in and out
pub fn co2_saturation(pco2_atm: f64, temp_c: f64, sal: f64, rho: f64) -> f64;             // mol/m³
```

Model: alkalinity = [HCO₃⁻] + 2[CO₃²⁻] + [B(OH)₄⁻] + [OH⁻] − [H⁺] on the total pH scale. Constants from Dickson, Sabine & Christian 2007 (Guide to Best Practices for Ocean CO₂ Measurements), chapter 5: K₁ and K₂ of Lueker et al. 2000, K₀ of Weiss 1974, K_B of Dickson 1990, K_w of Millero 1995, aragonite solubility of Mucci 1983, total boron of Uppström 1974. Solve for [H⁺] by bisection on pH 4 to 11 followed by Newton steps to 1e-12 relative.

- [ ] **Step 1: Generate the reference vectors.** Write `tools/gen_carbonate_vectors.py`:

```python
import csv, itertools, PyCO2SYS as pyco2
rows = [["temp_c", "sal", "ta_umol_kg", "dic_umol_kg", "ph_total", "pco2_uatm", "omega_arag"]]
for t, s, ta, dic in itertools.product([20, 25, 28], [33, 35], [1800, 2300, 2800], [1600, 2000, 2400]):
    if dic >= ta: continue
    r = pyco2.sys(par1=ta, par2=dic, par1_type=1, par2_type=2, salinity=s, temperature=t,
                  opt_pH_scale=1, opt_k_carbonic=10, opt_k_bisulfate=1, opt_total_borate=1)
    rows.append([t, s, ta, dic, r["pH_total"], r["pCO2"], r["saturation_aragonite"]])
csv.writer(open("crates/reef-core/tests/data/carbonate_vectors.csv", "w", newline="")).writerows(rows)
```
Run: `python3 -m venv /tmp/co2venv && /tmp/co2venv/bin/pip install PyCO2SYS && /tmp/co2venv/bin/python tools/gen_carbonate_vectors.py`
Expected: a CSV with a header and at least 40 rows. Commit the CSV; the test never runs Python.

- [ ] **Step 2: Write the failing tests**

```rust
#[test] fn matches_reference_vectors() {
    let rho = 1025.0;
    for row in read_csv("tests/data/carbonate_vectors.csv") {      // helper in the test
        let k = rho * 1e-6;                                         // µmol/kg -> mol/m³
        let ca = 0.01028 * row.sal / 35.0 * rho;
        let s = solve(row.dic * k, row.ta * k, ca, row.temp_c, row.sal, rho);
        assert!((s.ph_total - row.ph_total).abs() < 0.005, "{row:?}");
        assert!((s.pco2_atm * 1e6 / row.pco2_uatm - 1.0).abs() < 0.02, "{row:?}");
        assert!((s.omega_arag / row.omega_arag - 1.0).abs() < 0.02, "{row:?}");
    }
}
#[test] fn species_sum_to_dic() {
    let s = solve(2.05, 2.36, 10.5, 25.0, 35.0, 1025.0);
    assert!((s.co2 + s.hco3 + s.co3 - 2.05).abs() < 1e-10);
    assert!((8.0..8.2).contains(&s.ph_total) && (2.8..4.0).contains(&s.omega_arag));
}
#[test] fn saturation_round_trip() {
    let dic_guess = 2.0; let s = solve(dic_guess, 2.36, 10.5, 25.0, 35.0, 1025.0);
    assert!((co2_saturation(s.pco2_atm, 25.0, 35.0, 1025.0) / s.co2 - 1.0).abs() < 1e-6);
}
```

- [ ] **Step 3: Run** `cargo test -p reef-core carbonate` — expected: FAIL. **Step 4: Implement.** **Step 5: Run** — expected: PASS.
- [ ] **Step 6: Commit** `git add -A && git commit -m "feat(core): carbonate equilibrium checked against PyCO2SYS"`

---

### Task 6: Pool physics — gas exchange, temperature, evaporation

**Files:**
- Create: `src/pool.rs`

**Interfaces:**
- Consumes: `Field`, `Volumes`, `Ledger`, `Params`, `carbonate::{solve, co2_saturation}`.
- Produces:
```rust
pub fn o2_saturation(temp_c: f64, sal: f64, rho: f64) -> f64;   // mol/m³, Garcia & Gordon 1992
pub fn n2_saturation(temp_c: f64, sal: f64, rho: f64) -> f64;   // mol/m³, Hamme & Emerson 2004
pub fn gas_exchange(pool: &mut [f64; N_FIELDS], temp_c: f64, surface_m2: f64, vol: &Volumes, p: &Params, ledger: &mut Ledger);
pub fn initial_pool(vol: &Volumes, p: &Params) -> [f64; N_FIELDS];
pub fn evaporate(volume_factor: &mut f64, p: &Params);          // one step
```

`gas_exchange` moves O₂, N₂ and CO₂ by `k_gas * surface_m2 * (c_sat − c) * DT_S`; CO₂ uses the dissolved CO₂ from `solve` and changes `Dic`. Gains go to `ledger.imported`, losses to `ledger.exported`. `initial_pool`: alkalinity 2.5 eq/m³, calcium 10.3 mol/m³, magnesium 53 mol/m³, O₂ and N₂ at saturation for 25 °C, Dic at equilibrium with `pco2_room`, everything else 0.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn saturations() {
    assert!((0.205..0.217).contains(&o2_saturation(25.0, 35.0, 1025.0)));
    assert!((0.37..0.41).contains(&n2_saturation(25.0, 35.0, 1025.0)));
    assert!(o2_saturation(20.0, 35.0, 1025.0) > o2_saturation(28.0, 35.0, 1025.0));
}
#[test] fn exchange_conserves_through_the_ledger() {
    let (vol, p) = test_volumes(); let mut pool = initial_pool(&vol, &p); let mut led = Ledger::default();
    pool[Field::O2 as usize] *= 0.5;
    let before = pool_elements(&pool);                               // helper: sum field_elements * amount
    gas_exchange(&mut pool, 25.0, 1.0, &vol, &p, &mut led);
    let after = pool_elements(&pool);
    assert!(pool[Field::O2 as usize] > 0.5 * initial_pool(&vol, &p)[Field::O2 as usize]);
    assert!((after.o - before.o - (led.imported.o - led.exported.o)).abs() < 1e-12);
    assert!((after.c - before.c - (led.imported.c - led.exported.c)).abs() < 1e-12);
}
#[test] fn fresh_pool_is_at_equilibrium() {
    let (vol, p) = test_volumes(); let mut pool = initial_pool(&vol, &p); let start = pool; let mut led = Ledger::default();
    for _ in 0..100 { gas_exchange(&mut pool, 25.0, 1.0, &vol, &p, &mut led); }
    for f in [Field::O2, Field::N2, Field::Dic] { assert!((pool[f as usize] / start[f as usize] - 1.0).abs() < 1e-6); }
}
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): gas exchange and initial water"`

---

### Task 7: Flow field

**Files:**
- Create: `src/flow.rs`

**Interfaces:**
- Produces:
```rust
pub struct Pump { pub x: usize, pub y: usize, pub strength: f64 }   // positive = source, negative = sink
pub struct Flow { pub speed: Vec<f32> }                             // m/s per cell, 0 in rock and sand
pub fn default_pumps(grid: &Grid) -> Vec<Pump>;                     // source at (1, 60), sink at (w - 2, 2)
pub fn compute_flow(grid: &Grid, pumps: &[Pump], mean_flow: f64) -> Flow;
impl Flow { pub fn exposure(&self, grid: &Grid, slot: usize) -> f64 }   // mean speed of the slot's water neighbours; 0 if none
```

Method: solve Laplace's equation for a potential on water cells (no flow through rock, sand or glass; pumps as point source and sink) with Gauss–Seidel in fixed row-major order until the largest change is below 1e-7 or 20,000 sweeps; speed is the magnitude of the gradient; scale so the mean over water cells equals `mean_flow`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn sheltered_pocket_is_slow() {
    let g = pocket_grid();              // helper: open tank with a rock cup whose only opening is one cell wide
    let f = compute_flow(&g, &default_pumps(&g), 0.10);
    let median = median_water_speed(&g, &f);
    assert!((f.speed[g.w * POCKET_Y + POCKET_X] as f64) < 0.1 * median);
    assert!(f.speed.iter().zip(all_kinds(&g)).all(|(s, k)| k == CellKind::Water || *s == 0.0));
    assert!((mean_water_speed(&g, &f) - 0.10).abs() < 1e-4);
}
#[test] fn flow_is_deterministic() { /* two calls give equal `speed` vectors */ }
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): potential-flow field"`

---

### Task 8: Transport

**Files:**
- Create: `src/transport.rs`

**Interfaces:**
- Consumes: `Grid`, `Volumes`, `PoreFields`, `Flow`, `Params`.
- Produces:
```rust
pub fn diffuse_pores(grid: &Grid, vol: &Volumes, p: &Params, pore: &mut PoreFields);
pub fn exchange_surface(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]);
pub fn settle_pom(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]);
pub fn hydrolyse(temp_c: f64, p: &Params, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]);
```

Rules:
- All four compute fluxes from the state at the start of the call into a scratch buffer and then apply them, so the result does not depend on iteration order.
- `diffuse_pores`: for each pair of adjacent porous slots, flux = `D_eff * face_m2 * (c_a − c_b) / CELL_M * DT_S` for fields `0..N_DISSOLVED`, where `c` is amount / pore water volume and `D_eff = d_solute * min(porosity_a, porosity_b)²`.
- `exchange_surface`: for each water face of a slot, flux = `d_solute / delta * face_m2 * (c_pool − c_slot) * DT_S`, `delta = clamp(bl_delta0 * sqrt(0.1 / exposure), bl_min, bl_max)`, for fields `0..N_DISSOLVED`.
- `settle_pom`: the pool loses `v_settle / (1 + u/u_settle) * face_m2 / pool_m3 * DT_S` of its POM to each slot with `open_above`, `u` being that slot's exposure.
- `hydrolyse`: POM → labile at `k_hyd_pom`, refractory → labile at `k_domr`, both scaled by `q10^((T − 25)/10)`, for C, N and P alike.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_transport_step_conserves_each_field() {
    let mut w = small_test_state(5);            // helper: 60-cell-long layout, random amounts from hash64
    for step in [diffuse, exchange, settle, hydro] {     // closures over the four functions
        let before = totals(&w); step(&mut w); let after = totals(&w);
        // hydrolysis moves between fields, so compare C, N, P sums there; the others compare per field
        assert!(max_rel_diff(&before, &after) < 1e-13);
    }
}
#[test] fn uniform_concentration_stays_uniform() {
    // same mol/m³ in pool and every slot (amounts differ with porosity): nothing moves
}
#[test] fn oxygen_spike_spreads_to_neighbours_only() {
    // one slot with extra O2: after one diffuse_pores its 4-neighbour porous slots gained, all others unchanged
}
#[test] fn detritus_lands_on_upward_surfaces_and_prefers_still_water() {
    // after settle_pom: only slots with open_above gained PomC; the slot in the sheltered pocket gained more than an exposed one
}
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): pore diffusion, surface exchange, settling"`

---

### Task 9: Light

**Files:**
- Create: `src/light.rs`

**Interfaces:**
- Produces:
```rust
pub const N_BANDS: usize = 16;                       // band b covers 380 + 20 b .. 400 + 20 b nm
pub fn band_centre_nm(b: usize) -> f64;              // 390 + 20 b
pub struct Channel { pub name: String, pub spectrum: [f64; N_BANDS], pub max_umol: f64 }   // spectrum sums to 1
pub struct Lamp { pub channels: Vec<Channel> }
pub struct Schedule { pub points: Vec<(u32, Vec<f64>)> }      // (second of day, level 0..=1 per channel), sorted
pub struct TankClock { pub start_unix_s: i64, pub utc_offset_min: i32 }
impl TankClock { pub fn second_of_day(&self, step: u64) -> u32 }
impl Schedule { pub fn levels(&self, second_of_day: u32) -> Vec<f64> }   // linear, wraps over midnight
impl Lamp { pub fn default_lamp(surface_par: f64) -> Lamp; pub fn output(&self, levels: &[f64]) -> [f64; N_BANDS] }
pub fn default_schedule() -> Schedule;
pub struct LightField { pub cell: Vec<[f32; N_BANDS]> }       // µmol photons m⁻² s⁻¹ per band, per cell
pub fn compute_light(grid: &Grid, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> LightField;
impl LightField { pub fn at_slot(&self, grid: &Grid, slot: usize) -> [f32; N_BANDS]; pub fn par(v: &[f32; N_BANDS]) -> f64 /* bands 1..16, 400–700 nm */ }
```

Decisions:
- Default lamp channels as Gaussians over wavelength, normalised: violet 420 ± 10 nm (10% of `surface_par`), royal blue 450 ± 12 (40%), blue 470 ± 12 (15%), white = 0.35 of a 450 ± 12 peak plus 0.65 of a 570 ± 60 hump (35%). Fourth entry of each schedule point is the white channel; order is violet, royal, blue, white.
- Default schedule: all 0 until 08:00; blue channels ramp to 1 by 09:00, white by 10:00; full until 17:00; white to 0 by 18:00, blue channels to 0.02 by 19:00 and held as moonlight until 23:00, then 0.
- Transport: `direct[x, y] = direct[x, y−1] * exp(−a_b * CELL_M)` in water, 0 below any rock or sand. `a_b = water_abs[b] + cdom_a440 * [DomRC] * exp(−cdom_slope * (λ_b − 440)) + pom_atten * [PomC]`. A water cell with direct light keeps exactly that. A water cell in shadow gets `scatter * (mean direct light of the lit water cells in its row) * exp(−d / scatter_reach)`, where `d` is the number of cells to the nearest lit water cell in the same row, counted through water only; if rock or sand lies between, it gets 0.
- `at_slot`: the light of the water cell above the slot if `open_above`; otherwise `scatter` times the mean of its water neighbours; 0 if it has none.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn water_column_reddens_last() {
    let g = empty_tank(60); let p = Params::default_params(); let top = [100.0; N_BANDS];
    let l = compute_light(&g, &top, &clean_water_conc(), &p);
    let bottom = l.cell[g.w * 160 + 30];
    assert!(bottom[3] / 100.0 > 0.97);                             // 450 nm, direct part alone is 0.995
    assert!((0.60..0.90).contains(&(bottom[15] / 100.0)));         // 690 nm
}
#[test] fn overhang_casts_a_soft_shadow() {
    // a horizontal rock shelf: the cell under its middle gets > 0 and < 40% of an unshaded cell at the same depth
}
#[test] fn yellow_water_eats_blue() {
    // adding 0.5 mol/m³ DomRC lowers band 3 at the bottom by a larger factor than band 12
}
#[test] fn schedule_interpolates_and_wraps() {
    let s = default_schedule();
    assert_eq!(s.levels(3 * 3600), vec![0.0; 4]);
    assert!((s.levels(8 * 3600 + 1800)[1] - 0.5).abs() < 1e-9);    // royal blue half-way up its ramp
    assert_eq!(s.levels(12 * 3600), vec![1.0; 4]);
    assert!((s.levels(20 * 3600)[1] - 0.02).abs() < 1e-9);
}
#[test] fn clock_respects_offset() {
    let c = TankClock { start_unix_s: 0, utc_offset_min: 60 };
    assert_eq!(c.second_of_day(0), 3600); assert_eq!(c.second_of_day(8640), 3600); assert_eq!(c.second_of_day(360), 7200);
}
#[test] fn lamp_at_full_gives_surface_par() {
    let lamp = Lamp::default_lamp(300.0); let out = lamp.output(&[1.0; 4]);
    assert!((out.iter().sum::<f64>() - 300.0).abs() < 1e-9);
}
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): spectral light, lamp and schedule"`

---

### Task 10: Networks, strains, seeds

**Files:**
- Create: `src/net.rs`, `src/strain.rs`

**Interfaces:**
- Produces:
```rust
// net.rs
pub const N_IN: usize = 12; pub const N_HID: usize = 8; pub const N_OUT: usize = 9; pub const BLOCK: usize = 256;
pub const OUT_ATTACH: usize = 7; pub const OUT_DORMANT: usize = 8;
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Net { pub w1: [[f32; N_IN]; N_HID], pub b1: [f32; N_HID], pub w2: [[f32; N_HID]; N_OUT], pub b2: [f32; N_OUT] }
impl Net {
    pub fn flat(levels: [f32; N_OUT]) -> Net;                  // zero weights; biases chosen so eval(_) == levels
    pub fn eval(&self, x: &[f32; N_IN]) -> [f32; N_OUT];        // hidden: s(z); output: 0.5 * (s(z) + 1); s(z) = z / (1 + |z|)
    pub fn eval_block(&self, x: &[[f32; BLOCK]; N_IN], n: usize, out: &mut [[f32; BLOCK]; N_OUT]);
}
pub fn inputs(conc: &[f64; N_FIELDS], par: f64, temp_c: f64, own_c_m3: f64, total_c_m3: f64) -> [f32; N_IN];
// strain.rs
#[repr(u8)] #[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ability { AerobicHet = 0, AmmOx = 1, NitOx = 2, Denit = 3, Photo = 4, NFix = 5, Graze = 6 }
pub const N_ABILITIES: usize = 7;
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Pigment { None, Brown, Red, Green }
pub fn pigment_absorption(pigment: Pigment, p: &Params) -> [f32; N_BANDS];   // m² per mol C, per band
pub struct Strain { pub id: u32, pub parent: Option<u32>, pub born_step: u64, pub abilities: u8, pub pigment: Pigment,
                    pub net: Net, pub pool_c: f64, pub pore_c: Vec<f64>, pub active: Vec<bool> /* per BLOCK of slots */ }
impl Strain { pub fn has(&self, a: Ability) -> bool; pub fn n_abilities(&self) -> u32; pub fn total_c(&self) -> f64 }
pub struct LineageRecord { pub id: u32, pub parent: Option<u32>, pub born_step: u64, pub abilities: u8 }
pub struct Registry { pub strains: Vec<Strain>, pub next_id: u32, pub ancestors: Vec<LineageRecord> }
pub fn seed_registry(n_porous: usize, pool_m3: f64, p: &Params) -> Registry;
```

Decisions:
- `inputs` order: O₂, ammonia, nitrite, nitrate, phosphate, labile C, particulate C, light, temperature, own density, total density, constant 1. Concentrations enter as `ln(1 + c / ref)` with refs 0.2, 0.01, 0.01, 0.1, 0.005, 0.05, 0.05 mol/m³; light as `ln(1 + PAR / 100)`; temperature as `(T − 25) / 5`; densities as `ln(1 + B / 10)`.
- Seeds, ids 0..7, each with `seed_c * pool_m3` mol C in the pool and none in the pores:

| id | Stands for | Abilities | Pigment | Flat levels (carried abilities, attach, dormant) |
|---|---|---|---|---|
| 0 | ammonia-oxidising archaea | AmmOx | None | 0.5, 0.8, 0.02 |
| 1 | nitrite oxidisers | NitOx | None | 0.5, 0.8, 0.02 |
| 2 | oxygen-using consumers | AerobicHet | None | 0.5, 0.5, 0.02 |
| 3 | nitrate breathers | AerobicHet, Denit | None | 0.5, 0.8, 0.02 |
| 4 | diatoms | Photo | Brown | 0.5, 0.8, 0.02 |
| 5 | cyanobacteria | Photo, NFix | Red | 0.5, 0.8, 0.02 |
| 6 | single-celled grazers | Graze | None | 0.5, 0.5, 0.02 |

Outputs for abilities a strain does not carry are set to 0.02 and ignored.

- `pigment_absorption`: sums of Gaussians over band centres, scaled so the largest band equals `light.pigment_peak`. Brown: 440 nm (σ 30, weight 1.0), 500 (σ 30, 0.6), 675 (σ 12, 0.5). Red: 440 (σ 25, 0.8), 560 (σ 25, 0.9), 675 (σ 12, 0.5). Green: 440 (σ 20, 1.0), 470 (σ 20, 0.6), 660 (σ 15, 0.6). None: all zero. It takes `&Params` as a second argument.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn flat_net_ignores_its_inputs() {
    let levels = [0.5, 0.02, 0.9, 0.1, 0.5, 0.5, 0.5, 0.8, 0.02]; let n = Net::flat(levels);
    for i in 0..200 { let x: [f32; N_IN] = std::array::from_fn(|k| (unit(hash64(3, i, k as u64, 0)) * 8.0 - 4.0) as f32);
        for (o, l) in n.eval(&x).iter().zip(levels) { assert!((o - l).abs() < 1e-6); } }
}
#[test] fn block_eval_equals_scalar_eval() { /* random net and 256 random inputs: every output equal to 1e-6 */ }
#[test] fn outputs_stay_in_unit_interval() { /* random nets with weights up to ±50: every output in [0, 1] */ }
#[test] fn seven_seeds() {
    let p = Params::default_params(); let r = seed_registry(1000, 0.3, &p);
    assert_eq!(r.strains.len(), 7); assert_eq!(r.next_id, 7);
    assert!(r.strains[3].has(Ability::Denit) && r.strains[3].has(Ability::AerobicHet));
    assert_eq!(r.strains[5].pigment, Pigment::Red);
    assert!((r.strains[0].pool_c - 1.0e-6 * 0.3).abs() < 1e-18 && r.strains[0].pore_c.iter().all(|c| *c == 0.0));
    assert!(r.strains.iter().all(|s| s.net.w1.iter().flatten().all(|w| *w == 0.0)));
}
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): strain networks and seed strains"`

---

### Task 11: Reaction table

**Files:**
- Create: `src/reactions.rs`

**Interfaces:**
- Produces:
```rust
pub struct Reaction { pub name: &'static str, pub fields: &'static [(Field, f64)], pub h2o: f64,
                      pub biomass_c: f64, pub biomass_n: f64, pub biomass_p: f64, pub energy_kj: f64 }
pub const RESP: Reaction;  pub const DENIT: Reaction;  pub const AMM_OX: Reaction;  pub const NIT_OX: Reaction;
pub const FIX_C: Reaction; pub const TAKE_C: Reaction; pub const EXUDE: Reaction;
pub const N_FROM_TAN: Reaction; pub const N_FROM_NO3: Reaction; pub const N_FROM_N2: Reaction; pub const N_FROM_DOM: Reaction;
pub const P_FROM_PO4: Reaction; pub const P_FROM_DOM: Reaction; pub const MINERALISE_N: Reaction; pub const MINERALISE_P: Reaction;
pub const ALL: &[&Reaction];
pub fn reaction_elements(r: &Reaction) -> Elements;     // net change including biomass and water; must be zero
```

The table, per unit of extent (negative = consumed). `energy_kj` is energy released (positive) or required (negative).

| Name | Fields | H₂O | Biomass | kJ |
|---|---|---|---|---|
| RESP | DomLC −1, O2 −1, Dic +1 | +1 | | +479 |
| DENIT | DomLC −1, No3 −0.8, Dic +1, N2 +0.4, Alk +0.8 | +1.4 | | +453 |
| AMM_OX | Tan −1, O2 −1.5, No2 +1, Alk −2 | +1 | | +275 |
| NIT_OX | No2 −1, O2 −0.5, No3 +1 | 0 | | +74 |
| FIX_C | Dic −1, O2 +1 | −1 | C +1 | 0 (cost applied by the budget) |
| TAKE_C | DomLC −1 | 0 | C +1 | 0 (cost applied by the budget) |
| EXUDE | Dic −1, O2 +1, DomLC +1 | −1 | | 0 |
| N_FROM_TAN | Tan −1, Alk −1 | 0 | N +1 | 0 |
| N_FROM_NO3 | No3 −1, O2 +2, Alk +1 | −1 | N +1 | −400 |
| N_FROM_N2 | N2 −0.5, O2 +0.75 | −1.5 | N +1 | −720 |
| N_FROM_DOM | DomLN −1 | 0 | N +1 | 0 |
| P_FROM_PO4 | Po4 −1, Alk +1 | 0 | P +1 | 0 |
| P_FROM_DOM | DomLP −1 | 0 | P +1 | 0 |
| MINERALISE_N | DomLN −1, Tan +1, Alk +1 | 0 | | 0 |
| MINERALISE_P | DomLP −1, Po4 +1, Alk −1 | 0 | | 0 |

The −400 and −720 must equal `-params.microbe.cost_no3` and `-cost_nfix`; the budget reads the params, and a test checks the constants agree.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_reaction_balances_c_n_p_o_ca() {
    for r in ALL { let e = reaction_elements(r);
        for v in [e.c, e.n, e.p, e.o, e.ca] { assert!(v.abs() < 1e-12, "{} is unbalanced: {e:?}", r.name); } }
}
#[test] fn table_has_fifteen_reactions_and_matches_params() {
    assert_eq!(ALL.len(), 15); let p = Params::default_params();
    assert_eq!(N_FROM_NO3.energy_kj, -p.microbe.cost_no3); assert_eq!(N_FROM_N2.energy_kj, -p.microbe.cost_nfix);
}
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): balanced reaction table"`

---

### Task 12: Metabolism — demand bounds and budgets

**Files:**
- Create: `src/metabolism.rs`

**Interfaces:**
- Consumes: `Reaction` constants, `Params`, `Ability`, `Pigment`, `N_OUT`, `pigment_absorption`.
- Produces:
```rust
pub struct CellEnv { pub conc: [f64; N_FIELDS], pub water_m3: f64, pub light: [f32; N_BANDS],
                     pub temp_c: f64, pub total_c_m3: f64, pub prey_c: f64 /* mol C of non-grazer biomass here */ }
#[derive(Default)]
pub struct Budget { pub d_field: [f64; N_FIELDS], pub d_h2o: f64, pub d_biomass_c: f64,
                    pub new_c: f64 /* gross growth, drives mutation */, pub prey_eaten_c: f64, pub lysed_c: f64 }
pub fn demand_bound(abilities: u8, expr: &[f32; N_OUT], biomass_c: f64, env: &CellEnv, p: &Params) -> [f64; N_FIELDS];
pub fn budget(abilities: u8, pigment: Pigment, expr: &[f32; N_OUT], biomass_c: f64, env: &CellEnv, scale: f64, p: &Params) -> Budget;
pub fn budget_elements(b: &Budget) -> Elements;       // fields + biomass + water + prey; zero for a correct budget
```

`budget` is the heart of the model. The algorithm, for one strain in one cell over one step (`B` = biomass in mol C, `dt` in days = `DT_S / 86400`, `fT = q10^((T−25)/10)`, `act = 1 − 0.9 * expr[OUT_DORMANT]` scales every rate, `M(c, k) = c / (c + k)`):

1. **Rates** (each multiplied by `scale * act * fT * B * dt * max(0, 1 − total_c_m3 / b_max)` and by `expr[a]` of its ability; zero if the ability is not carried):
   - aerobic uptake `u_o = vmax * M(DomLC, k0) * M(O2, k1)`
   - anoxic uptake `u_n = vmax * M(DomLC, k0) * M(No3, k1) * ki / (ki + [O2])`
   - ammonia oxidation `r_a = vmax * M(Tan, k0) * M(O2, k1)`
   - nitrite oxidation `r_n = vmax * M(No2, k0) * M(O2, k1)`
   - gross photosynthesis `P = Pmax * (1 − exp(−α I / Pmax)) * exp(−β α I / Pmax)`, with `α I = quantum_yield * Σ_b light[b] * absorption[b] * 86400e-6` (mol C per C-mol per day), `Pmax = vmax`, `β = photoinhib_beta`
   - grazing `u_g = vmax * M(prey_c / water_m3, k0)`, capped at half the prey present
2. **Maintenance** `E_m = maint * 24 * fT * B * dt * (1 − 0.9 * expr[OUT_DORMANT]) * (1 + carry_frac * n_abilities + run_frac * Σ expr[carried])`, in kJ.
3. **Energy without carbon:** `E = 275 r_a + 74 r_n`. Apply AMM_OX and NIT_OX at those extents.
4. **Organic carbon in hand:** `C = u_o + u_n + P + assimilated * u_g`. Grazing also sends `egested * u_g` to PomC (with N and P in biomass ratio) and respires the remainder through RESP's oxygen and Dic terms; its N and P go through MINERALISE.
5. **Pay maintenance:** first from `E`; any remainder by respiring carbon at 479 kJ per mol (453 for the share that came through `u_n`). Carbon taken up aerobically is respired with RESP, carbon taken up anoxically with DENIT. Prey carbon is respired using RESP's oxygen, Dic and water terms without the DomLC term. Respiring photosynthate changes no field: fixing and respiring cancel, so it simply is not fixed.
6. **If maintenance is still unpaid:** lyse `deficit / 479` mol C of biomass (at most `B`), split by `lysis_split` into POM, labile and refractory, C, N and P alike. No growth; go to step 10.
7. **Grow from organic carbon:** with carbon `C'` left, `g_org = C' * e / (e + cost_het)` where `e` is 479 or 453 as above; the rest of `C'` is respired to pay for it. Apply TAKE_C (or FIX_C for photosynthate) for `g_org`.
8. **Grow from remaining chemical energy** (only if the strain carries AmmOx or NitOx): `g_auto = E' / cost_auto`, applied with FIX_C.
9. **Nitrogen and phosphorus** for `g = g_org + g_auto`: use, in order, N that came with eaten labile matter or prey (N_FROM_DOM), then ammonia limited by `M(Tan, k_tan_assim)`, then nitrate limited by `M(No3, k_no3_assim)` at `cost_no3`, then N₂ if NFix is carried, at `cost_nfix` and at most `vmax_nfix * expr * B * dt`. Phosphorus: from eaten matter, then phosphate limited by `M(Po4, k_po4)`. The extra energy for nitrate and N₂ is paid by respiring more carbon or from `E'`, which reduces `g`; solve by reducing `g` until both nutrients and energy suffice (the relation is linear, so one proportional reduction is exact). Carbon that can then not be used: an uptake strain leaves it in the water (reduce `u_o`, `u_n`); a photosynthesiser releases it with EXUDE. Surplus N and P from eaten matter go through MINERALISE_N and MINERALISE_P.
10. **Baseline mortality:** lyse `mortality * dt * B`, split as in step 6. Set `d_biomass_c = g − lysed`, `new_c = g`.

`demand_bound` returns, per field, an amount that step 1 to 9 can never exceed at `scale = 1`: for DomLC `u_o + u_n`; for O2 `u_o + 1.5 r_a + 0.5 r_n + u_g`; for No3 `0.8 u_n + N_max`; for Tan `r_a + N_max`; for No2 `r_n`; for Po4 `P_max`; for Dic `P + r_a * 275 / cost_auto + r_n * 74 / cost_auto`; for N2 the NFix cap; where `N_max` and `P_max` are the biomass N and P for the largest possible growth `u_o + u_n + P + u_g + (275 r_a + 74 r_n) / cost_auto`.

- [ ] **Step 1: Write the failing tests** (helpers `env_with(&[(Field, conc)])` builds a 1-litre cell at 25 °C in the dark; `expr_for(abilities, level)`)

```rust
#[test] fn ammonia_oxidiser_yield_is_small_and_books_balance() {
    let e = env_with(&[(Field::Tan, 0.05), (Field::O2, 0.2), (Field::Dic, 2.0), (Field::Po4, 0.01)]);
    let b = budget(bit(AmmOx), Pigment::None, &expr_for(bit(AmmOx), 1.0), 1e-6, &e, 1.0, &p());
    let n_ox = b.d_field[Field::No2 as usize];
    assert!(n_ox > 0.0 && b.d_field[Field::Tan as usize] < -n_ox);          // oxidised plus assimilated
    let y = b.new_c / n_ox; assert!((0.04..0.09).contains(&y), "{y}");
    let e = budget_elements(&b); for v in [e.c, e.n, e.p, e.o] { assert!(v.abs() < 1e-15); }
}
#[test] fn consumer_yield_is_about_half_and_rich_food_releases_ammonia() {
    let lean = env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.1 * 16.0 / 106.0), (Field::DomLP, 0.1 / 106.0), (Field::O2, 0.2)]);
    let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &lean, 1.0, &p());
    let y = b.new_c / -b.d_field[Field::DomLC as usize]; assert!((0.42..0.55).contains(&y), "{y}");
    let rich = env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.1 / 5.0), (Field::DomLP, 0.1 / 106.0), (Field::O2, 0.2)]);
    let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &rich, 1.0, &p());
    assert!(b.d_field[Field::Tan as usize] > 0.0);
}
#[test] fn nitrate_breathing_needs_oxygen_gone() {
    let anoxic = env_with(&[(Field::DomLC, 0.1), (Field::No3, 0.5), (Field::DomLN, 0.015), (Field::DomLP, 0.001)]);
    let a = budget(bit(Denit), Pigment::None, &expr_for(bit(Denit), 1.0), 1e-6, &anoxic, 1.0, &p());
    assert!(a.d_field[Field::N2 as usize] > 0.0);
    assert!((a.d_field[Field::N2 as usize] * 2.0 + a.d_field[Field::No3 as usize]).abs()
            <= 1.01 * (a.new_c * BIOMASS_N_PER_C) + 1e-18);                  // nitrate lost = N2 made + N assimilated at most
    let mut oxic = anoxic; oxic.conc[Field::O2 as usize] = 0.05;
    let o = budget(bit(Denit), Pigment::None, &expr_for(bit(Denit), 1.0), 1e-6, &oxic, 1.0, &p());
    assert!(o.d_field[Field::N2 as usize] < 0.1 * a.d_field[Field::N2 as usize]);
}
#[test] fn starving_strain_shrinks_and_running_idle_machinery_costs_more() {
    let empty = env_with(&[(Field::O2, 0.2)]);
    let on = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &empty, 1.0, &p());
    let off = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 0.0), 1e-6, &empty, 1.0, &p());
    assert!(on.d_biomass_c < off.d_biomass_c && off.d_biomass_c < 0.0);     // the pressure that selects for regulation
}
#[test] fn light_user_makes_oxygen_in_light_only_and_leaks_carbon_when_short_of_nitrogen() {
    let mut e = env_with(&[(Field::Dic, 2.0), (Field::Tan, 0.01), (Field::Po4, 0.01)]);
    let dark = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
    assert!(dark.d_field[Field::O2 as usize] <= 0.0 && dark.new_c == 0.0);
    e.light = [20.0; N_BANDS];
    let lit = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
    assert!(lit.d_field[Field::O2 as usize] > 0.0 && lit.new_c > 0.0);
    e.conc[Field::Tan as usize] = 0.0;                                      // no nitrogen at all
    let starved = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
    assert!(starved.d_field[Field::DomLC as usize] > 0.0 && starved.new_c == 0.0);
}
#[test] fn too_much_light_reduces_photosynthesis() { /* P at 20 000 µmol total is lower than at 2 000 */ }
#[test] fn every_budget_balances_and_respects_its_bound() {
    for i in 0..2000 {                                                      // hashed random strains, environments, scales
        let (abil, pig, expr, bio, env, scale) = random_case(i);
        let b = budget(abil, pig, &expr, bio, &env, scale, &p());
        let e = budget_elements(&b); for v in [e.c, e.n, e.p, e.o] { assert!(v.abs() <= 1e-9 * bio.max(1e-30), "case {i}: {e:?}"); }
        let bound = demand_bound(abil, &expr, bio, &env, &p());
        for f in 0..N_FIELDS { assert!(-b.d_field[f] <= scale * bound[f] * (1.0 + 1e-9) + 1e-300, "case {i} field {f}"); }
        assert!(b.d_biomass_c >= -bio * (1.0 + 1e-12));
    }
}
```

- [ ] **Step 2: Run** `cargo test -p reef-core metabolism` — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): strain metabolism budgets"`

---

### Task 13: Strain dynamics — movement, mutation, cap

**Files:**
- Create: `src/dynamics.rs`

**Interfaces:**
- Consumes: `Registry`, `Strain`, `Net`, `rng`, `Flow`, `Grid`, `Volumes`, `PoreFields`, `Params`.
- Produces:
```rust
pub enum Event { Born { id: u32, parent: u32, step: u64, abilities: u8 }, Extinct { id: u32, step: u64 },
                 Culled { id: u32, step: u64 }, Command { step: u64, text: String } }
pub fn move_strains(reg: &mut Registry, attach: &[f32] /* per strain, from the pool evaluation */, detach: &[Vec<f32>] /* per strain per slot: 1 − attach output */,
                    grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params);
pub fn mutate(reg: &mut Registry, world_seed: u64, step: u64, new_c: &[f64] /* per strain, since last call */,
              best_slot: &[Option<usize>] /* per strain: slot of largest growth; None = pool */, p: &Params) -> Vec<Event>;
pub fn enforce_limits(reg: &mut Registry, step: u64, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS], p: &Params) -> Vec<Event>;
pub fn refresh_active(reg: &mut Registry);     // a block is active if any slot in it holds more than 1e-18 mol C
```

Rules:
- `move_strains`: per step, a strain's pool biomass attaches to each slot with water faces at `k_attach * attach * faces * face_m2 / pool_m3 * dt`; a surface slot releases `k_detach * detach * dt` of its biomass to the pool; biomass spreads between adjacent porous slots like a solute with `d_bio`. Fluxes are computed from the state at the start of the call.
- `mutate` (called every 360 steps): for each strain, with probability `1 − exp(−mut_rate * new_c)` create one mutant. It takes `mutant_share` of the parent's biomass in `best_slot` (or in the pool). Each weight and bias changes with probability `mut_frac` by `gauss * mut_sigma`. With probability `p_gain` it gains one ability it lacks (output bias set for a level of 0.1; a strain gaining Photo with `Pigment::None` gets Brown, Red or Green by hash). With probability `p_loss` it loses one, never its last. All randomness is `hash64(world_seed, step, parent_id, k)`.
- `enforce_limits`: remove strains with total biomass below `extinct_c`; then, while more than `max_strains` remain, remove the one with the least biomass (lowest id on ties). A removed strain's biomass goes to PomC, PomN, PomP where it was. `ancestors` keeps exactly the records of living strains and their ancestors.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn movement_conserves_biomass() { /* total_c of every strain equal before and after to 1e-13 relative */ }
#[test] fn pool_cells_settle_on_surfaces_only() { /* after one call, only slots with water_faces > 0 hold biomass */ }
#[test] fn mutation_is_deterministic_and_keeps_biomass() {
    // same registry, seed and step twice -> identical registries; total biomass of parent + mutant unchanged
}
#[test] fn mutation_statistics() {
    // force 10 000 mutants of a 3-ability parent (new_c huge): share of changed weights within 0.20 ± 0.01,
    // gains within 0.02 ± 0.005, losses within 0.02 ± 0.005, no mutant with zero abilities
}
#[test] fn cap_removes_the_smallest_and_returns_its_matter() {
    // 201 strains: the one with least biomass is gone, an Event::Culled is returned,
    // and PomC + PomN + PomP grew by exactly its C, 16/106 C and 1/106 C
}
#[test] fn ancestors_are_pruned_to_living_lines() { /* A -> B -> C, then B and an unrelated D die: ancestors hold A, B, C only */ }
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): strain movement, mutation and limits"`

---

### Task 14: Equipment and commands

**Files:**
- Create: `src/equipment.rs`

**Interfaces:**
- Produces:
```rust
pub struct Heater { pub target_c: f64, pub watts: f64 }
pub struct Skimmer { pub on: bool }
pub struct Doser { pub alk_target: f64, pub ca_target: f64, pub max_eq_per_day: f64 }
pub struct Feeder { pub times_s: Vec<u32>, pub grams: f64 }
pub struct Equipment { pub lamp: Lamp, pub lamp_caps: Vec<f64> /* per channel, 1.0 by default; level = schedule * cap */,
                       pub schedule: Schedule, pub heater: Heater, pub skimmer: Skimmer,
                       pub doser: Doser, pub feeder: Feeder, pub pumps: Vec<Pump> }
impl Equipment { pub fn sized_for(cfg: &WorldConfig, grid: &Grid, p: &Params) -> Equipment }
pub enum Command { Feed { grams: f64 }, SetLampLevelCap { channel: usize, cap: f64 }, SetSchedule(Schedule),
                   SetAlkTarget { eq_m3: f64 }, SetCaTarget { mol_m3: f64 }, SetTempTarget { celsius: f64 },
                   SetFeeder { times_s: Vec<u32>, grams: f64 }, SetSkimmer { on: bool },
                   WaterChange { fraction: f64 }, SetUtcOffset { minutes: i32 } }
#[derive(Debug, PartialEq)]
pub enum CommandError { OutOfRange { what: &'static str, min: f64, max: f64 }, NotFinite { what: &'static str }, BadSchedule(&'static str) }
pub fn validate(cmd: &Command, cfg: &WorldConfig, n_channels: usize) -> Result<(), CommandError>;
pub fn run_devices(step: u64, clock: &TankClock, equip: &Equipment, pool: &mut [f64; N_FIELDS], reg: &mut Registry,
                   temp_c: &mut f64, volume_factor: &mut f64, vol: &Volumes, ledger: &mut Ledger, p: &Params);
pub fn feed(grams: f64, pool: &mut [f64; N_FIELDS], ledger: &mut Ledger, p: &Params);     // 80% POM, 20% labile
pub fn water_change(fraction: f64, pool: &mut [f64; N_FIELDS], fresh: &[f64; N_FIELDS], reg: &mut Registry, ledger: &mut Ledger);
```

Decisions:
- Sizing: heater 1 W per gross litre; doser `max_eq_per_day` = 0.5 eq per m³ of pool; feeder at 09:00 and 17:00 with `feed_g_per_100l_day * gross_litres / 200` grams each; lamp `surface_par` the same for every tank.
- Allowed ranges: feed above 0 and at most 0.05 g per gross litre; lamp cap 0..=1 and channel below `n_channels`; alkalinity target 1.0..=5.0; calcium target 8.0..=13.0; temperature 18.0..=32.0; feeder grams 0 to the same limit as feed, at most 12 times, each below 86400; water change above 0 and at most 1.0; offset −720..=840; schedule sorted, levels 0..=1, one level per channel. NaN and infinity are rejected first.
- `run_devices` each step: feeder fires on the step in which its second of day is crossed; heater adds `watts * DT_S` joules when below `target − 0.2` and the pool relaxes to `room_temp` with `thermal_tau_h` (heat capacity 4.0e6 J per m³ per K); evaporation then top-up to `volume_factor = 1` when below 0.995; skimmer removes `skim_pom`, `skim_dom` (both dissolved organic classes) and, for strains in the pool, `skim_cells` per day, all to `ledger.exported`; doser adds sodium bicarbonate (Alk +1, Dic +1 per eq, imported) toward `alk_target` and calcium toward `ca_target`, each limited by `max_eq_per_day`.
- `water_change` exports `fraction` of every pool field and of every strain's pool biomass, and imports `fraction` of `fresh`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn absurd_commands_are_rejected() {
    let cfg = WorldConfig::reference(1);
    for bad in [Command::Feed { grams: 1.0e6 }, Command::Feed { grams: -1.0 }, Command::Feed { grams: f64::NAN },
                Command::WaterChange { fraction: 5.0 }, Command::WaterChange { fraction: 0.0 },
                Command::SetAlkTarget { eq_m3: -2.0 }, Command::SetTempTarget { celsius: 80.0 },
                Command::SetLampLevelCap { channel: 9, cap: 0.5 }, Command::SetUtcOffset { minutes: 5000 }] {
        assert!(validate(&bad, &cfg, 4).is_err());
    }
    assert!(validate(&Command::Feed { grams: 2.0 }, &cfg, 4).is_ok());
}
#[test] fn feeding_imports_exactly_what_it_adds() { /* 1 g: pool C +0.0375, N +0.0057, P +0.00032, same in ledger.imported; 80% in Pom* */ }
#[test] fn half_water_change_halves_nitrate_and_books_both_ways() { /* nitrate x 0.5; exported and imported elements match the pool change */ }
#[test] fn doser_lifts_alkalinity_with_bicarbonate() { /* alk below target: after a day alk rose, Dic rose by the same amount, at most max_eq_per_day */ }
#[test] fn heater_holds_temperature() { /* 8640 steps from 25 °C with room 21 °C: every step within 24.7..=25.3 */ }
#[test] fn equipment_scales_with_volume() { /* heater watts and feeder grams of the 834-cell tank are 834/432 times the reference at equal depth */ }
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): equipment and validated commands"`

---

### Task 15: World and step

**Files:**
- Create: `src/world.rs`
- Modify: `src/lib.rs` (re-export `World`, `Command`, `Event`, `WorldConfig`, `Params`)

**Interfaces:**
- Consumes: everything above.
- Produces:
```rust
#[derive(Serialize, Deserialize)]
pub struct World { pub cfg: WorldConfig, pub step: u64, pub clock: TankClock, pub grid: Grid, pub flow: Flow,
                   pub pool: [f64; N_FIELDS], pub pore: PoreFields, pub temp_c: f64, pub volume_factor: f64,
                   pub reg: Registry, pub equip: Equipment, pub ledger: Ledger, pub light: LightField, pub params: Params,
                   /* private: growth accumulators per strain, pending events */ }
impl World {
    pub fn create(cfg: WorldConfig, params: Params, start_unix_s: i64) -> Result<World, ConfigError>;
    pub fn step(&mut self);                                   // one 10 s step; uses the current rayon pool
    pub fn apply(&mut self, cmd: Command) -> Result<(), CommandError>;   // validated; logged as Event::Command
    pub fn drain_events(&mut self) -> Vec<Event>;
    pub fn inventory(&self) -> Elements;                      // water + pores + biomass + exported − imported + water_o
    pub fn to_bytes(&self) -> Vec<u8>;                        // postcard of the whole world
    pub fn check_finite(&self) -> Result<(), String>;         // names the first non-finite or negative amount
    pub fn conc_pool(&self) -> [f64; N_FIELDS];
}
```

Order inside `step`:
1. `run_devices`.
2. If `step % 6 == 0`: recompute `light` from lamp output and pool concentrations.
3. Metabolism in the pores, parallel over fixed blocks of 256 slots with `par_chunks`; inside a block, strains in index order. Pass A evaluates networks (`eval_block`) and sums `demand_bound` per field per slot. The scale for a field in a slot is `min(1, 0.5 * available / demand)`; a strain's scale is the minimum over the fields its bound is non-zero for. Prey is limited the same way: the summed grazing demand of all grazers in a slot may take at most half of the non-grazer biomass there. Pass B calls `budget` with that scale and accumulates field changes, biomass changes, `water_o` and growth per strain. Per-block partial sums are combined in block order, never in completion order.
4. The same two passes for the pool as a single cell, serially.
5. Apply all changes. Prey eaten in a slot is taken from the non-grazer strains there in proportion to their biomass.
6. `move_strains`.
7. `diffuse_pores`, `exchange_surface`, `settle_pom`, `hydrolyse`.
8. `gas_exchange` with surface area `length * depth`.
9. If `step % 360 == 359`: `mutate`, `enforce_limits`, `refresh_active`.
10. `step += 1`. In debug builds, `check_finite().unwrap()`.

- [ ] **Step 1: Write the failing tests** (`small(seed)` = 150 cells long, 0.3 m deep)

```rust
#[test] fn thread_count_does_not_change_the_world() {
    let run = |threads| { let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| { let mut w = World::create(small(3), Params::default_params(), 0).unwrap();
            w.apply(Command::Feed { grams: 0.5 }).unwrap(); for _ in 0..800 { w.step(); } w.to_bytes() }) };
    let one = run(1); assert_eq!(one, run(4)); assert_eq!(one, run(3));
}
#[test] fn matter_is_conserved_over_a_thousand_steps() {
    let mut w = World::create(small(5), Params::default_params(), 0).unwrap(); w.apply(Command::Feed { grams: 0.5 }).unwrap();
    let start = w.inventory(); for _ in 0..1000 { w.step(); }
    assert!(w.inventory().rel_diff(start) < 1e-12); w.check_finite().unwrap();
}
#[test] fn a_dead_tank_keeps_running() {
    let mut w = World::create(small(5), Params::default_params(), 0).unwrap();
    w.reg.strains.clear(); for _ in 0..400 { w.step(); } w.check_finite().unwrap();
}
#[test] fn smallest_and_largest_tanks_step() {
    for (len, depth, seed) in [(150, 0.30, 0u64), (834, 0.60, u64::MAX)] {
        let mut w = World::create(WorldConfig { length_cells: len, depth_m: depth, seed }, Params::default_params(), 0).unwrap();
        for _ in 0..10 { w.step(); } w.check_finite().unwrap();
    }
}
#[test] fn rejected_command_leaves_the_world_untouched() {
    let mut w = World::create(small(1), Params::default_params(), 0).unwrap(); let before = w.to_bytes();
    assert!(w.apply(Command::WaterChange { fraction: 5.0 }).is_err()); assert_eq!(before, w.to_bytes());
}
#[test] fn seeds_colonise_and_ammonia_appears_after_feeding() {
    let mut w = World::create(small(2), Params::default_params(), 0).unwrap(); w.apply(Command::Feed { grams: 0.7 }).unwrap();
    for _ in 0..(3 * 8640) { w.step(); }                    // three tank days; run in release
    assert!(w.reg.strains.iter().any(|s| s.pore_c.iter().sum::<f64>() > 0.0));
    assert!(w.conc_pool()[Field::Tan as usize] > 0.0);
}
```

- [ ] **Step 2: Run** `cargo test -p reef-core --release world` — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): world step, deterministic across thread counts"`

---

### Task 16: World file and measurement log

**Files:**
- Create: `src/save.rs`, `src/measure.rs`
- Modify: `src/lib.rs` (re-export `save`, `load`, `SaveError`, `LogWriter`, `generate_layout`, `write_layout_png`)

**Interfaces:**
- Produces:
```rust
// save.rs
pub const MAGIC: [u8; 8] = *b"REEFWRLD"; pub const VERSION: u32 = 1;
#[derive(Debug)] pub enum SaveError { Io(std::io::Error), BadMagic, UnsupportedVersion(u32), Corrupt }
pub fn save(world: &World, path: &Path) -> Result<(), SaveError>;   // writes path.tmp, fsyncs, renames
pub fn load(path: &Path) -> Result<World, SaveError>;
// measure.rs
pub struct LogWriter { /* private */ }
impl LogWriter { pub fn open(dir: &Path) -> std::io::Result<LogWriter>;
                 pub fn record(&mut self, world: &World, events: &[Event]) -> std::io::Result<()> }   // call once per step
```

File layout: magic (8 bytes), version (u32 LE), payload length (u64 LE), CRC-32 of the payload (u32 LE), payload = `World::to_bytes()`.

Log: JSON Lines, one file per tank day named `measurements-day-NNNNNN.jsonl`. Row kinds, each with `"step"` and `"kind"`:
- `"chem"` every 6 steps: pool concentration of every field by name, `ph`, `omega_arag`, `temp_c`, `par_surface`.
- `"strains"` every 60 steps: array of `{id, parent, abilities, pigment, pool_c, pore_c}` for living strains.
- `"inventory"` every 360 steps: the five elements and the ledger.
- `"event"`: one row per `Event`, when it happens.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn round_trip_is_exact() { /* save, load: to_bytes equal */ }
#[test] fn resuming_equals_running_through() {
    // A: 600 steps. B: 300 steps, save, load, 300 steps. to_bytes equal.
}
#[test] fn damaged_files_are_refused_not_trusted() {
    // truncated to half -> Corrupt; one payload byte flipped -> Corrupt; first byte changed -> BadMagic;
    // version field set to 2 -> UnsupportedVersion(2); empty file -> Corrupt or BadMagic; none of them panics
}
#[test] fn failed_save_keeps_the_old_file() { /* save to a path inside a read-only directory fails with Io; an existing file there is unchanged */ }
#[test] fn log_cadence_and_schema() {
    // 360 steps from step 0: 60 chem rows, 6 strains rows, 1 inventory row; every row parses as JSON;
    // a chem row has keys step, kind, O2, Tan, No2, No3, ph, omega_arag, temp_c, par_surface
}
#[test] fn log_rotates_at_the_tank_day() { /* stepping across step 8640 creates measurements-day-000001.jsonl */ }
```

- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(core): world file and measurement log"`

---

### Task 17: `reef` command line

**Files:**
- Create: `crates/reef/Cargo.toml`, `crates/reef/src/main.rs`, `crates/reef/tests/cli.rs`

**Interfaces:**
- Consumes: `reef_core::{World, WorldConfig, Params, save, load, LogWriter, generate_layout, write_layout_png, Command}`.
- Produces the commands:

```
reef layouts --seeds 1,2,3 [--length-cells 432] --out DIR      one PNG per seed: layout-<seed>.png
reef new --seed N [--length-cells 432] [--depth-m 0.65] [--start-unix S] --out FILE
reef run FILE --days D [--threads T] [--log DIR] --out FILE2   fast-forward; prints one progress line per tank day
reef info FILE                                                 size, step, tank day, pool chemistry, strains, inventory, CRC
reef bench FILE [--steps 200] [--threads T]                    prints mean and worst milliseconds per step
```

`--days` accepts fractions. `run` opens the log and writes a first row before stepping, so an unwritable log directory fails before any work. Exit code 0 on success, 1 on any error, with the message on stderr. `run` never modifies its input file; `--out` equal to the input is an error.

- [ ] **Step 1: Write the failing tests** (using `env!("CARGO_BIN_EXE_reef")` and a temp directory)

```rust
#[test] fn new_run_info() {
    // new --seed 7 --length-cells 150 --depth-m 0.3 --out a.reef  -> exit 0, file exists
    // run a.reef --days 0.01 --log logs --out b.reef              -> exit 0, b.reef exists, logs/measurements-day-000000.jsonl exists
    // info b.reef                                                 -> stdout contains "step 86" and "72.9 L"
    //   (0.01 days is 86.4 steps and rounds down; 150 cells x 0.54 m x 0.30 m is 72.9 litres)
}
#[test] fn info_of_reference_tank_shows_its_volume() { /* new --seed 7 --out r.reef; info prints "454.9 L" */ }
#[test] fn unwritable_log_dir_fails_cleanly() {
    // run a.reef --days 1 --log /proc/nope --out b.reef -> exit 1, stderr names the directory, b.reef absent, a.reef bytes unchanged
}
#[test] fn refuses_to_overwrite_its_input() { /* run a.reef --days 0.01 --out a.reef -> exit 1 */ }
#[test] fn layouts_writes_one_png_per_seed() { /* --seeds 1,2 -> layout-1.png and layout-2.png, each 150 x 180 */ }
#[test] fn bad_world_file_is_an_error_not_a_crash() { /* info on a text file -> exit 1 */ }
```

- [ ] **Step 2: Run** `cargo test -p reef` — FAIL. **Step 3: Implement.** **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(warmup): command line for creating and fast-forwarding worlds"`

---

### Task 18: Stage 1 gates

**Files:**
- Create: `crates/reef-core/tests/gates.rs`, `docs/gates-stage1.md`

**Interfaces:**
- Consumes: the public API of `reef-core`; the `reef` binary for the speed gate.

All gate tests are `#[ignore]` and run in release: `cargo test -p reef-core --release --test gates -- --ignored --nocapture`.

- [ ] **Step 1: Write the gate tests**

```rust
/// 150 cells long, 0.3 m deep, default equipment (feeder twice a day), 60 tank days. Samples the pool every tank hour.
fn cycle_run() -> Vec<Sample> { /* Sample { day: f64, tan: f64, no2: f64, no3: f64 } */ }

#[test] #[ignore] fn gate_conservation_30_days() {
    let mut w = World::create(small(11), Params::default_params(), 0).unwrap(); let start = w.inventory();
    for day in 0..30 { for _ in 0..8640 { w.step(); }
        if day == 10 { w.apply(Command::WaterChange { fraction: 0.2 }).unwrap(); } }
    assert!(w.inventory().rel_diff(start) < 1e-9);
}
#[test] #[ignore] fn gate_cycle_sequence() {
    let s = cycle_run();
    let (t_tan, tan_peak) = peak(&s, |x| x.tan); let (t_no2, no2_peak) = peak(&s, |x| x.no2);
    let last = s.last().unwrap(); let t_no3_half = first_day(&s, |x| x.no3 >= 0.5 * last.no3);
    assert!(t_tan < t_no2, "ammonia must peak before nitrite: {t_tan} vs {t_no2}");
    assert!(t_no2 < 60.0 - 5.0, "nitrite must have peaked and fallen before the end");
    assert!(t_tan < t_no3_half, "nitrate must build up after ammonia peaks");
    assert!((3.0..=30.0).contains(&t_tan), "ammonia peak on day {t_tan}");
    assert!((7.0..=45.0).contains(&t_no2), "nitrite peak on day {t_no2}");
    assert!(last.tan < 0.05 * tan_peak && last.no2 < 0.05 * no2_peak && last.no3 > 0.0);
}
#[test] #[ignore] fn gate_repeatable() {
    // two full runs of 5 tank days with the same seed: to_bytes equal; with 1 and with 6 threads: equal
}
#[test] #[ignore] fn gate_speed_worst_case() {
    // reference tank; replace the registry by 200 copies of the seeds, each with 1e-6 mol C in every slot;
    // 2 threads; mean step time over 50 steps must be <= 0.5 s
}
#[test] #[ignore] fn gate_speed_warmup() {
    // reference tank after 30 tank days (run it here, 6 threads); mean step time over the last tank day * 1 555 200 steps <= 24 h
}
```

- [ ] **Step 2: Run the gates.** Expected: all five pass. `gate_cycle_sequence` is the one that can fail for scientific reasons. If it does, do not change parameters to make it pass without recording the change: write the proposed change and its reason in `docs/params-changelog.md` first, then change `default.toml`, then re-run. If it still fails after the sources of the nitrifier kinetics have been re-checked, stop and report; that is a result the owner needs to see.
- [ ] **Step 3: Record the results** in `docs/gates-stage1.md`: date, commit, machine, the output of each gate (peak days, drift, step times), and the plot-free table of daily ammonia, nitrite and nitrate from `cycle_run`.
- [ ] **Step 4: Commit** `git add -A && git commit -m "test(core): stage 1 gates and recorded results"`
