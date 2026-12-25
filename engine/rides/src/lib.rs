//! What Saptara's vehicles look like: `forge` is the bench, `two`, `street`, `four` and `electric` the machines made on it, `thin` their
//! simpler selves for farther off, and `paint` the one picture they are all painted from. `game/src/rides.rs` puts
//! them in the world.

#![allow(clippy::approx_constant)] // a wheel of 0.318 m is a measurement, not 1/π

pub mod electric;
pub mod forge;
pub mod four;
pub mod paint;
pub mod sights;
pub mod street;
pub mod thin;
pub mod two;
