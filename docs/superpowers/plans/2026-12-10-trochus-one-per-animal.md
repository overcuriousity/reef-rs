# Trochus One Per Animal Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Make every simulated and rendered Trochus exactly one real snail, with one-head metabolism and a lossless migration that splits existing three-head representatives.

**Architecture:** Use the existing `AnimalBody::per_representative` path rather than duplicating metabolic constants. Add a format-20-to-21 save upgrade that divides each old Trochus body's carbon and reserve among three clones at the same valid position, then update API fixtures and parameter documentation to the new one-head meaning.

**Tech Stack:** Rust 2024, serde/postcard save migrations, TOML species definitions, plain JavaScript ES modules, Node test runner.

## Global Constraints

- Keep every sourced per-head number in `crates/reef-core/animals/trochus/species.toml` unchanged; only `represents` and its provenance change.
- `resp_25` remains `0.027 mol O₂ per mol C per day at 25 °C`; oxygen demand falls through the smaller stored carbon mass.
- Split every existing Trochus into three at its original coordinates, conserving structural carbon and reserve exactly and preserving all non-ID properties.
- Do not change cohort counts or `c_each`; they are already real-animal counts and carbon per real egg/larva.
- Build and test in release mode. Do not add dependencies or run a multi-day simulation.
- Leave unrelated untracked files and directories untouched.

---

### Task 1: One-head species definition and core expectations

**Files:**
- Modify: `crates/reef-core/animals/trochus/species.toml:54`
- Modify: `crates/reef-core/animals/trochus/sheet.toml:6`
- Modify: `crates/reef-core/src/animal/species.rs:637-665`
- Modify: `crates/reef-core/src/world.rs:9562-9583,9644-9666`
- Modify: `crates/reef-core/params/default.toml:218`

**Interfaces:**
- Consumes: Existing `AnimalDef::from_toml` and `AnimalBody::per_representative`.
- Produces: Built-in Trochus `represents == 1`, with `body.c_adult == 2.0e-3`, `body.c_egg == 7.2e-9`, `body.graze_rate == 2.8e-9`, and `body.clearance == 1.0e-12`.

- [x] **Step 1: Write the failing species assertions**

In `trochus_loads_as_a_forager`, replace the old representation assertion and assert the exact loaded body values:

```rust
assert_eq!((t.plan, t.represents, t.rule), (AnimalPlan::Forager, 1, Some(Rule::Trochus)));
assert_eq!(t.body.c_adult, 2.0e-3);
assert_eq!(t.body.c_egg, 7.2e-9);
assert_eq!(t.body.graze_rate, 2.8e-9);
assert_eq!(t.body.clearance, 1.0e-12);
assert_eq!(t.body.resp_25, 0.027);
```

- [x] **Step 2: Run the focused test and verify it fails**

Run: `cargo test -p reef-core --release trochus_loads_as_a_forager`

Expected: FAIL because the built-in definition still reports `represents == 3` and tripled body amounts/rates.

- [x] **Step 3: Change the species metadata and explanatory text**

Set the species line to:

```toml
represents = { value = 1, unit = "real animals per simulated animal", source = "owner's call, 2026-12-10: one simulated and rendered trochus is one real snail; the per-head body numbers below are used unchanged (previously one simulated snail stood for three)" }
```

Change the sheet summary's final sentence to `One snail in the tank is one real snail.` Change only the `max_foragers` source prose: the cap remains 200 simulated foragers, now at most 200 real snails rather than 600, still far above the default stocking suggestion of 15.

- [x] **Step 4: Update core head-count expectations**

In `the_glass_loses_its_stand_in_only_while_a_glass_walker_lives`, use:

```rust
assert_eq!(w.animals.today.died, died + 1, "one real snail");
```

In `settlers_become_young_foragers_with_the_cohorts_dials`, use:

```rust
assert_eq!(w.animals.foragers.len(), 6, "six settled larvae, six snails");
```

Keep all matter-conservation and per-settler assertions.

- [x] **Step 5: Run the focused core tests**

Run: `cargo test -p reef-core --release trochus_loads_as_a_forager the_glass_loses_its_stand_in_only_while_a_glass_walker_lives settlers_become_young_foragers_with_the_cohorts_dials`

If this Rust version accepts only one test filter, run `cargo test -p reef-core --release trochus` followed by `cargo test -p reef-core --release settlers_become_young_foragers_with_the_cohorts_dials`.

Expected: PASS.

- [x] **Step 6: Commit the independently reviewable species change**

```bash
git add crates/reef-core/animals/trochus/species.toml crates/reef-core/animals/trochus/sheet.toml crates/reef-core/src/animal/species.rs crates/reef-core/src/world.rs crates/reef-core/params/default.toml
git commit -m "Make one simulated trochus one real snail"
```

