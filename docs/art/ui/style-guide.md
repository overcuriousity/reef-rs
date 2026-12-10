# Quiet Instrument style guide

The tank is the brightest element. Controls are dark, square and quiet, with one-pixel frames and no decorative shadows. Desktop controls occupy right-side overlays. On phone-sized screens (`≤ 600 px`), all menus, panels and chrome are hidden so only the aquarium canvas is rendered.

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

## Type

The client uses system fonts only (`crates/reef/client/style.css`); there is no font asset and
no external request. Panels carry labels and values, no explanatory sentences.

## Controls

Panels use a `#0D1416` fill and one-pixel `#536166` square frame. Buttons have normal, hover, active, disabled and focus states shown in `style-sheet.png`. Active and focus use sea-green; disabled uses muted text without implying availability. Sliders, tabs and progress bars use the same frame and active colours.

## Layout and image treatment

Tank presentation uses whole-number nearest-neighbour scaling. `style-sheet.png` shows the
controls' states.
