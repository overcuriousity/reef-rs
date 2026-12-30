// The page's entry module: the stream feeds the tank, the tank the scene, the scene the canvas.
//
// The lamp above the tank needs each channel's spectrum and strength, which the stream does
// not carry: they are asked for once per tank from `api/equipment`, and again, ever later
// (scene.js: lampRetryS), while the answer is missing (the server allows each client only a
// few questions a second). Until they are known no lamp is drawn. A reconnect to the same
// tank asks nothing and changes nothing on the screen (protocol.js: PerTank). The question
// goes through the page's one Api (its budget of questions) and is not asked while the stream
// is not live.
//
// Each tank gets a coral scene (coralscene.js): the scene's picture with the front layer's
// sand and rock and the corals, fed from the Tank's coral pictures and colony rows through a
// Corals (corals.js) by a CoralFeed, which holds new shapes back until their state has come
// and resets the corals when the step went back. The corals are drawn from the
// coral art (sprites.js), loaded once for the page from `sprites/` beside it. Until it has
// loaded, and while it fails to load (asked for again after lampRetryS, as the lamp is), the
// coral scene draws no corals; the front layer is drawn all the same.
//
// Over the canvas lies page text: the menu and its panels (menu.js, readouts.js, sheets.js),
// the inspector (opened by a click with a layer shown, or from the selected coral's bar), the selected coral's
// bar and under it the quick readings on the tank's top left corner (the readings seen with
// the menu), the storage error's red line. Over the tank's picture lie the frag being placed
// and the selected coral's outline (ghost.js).
//
// Test hook: `?adapt=D` (a number from 0 to 1) sets the degree of the eye's adaptation to the
// lamp for this page in place of the palette's ADAPTATION, so screenshots at several degrees
// can be compared. Nothing else reads the query.

import { Api } from "./api.js";
import { Aquarium } from "./aquarium.js";
import { captionOf } from "./runin.js";
import { FINE_PX, Shop, placeUnder } from "./shop.js";
import { sendCommand } from "./controls.js";
import { Presence } from "./presence.js";
import { ghostImage, outlineImage } from "./ghost.js";
import { makeReflectance } from "./colour.js";
import { Key } from "./key.js";
import { Lamp } from "./lamp.js";
import { AdviceSource, anyDue } from "./advice.js";
import { Care } from "./care.js";
import { FastForward } from "./fastforward.js";
import { coralSceneOf, materialsOf } from "./coralscene.js";
import { CoralFeed, Corals } from "./corals.js";
import { Inspector, Selection, patchCellUnder } from "./inspector.js";
import { Layers, isClick, cellUnder } from "./layers.js";
import { Menu, entriesShown } from "./menu.js";
import { PROTOCOL, Tank, PerTank } from "./protocol.js";
import { Readouts, showQuick, groupName } from "./readouts.js";
import { Scene, lampColours, lampChannelsOf, lampRetryS, channelLight } from "./scene.js";
import { nightWeight, lampShare, channelLuminances } from "./night.js";
import { Sheets } from "./sheets.js";
import { Sprite, loadSprites, materialOf } from "./sprites.js";
import { connect } from "./stream.js";
import { View } from "./view.js";
import { tileTints } from "./glass.js";

