# Web Interface Rework & Fixes, Design

Date: 2026-12-10. Brainstormed with the owner. Covers the reworked **Species** (living-tank summary) and **Shop** (searchable, retractable species catalog) panels, the leaner hidden-by-default **turbines**, **phone** aquarium-only mode, desktop **Quiet Instrument** polish, and all functional/data-wiring fixes identified in the web interface audit.

## Intent

Bring the browser interface up to the current stage 3 simulation (corals, copepod pools, trochus snails, front-glass films, turbines, moonlight) and the Quiet Instrument style guide. The **Species** panel becomes a live and 30-day ecological summary of everything living in the tank; the **Shop** panel becomes the searchable catalog of buyable species, their needs, and drag-to-place stocking; phones show only the tank without UI clutter; and all wiring, interaction, stacking, and rendering defects are fixed cleanly.

## Goals

1. **Species panel = living-tank summary:** Lists every living species/group in the tank (corals, animals including hidden pools, and microbial functional groups) with current numbers/biomass, daily metabolism, reproduction, wellbeing, and 30-day population growth & deaths.
2. **Shop panel = searchable, retractable catalog:** Search box + collapsible cards (retracted by default) covering both corals and sold animals (Trochus), showing each species' portrait/origin/care/needs/live tank checks and interactive place-fit check, with drag-to-place for key holders and read-only browsing for visitors.
3. **Complete server-to-client wiring:** Moonlight controls in Lamp, full Cell inspector (`pore`, `back`, `glass`, `copepods`), reachable coral patch inspector (`showPatch`), front-glass film in microbe layers, full Stage 2/3 event formatting & `RunIn` mode & corals/animals carbon & extra readings/charts in Readouts, and updated `diag.html` (protocol 11).
4. **Remove unused Animals overlay:** Drop `"animals"` from the Layers panel (keep click-to-inspect for individual animals).
5. **Fix all interaction & rendering bugs:** `#keyform` and `#storage-error` z-index + keyboard focus/Escape, Trochus click hit radius and occlusion behind foreground solids, clearing coral selection on animal/cell click, deduplicating Remove/Take out with proper auth/advice hooks, Xenia single-stalk outline (`hitStalk`), Shop animal drag preview & glass-placement hint, Lamp default sliders & strength output width, Fast forward `%` input listener, and NewTank 401 handling.
6. **Desktop Quiet Instrument polish & phone tank-only mode:** On phones (`≤ 600 px`), hide all menus, panels, quick readings, and controls so only the aquarium canvas renders. On desktop, fix `.panel.left` overlap, enforce sea-green active/focus states and square Quiet Instrument styling, clean up Aquarium file/timezone/restore controls, add zoom indicator/reset, and separate persistent viewer toggles (`brightness`, `pumps`) from transient Layers overlays.
7. **Leaner, smaller turbines hidden by default:** Redesign the stream turbine pixel art to be much smaller and leaner, and default `pumpsShown` to `false`.

## Non-goals

- Mobile/phone UI controls or bottom sheets (owner decision: phones show only the aquarium).
- Save-format migration (save format stays 18).
- Breaking wire-protocol changes (protocol stays 11; new HTTP endpoints and additive JSON fields are backwards-compatible).
- Simulation physics or biological parameter changes.
- Editing the full daily lamp schedule curve (beyond channel caps, strength, by-hand hold, and moonlight/lunar cycle).

## Anti-goals

- Breaking `prose.test.mjs` (UI labels stay concise labels/values; species care/origin prose comes from `sheet.toml` via the server, never hardcoded in JS).
- Scanning 30 full multi-megabyte JSONL log files on every browser request (must cache per completed tank day).
- Hardcoding animal species names or `"snails"` in Shop JS.
- Blurry/non-integer tank scaling or bright white UI controls competing with the tank.

## Constraints

