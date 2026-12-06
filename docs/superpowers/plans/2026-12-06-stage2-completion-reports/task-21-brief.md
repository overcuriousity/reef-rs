### Task 21: Selecting, removing, cutting

**Files:**
- Modify: `main.js`, `inspector.js`, `index.html`, `style.css`, `inspector.test.mjs`
- Consumes: `CoralScene.colonyAt`, `api.command({RemoveCoral})`, `api.cutStalk`

**Interfaces:**
- Produces: a click on a coral (not in Lens mode, not placing) selects it: an outline 1 px round its body and a small bar at the tank's top left with the species' name and, with the key, `Remove` and, for a xenia stalk, `Cut stalk`. Each asks once (`confirm`) with what happens ("Remove this coral from the aquarium?", "Cut this stalk off?"). The inspector's colony view opens from the bar's name as before. Clicking water deselects.

- [ ] **Step 1: Failing tests**: `clicking_a_coral_selects_it`; `with_the_key_remove_is_offered_and_sends_RemoveCoral_after_confirm`; `a_xenia_stalk_offers_cut_and_sends_CutStalk_with_its_index`; `declining_the_confirmation_sends_nothing`; `without_the_key_neither_is_shown`; `clicking_water_deselects`; `a_refusal_is_shown_in_the_bar`.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

