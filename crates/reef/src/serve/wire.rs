//! Frames as messages on the wire, the protocol version, and the HTTP API.
//!
//! Protocol 2. Fields and routes may be added under the same protocol number; the number
//! rises when a field changes meaning or goes away; clients ignore fields they do not know.
//! (Messages too may be added, and are ignored the same way.)
//!
//! What changed from protocol 1 (the rock now has a lit surface and a hidden inside: a rock
//! cell is two slots in the simulation, a sand cell one):
//! - The light picture: a rock cell carries the light its surface receives
//!   (`World::surface_light`, lit from the water in front of and behind the rock as well as from
//!   the water beside it), where it was 0; a sand cell carries the light its film receives
//!   (`LightField::at_slot`; 0 for sand with no water beside or above it), where it was 0. Water
//!   is unchanged.
//! - `/api/cell` for a rock cell: `pore` and `strains` are the surface's (as before: the one slot
//!   a rock cell had); the new object `inside` holds the inside's. Sand and water are unchanged.
//! - `/api/lens` and the films picture: the rock surface's strains only, as before (one entry per
//!   rock or sand cell); what lives in a rock's inside shows only in `/api/cell`'s `inside`.
//!
//! # The stream: `GET /stream` (websocket)
//!
//! A viewer is first sent `{"t":"hello",...}` with the fields of `Hello`, once; hello does not
//! change during a connection (it is made once when the server starts). Then each frame is
//! one text message, `{"t":"frame",...}`, with the fields of `Frame` under their Rust names
//! (not `light_checked` and `pictures`, which are not sent); `films` and
//! `light` there are true when a binary message with that picture follows. A binary message
//! is a tag byte (1 films, 2 light), a step as a little-endian u64, then the bytes in zlib
//! format (what a browser's `DecompressionStream("deflate")` reads). The order of the bytes is
//! given at `Frame::pictures`: 16 bands per slot or cell, slots and cells in
//! row-major order.
//!
//! Order: a frame's pictures come straight after its text, films before light, and never
//! before the text that announces them; nothing else comes between. The step in a picture's
//! header is the step of some earlier or equal frame (where the picture was made, not
//! necessarily the frame it comes with); clients must not interpret it. A
//! joining viewer is sent the newest frame with the newest films and light, which may have been
//! made at an earlier step; a picture whose frame was skipped is sent again with a later frame.
//! Either way it is the picture to show now, whatever step its header holds.
//!
//! Pictures come at most every 5 s of real time while the tank is not on live pace (catching
//! up or fast forwarding); the frames between carry none, and a picture that came due on one
//! of them goes with the next frame that may carry pictures. The last frame of a catch-up or a
//! fast forward, the first on pace, carries the current pictures.
//!
//! The server closes a viewer's connection with a close code:
//! - 1013 when the server is full: the upgrade is accepted without a seat, one text message
//!   `{"t":"full","retry_after_s":30}` is sent, then the close; try again after that many
//!   seconds. (A request to `/stream` that is no websocket upgrade gets a plain 503 with
//!   `Retry-After: 30` instead while the server is full.)
//! - 4001, reason `lagging`, when the viewer fell more than 8 frames behind the others;
//!   reconnect.
//! - 1001, reason `stopped`, when the simulation has stopped (the server is shutting down).
//!   Best-effort: the close frame races the server's own shutdown, so a viewer may instead
//!   see the connection end without it.
//!
//! A viewer whose socket does not take a message within 10 s is dropped without a close frame.
//! What a viewer sends is read (at most 1 KiB a message) and ignored.
//!
//! # Hello
//!
//! - `protocol`: 3. A client that does not know the number must not go on. (3 since the cells
//!   are 6 mm and `cell_mm` says so; protocol 2 had cells of 3 mm and 180 rows.)
//! - `cfg`: `{"length_cells":216,"depth_m":0.65,"seed":7}`; tank length in cells of 6 mm,
//!   distance front to back glass in metres, and the seed the tank was made with.
//! - `width` (= `cfg.length_cells`) and `height` (always 90): cells.
//! - `cell_mm`: the edge of a cell in millimetres (6). An art pixel is 1.5 mm, so a cell is
//!   drawn as `cell_mm / 1.5` art pixels across and down.
//! - `kinds`: one number per cell, row-major from the surface down: 0 water, 1 rock, 2 sand.
//! - `band_centres_nm`: the centre of each of the 16 light bands, in nm.
//! - `lamp_channels`: the names of the lamp's channels, in the order of a frame's `lamp`.
//! - `max_viewers`: the most viewers at once.
//! - `step_s`: tank seconds per step (10); `steps_per_day`: steps per tank day (8640).
//! - `band_full_umol`: 16 numbers, the photon flux per band at the water surface under the
//!   full lamp (every channel at level 1, caps not applied), in µmol photons/m²/s: what a
//!   light byte of 255 stands for in that band. A lowered cap does not change this reference:
//!   a capped lamp shows as light bytes below 255.
//! - `scatter` and `scatter_reach`: the tank's light parameters of those names, for reading
//!   the light picture (which already carries the light of rock and sand; the view need not
//!   compute it). A sand cell with water directly above gets that water's light, any other
//!   gets `scatter` times the mean light of the water cells beside, above and below it, and
//!   none when no water cell touches it. A rock surface gets, per band, the larger of that and
//!   `scatter` times the light an unshaded column of open water has at the rock's row (the
//!   water in front of and behind the rock). Water in shadow gets
//!   `scatter × exp(-(d + 1) / scatter_reach)` of its row's mean lit light, `d` cells from lit water.
//! - `utc_offset_minutes`: the tank's local time, minutes east of UTC, as it was when the
//!   server started (hello does not change). The current offset is the frame's
//!   `utc_offset_minutes`, which follows a later `SetUtcOffset`.
//!
//! # Frame
//!
//! - `step`: steps since the tank was made. A tank day number is `step / steps_per_day`.
//! - `unix_s`: the tank's time of that step, Unix seconds. During a fast forward it runs ahead
//!   of real time and snaps back when the fast forward ends (the clock moves back by the days
//!   run, so the time of day stays).
//! - `utc_offset_minutes`: the tank's local time at this step, minutes east of UTC; the
//!   lamp's schedule and the feeder's times are seconds of this local day.
//! - `mode`: `"Live"` or `{"FastForward":{"done":4320,"total":17280}}`: STEPS done of steps
//!   asked (`total` = days asked × 8640).
//! - `behind_s`: whole seconds the tank is behind real time while it catches up after an
//!   outage, a fast forward or a start, in mode `Live`; 0 when on pace (less than one step
//!   behind) and during a fast forward. A client shows "catching up" while it is above 0.
//!   Catching up, frames come at most twice a second.
//! - `readings`, of the open water: `temp_c` the water temperature in °C, as the simulated
//!   heater and room make it; `ph` on the total scale; `alk` total alkalinity in eq/m³;
//!   `o2`, `tan` (total ammonia), `no2`, `no3`, `po4`, `si`, `ca`, `mg` in mol/m³ (× 1000 for
//!   µmol/L); `salinity` in PSU (a fixed parameter of the tank).
//! - `strains`: the living strains, in the order the tank keeps them (oldest first; a new
//!   strain is added at the end). An id names one strain and is not given again within one
//!   timeline; after a rollback, ids of the abandoned timeline can be given to other strains.
//!   `parent` is `null` for the seed strains. `total_c` is the strain's carbon in the whole
//!   tank, open water and pores, in mol C. `born_step` is the step it appeared at.
//!   `pigment`: `"None"`, `"Brown"` (diatom-like), `"Red"` (red cyanobacteria-like) or
//!   `"Green"` (green algae-like).
//! - `abilities` (in strains and in `Born`): a bit set; bit 0 aerobic heterotroph, 1 ammonia
//!   oxidiser, 2 nitrite oxidiser, 3 denitrifier, 4 phototroph, 5 nitrogen fixer, 6 grazer,
//!   7 silica shell.
//! - `lamp`: each channel's level 0..1 after its cap, in the order of hello's `lamp_channels`:
//!   the levels the next step runs with.
//! - `events`, oldest first, each one of
//!   `{"Born":{"id":7,"parent":3,"step":100,"abilities":17}}` (a mutant strain appeared),
//!   `{"Extinct":{"id":7,"step":100}}` (a strain dwindled to nothing),
//!   `{"Culled":{"id":7,"step":100}}` (removed to stay within the limit on strains),
//!   `{"Command":{"step":100,"text":"Feed { grams: 1.0 }"}}` (a key holder's command took
//!   effect, or the server's own: a rollback, a fast forward started (with the step it
//!   started at), the equipment set for live running; `text` is for people to read, not to
//!   parse). Events are best-effort: the
//!   events of a frame that was skipped never arrive, and a joining viewer gets only those of
//!   the newest frame. A rollback's event arrives one frame late, with the first frame after
//!   the rolled-back tank's next step. The measurement log is the full record.
//! - `films` / `light`: whether a picture of that kind follows (see above). Films:
//!   transmission of the film per band, 255 = clear, one entry per rock or sand cell: for rock,
//!   the film on its surface (what lives in the inside is not in it). Light: the photon flux
//!   per band, linear, 255 = that band's value at the surface under the full lamp (all
//!   channels at level 1). Water: the light in the cell. Rock: the light the rock's surface
//!   receives, from the water beside it and from the water in front of and behind it (a rock
//!   cell with no water beside it in the slice is lit too). Sand: the light its film receives,
//!   0 for sand with no water beside or above it (deep sand, sand against the glass). These
//!   are the light the simulation's films grow by.
//! - `storage_error`: `null`, or why the last save or log write failed; the tank runs on.
//!
//! Numbers that are not finite (NaN, infinity) arrive as `null`, here and in the HTTP API.
//!
//! # HTTP API
//!
//! Every error is `{"error":"why"}` with the status. Day numbers are step days, `step / 8640`.
//!
//! - `GET /api/state`: the newest frame's text, as on the stream, with `films` and `light`
//!   false: no pictures come with it.
//! - `GET /api/cell?x=X&y=Y` (public): for water `{"x","y","kind":"water","light":[16],
//!   "band_nm":[16],"par"}`, light in µmol photons/m²/s per band and `par` their sum from
//!   400 nm; for sand `{"x","y","kind":"sand","pore":{FIELD: mol/m³},"strains":[{"id",
//!   "mol_c"}]}`: `pore` the concentration of every field (dissolved and particulate) in mol
//!   per m³ of the cell's pore water, `strains` the living strains there with `mol_c` their
//!   carbon in the cell's pore space in mol C, densest first (ties by id). For rock the same
//!   keys hold the rock's SURFACE: `pore` in mol per m³ of the surface's own water (its share
//!   of the cell's pore water), `strains` the carbon on the surface; and `"inside":{"pore",
//!   "strains"}` holds the rock's inside in the same form, `pore` in mol per m³ of the inside's
//!   own water (the rest of the cell's pore water), `strains` the carbon in the inside, mol C,
//!   densest first. Sand and water have no `inside` key. 404 outside the tank, 400 when x or y
//!   is missing or not a whole number.
//! - `GET /api/strain/{id}` (public): `{"id","parent","born_step","abilities":[names],
//!   "pigment","descent":[{"id","born_step","abilities"}],"total_c","pool_c",
//!   "open_water_share","inputs":[...],"outputs":[...],"weights":{"w1","b1","w2","b2"}}`;
//!   `descent` is the line back to the seed, nearest first. Not consistent with the frames,
//!   and left so: `abilities` is a list of names here (`AerobicHet`, `AmmOx`, `NitOx`,
//!   `Denit`, `Photo`, `NFix`, `Graze`, `Shell`, in bit order) but a bit set in `descent`, in
//!   frames and in events. 404 when no living strain has the id.
//! - `GET /api/lens?x=X&y=Y&w=W&h=H` (public): a rectangle of cells, W wide and H tall from
//!   (X, Y), for the lens. W and H are 1 to 48; the rectangle is clipped to the tank.
//!   `{"x","y","w","h","cells":[...]}` gives the rectangle as clipped and one entry per cell
//!   of it, row-major: `null` for water, otherwise `[[strain_id, mol_c], ...]`, the three
//!   densest living strains of that sand cell or rock surface, `mol_c` in mol C (as `strains`
//!   in `/api/cell`; for rock the surface's, not the inside's), densest first, an empty list
//!   where nothing lives.
//!   404 when (X, Y) is outside the tank, 400 when W or H is 0 or above 48, or a number is
//!   missing or not a whole number.
//! - `GET /api/equipment` (public): the settings the controls change, as the tank holds them
//!   now: `{"lamp":{"channels":[{"name","spectrum":[16],"max_umol"}]},"lamp_caps":[per
//!   channel],"schedule":{"points":[[second_of_day,[level per channel]],...]},
//!   "heater":{"target_c","watts"},"skimmer":{"on"},"doser":{"alk_target","ca_target",
//!   "max_eq_per_day"},"feeder":{"times_s":[...],"grams"},"changer":{"every_days",
//!   "fraction"},"pumps":[{"x","y","strength"}],"utc_offset_minutes","fast_forward"}`, in
//!   the units of the commands below. A lamp channel's `spectrum` is its share of light in
//!   each of the 16 bands (summing to 1) and `max_umol` its photon flux at the water surface
//!   at level 1, µmol photons/m²/s; `watts` is the heater's power in W; `max_eq_per_day` the
//!   most the doser adds in a day, of either; `feeder.times_s` are seconds of the tank's
//!   local day and `feeder.grams` dry food per meal; `pumps` are fixed (no command changes
//!   them), `strength` positive where water enters the slice, negative where it leaves.
//!   `fast_forward` is true while a fast forward runs: the answer then shows the equipment as
//!   the fast forward runs it (its own water change, no meals), not the key holder's
//!   settings, which come back when it ends. A client must not fill or refresh controls from
//!   an answer with `fast_forward` true (nor while the frames' mode is `FastForward`), so as
//!   not to write those rules back; it asks again once the mode is `Live`.
//! - `GET /api/history?field=F&from_day=A&to_day=B` (public): `{"field":F,"points":[[step,
//!   value],...]}` from the measurement log, one point a tank minute, days A to B inclusive,
//!   at most 60 days (400 otherwise, and for an unknown field). `field` is a dissolved
//!   field's name (`O2`, `Tan`, `Alk`, ...) or `ph`, `omega_arag`, `temp_c`, `par_surface`.
//!   More than 2000 points are thinned by picking evenly spaced points, not by averaging.
//!   The log only appends, so the rows are read in the order written; a row for a step at or
//!   below the last point kept replaces every kept point from that step on (the latest
//!   written wins), and rows above the tank's current step are left out: after a rollback, a
//!   stopped fast forward or a restart, the points are those of the timeline that holds, in
//!   step order, each step once.
//! - The public routes allow 4 questions a second per client (429 with `Retry-After: 1`
//!   above); 503 with `Retry-After: 1` when 32 questions already wait for the simulation or 2
//!   history reads are under way.
//! - Controls need `Authorization: Bearer KEY`. 401 without a key file on the server, or with
//!   a wrong or missing key; 429 with `Retry-After` while the throttle on wrong keys is
//!   closed; 413 for a body over 16 KiB; 400 for a body that is not the JSON asked for; 503
//!   with `Retry-After: 1` when the simulation's queue is full.
//! - `POST /api/command`: one `Command`, externally tagged, answered `{"step":n,"saved":b}`
//!   with the step it was applied at; its effect shows with the next step's frame. Commands
//!   that arrive together (before the same step) are saved together, once, and each is
//!   answered after that save. `saved` says exactly whether the live file was written with
//!   the command in it: true, it survives a kill; false, the live file could not be written,
//!   the command is applied and the tank runs with it, but a kill before the next good save
//!   loses it, and the next save (with the next command, at the next regular save or at
//!   shutdown) writes it. Other storage trouble (a daily copy, the log) does not make
//!   `saved` false; it shows, as does a failed live file, as the frames' `storage_error`.
//!   422 with the reason when the tank refuses it, 409 during a fast forward.
//!   The variants, with their units and limits:
//!   `{"Feed":{"grams":g}}` food now, 0 < g <= the tank's limit (a fixed amount per litre);
//!   `{"SetLampLevelCap":{"channel":i,"cap":c}}` channel index in `lamp_channels`, cap 0..1;
//!   `{"SetSchedule":{"points":[[second_of_day,[level per channel]],...]}}` seconds of the
//!   tank's local day 0..86399, increasing, levels 0..1;
//!   `{"SetMoonlight":{"lunar":true,"levels":[level per channel],"start_s":s,"end_s":e}}` the
//!   lamp's moonlight: levels at full moon 0..0.2, shining between two seconds of the local
//!   day 0..86399 (the window may wrap over midnight); `lunar` false gives the full level
//!   every night;
//!   `{"SetAlkTarget":{"eq_m3":a}}` 1..5 eq/m³;
//!   `{"SetCaTarget":{"mol_m3":c}}` 8..13 mol/m³;
//!   `{"SetTempTarget":{"celsius":t}}` 18..32 °C;
//!   `{"SetFeeder":{"times_s":[s,...],"grams":g}}` at most 12 seconds of the local day,
//!   each 0..86399, g grams a meal 0..the feed limit;
//!   `{"SetSkimmer":{"on":true}}`;
//!   `{"SetWaterChanger":{"every_days":d,"fraction":f}}` d 0 (off) or 1/24..365 days,
//!   f 0..0.5 of the open water;
//!   `{"WaterChange":{"fraction":f}}` now, 0 < f <= 1;
//!   `{"SetUtcOffset":{"minutes":m}}` -720..840, the tank's local time for the lamp and
//!   feeder;
//!   `{"AddCoral":{"species":"name","form":"name","brain":"Naive","layer":"Rock","x":x,"y":y}}`
//!   a frag at fine cell (x, y) (cells of 3 mm, row 0 at the surface) of the layer `"Rock"` or
//!   `"Front"`: a stony frag's middle, a soft frag's left foot. Refused (422) if the species
//!   or its colour form is unknown, if the frag does not fit in open water or has nothing to
//!   stand on (rock; in the front layer also the bed, or rock behind it), if it would reach
//!   the surface row or come within 2 cells of another colony, or if the tank holds as many
//!   patches as it may. `brain` `{"Stock":n}` gives the frag network n of its species' stock
//!   (best first); refused if the stock holds no such network;
//!   `{"RemoveCoral":{"id":n}}` takes a colony out, living or dead;
//!   `{"Disturb":{"layer":"Rock","x":x,"y":y,"radius_cells":r}}` brushes the corals of a layer
//!   within r fine cells (1..20) of (x, y): they feel the touch and lose a little tissue.
//! - `POST /api/fast-forward` `{"days":n}`: 202 `{"days":n}` as soon as it starts; frames show
//!   the progress. 422 for days outside 1..3650, and for more days than the daily copies
//!   kept minus one (at most 29 with the default 30 copies), since the copy to roll back to
//!   must outlive it. 409 while one runs. Stopped part way (the server shuts down), it keeps
//!   the whole days done; the unfinished day is dropped, and the note in the log names the
//!   void step range.
//! - `POST /api/rollback` `{"day":n}`: 200 `{"step":n}`, the step the tank is at now; 422
//!   when there is no loadable copy of that day. Once the rolled-back tank is saved, copies of
//!   later days are set aside in `copies/abandoned/` (no longer listed, not deleted; the
//!   previous set aside is replaced); if that save fails, they stay where they are.
//! - `GET /api/copies`: `[{"day":n,"bytes":n}]`, oldest first.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use reef_core::Event;
use serde::Serialize;

