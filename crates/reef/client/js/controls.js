// The key holder's commands, shared by the keeper's panels (care.js, lamp.js, aquarium.js,
// fastforward.js): the command a form stands for, a refusal in words, the settings as the forms
// show them, and sending a command. Every result, accepted or refused, is said in words by the
// panel that sent it; nothing is assumed to have worked: the panels read the equipment again
// after every accepted command.
//
// The lamp's daily schedule (`SetSchedule`) is not offered beyond holding the lamp by hand.

function number(values, name) {
  const raw = values[name];
  const n = typeof raw === "number" ? raw : raw === undefined || String(raw).trim() === "" ? NaN : Number(raw);
  if (!Number.isFinite(n)) throw new Error(`${name.replace("_", " ")} is not a number`);
  return n;
}

// Shares are typed as percent; a share of 25 % is 0.25.
function share(values) {
  return number(values, "percent") / 100;
}

// "08:00" as seconds of the tank's local day.
function oneTime(text) {
  const t = String(text || "").trim();
  const m = /^(\d{1,2}):(\d{2})$/.exec(t);
  if (!m || Number(m[1]) > 23 || Number(m[2]) > 59) throw new Error(`${t || "time"} is not a time of day (HH:MM)`);
  return Number(m[1]) * 3600 + Number(m[2]) * 60;
}

// "08:00, 18:30" as seconds of the tank's local day.
function times(text) {
  return String(text || "").split(/[,\s]+/).filter((t) => t !== "").map(oneTime);
}

// The levels the lamp is held at by hand (a share per channel), or null while it follows a
// day's programme: a schedule of one point holds its levels the whole day.
export function lampHeld(schedule) {
  const points = schedule && schedule.points ? schedule.points : [];
  return points.length === 1 ? points[0][1] : null;
}

// The level of every channel a day's programme gives at `second` of the day, as the server's
// `Schedule::levels` works it out: between two points each level eases from the one to the
// other (a smoothstep), wrapping over midnight. An empty programme gives [].
export function scheduleLevels(schedule, second) {
  const points = schedule && schedule.points ? schedule.points : [];
  const n = points.length;
  if (n === 0) return [];
  let next = points.findIndex(([t]) => t > second);
  if (next < 0) next = 0;
  const prev = (next + n - 1) % n;
  let t0 = points[prev][0];
  let t1 = points[next][0];
  if (t0 > second) t0 -= 86400;
  if (t1 <= second) t1 += 86400;
  let w = t1 > t0 ? (second - t0) / (t1 - t0) : 0;
  w = w * w * (3 - 2 * w);
  const a = points[prev][1];
  const b = points[next][1];
  return a.map((x, i) => x + (b[i] - x) * w);
}

// "HH:MM" of a second of the day.
export function clockText(second) {
  const m = Math.floor(second / 60) % 1440;
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
}

