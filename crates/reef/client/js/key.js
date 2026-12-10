// The key: typed into a small form beside the menu's lock and kept in this module's memory for
// the tab only: never in storage, never in a URL; it leaves the page only as
// `Authorization: Bearer`. A 401 forgets it.
//
// The lock opens the form while no key is held, and forgets the key while one is. A key is
// the page's only once the server has accepted it (the list of copies needs it); the answer for
// a key that has been replaced or forgotten meanwhile is dropped.

import { explain } from "./controls.js";

export class Key {
  // `lock`: the menu's lock button; `form`: the key form, with `data-k` parts `input` and
  // `result`; `api` the page's Api.
  constructor(lock, form, api) {
    this.lock = lock;
    this.form = form;
    this.api = api;
    this.key = null;
    // counts the keys tried, so that the answer for an earlier one is dropped
    this.attempt = 0;
    // told when the key is accepted or forgotten
    this.onChange = () => {};
    // told when the form opens (true) or closes (false)
    this.onForm = () => {};
    this.part = (name) => form.querySelector(`[data-k="${name}"]`);
    lock.addEventListener("click", () => {
      if (this.key !== null) this.forget("locked");
      else this.setForm(this.form.hidden);
    });
    form.addEventListener("submit", (e) => {
      if (e && e.preventDefault) e.preventDefault();
      const input = this.part("input");
      const candidate = input.value;
      input.value = "";
      if (candidate) this.use(candidate);
    });
    const doc = form.ownerDocument;
    if (doc) {
      doc.addEventListener("keydown", (e) => {
        if (e.key !== "Escape" || this.form.hidden) return;
        this.setForm(false);
        if (this.lock && this.lock.focus) this.lock.focus();
      });
    }
    this.show();
  }

  say(text, bad = false) {
    const result = this.part("result");
    if (!result) return;
    result.textContent = text;
    result.classList.toggle("bad", bad);
  }

  show() {
    const keyed = this.key !== null;
    this.lock.setAttribute("aria-pressed", String(keyed));
    this.lock.setAttribute("aria-label", keyed ? "Lock" : "Key");
    this.lock.classList.toggle("unlocked", keyed);
    if (keyed) this.setForm(false);
  }

  setForm(open) {
    if (this.form.hidden === !open) return;
    this.form.hidden = !open;
    if (open) {
      const input = this.part("input");
      if (input && input.focus) input.focus();
    }
    this.onForm(open);
  }

  async use(candidate) {
    const attempt = ++this.attempt;
    const had = this.key !== null;
    this.key = null;
    this.show();
    if (had) this.onChange();
    this.say("trying...");
    try {
      // (a question that needs the key and is answered with or without a tank)
      await this.api.get("api/restore", candidate);
    } catch (err) {
      if (attempt !== this.attempt) return;
      this.say(explain(err.status, err.text), true);
      return;
    }
    if (attempt !== this.attempt) return;
    this.key = candidate;
    this.say("");
    this.show();
    this.onChange();
  }

  forget(why) {
    this.attempt++;
    const had = this.key !== null;
    this.key = null;
    this.say(why, true);
    this.show();
    if (had) this.onChange();
  }

  // A refusal of a request made with the key: a 401 forgets it.
  // The form opens with the reason, since the keeper's entries go with the key.
  refused(err) {
    if (!err || err.status !== 401) return;
    this.forget(explain(401, ""));
    this.setForm(true);
  }
}
