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

/// The tank's depth, from the front glass to the back glass, is divided into three layers of
/// fixed shares: open water in front (with its own sand bed), the layer the rock stands in,
/// and open water behind. The simulated slice is the rock layer.
pub const FRONT_SHARE: f64 = 0.30;
pub const ROCK_SHARE: f64 = 0.50;
pub const BACK_SHARE: f64 = 0.20;

/// The depth share at which the page draws a layer's cells (`projection.js` `DEPTH`), indexed
/// by `Layer as usize`: the rock layer at 0.55, the front layer at 0.15. A coral colony stands
/// centred on its layer's depth here, in the page and in the water's flow (`crate::hydro`).
pub const DRAW_DEPTH: [f64; 2] = [0.55, 0.15];

/// A layer that holds cells of its own. The back layer is open water only and has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Layer {
    Rock = 0,
    Front = 1,
}

/// Chosen when a world is created; never changes afterwards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldConfig {
    /// Tank length in environment cells of 6 mm.
    pub length_cells: usize,
    /// Distance from front glass to back glass. A cell of a layer stands for a column as deep
    /// as its layer (`layer_depth_m`).
    pub depth_m: f64,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigError {
    Length {
        got: usize,
    },
    Depth {
        got: f64,
    },
    Params(String),
    /// The rock chosen for a new tank (`layout::Rockwork`) was refused; says why.
    Rock(String),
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
            ConfigError::Rock(why) => write!(f, "{why}"),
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

    /// How deep a layer is, front to back.
    pub fn layer_depth_m(&self, layer: Layer) -> f64 {
        self.depth_m
            * match layer {
                Layer::Rock => ROCK_SHARE,
                Layer::Front => FRONT_SHARE,
            }
    }

    /// Volume one cell of a layer stands for.
    pub fn cell_m3_of(&self, layer: Layer) -> f64 {
        CELL_M * CELL_M * self.layer_depth_m(layer)
    }

    /// Area of one cell face of a layer, seen from a neighbouring cell.
    pub fn face_m2_of(&self, layer: Layer) -> f64 {
        CELL_M * self.layer_depth_m(layer)
    }

    /// Volume of a column of one cell through the whole depth of the tank.
    pub fn column_m3(&self) -> f64 {
        CELL_M * CELL_M * self.depth_m
    }

    /// The water's top, metres: the tank's length and its depth from front to back glass.
    pub fn top_m(&self) -> [f64; 2] {
        [self.length_cells as f64 * CELL_M, self.depth_m]
    }

    pub fn gross_litres(&self) -> f64 {
        (self.length_cells * HEIGHT_CELLS) as f64 * self.column_m3() * 1000.0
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
    fn the_page_draws_the_layers_at_the_flows_depths() {
        let js = include_str!("../../reef/client/js/projection.js");
        let line = js.lines().find(|l| l.contains("export const DEPTH")).expect("projection.js has DEPTH");
        let value = |key: &str| -> f64 {
            let at = line.find(&format!("{key}:")).expect(key) + key.len() + 1;
            let rest = line[at..].trim_start();
            let end = rest.find([',', ' ', '}']).unwrap();
            rest[..end].parse().unwrap()
        };
        assert_eq!(value("rock"), DRAW_DEPTH[Layer::Rock as usize]);
        assert_eq!(value("front"), DRAW_DEPTH[Layer::Front as usize]);
    }

    #[test]
    fn the_layers_fill_the_depth() {
        assert_eq!(FRONT_SHARE + ROCK_SHARE + BACK_SHARE, 1.0);
        let c = WorldConfig::reference(1);
        let back = c.depth_m * BACK_SHARE;
        assert!((c.layer_depth_m(Layer::Front) + c.layer_depth_m(Layer::Rock) + back - c.depth_m).abs() < 1e-15);
        assert!((c.cell_m3_of(Layer::Rock) - 0.006 * 0.006 * 0.325).abs() < 1e-18);
        assert!((c.face_m2_of(Layer::Front) - 0.006 * 0.195).abs() < 1e-18);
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
