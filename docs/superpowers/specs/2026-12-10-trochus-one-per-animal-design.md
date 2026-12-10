# One simulated and rendered Trochus per real snail

## Context

Trochus is the last animal species whose simulated animal represents more than one real animal: `crates/reef-core/animals/trochus/species.toml` currently sets `represents = 3`. One rendered snail therefore stands for three simulated real snails, and its stored body carbon, reserve, grazing, clearance, and reproduction are aggregated. The owner wants one rendered and simulated snail to mean one real snail, with metabolism adjusted accordingly. Existing saved representatives must be split into three so their real population and matter are preserved.

## Species and metabolism

Set Trochus `represents` to 1 and update its source note and species sheet. Keep all sourced per-head numbers in the species file unchanged.

`AnimalDef::from_toml` already passes the file's per-head body through `AnimalBody::per_representative`. At `represents = 1`, a newly loaded Trochus definition therefore has, per simulated snail:

- structural adult carbon `c_adult = 2.0e-3 mol C`, rather than `6.0e-3`;
- egg carbon `c_egg = 7.2e-9 mol C`, rather than `2.16e-8`;
- maximum film grazing `graze_rate = 2.8e-9 mol C/s`, rather than `8.4e-9`;
- clearance `clearance = 1.0e-12 m³/s`, rather than `3.0e-12`.

Reserve capacity follows structural carbon through the unchanged `reserve_max` share. Oxygen demand follows the smaller structure plus reserve through the existing body step; `resp_25 = 0.027 mol O₂ per mol C per day at 25 °C`, `q10`, assimilation, stress thresholds, speeds, and other per-carbon or per-head behavioural values do not change. One female now produces one former representative's share of a brood, while the three split females together preserve the former brood capacity. Larval carbon per real egg remains unchanged.

The shop's existing stocking formula now suggests three times as many simulated snails as before, 15 rather than 5 in the default tank. Update the `max_foragers` source explanation so it no longer describes 200 simulated snails as 600 real snails; the cap itself remains 200.

## Save migration

Raise the world save format from 20 to 21 and add a format-20 reader whose only semantic upgrade is the Trochus representation change. Older supported formats continue through the existing migration chain and then this upgrade.

For each Trochus forager in an old tank:

- retain one individual with its original ID and add two clones with fresh, unique IDs from `Animals::next_id`;
- put all three at the original valid coordinates and layer, retaining the surface, glass, and face flags;
- divide structural carbon and reserve by three;
- preserve stage, age, time since meal, brood timer, harm, heading, scent signature, dials, rule state, blocked state, and sex.

This preserves total Trochus structure, reserve, real population, and potential grazing while making every stored animal match the new one-head body definition. No placement search is required; normal movement can separate the clones after loading. Migration may temporarily exceed the purchase cap because it must not delete existing animals.

Do not change non-Trochus animals, eggs, sperm, larvae, or historical event records. Cohort counts already count real animals and `c_each` already stores carbon per real egg or larva. Any old partially settled cohort is handled by the existing settlement logic under `represents = 1`, producing one young forager per settled larva without changing matter.

Record the representation and migration change in `docs/params-changelog.md` and the new format in the save documentation.

## Tests and verification

Use the existing test suites and release mode required by the project.

- Species loading tests assert `represents = 1` and the unscaled per-head body values, including carbon, grazing, and clearance.
- A save-migration test starts with a format-20 tank containing a Trochus and checks three one-head individuals, unique IDs, preserved properties, exact carbon and reserve conservation, and unchanged non-Trochus state.
- Existing world tests update real-head death counts and settlement expectations: one death is one real snail, and six settled larvae become six young snails.
- Wire, inspector, shop, and client fixtures update `represents` and stocking suggestions to the new values.
- Run `cargo test -p reef-core --release`, `cargo test -p reef --release`, and the project's existing client test command. Do not run a multi-day tank simulation for this focused change.