- Build and test in release (`CLAUDE.md`); normal test suites stay under 8 minutes and use tiny unit worlds.
- Single embedded binary (`include_dir!("$CARGO_MANIFEST_DIR/client")`); no external fonts or CDN assets.
- All HTTP inspector/summary endpoints go through the existing `Api` rate-limited client budget (`QUESTIONS_PER_S = 2` client-side, `4/s` server-side) and server `Gate` limits (`MAX_ASKING`, `MAX_READING`).

## Approaches

### 30-day population history for the reworked Species panel

Considered:
- **A. Daily summary rows in `measurements-day-*.jsonl` + server per-day cache (Chosen by owner).**
  `LogWriter::record()` writes one compact `"kind": "species_day"` JSON line at each tank day boundary containing per-species counts, carbon, metabolism, reproduction, wellbeing, and daily births/deaths (corals, animals including hidden pools, and microbial groups). A new endpoint `GET /api/living` combines live `World` state with the last 30 tank days from the log (cached in memory per completed day, invalidated on rollback/import/new tank). For existing tank logs predating `"species_day"`, the server backfills corals and microbes retroactively from existing `corals`, `strains`, and `event` rows; animals accumulate daily going forward.
  *Trade-off:* Zero save-format change (stays format 18); fast cached reads; animal 30-day history starts accumulating from upgrade day on existing tanks.
- **B. Rolling 30-day ring buffer inside `World` (save format 19 + `v18.rs`).**
  Travels inside `.reef` exports even without log files, but requires bumping save format to 19, writing a new migration module, and still starts empty on upgraded tanks.

**Chosen: A (owner, 2026-12-10).**

## Design

### 1. Reworked Species panel (Living Tank Summary)

