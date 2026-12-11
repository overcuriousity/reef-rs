# Capitella sp. (C. teleta / C. capitata complex): sourced numbers for a species file

Compiled 2026-12-11. Status codes:
- **FULL**: I opened and read the full text (PDF or HTML) and quote it here.
- **ABS**: I saw only the abstract, a search snippet or a secondary citation.
- **ASSUMPTION**: my own recall or derivation, with no source opened.

Most physiology was measured on *Capitella* sp. I (= *C. teleta*), a temperate strain from Massachusetts/New Jersey, at 15–22 °C. Almost nothing was measured at 25 °C on tropical *Capitella*.

## Sources opened in full
| Key | Reference |
|---|---|
| LT00 | Linton DL, Taghon GL (2000) Feeding, growth, and fecundity of *Capitella* sp. I in relation to sediment organic concentration. Mar Ecol Prog Ser 205:229–240. doi:10.3354/meps205229 |
| RF08 | Ramskov T, Forbes VE (2008) Life history and population dynamics of the opportunistic polychaete *Capitella* sp. I in relation to sediment organic matter. Mar Ecol Prog Ser 369:181–192. doi:10.3354/meps07584 |
| G98 | Gamenick I, Vismann B, Grieshaber MK, Giere O (1998) Ecophysiological differentiation of *Capitella capitata* (Polychaeta). Sibling species from different sulfidic habitats. Mar Ecol Prog Ser 175:155–166. doi:10.3354/meps175155 |
| LG00 | Linke-Gamenick I, Vismann B, Forbes VE (2000) Effects of fluoranthene and ambient oxygen levels on survival and metabolism in three sibling species of *Capitella*. Mar Ecol Prog Ser 194:169–177. doi:10.3354/meps194169 |
| S98 | Selck H, Forbes VE, Forbes TL (1998) Toxicity and toxicokinetics of cadmium in *Capitella* sp. I: relative importance of water and sediment as routes of cadmium uptake. Mar Ecol Prog Ser 164:167–178. doi:10.3354/meps164167 |
| RG17 | Rakocinski CF, Gillam KB (2017) Temperature-modulated expression of allometric respiration strategies supports a metabolic scaling rule. Front Mar Sci 4:261. doi:10.3389/fmars.2017.00261 |
| M10 | Meyer NP, Boyle MJ, Martindale MQ, Seaver EC (2010) A comprehensive fate map by intracellular injection of identified blastomeres in the marine polychaete *Capitella teleta*. EvoDevo 1:8. doi:10.1186/2041-9139-1-8 (PMC2949861) |
| M15 | Meyer NP, Carrillo-Baltodano A, Moore RE, Seaver EC (2015) Nervous system development in lecithotrophic larval and juvenile stages of the annelid *Capitella teleta*. Front Zool 12:15. doi:10.1186/s12983-015-0108-y (PMC4498530) |
| SdJ21 | Seaver EC, de Jong DM (2021) Regeneration in the segmented annelid *Capitella teleta*. Genes 12:1769. doi:10.3390/genes12111769 (PMC8623021). Read with WebFetch, first 100k characters. |
| F00 | Frouin P (2000) Effects of anthropogenic disturbances of tropical soft-bottom benthic communities. Mar Ecol Prog Ser 194:39–53. doi:10.3354/meps194039. Abstract only. |

## 1. Body size, mass, carbon
| Quantity | Value | Source | Status | Temp | Where it comes from |
|---|---|---|---|---|---|
| Adult length | 20–40 mm | LT00, citing Grassle & Grassle 1976 | FULL (secondary) | culture | "Characteristic lengths are 20 to 40 mm and wet weights are on the order of 3 to 12 mg" |
| Adult length, *C.* sp. I cultures | 15–20 mm | G98, Table 3 | FULL | 18 °C culture | Table 3, "Body length (mm) … sp. I 15-20" |
| Adult wet mass | 3–12 mg | LT00 and G98 Table 3, both citing Grassle & Grassle 1976 | FULL (secondary) | — | as above |
| Dry mass vs body volume | DW (µg) = 150.9·BV (mm³) + 2.08 | S98, citing Forbes & Lopez 1987 Biol Bull 172:187 | FULL (secondary) | — | "BV was converted to dry weight according to Forbes & Lopez (1987): DW = 150.9BV + 2.08". This implies DW ≈ 0.15 × wet mass if 1 mm³ ≈ 1 mg. |
| Dry mass vs width | DW = 0.558·(width)^2.945, r² = 0.907 | LT00, eq. 1 | FULL | 15 °C | Units are not restated in the extracted text: probably mg and mm. |
| Adult dry mass (derived) | ≈0.45–1.8 mg | from 3–12 mg wet × 0.151 | ASSUMPTION (derived) | — | — |
| Carbon share of dry mass | not found for *Capitella*. Generic polychaete value ~0.40 | — | ASSUMPTION | — | No *Capitella* CHN data found. |
| Carbon per adult (derived) | ≈15–60 µmol C (≈25 µmol C for a 5 mg wet worm) | DW × 0.40 / 12.011 | ASSUMPTION (derived) | — | — |
| Segments | 9 thoracic + 45–55 abdominal | SdJ21 | FULL | lab | "nine thoracic segments followed by 45–55 abdominal segments" |

