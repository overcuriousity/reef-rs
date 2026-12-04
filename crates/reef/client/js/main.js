// The page's entry module: the stream feeds the tank, the tank the scene, the scene the canvas.
//
// The lamp above the tank needs each channel's spectrum and strength, which the stream does
// not carry: they are asked for once per tank from `api/equipment`, and again, ever later
// (scene.js: lampRetryS), while the answer is missing (the server allows each client only a
// few questions a second). Until they are known no lamp is drawn. A reconnect to the same
// tank asks nothing and changes nothing on the screen (protocol.js: PerTank).
//
// Test hook: `?adapt=D` (a number from 0 to 1) sets the degree of the eye's adaptation to the
// lamp for this page in place of the palette's ADAPTATION, so screenshots at several degrees
// can be compared. Nothing else reads the query.

import { PROTOCOL, Tank, PerTank } from "./protocol.js";
import { Scene, lampColours, lampChannelsOf, lampRetryS } from "./scene.js";
import { connect } from "./stream.js";
import { View } from "./view.js";

const canvas = document.getElementById("tank");
const statusLine = document.getElementById("status");
const view = new View(canvas);
const tank = new Tank();
// the one timer of the lamp's question
let lampTimer = null;
const adaptParam = Number.parseFloat(new URLSearchParams(location.search).get("adapt"));
const sceneOptions = adaptParam >= 0 && adaptParam <= 1 ? { adaptation: adaptParam } : {};
// What is held for one tank: hello as it first came, the scene, the lamp's channels (`name`,
// `spectrum`, `max_umol`; null until known), whether they are being asked for, and how often
// in a row that failed.
const perTank = new PerTank((hello) => ({
  hello,
  scene: new Scene(hello, sceneOptions),
  lampChannels: null,
  asking: false,
  lampFailures: 0,
}));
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
      return "";
    case "connecting":
      return "connecting...";
    case "lost":
      return `connection lost; trying again in ${d.retryS} s`;
    case "full":
      return `the server is full; trying again in ${d.retryS} s`;
    case "mismatch":
      return `the server speaks protocol ${d.got}; this page reads protocol ${PROTOCOL} only. Reload the page.`;
    default:
      return status;
  }
}

// Asks for the lamp's channels of the tank now shown, unless they are known or being asked
// for. A failure (no answer, a refusal, an answer of another shape) is tried again after
// lampRetryS; only the first is written to the console.
async function askForLamp() {
  const forTank = shown;
  if (!forTank || forTank.lampChannels || forTank.asking) return;
  forTank.asking = true;
  let channels = null;
  let why = "";
  try {
    // relative to this page, like the stream
    const answer = await fetch(new URL("api/equipment", location.href));
    if (!answer.ok) throw new Error(`status ${answer.status}`);
    channels = lampChannelsOf(await answer.json(), forTank.hello.lamp_channels.length);
    if (!channels) throw new Error("the answer does not hold the lamp's channels");
  } catch (err) {
    why = err.message;
  }
  forTank.asking = false;
  // another tank came while the answer was on its way; it has asked for itself
  if (forTank !== shown) return;
  if (channels) {
    forTank.lampChannels = channels;
    showLamp();
    return;
  }
  forTank.lampFailures++;
  const waitS = lampRetryS(forTank.lampFailures);
  if (forTank.lampFailures === 1) {
    console.warn(`the lamp's channels could not be read (${why}); asking again, first in ${waitS} s`);
  }
  clearTimeout(lampTimer);
  lampTimer = setTimeout(askForLamp, waitS * 1000);
}

// The lamp's segments at the levels of the newest frame.
function showLamp() {
  if (!shown || !shown.lampChannels || !tank.frame) return;
  const full = shown.hello.band_full_umol;
  view.setLamp(lampColours(shown.scene.converter, shown.lampChannels, tank.frame.lamp, full));
}

connect(streamUrl(), tank, {
  onState(t, kind) {
    if (!t.ready) return;
    // a reconnect to the same tank keeps the scene, the view's place and the lamp
    const before = shown;
    shown = perTank.of(t.hello);
    const fresh = shown !== before;
    if (fresh) {
      view.setScene(shown.scene);
      clearTimeout(lampTimer);
      askForLamp();
    }
    // frames without pictures change nothing in the tank's picture
    if (fresh || kind === "picture") {
      shown.scene.update(t.light, t.films);
      view.draw();
    }
    if (fresh || kind === "frame") showLamp();
  },
  onStatus(status, detail) {
    statusLine.textContent = statusText(status, detail);
    // the last picture stays, dimmed, while the stream is not live
    canvas.classList.toggle("stale", status !== "live");
  },
});
