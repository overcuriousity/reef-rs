# Server loose ends: report

Three loose ends on the server side, found while stage 2 was completed. Worktree branch
`worktree-agent-acc23276c5b7adc39`, based on 618c171.

## 1. The flaky keeper test

### What was found

The failure was reproduced: `cargo test -p reef --release --test keeper` failed 3 times in 60 runs,
always at `keeper.rs:67` ("the server answers"), twice in
`an_abandoned_run_in_leaves_no_tank_and_can_be_restored_into_its_run_in` and once in
`restoring_an_archive_entry_brings_that_tank_back`. The error was always on `GET /api/state` right
after a life-cycle operation (abandon, restore) had been answered:
`hyper::Error(IncompleteMessage)`: the connection was taken and then closed without an answer.

The cause is in the server, not in the test harness. `reef serve` runs in rounds on one listening
socket (`run_rounds` in `crates/reef/src/serve/mod.rs`). When a key holder's operation ends a round,
the loop answered the operation first and only then told the round's web server to stop. axum's
graceful shutdown reaches its accepting loop through a task of its own, and that loop does not prefer
the signal. A viewer that sent its next request at once on the answer could therefore be accepted by
the ending round; that round's shutdown then closed the connection before the request was read. A
browser would have met the same: a fetch right after "new aquarium", "import", "restore" or "abandon"
could fail.

It was none of the other suspects: the first request of a test cannot race the listening, because the
test binds the socket before the server starts (the kernel queues connections from `bind` + `listen`
on); the question limit answers 429 rather than dropping; a run-in step does not hold up the web side;
and every in-process test server is on a port of its own from port 0, so a stale process cannot take
its port.

### What was done

