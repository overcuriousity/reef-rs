# A third coral: the plating Montipora, design

Date: 2026-12-12. Owner's request: a new coral that looks good, is realistic in a reef tank and
complements the ecosystem. The author chose; the owner said "go ahead".

## Choice

*Montipora capricornis*, the plating (leaf) Montipora, in orange, green and purple forms.

- **Looks:** thin plates that spiral out in tiers; colour from host pigments, which the model
  already has (`ColourForm`, `HostPigment`, fluorescence).
- **Realistic in a tank:** one of the most kept stony corals; hobby sources put it at moderate
  light (PAR about 150 to 250), browning in too little and paling in too much.
- **Complements the tank:** it takes lower light than Pocillopora, so it uses the shaded middle
  of the rock; a plate shades what lies under it in the light field and gives cover beneath; it
  catches copepods, and its relative *M. capitata* raises its feeding when bleached (Grottoli,
  Rodrigues & Palardy 2006, Nature 440:1186).

Rejected: zoanthids (*Zoanthus sociatus* is mainly autotrophic and ignored live zooplankton,
Helgoland 1974; it would compete with xenia for phosphate); sun coral (azooxanthellate, needs
target feeding, often dies in tanks); torch coral (little physiology data; its sweepers mostly
add aggression).

Caveat: peer-reviewed physiology of *M. capricornis* itself is thin. Numbers come from
congeners (mostly *M. capitata*) and are marked as such in the species file; what could not be
opened is an assumption, as the project's rule for species files says.

## Approaches to the plate's shape

1. **Reuse the stony tip growth with a pull to the level** (chosen). A new body plan
   `StonyPlating` grows by the same code as `StonyBranching` (`coral/skeleton.rs::grow`), with
   two new `Stony` numbers: `level_deg`, how far a tip turns per cell towards its plate's
   angle, and `plate_rise_deg`, how far above the horizontal a plate points. As built:
   - A tip within half `fork_half_angle_deg` of the vertical is a **stem**: it is not levelled
     and forks after one cell into a left and a right plate (`skeleton::fork_angles`).
   - Any other tip is a **plate** edge: it turns by at most `level_deg` a step towards
     ±(90° − `plate_rise_deg`) on its own side (`skeleton::level`). A plate's fork continues the
     plate and puts up a new vertical stem, so the colony builds tiers.
   - A plate steps one cell (two where one would round onto the same cell) and claims a
     4-connected path to it (`claim_plate`), so a plate is a continuous strip one cell thick.
   - Plate tips take their turn in a random order weighted by their light (brightest-first, as
     for Pocillopora, made one staircase column); Montipora's `phototropism_deg` is 0.
   - The shop frag (`coral/frag.rs`) is laid out by the same levelling and forks.
   Branching species have both numbers 0 and grow exactly as before.
2. A separate sheet-growth model (a plate as an edge that advances along its rim). Truer to a
   3-D plate, but in the tank's side view a plate is a thin ledge, which approach 1 draws; it
   would duplicate the tissue moving, room and skeleton checks of `grow`.
3. Make Montipora a branching species with low forking. Free, but it would not look like a
   plate; rejected.

## What is built

- `BodyPlan::StonyPlating`; `Stony::level_deg`, `Stony::plate_rise_deg`; validation: a plating
  coral needs `level_deg` above 0, a branching one 0.
- `CoralRule::Montipora`: as Pocillopora's rule but no attack (Montipora is a weak competitor
  without sweeper tentacles) and no brooding (*Montipora* spawns gametes once a year; the tank
  has no broadcast spawning). Dials `ext_lit`, `ext_dark`, `touch_ext`, `feed_gain`.
- `species/montipora_capricornis/{species.toml, sheet.toml, stock.bin}`. The stock is the
  hatch of 2026-12-13 (16 networks; log in `docs/hatch/montipora_capricornis/`), see below.
- Save format 26: the species' `Stony` gains its two numbers. Upgrading 25 → 26 gives the tank's
  stony species `level_deg` 0 and `plate_rise_deg` 0 (they grow as before) and adds the program's
  Montipora to the tank's species, so a migrated tank's shop sells it. Format 25 is frozen in
  `save/v25.rs`.
- Web client: art kind `montipora` (stony drawing path, its own symbiont swatches, no knobbed
  branch ends at the tips), portraits and an origin picture in the shop.

## Not built

- Broadcast spawning; fragmentation; Montipora-eating nudibranchs.
- The multi-day side-world check of the hatched stock against naive networks in the tank.
- In the tank view under the blue lamp the forms look lilac and blue, as the rock and Pocillopora
  do (roadmap, "The corals look pale lilac"); not addressed here.
- A plate one cell (3 mm) thick reads as a thin ledge with short stems; real plates are a few
  mm thick, but the side view cannot show their width.

## Left to the builder

Exact plate thickness in cells, colours of the forms' pigments, and the drawn look, within the
sources found.

## The hatch, 2026-12-13

`reef hatch --species montipora_capricornis --generations 50 --population 32 --days 10 --seed 1`
on this branch, by `closing-run/hatch-montipora.sh` (not in git; after `tools/closing/hatch.sh`).
The water is not the live tank's that bred the other two stocks (unavailable here): a new tank
(`reef new --seed 7`), run in 30 days unfed, then 10 days fed with four frags (Pocillopora,
xenia, Montipora seeded and naive) until nitrate (1.144 -> 1.157 µmol/L) and phosphate (0.015 ->
0.018 µmol/L) were level.

- Hatchery: noon light 782 (lamp scaled 1.75), current 0.044 m/s, 24.8 °C.
- Best tissue 4.80e-2 (generation 1) -> 5.32e-2 mol C (generation 50); the seeded network scores
  4.72e-2. All 32 alive in every generation.
- Skeleton 3.93e-3 mol in every generation (calcification follows saturation, light and tissue
  cover, no network output), as for Pocillopora.
- Polyps out 0.94 -> 0.98, lit and dark alike: no day/night rhythm was bred, as for Pocillopora's
  last hatch.
- Not matched: the hatch log's `tank_flow_m_s` (0.109 m/s, the tank's frag place) is not the
  hatchery's current (0.044 m/s); the previous hatch had the same gap (0.052 against 0.044).
  The roadmap's rule that they be equal was not met by either hatch.
