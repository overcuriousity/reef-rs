### Task 23: The documents follow; the whole is checked; push

**Files:**
- Modify: master spec (sections 5, 6.3, 6.5, 7, 10 and the stage 2 list: the current once per aquarium in 8 slabs, plumes, xenia, frags, the night, the picture), `docs/gates-stage2.md`, `docs/deploy.md`, `README.md`, a new `docs/handoff-2026-12-07.md`

- [ ] **Step 1: Bring the documents into line** with what was built; nothing in them may describe the flat field, the block picture or "night is dark" as current.
- [ ] **Step 2: Run both normal suites, timed**: `time (cargo test -p reef-core --release && cargo test -p reef --release)`; under 8 minutes. `cargo clippy --release --all-targets` clean as on `master`.
- [ ] **Step 3: Whole-branch review** (a fresh reviewer on the diff against `master`, with the design and this plan's Review Focus); fix what it finds.
- [ ] **Step 4: Push** the branch, open a pull request to `master`, merge it when the review's findings are closed.

