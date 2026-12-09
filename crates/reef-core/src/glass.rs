//! The film on the inside of the front pane (stage 3, patch 2; framework design section 4).
//!
//! The pane is cut into square tiles of `GLASS_TILE` environment cells a side, counted in rows
//! from the top left like the cells. Each tile is one slot, in a block after the front layer's
//! slots (`World::glass_base`). A tile's film grows where the front layer's water touches the
//! pane: its open share, of its cells that are front-layer water (counted against a full
//! tile), scales its area, its water, its exchange with the open water and its light. Tiles at
//! the right and bottom edges are cut by the tank and count only the cells they have.

use crate::config::{CELL_M, WorldConfig};
use crate::grid::{CellKind, Grid};

/// Edge of a glass tile, environment cells (24 mm; author's call, 2026-12-09: one slot per
/// 6 mm cell would add about 18,000 slots to the default tank's 11,700).
pub const GLASS_TILE: usize = 4;

/// Tiles in a row of the pane of a tank `w` cells long.
pub fn tiles_wide(w: usize) -> usize {
    w.div_ceil(GLASS_TILE)
}

/// Rows of tiles on a pane `h` cells high.
pub fn tiles_high(h: usize) -> usize {
    h.div_ceil(GLASS_TILE)
}

/// Tiles on a pane `w` × `h` cells.
pub fn n_tiles(w: usize, h: usize) -> usize {
    tiles_wide(w) * tiles_high(h)
}

/// The tile the environment cell (x, y) of a pane `w` cells wide lies on.
pub fn tile_of(x: usize, y: usize, w: usize) -> usize {
    (y / GLASS_TILE) * tiles_wide(w) + x / GLASS_TILE
}

/// The environment cells of tile `tile` on a pane `w` × `h` cells, those within the tank.
pub fn tile_cells(tile: usize, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    let (tx, ty) = (tile % tiles_wide(w), tile / tiles_wide(w));
    let (x0, y0) = (tx * GLASS_TILE, ty * GLASS_TILE);
    (y0..(y0 + GLASS_TILE).min(h)).flat_map(move |y| (x0..(x0 + GLASS_TILE).min(w)).map(move |x| (x, y)))
}

/// The share of a full tile's cells that are front-layer water not filled by a coral
/// (`filled_front`, one flag per environment cell of the front layer, when given; an empty
/// slice marks none), from 0 to 1.
pub fn open_share(front: &Grid, filled_front: Option<&[bool]>, tile: usize) -> f64 {
    let open = tile_cells(tile, front.w, front.h)
        .filter(|&(x, y)| {
            front.kind(x, y) == CellKind::Water && !filled_front.is_some_and(|f| f.get(y * front.w + x) == Some(&true))
        })
        .count();
    open as f64 / (GLASS_TILE * GLASS_TILE) as f64
}

/// The area of a full tile, m².
pub fn tile_area_m2(_cfg: &WorldConfig) -> f64 {
    let edge = GLASS_TILE as f64 * CELL_M;
    edge * edge
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A front grid `w` × `h` with sand in its bottom `rows` rows.
    fn front_with_sand_rows(w: usize, h: usize, rows: usize) -> Grid {
        let kinds = (0..w * h).map(|i| if i / w >= h - rows { CellKind::Sand } else { CellKind::Water }).collect();
        Grid::new(w, h, kinds)
    }

    #[test]
    fn tiles_cover_the_pane() {
        assert_eq!((tiles_wide(216), tiles_high(90), n_tiles(216, 90)), (54, 23, 1242));
        assert_eq!(tile_of(0, 0, 216), 0);
        assert_eq!(tile_of(5, 9, 216), 2 * 54 + 1);
        // the last row of tiles is 2 cells high
        assert_eq!(tile_cells(n_tiles(216, 90) - 1, 216, 90).count(), 4 * 2);
        assert!(tile_cells(7, 216, 90).all(|(x, y)| tile_of(x, y, 216) == 7));
    }

    #[test]
    fn a_tile_behind_sand_is_closed() {
        let front = front_with_sand_rows(8, 8, 4);
        assert_eq!(open_share(&front, None, tile_of(0, 0, 8)), 1.0);
        assert_eq!(open_share(&front, None, tile_of(0, 6, 8)), 0.0);
        let half = front_with_sand_rows(8, 8, 2);
        assert_eq!(open_share(&half, None, tile_of(0, 6, 8)), 0.5);
        // a coral filling a cell takes it from the tile
        let mut filled = vec![false; 64];
        filled[0] = true;
        assert_eq!(open_share(&front, Some(&filled), 0), 15.0 / 16.0);
    }

    #[test]
    fn an_edge_tile_counts_against_a_full_tile() {
        // 6 x 6, all water: the tile at (1, 1) has 2 x 2 cells
        let front = front_with_sand_rows(6, 6, 0);
        assert_eq!(open_share(&front, None, tile_of(5, 5, 6)), 0.25);
    }
}
