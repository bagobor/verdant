# Verdant

Procedural plants for games, written in Rust on the [Bevy](https://bevyengine.org) engine.

Verdant generates grass, flowers, bushes, trees, conifers, palms and ferns from a handful
of parameters and a seed. Each plant comes with generated colour and normal textures,
PBR materials, and per-vertex wind weights, so it can sway in a vertex shader. Plants are
edited in a viewer and exported as `.glb` files.

| | | | |
|---|---|---|---|
| ![Apple tree](docs/apple.png) | ![Willow](docs/willow.png) | ![Coconut palm](docs/palm.png) | ![Spruce](docs/spruce.png) |
| ![Berry bush](docs/berry-bush.png) | ![Tulips](docs/tulips.png) | ![Grass patch](docs/grass-patch.png) | ![Fern](docs/fern.png) |

## Running

Run from this folder, because the wind shaders are loaded from `assets/`.

```bash
cargo run --release
```

```bash
cargo run --release -- --kind tree --preset willow --seed 7
```

```bash
cargo run --release -- export --all --out exports
```

```bash
cargo run --release -- list
```

`cargo run -- --help` lists every option. The first build compiles Bevy and takes a few
minutes.

### Viewer

Drag to orbit, right-drag to pan, scroll to zoom. The panel on the left has:

- **Kind, preset, seed, mesh detail.** Detail changes how finely the plant is built (and
  with it some of its shape); for lighter versions of the same plant see
  [Levels of detail](#levels-of-detail).
- **Parameters of the kind**: sizes, counts, angles, colours, leaf and bark types, and the
  optional parts (flowers, fruits, berries, cones, coconuts).
- **Wood properties** (trees, bushes, conifers, palms): density, flexibility, strength,
  and the bark thickness at the ground and at the top with the gradient between them.
- **Wind**: direction, strength and gusts.
- **View**: ground, a patch of 25 plants, the wind weights as colours, texture size.
- **Export**: writes the current plant to `exports/` with the chosen number of levels of
  detail (and shows any one of them), and saves or loads the plant's parameters as a
  file.

The panel also shows the plant's triangle count, size and estimated weight.

### Plant kinds

| Kind | Presets | Optional parts |
|---|---|---|
| grass | Meadow grass, Tall dry grass, Lawn tuft, Reeds, Wheat, Wild oats, Pampas grass, Flowering meadow, Clover lawn, Bluebell grass | seed heads (six types), flowers (four types) |
| flower | Daisy, Tulip, Poppy, Sunflower, Bluebell cluster | stem and ground leaves |
| bush | Round shrub, Berry bush, Flowering bush, Rose bush, Bare thicket | leaves, flowers, berries |
| tree | Oak, Birch, Apple tree, Cherry blossom, Maple (autumn), Willow | leaves, flowers, fruits |
| conifer | Spruce, Pine, Cypress | cones |
| palm | Coconut palm, Date palm, Young palm | coconuts or dates |
| fern | Forest fern, Bracken | |

### Seed heads and flowers of grass

Any share of the blades of a tuft can be a stalk with a seed head or a flower instead.
The viewer has both under **Seed heads** and **Flowers**; on the command line
`--seed-head <type>`, `--seed-heads <share>`, `--grass-flower <type>` and
`--flowers <share>` change the preset.

| Seed head | Looks like |
|---|---|
| `spike` | one dense, smooth spike (timothy, plantain) |
| `bearded` | a nodding ear of grains with long bristles (wheat, barley, foxtail) |
| `panicle` | an open spray of fine branches, a spikelet on each (meadow grasses) |
| `oat` | a few large spikelets hanging from arching stalks (oats, brome) |
| `cattail` | a thick cylinder with the tip of the stalk above it |
| `plume` | a big feathery plume (pampas grass, common reed) |

| Flower | Looks like |
|---|---|
| `daisy` | a flat ring of narrow petals around a round centre |
| `buttercup` | five broad petals in a shallow cup |
| `bell` | a hanging bell on a stalk that nods over |
| `clover` | a round head of many small petals |

Size and colours of both are parameters. Seed heads count as fruits and the flowers as
flowers in the weight of the plant.

```sh
cargo run --release -- --kind grass --preset meadow --seed-head plume
cargo run --release -- --kind grass --preset lawn --grass-flower buttercup --flowers 0.3
```

| | | | |
|---|---|---|---|
| ![Wheat](docs/grass-wheat.png) | ![Cattails](docs/grass-cattail.png) | ![Pampas plumes](docs/grass-plume.png) | ![Bluebells in grass](docs/grass-bluebells.png) |

## Exported files

One `.glb` holds one plant:

- One mesh with a primitive per part (`bark`, `leaves`, `flowers`, `fruits`, ...), each
  with its own material. A tree is two to four draw calls.
- Attributes `POSITION`, `NORMAL`, `TEXCOORD_0` and the wind weights in `_WIND`
  (`--wind-as-color` writes them to `COLOR_0` for engines that only read standard
  attributes).
- A base-colour and a normal texture per material, embedded as PNGs. Leaves, petals and
  blossoms use alpha `MASK` with a 0.5 cutoff and are double sided.
- The plant's height, radius, estimated weight (`mass`: `wood`, `leaves`, `flowers`,
  `fruits`, in kg), wind response and full parameters in the node's `extras.verdant`, so
  a file can be regenerated or re-edited.

Units are metres, Y is up, and the plant stands on the origin.

Tangents are not exported; engines derive them from the UVs (Bevy:
`Mesh::generate_tangents`).

### Levels of detail

An export holds four levels of detail by default (`--lods <n>`, 1 to 6; 1 writes the
full plant only). They are made the way SpeedTree makes its mesh levels: every level is
the same plant with the same trunk and limbs, and a lower one has

- fewer leaves, needles, blades and blossoms, each of them bigger, so the crown covers
  as much as before,
- fewer twigs (with everything on them), fruits and stalks of grass,
- fewer faces around trunks, branches and fruits and fewer segments along leaves,
- a simplified mesh: triangles are taken out of the wood where that moves its surface
  by less than half a pixel at the size the level is first shown.

![An oak at its four levels of detail](docs/tree-lods.png)

| | LOD0 | LOD1 | LOD2 | LOD3 |
|---|---|---|---|---|
| leaves kept | 100% | 49% | 24% | 12% |
| shown while the plant is taller than (share of the screen height) | 50% | 20% | 8% | 1% |
| oak, triangles | 8470 | 5885 | 4306 | 3376 |
| spruce | 7621 | 4573 | 2591 | 1716 |
| berry bush | 27523 | 14541 | 9176 | 5619 |
| wheat | 5398 | 3762 | 2651 | 1864 |
| meadow grass | 480 | 180 | 60 | 16 |

Nothing comes off the plant at any level, in still air or in wind, and every level has
the wind weights, size and weight of the full plant, so levels can be swapped while the
plant moves.

In the file, the levels are the nodes and meshes `name_LOD0`, `name_LOD1`, ... and share
their materials and textures. Only `name_LOD0` is in the scene; it lists the others in
the [`MSFT_lod`](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Vendor/MSFT_lod)
extension, with `MSFT_screencoverage` in its `extras`, and `extras.verdant.lods` gives
each level's node, triangle count and `screen_height`. For engines that don't read the
extension, `--lod-files` writes a file per level instead: `name.glb`, `name_lod1.glb`, ...

```bash
cargo run --release -- export --kind tree --preset oak --lods 4 --lod-files
```

The viewer shows any level (`--lod <n>`, or "level on show" in the panel).

The simplifier (`MeshData::simplify`, `Lod::simplify`) works on trunks, branches and
stems only; leaves and petals are a few triangles under a picture each, and fruits are
small. It knows every point where something is fixed to the plant (the foot of a leaf,
both ends of a branch, the poles of a fruit) and keeps the rings of the branch around
each of them, so nothing comes off. Between those points a thin branch loses whole
rings, and a limb thick enough for it also loses single vertices to meshoptimizer's
simplifier, which is held to the wind weights, normals and texture coordinates of the
full mesh. That takes about a tenth of the triangles out of the last level of a tree
or bush (oak 3774 to 3376, spruce 2052 to 1716) and nothing out of grass and flowers,
where every joint carries something.

Every level, the full plant included, then goes through
[meshoptimizer](https://github.com/zeux/meshoptimizer) (the
[`meshopt`](https://github.com/gwihlidal/meshopt-rs) crate, `MeshData::optimize`): equal
vertices become one, and triangles and vertices are put in the order that suits the
graphics card's vertex cache, overdraw and vertex fetch. This changes no triangle, so a
level looks exactly as before. The generator already builds its meshes strip by strip,
so the gain is small: over all presets about 0.3% fewer vertices and 2% fewer vertex
cache misses (0.90 to 0.88 per triangle).

### Parameter files

A plant's parameters (kind, seed, detail and every slider) can be kept as a JSON file
and loaded again:

```bash
cargo run --release -- export --kind tree --preset oak --seed 7 --save-params
```

```bash
cargo run --release -- export --params exports/tree_oak_7.json
```

```bash
cargo run --release -- --params exports/tree_oak_7.json
```

`--save-params` writes `name.json` next to `name.glb`; `--params <file>` builds that plant
instead of a preset, in the viewer as well. The viewer's Export section has "Save
parameters" and "Load parameters" for the file named there. Files are plain JSON, made
to be edited by hand: a parameter that is left out keeps its default value.

```json
{ "seed": 7, "detail": 1.0, "params": { "Fern": { "fronds": 14, "frond_length": 0.9 } } }
```

In code:

```rust
use verdant::plant::{Lod, PlantSpec, generate};

let spec = PlantSpec::load("exports/tree_oak_7.json".as_ref())?;
let plant = generate(&spec);
let far = plant.at_lod(&Lod::levels(4)[3]);
spec.save("exports/copy.json".as_ref())?;
```

## Weight and wood

The generator weighs what it builds. Trunks, branches, fruits and cones are weighed by
volume, leaves and petals by area:

| Part | Weight |
|---|---|
| wood with its bark | volume × the wood's density |
| leaves, fern fronds, blades | 0.12 kg per m² of leaf card |
| needle sprays of conifers | 0.5 kg per m² of card |
| palm fronds | 0.6 kg per m² of card |
| petals and blossoms | 0.06 kg per m² |
| fruits and berries | 950 kg/m³ |
| cones | 450 kg/m³ |

`Plant::mass` holds the totals; `verdant export` prints them.

Trees and bushes also use the weights while they grow. The plant is grown three times
from the same random numbers: the first pass finds how it forks, which sets how thick
every branch is (see [Branch thickness](#branch-thickness)); the second weighs every
branch together with the branches, leaves, blossoms and fruits it carries; and the third
shapes the branches for that load, using the three properties of the wood (`Wood` in the
parameters):

| Property | Effect |
|---|---|
| density (kg/m³) | weight of the wood, and so the load on every branch below it |
| flexibility | how far a branch sags under its load. The stiffness is 9 GPa ÷ flexibility; each stretch of a branch curves down by M / (E·I), with I = π r⁴ / 4. The plant also moves further in wind, by √flexibility. |
| strength (MPa) | how thick a branch must be at least. The bending stress at its foot, 4M / (π r³), stays below a quarter of the strength; a branch that its share of the cross-section leaves too thin grows thicker, up to nine tenths of the limb it grows from. |

Conifers and palms follow the same rules with a simpler load. A conifer branch carries
its sprigs of needles, its cones and its own wood; it is as thick as its share of the
trunk's cross-section, or thicker if that load needs it, and sags under it. A palm frond hangs
from a midrib sized for the frond's weight and curves down under it, on top of the droop
set in the parameters. Needle sprays weigh 0.5 kg and palm fronds 0.6 kg per m² of card.

With ordinary values thick limbs hardly move and twigs with fruit hang a little; a
flexibility of 5 to 10 gives hanging crowns, and a low strength gives stout branches.

### Branch thickness

Only the trunk's radius at the ground is a parameter. Every other radius follows from
three rules taken from measurements of real trees:

- **Leonardo's rule.** Where a branch forks, the cross-sections of what leaves the fork
  add up to the cross-section that enters it (r₀² = Σ rᵢ²). A trunk therefore thins in
  steps, by what each limb takes away, and two equal limbs are each 71% as thick as the
  stem below them.
- **The pipe model.** A fork hands out the cross-section in proportion to the foliage
  each side feeds, measured as the length of leafy twig. A limb that carries a third of
  the crown gets a third of the cross-section.
- **Even strength (Metzger).** Below its first fork a trunk or branch is bent by
  everything it carries. The bending stress stays the same along it if r³ grows in step
  with the distance to where that load pulls, so the bare bole of a pine is nearly a
  cylinder, and a short bole under a deep crown widens quickly towards the ground.

Twigs lose their cross-section evenly along the part that carries leaves, and conifers
follow the same rules with one fork per ring of branches. The strength of the wood is a
lower limit on top: a twig heavy with fruit is thicker than its share.

`Wood::buckling_height(radius)` gives the height at which a column of that wood buckles
under its own weight (Greenhill: (7.8373 E I / (ρ g A))^⅓). Every tree, bush, conifer
and palm preset stands at least three times below it, as real trees do; a test keeps it
that way.

### Arrangement of branches and leaves

Trees and bushes have an `arrangement` parameter (phyllotaxis) for how branches leave a
limb and leaves leave a twig:

| Arrangement | | Examples |
|---|---|---|
| `Spiral` | one at a time, each turned by the golden angle (137.5°) | oak, birch, apple, cherry, willow |
| `Opposite` | pairs facing each other, each pair turned by 90° | maple, ash |
| `TwoRanked` | alternating left and right in one level plane, which makes flat sprays | elm, beech |

The maple preset uses `Opposite`; the others are spirals. Parameter files written before
this parameter existed load as `Spiral`.

### Bark

Bark is added on top of the wood. Its thickness runs from `bark_base` at the ground to
`bark_top` at the top of the plant; `bark_falloff` shapes the gradient (1 thins evenly,
more keeps the thick bark near the ground). Thick bark widens the trunk and furrows its
surface; on a thin twig it is never more than 40% of the wood's radius. The loads are
worked out for the wood alone, so bark adds weight but no strength.

| Flexibility 0.3 | Flexibility 10 | No bark | 10 cm of bark at the ground |
|---|---|---|---|
| ![Stiff apple tree](docs/wood-stiff.png) | ![Flexible apple tree](docs/wood-flexible.png) | ![Oak without bark](docs/bark-none.png) | ![Oak with thick bark](docs/bark-thick.png) |

The command line can override a preset's wood:

```bash
cargo run --release -- --kind tree --preset apple --flexibility 8 --bark 6
```

## Wind

Every vertex has four weights:

| Component | Name | Meaning |
|---|---|---|
| x | bend | height above the ground as a fraction of the plant's height |
| y | sway | how far the vertex follows the swinging of its branch |
| z | flutter | trembling of leaf and petal edges |
| w | phase | random per limb, and shared by everything that grows from it, so limbs don't move in step and nothing comes off its twig |

Each plant also has a wind response (`extras.verdant.wind`): how far it bends and sways,
as fractions of its height at wind strength 1, and how far its leaves flutter, in metres.
Grass bends far, trees barely.

Parts stay joined in the wind because of two rules in the generators: a leaf, flower or
fruit shares the phase of the stem it sits on, and it is attached at a joint of that stem,
not between two joints.

[`assets/shaders/wind.wesl`](assets/shaders/wind.wesl) turns these into a world-space
offset: the plant leans with the wind, branches swing, leaves tremble, and gusts travel
over the ground so neighbouring plants bow one after another. The function is about forty
lines and ports directly to other shading languages.

### Using the plants in a Bevy game

Verdant is also a library. `WindPlugin` registers the material and updates it from the
`Wind` resource:

```rust
use bevy::prelude::*;
use verdant::{
    plant::{PlantKind, PlantSpec, generate},
    render, texture,
    wind::{PlantMaterial, Wind, WindExtension, WindPlugin},
};

fn spawn_tree(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PlantMaterial>>,
) {
    let plant = generate(&PlantSpec::preset(PlantKind::Tree, 0, 42));
    for part in &plant.parts {
        let (color, normal) = render::images(&texture::render(&part.material.texture, 512));
        let material = materials.add(PlantMaterial {
            base: render::standard_material(&part.material, images.add(color), images.add(normal)),
            extension: WindExtension::new(plant.wind, plant.height),
        });
        commands.spawn((Mesh3d(meshes.add(render::mesh(&part.mesh))), MeshMaterial3d(material)));
    }
}
```

Add `WindPlugin`, copy `assets/shaders/` into the game's assets, and change
`Res<Wind>` (direction, strength, gusts) at run time. Shadows move with the plants.

The generator modules (`plant`, `meshdata`, `texture`, `export`) don't touch the GPU, so
they also run in build scripts and asset pipelines.

## Layout

| Path | Contents |
|---|---|
| `src/plant/` | parameters, presets and the generators for each kind |
| `src/meshdata.rs` | mesh building blocks: tubes, leaves, cards, ellipsoids; the simplifier and mesh optimizer passes |
| `src/texture.rs` | procedural bark, leaf, petal, blossom and fruit textures |
| `src/export.rs` | the `.glb` writer |
| `src/wind.rs`, `assets/shaders/` | the wind material and its shaders |
| `src/render.rs` | conversion to Bevy meshes, images and materials |
| `src/main.rs` | the viewer and the command line |
| `tests/generate.rs` | checks every preset: sound meshes, bounds, determinism, glTF round trip, parameter files, levels of detail, the simplifier and optimizer passes, and that no part comes off the plant, in still air or in wind |

## Sources

The rules above come from these works:

- Leonardo's rule and why trees follow it: C. Eloy, [Leonardo's rule, self-similarity
  and wind-induced stresses in trees](https://arxiv.org/abs/1105.2591) (2011).
- The pipe model and area-preserving branching: Sperry et al., [review in Tree
  Physiology](https://sperry.biology.utah.edu/publications/TreePhys05.pdf) (2005).
- Even strength of stems: Metzger (1893), as summarised in the ANU forest mensuration
  notes on [stem form and taper](https://fennerschool-associated.anu.edu.au/mensuration/BrackandWood1998/SHAPE.HTM).
- Buckling height: Greenhill (1881), see [Self-buckling](https://en.wikipedia.org/wiki/Self-buckling);
  T. McMahon, [Size and shape in biology](https://www.sccs.swarthmore.edu/users/08/bblonder/phys120/docs/mcmahon.pdf) (1973).
- Phyllotaxis: [classification of patterns](https://www.science.smith.edu/phyllo/About/Classification.html),
  Smith College.
- Procedural trees: Weber and Penn, [Creation and rendering of realistic trees](https://history.siggraph.org/?p=118727)
  (1995); Runions et al., [Modeling trees with a space colonization algorithm](https://www.algorithmicbotany.org/papers/colonization.egwnp2007.pdf)
  (2007); Palubicki et al., [Self-organizing tree models for image synthesis](https://www.algorithmicbotany.org/papers/selforg.sig2009.small.pdf)
  (2009).

## Limitations

- Weights are estimates from the generated shapes and typical densities, not
  measurements, and sagging is worked out once, in still air. Bark is drawn on the trunks
  of conifers and palms only, and palm trunks don't bend under the crown.
- The branching itself is still drawn from parameters (how many branches, at what angle,
  how long), not grown: branches don't compete for light, shaded twigs don't die back,
  and no branch avoids another. The models that do this (space colonisation,
  self-organising trees) are the next step towards trees that fit their surroundings.
- A tree has three or four orders of branches where a real one has six or more, so a
  twig here stands for a small branch with its side shoots, and is as thick as one.
- Sagging is the bending of a finished branch under its whole weight. Real branches
  correct their posture with reaction wood as they grow, so the sag of thick limbs is an
  approximation; the `upward` parameter stands in for that correction.
- How far and how fast a plant moves in wind is set per kind of plant and scaled by the
  wood's flexibility, not derived from its size. Real sway frequency rises with trunk
  diameter and falls with the square of the height.
- The wind is a vertex shader effect; plants don't collide with anything or react to
  characters walking through them.
- `update_wind` writes the wind into every plant material each frame. That is fine for
  tens of materials; a game with many should move the wind into a global uniform.
- The levels of detail are meshes; the billboard (impostor) that SpeedTree puts behind
  its last mesh level is not generated. Limbs keep every joint that a twig, leaf or
  fruit is fixed to, at every level, so wood-heavy plants thin out less than leafy
  ones: the simplifier removes only the joints nothing is fixed to.
- Textures are stylised and generated per plant, not shared in an atlas.
- The viewer loads parameter files, not `.glb` files; the parameters in a `.glb`
  (`extras.verdant.spec`) are the same data.

## Licence

Verdant is licensed under either of

- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- the MIT licence ([LICENSE-MIT](LICENSE-MIT)),

at your option. Unless you state otherwise, any contribution you submit for inclusion in
Verdant is dual licensed as above, without additional terms.
