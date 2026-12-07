// A stand-in for the few parts of the browser's document that the page's panels use, so that
// their behaviour can be tested in Node: elements with attributes, classes, text, children and
// event listeners, simple selectors (`tag`, `.class`, `[attr="value"]`, joined, and descendants
// by a space), and a document with a body, `createElement`, key listeners and a `confirm`.
// Events are plain objects the test makes and hands to `dispatch`.

class FakeClassList {
  constructor(el) {
    this.el = el;
  }
  get names() {
    return (this.el.getAttribute("class") || "").split(/\s+/).filter(Boolean);
  }
  add(...names) {
    this.el.setAttribute("class", [...new Set([...this.names, ...names])].join(" "));
  }
  remove(...names) {
    this.el.setAttribute("class", this.names.filter((n) => !names.includes(n)).join(" "));
  }
  toggle(name, on = !this.contains(name)) {
    if (on) this.add(name);
    else this.remove(name);
    return on;
  }
  contains(name) {
    return this.names.includes(name);
  }
}

// One compound selector ("button.card[data-i=\"x\"]") as a test of an element.
function compound(text) {
  const tag = /^[a-z0-9]+/i.exec(text);
  const classes = [...text.matchAll(/\.([\w-]+)/g)].map((m) => m[1]);
  const attrs = [...text.matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)].map((m) => [m[1], m[2]]);
  return (el) => (!tag || el.tagName === tag[0].toUpperCase()) && classes.every((c) => el.classList.contains(c)) &&
    attrs.every(([k, v]) => (v === undefined ? el.getAttribute(k) !== null : el.getAttribute(k) === v));
}

function matches(el, selector) {
  const parts = selector.trim().split(/\s+/).map(compound);
  if (!parts[parts.length - 1](el)) return false;
  let i = parts.length - 2;
  for (let p = el.parentNode; p && i >= 0; p = p.parentNode) if (p.getAttribute && parts[i](p)) i--;
  return i < 0;
}

// What `querySelectorAll` gives in a browser: indexed, with `length`, `item`, `forEach` and
// iteration, but none of an array's other methods (no `map`, no `filter`).
class FakeNodeList {
  constructor(items) {
    items.forEach((el, i) => (this[i] = el));
    this.length = items.length;
  }
  item(i) {
    return this[i] ?? null;
  }
  forEach(fn) {
    for (let i = 0; i < this.length; i++) fn(this[i], i, this);
  }
  *[Symbol.iterator]() {
    for (let i = 0; i < this.length; i++) yield this[i];
  }
}

export class FakeElement {
  constructor(doc, tag) {
    this.ownerDocument = doc;
    this.tagName = tag.toUpperCase();
    this.children = [];
    this.parentNode = null;
    this.attributes = new Map();
    this.listeners = new Map();
    this.text = "";
    this.style = {};
    this.classList = new FakeClassList(this);
    this.captured = null;
    const el = this;
    this.dataset = new Proxy({}, {
      get: (_, k) => el.getAttribute(`data-${String(k)}`) ?? undefined,
      set: (_, k, v) => {
        el.setAttribute(`data-${String(k)}`, String(v));
        return true;
      },
    });
  }
  setAttribute(k, v) {
    this.attributes.set(k, String(v));
  }
  getAttribute(k) {
    return this.attributes.has(k) ? this.attributes.get(k) : null;
  }
  removeAttribute(k) {
    this.attributes.delete(k);
  }
  get className() {
    return this.getAttribute("class") || "";
  }
  set className(v) {
    this.setAttribute("class", v);
  }
  get hidden() {
    return this.getAttribute("hidden") !== null;
  }
  set hidden(v) {
    if (v) this.setAttribute("hidden", "");
    else this.removeAttribute("hidden");
  }
  get type() {
    return this.getAttribute("type");
  }
  set type(v) {
    this.setAttribute("type", v);
  }
  get textContent() {
    return this.text + this.children.map((c) => c.textContent).join("");
  }
  set textContent(v) {
    this.replaceChildren();
    this.text = String(v);
  }
  append(...nodes) {
    for (const n of nodes) {
      if (typeof n === "string") {
        this.text += n;
        continue;
      }
      if (n.parentNode) n.remove();
      n.parentNode = this;
      this.children.push(n);
    }
  }
  replaceChildren(...nodes) {
    for (const c of this.children) c.parentNode = null;
    this.children = [];
    this.text = "";
    this.append(...nodes);
  }
  remove() {
    if (!this.parentNode) return;
    const siblings = this.parentNode.children;
    siblings.splice(siblings.indexOf(this), 1);
    this.parentNode = null;
  }
  get isConnected() {
    let p = this;
    while (p.parentNode) p = p.parentNode;
    return p === this.ownerDocument.root;
  }
  querySelectorAll(selector) {
    const found = [];
    const walk = (el) => {
      for (const c of el.children) {
        if (matches(c, selector)) found.push(c);
        walk(c);
      }
    };
    walk(this);
    return new FakeNodeList(found);
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] || null;
  }
  // (a listener for the capture phase, `true` or `{ capture: true }`, runs before the others)
  addEventListener(type, fn, options) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    const capture = options === true || Boolean(options && options.capture);
    fn.capture = capture;
    const list = this.listeners.get(type);
    if (capture) list.splice(list.filter((f) => f.capture).length, 0, fn);
    else list.push(fn);
  }
  removeEventListener(type, fn) {
    const list = this.listeners.get(type) || [];
    const i = list.indexOf(fn);
    if (i >= 0) list.splice(i, 1);
  }
  // Hands `event` (a plain object with `type`) to the listeners, as the browser would.
  dispatch(event) {
    let stopped = false;
    const e = { target: this, preventDefault() {}, stopPropagation() {}, stopImmediatePropagation: () => (stopped = true), ...event };
    for (const fn of [...(this.listeners.get(e.type) || [])]) {
      fn(e);
      if (stopped) break;
    }
    return e;
  }
  setPointerCapture(id) {
    this.captured = id;
  }
  releasePointerCapture() {
    this.captured = null;
  }
  hasPointerCapture(id) {
    return this.captured === id;
  }
  click() {
    this.dispatch({ type: "click" });
  }
}

export class FakeDocument {
  constructor() {
    this.root = new FakeElement(this, "html");
    this.body = new FakeElement(this, "body");
    this.root.append(this.body);
    this.listeners = new Map();
    this.hidden = false;
    // what `confirm` answers, and the questions asked
    this.answer = true;
    this.asked = [];
    this.defaultView = {
      confirm: (text) => {
        this.asked.push(text);
        return this.answer;
      },
    };
  }
  createElement(tag) {
    return new FakeElement(this, tag);
  }
  createElementNS(_, tag) {
    return new FakeElement(this, tag);
  }
  querySelector(selector) {
    return this.root.querySelector(selector);
  }
  getElementById(id) {
    return this.root.querySelector(`[id="${id}"]`);
  }
  addEventListener(type, fn, options) {
    FakeElement.prototype.addEventListener.call(this, type, fn, options);
  }
  removeEventListener(type, fn) {
    FakeElement.prototype.removeEventListener.call(this, type, fn);
  }
  dispatch(event) {
    return FakeElement.prototype.dispatch.call(this, event);
  }
}

// An element of `doc` with children made from `[tag, attributes, ...children]` lists, put in
// the body.
export function build(doc, [tag, attrs = {}, ...kids]) {
  const el = doc.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  for (const k of kids) el.append(typeof k === "string" ? k : build(doc, k));
  return el;
}

// Lets promises already settled run their callbacks.
export const settle = () => new Promise((r) => setImmediate(r));
