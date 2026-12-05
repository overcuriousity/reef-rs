//! World dimensions and the constants every module shares.

use serde::{Deserialize, Serialize};

/// Edge length of one environment cell in metres. Water, rock, sand and the microbes in them
/// (the slots) live on this grid; `Grid` coordinates count these cells.
pub const CELL_M: f64 = 0.006;
/// Fine cells per environment cell along each axis. Corals (and the layout before it is
/// merged) live on the fine grid.
pub const FINE: usize = 2;
/// Edge length of one fine cell in metres (2 x 2 art pixels of 1.5 mm).
pub const FINE_M: f64 = CELL_M / FINE as f64;
/// Every tank is 54 cm tall: 90 environment cells.
pub const HEIGHT_CELLS: usize = 90;
/// The tank's height in fine cells. The view's scaling and the sprite scale depend on it.
pub const HEIGHT_FINE: usize = HEIGHT_CELLS * FINE;
/// Seconds of tank time per step.
pub const DT_S: f64 = 10.0;
pub const STEPS_PER_DAY: u64 = 8640;

// 45 cm to 250.2 cm, in environment cells.
const MIN_LENGTH_CELLS: usize = 75;
const MAX_LENGTH_CELLS: usize = 417;
const MIN_DEPTH_M: f64 = 0.30;
const MAX_DEPTH_M: f64 = 0.70;

/// Chosen when a world is created; never changes afterwards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldConfig {
    /// Tank length in environment cells of 6 mm.
    pub length_cells: usize,
    /// Distance from front glass to back glass. Each cell stands for a column of this depth.
    pub depth_m: f64,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigError {
    Length { got: usize },
    Depth { got: f64 },
    Params(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Length { got } => {
                write!(f, "tank length must be {MIN_LENGTH_CELLS} to {MAX_LENGTH_CELLS} cells, got {got}")
            }
            ConfigError::Depth { got } => {
                write!(f, "tank depth must be {MIN_DEPTH_M} to {MAX_DEPTH_M} m, got {got}")
            }
            ConfigError::Params(why) => write!(f, "parameters rejected: {why}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl WorldConfig {
    /// The reference tank: 130 cm long, 65 cm deep, about 455 litres.
    pub fn reference(seed: u64) -> Self {
        WorldConfig { length_cells: 216, depth_m: 0.65, seed }
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if !(MIN_LENGTH_CELLS..=MAX_LENGTH_CELLS).contains(&self.length_cells) {
            return Err(ConfigError::Length { got: self.length_cells });
        }
        // The negated form also rejects NaN.
        if !(self.depth_m >= MIN_DEPTH_M && self.depth_m <= MAX_DEPTH_M) {
            return Err(ConfigError::Depth { got: self.depth_m });
        }
        Ok(())
    }

    /// Volume one cell stands for.
    pub fn cell_m3(&self) -> f64 {
        CELL_M * CELL_M * self.depth_m
    }

    /// Area of one cell face, seen from a neighbouring cell.
    pub fn face_m2(&self) -> f64 {
        CELL_M * self.depth_m
    }

    pub fn gross_litres(&self) -> f64 {
        (self.length_cells * HEIGHT_CELLS) as f64 * self.cell_m3() * 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_volume() {
        let c = WorldConfig::reference(1);
        assert!((c.gross_litres() - 454.896).abs() < 1e-6);
    }

    #[test]
    fn limits() {
        let mut c = WorldConfig::reference(1);
        for (len, ok) in [(74, false), (75, true), (417, true), (418, false)] {
            c.length_cells = len;
            assert_eq!(c.validate().is_ok(), ok);
        }
        c.length_cells = 216;
        for (d, ok) in [(0.29, false), (0.30, true), (0.70, true), (0.71, false)] {
            c.depth_m = d;
            assert_eq!(c.validate().is_ok(), ok);
        }
    }
}
