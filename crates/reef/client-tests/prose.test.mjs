// The panels hold labels and values, no sentences (the owner: no prose in menus and panels).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { explain } from "../client/js/controls.js";
import { eventText, modeText } from "../client/js/readouts.js";
import { sheetRows, fitRows } from "../client/js/sheets.js";

const here = new URL("../client/", import.meta.url);
const MOST_WORDS = 6;
const DIALOG_WORDS = 24;
const words = (text) => text.trim().split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length;

// The text nodes of the page's panels: [panel, text]. A confirmation's line (`.result`, the
// status of what was just done) is excepted.
function panelTexts(html) {
  const out = [];
  const panel = /<section id="([^"]+)" class="panel[^"]*"[^>]*>([\s\S]*?)<\/section>/g;
  for (const [, id, body] of html.matchAll(panel)) {
    for (const [, text] of body.matchAll(/>([^<>]+)</g)) if (text.trim()) out.push([id, text.trim()]);
  }
  return out;
}

// The text a panel's module writes itself: its string and template literals, a `${...}` counted
// as one word. What is asked in a dialog (`confirm(`, and lines with a blank line written in
// them) is held to DIALOG_WORDS by `dialogTexts`; excepted are the reason given with a thrown
// error and what is returned (`explain`'s answers are checked below).
function writtenTexts(source) {
  const out = [];
  let excepted = 0;
  let explaining = false;
  source.split("\n").forEach((line, i) => {
    const code = line.trim();
    if (code.startsWith("//")) return;
    if (/^export function explain\(/.test(line)) explaining = true;
    else if (line === "}") explaining = false;
    if (explaining) return;
    if (/\bconfirm\(/.test(code)) excepted = 1;
    const skip = excepted > 0 || /throw new |return ["`]|case \d+:|\\n\\n/.test(code);
    // (a dialog's question runs to the line that closes the call)
    if (excepted > 0 && /\);\s*$/.test(code)) excepted = 0;
    if (skip) return;
    for (const m of code.matchAll(/"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\\n]|\\.)*)`/g)) {
      const text = (m[1] ?? m[2]).replace(/\$\{[^}]*\}/g, "X");
      if (/^[#.\[]|^[a-z-]+$|[=<>{}]|^M /.test(text)) continue;
      out.push([i + 1, text]);
    }
  });
  return out;
}

// What a module asks in its dialogs: each line that writes one, its literals together.
function dialogTexts(source) {
  const out = [];
  for (const [, code] of source.matchAll(/(?:\bconfirm\(|\bact\(|const text = )([\s\S]*?);\n/g)) {
    const text = [...code.matchAll(/"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\\n]|\\.)*)`/g)].map((m) => m[1] ?? m[2]).join(" ");
    if (text.includes("?")) out.push(text.replace(/\$\{[^}]*\}/g, "X").replace(/\\n/g, " "));
  }
  return out;
}

test("no_panel_holds_a_sentence", () => {
  const html = readFileSync(new URL("index.html", here), "utf8");
  const texts = panelTexts(html);
  const dialogs = [];
  assert.ok(texts.length > 20, "the page's panels were read");
  for (const [id, text] of texts) assert.ok(words(text) <= MOST_WORDS, `#${id}: "${text}"`);
  for (const name of ["controls.js", "readouts.js", "layers.js", "sheets.js", "inspector.js", "shop.js", "aquarium.js", "newtank.js", "runin.js", "key.js", "lamp.js", "care.js", "advice.js", "fastforward.js"]) {
    const source = readFileSync(new URL(`js/${name}`, here), "utf8");
    dialogs.push(...dialogTexts(source));
    const written = writtenTexts(source);
    assert.ok(written.length > 0, `${name} was read`);
    for (const [line, text] of written) assert.ok(words(text) <= MOST_WORDS, `${name}:${line}: "${text}"`);
  }
  assert.ok(dialogs.length >= 8, `the dialogs were read: ${dialogs.length}`);
  for (const text of dialogs) assert.ok(words(text) <= DIALOG_WORDS, text);
});

test("what_the_panels_say_of_the_tank_is_short", () => {
  const said = [
    eventText({ Born: { id: 7, parent: 3, step: 100, abilities: 1 } }),
    eventText({ Extinct: { id: 12, step: 100 } }),
    eventText({ Culled: { id: 9, step: 100 } }),
    eventText({ PolypTorn: { parent: 4, piece: 9, step: 10 } }),
    eventText({ CoralAttacked: { attacker: 21, victim: 2, step: 10 } }, new Map([[21, 4]])),
    eventText({ Command: { step: 1, text: "SetSchedule(Schedule { points: [(0, [0.0, 0.1])] })" } }),
    ...[0, 401, 409, 413, 429, 503, 500].flatMap((s) => [explain(s, "why"), explain(s, "why", true)]),
    modeText({ mode: "Live" }), modeText({ mode: { FastForward: { done: 8640, total: 86400 } } }),
  ];
  const needs = { par_min: 104, par_stress: 314, flow_min: 0.12, flow_grow: 0.13, temp_max_c: 30, omega_min: 2.5, feeds_on: ["particles"] };
  const checks = ["light", "current", "temperature", "saturation", "food"].map((need) => ({ need, met: true, value: 1.5, places: 10 }));
  for (const r of sheetRows({ needs, checks, places: { standable: 6354 } })) said.push(r.value, r.note);
  for (const [label, value] of fitRows({ can_place: true, par_noon: 240, light: "ok", flow_m_s: 0.2, flow_grow: 0.3, flow: "ok" })) said.push(label, value);
  for (const text of said) assert.ok(words(String(text)) <= MOST_WORDS, `"${text}"`);
});
