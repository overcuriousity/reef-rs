// The restore list and the import's size limit (aquarium.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { MAX_IMPORT_BYTES, rowsOf, tooLarge } from "../client/js/aquarium.js";

test("copies_and_archive_are_one_list_newest_first", () => {
  const rows = rowsOf({
    copies: [{ day: 3, bytes: 10 }, { day: 5, bytes: 10 }],
    archive: [
      { id: "a", unix_s: 1_800_000_000, why: "NewAquarium", litres: 454.9, tank_day: 124, colonies: 2, run_in_unfinished: false },
      { id: "b", unix_s: 1_800_003_600, why: "AbandonedRunIn", litres: 97.2, tank_day: 9, colonies: 0, run_in_unfinished: true },
    ],
  });
  assert.deepEqual(rows.map((r) => r.kind), ["copy", "copy", "archive", "archive"]);
  assert.deepEqual(rows.map((r) => r.body), [{ copy: 5 }, { copy: 3 }, { archive: "b" }, { archive: "a" }]);
  assert.equal(rows[0].label, "Daily copy, tank day 5");
  assert.equal(rows[2].label, "Archived 2027-01-15 09:00 UTC: abandoned run-in, tank day 9, 97 litres (run-in unfinished)");
  assert.equal(rows[3].label, "Archived 2027-01-15 08:00 UTC: replaced by a new aquarium, tank day 124, 455 litres");
  assert.deepEqual(rows.map((r) => r.day), [5, 3, 9, 124]);
});

test("an_empty_answer_is_an_empty_list", () => {
  assert.deepEqual(rowsOf({ copies: [], archive: [] }), []);
  assert.deepEqual(rowsOf({}), []);
  assert.deepEqual(rowsOf(null), []);
});

test("an_unknown_reason_is_shown_as_it_came", () => {
  const [row] = rowsOf({ archive: [{ id: "c", unix_s: 0, why: "Other", litres: 1, tank_day: 0 }] });
  assert.ok(row.label.includes(": Other, tank day 0"), row.label);
});

test("a_file_over_64_mb_is_too_large", () => {
  assert.equal(MAX_IMPORT_BYTES, 64 * 1024 * 1024);
  assert.equal(tooLarge(MAX_IMPORT_BYTES), false);
  assert.equal(tooLarge(MAX_IMPORT_BYTES + 1), true);
});
