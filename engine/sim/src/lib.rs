//! Saptara's game logic, kept free of the engine so it runs and tests natively (decision 0016).
//!
//! Units and axes follow AGENTS.md: 1 unit = 1 m, Y up, x east, z south (so north is -z), each city in local
//! coordinates from its north-west corner.

pub mod arm;
pub mod boat;
pub mod car;
pub mod collide;
pub mod craft;
pub mod crash;
pub mod flight;
pub mod hands;
pub mod landmark;
pub mod motor;
pub mod paraglide;
pub mod people;
pub mod plane;
pub mod scooter;
pub mod seed;
pub mod shape;
pub mod sky;
pub mod spawn;
pub mod spring;
pub mod surface;
pub mod swim;
pub mod terrain;
pub mod tiles;
pub mod traffic;
pub mod way;

pub use scooter::{Controls, Scooter};
pub use terrain::Heightfield;

/// The simulation ticks at a fixed rate, whatever the frame rate, so runs repeat exactly.
pub const TICK_HZ: f64 = 60.0;
