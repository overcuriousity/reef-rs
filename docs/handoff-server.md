# Handoff: server plan (stage 1, plan 2), kept current while the work goes on

Branch `claude/determined-lamport-lvft9e`. Work only on this branch, push to it, no pull
request, keep `cargo test -p reef-core --release` and `cargo test -p reef --release` green.

## What is finished

**The run-in is closed.** All five stage 1 gates pass; results, the reference tank and the
known deviations are in `docs/gates-stage1.md`. The run-in reference tank is saved as
`worlds/reference-seed7-run-in-day22.reef` (world file format 2).

**The server plan** is `docs/superpowers/plans/2026-12-03-stage1-plan2-server-and-stream.md`.
These tasks are built, reviewed clean and pushed:

| Task | What | Where |
|---|---|---|
| 1 | `World::replace_params`, `World::shift_clock`, commands as JSON | `crates/reef-core/src/world.rs` |
| 2 | `reef migrate` | `crates/reef/src/migrate.rs`, `tests/migrate.rs`, `reef-core/src/save.rs` |
| 3 | Data directory: live file, daily copies, fallback | `crates/reef/src/serve/store.rs` |
| 4 | Simulation thread: pacing, catch-up, fast forward, rollback | `serve/sim.rs`, `serve/maintenance.rs` |
| 5 | Frames and wire protocol 1 | `serve/frame.rs`, `serve/wire.rs` |
| 8a | Inspector functions (no routes yet) | `serve/inspect.rs` |
| 6 | Page, state, stream, viewer cap (commits b42702e, 3ea4d7f) | `serve/http.rs`, `serve/mod.rs`, `client/index.html`, `tests/serve.rs` |
| 7 | Access key, control routes, migrate on the fast-forward rules (918d055, b44cff5) | `serve/auth.rs`, `serve/http.rs`, `migrate.rs` |
| 8b | Public inspector routes with a per-client limit (74bcba8, 12c4801) | `serve/http.rs`, `tests/serve.rs` |
| 9 | `reef serve` (9724339, f88cb78, a99e41c, 1e90163) | `main.rs`, `serve/mod.rs`, `serve/sim.rs`, `tests/cli.rs` |

Last full test run (commit 1e90163, in a cloud container running as root): core 159,
program library 92, command line 21, migration 11, server 34, all passing. Reported by the
implementer's run. One core test (`failed_save_keeps_the_old_file`) returns early as root.

## What is unfinished

- **Task 10: not started.**
- **Real-tank migration check: done.** The reference tank settled; the table is in
  `docs/gates-stage1.md`.
- **Final whole-branch review** of this plan, and the one still owed for plan 1.

## Order of the remaining work

Tasks 6 to 9 edit the same files (`serve/http.rs`, `tests/serve.rs`), so they go one after
another: 6, then 7, then 8b, then 9, then 10. Task 10 times the server on two cores and
needs an otherwise idle machine.

## Decisions that differ from the plan's text

The plan was written before these; they are binding for the remaining tasks.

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
- `reef migrate` sets the settling water change directly on the equipment (every 7 days,
  10%) and puts the key holder's setting back before saving. Task 7 is to switch this to
  `maintenance::fast_forward_rules`.
- Task 7's throttle differs from the plan: the right key always passes. Wrong or missing keys
  get 429 while the throttle is closed (5 wrong within 60 s close it for 60 s). The plan's
  rule let any anonymous client lock the key holder out.
- Inspector questions: at most 32 cell or strain questions wait for the simulation at once
  and at most 2 history reads run at once (503 above; 4 before the fix wave), so viewers cannot fill the request
  queue against the key holder. IPv6 clients are counted by their /64.
- `reef migrate` settles under `maintenance::fast_forward_rules`: the feeder's meal times are
  cleared while it settles and put back; with `--keep-params` the water change comes from
  the file's own parameters.

## Things the next tasks must carry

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
- **Task 10:** the two-core test starts from the saved run-in tank.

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
