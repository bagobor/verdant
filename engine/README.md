# Verdant wind in Godot, Unity and Unreal

The viewer moves plants with a vertex shader
([`wind.wesl`](../crates/verdant-plants-bevy/src/shaders/wind.wesl)). This folder holds
the same wind for three other engines:

| File | For |
|---|---|
| [`godot/verdant_wind.gdshader`](godot/verdant_wind.gdshader) | Godot 4: a spatial shader with the wind in its vertex function |
| [`unity/VerdantWind.hlsl`](unity/VerdantWind.hlsl) | Unity: a Shader Graph Custom Function, or an include of your own shader |
| [`unreal/VerdantWind.ush`](unreal/VerdantWind.ush) | Unreal: the code of a material Custom node |
| [`wind_samples.json`](wind_samples.json) | 100 vertices and where the wind moves them, to check a port against |
| [`blender_check.py`](blender_check.py) | checks a [baked animation](../README.md#wind-outside-the-viewer) in Blender |

**No engine ran these shaders.** Godot, Unity and Unreal were not installed where they
were written. [What was checked](#what-was-checked) says how far the checks go.

A plant that only has to sway, in any viewer and with no shader, takes
`verdant export --wind-bake` instead: see the
[README](../README.md#wind-outside-the-viewer).

## Export

```sh
verdant export --kind tree --preset oak --wind-uvs
```

The three importers drop vertex attributes of the file's own (`_WIND`,
`_LIMB_DIAGONAL`, `_LIMB_ACROSS`) and keep texture coordinates. `--wind-uvs` writes what
the wind needs into `TEXCOORD_1` to `TEXCOORD_6` and leaves the three attributes out:

| Set | First value | Second value |
|---|---|---|
| `TEXCOORD_1` | `height`: the height the vertex bends as, m (bend weight × plant height) | `lean`: how far it leans at wind strength 1, m |
| `TEXCOORD_2` | `sway`: how far it follows the swing of its limb, m | `flutter`: how far it trembles, m |
| `TEXCOORD_3` | `phase`: 0 to 1, shared by a limb and what grows from it | `rate_limbs`: how fast the plant sways; negative for a plant without limbs (grass, flowers, ferns, conifers) |
| `TEXCOORD_4` | limb matrix xx, m | yy |
| `TEXCOORD_5` | zz | xy |
| `TEXCOORD_6` | xz | yz |

The plant's own wind response and height are multiplied in, so the shader takes no
value from the plant: one material graph moves every plant. The limb matrix is in the
file's axes (Y up). Lengths are metres. `extras.verdant.wind_uvs` of the file's first
node lists the sets, and `verdant_plants::wind::pack` is the code that fills them.

The sets are ordered by what they are worth: an importer that keeps only the first two
still gets a plant that leans, sways and trembles, with limbs that stretch.

Vertex colour would hold four of the twelve values, but Unreal and Godot store colours
in eight bits, so `COLOR_0` is not used.

## The wind's settings

| Setting | Default | Meaning |
|---|---|---|
| direction | (0.92, 0.39) | where the wind blows towards on the ground, a unit vector |
| strength | 1 | 0 calm, 1 a fresh breeze, 3 a storm |
| gust | 0.6 | how much the strength rises and falls, 0 to 1 |
| gust size | 0.35 | waves per metre along the wind |
| gust speed | 1.6 | how fast gusts travel |
| time | | seconds |

Give every plant the same values: gusts then roll over the ground and neighbours bow
in turn. A plant has to stand upright and keep one scale for its three axes.

## Godot 4

1. Import the `.glb`. In the Import dock turn on Meshes > Force Disable Compression
   and reimport: mesh compression stores texture coordinates in 16 bits.
2. Make a `ShaderMaterial` with `verdant_wind.gdshader` for each surface. Set
   `albedo_texture` and `normal_texture` to the surface's textures, `alpha_scissor` to
   0.5 for leaves and 0 for bark.
3. For one wind over every plant, declare the `wind_*` uniforms as shader globals
   (Project Settings > Shader Globals) and change `uniform` to `global uniform` in
   the shader.

Godot puts `TEXCOORD_1` into `UV2` and `TEXCOORD_2` to `TEXCOORD_6` into `CUSTOM0`,
`CUSTOM1` and `CUSTOM2`, two sets to a vector.

## Unity

1. Import the `.glb` with glTFast or UnityGLTF. Both mirror the X axis and flip V of
   every texture coordinate set; `VerdantWind.hlsl` undoes both
   (`VERDANT_MIRRORED_X`, `VERDANT_FLIPPED_V`).
2. In a Lit Shader Graph add a Custom Function node: Type File, Source
   `VerdantWind.hlsl`, Name `VerdantWind`. Its inputs, in order: `PositionOS` and
   `NormalOS` (Vector3), `UV1` to `UV6` (Vector2), `OriginWS` and `DirectionOS`
   (Vector3), `DirectionWS` (Vector2), `Strength`, `Gust`, `GustSize`, `GustSpeed`,
   `Time` (Float). Its output: `Out` (Vector3).
3. Wire Position (Object) and Normal Vector (Object), six UV nodes on channels UV1 to
   UV6, and Object > Position into `OriginWS`. Put the wind's direction (x, 0, z)
   through a Transform node (World to Object, Direction) into `DirectionOS`, and its
   x and z into `DirectionWS`. Time > Time goes into `Time`.
4. Add `Out` to Position (Object) and connect the sum to the Vertex block's Position.
5. Leaves take Alpha Clipping at 0.5 and Render Face Both.

The UV node has to offer channels up to UV6; older Shader Graph versions stop at UV3.
Static batching moves meshes into world space, which the wind cannot use: leave it off
for plants. GPU instancing and the SRP Batcher keep each plant's own space.

## Unreal

1. Import the `.glb`. The Static Mesh Editor has to show seven UV channels. Channel 1
   holds wind values, so turn Generate Lightmap UVs off, or point the lightmap at
   channel 7. Turn on Use Full Precision UVs in the mesh's build settings: half-float
   texture coordinates round each value to one part in two thousand.
2. In the material add a Custom node, Output Type `CMOT Float 3`, with the inputs
   listed at the top of `VerdantWind.ush`, in that order. Paste the file's code below
   its dashed line into Code.
3. Wire Pre-Skinned Local Position and Pre-Skinned Local Normal, TexCoord nodes 1 to
   6 and Object Position. Put the wind's direction (x, y, 0) through Transform Vector
   (World Space to Local Space) into `DirLocal` and its x and y into `DirWorld`. The
   Time node goes into `Seconds`.
4. Put the node's result through Transform Vector (Local Space to World Space) into
   World Position Offset.

A Material Parameter Collection holds one wind for every plant.

Some versions of Unreal's glTF importer keep fewer UV channels than the file has. If
the Static Mesh Editor shows fewer than seven, that importer cannot carry the wind;
use the baked animation, or bring the plant in through a tool that keeps the sets.

## What was checked

- Each of the three files holds the same block of arithmetic between two
  `VERDANT-WIND-CORE` marks. `tests/engine.rs` reads the block out of each file and
  works it, line by line in single precision, on the 100 vertices of
  `wind_samples.json`. It lands within 0.02 mm of where the Rust wind
  (`verdant_plants::wind`) puts each vertex. The samples cover every branch of the
  block: plants with and without limbs, a storm, still air, a stem bent past its
  steepest.
- The Rust wind agrees with the wind the repository's tests hold plants together with
  (`wind_offset` in `crates/verdant-plants/tests/generate.rs`), which mirrors
  `wind.wesl`.
- `glslangValidator` compiled the Unity include and the Unreal node's code as HLSL and
  the Godot function as GLSL, each inside a small vertex shader written for the check.
  That covers syntax and types. It was done by hand once and is not part of the tests.

Not checked, because it needs the engine:

- The lines around the block: which channel each importer puts each set into, the
  axes each importer turns the plant to, the V flip in Unity. They follow what is
  known of each importer and were never run.
- The Godot shader as a whole (`shader_type`, hints, `fragment`), the Shader Graph
  wiring and the Unreal material nodes.
- Mesh compression and half-float texture coordinates, beyond the settings named
  above.

A first look in an engine: set gust to 0 and strength to 1. The trunk leans a little
along the wind, twigs swing, leaves tremble, and nothing leaves its twig. A plant that
flies apart has a set in the wrong channel or a flipped value.

## Checking a port

`wind_samples.json` gives, for each of five winds, the wind's settings, the time, where
the plant stands, and what the wind makes of those (`moment`): its direction, where the
plant stands along and across it, the plant's own phase and the strength at that
moment. The phase is a hash of the plant's place, which single and double precision
work out differently, so take it from the file. Each vertex has its position and
normal, its raw wind weights and limb matrix, the same packed as `--wind-uvs` writes
them (`uv`), and `offset`: how far the wind moves it, in metres, in the plant's space.

`VERDANT_BLESS=1 cargo test --release --test engine` writes the file again after a
change of the wind. Change `wind.wesl`, `verdant_plants::wind` (`Moment::offset` and
`Moment::offset_packed`), the test's `wind_offset` and the block in the three shader
files together.
