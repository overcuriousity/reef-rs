// A xenia is drawn as bright on the whole as its simulated colour says: the shading of its
// stalk and of its crown has a mean of one (xenia.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { drawTube, stalkLine, drawPolyp, crownLayout } from "../client/js/xenia.js";

// The mean shading factor over the pixels a drawing leaves on top.
function meanOf(draw) {
  const top = new Map();
  draw({
    put(x, y, z, tone, f, blend) {
      if (blend < 1) return;
      const k = `${Math.floor(x)},${Math.floor(y)}`;
      const b = top.get(k);
      if (!b || z > b[0]) top.set(k, [z, f]);
    },
  });
  let sum = 0;
  for (const [, f] of top.values()) sum += f;
  return sum / top.size;
}

test("a_stalk_and_a_crown_are_shaded_about_a_mean_of_one", () => {
  const line = stalkLine([[50, 80], [50, 70], [50, 60], [50, 50], [50, 40]]);
  const tube = meanOf((p) => drawTube(p, line, line.n, 3.3, 0, 7));
  assert.ok(Math.abs(tube - 1) < 0.1, `stalk ${tube}`);
  const crown = crownLayout(5, 3);
  for (const open of [1, 0.2]) {
    const mean = meanOf((p) => {
      for (const c of crown) drawPolyp(p, 50, 40, 0, -1, 3.3, c, open, 1, 0.3, 0);
    });
    assert.ok(Math.abs(mean - 1) < 0.1, `crown open ${open}: ${mean}`);
  }
});
