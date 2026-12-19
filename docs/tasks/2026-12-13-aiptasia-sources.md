# The glass anemone *Exaiptasia diaphana* (Aiptasia): sourced numbers (stage 3, patch 4)

Compiled 2026-12-18 for patch 4 (design `docs/superpowers/specs/2026-12-13-stage3-patch4-aiptasia-design.md`,
plan `docs/superpowers/plans/2026-12-13-stage3-patch4-aiptasia.md`, Task 1). Frozen before any
simulation with Aiptasia was run and before any outcome was seen (changelog entry "2026-12-18:
Aiptasia's numbers (stage 3, patch 4)"). Tasks 2 to 5 copy the three tables of section 3 into
the species files unchanged; a value changes only with a new changelog entry.

**Revised 2026-12-18 by the owner's answers** (changelog "2026-12-18: Aiptasia's numbers revised
by the owner's answers (stage 3, patch 4)"): moves per aquarium (`move_per_h` 0.029 -> 0.00363),
starved polyps tear more (`tear_reserve` and `tear_most` replaced by the dial `tear_per_h` and
`[anemone].tear_hunger`, pieces per hour, not per move), a piece gets its tentacles by age
(`young_at_c` replaced by `young_at_days` 7.0), the derived thin tissue kept. The tables below
hold the revised values; the first frozen values are in the first changelog entry.

Target conditions: a reef tank at about 25 to 26 °C under a blue-heavy reef lamp, fed by the
keeper. Older papers call the species *Aiptasia pallida* or *A. pulchella*; all are
*E. diaphana* today (Bedgood et al. 2020 say so for *A. pallida*).

**Access key** (how each number was read):

| Code | Meaning |
|---|---|
| FT | Full text opened (PDF via curl, or the PMC page via WebFetch, which hands back a model's reading of the page: marked "FT (WebFetch)") |
| ABS | Abstract or publisher page opened |
| SNIP | Seen only in a search-engine snippet. The citation is real, the text was not opened |
| DERIVED | My arithmetic from sourced numbers; the inputs are listed |
| ASSUMPTION | A value without an opened source behind it (also any value "as Pocillopora's") |
| AUTHOR | Author's call: a value chosen without a source, with the reason |

## 1. Sources

| Short name | Citation | Access |
|---|---|---|
| **BE20** | Bedgood SA, Bracken MES, Ryan WH, Levell ST, Wulff J (2020) Nutritional drivers of adult locomotion and asexual reproduction in a symbiont-hosting sea anemone *Exaiptasia diaphana*. Mar Biol 167(4). doi:10.1007/s00227-020-3649-3. Accepted manuscript, eScholarship (escholarship.org/uc/item/6jp411k3) | **FT** (PDF, read 2026-12-18). Was SNIP in `2026-12-11-sessile-movement-sources.md` |
| **CL85** | Clayton WS Jr (1985) Pedal laceration by the anemone *Aiptasia pallida*. Mar Ecol Prog Ser 21:75–80 (int-res PDF) | **FT** (PDF, read 2026-12-18) |
| **PR22** | Presnell JS, Wirsching E, Weis VM (2022) Tentacle patterning during *Exaiptasia diaphana* pedal lacerate development differs between symbiotic and aposymbiotic animals. PeerJ 10:e12770. doi:10.7717/peerj.12770, PMC8757374 | **FT (WebFetch)**, first 100k of 122k characters |
| **ST22** | Strumpen NF, Rädecker N, Pogoreutz C, Meibom A, Voolstra CR (2022) High light quantity suppresses locomotion in symbiotic Aiptasia. Symbiosis 86:293–304. doi:10.1007/s13199-022-00841-4 (KOPS repository PDF) | **FT** (PDF, read 2026-12-18). Was SNIP before |
| **KI23** | Kishimoto M, Gornik SG, Foulkes NS, Guse A (2023) Negative phototaxis in the photosymbiotic sea anemone Aiptasia as a potential strategy to protect symbionts from photodamage. Sci Rep 13:17857. doi:10.1038/s41598-023-44583-9, PMC10587101 | **FT (WebFetch)** |
| **LA17** | Lam J, Cheng Y-W, Chen W-NU, et al. (2017) A detailed observation of the ejection and retraction of defense tissue acontia in sea anemone (*Exaiptasia pallida*). PeerJ 5:e2996, PMC5322752 | **FT (WebFetch)** |
| **XI20** | Xiang T, Lehnert E, Jinkerson RE, et al. (2020) Symbiont population control by host-symbiont metabolic interaction in Symbiodiniaceae-cnidarian associations. Nat Commun 11:108. doi:10.1038/s41467-019-13963-z, PMC6949306 | **FT (WebFetch)**, first 100k of 101k characters |
| **BR23** | Bolzan LR, Roark AM (2023) Methodological precision of in situ and in vitro algal density measurements in the model cnidarian, *Exaiptasia diaphana*. Front Mar Sci 10:1120403 | **FT (WebFetch)** |
| **AW24** | Allen-Waller LR, Jones KG, Martynek MP, Brown KT, Barott KL (2024) Comparative physiology reveals heat stress disrupts acid–base homeostasis independent of symbiotic state in the model cnidarian *Exaiptasia diaphana*. J Exp Biol 227:jeb246222, PMC10911193 | **FT (WebFetch)**, first 100k of 137k characters; its rates are in figures and the supplement, not read |
| **WIKI** | Wikipedia, "Exaiptasia diaphana" (citing Meinkoth 1981, Audubon Field Guide; Ruppert and Fox 1988, Seashore Animals of the Southeast) | page read 2026-12-18; the books not opened |
| **TFH** | Fatherree J, "The Salt Mix: Dealing with Aiptasia, the Prolific Pest Anemone", TFH Magazine (tfhmagazine.com/articles/saltwater/the-salt-mix-full291505; page footer ©2020) | keeper article, page read 2026-12-18 |
| **RB16** | Ehlers A (2016) "How to eliminate Aiptasia in aquariums", reefbuilders.com, 23 Aug 2016 | keeper article, page read 2026-12-18 |
| **POC** | `crates/reef-core/species/pocillopora_damicornis/species.toml`: Pocillopora's own value and source | the repository |

Not opened (cited by the papers above, or seen in a search snippet): Hunter 1984 (Biol Bull; more laceration in the dark),
Clayton and Lasker 1985 (more lacerates when starved for four weeks, more when fed in the next
four), Clayton 1986 (Helgoland Meeresunters.; prey capture by *A. pallida*: Springer login),
Muller-Parker 1984 (symbiont density per protein), Grawunder et al. 2015 (sexual reproduction;
the design's reason for leaving it out).

## 2. What was read, by topic

### 2.1 Size

| Item | Value | Source | Access |
|---|---|---|---|
| Tall and wide | "up to 5.1 cm (2 in) tall and 1.3 cm (0.5 in) wide"; tentacles "up to 96", their spread "up to 8 cm" | WIKI (Meinkoth 1981; Ruppert and Fox 1988) | page; books not opened |
| Keeper's size | "typically less than an inch or two in height and diameter with their tentacles outstretched" | TFH | keeper article |
| Large lab animals | relaxed column 30.65 ± 2.90 mm (SEM, n = 6), chosen for columns over 20 mm | LA17 | FT (WebFetch) |
| Pedal disc | symbiotic animals in the experiment: pedal disc 3–5 mm across (aposymbiotic 2–3 mm) | ST22 | FT |
| "Adult" | BE20 define an adult as a pedal disc area of 15 mm² or more (about 4.4 mm across) | BE20 | FT |
| Wet mass | "medium" symbiotic anemones: blotted wet mass about 5–35 mg | BR23 | FT (WebFetch) |
| Tank size | about 2.5 cm tall (the accepted mockups; design section 2) | design | — |

### 2.2 Symbionts and physiology

| Item | Value | Source | Access |
|---|---|---|---|
| Symbiont density | "at steady state maintain a population of ~3000 cells per µg of animal protein" (strain CC7 with *Breviolum minutum* SSB01; 27 °C, about 25 µmol photons) | XI20 | FT (WebFetch) |
| Symbionts per anemone | 1.05e6 cells (high-density cohort), 2.69e5 (low-density cohort), 25 °C | AW24 | FT (WebFetch) |
| Symbionts in a lacerate | zooxanthellae 60.34 ± 2.75 % of a symbiotic lacerate's dry weight, 56.65 ± 2.88 % of a juvenile's; the author warns his separation may underestimate the animal part | CL85, Table 1 | FT |
| Net photosynthesis | positive at 17–100 µmol photons; highest near 62 µmol (animals reared at 60); compensation point 11 µmol photons. Per-cell values are in Fig. 4 only, not read | ST22 | FT |
| Pmax temperature | optimum for net Pmax 26.39 ± 1.39 °C | AW24 | FT (WebFetch) |
| Symbionts lost to cold | a weekly 4 h at 4 °C left 47 % of the control's symbiont density | BE20 | FT |
| Symbionts lost to heat | 34 °C used to make animals aposymbiotic | KI23 | FT (WebFetch) |
| Colour | "semitranslucent brown, gray, or white"; the brown is its symbionts | WIKI | page |

No absolute rate of photosynthesis or respiration per tissue area or per carbon was read (AW24
and ST22 give theirs per protein or per cell in figures). No measurement of prey capture was
opened (Clayton 1986 is behind a login).

### 2.3 Behaviour

| Item | Value | Source | Access |
|---|---|---|---|
| Moves, fed | "an average of 4.88 ± 1.16 movements per week in the fed treatments", path "15.75 ± 6.32 mm per movement" | BE20 | FT |
| Moves, starved | "16.25 ± 2.65 movements per week", "39.46 ± 6.97 mm per movement" | BE20 | FT |
| Distance per anemone | fed "3.03 ± 1.46 mm per anemone per week", starved "14.47 ± 3.50 mm per anemone per week" | BE20 | FT |
| What a move is | "locomotion across the substrate punctuated by no movement for 30 minutes or more on either end of the path"; time-lapse every 4 min for three weeks; eight anemones per 2 L aquarium; counts "within a replicate (aquarium)" | BE20 | FT |
| Fastest | "The fastest individuals measured travelled over 200 mm within 12 hours" (over 17 mm per h) | BE20 | FT |
| Light vs dark | three days of full darkness did not change movement (repeated-measures ANOVA, p = 0.643); aquaria lit at 150–200 µmol photons, 6500 K fluorescent | BE20 | FT |
| Light suppresses moving | daily chance of a move ≥ 0.5 cm fell exponentially "from 30.3% at 2 μE m−2 s−1 to 0.8% at 101 μE"; 9.2 % of animal-days overall; mean absolute 0.27 ± 0.04 cm per day; direction random. Aposymbiotic animals moved on 46.5 % of days | ST22 | FT |
| Blue light | migration at 430, 450 and 470 nm, less at 400 nm, none at 500 or 680 nm (70 µmol photons, 24 h); up to about 5 cm in 24 h at 470 nm; symbiotic polyps moved further than aposymbiotic | KI23 | FT (WebFetch) |
| Strong light, short | symbiotic polyps contracted within the first minute at 200 µmol photons | KI23 | FT (WebFetch) |
| Letting go | detached "22.40 ± 5.39 %" of anemones per aquarium per week starved, "1.04 ± 0.68 %" fed; 85.83 % at night; drifted "several minutes to hours" and reattached | BE20 | FT |
| Letting go, rare | "*Exaiptasia* anemones rarely perform detachment and pedal locomotion, but rather the ejection of acontia" | LA17 | FT (WebFetch) |
| Closing | probed "for about two to three seconds until the contraction of the body column into a ball-like shape", then the authors "waited for the anemone to relax by extending its tentacles" (no time given); acontia back in after 40–50 min | LA17 | FT (WebFetch) |
| Closing, keeper | "can quickly withdraw into" holes and cracks "when bothered" | TFH | keeper article |

### 2.4 Pedal laceration and growth

| Item | Value | Source | Access |
|---|---|---|---|
| Lacerates per week | starved and low symbionts 2.53 ± 0.23 per anemone per week; the other three treatments (fed, and starved with high symbionts) 1.63 ± 0.11 | BE20 | FT |
| Lacerates, unit | per anemone: counted once at the end of week 2 for each aquarium of eight and "averaged for each aquarium", then reported as "each anemone produced an average of 2.53 ± 0.23 ... pedal lacerates per week" (starved, low symbionts). Starved anemones with high symbionts lacerated as the fed did (the 1.63 group), although they moved about three times as often | BE20 | FT |
| Where pieces come from | "Small pieces of the pedal disc are detached from the adult and left behind"; "lacerates originate at the edge of the pedal disc" | BE20 | FT |
| Feeding and laceration | "Pedal laceration was inversely related to feeding frequency" (starved, fed once and three times a week, 30 d; anemones kept two to a 15 ml vial, lacerates counted daily); the counts are in Fig. 1 only, not read | CL85 | FT |
| Size and laceration | larger anemones lacerate more (BE20 Suppl. Fig. 5, from the text); Clayton and Lasker 1985 (cited) saw more lacerates in fed animals after the first four weeks | BE20 | FT (the citation not opened) |
| Lacerate mass | symbiotic lacerate 0.106 ± 0.014 mg dry; juvenile 0.132 ± 0.018 mg; no significant change in development | CL85, Table 1 | FT |
| Piece to juvenile | 7.07 ± 0.40 d to a juvenile with stomodeum and tentacles (lacerates starved); 91.4 ± 3.56 % survive | CL85, Table 1 | FT |
| Piece to tentacles | one tentacle at 4–5 d, six at 5.4 (aposymbiotic) and 6.2 d (symbiotic), 12 at 10.0 d (symbiotic); starved lacerates, 25 °C, 30–40 µmol photons; "within about a week" a functional polyp | PR22 | FT (WebFetch) |
| Growth when fed | fed anemones "almost doubled in size" (pedal disc area) in the three weeks, most between weeks 1 and 2; starved ones kept their size | BE20 | FT |

### 2.5 Sting and removal (keepers)

| Item | Value | Source | Access |
|---|---|---|---|
| Sting | "can sting many other cnidarians, including soft and stony corals, leading to tissue damage, and sometimes death"; no distance | TFH | keeper article |
| Sting | "they sting your coral and even some fish like seahorses"; no distance | RB16 | keeper article |
| Regrowth | "Even a tiny speck that you might miss will likely survive and recover" | TFH | keeper article |
| Regrowth | "if the single anemone is not completely eliminated the remaining tissue can regenerate resulting in many young anemones" | RB16 | keeper article |
| Arrival | "may enter the aquarium as hitchhikers on live rock and coral specimens"; no number | TFH | keeper article |

## 3. The numbers, by where they go

Conversions: a fine cell is 3 mm (`FINE_M`); a week is 168 h; mol C = g C / 12.01. A
lacerate's carbon takes 40 % of dry weight as carbon (assumption, the order of animal tissue).
Host carbon from protein: protein taken as half the host's carbon at 53 % carbon by mass, as in
Pocillopora's pigment entry (assumption), so 1 µg protein stands for 1.06 µg host C. A
symbiont cell holds 100 pg C (assumption, Pocillopora's `sym_c_m2` source).

**The adult's tissue on the grid (DERIVED, author's call on the shape).** The adult body is 1
foot cell, 6 column cells and a crown row of 5 cells: 8 rows tall (24 mm, the 2.5 cm of the
design), its crown 15 mm across. A cell's tissue area is `FINE_M × depth_m × area_factor`; with
the colony as deep as its adult crown is wide (15 mm; in the code `anemone::depth_m`, which
`Colony::full_depth` returns for an anemone at every stage and orientation) and
`area_factor` 1, a cell holds 0.003 × 0.015 = 4.5e-5 m² (a column of 5 mm across has
π × 5 × 3 = 47 mm² per 3 mm of height: the same). The crown adds `crown_m2_per_cell` per crown
cell. Adult tissue area: 12 × 4.5e-5 + 5 × 2.2e-4 = 1.64e-3 m² (the 12 body cells are the foot,
the 6 column cells and the 5 crown cells: the crown cells are among the 12 and carry
`crown_m2_per_cell` on top of their face area; Task 2 checks this against `crown_areas`). At `host_c_m2` + `sym_c_m2` =
0.385 mol C per m², the adult holds 6.3e-4 mol C (7.6 mg C, about 19 mg dry): a large animal
beside BR23's "medium" ones of 5–35 mg wet, plausible for a 2.5 cm polyp (assumption). (Written before Task 2: `full_depth` took
the width along x, so a polyp on a wall would have got a different depth; Task 2 fixed the
anemone's depth at the crown's width instead, which gives this same adult sum.) **Task 2 must
check that `cells_for` and the colony's depth give this area; if the builder sets the depth
otherwise, `adult_at_c` follows from the same sum and needs a changelog entry.**

### 3.1 `species/exaiptasia_diaphana/species.toml`, `[body]` (Task 2)

Keys as Pocillopora's and Xenia's `[body]` (both files have the same 40 keys). "As
Pocillopora's" copies POC's value, and its source string is "assumption: as Pocillopora's
(POC's source), no Aiptasia value read".

| Key | Value | Unit | Source | Access |
|---|---|---|---|---|
| `host_c_m2` | 0.3 | mol C per m2 tissue | owner's decision 2026-12-18 (keep the derived thin tissue). Assumption with a derivation: an anemone's body wall and tentacles are thin, about 100 um of tissue at 10 % dry mass and 40 % carbon (assumption, not measured): 1e-4 m × 1e6 g/m3 × 0.1 × 0.4 = 4 g C = 0.33 mol C per m2. Checked against the whole animal: the adult then holds about 19 mg dry (section 3), and a lacerate's 0.106 mg dry (CL85, read 2026-12-18) is about one fine cell of tissue | DERIVED / ASSUMPTION |
| `sym_c_m2` | 0.085 | mol C per m2 tissue | owner's decision 2026-12-18 (keep the derived thin tissue). Derived: about 3000 symbiont cells per ug host protein at steady state (Xiang et al. 2020, Nat Commun 11:108, read 2026-12-18), 100 pg C a cell (assumption, as POC), protein half the host's carbon at 53 % C (assumption): 0.30 ug symbiont C per 1.06 ug host C, 0.28 of host_c_m2. About 1e6 cells per cm2, as POC's. Clayton 1985 (read 2026-12-18) found symbionts 57–60 % of a lacerate's dry weight, far more; not used (his separation may underestimate the animal) | DERIVED |
| `sym_c_m2_max` | 0.21 | mol C per m2 tissue | assumption: 2.5 times sym_c_m2, POC's ratio of 0.25 to 0.10 | ASSUMPTION |
| `area_factor` | 1.0 | m2 tissue per m2 of face | author's call: a column 5 mm across has 47 mm2 of surface per 3 mm of height, a cell's face times a depth of 15 mm (section 3) | AUTHOR |
| `depth_min_m` | 0.003 | m | author's call: a lower bound only. The anemone's colony is as deep as its adult crown is wide, 15 mm (`anemone::depth_m`, used by `Colony::full_depth`), at every stage and on walls as on tops, so this value is not binding | AUTHOR |
| `ext_floor` | 0.3 | share | assumption: as Pocillopora's (a closed polyp still photosynthesises) | ASSUMPTION |
| `extend_s` | 1800.0 | s | author's call: reopening takes tens of minutes (design section 4, accepted by the owner). Lam et al. 2017 (PeerJ 5:e2996, read 2026-12-18) waited for the anemone "to relax by extending its tentacles" after each touch and give no time; the acontia took 40–50 min to go back in | AUTHOR |
| `retract_s` | 3.0 | s | Lam et al. 2017 (PeerJ 5:e2996, read 2026-12-18): probed "for about two to three seconds until the contraction of the body column into a ball-like shape" | FT (WebFetch) |
| `ext_cost` | 2.0e-7 | mol C per m2 per s at full extension | as Pocillopora's | ASSUMPTION |
| `pmax` | 6.0 | mol C per mol symbiont C per day | as Pocillopora's (calibrated there so that light and oxygen, not the symbionts' capacity, cap a lit patch). Strumpen et al. 2022 (Symbiosis 86:293, read 2026-12-18): net photosynthesis positive from 17 to 100 umol photons, highest near 62 for animals reared at 60, compensation at 11; its per-cell rates are in a figure, not read | ASSUMPTION |
| `o2_excess_max` | 0.86 | mol O2 per m3 above the water | as Pocillopora's | ASSUMPTION |
| `maint_sym` | 0.10 | per day | as Pocillopora's | ASSUMPTION |
| `sym_growth_max` | 0.3 | per day | as Pocillopora's | ASSUMPTION |
| `po4_reach` | 3.0 | times the reach of diffusion through the boundary layer | as Pocillopora's | ASSUMPTION |
| `catch_copepods` | 1.0e-4 | m3 water per m2 tissue per s at full extension | as Pocillopora's, marked (design section 9): no measurement of Aiptasia's prey capture was opened (Clayton 1986, Helgoland Meeresunters., behind a login). Aiptasia eats Artemia nauplii in culture (BE20, CL85, PR22, read 2026-12-18) | ASSUMPTION |
| `ros_k` | 1.0 | stress per day while every absorbed photon goes unused | as Pocillopora's | ASSUMPTION |
| `repair` | 0.5 | per day | as Pocillopora's | ASSUMPTION |
| `bleach_at` | 0.5 | stress, 0 to 1 | as Pocillopora's | ASSUMPTION |
| `bleach_rate` | 0.2 | per day | as Pocillopora's | ASSUMPTION |
| `temp_min` | 18.0 | degrees C | as Pocillopora's. Bedgood et al. 2020 (read 2026-12-18): four hours a week at 4 °C left 47 % of the symbionts; the animals lived | ASSUMPTION |
| `temp_max` | 32.0 | degrees C | assumption between two readings: the optimum for net photosynthesis 26.4 ± 1.4 °C (Allen-Waller et al. 2024, J Exp Biol 227:jeb246222, read 2026-12-18) and 34 °C used to strip the symbionts (Kishimoto et al. 2023, Sci Rep 13:17857, read 2026-12-18); a lab and mangrove animal that stands warmer water than a reef coral (POC 30) | ASSUMPTION |
| `heat_k` | 0.3 | per K per day | as Pocillopora's | ASSUMPTION |
| `expel_max` | 0.1 | per day | as Pocillopora's | ASSUMPTION |
| `maint_host` | 0.045 | per day at 25 degrees C | as Pocillopora's: no respiration rate per carbon or area was read (AW24 and ST22 give theirs per protein and per cell in figures) | ASSUMPTION |
| `clearance` | 1.0e-4 | m3 water per m2 tissue per s | as Pocillopora's (a polyp with stinging tentacles feeding on particles) | ASSUMPTION |
| `assim` | 0.7 | share | as Pocillopora's | ASSUMPTION |
| `feed_cost` | 1.0e-7 | mol C per m2 per s | as Pocillopora's | ASSUMPTION |
| `mucus_max` | 0.4 | share of fixed carbon | as Pocillopora's | ASSUMPTION |
| `reserve_start` | 0.2 | mol C per mol tissue C | as Pocillopora's | ASSUMPTION |
| `reserve_keep` | 0.3 | mol C per mol tissue C | as Pocillopora's | ASSUMPTION |
| `cost_tissue_kj` | 100.0 | kJ per mol C built | as Pocillopora's | ASSUMPTION |
| `starve_rate` | 0.02 | per day | as Pocillopora's | ASSUMPTION |
| `dead_below` | 0.05 | share | as Pocillopora's | ASSUMPTION |
| `reach_cells` | 1.0 | fine cells of 3 mm | author's call: Aiptasia has no sweeper tentacles; its crown cells already stand for the tentacles, so it stings what touches them, one cell (3 mm) beyond. Keepers: it stings soft and stony corals, "leading to tissue damage, and sometimes death" (TFH, read 2026-12-18); no distance read | AUTHOR |
| `attack_rate` | 0.1 | share of the tissue in reach per day at full attack | author's call: half of Pocillopora's sweeper value (0.2, an assumption), a tentacle sting without sweepers; keepers report damage and sometimes death (TFH, RB16, read 2026-12-18), no rate | AUTHOR |
| `attack_cost` | 2.0e-7 | mol C per m2 per s at full attack | as Pocillopora's | ASSUMPTION |
| `sym_loss` | 0.01 | share of the symbionts per day | as Pocillopora's | ASSUMPTION |
| `reserve_max` | 1.0 | mol C per mol tissue C | as Pocillopora's | ASSUMPTION |
| `sym_remnant` | 0.02 | share of sym_c_m2 | as Pocillopora's | ASSUMPTION |
| `dom_uptake_m_per_day` | 0.0 | m per day | as Pocillopora's: no uptake of dissolved organic matter by Aiptasia was read | ASSUMPTION |

Colour (Task 2): one form "brown" without host pigment: its colour is that of its symbionts
("semitranslucent brown, gray, or white", the brown from its zooxanthellae; WIKI, read
2026-12-18). No `[[form.pigment]]`.

### 3.2 `species/exaiptasia_diaphana/species.toml`, `[anemone]` (Task 2)

| Key | Value | Unit | Source | Access |
|---|---|---|---|---|
| `polyp` | "aiptasia" | the animal species' name | the plan, Task 2 | — |
| `foot_cells` | 1.0 | fine cells of 3 mm | pedal disc 3–5 mm across in symbiotic animals (Strumpen et al. 2022, read 2026-12-18): one cell | FT |
| `column_cells` | 6.0 | fine cells of 3 mm | author's call: foot, 6 column cells and the crown row make 8 rows, 24 mm: the 2.5 cm of the mockups. Keepers: "less than an inch or two in height" (TFH); up to 5.1 cm tall (WIKI); large lab columns about 31 mm (Lam et al. 2017), all read 2026-12-18 | AUTHOR |
| `crown_cells` | 5.0 | fine cells of 3 mm | author's call within the design's 3 to 5: a crown 15 mm across. Keepers: "an inch or two" across with tentacles out (TFH); spread up to 8 cm (WIKI) | AUTHOR |
| `crown_m2_per_cell` | 2.2e-4 | m2 tissue per crown cell | assumption with a derivation: about 50 tentacles (up to 96, WIKI) of 10 mm length and 0.7 mm across (assumption): 50 × 10 × π × 0.7 = 1,100 mm2 over 5 crown cells | DERIVED / ASSUMPTION |
| `young_at_days` | 7.0 | days from piece to young (tentacles), by age | owner's decision 2026-12-18 (by age, not by tissue). Clayton 1985 (Mar Ecol Prog Ser 21:75, Table 1, read 2026-12-18): a lacerate became a juvenile with stomodeum and tentacles in 7.07 ± 0.40 d, without gaining weight (0.106 to 0.132 mg dry, not significant), starved. Presnell et al. 2022 (PeerJ 10:e12770, read 2026-12-18): one tentacle at 4–5 d, six at 5.4 (aposymbiotic) and 6.2 d (symbiotic), starved | FT |
| `adult_at_c` | 6.3e-4 | mol C of tissue | derived: the full adult shape's tissue (section 3): 1.64e-3 m2 × 0.385 mol C per m2 | DERIVED |
| `piece_share` | 0.0056 | share of the parent's host, symbionts and reserve | derived: a symbiotic lacerate 0.106 mg dry (Clayton 1985, Table 1, read 2026-12-18) × 0.4 C (assumption) = 0.042 mg C = 3.5e-6 mol C, over an adult's 6.3e-4 | DERIVED |
| `creep_cells_per_h` | 2.0 | fine cells of 3 mm per hour while creeping | author's call between two readings (read 2026-12-18): about 5 cm in 24 h under blue light (Kishimoto et al. 2023), at least 2 mm per h with pauses, and the fastest over 200 mm in 12 h, over 17 mm per h (Bedgood et al. 2020). 6 mm per h: a fed move of 16 mm takes under 3 h, a starved one of 39 mm under 7 h | AUTHOR |
| `blue_move_gain` | 1.0 | - (the hourly chance times 1 + gain × blue share) | author's call: under blue light (430–470 nm) polyps migrate, under 500 and 680 nm not (Kishimoto et al. 2023, read 2026-12-18); no rate. Pure blue light doubles the chance | AUTHOR |
| `light_move_cut` | 1.0 | per unit of white light (log-scaled PAR, as CIN_LIGHT) | author's call between two full texts that disagree (read 2026-12-18): Strumpen et al. 2022 measured the daily chance of a move fall from 30.3 % at 2 umol photons to 0.8 % at 101 (38 times); Bedgood et al. 2020 measured no change between their lamp (150–200 umol, white) and full darkness. With 1.0 the chance at 100 umol white light is about 0.4 of the chance in the dark. The plan's form 1 / (1 + cut × white) cannot reach 38 times between 2 and 101 umol at any cut (at most 13) | AUTHOR |
| `move_cells_fed` | 5.25 | fine cells of 3 mm per move | Bedgood et al. 2020 (read 2026-12-18): fed 15.75 ± 6.32 mm per movement, / 3 mm | FT / DERIVED |
| `move_cells_starved` | 13.15 | fine cells of 3 mm per move | Bedgood et al. 2020 (read 2026-12-18): starved 39.46 ± 6.97 mm per movement, / 3 mm | FT / DERIVED |
| `tear_hunger` | 0.55 | gain of the hourly tearing chance at full hunger | Bedgood et al. 2020 (read 2026-12-18): starved, low-symbiont anemones 2.53 ± 0.23 lacerates per anemone per week against 1.63 ± 0.11 in the other treatments; 2.53 / 1.63 − 1 = 0.552. The starved, low-symbiont animals are taken as hunger 1 (no food, half their symbionts); starved ones with full symbionts tore as the fed did, which the hunger term gives if their symbionts keep their reserve up. Direction as Clayton 1985 (read 2026-12-18): "Pedal laceration was inversely related to feeding frequency"; owner's decision 2026-12-18: starved tears more | FT / DERIVED |
| `regrow_chance` | 0.3 | chance a removed polyp leaves a piece that regrows | author's call: keepers say "Even a tiny speck that you might miss will likely survive and recover" (TFH) and remaining tissue "can regenerate resulting in many young anemones" (RB16), read 2026-12-18; no rate. Lacerates survive to juveniles 91 % of the time (Clayton 1985), so the chance is how often a keeper leaves a speck | AUTHOR |
| `let_go_per_day` | 0.0015 | chance per day | Bedgood et al. 2020 (read 2026-12-18): fed anemones detached 1.04 ± 0.68 % a week, 0.0104 / 7 = 0.0015 a day (starved 22.4 % a week, 0.032 a day: not used, the field has no hunger term). "rarely" (Lam et al. 2017) | FT / DERIVED |
| `rock_brings` | 3.0 | adult polyps per new tank | author's call: "a few" (owner, design section 6). Keepers: they come "as hitchhikers on live rock and coral specimens" (TFH, read 2026-12-18), no number | AUTHOR |

Not in the plan's `Anemone` struct, but read by the drift path for a piece adrift (`soft.attach_per_hour`,
`soft.adrift_max_days` in `coral/drift.rs`). If Task 5 needs them for anemone pieces:

| Key | Value | Unit | Source | Access |
|---|---|---|---|---|
| `attach_per_hour` | 0.7 | chance per tank hour while touching rock with room | author's call after Bedgood et al. 2020 (read 2026-12-18): detached anemones "tumbled around the aquarium for several minutes to hours, and reattached". `coral/drift.rs` spreads the hourly chance over the hour's 360 steps (1 − (1 − 0.7)^(1/360) a step), a hazard of −ln(0.3) = 1.2 an hour: a mean of 0.83 h adrift while touching rock with room (1.4 h if the chance were drawn once an hour) | FT / AUTHOR |
| `adrift_max_days` | 2.0 | days | assumption, as xenia's: no anemone adrift for days was observed; one not attached after two days dies | ASSUMPTION |

### 3.3 `animals/aiptasia/species.toml` (Task 3)

The polyp rule's six dials. A dial's start comes from a source or is marked; its range is the
author's call (inherited-dial range, as the trochus's). The hourly chance of a move is
`move_per_h × (1 + hunger_move × hunger) × (1 + blue_move_gain × blue_share) / (1 + light_move_cut × white_light)` (plan, Task 5).