### Task 2: Format 20 to 21 Trochus-splitting migration

**Files:**
- Create: `crates/reef-core/src/save/v20.rs`
- Modify: `crates/reef-core/src/save/mod.rs:11-86,157-174,258-263,550-558,818-1082`

**Interfaces:**
- Consumes: `World::from_bytes(&[u8])`, `World::to_bytes()`, current `Animals::foragers`, and `Animals::next_id`.
- Produces: `v20::NOTE`, `v20::upgrade(World) -> World`, `upgrade_v20_to_v21`, and save `VERSION == 21`.

- [x] **Step 1: Add a failing format-20 migration test**

Add `a_format_20_tank_splits_each_trochus_and_keeps_its_matter` in `save::tests`. Build a small world, clear its foragers, insert one customised Trochus with id 7, multiply its `c` and `reserve` by three to represent the old aggregate body, set non-default dials/state/blocked/sex, add a cohort and a non-Trochus animal, and set `next_id = 8`. Write `w.to_bytes()` using `write_as(&path, 20, ...)`.

The central assertions are:

```rust
let before = w.clone();
let (back, from, notes) = load_noted(&path).unwrap();
assert_eq!((from, notes), (20, vec![v20::NOTE.to_string()]));
assert_eq!(back.animals.foragers.len(), 3);
assert_eq!(back.animals.next_id, 10);
assert_eq!(back.animals.foragers.iter().map(|f| f.a.id).collect::<Vec<_>>(), vec![7, 8, 9]);
assert_eq!(back.animals.list, before.animals.list);
assert_eq!(back.animals.water, before.animals.water);
let old = &before.animals.foragers[0];
for new in &back.animals.foragers {
    assert_eq!((new.a.c, new.a.reserve), (old.a.c / 3.0, old.a.reserve / 3.0));
    assert_eq!((new.a.x, new.a.y, new.a.layer, new.a.stage, new.a.age_s), (old.a.x, old.a.y, old.a.layer, old.a.stage, old.a.age_s));
    assert_eq!((new.a.dials, new.a.signature, new.state, new.blocked, new.female), (old.a.dials, old.a.signature, old.state, old.blocked, old.female));
}
let old_c = old.a.c + old.a.reserve;
let new_c = back.animals.foragers.iter().map(|f| f.a.c + f.a.reserve).sum::<f64>();
assert!((new_c - old_c).abs() <= 1e-12 * old_c);
assert!(back.drift_since(before.inventory()) < 1e-12);
```

- [x] **Step 2: Run the migration test and verify it fails**

Run: `cargo test -p reef-core --release a_format_20_tank_splits_each_trochus_and_keeps_its_matter`

Expected: FAIL because format 20 is still current and returns one forager rather than three.

- [x] **Step 3: Implement the pure migration**

Create `v20.rs`:

```rust
//! Format 20 stores each Trochus as an aggregate of three real snails.

pub const NOTE: &str = "format 20 upgraded to 21: every trochus that stood for three real snails becomes three one-snail foragers at the same place, with fresh ids for the two clones; structure and reserve are divided equally and all other state and matter stay unchanged";

pub fn upgrade(mut w: crate::world::World) -> crate::world::World {
    let trochus = w.animals.defs.iter().position(|d| d.name == "trochus").map(|i| i as u16);
    let old = std::mem::take(&mut w.animals.foragers);
    for mut f in old {
        if Some(f.a.species) != trochus {
            w.animals.foragers.push(f);
            continue;
        }
        f.a.c /= 3.0;
        f.a.reserve /= 3.0;
        let original = f.clone();
        w.animals.foragers.push(original);
        for _ in 0..2 {
            let mut clone = f.clone();
            clone.a.id = w.animals.next_id;
            w.animals.next_id += 1;
            w.animals.foragers.push(clone);
        }
    }
    w
}
```

- [x] **Step 4: Register format 21 and the upgrade**

In `save/mod.rs`, add `pub mod v20;`, document format 21, change `VERSION` to 21, append `(20, upgrade_v20_to_v21)` to `UPGRADES`, and add:

```rust
fn upgrade_v20_to_v21(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let world = crate::world::World::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((v20::upgrade(world).to_bytes(), vec![v20::NOTE.to_string()]))
}
```

Rename `format_21_is_refused` to `format_22_is_refused` and use 22 in its version bytes and expected error.

- [x] **Step 5: Bring older migration expectations through the new final step**

Append `v20::NOTE.to_string()` to every older exact migration-notes vector; format 19 now ends with `v19::NOTE` then `v20::NOTE`. Adjust older tests that compare foragers directly:

