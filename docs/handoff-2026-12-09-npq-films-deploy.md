# Handoff, 2026-12-09: heat dissipation of excess light, the films' phosphate, then deploy

For the next agent. Read `CLAUDE.md` first, then `docs/roadmap.md` (sections 1 and 2), then this
file, then pull request #24 (branch `coral-light`). Build and test in release only; anything that
simulates tank days is an `#[ignore]`d probe, run on demand, once.

## Where things stand

Production runs master 9fe7081 (save format 11), deployed 2026-12-08 23:58 with the live tank
migrated (backup `/var/backups/reef-2026-12-08-2358`, script `~/deploy-run/deploy-f11.sh`).

Pull request #24, branch `coral-light`, not merged, not deployed:

- **Photoacclimation** (body rule 4b, save format 12): each coral cell carries its symbionts'
  `pigment` share. While lit, d ln(pigment)/dt = (`coral.excess_set` − unused share of absorbed
  photons) / `coral.acclim_days`, between `coral.pigment_min` and 1. Values 0.1, 1.5 days of
  light, 0.23, each with its source in `default.toml`. The pigment scales the symbionts'
  absorption and the page's `sym` byte (adapted corals show less brown).
- **Coral nutrient uptake** `reach · c` (was `reach · c · c/(c+k)`, which counted the uptake
  limit twice). `k_tan`, `k_no3`, `k_po4` of both species are unused and say so.
