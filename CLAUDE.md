# Instructions for agents working on reef-rs

## Tests

- The full normal test suite (`cargo test -p reef-core --release` and `cargo test -p reef --release`
  together) must not take longer than 8 minutes on the machine in use. If a change pushes it over,
  the change is not finished: make the tests smaller, do not accept the longer time.
- Normal tests are unit tests: single functions with fixed inputs and expected outputs, on tiny
  worlds, a few steps at most.
- No normal test runs a whole tank day (8,640 steps) or more, and none starts the `reef` binary to
  simulate more than a few steps. `reef migrate` is called through the binary in one normal test only.
- Tank simulations over several days (run-in, maturing, dose tests, gates, experiments, tank
  migration with settling, the long `#[ignore]`d tests) are never part of the normal suite. They are
  run on demand only, once, after a stage is fully implemented, and only where needed. They are not
  run per task or per plan while the stage is still being built.
- Exception for stage 3 (decided by the owner, 2026-12-07): each completed patch of stage 3
  (`docs/superpowers/specs/2026-12-07-stage3-cast-design.md`, section 3) gets one on-demand
  multi-day side-world check, run once when the patch is complete. It is not part of the normal
  suite and is not run per task.
- Always build and test in release.

## Hardware

- The owner can provide a GPU if neural network training is ever needed. Ask before assuming one is
  available; nothing in the code uses one today.
