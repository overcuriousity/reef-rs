# Handoff: server plan (stage 1, plan 2), stopped on 2026-12-03 at 23:25

Branch `claude/determined-lamport-lvft9e`. Work only on this branch, push to it, no pull
request, keep `cargo test -p reef-core --release` and `cargo test -p reef --release` green.

## What is finished

**The run-in is closed.** All five stage 1 gates pass; results, the reference tank and the
known deviations are in `docs/gates-stage1.md`. The run-in reference tank is saved as
`worlds/reference-seed7-run-in-day22.reef` (world file format 2).

**The server plan** is `docs/superpowers/plans/2026-12-03-stage1-plan2-server-and-stream.md`.
Six of its ten tasks are built, reviewed clean and pushed:

| Task | What | Where |
|---|---|---|
| 1 | `World::replace_params`, `World::shift_clock`, commands as JSON | `crates/reef-core/src/world.rs` |
| 2 | `reef migrate` | `crates/reef/src/migrate.rs`, `tests/migrate.rs`, `reef-core/src/save.rs` |
| 3 | Data directory: live file, daily copies, fallback | `crates/reef/src/serve/store.rs` |
| 4 | Simulation thread: pacing, catch-up, fast forward, rollback | `serve/sim.rs`, `serve/maintenance.rs` |
| 5 | Frames and wire protocol 1 | `serve/frame.rs`, `serve/wire.rs` |
| 8a | Inspector functions (no routes yet) | `serve/inspect.rs` |

Last full test run of the merged branch (commit 56f28b3): core 159, program library 64,
command line 8, migration 11, all passing. Verified by running, not recalled.

## What is unfinished

- **Task 6 (page, state, stream, viewer cap): half built, not committed as code.** The
  agent's work in progress is `docs/handoff/task-6-wip.patch` (applies on 56f28b3 with
  `git apply`). It was never built to the end, never tested as a whole and never reviewed.
  Treat it as a draft: either finish it or start the task again from its brief.
- **Tasks 7, 8b, 9, 10: not started.**
- **Real-tank migration check: no result.** `reef migrate worlds/reference-seed7-run-in-day22.reef
  --out <file> --threads 6` (14 settling days, about 25 minutes) was started twice and cut
  off both times. Run it once and record the verdict in `docs/gates-stage1.md`. Until then
  the only "settled" verdict comes from an artificially calmed test tank.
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
- A tank less than a day ahead of the clock waits; a larger lead moves the clock by whole
  days. Stopping a fast forward mid-day drops the unfinished day.
- Light is resent to viewers by content: at most every 6 steps the frame compares the
  light viewers hold (`Frame::light_held`) with the current one and resends on a difference
  of 2 or more in any byte. This replaced the plan's lamp-level rule, which could go stale.
- `reef migrate` sets the settling water change directly on the equipment (every 7 days,
  10%) and puts the key holder's setting back before saving. Task 7 is to switch this to
  `maintenance::fast_forward_rules`.
- Task 6 leaves the access key out of `AppState`; task 7 adds it.

## Things the next tasks must carry

- **Task 6:** frames arrive on a channel the simulation overwrites, so the fan-out can miss
  the one frame that carried the films or the light picture. It must keep the latest films
  picture and `light_held` itself, send both to a joining viewer, and resend the light
  when it skipped frames.
- **Task 8b:** `inspect::history` reads files and must run in `spawn_blocking`.
- **Task 10:** the two-core test starts from the saved run-in tank.

## Deferred minor findings from the reviews

For the final review to triage. The full list with commits is in
`docs/handoff/server-plan-ledger.md` (a copy of the task ledger).

- Store: a copy for a lower day than the existing ones is pruned at once; a failed prune
  is silent.
- Core: `shift_clock` adds without an overflow check; `replace_params` does not validate.
- Inspector: no cycle guard in the ancestor walk; history points rely on file order.
- Frames: per-frame cost in fast forward (sums over 200 strains times 20,000 slots);
  `hello` sends the cell kinds as a JSON array.
- Simulation thread: the note for a stopped fast forward does not name the void step
  range; no test stops a fast forward after a whole day; the log is flushed but never
  synced to disk; rolling back to a copy made before the server adopted the tank brings
  automatic water changes back.
- Migration: `load` goes through the upgrade chain, so the server would upgrade an old
  file silently once a first upgrade step exists. Decide then.

## How the work was run

Each task: an implementer agent in its own worktree working from the task's text, then a
reviewer agent on the diff, then a fix round and re-review until clean, then cherry-picked
onto the branch. The worktrees under `.claude/worktrees/` and the workspace under
`.superpowers/` are local scratch and are not in the repository.