const canvas = document.getElementById("tank");
const statusLine = document.getElementById("status");
const hover = document.getElementById("hover");
const storageError = document.getElementById("storage-error");
const view = new View(canvas);
// the viewer's brightness (Layers panel): picture only, kept in this browser
{
  const slider = document.querySelector('[data-view="brightness"]');
  const shown = document.querySelector('[data-view="brightness-value"]');
  const apply = (percent) => {
    slider.value = String(percent);
    shown.textContent = `${slider.value} %`;
    view.setBrightness(Number(slider.value) / 100);
  };
  let kept = 100;
  try {
    kept = Number(window.localStorage.getItem("reef.brightness")) || 100;
  } catch {
    // no storage (private window): the brightness is not kept
  }
  apply(kept);
  slider.addEventListener("input", () => {
    apply(slider.value);
    try {
      window.localStorage.setItem("reef.brightness", slider.value);
    } catch {
      // not kept
    }
  });
}
// whether the stream turbines are drawn (Layers panel): hidden by default, kept in this browser
let pumpsShown = false;
{
  const box = document.querySelector('[data-view="pumps"]');
  try {
    pumpsShown = window.localStorage.getItem("reef.pumps") === "on";
  } catch {
    // no storage (private window): hidden by default
  }
  box.checked = pumpsShown;
  box.addEventListener("change", () => {
    pumpsShown = box.checked;
    try {
      window.localStorage.setItem("reef.pumps", pumpsShown ? "on" : "off");
    } catch {
      // not kept
    }
    if (shown && shown.coralScene) {
      shown.coralScene.showPumps(pumpsShown);
      view.draw();
    }
  });
}
// zoom indicator/reset badge and View panel zoom readout
{
  const zoomBadge = document.getElementById("zoom-badge");
  const zoomValue = document.querySelector('[data-view="zoom-value"]');
  const zoomReset = document.querySelector('[data-view="zoom-reset"]');
  const syncZoom = (z) => {
    const zoomed = z > 1;
    if (zoomBadge) {
      zoomBadge.hidden = !zoomed;
      zoomBadge.textContent = `${z}× · Reset`;
    }
    if (zoomValue) zoomValue.textContent = `${z}×`;
    if (zoomReset) zoomReset.disabled = !zoomed;
  };
  view.onZoom = syncZoom;
  syncZoom(1);
  if (zoomBadge) zoomBadge.addEventListener("click", () => view.resetZoom());
  if (zoomReset) zoomReset.addEventListener("click", () => view.resetZoom());
}
const tank = new Tank();
// relative to this page, like the stream
const api = new Api(location.href);
const readouts = new Readouts(document.getElementById("readouts"), api);
const key = new Key(document.querySelector('[data-k="lock"]'), document.getElementById("keyform"), api);
const keyNow = () => key.key;
const refused = (err) => key.refused(err);
const lamp = new Lamp(document.getElementById("lamp"), api, keyNow, refused);
// the keeper's advice, read while the key is held (advice.js); Care shows it, and its menu
// entry carries a mark while something is due
const advice = new AdviceSource(api, keyNow);
const care = new Care(document.getElementById("care"), api, keyNow, refused, advice);
// a turbine set in the Care panel turns at its new speed in the picture
care.onEquipment = (e) => showTurbines(shown, e);
const fastForward = new FastForward(document.getElementById("fastforward"), api, keyNow, refused, advice);
advice.onChange = (a) => {
  care.showAdvice(a);
  fastForward.show(a, null);
  const entry = document.querySelector('#menu button[data-panel="care"]');
  entry.classList.toggle("due", anyDue(a));
  entry.setAttribute("aria-label", anyDue(a) ? "Care, advice due" : "Care");
};
// whether the server has a tank (the stream says when it has none)
let noTank = false;
const inspector = new Inspector(document.getElementById("inspector"), api, () => tank.frame, () => live,
  () => (shown ? shown.hello : null));
const sheets = new Sheets(document.getElementById("species"), api, () => live);
const caption = document.getElementById("caption");
// what the life cycle's panel judges by: the newest frame, or that the server has no tank
const stateNow = () => (tank.none ? { mode: "NoTank" } : tank.frame);
const aquarium = new Aquarium(document.getElementById("aquarium"), api, keyNow, stateNow);
// the frag being placed, as drawn over the tank's picture (ghost.js), or null
let ghost = null;
// what the shop sets frags into: the tank now shown and its scene (its size and where the
// rock lies), whether the stream is live, and where the frag being placed is drawn
const shop = new Shop(document.getElementById("shop"), api, new URL("shop/", location.href).href, keyNow,
  () => (shown && !tank.none ? {
    artAt: (x, y) => view.artAt(x, y),
    scene: shown.scene,
    hello: shown.hello,
    // while a frag is being placed the tank does not drift: the place shown is the place the
    // frag is set at
    hold: (on) => (view.placing = on),
    live,
    ghost(shape, form) {
      ghost = !shape ? null : form === "__raw__" ? shape : ghostImage(shape, form, shown.scene.width);
      view.draw();
    },
  } : null));