- Probes: `coral_probe` (now prints cells, live tips, stalks, mean pigment and the water's
  phosphate, ammonia, nitrate; `PO4_REACH=species:value` overrides one species' `po4_reach`),
  `p_budget` (where the tank's phosphorus sits each day), `xenia_why` (each soft colony's tissue
  against its stalks and what `soft::reshape` would do now).
- The changelog entry is in `docs/params-changelog.md` (2026-12-09).

The check (copy of the live tank at day 72, `sudo cp /var/lib/reef/world.reef ~/tank.reef`, fed
0.18 g/day, lamp 1000, 20 days; output kept in `~/coral-run/light-1000.txt`):

| | before PR #24 (10 days) | day 10 | day 20 |
|---|---|---|---|
| Pocillopora host | +1.3 % | +3.4 % | +21 % |
| Pocillopora cells | +3.8 % | +3.8 % | +7.7 % |
| Pocillopora symbionts per host C | 0.162 → 0.105 | 0.168 | 0.164 |
| Pocillopora patches ≥ `bleach_at` | 42 % | 20 % | 22 % |
| Pocillopora mean pigment | 1 | 0.30 | 0.29 |
| xenia host | +0.4 % | +0.1 % | +0.4 % |
| xenia symbionts per host C | 0.064 → 0.014 | 0.036 | 0.038 |
| xenia patches ≥ `bleach_at` | 64 % | 35 % | 35 % |
| open-water phosphate, µmol/L | — | 0.004 | 0.005–0.05 |

## The owner's decisions (2026-12-09)

### 1. Implement heat dissipation of excess light (non-photochemical quenching): yes

The owner: "sounds like a no brainer". Today every absorbed photon that fixation does not use
raises the stress (`ros_k · unused`, body rule 4). Real symbionts dissipate much of the excess as
heat within minutes (non-photochemical quenching, the xanthophyll cycle) and only the rest does
harm. Without it about 20 % of Pocillopora's patches, the brightest tips, stay above `bleach_at`
even at the least pigment.

Suggested form (check it against the sources before building): the harmful share is
`max(0, unused − npq_max)` (or a saturating share of `unused`), with a new coral parameter
`npq_max` from a measured share of absorbed light dissipated at saturation. Keep the pigment rule
(4b) on the full `unused`: excitation pressure drives acclimation whether or not the excess is
quenched. Look also at the `(1 − stress)` factor on the symbionts' capacity (rule 3): with it a
stressed patch uses fewer photons, which raises `unused` and the stress again; decide whether
quenching breaks that loop or whether the loop itself needs a look. Sources to read (none opened
yet): Gorbunov et al. 2001 (Limnol. Oceanogr. 46:75, photosynthesis and photoprotection in
corals), Hoogenboom et al. 2006 (`https://researchonline.jcu.edu.au/1517/1/Hoogenboom_et_al_2006.pdf`,
was reachable), Warner & Berry-Lowe 2006, Brown et al. 1999 (xanthophylls in corals). Add
`npq_max` to `params.coral`: format 12 is not on master yet, so put it into format 12 itself
(extend `save/v11.rs`'s upgrade, no format 13).

Success, from the roadmap: at lamp 1000, fed, patches at or above `bleach_at` stay well under 5 %
and do not rise; symbionts per host carbon level off; host carbon and skeleton end higher than at
lamp 500. Run the fed check at 500, 1000 and 1500 (30 days each if time allows; at least 20 at
1000). Feed the corals in every coral run (`FEED=0.18`).

### 2. The films' phosphate: look at it

The owner is undecided whether xenia's starvation waits for the grazers of stage 3, but wants it
checked whether the films take up too much phosphate.

What is known: on the day-72 copy (format 10, fed, lamp 1000) the open water lost 1.4e-4 mol P in
one day and the microbes gained 1.45e-4 mol (one strain alone 1.1e-4 mol, +11 % in a day); the
corals gained nothing. The microbes hold 2.7e-3 mol P against 7e-5 mol in the open water. Even
with PR #24's linear coral uptake the open water stays at 0.004–0.05 µmol/L and xenia, which
catches little food, builds no tissue (it only replaces symbionts). Xenia's `po4_reach` is not the
lever: at 10 and at 30 nothing changed, because there is no phosphate left to reach.

Questions to answer, with sources:
- Is the films' phosphate uptake per area (or per biomass) within measured rates for benthic
  diatom and algal turf films? `p_budget` gives the model's side.
- The microbes' biomass has a fixed composition (`inventory::biomass_elements`, Redfield-like).
  Real algae store phosphate when it is plentiful and grow on with C:P far above Redfield when it
  is scarce. Is a fixed P quota making the films hoard phosphate (they keep growing in carbon only
  as far as P allows, and P is never released by a P-starved film)? This is a candidate missing
  piece, not a finding.
- Which strain is strain 2 in the live tank (ability, pigment), and why does it grow 11 % a day
  on day 72?

The owner's question about water changes, answered: yes, in the model the operator's water
changes add phosphate. The automatic changer replaces 10 % of the open water every 7 days with
fresh saltwater at `start.water_po4` = 0.5 µmol/L ("a typical salt mix", an assumption), about
2.3e-5 mol P per change in the 455 L reference tank. The food brings about 5.8e-5 mol P a day
(0.18 g × 0.32 mmol/g), so water changes add about 6 % of the phosphate. In real tanks most
synthetic salt mixes are made close to zero phosphate, so a water change usually dilutes it;
whether 0.5 µmol/L is right for a salt mix is worth a source while you are at it.

### 3. Deploy after 1 is done

The owner: "deploy after this handoff was implemented by another agent". Merge PR #24 with
item 1 (and item 2 if it changes the model), then deploy master. Format 12 needs the live tank
migrated: follow `~/deploy-run/deploy-f11.sh` (stop, back up `/var/lib/reef` and the binary,
`reef migrate --settle-days 0`, exit 2 is expected, install, `check-data`, start, check the
public page; automatic rollback). Run it as root with `systemd-run --wait` so an SSH drop cannot
kill it. Dry-run the migration on a copy first. The owner said earlier not to run the normal
suites before a deploy unless asked. The corals start at full pigment after the migration and
acclimate over about a week.

## The hatches (roadmap section 2)

Running when this was written, from a worktree pinned at e201790 (PR #24 before item 1):
`~/reef-hatch-e201790`, user unit `reef-hatch` (`~/hatch-run/launch.sh`), log
`~/hatch-run/hatch.log`, output `~/reef-hatch-e201790/closing-run/`.

- Reference tank: `reef new --seed 7` run in for 30 days unfed (`reef run` cannot ghost-feed a
  tank without corals): `~/hatch-run/ref-seed7-day30.reef`.
- Water: level after 15 tank days (nitrate 2.0 → 2.2 µmol/L, phosphate 0.084 → 0.090 µmol/L).
- Xenia: done, 50 generations in 4 h 6 min. Best tissue 2.8075e-2 → 2.8370e-2 mol C (+1 %);
  pulsing 0.22 throughout; stock extension 0.97. Selection barely moved: the frags hardly grow in
  10 days, so the score hardly separates the networks (likely the phosphorus again).
- Pocillopora: started 06:58 CET, about 8 minutes a generation, due around 13:40 CET.

Item 1 changes the corals' model, so these stocks are bred on a model that will not be shipped.
Recommendation: keep this hatch as a measurement (it shows whether selection works at all under
the new rules), and hatch again from a worktree pinned at the commit that holds item 1 before any
stock goes into `crates/reef-core/species/<name>/stock.bin`. Then follow the roadmap's section 2
(logs into `docs/hatch/<name>/`, stock against naive in the tank).

## Loose ends

- `forming_the_longest_tank_takes_under_half_a_second` (client tests) fails when the machine is
  busy; it passes alone.
- Worktree `~/reef-coral` (branch `coral-growth`, old master f1369f5) holds uncommitted
  diagnostic prints (`DIAG_COLONY`, `DIAG_LINEAR` in `body.rs`): never commit them; the probes
  worth keeping are on `coral-light`.
- Stage 3 (branch `stage3`) must take format 13 when it rebases (format 12 is photoacclimation).
- This server has 2 cores: a build, a probe and a hatch at once slow each other down.
