# The full hatch of both coral species (for the agent running it)

The hatch is run on the branch `stage2-hatch`, rebased on `stage2-completion-design`. It is not part
of stage 2: its stocks are adopted after stage 2 is complete.

A first full hatch was run on 2026-12-06 (`docs/gates-stage2.md` on `stage2-hatch`, "The full hatch at
the completion of stage 2"). It ran clean and its scores rose, but the hatched Pocillopora laid
down no skeleton in the tank. **The owner had that hatch's stocks built in all the same on
2026-12-07** (asked which stocks go into v0.2.0, with this fault named: "Integrate the first hatch's
stocks"), by merging `stage2-hatch` into `stage2-completion-design`; that branch is no longer needed.
A hatch with what follows has not been run. What was wrong and what changed on 2026-12-07
(`docs/params-changelog.md`, the entry of that day; master spec sections 6.5 and 8):

- **The score counts growth** (the owner's ruling): tissue plus reserve plus the skeleton laid down
  since the frag was set, one carbon per calcium carbonate. The hatch log's generation lines carry
  `skeleton_gained` (mol CaCO3 of the generation's best frag); read it: it must not fall to nothing.
- **A colony asks for the oxygen it can burn in a step and no more.** Before, two 5 cm xenia frags
  asked for more oxygen than the tank's share, every colony's burning was cut to 85 %, and a
  Pocillopora with its polyps fully out had none left for its skeleton.
- **The water is that of a tank that is not filling up.** The feeding share is 0.02 of the corals'
  tissue carbon a day again (it was 0.3; `--feed-share` is no longer passed), and the script runs the
  water's tank until nitrate and phosphate no longer rise. `reef hatch --water-log` refuses a log
  whose last day still rose (`--rising-water` overrides that; do not use it for a stock).
- **The food follows the tank's day.** With `--water-log`, the side world's particles and drifting
  cells take the course of the log's last full day in parts of ten minutes (the noon pulse); every
  other field is held at that day's mean. Before, the day's mean was there at all hours, and feeding
  at night paid five times better in the hatchery than in the tank.
- **The place is the checks' place.** `reef hatch --water` and `tools/place-frags` find it by one rule
  (`coral::place::check_place`), in the tank without its corals. The hatch log's `tank_flow_m_s` must
  now equal the flow `place-frags` prints for the first frag of the species.

## What to do

1. Read `CLAUDE.md`. Build and test in release only.
2. Run both normal suites once; they must pass before the hatch starts:
   `cargo test -p reef-core --release && cargo test -p reef --release`.
3. Start the hatch so that it survives the end of your turn, and note the time:
   `setsid nohup tools/closing/hatch.sh > closing-run.log 2>&1 &`
   It first keeps the reference tank with four frags, fed by the tank's own rule, for 10 tank days and
   then on, 5 days at a time, until the water is level (it prints the nitrate and phosphate of the
   last two days each time, and stops with `THE WATER IS STILL FILLING UP` after 40 days: report
   that, do not work round it). Then it hatches `pulsing_xenia` and `pocillopora_damicornis` one after
   the other (50 generations, 32 networks, 10 days). It prints `WATER DONE`, `HATCH DONE <species>`
   and `ALL DONE`. Started again, it skips what is finished and takes a stopped hatch up
   (`reef hatch --resume`; the result is that of a run never stopped). Do not start it twice at once
   (`pgrep -a reef`).
4. When `ALL DONE` is printed, for each species:
   - copy `closing-run/hatch-<species>/stock.bin` to `crates/reef-core/species/<species>/stock.bin`;
   - copy `closing-run/hatch-<species>/hatch-log.jsonl` to `docs/hatch/<species>/hatch-log.jsonl`
     (keep the older `hatch-log-seeded-short*.jsonl` files).
5. Run both normal suites again. Tests that pin a world's hash or a stock's behaviour may fail because
   the stock changed: re-pin those constants, and nothing else, and say which. Any other failure is a
   fault: stop and report it, do not work round it.
6. Compare the new stock with a naive frag of each species in the tank: place them with `place-frags`,
   run 10 tank days with `--log` (no `--feed-share`), and read the log with
   `python3 tools/coral_readout.py <log>`. **`place-frags` takes a stock from the tank file, not from
   the program.** `closing-run/base.reef` was made before the hatch and holds the stocks of before:
   carry the tank over again with the program that holds the new stocks
   (`reef migrate worlds/reference-seed7-stage2b.reef --out base-newstock.reef --settle-days 0`)
   and place the frags in that file. Swap the places in a second run (`0:naive 1:naive 0:stock0
   1:stock0`), so that the table separates the network from the place.
7. Record it in `docs/gates-stage2.md`: the commands, the wall time and thread count, each species'
   score and `skeleton_gained` of the first and the last generation, the days the water took to be
   level with its nitrate and phosphate, and the table of step 6 with the skeleton laid down by each
   Pocillopora frag. Plain full sentences, in the style of that file.
8. Commit on `stage2-hatch` (stocks, logs, the document, re-pinned constants) and push the branch. Do
   not merge it and do not touch `stage2-completion-design` or `master`.

## What not to do

- No 100-day check, no release, no deployment.
- No change to a parameter or to the simulation's code. If the hatch shows a fault (a species whose
  score does not rise, a Pocillopora whose `skeleton_gained` is nothing, corals that all die, a
  crash), stop and report what you saw with the log lines.
- A stopped run is taken up with the same command; it is not started from nothing.

## Not yet run

The script's water loop (several `reef run --log` into one directory, the level check) and a hatch
with the food following the day have been run in unit tests only, on tiny logs and a few steps. The
first full run is the test of them: if `reef hatch` refuses the log (a step logged twice, or water
still rising), report it.

## Seen in the first hatch and not traced

- Xenia's stock left pulsing (seeded 0.063, stock 0.020 lit and 0.011 dark), and the naive network
  scored above the seeded one in the first generation.
- Both xenia frags lose 1.2 to 1.4 mmol C of reserve a day in the tank. This is not the oxygen fault:
  a xenia's own demand was mostly the room it asked for, so its upkeep was always paid, and the new
  rule changes nothing for it (one day of the corals alone from the same tank: the tank's burning
  goes from 7.61 to 7.65 mmol C, all of it the Pocillopora's skeleton). A 5 cm xenia frag is set with
  0.012 to 0.022 symbionts per host carbon against Pocillopora's 0.07: its stalk is tissue throughout,
  so its upkeep goes with its volume and its fixing with its surface. Whether a 5 cm frag can pay for
  itself at all in this light is the question to put to the owner; no parameter was changed for it.