// the coral clicked in the tank, with its bar (inspector.js: Selection)
const selectionBar = document.getElementById("selection");
const selection = new Selection(selectionBar, api, keyNow, {
  rowsNow: () => (tank.frame ? tank.frame.colonies || [] : []),
  helloNow: () => (shown ? shown.hello : null),
  stalksNow: () => (shown && shown.corals.shapes ? shown.corals.shapes.stalks : []),
  // a pick opens its sheet; deselecting closes a colony's sheet (not a cell's)
  onSelect: (pick) => {
    if (pick) inspector.showColony(pick.id);
    else if (inspector.showsColony()) inspector.close();
  },
});
selection.onChange = () => {
  placeCorner();
  view.draw();
};
// The selected colony's outline, from what the coral scene drew last (its hit maps).
// It is taken anew a few times a second, not with every frame the corals move in.
const OUTLINE_EVERY_MS = 250;
let outline = { at: -1, stalk: -1, cs: null, ms: 0, image: null };
function selectionOutline() {
  const cs = view.coralScene;
  const at = selection.colonyIndex();
  if (!cs || at < 0) return null;
  const stalk = selection.stalkShapeIndex();
  const now = Date.now();
  if (outline.at !== at || outline.stalk !== stalk || outline.cs !== cs || now - outline.ms >= OUTLINE_EVERY_MS) {
    const img = stalk >= 0
      ? outlineImage(cs.hitStalk, cs.width, cs.height, stalk)
      : outlineImage(cs.hitColony, cs.width, cs.height, at);
    outline = { at, stalk, cs, ms: now, image: img };
  }
  return outline.image;
}
// The layer shown, as a picture over the tank's (layers.js), or null.
function layerPicture() {
  if (!shown || layers.name === null) return null;
  const cs = view.coralScene;
  const ids = (tank.frame ? tank.frame.colonies || [] : []).map((row) => row.id);
  return layers.image(shown.scene, cs ? cs.hitColony : null, ids);
}
view.overlay = () => [layerPicture(), ghost, selectionOutline()];
key.onChange = () => {
  showEntries();
  advice.keyChanged();
  aquarium.keyChanged();
  shop.keyChanged();
  selection.keyChanged();
};
inspector.keyNow = keyNow;
const layers = new Layers(document.getElementById("layers"), api, {
  isLive: () => live,
  current: () => (shown && tank.current ? { current: tank.current, hello: shown.hello } : null),
  // with a layer shown the view stands still: what is read stays in place
  onChange: () => {
    view.driftHeld = layers.name !== null;
    tank.hiddenShown = layers.name === "animals";
    view.draw();
  },
});
const menu = new Menu(document, document.getElementById("menu"), {
  onToggle(name, open) {
    if (open) key.setForm(false);
    if (name === "readouts") readouts.setOpen(open);
    if (name === "layers") layers.setOpen(open);
    if (name === "lamp") lamp.setOpen(open);
    if (name === "care") care.setOpen(open);
    if (name === "fastforward") fastForward.setOpen(open);
    if (name === "species") sheets.setOpen(open);
    if (name === "shop") shop.setOpen(open);
    if (name === "aquarium") aquarium.setOpen(open);
  },
});
// The other keeper's panels: what they had accepted reads the advice again, a 401 forgets the key.
for (const panel of [aquarium, shop, selection, inspector]) {
  panel.onAccepted = () => advice.refresh();
  panel.onRefused = refused;
}
// closing a coral's sheet by hand deselects the coral (outline and bar go with it)
inspector.onClose = (colony) => {
  if (colony) selection.select(null);
};
// the menu does not fade while the key's form is open; opening the key form closes any panel
key.onForm = (open) => {
  menu.fading.hold("key", open);
  if (open) menu.close();
};
// Phone viewport (<= 600 px): tank-only view — close open chrome on entry and ignore tank clicks.
const phoneQuery = window.matchMedia ? window.matchMedia("(max-width: 600px)") : null;
const isPhone = () => Boolean(phoneQuery && phoneQuery.matches);
function clearForPhone() {
  menu.close();
  layers.choose(null);
  inspector.close();
  selection.select(null);
  key.setForm(false);
  if (shop.placing) shop.cancel();
}
if (phoneQuery && phoneQuery.addEventListener) {
  phoneQuery.addEventListener("change", (e) => {
    if (e.matches) clearForPhone();
  });
}
// The menu offers the key holder's entries only with the key (menu.js: entriesShown).
function showEntries() {
  menu.setShown(entriesShown({ keyed: key.key !== null, noTank }));
}
showEntries();
// A click on the tank (not a drag) while no frag is being placed: with a
// species sheet open, the fit of a frag at that place (shop.js: placeUnder); otherwise the
// animal drawn there opens in the inspector (coralscene.js: animalAt), then a polyp
// (polypAt), else the coral drawn on top there is selected (coralscene.js: colonyAt), and a
// click on water, rock or sand selects nothing; with a layer shown it opens that cell's sheet.
let downAt = null;
canvas.addEventListener("pointerdown", (e) => (downAt = [e.clientX, e.clientY]));
canvas.addEventListener("click", (e) => {
  if (isPhone() || shop.placing || !shown || !isClick(downAt, e.clientX, e.clientY)) return;
  const art = view.artAt(e.clientX, e.clientY);
  if (!art) return;
  if (shop.checkingFit) {
    const at = placeUnder(shown.scene, shown.scene.width, art.x, art.y);
    if (at) shop.fitAt(at.layer, at.x, at.y);
    return;
  }
  // an animal under the click, where it is drawn now, opens in the inspector, before the
  // coral it may sit on
  const animal = shown.coralScene ? shown.coralScene.animalAt(tank, art.x, art.y) : -1;
  if (animal >= 0) {
    selection.select(null);
    inspector.showAnimal(tank.animals.id[animal]);
    return;
  }
  // a polyp (Aiptasia) is an animal too: its entry, not a coral's
  const polyp = shown.coralScene ? shown.coralScene.polypAt(tank, art.x, art.y) : -1;
  if (polyp >= 0) {
    selection.select(null);
    inspector.showAnimal(tank.polyps[polyp].id);
    return;
  }
  const colony = shown.coralScene ? shown.coralScene.colonyAt(art.x, art.y) : null;
  if (colony !== null && layers.name !== null) {
    const patch = patchCellUnder(
      shown.corals && shown.corals.shapes,
      colony.colony,
      shown.scene.width,
      art.x,
      art.y,
      shown.coralScene && shown.coralScene.colonyDepth,
    );
    if (patch) {
      selection.select(null);
      inspector.showPatch(patch.layer, patch.x, patch.y);
      return;
    }
  }
  selection.click(colony);
  if (colony === null && layers.name !== null) {
    const cell = cellUnder(shown.scene, art.x, art.y);
    if (cell) inspector.showCell(cell.x, cell.y);
  }
});
// The key holder's pointer or finger over the tank is somebody standing there, whom the fish can see
// (presence.js); visitors without the key are not. A refusal but of the key itself does not matter.
const presence = new Presence((place) => {
  if (!live || document.hidden || keyNow() === null) return;
  sendCommand(api, keyNow(), { Presence: place }).catch((err) => {
    if (err.status === 401) refused(err);
  });
});
for (const kind of ["pointerdown", "pointermove"]) {
  canvas.addEventListener(kind, (e) => {
    const art = live && keyNow() !== null ? view.artAt(e.clientX, e.clientY) : null;
    if (art) presence.at(Math.floor(art.x / FINE_PX), Math.floor(art.y / FINE_PX));
  }, { passive: true });
}
// The selected coral's bar lies on the top left corner of what is shown of the tank, the quick
// readings under it, and the left inspector panel cleanly below both.
const inspectorEl = document.getElementById("inspector");
let cornerAt = null;
let lastHoverH = 0;
function placeCorner() {
  if (!cornerAt) return;
  const left = Math.max(0, cornerAt.left);
  const top = Math.max(0, cornerAt.top);
  selectionBar.style.left = `${left}px`;
  selectionBar.style.top = `${top}px`;
  const hoverTop = top + (selectionBar.hidden ? 0 : selectionBar.offsetHeight + 8);
  hover.style.left = `${left}px`;
  hover.style.top = `${hoverTop}px`;
  lastHoverH = hover.offsetHeight || 0;
  if (inspectorEl) {
    const panelTop = Math.max(44, Math.round(hoverTop + (lastHoverH > 0 ? lastHoverH + 16 : 8)));
    inspectorEl.style.top = `${panelTop}px`;
    inspectorEl.style.maxHeight = `calc(100vh - ${panelTop + 8}px)`;
  }
}
view.onPlace = (place) => {
  cornerAt = place;
  placeCorner();
};
// the stream's status is "live"
let live = false;
// the one timer of the lamp's question
let lampTimer = null;
const adaptParam = Number.parseFloat(new URLSearchParams(location.search).get("adapt"));
const sceneOptions = adaptParam >= 0 && adaptParam <= 1 ? { adaptation: adaptParam } : {};
// the coral art, file name to Sprite, once loaded (null before); how often in a row loading it
// failed
let sprites = null;
let spriteFailures = 0;
// What is held for one tank: hello as it first came, the scene, the kinds pictures last given
// to the scene, the corals and what feeds them the coral pictures, the coral scene (made
// with the tank's first state, given the art once it is there), the lamp's channels (`name`, `spectrum`, `max_umol`; null until
// known), whether they are being asked for, how often in a row that failed, and when
// (performance.now) they may be asked for again.
const perTank = new PerTank((hello) => {
  const corals = new Corals();
  return {
    hello,
    scene: new Scene(hello, sceneOptions),
    kinds: null,
    frontKinds: null,
    corals,
    feed: new CoralFeed(corals),
    coralScene: null,
    lampChannels: null,
    lampLuminances: null,
    asking: false,
    lampFailures: 0,
    lampNotBefore: 0,
  };
});
// for the tank now shown
let shown = null;

