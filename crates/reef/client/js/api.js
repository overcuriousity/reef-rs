// Asking the server over HTTP: one budget of questions for the whole page.
//
// The server allows each client 4 questions a second on the public inspector routes and
// answers 429 above; viewers must not slow the simulation down, so the page asks at most
// QUESTIONS_PER_S in any one second, whoever asks (the lamp, the readouts, the layers, the
// inspector): every `get` of the page's one Api waits its turn, in the order asked.
// Commands (`post`) are a key holder's and do not wait.
//
// Paths are relative to the page (`api/equipment`, no leading slash), so the page works
// behind a proxy on a sub path. Nothing here touches the page or the network on import:
// `fetch`, the clock and the timer may be given (for tests).

// The most questions in any one second. Source: the implementation plan (Global Constraints).
export const QUESTIONS_PER_S = 2;

const WINDOW_MS = 1000;
// Kept free beyond the second, milliseconds: a timer may fire, and a request may leave, a
// little off its time.
const GUARD_MS = 50;

// The server refused or could not be reached. `status` is the HTTP status (0 when there was
// no answer, 200 when the answer could not be read), `text` the server's own words (the
// `error` of its JSON, else the body) or why there was no answer.
// `retryAfterS`: the seconds the server asked to wait (its `Retry-After`), or null.
export class ApiError extends Error {
  constructor(status, text, retryAfterS = null) {
    // (the server marks what the tank does not allow; the reason alone is enough here)
    text = String(text).replace(/^refused: /, "");
    super(status > 0 ? `${text} (status ${status})` : text);
    this.name = "ApiError";
    this.status = status;
    this.text = text;
    this.retryAfterS = retryAfterS;
  }
}

// What to say when a request that replaces or changes the aquarium failed. A refusal (status
// 400 to 499) changed nothing. Without an answer, or with the server's own failure (500 and
// above), it may have been carried out in part: an aquarium may already be in the archive.
export function failureText(err) {
  const text = (err && (err.text || err.message)) || "it failed";
  const refused = err && err.status >= 400 && err.status < 500;
  return refused ? `${text}; nothing changed` : `${text}; may be partly done`;
}

// The longest wait between two tries of a question that is asked again and again.
export const LONGEST_RETRY_MS = 30000;

// How long to wait before a repeated question (the layers, the inspector) is asked again:
// `baseMs` after an answer; after `failures` failures in a row twice as long with each, up to
// LONGEST_RETRY_MS, and never sooner than the server asked (`retryAfterS`).
export function retryDelayMs(baseMs, failures, retryAfterS = null) {
  const grown = failures > 0 ? Math.min(baseMs * 2 ** Math.min(failures, 20), LONGEST_RETRY_MS) : baseMs;
  const asked = typeof retryAfterS === "number" && retryAfterS > 0 ? retryAfterS * 1000 : 0;
  return Math.max(grown, asked);
}

export class Api {
  // `base`: the page's address, which paths are relative to.
  constructor(base, options = {}) {
    this.base = base;
    this.fetch = options.fetch || ((url, init) => globalThis.fetch(url, init));
    this.now = options.now || (() => performance.now());
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    // when the last questions were sent, at most QUESTIONS_PER_S of them, oldest first
    this.sent = [];
    // the last question's turn
    this.turn = Promise.resolve();
  }

  // The answer to a question, parsed. Waits for its turn in the budget. Rejects with ApiError.
  // `key`: for the questions only a key holder may ask (the list of copies), as the bearer.
  get(path, key) {
    const mine = this.turn.then(() => this.waitForRoom());
    this.turn = mine;
    return mine.then(() => this.ask(path, key ? { headers: { Authorization: `Bearer ${key}` } } : {}));
  }

  // A command or another key holder's request: `body` as JSON, `key` as the bearer. The
  // answer, parsed. Rejects with ApiError.
  post(path, body, key) {
    const headers = { "Content-Type": "application/json" };
    if (key) headers.Authorization = `Bearer ${key}`;
    return this.ask(path, { method: "POST", headers, body: JSON.stringify(body) });
  }

  // Resolves when a question may be sent, and counts it as sent then.
  async waitForRoom() {
    if (this.sent.length >= QUESTIONS_PER_S) {
      const free = this.sent[this.sent.length - QUESTIONS_PER_S] + WINDOW_MS + GUARD_MS;
      const wait = free - this.now();
      if (wait > 0) await new Promise((r) => this.later(r, wait));
    }
    this.sent.push(this.now());
    if (this.sent.length > QUESTIONS_PER_S) this.sent.shift();
  }