## 2. Reproduction and life cycle
| Quantity | Value | Source | Status | Temp | Where it comes from |
|---|---|---|---|---|---|
| Brood size | 30–400 eggs per brood | LT00, citing Grassle & Grassle 1976, Levin 1984, Eckelbarger 1986 | FULL (secondary) | — | "Females produce broods of 30 to 400 eggs" |
| Brood size and food | about 2.5× more embryos per brood in the richest vs poorest sediment | LT00 | FULL | 15 °C | "produced almost 2.5 times the number of embryos per brood" |
| Brood size and female age | last brood up to 75% smaller than first (1% and 3% TOM) | RF08 | FULL | 21 °C | "reduced by up to 75% between the first and last breeding attempt" |
| Egg size | ~260 × 180 µm | LT00 (secondary) | FULL (secondary) | — | "each measuring ~260 by 180 µm" |
| Egg volume (derived) | ≈4.4×10⁻³ mm³ (prolate ellipsoid) | from 260×180 µm | ASSUMPTION (derived) | — | — |
| Egg carbon | not found. Using the adult DW/BV ratio gives ≈0.67 µg DW and ≈0.27 µg C (≈22 nmol C); yolky eggs are probably denser | — | ASSUMPTION | — | Qian & Chia 1991/1992 (J Exp Mar Biol Ecol 148:11–25) measured egg energy, but I could not open it. |
| Larva length (*C.* sp. I) | ~210 µm (fixed for SEM) | G98, Table 3, citing Eckelbarger & Grassle 1987 | FULL (secondary) | — | Table 3, "Length … sp. I 210" |
| Female broods in a tube | yes; the tube is built and ventilated by the female | LT00; SdJ21 | FULL | — | "brooded in a tube created and ventilated by the female"; "The female remains in the tube as the embryos develop" |
| Brood duration, fertilization to larval emergence | ~9 d | SdJ21 | FULL | lab (19 °C in the Seaver lab, per M10/M15) | "emerges from the brood tube approximately nine days after fertilization" |
| Development rate | 1 stage per day; stage 9 (competent) at ~8–9 d | M15; M10 | FULL | 19 °C | "Each day of development at 19 °C coincides with a different stage"; "competent to metamorphose after another 3 to 4 days … at 19°C (stage 9)" |
| Larval type and planktonic time | non-feeding lecithotrophic larva; free-swimming "several hours"; competent almost immediately after release | G98 Table 3; LT00; RF08 | FULL | 21 °C (RF08) | "Free-swimming … Several hours"; RF08: "Within several to 24 h eggs hatched into larvae that settled" |
| Juveniles start feeding | ~1 d after metamorphosis | M15 | FULL | 19 °C | "juveniles begin feeding the first day after metamorphosis" |
| Juvenile to mature adult | ~8–10 wk | M15 | FULL | 17 °C | "takes approximately 8 – 10 weeks at 17 °C" |
| Generation time | 37–50 d | LT00, secondary | FULL (secondary) | 15 °C | "short generation time (37 to 50 d at 15°C)" |
| Generation time, generic | "six weeks" | JGI web page | ABS (snippet) | — | not a primary source |
| Interval between broods | ~1 brood per week | RF08 | FULL | 21 °C | "approximately 1 breeding attempt wk–1" |
| Reproductive period | 33 d (0.5% TOM) to 62 d (0.75% TOM) | RF08 | FULL | 21 °C | — |
| Age at maturity / first brood | values shown only in figures (RF08 Figs 2–3; axes 0–70 d) | RF08 | FULL (no numbers in text) | 21 °C | Maturity earlier in ≥0.75% TOM. |
| Lifespan | ~4–5 months in lab; no survivors after 162 d | SdJ21; RF08 | FULL | lab; 21 °C | "life span is approximately 4–5 months in laboratory cultures"; RF08: "until there were no remaining survivors (i.e. after 162 d)" |
| Sex system | Normally separate sexes. Males can become simultaneous hermaphrodites when females are rare, at low density or when isolated | LT00; RF08; SdJ21 | FULL | — | LT00: "Sexes are normally separate … homogametic males can subsequently develop into simultaneous hermaphrodites if females are rare". RF08: no hermaphrodites at ~10,000 m⁻². G98 Table 3 lists sp. I as "Mon-/dioecious". |
| Food threshold for reproduction | ≥0.5% TOM (2.5 mg C, 0.2 mg N per g DW sediment). Survival minimum 0.2% TOM (~1 mg C/g) | RF08 | FULL | 21 °C | "at least 0.5% TOM, 2.5 mg C g–1 … is necessary for Capitella sp. I to reproduce" |
| Food threshold (protein) | no reproduction below ~1–2 mg protein per g sediment | LT00 | FULL | 15 °C | from the abstract |
| Population growth | λ ≈ 1.8 per week at 0.5% TOM; higher at 1% TOM | RF08 | FULL | 21 °C | "growth rate of approximately 1.8 wk–1" |
| Max individual growth | ~22–23% d⁻¹ (dry mass) | LT00 | FULL | 15 °C | "plateau at ~23% d–1" |
| Juvenile growth | 30–36% d⁻¹ (body volume) | S98 | FULL | 22 °C | "average of 36.1 ± 5.5 and 29.5 ± 5.5 % d-1" |

