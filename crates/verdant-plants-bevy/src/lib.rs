//! Bevy for verdant-plants: [`render`] turns generated plants into Bevy meshes and images,
//! [`wind`] is the wind-animated material and its plugin, and [`bricks`] draws far voxel
//! levels without triangles.
//!
//! The shaders load from `shaders/` in the game's assets: copy `assets/shaders/` from the
//! repository into the game's assets folder.

pub mod bricks;
pub mod render;
pub mod wind;
