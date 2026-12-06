# Sprite iteration: naturalism, detail and animation

Date: 2026-12-03. Status: second-pass artwork delivered and audited on 2026-12-06; final real-renderer acceptance remains pending.

## Quality bar

The first generated set is technically complete, but it is a first pass rather
than final art. The next iteration should look meticulously crafted, use
believable anatomy and motion, and remain attractive both at normal tank scale
and in the independently drawn detail sprites. More pixels alone are not
detail: use deliberate clusters, species-specific structures and clean
silhouettes rather than noise or uniform outlines.

The existing files in `assets/sprites/` are the baseline. Review sheets are in
`docs/art/review/`; sources are in `tools/sprite_art/`. Keep the brief's frame
counts, canvas sizes, transparency, colour limits and filenames unchanged
unless the art brief itself is revised.

## Main clownfish critique

- The body silhouettes are too round and geometric. Refine the tapered snout,
  forehead, belly, peduncle and fin attachment shapes from ocellaris references.
- The three white bars are too straight and regular. Give them organic,
  species-plausible edges and varying widths while preserving their identity at
  base size.
- Horizontal colour bands and regularly spaced scale dots look mechanical.
  Replace them with restrained clustered form shading and selective anatomical
  detail under neutral white light.
- Fin shapes and rays need more deliberate structure. Avoid the appearance of
  flat polygons with uniform dark outlines.
- Swimming currently reads mostly as tail movement. Add a coordinated,
  restrained body wave, changing peduncle shape and fin motion without moving
  the whole fish around its frame.

## Iteration sequence

1. Build a small reference board of real Amphiprion ocellaris side,
   three-quarter and front views, plus fin and mouth close-ups. Record the
   proportions used; do not copy aquarium lighting or water colour into the
   sprites.
2. Redraw one adult female side-view prototype and one juvenile prototype.
   Check species recognition from silhouette alone before adding the white
   bars. Approve the anatomy and cluster style before redrawing the whole set.
3. Apply the approved style to the six-frame female swim cycle. Sculpt each
   frame independently around a travelling body wave; keep the eye, head and
   frame origin stable and make the loop join cleanly.
4. Refine hover around pectoral-fin sculling rather than body translation.
   Refine the turn with consistent volume between side, three-quarter and
   front views. Give bite a readable jaw action, dart a tucked/extended
   contrast, rest slow relaxed fins and death an unambiguous belly-up pose.
5. Propagate the approved anatomy and motion to male and juvenile stages,
   preserving their different proportions. Draw base and detail versions
   independently; never resize one to produce the other.
6. Produce before/after review sheets and inspect every animation at actual
   base size and integer enlargement. Then test representative sprites under
   the real simulation lighting, since neutral-light review alone cannot prove
   the final in-tank appearance.

## Animation craft checklist

- Motion travels through the body and fins; it is not just a moving tail or a
  translated sprite.
- Head and eye remain stable unless the animal's anatomy requires movement.
- Fin motion has clear attachment points and does not flicker between unrelated
  shapes.
- Frame-to-frame silhouette changes are intentional and readable at base size.
- Loops have no positional jump, accidental pause or sudden change in volume.
- Detail frames add anatomical information, not merely more outline pixels.

## Acceptance criteria

Do not call the refinement finished until the fish look natural without relying
on their orange-and-white colour pattern, the detail artwork holds up in
close-up, all seven animations read clearly, and representative assets look
cohesive under the actual renderer. Regenerate all files and rerun the complete
87-file technical and glow-alignment audit after the visual changes.


## Second-pass delivery (2026-12-06)

The replacement drawing sources use reference-led anatomy, independently authored base/detail geometry, organic bar edges, clustered colour and coordinated body/fin poses. Female and juvenile prototypes were visually approved before the full set was propagated. All 42 clownfish, six Trochus and one copepod PNGs were regenerated and checked byte-for-byte against their sources.

Review material includes the source-attributed species boards, colour and silhouette prototypes, base/detail contact sheets, animation GIFs, before/after sheets and review-only blue/moon RGB multiplication. The lighting derivatives are explicitly approximations and are not runtime assets.

The remaining acceptance item is inspection of representative animal sprites under the real animal renderer when that renderer exists. The current review-only lighting previews do not claim to satisfy that final in-tank check.
