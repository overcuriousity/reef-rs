//! Simulation core of the reef tank: water, light, rock and microbial strains.

pub mod carbonate;
pub mod config;
pub mod dynamics;
pub mod equipment;
pub mod fields;
pub mod flow;
pub mod grid;
pub mod inventory;
pub mod layout;
pub mod net;
pub mod light;
pub mod metabolism;
pub mod params;
pub mod pool;
pub mod reactions;
pub mod rng;
pub mod strain;
#[cfg(test)]
mod testutil;
pub mod transport;
pub mod world;

pub use config::{ConfigError, WorldConfig};
pub use dynamics::Event;
pub use equipment::{Command, CommandError};
pub use params::Params;
pub use world::World;
