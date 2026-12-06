# Technical check of the coral art for the view (base size)

Made with `python3 tools/check_coral_art.py` against `docs/art/sprite-brief.md`. It checks the
base-size files the client embeds: size, frame count (polyp strips 4 frames of 3 x 3, pulse
strips 6 and bud 3 of 12 x 12), at most 16 colours, no partial alpha, no empty frame, seamless
repeat of the repeating tiles (the largest luma step across the wrap, in tone steps: the
largest gap between neighbouring tones of the file's own palette; at most 1 passes), the xenia
frames' attachment pixel (bottom row opaque at column 6 only, in every frame), glow masks
covering only pixels the base covers, motes 1 to 3 px, swatches one flat colour.

The view works with the art as it is; these are notes for the artist, not changes made.

## Findings for the artist

- `pocillopora_pink_tissue_base.png`: the tile does not repeat seamlessly left to right. In rows
  12 and 13 the right edge (222, 158, 165) meets the left edge (183, 105, 124), the lightest and
  the darkest tone side by side (1.7 tone steps). The top and bottom edges match.
- `pocillopora_green_tissue_base.png`: the same, rows 12 and 13: right edge (157, 192, 119)
  against left edge (96, 145, 79) (1.8 tone steps). Top and bottom match.

Everything else passed: sizes and frame counts as in the brief for all tiles, tips, polyp
strips (both forms, all three leans), the skeleton tile, the xenia stalk, base and top pieces,
pulse strips and bud (the attachment is the single opaque pixel at column 6 of the bottom row in
all 21 frames), every file within 3 or 4 colours, the 8 motes (1x1 to 3x3), the 3 swatches (one
colour), and the green form's 9 glow masks (none covers a pixel the base leaves transparent).
Not checked by the script: that no stalk shows in the pulse frames, and how the pieces look
lit; those are for the review in the running tank (brief, Task 4).
