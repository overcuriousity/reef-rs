# Quiet Instrument style guide

The tank is the brightest element. Controls are dark, square and quiet, with one-pixel frames and no decorative shadows. Desktop controls occupy right-side overlays. Phone controls use bottom sheets while quick readings remain visible above them.

## Palette

| Role | Hex |
|---|---|
| Room | `#05090A` |
| Panel | `#0D1416` |
| Panel alternate | `#142023` |
| Frame | `#536166` |
| Primary text | `#E5ECEB` |
| Muted text | `#93A3A6` |
| Active | `#A7D9CD` |
| Active dark | `#28473F` |
| Warning | `#D7B77A` |
| Danger | `#D0837A` |
| Black | `#000000` |

## Pixel type

The production mock-ups use Pillow 12.3's locally bundled default font through `ImageFont.load_default(size=...)`. The font mask is thresholded at 128/255 before colour is applied, so delivered text has no antialiased grey edge pixels. There is no downloaded font and no external runtime request.

Sizes are 11 px for metadata, 13 px for body/control text, 16 px for panel headings, and 12 px for compact phone controls. The mock-up heading uses 24 px. If the runtime introduces a font asset, it must preserve non-antialiased output and the same visual hierarchy.

## Controls

Panels use a `#0D1416` fill and one-pixel `#536166` square frame. Buttons have normal, hover, active, disabled and focus states shown in `style-sheet.png`. Active and focus use sea-green; disabled uses muted text without implying availability. Sliders, tabs and progress bars use the same frame and active colours.

Equipment icons have 2 px clear space at 16 x 16 and 4 px at 32 x 32. The two sizes are independently drawn. Icons are lamp, heater, skimmer, dosers, feeder, water changer and pumps.

## Layout and image treatment

Desktop mock-ups are 1920 x 1080; phone mock-ups are 390 x 844. Tank presentation uses whole-number nearest-neighbour scaling. Base and detail runtime sprites remain independently authored; mock-up scene scaling does not create a new runtime size.

All PNGs below this directory are design assets. This package does not integrate them into the browser client. Final appearance under Plan C's actual coral renderer is reviewed separately.
