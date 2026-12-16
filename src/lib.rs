//! Verdant: procedural plants for games.
//!
//! The generator itself ([`plant`], [`meshdata`], [`texture`], [`export`]) runs on the
//! CPU and needs no window; [`render`] and [`wind`] turn its output into Bevy meshes,
//! images and a wind-animated material.

pub mod bricks;
pub mod describe;
pub mod export;
pub mod meshdata;
pub mod plant;
pub mod relief;
pub mod render;
pub mod rng;
pub mod texture;
pub mod wind;
