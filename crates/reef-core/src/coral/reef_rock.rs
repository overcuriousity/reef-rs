//! A dead stony coral's skeleton becomes rock (the owner's decision, 2026-12-05): at the
//! day's end, every cell of the environment that dead skeleton fills by at least half, and
//! that no living coral stands in, turns to rock with a surface and an inside that films can
//! settle. `World::skeleton_to_rock` does the change; this says where.

use crate::config::{FINE, Layer};
use crate::coral::{CORAL, Corals, DEAD, SOFT};

/// The fewest dead fine cells (of the 4 in a cell of the environment) that make it rock.
pub const DEAD_CELLS_FOR_ROCK: usize = 2;

/// The cells of the environment in `layer` that are ready to become rock, row by row: those
/// holding at least `DEAD_CELLS_FOR_ROCK` fine cells of dead skeleton and no cell of living
/// coral, stony or soft.
pub fn ready(corals: &Corals, layer: Layer) -> Vec<(usize, usize)> {
    let occ = &corals.occ[layer as usize];
    let (w, h) = (occ.w / FINE, occ.h / FINE);
    let mut cells = Vec::new();
    for ey in 0..h {
        for ex in 0..w {
            let (mut dead, mut living) = (0, 0);
            for dy in 0..FINE {
                for dx in 0..FINE {
                    match occ.get(ex * FINE + dx, ey * FINE + dy) {
                        DEAD => dead += 1,
                        CORAL | SOFT => living += 1,
                        _ => {}
                    }
                }
            }
            if dead >= DEAD_CELLS_FOR_ROCK && living == 0 {
                cells.push((ex, ey));
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coral::Occupancy;
    use crate::coral::species::built_in;
    use crate::grid::{CellKind, Grid};

    fn corals() -> (Corals, Grid) {
        let grid = Grid::new(6, 4, vec![CellKind::Water; 24]);
        let corals = Corals {
            species: built_in(),
            colonies: vec![],
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(12, 8), Occupancy::new(12, 8)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        };
        (corals, grid)
    }

    #[test]
    fn two_dead_cells_make_a_cell_ready_and_one_does_not() {
        let (mut c, g) = corals();
        assert!(ready(&c, Layer::Rock).is_empty());
        // one dead fine cell in environment cell (1, 1), two in (3, 1), four in (2, 2)
        c.occ[0].set(&g, 2, 2, DEAD);
        for (x, y) in [(6, 2), (7, 3)] {
            c.occ[0].set(&g, x, y, DEAD);
        }
        for (x, y) in [(4, 4), (5, 4), (4, 5), (5, 5)] {
            c.occ[0].set(&g, x, y, DEAD);
        }
        assert_eq!(ready(&c, Layer::Rock), vec![(3, 1), (2, 2)], "row by row");
        assert!(ready(&c, Layer::Front).is_empty(), "each layer for itself");
        c.occ[1].set(&g, 0, 0, DEAD);
        c.occ[1].set(&g, 1, 0, DEAD);
        assert_eq!(ready(&c, Layer::Front), vec![(0, 0)]);
    }

    #[test]
    fn a_cell_shared_with_living_coral_waits() {
        let (mut c, g) = corals();
        for (x, y) in [(4, 4), (5, 4), (4, 5)] {
            c.occ[0].set(&g, x, y, DEAD);
        }
        c.occ[0].set(&g, 5, 5, CORAL);
        assert!(ready(&c, Layer::Rock).is_empty(), "a living stony coral stands in it");
        c.occ[0].set(&g, 5, 5, SOFT);
        assert!(ready(&c, Layer::Rock).is_empty(), "a soft coral stands in it");
        c.occ[0].set(&g, 5, 5, crate::coral::FREE);
        assert_eq!(ready(&c, Layer::Rock), vec![(2, 2)]);
    }
}