- `RoundListener` (in `serve/mod.rs`): a round's share of the listening socket, with a `closed`
  flag. Its `accept` looks at the flag first on every wake-up (`select!` with `biased`), so once the
  flag is set it takes no connection more, and connections wait on the socket for the next round
  (tokio's `accept` is cancel safe, so none is lost). `run_rounds` sets the flag before it answers an
  operation, in the round with a tank and in the round without one. axum gets the listener through
  `ListenerExt::tap_io(.., |_| {})`, which changes nothing but lets the handlers keep their
  `ConnectInfo<SocketAddr>` (axum implements that for `TapIo` of any listener, and the orphan rule
  forbids implementing it here).
- Server processes started by tests now die with their test also when the test process itself is
  killed (a timeout, an interrupted `cargo test`), where no `Drop` runs: `reef serve` in
  `tests/cli.rs` (`Server::start_with_env`, through `dies_with_its_test`) and in the ignored soak test
  of `tests/serve.rs` are started with `PR_SET_PDEATHSIG = SIGKILL` (Linux), plus a check that the
  parent is still there. `Server` in `cli.rs` already killed its process on drop, so a failing test
  left nothing behind before either; the soak test did not, and now does. `libc` is a new
  dev-dependency of `reef` (it was in `Cargo.lock` already, at the same version).

The stale processes found on this machine come from such a kill: five `reef serve --data data
--world a.reef` processes started about three hours before by the cli test process 274012 (their
working directories `/tmp/reef-cli-274012-serve-two-signals`, `-proxy`, `-command-kill`, `-ahead`,
`-taken`), now children of the session's subreaper. The test process was gone, so it had been killed
and had dropped nothing. I could not stop them myself (killing them was refused by the permission
system); they are still running (pids 274083, 274088, 274090, 274121, 274123) and can be stopped with
`kill 274083 274088 274090 274121 274123`. Other `reef serve` processes on the machine belong to
other agents' scratch work and were left alone.

### Tests

- `serve::tests::a_round_takes_connections_until_it_is_closed`,
  `serve::tests::a_connection_after_the_closing_waits_for_the_next_round` (unit tests of
  `RoundListener` on a shared socket).
- Before the fix: 3 failures in 60 runs of the keeper file. After the fix: 0 failures in 100 runs,
  and again 0 in 60 runs after the other changes of this task:

  ```
  for i in $(seq 1 100); do cargo test -p reef --release --test keeper > k2_$i.log 2>&1 || echo fail $i; done
  fails=0
  ```
- The clean-up on a killed test process: the cli test binary, run with filter `serve`, was killed with
  SIGKILL while 7 `reef serve` children of it were running; none was left afterwards.

## 2. The current sent again after every catch-up or fast forward

### What was found

True. `Sim::publish` (`serve/sim.rs`) passed no previous frame for the first frame on pace after a
catch-up or fast forward (`resumed`) and for frames that start over (`fresh`, after a rollback), and
`Frame::of` makes the current for every frame without a previous one. So the 466 kB of the reference
tank's current went to every viewer after every fast forward and every catch-up. The same happened
when the step went back (a stopped fast forward going back to its last whole day).

### What was done

- `Frame::anew(world, held, mode, events)` (`serve/frame.rs`): builds every picture anew, as without
  a previous frame, for viewers who hold `held`'s pictures. The current, which comes with the
  aquarium, is made and compared with the one viewers hold, and sent only if it differs; otherwise
  the frame holds the same allocation, so the fan-out (`Held::complete`) owes nothing either.
  `Frame::of` uses the same rule when the step went back.
- `Sim::publish` uses `Frame::anew(&world, &picture_base, ..)` for `fresh` and `resumed` frames.
- The current is still sent: with the first frame of every round (a new tank, an import, a restore:
  they build simulation and stream anew); to every viewer that connects (`Stream::join` sends the
  pictures last sent, the current among them); and whenever it is not the one viewers hold, as after
  a rollback to a tank whose current differs. The client keeps its current until a hello for another
  tank (`protocol.js`), so not resending an unchanged current after a step back is safe for it. The
  wire layout is unchanged.

### TDD evidence

RED (`cargo test -p reef --release --lib current`), before the change:

```
test serve::frame::tests::the_current_comes_with_the_first_frame_and_after_the_step_went_back_only_if_it_changed ... FAILED
test serve::sim::tests::frames_that_start_over_send_the_current_only_if_it_changed ... FAILED
panicked at crates/reef/src/serve/frame.rs:872:9: viewers hold this current already
panicked at crates/reef/src/serve/sim.rs:1910:9: the current was sent again after the fast forward
```

GREEN (`cargo test -p reef --release --lib serve::`): `215 passed; 0 failed; 6 ignored`.

Tests: `sim::tests::frames_that_start_over_send_the_current_only_if_it_changed` (new: after a fast
forward, after a fresh start with the same current, and a changed current that is sent);
`sim::tests::outside_live_pacing_pictures_wait_and_the_first_frame_on_pace_carries_them` (now also
asserts that the first frame on pace after a catch-up holds the current and does not send it);
`frame::tests::the_current_comes_with_the_first_frame_and_after_the_step_went_back_only_if_it_changed`
(renamed; a step back holds the same current, a changed one is sent);
`frame::tests::every_picture_but_an_unchanged_current_is_resent_when_the_step_goes_back` (renamed
from `every_picture_is_resent_when_the_step_goes_back`, whose expectation was the behaviour removed).

## 3. Format 7 upgraded and saved in format 8

### What was found

- `reef migrate` writes its output with `save::save`, so in format 8 at once; its table names the
  upgrade ("file format 7 upgraded to 8" and the upgrade's notes).
- `reef serve` does not load a format 7 file directly: `--world` and the live file go through
  `store::load_current`, which refuses an older format with a pointer to `reef migrate`. The only ways
  a format 7 file comes into a running server are an import in the browser and the restore of an
  archive entry of format 7; both carry it over through `migrate` (no settling) and `install` it,
  which saves it in format 8 before the tank runs a step. So the file was already upgraded on disk
  without a step.
- But the server's log did not say so: the import answered `carried_over_from: 7` to the browser
  only, and a restore of an older entry said nothing at all. Neither standard error nor the tank's
  log had a line.

### What was done

- `lifecycle::note_carried_over(dir, world, from)`: writes "file format 7 upgraded to 8" to standard
  error (`reef: ...`) and as a note row in the tank's log at its step, the same way `run_rounds`
  notes a fallback to a copy. Called by `keeper::apply` for an import of an older format and by
  `restore_archive` for an entry of an older format (after the entry's log has moved in, so the note
  is in the restored tank's log).

### TDD evidence

- `reef-core`: `save::tests::a_format_7_file_saved_again_is_format_8_and_loads_back_equal` (the
  fixture loaded, saved, the header says 8, it loads back as format 8 and byte-equal). It passed at
  once: that part was right already.
- RED (`cargo test -p reef --release --lib older_format`), before `note_carried_over`: the two new
  tests failed at their log assertions (the format assertions before them passed):

  ```
  test serve::keeper::tests::an_import_of_an_older_format_is_saved_in_the_current_one_and_noted ... FAILED
  test serve::lifecycle::tests::an_entry_of_an_older_format_is_restored_in_the_current_one_and_noted ... FAILED
  panicked at crates/reef/src/serve/lifecycle.rs:419:9: {}
  ```
- GREEN: `4 passed; 0 failed`.

## Full suites

```
cargo test -p reef-core --release   510 passed; 0 failed; 10 ignored
cargo test -p reef --release        lib 307 passed (6 ignored), cli 30, client 2 (4 ignored),
                                    experiment 8, keeper 10, migrate 1 (1 ignored), serve 46 (2 ignored),
                                    0 failed
```

Both together took 58 s of wall time here. No `#[ignore]`d test and no multi-day run was run.

## Files changed

- `crates/reef/src/serve/mod.rs`: `RoundListener`, the closing before an operation is answered, its
  two unit tests.
- `crates/reef/src/serve/frame.rs`: `Frame::anew`, the current's rule, two tests changed.
- `crates/reef/src/serve/sim.rs`: `publish` uses `Frame::anew`; one test extended, one new.
- `crates/reef/src/serve/lifecycle.rs`, `crates/reef/src/serve/keeper.rs`: `note_carried_over` and
  its calls; one test each.
- `crates/reef-core/src/save/mod.rs`: one test.
- `crates/reef/tests/cli.rs`, `crates/reef/tests/serve.rs`, `crates/reef/Cargo.toml`, `Cargo.lock`:
  test servers die with their test.

## Concerns

- A request that a client sends while an operation is being carried out (before its answer), and
  that the ending round has accepted but not yet read when it shuts down, can still be dropped. That
  is the usual race of a server that stops its connections, and it is not one a client can avoid by
  waiting for the answer; the case fixed here is the one after the answer.
- A kept-alive browser connection that is idle when the round ends is closed by the graceful
  shutdown, as before; browsers retry such a request on a new connection.
- The five stale `reef serve` processes listed above are still running; they need a `kill`.
- `cargo fmt --check` reports differences in files this task did not touch (coral, current, world,
  migrate and others); I left them alone.
