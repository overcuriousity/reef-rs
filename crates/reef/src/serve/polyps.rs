//! The polyps picture (tag 9): where every settled Aiptasia polyp stands and how it looks, for
//! the viewers to draw. A polyp adrift is in no picture: not here, and its piece is not among
//! the corals' (`corals` leaves an anemone's colony and piece out); it is drawn again once it
//! has settled.

use reef_core::World;
use reef_core::animal::polyp::Polyp;
use reef_core::coral::anemone::{below_crown, crown_areas};
use reef_core::coral::brain::COUT_ATTACK;

use super::corals::angle_byte;
use super::frame::to_byte;

/// Bytes per polyp in the picture.
pub const POLYP_BYTES: usize = 16;
/// Flag bits of a polyp.
pub const FLAG_CREEPING: u8 = 1;
pub const FLAG_STINGING: u8 = 2;

/// The polyps picture of the world: `u32 n`, then per polyp not adrift 16 bytes, little-endian,
/// in the order of `Animals::polyps`: `id: u32` (its low 32 bits), `x: u16`, `y: u16` (the
/// foot's fine cell), `layer: u8` (0 rock, 1 front), `stage: u8`, `normal: i8` (`angle_byte`,
/// as a stalk's angle), `ext: u8` (the crown's mean extension, × 255), `sym: u8` (the
/// symbionts' carbon over the full density `sym_c_m2` of the whole body's tissue area, × 255,
/// held to the byte), `cells: u8` (how many fine cells its body covers), `flags: u8` (bit 0
/// creeping, bit 1 stinging), `pad: u8` (0).
pub fn picture(world: &World) -> Vec<u8> {
    let settled: Vec<&Polyp> = world.animals.polyps.iter().filter(|p| !p.adrift).collect();
    let mut out = Vec::with_capacity(4 + settled.len() * POLYP_BYTES);
    out.extend_from_slice(&(settled.len() as u32).to_le_bytes());
    for p in settled {
        put(&mut out, world, p);
    }
    out
}

fn put(out: &mut Vec<u8>, world: &World, p: &Polyp) {
    let colony = world.corals.colonies.iter().find(|c| c.id == p.colony);
    let (ext, sym, cells) = match colony {
        Some(c) => {
            let sp = &world.corals.species[c.species as usize];
            let (ext, sym) = match sp.anemone.as_ref() {
                Some(an) => {
                    // the crown's cells, or every cell while there is no crown yet (as the
                    // polyp's senses read it)
                    let below = below_crown(an);
                    let crown: &[_] = if c.cells.len() > below { &c.cells[below..] } else { &c.cells };
                    let ext = crown.iter().map(|k| f64::from(k.ext)).sum::<f64>() / crown.len().max(1) as f64;
                    let area = c.cells.len() as f64 * c.patch_area_m2(sp) + crown_areas(c, an).iter().sum::<f64>();
                    let sym = c.cells.iter().map(|k| k.sym_c).sum::<f64>() / (sp.body.sym_c_m2 * area);
                    (ext, sym)
                }
                None => (0.0, 0.0),
            };
            (ext, sym, c.cells.len().min(usize::from(u8::MAX)) as u8)
        }
        None => (0.0, 0.0, 0),
    };
    let mut flags = 0;
    if p.state.creep_left > 0.0 {
        flags |= FLAG_CREEPING;
    }
    if p.state.out[COUT_ATTACK] > 0.0 {
        flags |= FLAG_STINGING;
    }
    out.extend_from_slice(&(p.id as u32).to_le_bytes());
    out.extend_from_slice(&p.foot.0.to_le_bytes());
    out.extend_from_slice(&p.foot.1.to_le_bytes());
    out.push(p.layer as u8);
    out.push(p.stage);
    out.push(angle_byte(p.normal) as u8);
    out.push(to_byte(ext));
    out.push(to_byte(sym));
    out.push(cells);
    out.push(flags);
    out.push(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }

    #[test]
    fn the_picture_holds_every_settled_polyp_in_sixteen_bytes() {
        let mut w = crate::test_world::with_polyp(3);
        assert_eq!(picture(&w).len(), 4 + POLYP_BYTES);
        // a second polyp that has let go of the rock is left out
        let mut second = w.animals.polyps[0].clone();
        second.id += 100;
        second.adrift = true;
        w.animals.polyps.push(second);
        let bytes = picture(&w);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 1);
        assert_eq!(bytes.len(), 4 + POLYP_BYTES);
        let p = &w.animals.polyps[0];
        let b = &bytes[4..];
        assert_eq!(u32::from_le_bytes(b[0..4].try_into().unwrap()), p.id as u32);
        assert_eq!((u16_at(b, 4), u16_at(b, 6)), p.foot);
        assert_eq!((b[8], b[9], b[10] as i8), (0, p.stage, 0));
        let cells = w.corals.colonies.iter().find(|c| c.id == p.colony).unwrap().cells.len();
        assert_eq!(b[13] as usize, cells);
        assert_eq!((b[14], b[15]), (0, 0), "not creeping, not stinging, no padding");
    }

    #[test]
    fn extension_and_symbionts_scale_to_a_byte() {
        let mut w = crate::test_world::with_polyp(3);
        let cs = w.animals.polyps[0].colony;
        let at = w.corals.colonies.iter().position(|c| c.id == cs).unwrap();
        // a fully open crown: every cell fully extended
        for cell in &mut w.corals.colonies[at].cells {
            cell.ext = 1.0;
        }
        let open = picture(&w);
        assert_eq!(open[4 + 11], 255);
        for cell in &mut w.corals.colonies[at].cells {
            cell.ext = 0.0;
        }
        assert_eq!(picture(&w)[4 + 11], 0);
        // symbionts: none, and far over the full density (held to 255)
        for cell in &mut w.corals.colonies[at].cells {
            cell.sym_c = 0.0;
        }
        assert_eq!(picture(&w)[4 + 12], 0);
        for cell in &mut w.corals.colonies[at].cells {
            cell.sym_c = 1.0;
        }
        assert_eq!(picture(&w)[4 + 12], 255);
        // flags: creeping and stinging
        w.animals.polyps[0].state.creep_left = 3.0;
        w.animals.polyps[0].state.out[COUT_ATTACK] = 1.0;
        assert_eq!(picture(&w)[4 + 14], FLAG_CREEPING | FLAG_STINGING);
    }
}
