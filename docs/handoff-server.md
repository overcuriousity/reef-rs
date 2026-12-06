# Handoff: stage 1, kept current while the work goes on

Branch `claude/determined-lamport-lvft9e`. Work only on this branch, push to it, no pull
request. Test rules are in `CLAUDE.md`: the normal suites (`cargo test -p reef-core --release`,
`cargo test -p reef --release`) are unit tests and take about a minute together; nothing that
simulates tank days belongs in them.

## State on 2026-12-05

Stage 1 is built and its long runs are done. Results: `docs/gates-stage1.md` (section "After the
rock got a surface and an inside") and `docs/stage1-report.md`.

| Part | State |
|---|---|
| Plan 1, simulation core | Built, reviewed |
| Plan 2, server | Built, reviewed |
| Plan 5, rock surface and inside | Built; gates run again; matured tank migrated (`worlds/reference-seed7-migrated-day96.reef`) |
| Plan 3, browser view | All 8 tasks built; tasks 5 to 8 fast with few tests, by the owner's decision |
| Plan 4, experiments and report | Done on both rock models; twin test not carried out |
| Stage 2 plan | Written, not started: `docs/superpowers/plans/2026-12-04-stage2-corals.md`. Its first task is a design round with the owner |

**Open after stage 1:** the worst-case speed gate fails (895 ms against 500 ms on the development
container; known deviation, not optimised further by the owner's decision); the finding gate of
plan 5 is not yet measurable; the migrated tank is in a bloom on day 96; every timing is to be
confirmed on the owner's machine.

**Formats:** as of stage 1 these were world file format 3 and wire protocol 2. Now: world file
format 6 (`save::VERSION`), older files are upgraded by `reef migrate`; wire protocol 4 (below;
`serve/wire.rs` is the reference). The old tanks (`worlds/reference-seed7-run-in-day22.reef`,
`...-matured-day82.reef`) are format 2 and are kept.

**The 6 mm experiment** was never merged. Its patch is `experiments/stage1/plan5/cell6mm.patch`
(on commit 5ef6887).

## Protocol 4 and the coral routes (stage 2 Plan C1, 2026-12-06)

`serve/wire.rs` is the reference; this is the summary. World files stay format 6.

- **Protocol 4.** Hello gains `species` (forms and pigments, `host_c_m2`, `sym_c_m2_max`) and
  `flow_full_m_s`, and loses `kinds`: the cell kinds are a picture (tag 6, both layers; dead skeleton
  becomes rock). The frame's `films` and `light` booleans are replaced by `pictures`, the tags that
  follow. New pictures: 3 coral shapes, 4 coral state (20 bytes per patch: ext, pulse, sym, host and
  the 16 bands of light on its face) and 5 flow (vx, vy per rock-layer cell); the frame gains
  `colonies` and the readings `pom_c`, `drift_c`, `omega_arag`, `moon_lit`. A viewer that skipped
  shapes is sent the state with them, and the films with skipped kinds. A protocol 3 page stops.
- **New public routes**, under the same limit of questions per client: `GET /api/colony/{id}`,
  `GET /api/patch?layer&x&y`, `GET /api/species`, `GET /api/species/{name}` (the sheet, needs and each
  need checked now) and `GET /api/species/{name}/fit?layer&x&y`. The species and fit answers use a
  noon light, needs and places kept by the simulation thread and made again on a new tank day, new
  shapes or kinds, or a lamp change (about 0.4 s on the reference tank); during a fast forward they
  are not made again.
- Corals are set, removed and brushed by `POST /api/command` (`AddCoral`, `RemoveCoral`, `Disturb`), as
  before C1.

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
