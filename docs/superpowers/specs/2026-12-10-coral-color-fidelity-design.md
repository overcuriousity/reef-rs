# Coral colour through photoacclimation and bleaching

## Context

Healthy Pocillopora in a brightly lit tank lose visible host colour after photoacclimation. The simulation's rule is not the immediate problem: `cell.pigment` is the symbionts' chlorophyll share, while the pink and green pigments belong to the host. The server instead sends `sym_c × pigment` as one `sym` byte (`crates/reef/src/serve/corals.rs`), and the client uses that product both for symbiont brownness and for host-versus-skeleton coverage (`crates/reef/client/js/coralscene.js`).

Consequently, a healthy patch with full symbiont density and pigment 0.23 is indistinguishable from a bleached patch with 23% symbiont density and full pigment. Both produce `sym` 59 and only 49.95% host coverage over the skeleton. The owner wants the rendered corals to represent reality: healthy corals retain visible colour under reef-tank lighting, bright-light acclimation reduces symbiont brownness, and actual symbiont loss makes tissue pale.

## Wire values and protocol

Advance the stream protocol from 11 to 12. Increase coral state from 20 to 21 bytes per patch, ordered as:

1. `ext`
2. `pulse`
3. `sym`: symbiont carbon per tissue area relative to the species' `sym_c_m2_max`, encoded 0–255 without the chlorophyll multiplier
4. `host`: unchanged host carbon encoding
5. `pigment`: the cell's chlorophyll share, encoded 0–255
6. 16 light bands, followed after all patches by the existing light-gain byte

Keeping the existing first four fields in place limits the change to inserting `pigment` before the light bands. Update the wire documentation, server encoder, client parser, fixtures, and protocol checks together. A state with the old length remains invalid rather than being guessed at. Saved world data and its format do not change.

The client keeps `sym` and `pigment` as separate arrays through parsing, state interpolation, and `Corals.at`. A change in either value invalidates cached coral colours. New shapes and timeline easing behave as they do now; no pigment history is invented for a patch that has no current state.

## Tissue colour

Change `tissueReflectance` to accept symbiont density and chlorophyll pigment separately. With `s = sym / 255` and `p = pigment / 255`, retain the existing display constants and formulas except for removing the conflation:

- host coverage over skeleton: `HOST_OVER_SKELETON + (1 - HOST_OVER_SKELETON) × s`
- symbiont cover: `SYMBIONT_COVER × s × p`

Thus full-density healthy tissue keeps full host coverage at every pigment level. Lower chlorophyll reduces only the brown symbiont contribution. Low symbiont density still reveals the pale skeleton, as bleaching should. Host reflectance and fluorescence continue to use host carbon and the form's own pigments, not symbiont chlorophyll.

Pass both values through every tissue-colour path: stony bodies and crust, xenia stalks and drifting pieces, and stony polyps. Store pigment beside the existing per-pixel symbiont channel. `POLYP_SYM` reduces only the polyps' symbiont density; their chlorophyll share remains that of the sampled tissue. Shop ghosts and other synthetic full-health colours use full density and full pigment.

Do not change photoacclimation, symbiont loss, host growth, light absorption, save migration, or any biological parameter for this correction.

## Rendered verification and calibration

First verify the corrected pipeline without retuning it. Render the same tank state before and after under identical lamp settings and compare healthy pink, green, and brown Pocillopora plus xenia. Include a controlled comparison of:

- full symbiont density with full pigment;
- full symbiont density with pigment 0.23;
- 23% symbiont density with full pigment.

The first two must retain their host colour identity and differ primarily in brownness. The third must be visibly paler and show more skeleton. In the actual tank view, healthy pink and green colonies must retain a visible hue under the current reef lighting rather than collapsing toward bare-skeleton white.

If the corrected real-tank render is still unnaturally pale, trace the remaining cause through host absorption, symbiont swatch, lamp spectrum, colour conversion, exposure, haze, and polyp/tip overlays before changing a value. Calibrate only the demonstrated cause, using measured evidence where available and the existing parameter documentation and changelog conventions. Do not add a saturation multiplier or another display-only colour boost that makes the picture disagree with the simulated materials. Any proposed change to a value shared with photosynthesis or light screening must be called out with its biological effect rather than treated as a harmless display tweak.

## Tests and completion

Use the existing Rust and client test suites in the project's required release mode.

- Server tests assert independent density and pigment bytes, including the two states that previously both encoded as 59, the shifted host/light positions, and the 21-byte state length.
- Client parser and interpolation tests assert that density and pigment survive independently and malformed old-length states are rejected.
- Reflectance tests assert that full density keeps host coverage at pigment 0.23, pigment changes only brown cover, and low density still exposes skeleton.
- Rendering tests cover stony tissue, xenia, and polyps with the new channel and demonstrate the healthy-versus-bleached distinction.
- Protocol tests and documentation use protocol 12 consistently.
- Run the normal `reef-core`, `reef`, and client suites. Exercise the actual browser rendering and inspect before/after screenshots; a compile or numerical unit test alone does not close the visual issue.
