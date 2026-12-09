//! Verdant: procedural plants for games.
//!
//! The generator ([`plant`], [`meshdata`], [`texture`], [`export`]) runs on the CPU and
//! needs no window and no engine. The `verdant-plants-bevy` crate turns its output into
//! Bevy meshes, images and a wind-animated material.

pub mod describe;
pub mod export;
pub mod meshdata;
pub mod plant;
pub mod rng;
pub mod texture;
