# Stage 3: animals sense depth and cross between the front and the rock layer when it is better there

Date: 2026-12-09. Branch `stage3`. Amends the framework design (section 4, motion), the swarm
rules design (section 2, Tisbe's rule) and replaces the owner's fixes (a) and (b) of 2026-12-09
(commit 18a2fe4). Decided by the owner in conversation on 2026-12-09.

## Why

After (a) and (b) the front layer held 0.2 % of the copepods: their rule could not sense the
other layer, never asked to cross, and the only rule moving them between layers sent them back
into the rock layer. The front sand stayed empty. The owner:

- any animal reaches any layer by its own means of movement, and crosses because it wants to,
  because it is better there; never by chance;
- every animal that moves senses x, y and depth;
- the rock is round (its top and its face are one surface, as since the face work); the sand is
  one bed across the front and the rock layer;
- depth inside a layer is drawn only: the page spreads the animals of a layer over its depth;
- a crossing is instant in the simulation; the page lets the animal travel fluidly out of its
  layer into the other at its place.

## Design

**The depth axis in the senses.** Frontwards and backwards mean the place at the animal's x and
y it could cross to (`senses::depth_place`): from the rock layer or the face, the front layer's
water or surface there; from the front layer, the rock layer's water or surface there, else the
rock's standable face behind it. Nothing before the front layer for the swarm (the glass is a
forager's) and nothing behind the rock layer. The swarm senses (`brain.rs`, 37 inputs):

- `SIN_TASTE_FRONT`, `SIN_TASTE_BACK`: the food there less the food where it stands;
- `SIN_LIGHT_FRONT`, `SIN_LIGHT_BACK`: the light there;
- `SIN_PREDATOR_Z`: the depth part of the way away from an animal that eats it, which is now
  also looked for in the layers it could cross to (one there within reach in x and y counts as
  at the boundary, author's call).

The forager (the trochus) already tastes frontwards and backwards; its inputs are unchanged, so
its fitted brains stay valid.

**Tisbe's rule.** On a surface by day it crosses to the place in front or behind where the food
is better by more than `TISBE_CROSS_GAIN` (0.1, author's call) of its saturation
`food / (food + food_half)`, the comparison of its search by staying. Escaping an animal that
eats it in the layer before or behind, it also crosses away from it. At night, rising and
drifting, it does not cross. Tisbe does not read the light in depth: no source for a light
preference by day was looked for; the input is there for rules that will.

**Crossing.** Asked (output 6 above 0.75 frontwards, below 0.25 backwards), an animal crosses at
once, at the same x and y, where a landing exists (`motion::landing`):

- swimming: into the other layer's water or onto its surface; from the front water before a
  standable face onto the face if it wants to hold;
- crawling: a front-layer surface ↔ a rock-layer surface (the sand bed, rock continuing into
  the front layer) or ↔ the face behind it; the face ↔ a front-layer surface at its foot;
- letting go of the face puts any animal into the front layer's water.

No current carries an animal between layers, and nothing crosses without asking.

**The back layer stays water only and closed to animals** (owner, 2026-12-09: nothing there
could be seen behind the rock). An animal already there (an old tank) can cross into the rock
layer. The overflow, in the back layer, therefore exports no animals.

**The page** already draws the way across: an animal's drawn depth moves from its old layer's
band to the new one's over the step with its x and y (`animalmotion.js`), and which pass it is
drawn in follows its depth of the moment (`animals.js`).

## Removed

- (a): a copepod letting go of the face is put into the rock layer's nearest water.
- (b): a copepod swimming free in front with rock water behind is put back into the rock layer.
- Landing on the face from the front water by holding alone, without asking.
- Crossing from the rock layer into the back layer.

## Check

Unit tests on tiny worlds (the senses, the rule, each landing, the closed back). Once, when done,
one on-demand side-world check (CLAUDE.md, stage 3's exception): the front layer's share of the
copepods and the snails, and that the copepods still grow. The share is not fixed in advance; the
owner judges it.