// The command a form stands for, as the JSON `POST api/command` takes (externally tagged).
// `values` are the form's fields as typed. Throws, with words for people, on what is no
// number or no time; ranges are the server's to judge.
export function commandFor(form, values) {
  switch (form) {
    case "Feed":
      return { Feed: { grams: number(values, "grams") } };
    case "SetLampLevelCap":
      return { SetLampLevelCap: { channel: number(values, "channel"), cap: share(values) } };
    case "SetLampStrength":
      // µmol photons/m²/s at the surface at full power
      return { SetLampStrength: { surface_par: number(values, "surface_par") } };
    case "HoldLamp":
      // the lamp by hand: a schedule of one point holds these levels the whole day
      return { SetSchedule: { points: [[0, values.percents.map((p) => share({ percent: p }))]] } };
    case "ReleaseLamp":
      return { SetSchedule: values.schedule };
    case "SetAlkTarget":
      // meq/L = eq/m³
      return { SetAlkTarget: { eq_m3: number(values, "meq_l") } };
    case "SetCaTarget":
      // mmol/L = mol/m³
      return { SetCaTarget: { mol_m3: number(values, "mmol_l") } };
    case "SetTempTarget":
      return { SetTempTarget: { celsius: number(values, "celsius") } };
    case "SetFeeder":
      return { SetFeeder: { times_s: times(values.times), grams: number(values, "grams") } };
    case "SetSkimmer":
      return { SetSkimmer: { on: Boolean(values.on) } };
    case "SetWaterChanger":
      return { SetWaterChanger: { every_days: number(values, "every_days"), fraction: share(values) } };
    case "WaterChange":
      return { WaterChange: { fraction: share(values) } };
    case "WipeGlass":
      return { WipeGlass: {} };
    case "SetTurbine":
      // tank volumes an hour
      return { SetTurbine: { turbine: number(values, "turbine"), turnover_per_h: number(values, "turnover_per_h") } };
    case "AddAnimal":
      // (the shop's drop: the place the pointer means; the server finds where it stands)
      return { AddAnimal: { species: String(values.species), brain: values.brain, layer: values.layer === "Rock" ? "Rock" :
        "Front", glass: Boolean(values.glass), x: number(values, "x"), y: number(values, "y") } };
    case "RemoveAnimal":
      return { RemoveAnimal: { id: number(values, "id") } };
    case "SetUtcOffset":
      return { SetUtcOffset: { minutes: number(values, "minutes") } };
    case "SetMoonlight":
      return {
        SetMoonlight: {
          lunar: Boolean(values.lunar),
          levels: (values.percents || []).map((p) => share({ percent: p })),
          start_s: typeof values.start_s === "number" ? values.start_s : oneTime(values.start),
          end_s: typeof values.end_s === "number" ? values.end_s : oneTime(values.end),
        },
      };
    default:
      throw new Error(`${form} is not offered here`);
  }
}

// A refusal in words: the status and the server's own text. `reading`: it was a question of
// the public kind (the settings), where 429 means too many questions, not too many wrong keys.
export function explain(status, text, reading = false) {
  switch (status) {
    case 0:
      return `the server did not answer (${text})`;
    case 401:
      return "that key was not accepted";
    case 409:
      return "a fast forward is already running";
    case 413:
      return "the request was too large";
    case 400:
    case 422:
      return text;
    case 429:
      return reading ? "too many questions; trying again shortly" : "too many wrong keys; controls are paused for a minute";
    case 503:
      return "the tank is busy; try again";
    default:
      return `the server answered ${status}: ${text}`;
  }
}

export const hhmm = (s) => `${String(Math.floor(s / 3600)).padStart(2, "0")}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}`;
export const shown = (x) => (typeof x === "number" && Number.isFinite(x) ? String(Number(x.toPrecision(6))) : "");

// What the forms show for the equipment as `api/equipment` gives it: per form, its fields.
export function valuesOf(equipment) {
  const e = equipment;
  return {
    SetTempTarget: { celsius: shown(e.heater.target_c) },
    SetAlkTarget: { meq_l: shown(e.doser.alk_target) },
    SetCaTarget: { mmol_l: shown(e.doser.ca_target) },
    SetSkimmer: { on: Boolean(e.skimmer.on) },
    SetFeeder: { times: e.feeder.times_s.map(hhmm).join(", "), grams: shown(e.feeder.grams) },
    SetWaterChanger: { every_days: shown(e.changer.every_days), percent: shown(e.changer.fraction * 100) },
    SetUtcOffset: { minutes: shown(e.utc_offset_minutes) },
  };
}

// The swatch colour of each of `count` lamp channel rows: CSS `rgb(r, g, b)` from `colours`
// (R, G, B per channel at its full level, as scene.js's lampColours gives them), or "" for
// every row while the colours are not known or are not one per row.
export function channelSwatches(colours, count) {
  if (!colours || colours.length !== 3 * count) return new Array(count).fill("");
  return Array.from({ length: count }, (_, c) => `rgb(${colours[3 * c]}, ${colours[3 * c + 1]}, ${colours[3 * c + 2]})`);
}

// Sends a command with the key; its answer `{ step, saved }`, or the api's error thrown.
export async function sendCommand(api, key, body) {
  return api.post("api/command", body, key);
}

// What an accepted command's answer says.
export function acceptedText(answer) {
  return answer.saved ? "accepted" : "accepted; not yet on disk";
}