```rust
// format 16: inspect each original by id rather than zipping the expanded list
for old in &w.animals.foragers {
    let new = back.animals.foragers.iter().find(|f| f.a.id == old.a.id).unwrap();
    assert_eq!((new.a.x, new.a.y, new.a.id), (old.a.x, old.a.y, old.a.id));
    assert_eq!(new.female, crate::animal::spawn::draw_female(w.cfg.seed, new.a.id, share));
}

// format 15: compare with the expected final migration, not the pre-split world
assert!(back.to_bytes() == v20::upgrade(w).to_bytes(), "only the documented upgrades change it");
```

For the format-17 and format-18 rule tests, expect three output foragers per old Trochus and compare each old record with output chunk `3 * i`; assert the original ID and divided `c`/`reserve`, while clone IDs come from `next_id`. Keep their whole-tank carbon and cohort assertions unchanged.

- [x] **Step 6: Run all save tests**

Run: `cargo test -p reef-core --release save::`

Expected: PASS, including all older migration chains and current-format round trips.

- [x] **Step 7: Commit the migration**

```bash
git add crates/reef-core/src/save/v20.rs crates/reef-core/src/save/mod.rs
git commit -m "Split saved trochus representatives into single snails"
```

### Task 3: API, client fixtures, and parameter record

**Files:**
- Modify: `crates/reef/src/serve/wire.rs:856-864`
- Modify: `crates/reef/src/serve/inspect.rs:1159-1184`
- Modify: `crates/reef/client-tests/shop.test.mjs:566-583`
- Modify: `crates/reef/client-tests/inspector.test.mjs:294-297`
- Modify: `docs/params-changelog.md`

**Interfaces:**
- Consumes: Built-in `represents == 1` and the existing stocking formula `gross_litres / (stocking_l_per_head * represents)`.
- Produces: API and client representations consistently report one real snail and a default suggestion of 15.

- [x] **Step 1: Update server assertions and client fixtures**

Change Trochus `represents` expectations from 3 to 1 in `wire.rs`, `inspect.rs`, and both client fixtures. In `shop.test.mjs`, use:

```js
{ name: "trochus", latin: "Rochia nilotica", plan: "Forager", stages: ["young", "adult"], sold: true, stock: 8,
  represents: 1, suggested: 15 },
// ...
assert.ok(card.needs.includes("1 snail"), card.needs.join("|"));
assert.ok(card.fitLine.includes("suggested for this tank: 15"), card.fitLine);
```

Check the actual pluralisation helper before choosing `1 snail` versus `1 snails`; assert the helper's real singular output rather than introducing a display change.

- [x] **Step 2: Run the focused API and client tests**

Run: `cargo test -p reef --release serve::wire serve::inspect`

If multiple filters are rejected, run `cargo test -p reef --release serve::wire` and `cargo test -p reef --release serve::inspect` separately.

Run: `node --test crates/reef/client-tests/*.test.mjsshop.test.mjs crates/reef/client-tests/inspector.test.mjs`

Expected: PASS.

- [x] **Step 3: Record the change**

Add a dated `2026-12-10` section to `docs/params-changelog.md` stating: Trochus `represents` changes from 3 to 1 by owner's call; per-head `c_adult`, `c_egg`, `graze_rate`, and `clearance` are no longer tripled on loading; `resp_25` and other per-carbon values are unchanged; the default shop suggestion becomes 15; format 20→21 splits each saved representative into three at the same place with carbon and reserve divided equally; cohort counts and per-larva carbon are unchanged.

- [x] **Step 4: Commit the interface and documentation updates**

```bash
git add crates/reef/src/serve/wire.rs crates/reef/src/serve/inspect.rs crates/reef/client-tests/shop.test.mjs crates/reef/client-tests/inspector.test.mjs docs/params-changelog.md
git commit -m "Update trochus interfaces for one snail per animal"
```

### Task 4: Full verification

**Files:**
- Verify all files above; no new implementation files.

**Interfaces:**
- Consumes: The complete one-head definition, migration, API, and documentation changes.
- Produces: A verified deliverable with no generated artifacts left behind.

- [x] **Step 1: Run the standard release suites and all client tests**

```bash
cargo test -p reef-core --release
cargo test -p reef --release
node --test crates/reef/client-tests/*.test.mjs
```

Expected: all PASS within the project's eight-minute combined Rust-suite limit.

- [x] **Step 2: Exercise the migrated deliverable directly**

The format-20 save test must construct an old payload, load it through `load_noted`, and verify three independently identified one-head snails plus whole-inventory conservation. Confirm that test ran in the release suite output; do not substitute a compile-only check.

- [x] **Step 3: Inspect the final workspace**

Run `git status --short` and `git diff --check`. Expected: no whitespace errors, no test-generated files, and only intended changes plus pre-existing untracked files. Do not delete or stage the pre-existing `docs/superpowers/plans/2026-12-10-trochus-behaviour-rule.md` or Python `__pycache__` directories.
