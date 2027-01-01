//! Simulation core of the reef tank: water, light, rock and microbial strains.

// The numeric loops here index several arrays by field, band or slot at once; a counted
// loop says that more plainly than zipped iterators.
#![allow(clippy::needless_range_loop)]

pub mod animal;
pub mod behaviour;
pub mod carbonate;
pub mod config;
pub mod coral;
pub mod current;
pub mod dynamics;
pub mod equipment;
pub mod faces;
pub mod fields;
pub mod flow;
pub mod food;
pub mod glass;
pub mod grid;
pub mod hydro;
pub mod inventory;
pub mod layout;
pub mod light;
pub mod measure;
pub mod metabolism;
pub mod net;
pub mod params;
pub mod plume;
pub mod pool;
pub mod reactions;
pub mod rng;
pub mod rock_holes;
pub mod save;
pub mod strain;
#[cfg(test)]
mod testutil;
pub mod transport;
pub mod world;

pub use config::{ConfigError, WorldConfig};
pub use dynamics::Event;
pub use equipment::{Command, CommandError};
pub use layout::{Rockwork, generate_layout, generate_layout_with, write_layout_png};
pub use measure::LogWriter;
pub use params::Params;
pub use save::{SaveError, load, save};
pub use world::World;
