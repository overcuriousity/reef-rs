### Task 22: Panels without prose; the browser tests

**Files:**
- Modify: `index.html`, `controls.js`, `readouts.js`, `lens.js`, `sheets.js`, `style.css`, `crates/reef/client-tests/{browser,full,corals-browser,keeper-browser}.mjs`, `crates/reef/tests/client.rs`

- [ ] **Step 1: Remove** every `.note` paragraph and explanatory sentence in the Controls, Readouts, Lens and Species panels; where a note carried a fact, turn it into a label and value (for example "Key: this tab only"). A Node test `no_panel_holds_a_sentence` reads `index.html` and the panels' rendered text from each module's test fixture and fails on any text node inside a `.panel` with more than 6 words, confirmations excepted.
- [ ] **Step 2: Bring the four browser tests up to the new markup and picture**: dragging `#shop .card` into the tank places a coral; selecting and removing one; the canvas `data-*` attributes they read; a check at 390 × 844 that the tank is shown and no placing control exists.
- [ ] **Step 3: Run** the Node tests in the normal suite, then the four ignored browser tests once (`NODE_PATH=<playwright>/node_modules REEF_CHROMIUM=/usr/lib64/ungoogled-chromium/chromium-browser cargo test -p reef --release --test client -- --ignored`); expect PASS. Take screenshots of the tank by day, at dusk and at new moon from the browser test into `docs/art/review/` for the report. Commit.

