# Instructions for agents working on reef-rs

## Tests

- The full normal test suite (`cargo test -p reef-core --release` and `cargo test -p reef --release`
  together) must not take longer than 8 minutes on the machine in use. If a change pushes it over,
  the change is not finished: make the tests smaller, do not accept the longer time.
- Normal tests are unit tests: single functions with fixed inputs and expected outputs, on tiny
  worlds, a few steps at most.
- No normal test runs a whole tank day (8,640 steps) or more, and none starts the `reef` binary to
  simulate more than a few steps. `reef migrate` is called through the binary in one normal test only.
- Tank simulations over several days (run-in, maturing, dose tests, gates, experiments, the long
  `#[ignore]`d tests) are never part of the normal suite. They are run on demand only, at the end of
  a development plan, when that plan changed the simulation and the run is needed. They are not run
  per task, and not for work that leaves the simulation untouched (server, browser view, documents).
- Always build and test in release.
