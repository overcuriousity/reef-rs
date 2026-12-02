//! Rock and sand, generated from the world's seed.
//!
//! A sand bed covers the bottom. Rock mounds stand on it, shaped by a smooth profile plus
//! noise, with a few caves carved into each. The top fifth of the tank stays open water.

use std::path::Path;

use crate::config::{HEIGHT_CELLS, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::rng::{hash64, unit};

/// Rows `0..OPEN_ROWS` are always water.
const OPEN_ROWS: usize = 36;
const SAND_MIN: i64 = 10;
const SAND_MAX: i64 = 16;
/// Rock should cover about this share of the slice; the generator steers towards it.
const ROCK_TARGET: f64 = 0.16;
const ROCK_LOW: f64 = 0.10;
const ROCK_HIGH: f64 = 0.22;

// Tags that keep the hashed quantities independent of each other.
const TAG_NOISE: u64 = 1;
const TAG_MOUND: u64 = 2;
const TAG_CAVE: u64 = 3;

/// Smooth value noise along one axis.
fn noise(seed: u64, octave: u64, x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let at = |k: f64| unit(hash64(seed, TAG_NOISE, octave, k as i64 as u64));
    let (a, b) = (at(i), at(i + 1.0));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

struct Mound {
    centre: f64,
    half_width: f64,
    height: f64,
}

fn mounds(cfg: &WorldConfig) -> Vec<Mound> {
    let len = cfg.length_cells as f64;
    let n = (len / 110.0).round() as u64 + 1;
    let span = len / n as f64;
    (0..n)
        .map(|i| {
            let r = |k: u64| unit(hash64(cfg.seed, TAG_MOUND, i, k));
            Mound {
                centre: (i as f64 + 0.5 + (r(0) - 0.5) * 0.6) * span,
                half_width: (0.28 + 0.14 * r(1)) * span,
                height: 35.0 + 60.0 * r(2),
            }
        })
        .collect()
}

/// Sand thickness per column and rock height above the sand, for a given height scale.
fn profile(cfg: &WorldConfig, ms: &[Mound], height_scale: f64) -> (Vec<i64>, Vec<i64>) {
    let mut sand = Vec::with_capacity(cfg.length_cells);
    let mut rock = Vec::with_capacity(cfg.length_cells);
    for x in 0..cfg.length_cells {
        let xf = x as f64;
        let s = (13.0 + (noise(cfg.seed, 0, xf / 23.0) - 0.5) * 6.0).round() as i64;
        let s = s.clamp(SAND_MIN, SAND_MAX);
        let mut h: f64 = 0.0;
        for m in ms {
            let d = (xf - m.centre) / m.half_width;
            if d.abs() < 1.0 {
                h = h.max(m.height * height_scale * (1.0 - d * d).powf(0.8));
            }
        }
        if h > 2.0 {
            h += (noise(cfg.seed, 1, xf / 5.0) - 0.5) * 10.0;
            h += (noise(cfg.seed, 2, xf / 13.0) - 0.5) * 14.0;
        }
        let limit = HEIGHT_CELLS as i64 - s - OPEN_ROWS as i64 - 1;
        let h = (h.round() as i64).clamp(0, limit);
        sand.push(s);
        rock.push(if h > 1 { h } else { 0 });
    }
    (sand, rock)
}

fn kinds_from(cfg: &WorldConfig, sand: &[i64], rock: &[i64]) -> Vec<CellKind> {
    let (w, h) = (cfg.length_cells, HEIGHT_CELLS);
    let mut kinds = vec![CellKind::Water; w * h];
    for x in 0..w {
        let sand_top = h as i64 - sand[x];
        let rock_top = sand_top - rock[x];
        for y in rock_top..sand_top {
            kinds[y as usize * w + x] = CellKind::Rock;
        }
        for y in sand_top..h as i64 {
            kinds[y as usize * w + x] = CellKind::Sand;
        }
    }
    kinds
}

fn rock_fraction(kinds: &[CellKind]) -> f64 {
    kinds.iter().filter(|k| **k == CellKind::Rock).count() as f64 / kinds.len() as f64
}

/// True if every rock cell reaches the sand through rock cells.
fn rock_is_connected(w: usize, h: usize, kinds: &[CellKind]) -> bool {
    let neighbours = |i: usize| {
        let (x, y) = (i % w, i / w);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
    };
    let mut seen = vec![false; kinds.len()];
    let mut stack: Vec<usize> = (0..kinds.len())
        .filter(|&i| kinds[i] == CellKind::Rock && neighbours(i).any(|n| kinds[n] == CellKind::Sand))
        .collect();
    for &i in &stack {
        seen[i] = true;
    }
    while let Some(i) = stack.pop() {
        for n in neighbours(i) {
            if kinds[n] == CellKind::Rock && !seen[n] {
                seen[n] = true;
                stack.push(n);
            }
        }
    }
    (0..kinds.len()).all(|i| kinds[i] != CellKind::Rock || seen[i])
}

/// Carves one to three elliptical caves into each mound, skipping any that would detach rock.
fn carve_caves(cfg: &WorldConfig, ms: &[Mound], sand: &[i64], rock: &[i64], kinds: &mut [CellKind]) {
    let (w, h) = (cfg.length_cells, HEIGHT_CELLS);
    for (i, m) in ms.iter().enumerate() {
        let r = |cave: u64, k: u64| unit(hash64(cfg.seed, TAG_CAVE, i as u64 * 16 + cave, k));
        let count = 1 + (r(0, 9) * 3.0) as u64;
        for cave in 0..count {
            let cx = m.centre + (r(cave, 0) - 0.5) * 1.2 * m.half_width;
            let col = (cx.round() as i64).clamp(0, w as i64 - 1) as usize;
            if rock[col] < 12 {
                continue;
            }
            let sand_top = (h as i64 - sand[col]) as f64;
            let cy = sand_top - 4.0 - r(cave, 1) * (rock[col] as f64 - 8.0);
            let (rx, ry) = (5.0 + 5.0 * r(cave, 2), 4.0 + 3.0 * r(cave, 3));
            let before = kinds.to_vec();
            for y in 0..h {
                for x in 0..w {
                    let (dx, dy) = ((x as f64 - cx) / rx, (y as f64 - cy) / ry);
                    if dx * dx + dy * dy < 1.0 && kinds[y * w + x] == CellKind::Rock {
                        kinds[y * w + x] = CellKind::Water;
                    }
                }
            }
            if !rock_is_connected(w, h, kinds) {
                kinds.copy_from_slice(&before);
            }
        }
    }
}

/// The rock and sand layout for a world. The same configuration always gives the same layout.
pub fn generate_layout(cfg: &WorldConfig) -> Grid {
    let ms = mounds(cfg);
    // Mound area grows with height, so steer the rock share by rescaling heights.
    let mut scale = 1.0;
    let mut result = None;
    for _ in 0..8 {
        let (sand, rock) = profile(cfg, &ms, scale);
        let mut kinds = kinds_from(cfg, &sand, &rock);
        carve_caves(cfg, &ms, &sand, &rock, &mut kinds);
        let frac = rock_fraction(&kinds);
        let ok = (ROCK_LOW..=ROCK_HIGH).contains(&frac);
        result = Some(kinds);
        if ok {
            break;
        }
        scale *= ROCK_TARGET / frac.max(0.01);
    }
    Grid::new(cfg.length_cells, HEIGHT_CELLS, result.expect("at least one attempt ran"))
}

/// Writes the layout as a PNG, one pixel per cell, for choosing among seeds.
pub fn write_layout_png(grid: &Grid, path: &Path) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, grid.w as u32, grid.h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
    let mut data = Vec::with_capacity(grid.w * grid.h * 3);
    for &k in grid.kinds_bytes() {
        data.extend_from_slice(match k {
            0 => &[20, 60, 110],
            1 => &[90, 80, 130],
            _ => &[220, 205, 160],
        });
    }
    writer.write_image_data(&data).map_err(std::io::Error::other)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::grid::{CellKind, Grid};

    /// Every rock cell reaches the sand bed through rock cells.
    fn all_rock_reaches_sand(g: &Grid) -> bool {
        let mut seen = vec![false; g.w * g.h];
        let mut stack = Vec::new();
        for y in 0..g.h {
            for x in 0..g.w {
                if g.kind(x, y) == CellKind::Rock
                    && g.neighbours(x, y).any(|(nx, ny)| g.kind(nx, ny) == CellKind::Sand)
                {
                    seen[y * g.w + x] = true;
                    stack.push((x, y));
                }
            }
        }
        while let Some((x, y)) = stack.pop() {
            for (nx, ny) in g.neighbours(x, y) {
                if g.kind(nx, ny) == CellKind::Rock && !seen[ny * g.w + nx] {
                    seen[ny * g.w + nx] = true;
                    stack.push((nx, ny));
                }
            }
        }
        (0..g.w * g.h).all(|i| g.kind(i % g.w, i / g.w) != CellKind::Rock || seen[i])
    }

    /// In every column the sand is one unbroken run from the bottom, `lo..=hi` cells thick.
    fn sand_thickness_in(g: &Grid, lo: usize, hi: usize) -> bool {
        (0..g.w).all(|x| {
            let run = (0..g.h).rev().take_while(|&y| g.kind(x, y) == CellKind::Sand).count();
            let total = (0..g.h).filter(|&y| g.kind(x, y) == CellKind::Sand).count();
            run == total && (lo..=hi).contains(&run)
        })
    }

    #[test]
    fn layout_rules_hold_for_many_seeds_and_sizes() {
        for seed in [0u64, 1, 7, 42, u64::MAX] {
            for len in [150usize, 432, 834] {
                let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
                let g = generate_layout(&cfg);
                assert_eq!((g.w, g.h), (len, 180));
                for x in 0..len {
                    assert_eq!(g.kind(x, 179), CellKind::Sand);
                    for y in 0..36 {
                        assert_eq!(g.kind(x, y), CellKind::Water);
                    }
                }
                let rock =
                    (0..len * 180).filter(|i| g.kind(i % len, i / len) == CellKind::Rock).count() as f64;
                let frac = rock / (len * 180) as f64;
                assert!((0.08..=0.25).contains(&frac), "seed {seed} len {len}: rock fraction {frac}");
                assert!(all_rock_reaches_sand(&g), "seed {seed} len {len}: floating rock");
                assert!(sand_thickness_in(&g, 10, 16), "seed {seed} len {len}: sand bed");
            }
        }
    }

    #[test]
    fn layout_is_deterministic() {
        let c = WorldConfig::reference(7);
        assert_eq!(generate_layout(&c).kinds_bytes(), generate_layout(&c).kinds_bytes());
        assert_ne!(
            generate_layout(&c).kinds_bytes(),
            generate_layout(&WorldConfig::reference(8)).kinds_bytes()
        );
    }

    #[test]
    fn layouts_have_caves() {
        // A cave shows up as water with rock somewhere above it in the same column.
        let g = generate_layout(&WorldConfig::reference(7));
        let covered = (0..g.w).any(|x| {
            let top = (0..g.h).find(|&y| g.kind(x, y) == CellKind::Rock);
            top.is_some_and(|t| (t..g.h).any(|y| g.kind(x, y) == CellKind::Water))
        });
        assert!(covered, "no water under rock anywhere");
    }

    #[test]
    fn png_preview_has_one_pixel_per_cell() {
        let g = generate_layout(&WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 });
        let path = std::env::temp_dir().join(format!("reef-layout-test-{}.png", std::process::id()));
        write_layout_png(&g, &path).unwrap();
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let reader = dec.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (150, 180));
        std::fs::remove_file(&path).unwrap();
    }
}