// relative to this page, so it works behind a proxy on a sub path and on https
function streamUrl() {
  const u = new URL("stream", location.href);
  u.protocol = location.protocol === "https:" ? "wss:" : "ws:";
  return u.href;
}

function statusText(status, d) {
  switch (status) {
    case "live":
    case "none":
      return "";
    case "connecting":
      return "connecting...";
    case "lost":
      return `connection lost; trying again in ${d.retryS} s`;
    case "full":
      return `the tank has all the viewers it can take; trying again in ${d.retryS} s`;
    case "mismatch":
      return `the server speaks protocol ${d.got}; this page reads protocol ${PROTOCOL} only. Reload the page.`;
    default:
      return status;
  }
}

// Asks for the lamp's channels of the tank now shown, unless they are known or being asked
// for, the stream is not live, or a failure's wait is not over. A failure (no answer, a refusal, an answer of another shape) is tried again after
// lampRetryS; only the first is written to the console.
async function askForLamp() {
  const forTank = shown;
  if (!live || !forTank || forTank.lampChannels || forTank.asking) return;
  if (performance.now() < forTank.lampNotBefore) return;
  forTank.asking = true;
  let channels = null;
  let why = "";
  try {
    const equipment = await api.get("api/equipment");
    showTurbines(forTank, equipment);
    channels = lampChannelsOf(equipment, forTank.hello.lamp_channels.length);
    if (!channels) throw new Error("the answer does not hold the lamp's channels");
  } catch (err) {
    why = err.message;
  }
  forTank.asking = false;
  // another tank came while the answer was on its way; it has asked for itself
  if (forTank !== shown) return;
  if (channels) {
    forTank.lampChannels = channels;
    // each channel's luminance at full level, for the night lift's share of the full lamp
    const full = forTank.hello.band_full_umol;
    forTank.lampLuminances = channelLuminances(forTank.scene.converter, channels.map((ch) => {
      const a = new Float64Array(forTank.hello.band_centres_nm.length);
      channelLight(ch, 1, full, a);
      return a;
    }));
    showLamp();
    return;
  }
  forTank.lampFailures++;
  const waitS = lampRetryS(forTank.lampFailures);
  if (forTank.lampFailures === 1) {
    console.warn(`the lamp's channels could not be read (${why}); asking again, first in ${waitS} s`);
  }
  forTank.lampNotBefore = performance.now() + waitS * 1000;
  clearTimeout(lampTimer);
  // (a little after, so that the wait is over when the timer fires)
  lampTimer = setTimeout(askForLamp, waitS * 1000 + 50);
}

