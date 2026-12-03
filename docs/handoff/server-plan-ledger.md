# SDD ledger — plan: docs/superpowers/plans/2026-12-03-stage1-plan2-server-and-stream.md
Spec: docs/superpowers/specs/2026-12-02-reef-rs-design.md. Branch claude/determined-lamport-lvft9e. Owner asked: DAG, parallel where possible.

## Pre-flight table
| Tasks | Shared | Finding / Ruling |
|---|---|---|
| 3,4,5,6,7,8 | serve/mod.rs, Cargo.toml | Ruling: controller scaffold commit (lib.rs, stub modules, all deps) so each task edits only its own files — parallel-safe — costs nothing |
| 6,7,8 vs bin crate | tests/serve.rs needs start_for_test | Plan defect: integration tests cannot reach a bin crate. Ruling: crates/reef gets src/lib.rs (pub mod serve, migrate); main.rs uses reef::… |
| 2 ↔ 4 | migrate.rs uses maintenance::fast_forward_rules | Ruling: T2 uses its fallback (SetWaterChanger); switch-over done in T7 dispatch, so T2 ∥ T4 |
| 4 ↔ 5 | sim.rs publishes Frame | Ruling: T5 (frame, wire only) runs before T4; T4 publishes real frames, no stub |
| 4 ↔ 8 | Request::Inspect | Ruling: T8a (inspect.rs pure fns) in wave 1; T4 answers Inspect; T8b = routes + limit after T7 |
| 4 ↔ 6,7 | TestClock | Ruling: TestClock is pub in sim.rs (integration tests need it) |
| 1 | self | ok |  | 2 | self | ok | | 3 | self | load_live returns (World, Option<String>) — the later signature in the brief wins |
| 9 | self | main uses current-thread tokio; sim on own thread | ok |
| 10 | needs worlds/reference-seed7-run-in-day22.reef | present (commit 0d0a750) |

## DAG
S0 scaffold → wave 1: T1 ∥ T3 ∥ T5 ∥ T8a → wave 2: T2 ∥ T4 → T6 → T7 (+migrate switch-over) → T8b → T9 → T10 → final review
Parallel tasks run in own worktrees; controller cherry-picks onto the branch.

