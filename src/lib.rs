//! Verdant: procedural plants for games.
//!
//! The generator itself ([`plant`], [`meshdata`], [`texture`], [`export`]) runs on the
//! CPU, needs no window and no Bevy. With the `bevy` feature, `render` and `wind` turn its
//! output into Bevy meshes, images and a wind-animated material, and `bricks` draws far
//! voxel levels without triangles.

#[cfg(feature = "bevy")]
pub mod bricks;
pub mod describe;
pub mod export;
pub mod meshdata;
pub mod plant;
#[cfg(feature = "bevy")]
pub mod render;
pub mod rng;
pub mod texture;
#[cfg(feature = "bevy")]
pub mod wind;
