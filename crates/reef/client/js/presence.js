// The key holder at the glass: where their pointer or finger is over the tank goes to the server
// as `{"Presence":{"x","y"}}` (wire.rs), so that the fish can see somebody stand there.
//
// The server holds a place for a minute. So the page tells a new place at most every MOVED_MS and
// one that is much the same every SAME_MS, and only while the pointer moves: a pointer left
// lying on the tank is nobody watching. A finger's last place holds for the minute too.

// Milliseconds between two words of it: from a place at least NEAR_FINE away (3 cm), and from the same.
export const MOVED_MS = 10000;
export const SAME_MS = 40000;
const NEAR_FINE = 10;

export class Presence {
  // `send(place)` tells the server; the clock and the timer may be given (for tests).
  constructor(send, options = {}) {
    this.send = send;
    this.now = options.now || (() => performance.now());
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    // the place last told and when, the place not told yet, and whether a timer runs for it
    this.told = null;
    this.toldMs = -Infinity;
    this.next = null;
    this.waits = false;
  }

  // The pointer moved to the fine cell (x, y).
  at(x, y) {
    const near = this.told && Math.hypot(x - this.told.x, y - this.told.y) < NEAR_FINE;
    if (near && this.now() - this.toldMs < SAME_MS) {
      this.next = null;
      return;
    }
    this.next = { x, y };
    this.tell();
  }

  tell() {
    if (!this.next || this.waits) return;
    const left = this.toldMs + MOVED_MS - this.now();
    if (left > 0) {
      this.waits = true;
      this.later(() => {
        this.waits = false;
        this.tell();
      }, left);
      return;
    }
    [this.told, this.toldMs, this.next] = [this.next, this.now(), null];
    this.send(this.told);
  }
}