## 3. Respiration
| Quantity | Value | Source | Status | Temp | Where it comes from |
|---|---|---|---|---|---|
| Standard respiration, *C.* sp. I | 9.23 ± 1.58 µmol O₂ g⁻¹ wet wt h⁻¹ (n = 10) | G98, Table 4 | FULL | probably 16 °C (incubation chamber; the respirometer bath temperature is not given in the extracted text; cultures at 18 °C) | "Average standard respiration rates … under normoxic conditions" |
| Standard respiration, *C.* sp. I | 7.67 ± 2.63 µmol O₂ g⁻¹ wet wt h⁻¹ (n = 9); 6.89 at 14 kPa; 3.28 at 4 kPa | LG00 | FULL | temperature in Table 2 not extractable; cultures at 15 °C | "standard oxygen consumption of Capitella sp. I in clean sediment under normoxia was 7.67 ± 2.63" |
| Same per dry mass (derived) | ≈50–60 µmol O₂ g⁻¹ DW h⁻¹ | ÷ 0.151 DW/WW | ASSUMPTION (derived) | ~16 °C | — |
| Oxyregulation | *C.* sp. I holds O₂ uptake steady down to ~8.4 kPa (~40% air saturation) | G98 | FULL | ~16 °C | "A significant decrease was measured below ambient oxygen tensions of 8.42 kPa" |
| Allometric VO₂ at 15, 20, 25 °C | VO₂ = 0.0096·W^b, with b = −0.7100 + 0.0038·DO − 0.0002·DO·T (DO in % saturation, T in °C). Worms 0.14–14.1 mg wet | RG17 | FULL | 15/20/25 °C | Stated units are "mg O₂/mg/h". **Caution:** for a 1 mg worm this gives ~300 µmol O₂ g⁻¹ h⁻¹, about 30× G98/LG00. Units are probably mis-stated, so do not use without checking. |
| Temperature effect on respiration strategy | oxyregulator at 15–20 °C, near-oxyconformer at 25 °C; ~30 °C called "near the upper thermal limit" | RG17 | FULL | 15–30 °C | "A shift of only 5 °C (between 20 and 25 °C) changed the aerobic respiration response … to a virtual oxyconforming strategy" |
| Q10 of respiration | not found | — | — | — | — |
| Q10 of feeding (fecal pellet production) | 2.49 (15–25 °C) | Forbes TL, Lopez GR (1987) Biol Bull 172:187–201, doi:10.2307/1541792 | ABS | 15–25 °C | "Fecal pellet production rate increased exponentially … between 15 °C and 25 °C, with an overall Q10 value of 2.49" |