- **Endpoint:** `GET /api/living` (public question route, under `limit_questions`, reads `World` + cached 30-day log summary).
- **Per-species in-memory daily accumulators (not serialized; `#[serde(skip)]` or kept on `World` alongside existing `today`/`yesterday`):**
  To report accurate per-species daily metabolism, births, and deaths without changing save format 18:
  - Corals: track per-species `fixed_c`, `burnt_c`, `eaten_c`, `spawned`, `split`, `died` for today and yesterday (with `#[serde(skip)]` so bincode format 18 is untouched; tank-wide `Corals::today/yesterday` remain unchanged).
  - Animals: track per-species `born`, `died`, `caught`, `exported`, `burnt_c`, `settled`, `eggs` for today and yesterday (`#[serde(skip)]`; `eaten_c_by_species` already exists).
  - On day rollover (`FLOW_AT`), `today` rotates into `yesterday` and `LogWriter::record()` emits one `"kind": "species_day"` row once per tank day with all living species/groups:
    - **Corals** (one entry per coral species present or present in last 30 d):
      - Numbers: living colonies, dead colonies, fine cells / patches, total carbon (host + symbiont + reserve, mol C), skeleton (mol CaCO₃).
      - Metabolism (yesterday): `fixed_c`, `burnt_c`, `eaten_c` (mol C/d).
      - Reproduction (yesterday & 30 d): `spawned`, `split`, drifting pieces (`adrift`), `attached`.
      - Wellbeing (live): mean reserve share (%), mean stress, mean polyp extension (%), bleaching-stressed patch share (%).
      - Last 30 days: net carbon growth (mol C and %), net colony/cell change, colonies died (`CoralDied` + `PieceLost`).
    - **Animals** (one entry per animal species, e.g., *Tisbe*, *Trochus*):
      - Numbers: total real heads (visible + hidden in `pools` × `represents`), visible vs hidden breakdown where pooled, total carbon (mol C), drifting eggs/larvae count.
      - Metabolism (yesterday): `eaten_c`, `burnt_c` (mol C/d).
      - Reproduction (yesterday & 30 d): `born` (swarm young) / `eggs` + `settled` (foragers), brooding count.
      - Wellbeing (live): mean reserve share (%), mean harm.
      - Last 30 days: net head change (and %), total born/settled, total died (body + caught + exported).
  - **Microbes** (mutually exclusive functional groups so group biomasses sum to total microbial carbon, classified by precedence: `Shell` → **Diatoms**, else `Photo` → **Phototrophs**, else `Graze` → **Grazers**, else `AmmOx | NitOx` → **Nitrifiers**, else `Denit` → **Denitrifiers**, else `AerobicHet` → **Aerobic heterotrophs**, else **Other microbes** omitted when 0; author's call):
      - Numbers: active strain count, total biomass (mol C), open-water vs surface/film share.
      - Last 30 days: net biomass change (mol C and %), strains born (`Born`) and extinct/culled (`Extinct` + `Culled`).
- **30-day log cache:** Held in server state (keyed by log dir + `day`), storing parsed `SpeciesDay` summaries per completed tank day. When a day has a `"species_day"` row, use it directly; otherwise fall back once to aggregating that day's last `corals`/`strains` row and `event` rows (`CoralDied`, `CoralSpawned`, `CoralSplit`, `PieceAttached`, `PieceLost`, `Born`, `Extinct`, `Culled`). Only the current incomplete day is combined live from `World`. Cleared on tank replace/rollback.
- **UI (`#species` / `sheets.js`):**
  - Displays three concise sections: **Corals**, **Animals**, **Microbes**, each listing living entries with compact label/value blocks (numbers, metabolism, reproduction, wellbeing, 30-day delta & deaths).
  - Species with 0 live individuals and 0 recent activity are omitted (or collapsed if recently died out within 30 days so the keeper sees what vanished).
  - Refreshes when opened and periodically (e.g. every 10 s while open). No click-to-check-fit on the tank from Species anymore (that moves to Shop).

### 2. Reworked Shop panel (Searchable, Retractable Species Catalog)

- **Visibility (approved 2026-12-10):** Shop is visible to all visitors in `#menu` (read-only browsing of species catalog & needs without a key; drag-to-place and `Into: Front | Middle` toggle active only when unlocked with the key). Unauthenticated visitors see a clear, concise read-only indicator (`"Read-only · unlock to buy"`) so it is unmistakable they cannot buy or place livestock.
- **Layer selector cue (owner, 2026-12-10):** For authenticated key holders, the `Front | Middle` layer toggle shows a strong, unambiguous visual cue of the active layer (distinct sea-green filled active button + bold indicator text naming the active target, e.g. `Selected: Middle (rock)` vs `Selected: Front (foreground / glass)`).
- **Server API (`/api/species` and `/api/species/{name}`):**
  - Extend `species_list()` and `species()` in `inspect.rs` to include **both coral species and sold animal species** (e.g. `trochus`), distinguished by `"kind": "coral" | "animal"`.
  - For sold animals, `/api/species/{name}` returns `name`, `latin`, `kind: "animal"`, `origin`, `sheet` (from `animals/<name>/sheet.toml`: `summary`, `origin`, `care`), `represents`, `stock`, `suggested`, `needs` (diet, temperature range `temp_min`–`temp_max`, `o2_min`, `tan_tol`, `no2_tol`, `stocking_l_per_head`), and live `checks` (author's calls on thresholds):
    - `temperature`: `met` when `temp_min <= temp_c <= temp_max`.
    - `oxygen`: `met` when `o2 >= 2 * o2_min` (zero hypoxia stress, matching `species.toml`).
    - `ammonia` & `nitrite`: `met` when `tan <= min(advice.tan_limit, 0.1 * tan_tol)` and `no2 <= min(advice.no2_limit, 0.1 * no2_tol)` (safe reef thresholds rather than lethal `tan_tol`/`no2_tol`).
    - `food`: `met` when total edible grazeable film biomass above `graze_refuge` across reachable surfaces (`> 0`).
    - `stocking`: displayed in real heads (`current_heads / suggested_heads`, where both are `× represents`); `met` when `current_sim < suggested` (room to add another).
  - Remove hardcoded `"snails"` / `"Grazes rock, sand, glass"` strings from `shop.js`; all text comes from server data.
- **UI (`#shop` / `shop.js`):**
  - Top bar: **Search input** (`type="search"`, placeholder `"Search species..."`) filtering cards live by latin name, common/internal name, colour form, kind, origin, or diet/needs.
  - Key-holder layer toggle (`Into: Front | Middle`) with a short note when an animal card is dragged or expanded indicating `Front = front glass` for glass-walkers.
  - **Retractable accordion cards (collapsed by default; at most one expanded at a time — author's call):**
    - One collapsible row per buyable item (each coral species+form, and each sold animal species).
    - **Collapsed header:** Expand/collapse toggle (`aria-expanded="false"`), small crisp portrait thumbnail (or Trochus canvas/sprite preview for animals), title (`Latin, form` or `Latin`), and compact availability/fit pill (e.g. `Places: 42` or `Suggested: 15`). With the key, dragging can start directly from either the collapsed header or the expanded body.
    - **Expanded body:** Portrait, origin picture & text, summary, "How it lives here" care bullets with sources, live tank needs & `met now` / `not met now` checks, and (for corals) an explicit `"Check place"` toggle button (`aria-pressed`) so clicking the tank checks `/api/species/{name}/fit` only when toggled on (preventing accidental click-hijacking while browsing Shop cards — author's call).
    - **Animal drag preview:** Dragging a Trochus renders a translucent Trochus sprite ghost (`trochusSprite`) on the tank overlay at the target position + shows a verdict label (`Front glass`, `Middle`, or `no surface nearby` computed client-side within 4 fine cells from `scene.kinds`/`frontKinds` before drop).

### 3. Layers Panel & Display Toggles

- **Remove `"animals"` overlay** from `LAYERS` in `layers.js` (and `index.html`/tests). Keep `/api/layer/animals` removed or unused; the panel lists: `Light`, `Current`, `Phototrophs`, `Nitrifiers`, `Denitrifiers`, `Heterotrophs`, `Coral reserve`, `Coral stress`.
- **Front-glass film in microbe layers:** `layerImage()` in `layers.js` renders `answer.glass` (when non-empty) onto the overlay — e.g. toggling or blending glass tiles cleanly (or adding a `Glass` / `Rock & sand` sub-toggle when a microbe layer is active so glass tiles don't obscure rock films underneath; **author's call:** add a `Rock & sand | Front glass` sub-toggle for microbe layers, mirroring `Current`'s `All | Front | Rock | Back` depth toggle!).
- **Move persistent viewer toggles (`brightness`, `pumps`):** Add a compact `Display` section or bottom strip in `#layers` visually separated from the transient overlays (with capitalized labels `"Brightness"`, `"Turbines"` and a clear divider), OR keep them in `#layers` under a separate `"View"` heading so users see they persist after closing Layers. (**Author's call:** put `"View"` sub-heading with `"Brightness"` slider, `"Turbines"` checkbox, and `"Zoom"` indicator + reset button inside `#layers`, visually separated from `"Overlays"`.)

### 4. Lamp, Readouts, Inspector, & Diagnostics Wiring

- **Lamp (`lamp.js`, `controls.js`, `index.html`):**
  - Add a **Moonlight** section driven by `api/equipment`'s `moonlight` config and `SetMoonlight` command: toggle for **Lunar cycle** (`lunar: true/false`), start/end window (`HH:MM`), and channel levels (0–20 % cap per server validation).
  - When the lamp is on `"schedule"` (not held), initialize "By hand" sliders to the tank's current `frame.lamp` levels (instead of 100 %) and `time` slider to the tank's current local time of day.
  - Fix strength `<output>` width (`width: auto; min-width: 7em` or flex sizing) so `"1000 µmol/m²/s"` never overflows or collides with `Set`.
- **Readouts (`readouts.js`):**
  - Format every Stage 2 & Stage 3 event in `eventText()`: `CoralAdded`, `CoralRemoved`, `CoralDied`, `CoralGrew`, `CoralShrank`, `CoralSpawned`, `CoralSplit`, `CoralAttacked`, `SkeletonBecameRock`, `PieceLetGo`, `PieceAttached`, `PieceLost`, `AnimalAdded`, `AnimalRemoved`, `FlowRefreshed`, `PumpMoved` — concise labels/values (≤ 6 words to satisfy `prose.test.mjs`).
  - Handle `frame.mode.RunIn` in `modeText()` (e.g. `run-in: day N` or `run-in: failed`).
  - Include **corals** and **animals** carbon alongside microbial groups in the "Life, by carbon" bar and legend (requires adding coral & animal total carbon to the frame or reading from `/api/living`? **Author's call:** add additive fields `corals_c` and `animals_c` to `Frame::readings` or `Frame` under protocol 11 so Readouts renders it live every frame with zero extra HTTP requests).
  - Add `omega_arag` (aragonite saturation Ω), `pom_c` (particles), `drift_c` (drifting microbes), `moon_lit` (moonlight %), and `larvae_n` (larvae/m³) to Readouts values, and add `omega_arag` and `par_surface` to `CHART_FIELDS`.
- **Inspector (`inspector.js`, `main.js`, `inspect.rs`):**
  - **Cell inspector (`showCell`):** Render `pore` chemistry (concentrations in µmol/L / meq/L / mmol/L), `back` rock outline strains + hidden copepods, `glass` front-glass film strains, and `copepods` hidden pools (`young`, `adult`, carbon) whenever present in `/api/cell`.
  - **Coral patch inspector (`showPatch`):** Wire clicks on a coral while a Layer is active (or a `"Patch"` link/click) to open `inspector.showPatch(layer, x, y)` instead of silently opening the whole colony. Specifically: with no layer active, clicking a coral selects the colony and opens `showColony`; with a layer active, clicking a coral opens `showPatch` (which already has a button to jump to `showColony`!).
  - **Animal inspector (`renderAnimal`):** Keep it lean and accurate; fix `takeOutAnimal` to wire `onAccepted` and `onRefused` (401 forgets key, success refreshes advice), and expose live forager inputs/outputs in `/api/animal/{id}` (top active senses & outputs) if lightweight.
  - **Deduplicate Remove / Take out:** Remove the duplicate `Take out` button from `renderColony()` in `inspector.js` (keeping `#selection`'s `Remove` and `Cut stalk` bar as the single coral removal control, and keeping `Take out` in `renderAnimal` for foragers since animals don't use `#selection` — and fix the duplicated `dataset.i` line).
  - **Clear coral selection on animal click:** In `main.js`, call `selection.select(null)` before `inspector.showAnimal(...)` so the old coral outline and `#selection` bar disappear immediately.
- **`diag.html`:** Update `PROTOCOL` from `4` to `11`, handle `NoTank` / `RunIn` modes, and display `back`, `glass`, and `copepods` in `cellText()`.

### 5. Interaction & Rendering Bug Fixes

- **Trochus hit-testing (`animals.js`):** Pass per-animal hit radius (or sprite bounding box check when an animal is drawn as a sprite, e.g. checking `sprite.px` around its drawn anchor `(x - ax, y - ay)` within 2 px margin) instead of `PICK_PX = 2` on the anchor point alone.
- **Trochus occlusion (`animals.js`):** In `drawSprite()`, pass `hidden` and skip individual sprite pixels occluded by foreground rock/corals at `d` (using `hidden(px + 0.5, py + 0.5, hideDepth)`), so snails crawling behind rock or foreground corals are properly occluded.
- **Xenia single-stalk outline (`ghost.js`, `main.js`):** When a specific stalk is selected (`selection.pick.stalk !== null`), `outlineImage` uses `cs.hitStalk` to outline just that stalk (falling back to `hitColony` when a stony coral or colony-level selection is active).
- **Fast forward custom `%` listener (`fastforward.js`):** Add `pct.addEventListener("input", () => this.update())`.
- **NewTank 401 handling (`newtank.js`, `aquarium.js`):** Pass `onRefused` to `NewTank` so 401 on `api/layout` or `api/tank/new` triggers `key.refused(err)`.
- **Zoom indicator & reset (`view.js`, `main.js`, `index.html`):** Display a subtle `2×`…`6×` badge (clickable to reset to `1×`) near the corner when zoomed > 1×, plus zoom controls in the View section.

### 6. Turbines Redesign

- **Hidden by default (`main.js`, `index.html`):** Default `pumpsShown` to `false` unless `localStorage.getItem("reef.pumps") === "on"`. Set `<input type="checkbox" data-view="pumps">` unchecked by default.
- **Leaner, much smaller sprite (`pumps.js`):** Replace the bulky `60 × 34` art-pixel (9 cm × 5 cm) cylinder + heavy cage with a compact, low-profile nano-wavemaker silhouette roughly **`26 × 14` art pixels** (~3.9 cm × 2.1 cm): slim 2 px glass magnet mount, short tapered motor pod, clean narrow outlet shroud with subtle dark-grey shading and a small crisp spinning impeller inside.

### 7. Desktop Quiet Instrument Polish & Phone Tank-Only Mode

- **Phone mode (`@media (max-width: 600px)` in `style.css` + JS gating in `main.js`):**
  - Hide `#menu`, `.panel`, `#keyform`, `#hover`, `#selection`, and `#zoom-badge` on `≤ 600 px` so only the aquarium canvas renders (keeping `#status` and `#caption` visible when non-empty so `NoTank` / `RunIn` / connection loss never render a blank black screen — author's call).
  - In `main.js`, watch `window.matchMedia("(max-width: 600px)")`: on phone widths, ignore canvas tap selection/inspection (leaving pan/drag intact) and close any open menu panel, active layer, inspector, or coral selection on transition into phone width so no hidden 1 Hz polling or undismissable outlines run in the background.
  - Update `docs/art/ui/style-guide.md` to document phone tank-only mode.
- **Stacking (`z-index`) & `#keyform`:**
  - Establish a clean z-index hierarchy: `#tank` (0), `#hover` / `#caption` (10), `#selection` (15), `.panel` (20), `#menu` (30), `#keyform` (35), `.ghost-label` (40), `#storage-error` (50).
  - Opening `#keyform` closes any open menu panel (or sits cleanly above it), focuses the password input, and closes on `Escape`.
- **Inspector `.panel.left` positioning:** Dynamically compute `.panel.left`'s `top` in `placeCorner()` (below `#hover` and `#selection`) instead of hardcoding `top: 128px`, preventing overlap when the lamp sits above the tank.
- **Quiet Instrument visual consistency (`style.css`):**
  - Replace bright white active buttons in `#layers` (`#e8e8e8` / `#111`) with sea-green active styling (`#28473f` / `#a7d9cd` / `#e5eceb`).
  - Change `:focus-visible` outline from blue `#6aabf1` to sea-green `#a7d9cd`.
  - Remove `border-radius` and decorative `text-shadow` on UI plates (`#hover`, `#selection`, `.ghost-label`, `.bar`, `.swatch`), giving them square 1px `#536166` frames and `#0d1416` / `rgba(13, 20, 22, 0.9)` fills.
  - Standardize palette colors (`#e5eceb` primary text, `#93a3a6` muted, `#a7d9cd` active/chart line, `#d7b77a` warning, `#d0837a` danger).
  - Style Aquarium's file picker (`::file-selector-button` in Quiet Instrument dark button style), fix the `Time zone` row layout + add a `"Local"` button that fills `-new Date().getTimezoneOffset()` (displayed in UTC±HH:MM or hours/minutes cleanly), and align Restore list items as flex rows (`label` + right-aligned `Restore` button).

## Left to the Builder

- Exact pixel coordinates of the `26 × 14` turbine sprite (verified visually in tests/screenshots).
- Exact JSON field naming inside `"species_day"` log rows and `/api/living` payload, kept consistent with `wire.rs` conventions.
- Exact formatting of the concise labels in `Species`, `Shop`, and `Readouts` so every string satisfies `prose.test.mjs` (`≤ 6` words for static UI labels).
- Updating existing Rust and JS unit tests (`client-tests/*.test.mjs`, `crates/reef/tests/`) and adding new unit tests for `/api/living`, `species_day` logging/caching, searchable retractable Shop, Moonlight controls, Trochus hit-testing/occlusion, `hitStalk` outline, and `eventText`.
