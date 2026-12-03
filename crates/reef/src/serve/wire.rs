//! Frames as messages on the wire, and the protocol version.
//!
//! A viewer is first sent `{"t":"hello",...}` with the fields of `Hello`. Then each frame is
//! one text message, `{"t":"frame",...}`, with the fields of `Frame` under their Rust names
//! (not `light_checked`, `light_held` and `films_held`, which are not sent); `films` and
//! `light` there are true when a binary message with that picture follows. A binary message
//! is a tag byte (1 films, 2 light), the step as a little-endian u64, then the bytes in zlib
//! format (what a browser's `DecompressionStream("deflate")` reads). The order of the bytes is
//! given at `Frame::films` and `Frame::light`: 16 bands per slot or cell, slots and cells in
//! row-major order.
//!
//! The step of a picture is the step it was made at. A joining viewer is sent the newest frame
//! with the newest films and light, which may be older than that frame: their step can then be
//! lower than the step of the frame text they follow. They are still the pictures to show; a
//! client must not discard a picture for being older than the frame. The same holds for a
//! picture sent again with a later frame because the frame that carried it was skipped.
//!
//! `GET /api/state` returns the newest frame's text with `films` and `light` false: no binary
//! messages come with it.
//!
//! Shapes of the values that come from the simulation core:
//! - `mode`: `"Live"` or `{"FastForward":{"done":2,"total":9}}` (days done of days asked).
//! - `events`, oldest first, each one of
//!   `{"Born":{"id":7,"parent":3,"step":100,"abilities":17}}` (a mutant strain appeared),
//!   `{"Extinct":{"id":7,"step":100}}` (a strain dwindled to nothing),
//!   `{"Culled":{"id":7,"step":100}}` (removed to stay within the limit on strains),
//!   `{"Command":{"step":100,"text":"Feed { grams: 1.0 }"}}` (a key holder's command took
//!   effect; `text` is for people to read, not to parse).
//! - `strains[].pigment`: `"None"`, `"Brown"` (diatom-like), `"Red"` (red cyanobacteria-like)
//!   or `"Green"` (green algae-like). `parent` is `null` for the seed strains.
//! - `abilities` (in strains and in `Born`): a bit set; bit 0 aerobic heterotroph, 1 ammonia
//!   oxidiser, 2 nitrite oxidiser, 3 denitrifier, 4 phototroph, 5 nitrogen fixer, 6 grazer,
//!   7 silica shell.
//! - `cfg` in hello: `{"length_cells":432,"depth_m":0.65,"seed":7}`; tank length in cells of
//!   3 mm, distance front to back glass in metres, and the seed the tank was made with.
//!   `height` is always 180 cells.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use reef_core::Event;
use serde::Serialize;

use super::frame::{Frame, Hello, Mode, Readings, StrainRow};

pub const PROTOCOL: u32 = 1;

pub const TAG_FILMS: u8 = 1;
pub const TAG_LIGHT: u8 = 2;

/// One frame, ready to send to every viewer.
pub struct Encoded {
    pub text: String,
    pub films: Option<Vec<u8>>,
    pub light: Option<Vec<u8>>,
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
}

pub fn encode_hello(h: &Hello) -> String {
    serde_json::to_string(&HelloText { t: "hello", hello: h }).expect("a hello always serialises")
}

pub fn encode(frame: &Frame) -> Encoded {
    Encoded {
        text: encode_text(frame, frame.films.is_some(), frame.light.is_some()),
        films: frame.films.as_ref().map(|b| binary(TAG_FILMS, frame.step, b)),
        light: frame.light.as_ref().map(|b| binary(TAG_LIGHT, frame.step, b)),
    }
}

/// The text of a frame, saying whether a films and a light message follow it.
pub fn encode_text(frame: &Frame, films: bool, light: bool) -> String {
    let text = FrameText {
        t: "frame",
        step: frame.step,
        unix_s: frame.unix_s,
        mode: &frame.mode,
        readings: &frame.readings,
        strains: &frame.strains,
        lamp: &frame.lamp,
        events: &frame.events,
        films,
        light,
        storage_error: &frame.storage_error,
    };
    serde_json::to_string(&text).expect("a frame always serialises")
}

/// Tag, step, then the bytes compressed.
fn binary(tag: u8, step: u64, bytes: &[u8]) -> Vec<u8> {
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
    use reef_core::{Params, World, WorldConfig};
    use serde_json::Value;
    use std::io::Read;

    fn world() -> World {
        World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 }, Params::default_params(), 0).unwrap()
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
        let e = encode(&f);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["t"], "frame");
        assert_eq!(v["step"], 4321);
        assert_eq!(v["unix_s"], 43210);
        assert_eq!(v["mode"]["FastForward"]["done"], 2);
        assert_eq!(v["mode"]["FastForward"]["total"], 9);
        assert_eq!(v["storage_error"], "disk full");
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
        assert!(["light_checked", "light_held", "films_held"].iter().all(|k| v.get(k).is_none()));

        assert_eq!(inflate(e.films.as_ref().unwrap(), TAG_FILMS, 4321), **f.films.as_ref().unwrap());
        assert_eq!(inflate(e.light.as_ref().unwrap(), TAG_LIGHT, 4321), **f.light.as_ref().unwrap());

        // without pictures there are no binary messages
        w.step = 4322;
        let next = Frame::of(&w, Some(&f), Mode::Live, Vec::new());
        let e = encode(&next);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["mode"], "Live");
        assert_eq!(v["films"], false);
        assert_eq!(v["light"], false);
        assert_eq!(v["storage_error"], Value::Null);
        assert!(e.films.is_none() && e.light.is_none());
    }

    #[test]
    fn protocol_number_is_in_hello() {
        let w = world();
        let h = hello(&w, 20);
        let v: Value = serde_json::from_str(&encode_hello(&h)).unwrap();
        assert_eq!(v["t"], "hello");
        assert_eq!(v["protocol"], PROTOCOL);
        assert_eq!(v["width"], 150);
        assert_eq!(v["height"], 180);
        assert_eq!(v["kinds"].as_array().unwrap().len(), 27000);
        assert_eq!(v["cfg"]["length_cells"], 150);
        assert_eq!(v["lamp_channels"][3], "white");
        assert_eq!(v["band_centres_nm"][15], 690.0);
        assert_eq!(v["max_viewers"], 20);
    }
}
