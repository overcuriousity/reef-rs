# The coral art in the running tank (C1)

The brief's Task 4: how the delivered base-size pieces read in the view, under the default lamp
and under moonlight. The file check (sizes, repeats, frames, masks) is in
`c1-technical-check.md` and is not repeated here. The view was not changed to hide anything
below.

**How this was judged.** A model looked at screenshots and at the coral scene's own picture (one
canvas pixel per art pixel, no scaling) and measured pixels; nobody looked at a real screen. The
tank was the reference tank (seed 7) set with 493 frags (pink and green Pocillopora, xenia, both
layers; every place a frag can stand), seen a few minutes after the frags were set, so only frags
were seen: no grown branch, no dead skeleton, no bleached colony. Colour, contrast and how the
moonlight feels on a real display **still need the owner's eye**.

Pictures beside this file, the same part of the tank in each:

- `c1-tank-lights.png`: from the top, noon (all four channels full), 18:00 (the three blue
  channels near full, white off), 18:40 (blues at 0.3), and 02:00 under the default moonlight at
  full moon, brightened 8 times (at its true brightness it is black on a screenshot: mean 0.7 of
  255). Art pixels shown 3 times as large.
- `c1-tank-zoom.png`: a pink and two green Pocillopora frags and two xenia crowns, noon left and
  18:00 right, 8 times as large.

## For the artist

- **Pocillopora tissue tiles (pink, green).** On a frag (13 cells, about 10 x 10 art pixels) the
  tile's pattern is not seen as a pattern: it reads as a mottled patch, which is fine. The pink
  form under this lamp reads mauve and lies close to the rock's violet; at noon the frags are told
  from the rock mostly by their outline and their tip. The green form reads teal and stands out.
  The seams found in the file check could not be seen at frag size. To look at again once a
  colony has grown branches.
- **Tips (tip, tip45).** A frag's single tip sits on its top and makes the frag a pointed blob
  ("a spiky ball") rather than a branch end. Readable as a coral, not yet as Pocillopora. Judge
  again on grown colonies, where tips end branches.
- **Skeleton tile.** Not seen: no dead or bleached colony in the tank, and a frag's inside is
  covered.
- **Polyp strips.** At 3 x 3 the extended polyps read as speckles over the tissue. On the green
  form they sparkle cyan (their glow masks, 8 to 14 of 36 pixels); on the pink form they are
  barely told from the tissue. Leaning and mirroring were not judged by eye.
- **Xenia stalk.** A frag's stalk is 4 rows (8 art pixels: the base and top pieces only, no tile
  rows) and is mostly hidden under the crown. The tile itself was not seen repeating.
- **Xenia crown (pulse strips).** Reads well: a feathery star, the brightest coral in the tank at
  noon and under blue (cream reflects every band). The pale cream turns lavender under this lamp,
  as it should. Whether the beat reads as pulsing needs a moving view: not judged from stills.
- **Xenia bud.** Seen in the small test tank, where xenia's polyps were 10 % out: a flat "T" on
  the stalk. Reads as a closed crown.
- **Motes.** Very few in a fresh tank: single pixels, hard to find. Not judged.
- **Glow masks (green form).** The tissue mask covers 5 of 256 pixels, so on a frag's tissue the
  glow is hardly seen; the polyps' masks carry it. Measured at noon: the glow changes 34 % of the
  green frags' pixels, by 57 on average (sum of the R, G, B steps) where it changes them. Under
  blue only it is the only green left in the picture. Visible; whether 5 tissue pixels in 256 is
  enough for a grown colony is the artist's call.
- **Under moonlight** (default levels at full moon) the tank is black at its true brightness.
  Brightened, the xenia crowns and the green form's sparkles carry the shapes; the pink form
  disappears. Owner's eye needed on a real screen.

## Not about the art (for the owner)

- A tissue patch whose face the simulation gives no light (one facing into rock) is drawn pure
  black, darker than the dim water beside it, and reads as a hole in the frag (one or two art
  pixels on many frags). True to the simulation; the light at a face may deserve a look.
- At noon the whole tank is violet-blue under the four-channel lamp, corals included.
