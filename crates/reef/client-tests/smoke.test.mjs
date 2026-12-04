// Gives the runner something to run until the view's own tests exist.
import { test } from "node:test";
import assert from "node:assert/strict";

test("one and one are two", () => {
  assert.equal(1 + 1, 2);
});