## 4. Feeding
| Quantity | Value | Source | Status | Temp | Where it comes from |
|---|---|---|---|---|---|
| Mode | subsurface, head-down deposit feeder; lives in mucus-lined burrows; feeds on surface and near-surface sediment | LT00 (citing Levin 1984); RG17 | FULL | — | "Individuals live in mucus-lined burrows and feed on surface and near-surface sediment" |
| Egestion (≈ ingestion) rate | 18.8 ± 4.6 mg dry pellets per mm³ body volume per 5 d = ~3.8 mg sediment mm⁻³ d⁻¹ | S98 | FULL | 22 °C, worms 0.9–1.3 mm³ | "Capitella produced an average of 18.8 (± 4.6) mg pellets BV-1 during 5 d" |
| Same per dry mass (derived) | ≈25 mg dry sediment per mg worm DW per day (≈3.8 mg per mg wet) | ÷ 0.151 | ASSUMPTION (derived) | 22 °C | — |
| Size scaling of egestion | ∝ body volume^0.70 | Forbes & Lopez 1987 | ABS | 15–25 °C | "egestion rate scales as body volume to the 0.70 power" |
| Feeding vs food quality | feeding rate rises with protein from 0.2 to 4.7 mg/g, then flat up to 8.1 mg/g | LT00 | FULL | 15 °C | Abstract; the values are in figures only. |
| Feeding vs sediment N and O₂ | feeding rate set by sediment N; under low N and high O₂, less ingested sediment is converted to tissue | Forbes & Lopez (1990) L&O 35:1535–1544, doi:10.4319/lo.1990.35.7.1535; or a related J Mar Res paper (the snippet's attribution is uncertain) | ABS (snippet) | — | could not open (aslopubs behind Cloudflare) |
| Maintenance ration | 0.08 g N food d⁻¹ per g N of worm | Tenore KR, Chesney EJ (1985) L&O 30:1188–1195, doi:10.4319/lo.1985.30.6.1188 | ABS (snippet) | 20 °C | "Maintenance ration … at R:B = 0.08" |
| Absorption efficiency of organic matter / bacteria | **not found** for *Capitella*. For comparison, *Heteromastus filiformis* (a capitellid) C retention: 26% bacteria, 8% benthic algae, 4% detritus | search snippet; source not identified | ABS | — | not *Capitella* |
| Diet | bacteria, microalgae (diatoms), detritus; the type of organic matter strongly affects growth | LT00 (citing Tenore 1977–1983); MarLIN BIOTIC snippet | FULL / ABS | — | LT00: "both the type of organic matter and the absolute amount … influence growth and reproduction" |

## 5. Tolerance
| Quantity | Value | Source | Status | Temp | Where it comes from |
|---|---|---|---|---|---|
| Anoxia survival (mean) | 4.2 d for *C.* sp. I (2.2 d for *C.* sp. S) | G98 | FULL | 16 °C | "mean tolerance to anoxia varied between 2.2 (Capitella sp. S) and 4.2 d (Capitella sp. I)" |
| Anoxia + 760 µM sulfide, LT50 | 65 ± 6 h (*C.* sp. I) | G98 | FULL | 16 °C | "Capitella sp. I (LT50, high sulfide: 65 ± 6 h, n = 3), which was the most tolerant" |
| Hypoxia, settlement | hypoxia lowers larval settlement and growth | search snippet (FAO AGRIS record, BDE-47 study) | ABS | — | — |
| Temperature range | experiments at 15–25 °C; RG17 places the upper thermal limit near 30 °C. Peruvian *Capitella* sp. kept at 24–26 °C baseline, with mortality rising as temperature rose | RG17; snippet (Rev Biol Trop) | FULL / ABS | — | no CTmax value found |
| Ammonia tolerance | not found | — | — | — | — |
| Enrichment indicator | classic organic-enrichment / pollution opportunist with boom-bust dynamics (fish farms, oil spills, sewage) | RF08; LT00 | FULL | — | "shows boom-bust population dynamics in response to organic pollution" |

## 6. Movement and habitat use
| Quantity | Value | Source | Status | Where it comes from |
|---|---|---|---|---|
| Tubes / burrows | lives in mucus-lined burrows; brooding female in a tube | LT00 | FULL | see above |
| Burrowing depth | up to ~15 cm (everts its pharynx while feeding) | SeaLifeBase species summary | ABS (snippet, database) | not a primary measurement |
| Sediment used in respirometry | ~5 mm layer | RG17 | FULL | methods only, not a depth preference |
| Crawling speed | not found | — | — | — |
| Swimming / epitoky / swarming | no evidence of epitoky. Only the larvae swim (hours). Juveniles are "crawling" after metamorphosis | G98; M15 | FULL (absence of evidence) | M15: "metamorphose into crawling juvenile worms" |
| Night emergence | not found | — | — | — |

## 7. Densities and reef occurrence
| Quantity | Value | Source | Status | Where it comes from |
|---|---|---|---|---|
| Enriched sediment | 10⁴ to 10⁵ ind m⁻² | LT00, citing Grassle & Grassle 1974 and J. Grassle pers. comm. | FULL (secondary) | "densities on the order of 10^4 m–2 … to 10^5 m–2" |
| Maximum | up to 400,000 ind m⁻² (sewage outfall) | RF08, citing Méndez et al. 1997 | FULL (secondary) | "can reach densities of up to 400 000 m–2" |
| Remnant patches | <100 ind m⁻² | Tsutsumi H (1990), "Population persistence of *Capitella* sp. … on a mud flat subject to environmental disturbance by organic enrichment" (journal not confirmed from the snippet; I believe Mar Ecol Prog Ser 63, unverified) | ABS (snippet) | "very small patches with extremely low densities (< 100 ind. m-2)" |
| Lab density | ~10,000 worms m⁻² | RF08 | FULL | — |
| Coral reef sediment | Capitellid deposit feeders dominated enriched channel areas of the Tahiti lagoon. The genus *Capitella* is not named | F00 | ABS | "Deposit-feeding communities of capitellid polychaetes were dominant in the channel parts of the lagoon" |
| Hawaii reef flat | *C. capitata* plus nematodes associated with enrichment where abundant | SOEST report (snippet; host not reachable) | ABS | — |
| Reef aquaria (keeper report) | one Reef2Reef user thought a sand-bed worm was a capitellid ("bristleworm-like without bristles", detritus eater) | Reef2Reef thread "Bobbit and other Worms" (post 8112742) | ABS (search snippet; page returned 403) | **Keeper report, unverified ID.** No reefkeeping.com, reefbuilders or reefs.com article on *Capitella* was found. |

## 8. Taxonomy
| Item | Finding | Source | Status |
|---|---|---|---|
| *Capitella teleta* | described as the new name for *Capitella* sp. I: Blake JA, Grassle JP, Eckelbarger KJ (2009) Zoosymposia 2:25–53 | search snippets (mapress, GBIF, Plazi) | ABS |
| Name status | listed as a valid species in GBIF and NCBI Taxonomy (taxid 283909), which give *Capitella* sp. I as a synonym | search snippets | ABS |
| WoRMS | the WoRMS record itself was not reached; WoRMS-derived EOL text exists. **Accepted status in WoRMS not confirmed** | — | not found |
| *C. capitata* (Fabricius, 1780) | species complex; Blake (2009) restricts *C. capitata* s.s. to Arctic/subarctic waters, so tropical "*C. capitata*" records are unresolved members of the complex | Plazi / laji.fi snippets | ABS |
| *C. teleta* vs reef worms | *C. teleta* is a temperate–subtropical species (NE USA, Japan, Mediterranean per RG17). Reef-tank "Capitella" at 25 °C is probably a different, undescribed member of the complex | RG17 (range); inference | FULL (range) / ASSUMPTION (inference) |

## Not found
- Carbon share of dry mass and any CHN data for *Capitella* (assumed 0.40).
- Egg carbon or energy content (Qian & Chia 1991/1992 not openable).
- Q10 of respiration (only the feeding Q10 of 2.49, from an abstract).
- Absorption or assimilation efficiency of organic matter or bacteria for *Capitella* (Forbes & Lopez, Tenore, Lopez & Levinton full texts not reachable: aslopubs and Springer blocked).
- Ammonia tolerance (LC50), upper lethal temperature (CTmax).
- Any life-history data measured at 25 °C on tropical *Capitella*.
- Primary burrowing depth, crawling speed, night emergence.
- Densities in coral reef rubble, live rock or reef aquaria (only a capitellid family record from the Tahiti lagoon and one unverified hobbyist ID).
- The WoRMS record itself.
