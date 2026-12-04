// The page's entry module: the stream feeds the tank, the tank the scene, the scene the canvas.
//
// The lamp above the tank needs each channel's spectrum and strength, which the stream does
// not carry: they are asked for once per tank from `api/equipment`, and again every
// LAMP_RETRY_S while the answer is missing (the server allows each client only a few
// questions a second). Until they are known no lamp is drawn.
//
// Test hook: `?adapt=D` (a number from 0 to 1) sets the degree of the eye's adaptation to the
// lamp for this page in place of the palette's ADAPTATION, so screenshots at several degrees
// can be compared. Nothing else reads the query.

import { PROTOCOL, Tank } from "./protocol.js";
import { Scene, lampColours } from "./scene.js";
import { connect } from "./stream.js";
import { View } from "./view.js";

const canvas = document.getElementById("tank");
const statusLine = document.getElementById("status");
const view = new View(canvas);
const tank = new Tank();
let scene = null;
let sceneHello = null;
// the lamp's channels (`name`, `spectrum`, `max_umol`) of the tank of `sceneHello`, or null
let lampChannels = null;
let lampAsked = false;
// seconds until the lamp's channels are asked for again after a failure
const LAMP_RETRY_S = 5;
const adaptParam = Number.parseFloat(new URLSearchParams(location.search).get("adapt"));
const sceneOptions = adaptParam >= 0 && adaptParam <= 1 ? { adaptation: adaptParam } : {};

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

// Asks for the lamp's channels of the tank now shown; one question at a time.
async function askForLamp() {
  if (lampAsked || lampChannels || !sceneHello) return;
  lampAsked = true;
  const forHello = sceneHello;
  try {
    // relative to this page, like the stream
    const answer = await fetch(new URL("api/equipment", location.href));
    if (!answer.ok) throw new Error(`status ${answer.status}`);
    const channels = (await answer.json()).lamp.channels;
    // the answer is for the tank that was shown when it was asked for
    if (forHello === sceneHello && channels.length === forHello.lamp_channels.length) {
      lampChannels = channels;
      showLamp();
    }
  } catch (err) {
    console.warn(`the lamp's channels could not be read (${err.message}); asking again in ${LAMP_RETRY_S} s`);
    setTimeout(askForLamp, LAMP_RETRY_S * 1000);
  } finally {
    lampAsked = false;
  }
  // another tank came while the answer was on its way: ask about that one
  if (forHello !== sceneHello) askForLamp();
}

// The lamp's segments at the levels of the newest frame.
function showLamp() {
  if (!scene || !lampChannels || !tank.frame) return;
  view.setLamp(lampColours(scene.converter, lampChannels, tank.frame.lamp, sceneHello.band_full_umol));
}

connect(streamUrl(), tank, {
  onState(t, kind) {
    if (!t.ready) return;
    const fresh = t.hello !== sceneHello;
    if (fresh) {
      scene = new Scene(t.hello, sceneOptions);
      sceneHello = t.hello;
      view.setScene(scene);
      lampChannels = null;
      askForLamp();
    }
    if (fresh || kind === "frame") showLamp();
    // frames without pictures change nothing on the canvas
    if (fresh || kind === "picture") {
      scene.update(t.light, t.films);
      view.draw();
    }
  },
  onStatus(status, detail) {
    statusLine.textContent = statusText(status, detail);
    // the last picture stays, dimmed, while the stream is not live
    canvas.classList.toggle("stale", status !== "live");
  },
});
