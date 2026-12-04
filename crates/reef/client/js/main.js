// The page's entry module: the stream feeds the tank, the tank the scene, the scene the canvas.
//
// Test hook: `?adapt=D` (a number from 0 to 1) sets the degree of the eye's adaptation to the
// lamp for this page in place of the palette's ADAPTATION, so screenshots at several degrees
// can be compared. Nothing else reads the query.

import { PROTOCOL, Tank } from "./protocol.js";
import { Scene } from "./scene.js";
import { connect } from "./stream.js";
import { View } from "./view.js";

const canvas = document.getElementById("tank");
const statusLine = document.getElementById("status");
const view = new View(canvas);
const tank = new Tank();
let scene = null;
let sceneHello = null;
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

connect(streamUrl(), tank, {
  onState(t, kind) {
    if (!t.ready) return;
    const fresh = t.hello !== sceneHello;
    if (fresh) {
      scene = new Scene(t.hello, sceneOptions);
      sceneHello = t.hello;
      view.setScene(scene);
    }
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
