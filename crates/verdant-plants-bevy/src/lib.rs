//! Bevy for verdant-plants: [`render`] turns generated plants into Bevy meshes and images,
//! [`wind`] is the wind-animated material and its plugin, and [`bricks`] draws far voxel
//! levels without triangles. [`spawn`] grows plants from components: add
//! [`spawn::PlantsPlugin`] and spawn entities with a [`spawn::VerdantPlant`].
//!
//! The shaders are built into the crate: [`wind::WindPlugin`] and [`bricks::BrickPlugin`]
//! register them, so a game copies no files.

pub mod bricks;
pub mod render;
pub mod spawn;
pub mod wind;