**The tearing rule (revised 2026-12-18, frozen; replaces the plan's `tears()` with its reserve
threshold).** Pieces come **per hour, independent of moves**: once an hour a polyp tears a
piece with the chance `tear_per_h × (1 + tear_hunger × hunger)`, `hunger` as in the move chance
(0 fed, 1 starved). The piece takes `piece_share` of the parent's host tissue, symbionts and
reserve and is set on a free rock-surface fine cell beside the foot (the edge of the pedal
disc); while the polyp creeps, that is the cell the foot has just left. If no such cell can hold
it, nothing is torn. Matter only moves. Why per hour and not per move, from the full texts:
(1) under the per-aquarium move count a fed anemone lacerates 1.63 times a week but moves 0.61
times, so a per-move rule would need about 2.7 pieces a move; (2) starved anemones with full
symbionts moved about three times as often as fed ones but lacerated no more (BE20), so pieces
do not follow moves; (3) BE20 describe pieces "detached from the adult and left behind" at "the
edge of the pedal disc", and CL85 counted lacerates daily from anemones kept two to a 15 ml
vial, with little room to travel. The second option is under "For the owner".

| Dial | Start | Min | Max | Unit | Source of the start | Access |
|---|---|---|---|---|---|---|
| `ext_lit` | 0.95 | 0.05 | 1.0 | extension output share in light | author's call, as the corals' (they open in light; design section 4, accepted by the owner) | AUTHOR |
| `ext_dark` | 0.5 | 0.05 | 1.0 | extension output share in darkness | author's call: "partly closed in the dark when fed" (design section 4); hunger opens it further (plan, Task 4) | AUTHOR |
| `touch_ext` | 0.05 | 0.001 | 0.5 | extension output share after touch or high stress | Lam et al. 2017 (read 2026-12-18): touched, the column contracts "into a ball-like shape"; 0.05 as the corals' | FT / AUTHOR |
| `move_per_h` | 0.00363 | 0.000363 | 0.0363 | chance per hour of starting a move, fed, without light effects | owner's decision 2026-12-18: Bedgood et al. 2020 (read 2026-12-18) read per aquarium of eight: 4.88 movements per week fed / 8 anemones / 168 h = 0.003631. Their animals moved as much in three days of darkness as under their lamp, so this is the rate without the light terms. Range: a tenth to ten times (author's call) | FT / DERIVED |
| `hunger_move` | 2.33 | 0.0 | 10.0 | gain of the move chance at full hunger | Bedgood et al. 2020 (read 2026-12-18): starved 16.25 against fed 4.88 movements a week, 16.25 / 4.88 − 1 (the same per aquarium or per anemone: both counts share the divisor) | FT / DERIVED |
| `tear_per_h` | 0.0097 | 0.00097 | 0.097 | chance per hour of tearing a piece, fed | Bedgood et al. 2020 (read 2026-12-18): 1.63 ± 0.11 lacerates per anemone per week (fed, and starved with full symbionts), / 168 h = 0.009702. Replaces `tear_reserve` (owner's decision 2026-12-18: starved tears more). Range: a tenth to ten times (author's call) | FT / DERIVED |

