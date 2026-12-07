# Report: deploy.md, gates-stage2.md and README.md after the completion of stage 2

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a46aa728ebe3a9cdb, branch
`worktree-agent-a46aa728ebe3a9cdb`, fast-forwarded to 618c171 before anything was read. Documents
only; no code changed. Run: `cargo build --release -p reef` once and `reef migrate|serve|info|check-data
--help`. No test and no simulation.

## What was changed

- `docs/deploy.md`:
  - New section "Updating a server from the previous release to this one (format 7 to format 8)":
    steps 0 to 9 (set the date and look at the unit; stop; copy the data directory and the old
    binary to `/var/backups`; install the new binary and `check-data`, expected to fail; `reef
    migrate` into `/var/backups/reef-$D-format8.reef`, with what it prints and what `NOT SETTLED`
    means; remove the format 7 daily copies and install the migrated file as `world.reef`;
    `check-data` again; start; check with the journal's `listening on ...` line, `curl` for 200
    and `reef info`; the way back). Formats 2 to 6 must first be migrated with the program at
    e361680.
  - "Moving to a new build": a pointer to the new section, and the path of `save::VERSION`
    corrected to `crates/reef-core/src/save/mod.rs` (it named `save.rs`, which no longer exists).
- `docs/gates-stage2.md`: new section "At the completion of stage 2 (2026-12-06)" with the run-in
  gate (table beside Plan B2's and 2026-12-05's results of the same gate), the plume's 18 ms, and
  the note on the hatch (branch `stage2-hatch`, stocks in stage 3) and the 100-day check still to
  run. The "migration settled" section is kept, with a line "Not yet run" above its empty table.
- `README.md`: the opening describes stage 2 as built (two corals, `reef serve` in the browser,
  the current in three dimensions computed once per aquarium, plumes, xenia that creeps and lets
  pieces go, 5 cm shop frags, depth, wheel zoom, format 8); the status line no longer says the
  gates were never run nor gives the stale count of 148 tests; "Build and try" gains `reef serve`;
  the test command is the two `-p` commands of CLAUDE.md. Left out as open in
  `docs/handoff-2026-12-07.md`: placing by dragging (task 20), removing and cutting in the browser
  (task 21), the night that stays visible (task 18), the coral drawing (task 16, not accepted).
  The README has no place for "coming with this release", so these are not mentioned.

## `--keep-params`: what the code does, and the recommendation

From `crates/reef/src/migrate.rs`, `World::replace_params`, `World::refresh_species`,
`save/v7.rs`, `serve/maintenance.rs` and `Equipment::sized_for`:

- Equipment is `world.equip` (lamp, schedule, caps, moonlight, heater, doser, pumps, feeder,
  water changer). `replace_params` does not touch it; `params.equipment` only sizes the
  equipment when an aquarium is made. The settling run swaps in the fast-forward changer and
  feeder and `maintenance::restore` puts the keeper's back. So both options keep the equipment as
  saved, except that without `--keep-params` a lamp that is still the default lamp of the old
  `surface_par` gets the new default lamp; `surface_par` did not change between e361680 and
  618c171.
- Without `--keep-params`: all parameters and species values become the program's. With it: the
  file's are kept; the format 7 upgrade sets the plume spreading, the species' new values
  (`po4_reach`, `dom_uptake_m_per_day`, the stalk and drifting values) from the program, and the
  feeding share to 0.3 only when the file holds exactly 0.02.
- No server route changes parameters, so a production tank holds its build's defaults.
- Recommended in the document: **without `--keep-params`**. It gives every settled change of this
  release, and any earlier one the tank's build lacked, while the equipment stays as saved.

## Placeholders

- `<NEW_BINARY>`: where on the server the new binary is copied to. Not recorded anywhere.
- `$D`: not a placeholder but a shell variable the owner sets in step 0 (`D=$(date +%F)`).

## Facts not confirmed from the repository

- That production uses `/var/lib/reef`, `/etc/reef/key` and `/etc/systemd/system/reef.service`.
  The repository records only `/usr/local/bin/reef` and the service `reef` for production
  (`docs/handoff-2026-12-06-after-c2.md`); the other paths are those of `deploy.md` and
  `install.sh`. A session memory note of the deployment gives the same paths, but it is not part
  of the repository. Step 0 has the owner check the unit's `--data` before anything else.
- That `/var/backups` exists on the server (it does on a standard Debian system) and has room for
  the copy.
- How long the migration takes on the server: the server's cores and the tank's size are not in
  the repository. The document cites only the 13.9 minutes of a 14-day migration of the reference
  tank on 6 desktop threads.
- The run-in gate at df4b667: the machine is not recorded, nor the die-off peaks or the day below
  detection (the table says "not recorded"). The plume's 18 ms is from the handoff; that it was
  measured with `long_plume_of_the_reference_tank_is_timed` is assumed, not stated there.
- The README's "wheel zoom" is merged but, by the handoff, not yet tried by hand. The README's
  existing "a new 455-litre tank" for `reef new --seed 7` was left as it was and not checked.
- None of the deployment commands was run; no migration between the two releases with settle
  days was run (only the normal test with `--settle-days 0 --keep-params`). The release asset of
  this release does not exist yet.
