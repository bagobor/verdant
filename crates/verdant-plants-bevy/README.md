# verdant-plants-bevy

Bevy 0.20 support for [`verdant-plants`](https://crates.io/crates/verdant-plants):

- `spawn` holds `PlantsPlugin`: spawn an entity with a `VerdantPlant` and the plant
  grows on a background thread;
- `render` turns generated plants into Bevy meshes and images;
- `wind` holds the plant material (Bevy's `StandardMaterial` with a vertex shader that
  sways each vertex by its wind weights) and `WindPlugin`, which drives it from the
  `Wind` resource;
- `bricks` draws far voxel levels on the GPU without triangles.

The crate carries its shaders: add `PlantsPlugin` or `WindPlugin` (and `BrickPlugin` for
bricks) and the game needs no shader files of its own.

```toml
[dependencies]
verdant-plants = "0.1"
verdant-plants-bevy = "0.1"
```

The repository's README has
[a full example of spawning a tree](https://github.com/bagobor/verdant#using-the-plants-in-a-bevy-game)
and pictures of every plant kind.

Licensed under MIT or Apache-2.0, at your option.