Other keys of the animal file (Task 3):

| Key | Value | Unit | Source |
|---|---|---|---|
| `represents` | 1 | real animals per simulated animal | the design's goals (author's call, as the trochus: one simulated polyp is one real polyp) |
| `scent` | [0.2, -0.4, 0.5, 0.3] | - | author's call (a species' fixed scent; what it means is for learning to find, framework design section 2) |
| `touches_anemones` | false | flag | the design, section 4: polyps do not close on polyps (it is a flag of the toucher; trochus and elasmopus true, set in Task 3) |

## 4. For the owner

Questions the sources and the design do not settle. Each value above is frozen as written; a
change before Task 5 uses it needs only a changelog entry, no rerun. Items 1, 3, 4 and 6 were
answered by the owner on 2026-12-18; items 2, 5 and 7 stay open, and the form of the tearing
rule (item 3, option A frozen) is new.

1. **Moves per anemone or per aquarium (BE20). Decided 2026-12-18: per aquarium.** BE20
   counted "the number of anemone movements within a replicate (aquarium)" of eight anemones:
   4.88 a week fed and 16.25 starved. Per anemone these give 77 mm of path a week fed against
   the paper's own 3.03 mm per anemone per week; per aquarium about 10 mm, within 3 to 6 times.
   `move_per_h` 0.029 -> 0.00363; `hunger_move` 2.33 unchanged.