use super::frame::{Frame, Hello, Mode, Readings, StrainRow};
use super::pictures::{TAG_FILMS, TAG_LIGHT, WIRE_ORDER};

pub const PROTOCOL: u32 = 3;

/// One frame, ready to send to every viewer.
pub struct Encoded {
    pub text: String,
    /// The binary messages after the text: tag and message, in wire order.
    pub pictures: Vec<(u8, Vec<u8>)>,
}

#[derive(Serialize)]
struct HelloText<'a> {
    t: &'static str,
    #[serde(flatten)]
    hello: &'a Hello,
}

#[derive(Serialize)]
struct FrameText<'a> {
    t: &'static str,
    step: u64,
    unix_s: i64,
    mode: &'a Mode,
    readings: &'a Readings,
    strains: &'a [StrainRow],
    lamp: &'a [f64],
    events: &'a [Event],
    films: bool,
    light: bool,
    storage_error: &'a Option<String>,
    behind_s: u64,
    utc_offset_minutes: i32,
}

pub fn encode_hello(h: &Hello) -> String {
    serde_json::to_string(&HelloText { t: "hello", hello: h }).expect("a hello always serialises")
}

pub fn encode(frame: &Frame) -> Encoded {
    let pictures: Vec<(u8, Vec<u8>)> = WIRE_ORDER
        .into_iter()
        .filter_map(|tag| frame.pictures.sent(tag).map(|b| (tag, binary(tag, frame.step, b))))
        .collect();
    let tags: Vec<u8> = pictures.iter().map(|(t, _)| *t).collect();
    Encoded { text: encode_text(frame, &tags), pictures }
}

