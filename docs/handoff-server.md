# Handoff: stage 1, kept current while the work goes on

Branch `claude/determined-lamport-lvft9e`. Work only on this branch, push to it, no pull
request. Test rules are in `CLAUDE.md`: the normal suites (`cargo test -p reef-core --release`,
`cargo test -p reef --release`) are unit tests and take about a minute together; nothing that
simulates tank days belongs in them.

## State on 2026-12-04

| Part | State |
|---|---|
| Plan 1, simulation core | Built, whole-branch review and fix wave done (6578052) |
| Plan 2, server | All ten tasks built; whole-branch review and two fix rounds done (d440f93 to 1414d4b) |
| Plan 5, rock surface and inside | Tasks 1 to 5 built and reviewed. Task 8 (speed) built after the worst-case speed gate failed (1451 ms per step against 500 ms): rock insides run their metabolism once a minute (`INSIDE_EVERY`); the gate has not been run in full since. Tasks 6 (gates again) and 7 (matured tank migrated, experiments redone) wait for the end of stage 1 |
| Plan 3, browser view | Tasks 1 and 2 done, task 3 (tank on screen) in work, 4 to 8 open |
| Plan 4, experiments and report | Experiments run on the old rock model (`experiments/stage1/`); to be redone under plan 5 task 7; `docs/stage1-report.md` not written |
| Stage 2 plan | Not written |

**What changed under the server since its plan was closed (plan 5):** the world file format is 3
(`save::VERSION`); format 2 files are upgraded by `reef migrate` (`save/v2.rs`). The wire protocol
is 2: the light picture shows a rock cell's surface light, `/api/cell` carries
`inside: {pore, strains}` for rock, `/api/lens` reads the surface only. `serve/wire.rs` is the
reference.

**The saved tanks** (`worlds/reference-seed7-run-in-day22.reef`, `...-matured-day82.reef`) are
format 2, from before plan 5, and are kept. The gate results in `docs/gates-stage1.md` are also
from before plan 5.

## What has not been run

By the owner's decision every long run waits until stage 1 is fully implemented and is then run
once: the five gates on the new rock model, the migration of the day-22 and day-82 tanks with
settling, the experiments, the long tests (`cargo test -p reef-core --release -- --ignored long_`;
`cargo test -p reef --release -- --ignored --skip two_cores`), the two-core test with 300 viewers
on the new format, and a comparison run at 6 mm cells. Until then nothing measured says that the
plan 5 model passes the run-in, conservation, repeatability or speed gates. The speed gate is the
one at risk (worst case 428 ms against a limit of 500 ms before plan 5, which added about 0.7
times the slots). The end of a fast forward is covered by the long tests only.

## Decisions that differ from the plan's text

The server plan was written before these; they are how the server is built.

- `crates/reef` has a library target (`src/lib.rs`: `pub mod serve; pub mod migrate;`) so
  tests in `tests/` can reach the server code. Module files and dependencies already exist.
- Task 5 was built before task 4; task 4 publishes real frames. Task 8 is split: 8a
  (functions) is done, 8b (routes and the per-client limit) follows task 7.
- Replies from the simulation thread are `Result<Value, ReplyError>` with
  `ReplyError { Busy, NotFound, BadRequest, Conflict, Failed }`, so the web side can map
  status codes. `InspectError` has `NotFound`, `BadRequest`, `Internal`.
- `TestClock` is public in `serve/sim.rs`; later tests need it.
- The start clock rule (fix wave, replacing "a tank less than a day ahead waits"), by the
  size of the lead: a tank at most 600 s ahead of the clock (`sim::AHEAD_TOLERANCE_S`) waits;
  further ahead it was run offline, and its clock moves back by the fewest whole days that
  bring it to at most 600 s ahead (k = ceil((lead - 600) / 86400)): it then waits if still
  ahead, or catches up what it is behind (less than a day) under live rules. The time of day never
  jumps; the move is logged and saved before the tank runs. The same rule applies to a clock
  that jumps while the server runs. `reef migrate` moves the clock back by the settle days.
  Stopping a fast forward mid-day drops the unfinished day.
- Light is resent to viewers by content: at most every 6 steps the frame compares the
  light viewers hold (`Frame::light_held`) with the current one and resends on a difference
  of 2 or more in any byte. This replaced the plan's lamp-level rule, which could go stale.
- Task 7's throttle differs from the plan: the right key always passes. Wrong or missing keys
  get 429 while the throttle is closed (5 wrong within 60 s close it for 60 s). The plan's
  rule let any anonymous client lock the key holder out.
- Inspector questions: at most 32 cell or strain questions wait for the simulation at once
  and at most 2 history reads run at once (503 above; 4 before the fix wave), so viewers cannot fill the request
  queue against the key holder. IPv6 clients are counted by their /64.
- `reef migrate` settles under `maintenance::fast_forward_rules`: the feeder's meal times are
  cleared while it settles and put back; with `--keep-params` the water change comes from
  the file's own parameters.

## Things later work on the server must know

- **From task 6:** `Frame` has `films_held` beside `light_held`; films are sent when a
  multiple of 60 steps is crossed or the step goes back. `GET /api/state` says `films` and
  `light` false. Tests start a server with `serve::start_for_test(world, TestOptions { .. })`;
  new options go into `TestOptions`.
- **Task 8b:** `inspect::history` reads files and must run in `spawn_blocking`.
- **From task 9:** shutdown goes through `SimHandle::stop()`, a flag the simulation reads
  between steps; the outcome of the exit save is read with `Finished::exit_save()`. A data
  directory with copies but no live file counts as holding a tank and starts from the
  newest loadable copy.
- **Task 9 (done):** add `--behind-proxy` (sets `AppState::behind_proxy`: the question limit then
  goes by the last `X-Forwarded-For` entry; off by default). Task 10 documents it.
- **Task 9:** `--key-file` goes through `auth::load` (no file named: controls off; a named
  file that is missing, unreadable or shorter than 24 characters: start-up error).
- **Task 10 (done):** the two-core test starts from the saved run-in tank (format 2), which it
  upgrades on loading into a scratch copy: read in the test, not run since plan 5.

## Deferred minor findings from the reviews

For the final review to triage. The full list with commits is in
`docs/handoff/server-plan-ledger.md` (a copy of the task ledger).

- Store: a copy for a lower day than the existing ones is pruned at once; a failed prune
  is silent.
- Core: `shift_clock` adds without an overflow check; `replace_params` does not validate.
- Inspector: history points rely on file order (rows above the current step are left out
  and re-logged steps replace earlier ones since the fix wave).
- Frames: per-frame cost in fast forward (sums over 200 strains times 20,000 slots);
  `hello` sends the cell kinds as a JSON array.
- Simulation thread: rolling back to a copy made before the server adopted the tank brings
  automatic water changes back. (The void step range, the whole-day stop test and the log
  sync were done in the fix wave.)
- Migration: `load` goes through the upgrade chain, so the server would upgrade an old
  file silently once a first upgrade step exists. Decide then.

## How the work was run

Each task: an implementer agent in its own worktree working from the task's text, then a
reviewer agent on the diff, then a fix round and re-review until clean, then cherry-picked
onto the branch. The worktrees under `.claude/worktrees/` and the workspace under
`.superpowers/` are local scratch and are not in the repository.
