// The menu: three entries in a corner of the page, invisible until the pointer moves or the
// screen is touched, and with it the hover text on the tank (everything of class `fading`).
//
// It fades in within FADE_IN_MS and out HIDE_AFTER_MS after the last movement, unless a panel
// is open or the pointer is over the menu. The keyboard reaches it: Tab onto an entry shows
// it (a key pressed in it counts as a movement), Enter opens the entry's panel, Escape closes
// the open panel and gives the focus back to its entry.
//
// While it is not seen the menu takes no pointer (style.css), so a drag that starts where it
// would be still pans the tank; the hover text never takes one.
//
// `Fading` is pure (the timer may be given, for tests); `Menu` is the page's.

// Source of the three: the implementation plan (a display choice); the fade out's length is
// this page's own.
export const FADE_IN_MS = 200;
export const FADE_OUT_MS = 600;
export const HIDE_AFTER_MS = 3000;

// Whether the menu is to be seen. `onChange(visible)` is told when that changes.
export class Fading {
  constructor(options = {}) {
    this.onChange = options.onChange || (() => {});
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    this.cancel = options.clearTimeout || ((id) => globalThis.clearTimeout(id));
    this.visible = false;
    // what keeps it on screen now: "panel", "over"
    this.holds = new Set();
    this.timer = null;
  }

  // The pointer moved, the screen was touched, a key was pressed in the menu: seen, and
  // HIDE_AFTER_MS from now no longer, unless held.
  stir() {
    this.show();
    this.cancel(this.timer);
    this.timer = this.later(() => {
      this.timer = null;
      if (this.holds.size === 0) this.set(false);
    }, HIDE_AFTER_MS);
  }

  // `reason` begins (`on`) or ends keeping the menu on screen. When the last one ends the
  // menu stays HIDE_AFTER_MS longer.
  hold(reason, on) {
    if (on) {
      this.holds.add(reason);
      this.show();
    } else if (this.holds.delete(reason) && this.holds.size === 0) {
      this.stir();
    }
  }

  show() {
    this.set(true);
  }

  set(visible) {
    if (visible === this.visible) return;
    this.visible = visible;
    this.onChange(visible);
  }
}

// The entries everyone sees, and those only the key holder sees (index.html's panel ids).
export const PUBLIC_ENTRIES = ["readouts", "layers", "species", "shop"];
export const KEEPER_ENTRIES = ["care", "lamp", "fastforward", "aquarium"];

// The entries to show: everyone sees readouts, layers, species, and (with a tank) read-only shop;
// the key holder's controls appear only with the key (without a tank, only aquarium).
export function entriesShown({ keyed, noTank }) {
  const pub = noTank ? ["readouts", "layers", "species"] : [...PUBLIC_ENTRIES];
  if (!keyed) return pub;
  return [...pub, ...(noTank ? ["aquarium"] : KEEPER_ENTRIES)];
}

// The page's menu. `nav` holds one button per entry with `data-panel` naming its panel's id;
// an entry whose panel is not on the page is marked `aria-disabled` and does nothing.
// `onToggle(name, open)` hears of every panel opened and closed. The body carries the class
// `awake` while the menu (and the hover text) is to be seen.
export class Menu {
  constructor(doc, nav, options = {}) {
    this.doc = doc;
    this.nav = nav;
    this.onToggle = options.onToggle || (() => {});
    // the open panel's button, or null
    this.open = null;
    const root = doc.documentElement;
    root.style.setProperty("--fade-in", `${FADE_IN_MS}ms`);
    root.style.setProperty("--fade-out", `${FADE_OUT_MS}ms`);
    this.fading = new Fading({ onChange: (visible) => doc.body.classList.toggle("awake", visible) });
    const stir = () => this.fading.stir();
    // a mouse, a pen or a finger, anywhere on the page
    doc.addEventListener("pointermove", stir, { passive: true });
    doc.addEventListener("pointerdown", stir, { passive: true });
    nav.addEventListener("focusin", stir);
    nav.addEventListener("keydown", stir);
    nav.addEventListener("pointerenter", () => this.fading.hold("over", true));
    nav.addEventListener("pointerleave", () => this.fading.hold("over", false));
    for (const button of nav.querySelectorAll("button[data-panel]")) {
      const panel = doc.getElementById(button.dataset.panel);
      if (!panel) {
        button.setAttribute("aria-disabled", "true");
        continue;
      }
      button.setAttribute("aria-expanded", "false");
      button.setAttribute("aria-controls", panel.id);
      button.addEventListener("click", () => this.toggle(button));
    }
    // Escape closes the open panel and does nothing else (the coral's sheet waits for the next
    // one); it is heard before the page's other Escapes, after the shop's while placing
    doc.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !this.open) return;
      if (e.stopImmediatePropagation) e.stopImmediatePropagation();
      const button = this.open;
      this.toggle(button);
      button.focus();
    }, true);
  }

  // Shows only the entries named; the others' buttons are hidden, and an open panel whose
  // entry is hidden is closed.
  setShown(names) {
    for (const button of this.nav.querySelectorAll("button[data-panel]")) {
      const shown = names.includes(button.dataset.panel);
      button.hidden = !shown;
      if (!shown && this.open === button) this.toggle(button);
    }
  }

  // Closes the open panel, if any.
  close() {
    if (this.open) this.toggle(this.open);
  }

  // Opens the entry's panel, or closes it when it is open; another open panel is closed first.
  toggle(button) {
    const closing = this.open;
    if (closing) {
      this.open = null;
      closing.setAttribute("aria-expanded", "false");
      this.doc.getElementById(closing.dataset.panel).hidden = true;
      this.onToggle(closing.dataset.panel, false);
    }
    if (closing !== button) {
      this.open = button;
      button.setAttribute("aria-expanded", "true");
      this.doc.getElementById(button.dataset.panel).hidden = false;
      this.onToggle(button.dataset.panel, true);
    }
    this.fading.hold("panel", this.open !== null);
  }
}