// The lamp's glow at the levels of the newest frame, from the channels' colours at full level,
// which the Lamp panel shows beside each channel too.
function showLamp() {
  if (!shown || !shown.lampChannels || !tank.frame) return;
  const full = shown.hello.band_full_umol;
  const colours = lampColours(shown.scene.converter, shown.lampChannels, shown.lampChannels.map(() => 1), full);
  view.setLamp(colours, tank.frame.lamp);
  lamp.setChannelColours(colours);
}

// A sprite file decoded by the browser: drawn to a canvas and read back.
async function decodeSprite(url) {
  const img = new Image();
  img.src = url;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = img.naturalWidth;
  c.height = img.naturalHeight;
  const ctx = c.getContext("2d", { willReadFrequently: true });
  ctx.drawImage(img, 0, 0);
  const data = ctx.getImageData(0, 0, c.width, c.height).data;
  return new Sprite(c.width, c.height, new Uint8Array(data.buffer, data.byteOffset, data.length));
}

// Loads the coral art; a failure is tried again after lampRetryS (only the first is written
// to the console). The view shows the scene without corals meanwhile.
async function loadArt() {
  try {
    sprites = await loadSprites(new URL("sprites/", location.href).href, decodeSprite);
  } catch (err) {
    spriteFailures++;
    const waitS = lampRetryS(spriteFailures);
    if (spriteFailures === 1) console.warn(`the coral art could not be loaded (${err.message}); trying again, first in ${waitS} s`);
    setTimeout(loadArt, waitS * 1000);
    return;
  }
  showCorals();
}