  async ask(path, init) {
    let answer;
    let body;
    try {
      answer = await this.fetch(new URL(path, this.base), init);
      body = await answer.text();
    } catch (err) {
      throw new ApiError(0, err && err.message ? err.message : "no answer");
    }
    let parsed;
    let readable = true;
    try {
      parsed = JSON.parse(body);
    } catch {
      readable = false;
    }
    if (!answer.ok) {
      const after = Number(answer.headers && answer.headers.get ? answer.headers.get("Retry-After") : NaN);
      throw new ApiError(answer.status, readable && parsed && typeof parsed.error === "string" ? parsed.error : body,
        Number.isFinite(after) && after > 0 ? after : null);
    }
    if (!readable) throw new ApiError(answer.status, "the answer is not JSON");
    return parsed;
  }

  // A file a key holder asks for (a rockscape's picture, the exported tank): its bytes as a
  // Blob and the name the server gives it (null without one). Rejects with ApiError.
  async getFile(path, key) {
    let answer;
    try {
      answer = await this.fetch(new URL(path, this.base), { headers: { Authorization: `Bearer ${key}` } });
    } catch (err) {
      throw new ApiError(0, err && err.message ? err.message : "no answer");
    }
    if (!answer.ok) {
      let text = "";
      try {
        text = await answer.text();
        const parsed = JSON.parse(text);
        if (parsed && typeof parsed.error === "string") text = parsed.error;
      } catch {
        // the body as it came
      }
      throw new ApiError(answer.status, text || "refused");
    }
    const named = /filename="([^"]+)"/.exec((answer.headers && answer.headers.get("Content-Disposition")) || "");
    return { blob: await answer.blob(), name: named ? named[1] : null };
  }

  async getBlob(path, key) {
    return (await this.getFile(path, key)).blob;
  }

  // How a frag from the shop of species `name` fits near fine cell (x, y) of `layer` (0 or
  // "rock", 1 or "front"): the server's answer (`api/species/NAME/fit`), with `snapped` (null
  // or `{ layer, x, y }`, the nearest place within 3 cm where it can stand), `cells`
  // (`[[x, y], ...]`, the frag's fine cells there), `stalks` (`[{ steps: [[x, y], ...],
  // angle }]`, angle in radians) and `tips` (`[{ x, y, dir }]`) present (null and empty lists
  // without a snap), and the verdict (`can_place`, `reason`, `par_noon`, `light`, `flow_m_s`,
  // `flow`, ...) for the snapped place. Waits its turn in the budget. Rejects with ApiError.
  async fit(name, layer, x, y) {
    const which = layer === 1 || layer === "front" ? "front" : "rock";
    const a = await this.get(`api/species/${encodeURIComponent(name)}/fit?layer=${which}&x=${x}&y=${y}`);
    return {
      ...a,
      snapped: a.snapped || null,
      cells: Array.isArray(a.cells) ? a.cells : [],
      stalks: Array.isArray(a.stalks) ? a.stalks : [],
      tips: Array.isArray(a.tips) ? a.tips : [],
    };
  }

  // Every place of both layers where a frag of species `name` can stand
  // (`api/species/NAME/places`): `{ rock: [x, y, code, ...], front: [...] }` (placing.js
  // reads them), missing lists empty. Waits its turn in the budget. Rejects with ApiError.
  async places(name) {
    const a = await this.get(`api/species/${encodeURIComponent(name)}/places`);
    return { rock: Array.isArray(a.rock) ? a.rock : [], front: Array.isArray(a.front) ? a.front : [] };
  }

  // Cuts stalk `stalk` (its index among the colony's stalks, in the order of the shapes
  // picture) off the soft colony `id`; a key holder's command. The answer (`{ step, saved }`).
  // Rejects with ApiError (422 with the tank's reason).
  cutStalk(id, stalk, key) {
    return this.post("api/command", { CutStalk: { id, stalk } }, key);
  }

  // A file sent as the body of a key holder's request (an import). The answer, parsed.
  postFile(path, file, key) {
    const headers = { "Content-Type": "application/octet-stream", Authorization: `Bearer ${key}` };
    return this.ask(path, { method: "POST", headers, body: file });
  }
}