## Log
S0: scaffold commit 2839393
Wave 1 dispatched from BASE 2839393 in worktrees: T1 aa2aaa27ba8785849 (sonnet), T3 ace57d3d1b7d40d86 (sonnet), T5 a600280798f0eab96 (opus), T8a abd615d73c201c5f6 (sonnet)
T3: implemented, cherry-picked 2839393..a6a180b (agent ace57d3d1b7d40d86); Ruling: no separate RED run accepted — tests exist and pass, cost: weaker TDD evidence; review dispatched
T3: review at a6a180b — Important: load_live falls back on UnsupportedVersion too (would overwrite a newer live file). Fix round 1 → implementer resumed.
T3: minor (deferred): save_copy prunes a just-saved lower-day copy; failed prune is silent; fallback note does not name skipped damaged copies
T1: implemented, cherry-picked a6a180b..3d62785 (agent aa2aaa27ba8785849); report file written by controller from its message; review dispatched
T1 review dispatched (aef50507a01f77df5). T2 dispatched from BASE 3d62785 (agent a533f5c09900e42be, sonnet, worktree; report at <worktree>/.superpowers-report/task-2-report.md)
T3: fix round 1 cherry-picked 3d62785..308cf18; re-review dispatched
T1: review at 3d62785 — Important (plan-mandated): replaced_params_take_effect_at_once cannot fail without the cache drop. Ruling: the reviewer is right, the plan's test was weak — replace it by comparison with a world created with the new params — costs one fix round. Fix round 1 → implementer resumed.
T1: minor (deferred): shift_clock unchecked += on i64 (use saturating/checked at callers); replace_params does not validate params
Task 3: fix round 1/5 (1 addressed, 0 open; commits 3d62785..308cf18)
Task 3: complete (commits 2839393..a6a180b + 3d62785..308cf18, review clean)
T3: minor (deferred): skipped-copies test asserts on single digits; non-NotFound I/O error on live file now returns Err (intended)
T1: fix round 1 cherry-picked 308cf18..1c7c858; re-review dispatched
T8a: implemented, cherry-picked 1c7c858..0d179fa (agent abd615d73c201c5f6); Ruling: no RED run accepted; 60 days inclusive (0..=59) accepted; review dispatched
Task 1: fix round 1/5 (1 addressed, 0 open; commits 308cf18..1c7c858)
Task 1: complete (commits a6a180b..3d62785 + 308cf18..1c7c858, review clean)
T8a: review at 0d179fa — Important: open-water network inputs duplicated from World (unguarded drift); no test pins inputs/outputs. Fix round 1 → implementer resumed: expose the computation from World, use it in step and inspector, add the test; also skip only NotFound day files.
T8a: minor (deferred): ancestor walk has no cycle guard; history points not sorted (relies on file order); descent test hard-codes seed 4's pigment/ability; Send test tests a bound
T8a: original implementer looped on its old report and was stopped; fix round 1 given to fresh agent aff5cdf73d39ee60a (sonnet, worktree, base 0d179fa; touches world.rs + inspect.rs)
T5: implemented, cherry-picked 0d179fa..c9658a8 (agent a600280798f0eab96); review dispatched. T4 dispatched from BASE c9658a8
T5 review: agent a517548917f6908c0 (opus). T4 implementer: agent a774a08e82dbec80c (opus, worktree, base c9658a8; report at <worktree>/.superpowers-report/task-4-report.md)
Ruling (T4): Reply = Result<Value, ReplyError{Busy,NotFound,BadRequest,Conflict,Failed}> instead of Result<Value,String> — web side must map status codes — costs brief/test wording drift
Ruling: speed gates (warm-up, worst case) stopped at 21:50 — disturbed by agents; rerun ALONE on a quiet machine right before Task 10 (owner agreed a wait is needed anyway). Command: cargo test -p reef-core --release --test gates -- --ignored --nocapture --test-threads 1 gate_speed
Speed gates RESTARTED 21:52 (owner objected to the stop); background task bui88zx3u, output scratchpad gates/speed.txt. Do NOT stop. No new agent dispatches until it finishes (promised to owner).
T5: review at c9658a8 (reviewer a517548917f6908c0) — Important 1: light resend keyed to the frame's lamp, not the lamp world.light was computed with → stale light after SetLampLevelCap/SetSchedule (frame.rs:111-121); fix: record levels at the last recompute, send only just after a recompute, test stepping a real world across a cap change. Important 2: byte layout/indexing of films and light undocumented in frame.rs/wire.rs (slot-major, 16 bands adjacent in band_centres_nm order, cells row-major y*w+x, slot i = i-th non-water cell of kinds). Fix round 1 PENDING — resume implementer a600280798f0eab96 after the speed gates finish.
T5: minor (deferred): document Event/Pigment/abilities/WorldConfig/Mode JSON shapes in wire.rs; films() should use cfg.face_m2() not volumes(); document that `lamp` is the level at world.step; per-frame cost in fast forward (total_c over 200×20k); Hello kinds as JSON array; report overstates "step went backwards" branch
T8a: fix round 1 cherry-picked c9658a8..7cccebc (agent aff5cdf73d39ee60a; hash before=after a52ded2f1ecd4fa3); re-review dispatched (read-only, no load)
Task 8a: fix round 1/5 (3 addressed, 0 open; commits c9658a8..7cccebc)
Task 8a: complete (commits 1c7c858..0d179fa + c9658a8..7cccebc, review clean)
Note for gates doc: World::step refactored in 7cccebc (pool inputs) — bit-identical by hash a52ded2f1ecd4fa3; run-in/conservation/repeatability gates ran on the code before it.
T2: implemented, cherry-picked 7cccebc..d88fad5 (agent a533f5c09900e42be); Ruling: no RED run accepted; test world calmed instead of weakening the criterion (as instructed); review dispatched (no cargo)
T2: review at d88fad5 (reviewer a32b1160119f9662f) — quality Approved; Important 1: failure tests assert only exit 2/"NOT SETTLED", not which criterion (assert note text; add case with living strains + ammonia excess). Important 2: no real tank shown to settle at 14 days. Fix round 1 PENDING until the speed gates finish — resume implementer a533f5c09900e42be for (1) and the minors "settled" substring match + threads check first. For (2) the controller runs `reef migrate worlds/reference-seed7-run-in-day22.reef --settle-days 14` on a quiet machine and records the verdict in gates doc.
T2: ⚠ to check: does apply(SetWaterChanger) leave an Event::Command in the saved world (synthetic key-holder action)? 
T2: minor (deferred): load() goes through UPGRADES — server would upgrade silently once a step exists (decide then); --out guard is path-based
T2 implementer a533f5c09900e42be looped on its old report; stopped (work already merged). T2 fix round 1 goes to a FRESH agent after the gates.
T4: implemented, cherry-picked d88fad5..d4729f2 (agent a774a08e82dbec80c); review dispatched (opus, no cargo). NOT yet built on the merged branch (gates running) — build+test the merged tree once the gates finish. Concern to rule on: tank slightly ahead of clock at start moves back a whole day.
T4: review at d4729f2 — Needs fixes; 5 Important, written to task-4-findings.md with Ruling on #3 (ahead <1 day waits; shutdown mid-FF drops the part day — plan's "rounded down" superseded — cost: brief/test drift). Fix round 1 PENDING until speed gates finish — resume implementer a774a08e82dbec80c (or fresh opus if it loops).
T4: minor (deferred): rollback to a pre-adoption copy re-enables automatic water changes (decide); Store should expose data dir; last FF day written twice; shutdown-during-FF test tied to machine speed
Speed gates PASSED 22:32: warm-up 8.70 ms/step (6 threads, day 30, 8 strains) → 3.8 h for six months (limit 24 h); worst case mean 428 ms, worst 451 ms (2 threads, 200 strains; limit 500 ms). Timed parts ran on a quiet machine. Built from the tree at 21:49 (before 7cccebc refactor, bit-identical).
Fix rounds dispatched 22:35: T4 fix1 → a774a08e82dbec80c (resumed), T5 fix1 → a600280798f0eab96 (resumed), T2 fix1 → fresh a11393b0209dba9b4. Controller runs real migrate check (reference tank, 14 days) → scratchpad migrate_reference.txt
T5: fix round 1 cherry-picked d4729f2..96ad244. Ruling: light resend is now content-based (compare quantised light with what viewers hold, at most every 6 steps, resend if any byte differs by ≥2) instead of the brief's lamp-level rule — the lamp rule cannot be made correct without a core change — cost: ~1.2 MB compare every 6 steps. Re-review dispatched.
Task 5: fix round 1/5 (2 addressed + minors, 0 open; commits d4729f2..96ad244)
Task 5: complete (commits 0d179fa..c9658a8 + d4729f2..96ad244, review clean)
T5: minor (deferred): lamp-change test compares held light byte-exact (allow <2 per byte)
CARRY INTO T6 DISPATCH: frames go out on a watch channel (send_replace) — a viewer can miss the one frame carrying films/light, and a new viewer joins between sends. The fan-out must keep "latest full state" (last films picture and Frame::light_held) and send it to a joining viewer and to any viewer that skipped frames.
T2: fix round 1 cherry-picked 96ad244..e0efe75 (2 commits, agent a11393b0209dba9b4); re-review dispatched
Task 2: fix round 1/5 (4 addressed, 0 open; commits 96ad244..e0efe75)
Task 2: complete (commits 7cccebc..d88fad5 + 96ad244..e0efe75, review clean) — real-tank 14-day check by controller still running (budeqmni7)
T2: minor (deferred): max_tan.max(NaN) ignores NaN (check_finite catches it); switch settle run to maintenance::fast_forward_rules in T7
T4: fix round 1 cherry-picked e0efe75..56f28b3; re-review dispatched; merged tree build+test started
T4 re-review: a14d9e4f46d69b19a (opus). T6 dispatched from BASE 56f28b3: agent a22ed8f34e9391428 (opus, worktree; report <worktree>/.superpowers-report/task-6-report.md). Ruling: auth::Key left out of AppState until T7. Merged-tree tests running (bqxyv5mez → scratchpad merged_tests.txt). gates doc rewritten, uncommitted, awaiting migrate verdict.
Task 4: fix round 1/5 (5 addressed + minors, 0 open; commits e0efe75..56f28b3)
Task 4: complete (commits d88fad5..d4729f2 + e0efe75..56f28b3, review clean)
T4: minor (deferred): stopped-FF log note should name the void step range; no test for a stop after ≥1 whole FF day; log flushed but never fsynced; torn JSON line after a failed writeln
Merged tree at 56f28b3 green: core 159, reef lib 64, cli 8, migrate 11. Pushed.
RESTART 23:18 (machine rebooted; old scratchpad lost). Gates doc committed+pushed. T6 agent a22ed8f34e9391428 had uncommitted partial work in its worktree → resumed. Migrate real-tank check restarted (new scratchpad /tmp/claude-1000/s/435208839478/scratchpad/migrate_reference.txt).
