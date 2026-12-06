# Task 11 report: migration to format 8, whole

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a325c3ce221a7ec8e, branch
`worktree-agent-a325c3ce221a7ec8e`, on top of Task 10 (a36a36f).

Commit: 60d0aea "Migration to format 8, whole: ..."

## What was built

- `save/v7.rs`:
  - `OLD_FEED_SHARE = 0.02`, `FEED_SHARE = 0.3`, `FEED_NOTE`. `v7::Params::upgrade` sets
    `equipment.feed_share_per_day` to 0.3 only when the file holds exactly 0.02, and reports whether
    it did.
  - `v7::World::upgrade` now returns `(World, notes)`: `NOTE` (which also names the plumes, from
    Task 10), plus `FEED_NOTE` when the share was set. `plumes = true`, the plume and the day's sums
    are empty, `plume.spread_m2_s` = 1e-4 (Task 10).
- `save/mod.rs`: `upgrade_v7_to_v8` passes the upgrade's notes on. `UPGRADES` is unchanged
  (`[(7, upgrade_v7_to_v8)]`).
- `crates/reef/src/migrate.rs`: no code change was needed. `reef migrate` already loads through
  `load_noted` and prints its notes. The unit test `migrating_a_format_7_tank_notes_what_changed`
  now also checks the plume and the feeding share.
- `crates/reef/tests/migrate.rs`: the one normal binary test is now
  `migrate_carries_a_format_7_tank_prints_the_verdict_saves_and_exits_2_when_not_settled`. It runs
  `reef migrate a.reef --settle-days 0 --keep-params --out b.reef` on a format 7 file written by
  master and checks: exit code 2; the notes "file format 7 upgraded to 8", the current, and the
  feeding share; "no settle days were run"; NOT SETTLED; "saved b.reef"; the input unchanged;
  output header format 8; step 6; a current, no plume, plumes on; share 0.3.
- New fixture `crates/reef/tests/fixtures/tiny-v7.reef` (1.03 MB), made from master (e361680) with
  `git archive master`, built in the scratchpad (no `git worktree add`, which this isolated agent
  may not do): `reef new --seed 7 --length-cells 75 --depth-m 0.3 --start-unix 0`, then
  `reef run --days 0.0007` (6 steps). Format 7, feeding share 0.02, no corals.
- `docs/gates-stage2.md`: a new section "The completion of stage 2: the reference tank carried to
  format 8 (to be run)". It says what format 8 changes and what the normal suites show, gives the
  gate command (`reef migrate worlds/reference-seed7-stage2b.reef --out worlds/reference-seed7-format8.reef --threads 6`)
  and the plume bench, and has an empty results table for the controller.
- `docs/params-changelog.md`: an entry for the feeding share in migrated tanks (appended).

## Rulings

1. **The 0.02 rule is an exact comparison** (`== 0.02`), as the plan says "only when the saved value
   is the old default". A tank whose keeper set 0.0200001 keeps it.
2. **The Task 1 stopgap tests that expected 0.02 no longer exist.** They went with the format 2-6
   readers in Task 3, and `grep` finds no test expecting 0.02 after loading. Nothing to change.
3. **The existing core fixture already holds 0.3.** `crates/reef-core/src/save/fixtures/tiny-v7.reef`
   (Task 3) was written by this branch's program after Task 1 changed the default, so it cannot
   show the rule. The rule is therefore tested on format 7 worlds built from the v7 structures (0.02
   → 0.3; 0.1 and 0.3 stay), and through the binary on the new master-made fixture with
   `--keep-params` (without it, `reef migrate` replaces all parameters by the defaults anyway).
4. **Two format 7 fixtures now exist**: the core one (with corals, from this branch before format 8)
   and the new one from master (no corals, share 0.02). The brief asks for the master one. If the
   extra 1 MB is unwanted, the binary test could point at the core fixture and drop `--keep-params`
   and the feeding-share assertion.
5. The two-stalk xenia for `a_format_7_tank_with_corals_migrates_without_gain_or_loss` is built in
   the current format with `Stalk::upright` (a second upright stalk of 3 steps beside the frag's,
   standing on rock where such a place exists). It is then written as format 7 through
   `v7::World::from_current` and read back through the real loader. The inventory before (current
   world) and after (upgraded world) agree to 1e-12 relative.

## Tests

New in `reef_core::save` (all passing): `a_format_7_tank_with_corals_migrates_without_gain_or_loss`,
`the_feeding_share_of_an_old_tank_becomes_0_3`, `the_migrated_tank_has_a_current_and_no_plume`.
`a_format_7_file_loads_as_format_8` now checks `notes[0] == NOTE`, since the notes may hold the feeding line.

RED: with the feeding rule disabled (`let fed = false && …`),
`cargo test -p reef-core --release --lib save::tests::the_feeding` →
`FAILED … a tank that held 0.02, left: 0.02`. Rule restored → passes. (The other two new tests
passed at once: they test behaviour that Task 3 and Task 10 had already built.)

Both suites before the commit:
- `cargo test -p reef-core --release`: lib `ok. 508 passed; 0 failed; 10 ignored` (11.6 s); the others ok.
- `cargo test -p reef --release`: `ok. 294 passed; 0 failed; 6 ignored`; 2, 30, 2, 8, 10, 1, 45 passed; all ok.
- Wall time of both together: 58 s.

## Not run (for the controller)

- The "migration settled" gate on the reference tank (14 settle days; command in docs/gates-stage2.md).
- `a_current_file_migrates_and_settles` (`#[ignore]`, three tank days).
- The plume bench from Task 10.

## Concerns

- The repository gains a second 1 MB binary fixture (see ruling 4).
- `reef migrate` without `--keep-params` replaces the parameters by the defaults (0.3 already), so
  on the production deploy the feeding rule matters only if `--keep-params` is used, or when a
  format 7 tank is loaded directly by `reef serve`.
- The report could not be written to the shared checkout (this agent is isolated to its worktree);
  it is at the same relative path inside the worktree.
