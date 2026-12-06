# The full hatch for the completion of stage 2 (for the agent running it)

This branch, `stage2-hatch`, is cut from the commit at which the simulation is final for the hatchery
(the settled parameters, the three-dimensional current, the xenia overhaul, the 5 cm frags, the
phosphate reach, format 8; the hatchery computes no plumes). The page and its picture are still being
built on `stage2-completion-design`; nothing of that changes what a hatch gives. The run-in gate with
the dose test passed at this commit on 2026-12-06 (run in on day 11.5; ammonia 2.17 µmol/L 24 h after
the dose, nitrite 0.79 µmol/L after 36 h, 8 strains alive).

## What to do

1. Read `CLAUDE.md`. Build and test in release only.
2. Run both normal suites once; they must pass before the hatch starts:
   `cargo test -p reef-core --release && cargo test -p reef --release` (about one minute).
3. Start the hatch so that it survives the end of your turn, and note the time:
   `setsid nohup tools/closing/hatch.sh > closing-run.log 2>&1 &`
   It first keeps the reference tank with four frags for 10 tank days (about 20 minutes on 12 threads),
   then hatches `pulsing_xenia` and `pocillopora_damicornis` one after the other (50 generations, 32
   networks, 10 days; about 1.1 hours a species on 12 threads when last measured, before the xenia
   overhaul). It prints `WATER DONE`, `HATCH DONE <species>` and `ALL DONE`. Started again, it skips
   what is finished and takes a stopped hatch up (`reef hatch --resume`; the result is that of a run
   never stopped). Do not start it twice at once (`pgrep -a reef`).
4. When `ALL DONE` is printed, for each species:
   - copy `closing-run/hatch-<species>/stock.bin` to `crates/reef-core/species/<species>/stock.bin`;
   - copy `closing-run/hatch-<species>/hatch-log.jsonl` to `docs/hatch/<species>/hatch-log.jsonl`
     (keep the older `hatch-log-seeded-short*.jsonl` files).
5. Run both normal suites again. Tests that pin a world's hash or a stock's behaviour may fail because
   the stock changed: re-pin those constants, and nothing else, and say which. Any other failure is a
   fault: stop and report it, do not work round it.
6. Read the stocks' behaviour as `docs/handoff-2026-12-06-desktop.md` does (its "Commands" section and
   the table of polyps out, pulsing and score): place the new stock and a naive frag of each species
   in `closing-run/base.reef` with `place-frags`, run 10 tank days with `--feed-share 0.3 --log`, and
   read the log with `python3 tools/coral_readout.py <log>`.
7. Add a section "The full hatch at the completion of stage 2" to `docs/gates-stage2.md`: the commands,
   the wall time and thread count, each species' score of the first and the last generation, and the
   table of step 6. Plain full sentences, in the style of that file.
8. Commit on `stage2-hatch` (stocks, logs, the document, re-pinned constants) and push the branch. Do
   not merge it and do not touch `stage2-completion-design` or `master`: the branch is merged there by
   whoever finishes stage 2.

## What not to do

- No 100-day check, no release, no deployment: those come after the page is finished and merged.
- No change to a parameter or to the simulation's code. If the hatch shows a fault (a species whose
  score does not rise, corals that all die, a crash), stop and report what you saw with the log lines.
- A stopped run is taken up with the same command; it is not started from nothing.
