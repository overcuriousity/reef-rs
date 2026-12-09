//! The tank's water flow: a steady fluid solve, run once a tank day.
//!
//! The solve has its own grid (`grid`): environment cells along the tank and down (or every
//! second one, `Hydro::cell_merge`), and `Hydro::depth_cells` cells through each of the three
//! layers' depths. Rock, sand and glass are solid walls that the water does not slip along; the
//! surface is a lid it slides under; corals slow the water as a porous drag over their own
//! depth; the pumps are jets. The incompressible momentum equation, with a mixing-length eddy
//! viscosity for the turbulence, is stepped in pseudo time to rest (`ns`), each step projected
//! so that no water is made or lost (`pressure`). The result is written back onto the 8 slabs
//! of `current::Current`, the form every reader uses.

pub mod grid;
pub mod ns;
pub mod pressure;

pub use grid::{CoralBlock, FlowInput, Layer3, SolveGrid, build};
pub use ns::{Field, Report, solve_steady};
