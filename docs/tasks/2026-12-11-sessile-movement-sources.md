# How far the sessile cast moves: Aiptasia, the encrusting sponge, xenia (sourced numbers)

Compiled 2026-12-11 for patch 4. Only part of the literature could be read from the session: the
Springer pages are behind a login, and PubMed, Europe PMC and the authors' PDF hosts were not
reachable. Each number says how it was read.

**Access key:** FT full text opened; ABS abstract opened; SNIP seen only in a search snippet (the
citation is real, the text was not opened); DERIVED my arithmetic from sourced numbers.

## Aiptasia, *Exaiptasia diaphana*: creeps on its pedal disc

| Number | Source | Access |
|---|---|---|
| Fed: 4.88 ± 1.16 movements a week, 15.75 ± 6.32 mm per movement | Bedgood SA, et al. (2020) Nutritional drivers of adult locomotion and asexual reproduction in a symbiont-hosting sea anemone *Exaiptasia diaphana*. Mar Biol 167. doi:10.1007/s00227-020-3649-3 | SNIP |
| Starved: 16.25 ± 2.65 movements a week, 39.46 ± 6.97 mm per movement; starved animals' paths longer | Bedgood et al. 2020 | SNIP |
| Fed about 77 mm a week (about 11 mm a day, about 3–4 fine cells of 3 mm); starved about 640 mm a week (about 90 mm a day) | from the two rows above. Path length in a lab dish, not net displacement; the observation window was not seen | DERIVED |
| Starved cold-shocked anemones produced more pedal lacerates than fed ones; whether feeding alone changes the laceration rate is contradictory between sources | Bedgood et al. 2020; Wikipedia "Pedal laceration" | SNIP |
| High light suppresses locomotion in symbiotic Aiptasia; aposymbiotic animals move with higher probability at any light and with weaker direction | Strumpen et al. (2022) High light quantity suppresses locomotion in symbiotic Aiptasia. Symbiosis. doi:10.1007/s13199-022-00841-4 | SNIP |
| Symbiotic anemones moved toward white light 82 % of the time; aposymbiotic movement random | Photo-movement in the sea anemone Aiptasia influenced by light quality and symbiotic association (Coral Reefs, doi:10.1007/s00338-019-01866-w) | SNIP |
| Negative phototaxis only under blue light; none under UV, green, red | Negative phototaxis in the photosymbiotic sea anemone Aiptasia… Sci Rep (2023), PMC10587101 | SNIP |
| "*Exaiptasia* anemones rarely perform detachment and pedal locomotion, but rather the ejection of acontia" (six animals; no rates) | Lam et al. (2017) PeerJ 5:e2996, PMC5322752 | FT |

Reading for the design: creeping is real and driven by hunger, light and symbiont state. Detaching
and drifting is reported as rare. The tank's lamp is blue, so the 2023 result matters. To read
when a host allows: Bedgood 2020 full text (observation window, spread between animals), Strumpen
2022 (rates against light).

## Encrusting sponge, *Halisarca caerulea* (deferred by the owner, 2026-12-11)

| Number | Source | Access |
|---|---|---|
| Sponges crawl up to 160 µm/h (about 4 mm a day), traced on aquarium walls; displacement by the crawling of cells of the sponge's lower surface; *Haliclona loosanoffi* and *Ephydatia fluviatilis* named | Bond C, Harris AK (1988) Locomotion of sponges and its physical mechanism. J Exp Zool 246:271–284. doi:10.1002/jez.1402460307 | SNIP (abstract text) |
| *Leucosolenia botryoides*: outward movement 25–130 µm/h | Bond (later study) | SNIP |
| About one fine cell (3 mm) a day at most | from Bond & Harris | DERIVED |
| *H. caerulea*: very high cell proliferation, cell cycle about 5.4–6 h, massive shedding of cells into the excurrent canals, little apoptosis; turnover mostly in choanocytes | de Goeij JM, et al. (2009) Cell kinetics of the marine sponge *Halisarca caerulea* reveal rapid cell turnover and shedding. J Exp Biol 212:3892–3900 | SNIP |

Not found: any observation of whether *H. caerulea* crawls. Its tissue turnover is the sponge loop
(the shed cells become detritus), not movement. A crawling rate for it would be an assumption.

## Xenia: left as built (owner, 2026-12-11)

- Benayahu Y, Loya Y (1985) Settlement and recruitment of a soft coral: why is *Xenia
  macrospiculata* a successful colonizer? Bull Mar Sci 36:177–188 (SNIP/ABS): colonies migrate
  from crowded patches into vacant space nearby and divide by fission. No speed was seen.
- The code already follows this by growth: `coral::soft::reshape` starts new stalks at the least
  crowded free foot within `spread_cells` (8 fine cells, an assumption) and gives up the most
  crowded stalk first; broken stalks drift (`coral/drift.rs`). A colony does not glide on its base
  and moves only while its tissue grows or shrinks.