// The stream turbines of `api/equipment`'s answer `equipment` into the tank `forTank` and, if
// it is the one shown, its coral scene (pumps.js draws them).
function showTurbines(forTank, equipment) {
  if (!forTank || !equipment) return;
  forTank.turbines = equipment.turbines || [];
  if (forTank === shown && shown.coralScene) {
    shown.coralScene.setPumps(forTank.turbines);
    view.draw();
  }
}
// The turbines read again now and then: another key holder may have set them.
const TURBINES_EVERY_MS = 60000;
setInterval(async () => {
  const forTank = shown;
  if (!live || !forTank || document.hidden) return;
  try {
    showTurbines(forTank, await api.get("api/equipment"));
  } catch {
    // read again next time
  }
}, TURBINES_EVERY_MS);

// The coral scene of the tank now shown onto the view, with the art's materials once it is
// there (null before: no corals are drawn).
function showCorals() {
  if (!shown) return;
  const materials = () => (sprites ? materialsOf(sprites, materialOf, makeReflectance(shown.hello.band_centres_nm)) : null);
  const made = coralSceneOf(shown.coralScene, shown.scene, shown.hello, materials);
  shown.coralScene = made.coralScene;
  if (shown.coralScene) {
    shown.coralScene.setPumps(shown.turbines || []);
    shown.coralScene.showPumps(pumpsShown);
  }
  if (made.gotArt) view.draw();
  if (view.coralScene !== shown.coralScene) view.setCoralScene(shown.coralScene, tank, shown.corals);
}