/// The text of a frame, saying which pictures (by tag) follow it.
pub fn encode_text(frame: &Frame, follow: &[u8]) -> String {
    let text = FrameText {
        t: "frame",
        step: frame.step,
        unix_s: frame.unix_s,
        mode: &frame.mode,
        readings: &frame.readings,
        strains: &frame.strains,
        lamp: &frame.lamp,
        events: &frame.events,
        films: follow.contains(&TAG_FILMS),
        light: follow.contains(&TAG_LIGHT),
        storage_error: &frame.storage_error,
        behind_s: frame.behind_s,
        utc_offset_minutes: frame.utc_offset_minutes,
    };
    serde_json::to_string(&text).expect("a frame always serialises")
}

/// Tag, step, then the bytes compressed.
pub fn binary(tag: u8, step: u64, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + bytes.len() / 4);
    out.push(tag);
    out.extend_from_slice(&step.to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::fast());
    z.write_all(bytes).expect("writing to memory cannot fail");
    z.finish().expect("writing to memory cannot fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::frame::hello;
    use reef_core::World;
    use serde_json::Value;
    use std::io::Read;

    fn world() -> World {
        crate::test_world::small(3, 0)
    }

    fn inflate(msg: &[u8], tag: u8, step: u64) -> Vec<u8> {
        assert_eq!(msg[0], tag);
        assert_eq!(u64::from_le_bytes(msg[1..9].try_into().unwrap()), step);
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&msg[9..]).read_to_end(&mut out).unwrap();
        out
    }

    fn close(v: &Value, x: f64) -> bool {
        let y = v.as_f64().unwrap();
        (y - x).abs() <= 1e-12 * x.abs().max(1e-300)
    }

    #[test]
    fn encode_round_trips() {
        let mut w = world();
        w.step = 4321;
        let events = vec![Event::Extinct { id: 3, step: 4320 }, Event::Command { step: 4321, text: "Feed".into() }];
        let mut f = Frame::of(&w, None, Mode::FastForward { done: 2, total: 9 }, events);
        f.storage_error = Some("disk full".into());
        f.behind_s = 4200;
        f.utc_offset_minutes = -90;
        let e = encode(&f);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["t"], "frame");
        assert_eq!(v["step"], 4321);
        assert_eq!(v["unix_s"], 43210);
        assert_eq!(v["mode"]["FastForward"]["done"], 2);
        assert_eq!(v["mode"]["FastForward"]["total"], 9);
        assert_eq!(v["storage_error"], "disk full");
        assert_eq!(v["behind_s"], 4200);
        assert_eq!(v["utc_offset_minutes"], -90);
        assert_eq!(v["films"], true);
        assert_eq!(v["light"], true);
        assert_eq!(v["events"][0]["Extinct"]["id"], 3);
        assert_eq!(v["events"][1]["Command"]["text"], "Feed");
        let r = &f.readings;
        for (name, x) in [
            ("temp_c", r.temp_c),
            ("ph", r.ph),
            ("o2", r.o2),
            ("tan", r.tan),
            ("no2", r.no2),
            ("no3", r.no3),
            ("po4", r.po4),
            ("si", r.si),
            ("alk", r.alk),
            ("ca", r.ca),
            ("mg", r.mg),
            ("salinity", r.salinity),
        ] {
            assert!(close(&v["readings"][name], x), "{name}: {} vs {x}", v["readings"][name]);
        }
        let strains = v["strains"].as_array().unwrap();
        assert_eq!(strains.len(), f.strains.len());
        for (j, s) in strains.iter().zip(&f.strains) {
            assert_eq!(j["id"], s.id);
            assert_eq!(j["parent"].as_u64().map(|p| p as u32), s.parent);
            assert_eq!(j["abilities"], s.abilities);
            assert_eq!(j["pigment"], format!("{:?}", s.pigment));
            assert!(close(&j["total_c"], s.total_c));
            assert_eq!(j["born_step"], s.born_step);
        }
        let lamp: Vec<f64> = v["lamp"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert_eq!(lamp.len(), f.lamp.len());
        assert!(lamp.iter().zip(&f.lamp).all(|(a, b)| (a - b).abs() <= 1e-12));
        assert!(["light_checked", "pictures"].iter().all(|k| v.get(k).is_none()));

        let tags: Vec<u8> = e.pictures.iter().map(|(t, _)| *t).collect();
        assert_eq!(tags, vec![TAG_FILMS, TAG_LIGHT]);
        assert_eq!(inflate(&e.pictures[0].1, TAG_FILMS, 4321), **f.pictures.sent(TAG_FILMS).unwrap());
        assert_eq!(inflate(&e.pictures[1].1, TAG_LIGHT, 4321), **f.pictures.sent(TAG_LIGHT).unwrap());

        // without pictures there are no binary messages
        w.step = 4322;
        let next = Frame::of(&w, Some(&f), Mode::Live, Vec::new());
        let e = encode(&next);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["mode"], "Live");
        assert_eq!(v["films"], false);
        assert_eq!(v["light"], false);
        assert_eq!(v["storage_error"], Value::Null);
        assert_eq!(v["behind_s"], 0);
        assert!(e.pictures.is_empty());
    }

    #[test]
    fn protocol_number_is_in_hello() {
        let w = world();
        let h = hello(&w, 20);
        let v: Value = serde_json::from_str(&encode_hello(&h)).unwrap();
        assert_eq!(v["t"], "hello");
        assert_eq!(v["protocol"], PROTOCOL);
        assert_eq!(v["width"], 75);
        assert_eq!(v["height"], 90);
        assert_eq!(v["kinds"].as_array().unwrap().len(), 6750);
        assert_eq!(v["cfg"]["length_cells"], 75);
        assert_eq!(v["lamp_channels"][3], "white");
        assert_eq!(v["band_centres_nm"][15], 690.0);
        assert_eq!(v["max_viewers"], 20);
        assert_eq!(v["step_s"], 10);
        assert_eq!(v["steps_per_day"], 8640);
        assert_eq!(v["band_full_umol"].as_array().unwrap().len(), 16);
        assert_eq!(v["scatter"], w.params.light.scatter);
        assert_eq!(v["scatter_reach"], w.params.light.scatter_reach);
        assert_eq!(v["utc_offset_minutes"], 0);
    }

    #[test]
    fn protocol_is_3() {
        assert_eq!(PROTOCOL, 3);
        let v: Value = serde_json::from_str(&encode_hello(&hello(&world(), 20))).unwrap();
        assert_eq!(v["protocol"], 3);
    }

    #[test]
    fn hello_names_the_cell_size() {
        let v: Value = serde_json::from_str(&encode_hello(&hello(&world(), 20))).unwrap();
        assert_eq!(v["cell_mm"], 6);
        // 54 cm of water in cells of that size
        assert_eq!(v["height"].as_u64().unwrap() * v["cell_mm"].as_u64().unwrap(), 540);
    }

    #[test]
    fn non_finite_numbers_arrive_as_null() {
        let mut f = Frame::of(&world(), None, Mode::Live, Vec::new());
        f.readings.ph = f64::NAN;
        f.readings.o2 = f64::INFINITY;
        let v: Value = serde_json::from_str(&encode_text(&f, &[])).unwrap();
        assert_eq!(v["readings"]["ph"], Value::Null);
        assert_eq!(v["readings"]["o2"], Value::Null);
    }
}