2. **How light changes creeping.** ST22: strongly (38 times fewer moves from 2 to 101 µmol
   photons); BE20: not at all (150–200 µmol white light against darkness); KI23: blue light
   makes them move, other colours not. The frozen `light_move_cut` 1.0 and `blue_move_gain` 1.0
   are a compromise; the plan's form cannot reach ST22's 38 times.
3. **Laceration and hunger. Decided 2026-12-18: starved tears more** (CL85, BE20; this reverses
   the design's "well fed tears more"). The form is not settled by the sources; two options:
   - **A, frozen: per hour, independent of moves.** `tear_per_h` 0.0097 (dial) ×
     (1 + `tear_hunger` 0.55 × hunger). Fed 1.63 pieces a week, starved 2.53, whatever the
     polyp's moves; pieces at the edge of the foot, or at the cell the foot left while it creeps.
     Reasons in section 3.3.
   - **B: per move only.** Each move leaves `n` pieces at the cells the foot passes, `n` = 1.63 /
     0.61 = 2.7 fed and 2.53 / 2.03 = 1.25 starved (per-aquarium moves); a dial `tear_per_move`
     2.7 with a fixed hunger factor 0.46 at full hunger. It ties every piece to creeping, as the
     keepers' picture of pieces left along a path, but it makes a starved polyp tear fewer
     pieces per move and gives a polyp that does not move no pieces at all, against CL85's vials.
   Clayton and Lasker 1985 (cited by BE20, not opened) saw fed animals lacerate more after four
   weeks, and BE20 found larger animals lacerate more; neither is in option A (a larger polyp
   does not tear more often).
4. **Tentacles by age. Decided 2026-12-18.** `young_at_c` 4.2e-6 mol C -> `young_at_days` 7.0
   (CL85 7.07 d; PR22 5 to 6 d). The adult stage stays by tissue carbon (`adult_at_c`).
5. **Letting go and hunger.** BE20: fed 1 % a week, starved 22 % a week. The `[anemone]` field
   has one value (the fed one, 0.0015 a day). A hunger term would follow the source.
6. **Thin tissue. Decided 2026-12-18: keep the derived values** (`host_c_m2` 0.3, `sym_c_m2`
   0.085).
7. **The sting** (`reach_cells` 1, `attack_rate` 0.1 a day) and **regrowth** (0.3) and **the
   rock's polyps** (3) are the author's calls; no measured number was found.

## 5. What was not found

- A rate of photosynthesis or respiration per carbon or per tissue area for Aiptasia (the
  values are in figures and supplements, normalised to protein or cells).
- How fast Aiptasia catches copepods or nauplii (Clayton 1986 is behind a login).
- How long Aiptasia takes to reopen after a touch.
- How far its tentacles reach a neighbour, and how fast a neighbour loses tissue.
- How many polyps live rock brings, or how often a removal leaves a piece that regrows.
