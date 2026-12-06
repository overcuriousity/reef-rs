// The stream: the websocket, inflating pictures, reconnecting.
//
// Statuses, given to `onStatus(status, detail)`:
// - "connecting": a socket is being opened.
// - "live": this connection has brought hello, a frame, kinds, films and light (the tank can be
//   drawn from fresh state; after a reconnect the pictures kept from before do not count).
// - "lost": the connection ended or never opened; `detail.retryS` is when it is tried again
//   (1, 2, 4, ... up to 30 s; back to 1 s once live again), `detail.code` the close code.
//   Also when a live connection has brought nothing for SILENT_AFTER_MS (a connection that
//   died without a close: a sleeping laptop, a proxy); `detail.silent` is true then.
// - "full": the server is full (a `full` message, then close 1013); tried again after the
//   `retry_after_s` the server named (`detail.retryS`).
// - "mismatch": the server speaks another protocol (`detail.got`); never tried again.
//
// Messages are handled strictly in the order they came, pictures included (inflating is
// asynchronous); `onState(tank, kind)` follows each one with kind "hello", "frame", "other"
// or "picture".

import { parsePictureHeader, ProtocolMismatch, KINDS, FILMS, LIGHT } from "./protocol.js";

const FIRST_DELAY_S = 1;
const LONGEST_DELAY_S = 30;
// when a server closes with 1013 but its `full` message was lost
const FULL_RETRY_S = 30;
// A live connection that has brought nothing for this long is taken for dead (a frame comes
// every 10 s on live pace), and looked at this often.
export const SILENT_AFTER_MS = 30000;
const WATCH_EVERY_MS = 5000;

// Whether a connection is to be given up: it is live and the last message came more than
// SILENT_AFTER_MS ago.
export function goneSilent(live, lastMessageMs, nowMs) {
  return live && nowMs - lastMessageMs > SILENT_AFTER_MS;
}

// A zlib stream (what the server sends) inflated.
export async function inflate(body) {
  const stream = new Blob([body]).stream().pipeThrough(new DecompressionStream("deflate"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

// Connects to `url` and keeps `tank` up to date until `close()` is called on the result.
// `WebSocket` and `setTimeout` may be given (for tests); they default to the browser's.
// `onError(err)` hears of messages that could not be handled (default: the console).
export function connect(url, tank, options = {}) {
  const onState = options.onState || (() => {});
  const onStatus = options.onStatus || (() => {});
  const onError = options.onError || ((err) => console.error("stream:", err));
  const Socket = options.WebSocket || globalThis.WebSocket;
  const later = options.setTimeout || globalThis.setTimeout.bind(globalThis);
  const now = options.now || (() => Date.now());
  let lastMessageMs = now();
  let delayS = FIRST_DELAY_S;
  let stopped = false;
  let live = false;
  let socket = null;
  let queue = Promise.resolve();

  function open() {
    if (stopped) return;
    live = false;
    onStatus("connecting", {});
    const ws = new Socket(url);
    socket = ws;
    ws.binaryType = "arraybuffer";
    // seconds the server asked us to wait, when it said it is full
    let fullRetryS = null;
    // what this connection has brought
    let gotFrame = false;
    let gotKinds = false;
    let gotFilms = false;
    let gotLight = false;

    async function handle(data) {
      if (stopped || ws !== socket) return;
      let kind;
      if (typeof data === "string") {
        try {
          kind = tank.onText(data);
        } catch (err) {
          if (err instanceof ProtocolMismatch) {
            stopped = true;
            onStatus("mismatch", { got: err.got });
            ws.close();
            return;
          }
          // a message that is not JSON is ignored; anything else is reported
          if (err instanceof SyntaxError) return;
          throw err;
        }
        if (kind === "none") {
          // the server has no tank: the connection stays, and closes when one has come
          delayS = FIRST_DELAY_S;
          onStatus("none", {});
        }
        if (kind === "other" && tank.other && tank.other.t === "full") {
          const s = Number(tank.other.retry_after_s);
          fullRetryS = s > 0 ? s : FULL_RETRY_S;
        }
      } else {
        const { tag, step, body } = parsePictureHeader(data);
        const bytes = await inflate(body);
        if (stopped || ws !== socket) return;
        if (tank.onPicture(tag, step, bytes)) {
          if (tag === KINDS) gotKinds = true;
          if (tag === FILMS) gotFilms = true;
          if (tag === LIGHT) gotLight = true;
        }
        kind = "picture";
      }
      if (kind === "frame") gotFrame = true;
      if (!live && gotFrame && gotKinds && gotFilms && gotLight && tank.ready) {
        live = true;
        delayS = FIRST_DELAY_S;
        onStatus("live", {});
      }
      onState(tank, kind);
    }

    ws.onmessage = (e) => {
      lastMessageMs = now();
      // a message that cannot be read is reported and dropped; the next picture replaces it
      queue = queue.then(() => handle(e.data)).catch(onError);
    };
    // after the messages before it, so that a `full` message is read before its close
    ws.onclose = (e) => {
      queue = queue.then(() => closed(e)).catch(onError);
    };
    function closed(e) {
      if (stopped || ws !== socket) return;
      if (fullRetryS !== null || e.code === 1013) {
        const s = fullRetryS !== null ? fullRetryS : FULL_RETRY_S;
        onStatus("full", { retryS: s });
        later(open, s * 1000);
        return;
      }
      const s = delayS;
      delayS = Math.min(delayS * 2, LONGEST_DELAY_S);
      onStatus("lost", { retryS: s, code: e.code });
      later(open, s * 1000);
    }
  }

  // the watchdog: a live connection that went silent is closed and opened anew
  const watch = globalThis.setInterval(() => {
    if (stopped || !socket || !goneSilent(live, lastMessageMs, now())) return;
    const dead = socket;
    // what the dead socket still says is ignored (handle and closed check `ws !== socket`)
    socket = null;
    live = false;
    dead.close();
    const s = delayS;
    delayS = Math.min(delayS * 2, LONGEST_DELAY_S);
    onStatus("lost", { retryS: s, code: 0, silent: true });
    later(open, s * 1000);
  }, WATCH_EVERY_MS);
  // (it does not keep a test's process alive)
  if (watch && watch.unref) watch.unref();

  open();
  return {
    close() {
      stopped = true;
      globalThis.clearInterval(watch);
      if (socket) socket.close();
    },
  };
}
