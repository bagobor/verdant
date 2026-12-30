//! Verdant: procedural plants for games.
//!
//! The generator ([`plant`], [`meshdata`], [`texture`], [`export`]) runs on the CPU and
//! needs no window and no engine. The `verdant-plants-bevy` crate turns its output into
//! Bevy meshes, images and a wind-animated material.
//!
//! ```no_run
//! use std::path::Path;
//! use verdant_plants::{
//!     export::{ExportOptions, write_glb},
//!     plant::{PlantKind, PlantSpec, generate},
//! };
//!
//! // The first tree preset (an oak), grown from seed 42.
//! let plant = generate(&PlantSpec::preset(PlantKind::Tree, 0, 42));
//! let written = write_glb(&plant, Path::new("oak.glb"), &ExportOptions::default())?;
//! println!("wrote {written:?}");
//! # Ok::<(), std::io::Error>(())
//! ```

pub mod describe;
pub mod export;
pub mod meshdata;
pub mod plant;
pub mod relief;
pub mod rng;
pub mod texture;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod wasm;
