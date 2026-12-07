// The keeper's advice (`GET api/advice`) as the page holds it: read while the key is held, at
// page level so that Care's mark stays current with every panel closed. Read when the key is
// accepted, after each accepted command (`refresh`), when Care or Fast forward opens, and
// otherwise every POLL_MS of real time; not while a fast forward or a run-in runs, and once
// more when it ends.
//
// The first part is pure.

export const POLL_MS = 300000;

// Whether the advice says something is due.
export function anyDue(advice) {
  return Boolean(advice && advice.water && advice.water.due);
}

// How fast a reading moves against its limit, as an arrow: "" without a trend.
export function trendArrow(perDay, limit) {
  if (typeof perDay !== "number" || !Number.isFinite(perDay) || !(limit > 0)) return "";
  const share = Math.abs(perDay) / limit;
  if (share < 0.01) return "→";
  if (share < 0.05) return perDay > 0 ? "↗" : "↘";
  return perDay > 0 ? "↑" : "↓";
}

// ---- the page's part ----

export class AdviceSource {
  // `keyNow()`: the key or null. `options.setInterval`/`clearInterval` may be given, for tests.
  constructor(api, keyNow, options = {}) {
    this.api = api;
    this.keyNow = keyNow;
    this.every = options.setInterval || ((fn, ms) => globalThis.setInterval(fn, ms));
    this.cancel = options.clearInterval || ((id) => globalThis.clearInterval(id));
    this.latest = null;
    this.timer = null;
    // whether the stream has shown a tank that is live (no tank, no advice)
    this.live = false;
    // told of every new answer, and of null when the key is gone
    this.onChange = () => {};
  }

  async refresh() {
    if (this.keyNow() === null || !this.live) return;
    try {
      const advice = await this.api.get("api/advice");
      if (this.keyNow() === null) return;
      this.latest = advice;
      this.onChange(advice);
    } catch {
      // the advice shown stays; the next reading tries again
    }
  }

  start() {
    this.stop();
    if (this.keyNow() === null || !this.live) return;
    this.timer = this.every(() => this.refresh(), POLL_MS);
    this.refresh();
  }

  stop() {
    if (this.timer !== null) this.cancel(this.timer);
    this.timer = null;
  }

  // The key was accepted or forgotten.
  keyChanged() {
    if (this.keyNow() !== null) return this.start();
    this.stop();
    this.latest = null;
    this.onChange(null);
  }

  // Every frame, or null when the stream says there is no tank: only a live tank is read; a
  // fast forward or a run-in pauses the reading, and its end reads once and goes on.
  frame(frame) {
    const live = Boolean(frame && !(frame.mode && (frame.mode.FastForward || frame.mode.RunIn)));
    if (live === this.live) return;
    this.live = live;
    if (live) this.start();
    else this.stop();
  }
}