// The newest pictures into the scene and onto the canvas. How long the scene took is written
// to the canvas's `data-scene-ms` (the browser test reads it).
let pictureWaits = false;
// Whether two byte arrays (or nulls) hold the same bytes.
function sameBytes(a, b) {
  if (a === b) return true;
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
function drawPicture() {
  pictureWaits = false;
  if (!shown || !tank.ready) return;
  const before = performance.now();
  // new kinds (the Tank keeps the rock layer's array while they stay the same; the front
  // layer's, which give the bed its height, are compared by their bytes)
  if (shown.kinds !== tank.kinds || !sameBytes(shown.frontKinds, tank.frontKinds)) {
    shown.scene.setKinds(tank.kinds, tank.frontKinds);
    shown.kinds = tank.kinds;
    shown.frontKinds = tank.frontKinds ? Uint8Array.from(tank.frontKinds) : null;
  }
  const night = nightWeight(lampShare(tank.frame?.lamp || [], shown.lampLuminances));
  shown.scene.update(tank.lightSent, tank.films, tank.lightGain, night);
  // the film on the front glass, drawn over everything
  if (shown.glass !== tank.glass) {
    shown.glass = tank.glass;
    const tilePx = shown.hello.glass_tile * shown.scene.cellPx;
    view.setGlass(tank.glass
      ? { tints: tileTints(tank.glass, shown.scene.converter), tilesW: tank.glassTilesWide, tilesH: tank.glassTilesHigh, tilePx }
      : null);
  }
  canvas.dataset.night = night.toFixed(3);
  canvas.dataset.sceneMs = (performance.now() - before).toFixed(1);
  shown.feed.pictures(tank, performance.now());
  view.draw();
}
document.addEventListener("visibilitychange", () => {
  if (document.hidden) return;
  if (pictureWaits) drawPicture();
  // the layer shown and the inspector ask again
  layers.wake();
  inspector.wake();
  sheets.wake();
});

loadArt();

connect(streamUrl(), tank, {
  onState(t, kind) {
    if (!t.ready) return;
    // a reconnect to the same tank keeps the scene, the view's place and the lamp
    const before = shown;
    shown = perTank.of(t.hello);
    const fresh = shown !== before;
    if (fresh) {
      // a frag being placed belonged to the tank before
      if (shop.placing) shop.cancel();
      ghost = null;
      selection.select(null);
      view.setScene(shown.scene);
      clearTimeout(lampTimer);
      readouts.reset();
      lamp.reset();
      inspector.close();
    }
    showCorals();
    // (asks only when live, not known, not being asked and not waiting after a failure)
    askForLamp();
    // frames without pictures change nothing in the tank's picture; a hidden tab draws
    // nothing and catches up when it is shown again
    if (fresh || kind === "picture") {
      if (document.hidden) pictureWaits = true;
      else drawPicture();
    }
    if (fresh || kind === "frame") {
      // (a rollback: the eased values and beats start again from what the stream sends now)
      shown.feed.frame(t, performance.now());
      // the colonies' art can change with their rows
      if (shown.coralScene) view.draw();
      showLamp();
      showQuick(hover, t.frame.readings);
      if ((hover.offsetHeight || 0) !== lastHoverH) placeCorner();
      storageError.textContent = t.frame.storage_error ? `the tank could not save: ${t.frame.storage_error}` : "";
      readouts.frame(t.frame);
      // a colony taken out (here or elsewhere) is no longer selected
      selection.frame();
      lamp.frame(t.frame);
      care.frame(t.frame);
      fastForward.frame(t.frame);
      advice.frame(t.frame);
      if (noTank) {
        noTank = false;
        showEntries();
      }
      caption.textContent = captionOf(t.frame);
      aquarium.frame(t.frame, performance.now() / 1000);
    }
  },
  onStatus(status, detail) {
    statusLine.textContent = statusText(status, detail);
    // the last picture stays, dimmed, while the stream is not live
    live = status === "live";
    canvas.classList.toggle("stale", !live);
    document.body.classList.toggle("stale", !live);
    // a server without a tank: the empty glass and one line; the key holder starts one
    const none = status === "none";
    document.body.classList.toggle("no-tank", none);
    if (none) {
      caption.textContent = captionOf({ mode: "NoTank" });
      noTank = true;
      showEntries();
      aquarium.frame(null, performance.now() / 1000);
      inspector.close();
      selection.select(null);
      advice.frame(null);
    }
    // another protocol: nothing is asked again
    if (status === "mismatch") clearTimeout(lampTimer);
    if (live) {
      layers.wake();
      inspector.wake();
      sheets.wake();
    }
  },
});
