# verdant-plants

Procedural plants: grass, flowers, bushes, trees, conifers, palms and ferns from a
handful of parameters and a seed. Each plant comes with colour and normal textures, PBR
materials, per-vertex wind weights, levels of detail (meshes, cards and voxels),
collision shapes and `.glb` export, with the wind baked in as a looping animation if
asked for.

This crate needs no engine and no GPU: its dependencies are glam, image, meshopt, serde
and serde_json. It runs in build scripts, asset pipelines and engines other than Bevy.

```toml
[dependencies]
verdant-plants = "0.1"
```

```rust,no_run
use std::path::Path;
use verdant_plants::{
    export::{ExportOptions, write_glb},
    plant::{PlantKind, PlantSpec, generate},
};

// The first tree preset (an oak), grown from seed 42.
let plant = generate(&PlantSpec::preset(PlantKind::Tree, 0, 42));
write_glb(&plant, Path::new("oak.glb"), &ExportOptions::default()).expect("oak.glb written");
```

For a Bevy game add [`verdant-plants-bevy`](https://crates.io/crates/verdant-plants-bevy):
Bevy meshes, images and a wind-animated material. The viewer, editor, command line and
MCP server are [`verdant-plants-editor`](https://crates.io/crates/verdant-plants-editor).

Pictures of every kind, the parameters and how the generator works:
[the repository's README](https://github.com/bagobor/verdant#readme).

Licensed under MIT or Apache-2.0, at your option.
