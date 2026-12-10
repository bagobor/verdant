# Plan: Nanite Foliage-class forests

Status, 2026-12-03: milestone 0 (the wind clock) is built, and so is a first pass at
500 000 trees (below); the other milestones are not started.

The reference is Epic's Nanite Foliage (UE 5.7/5.8), summed up in "Nanite Foliage: Key
Implementation Know-Hows". It draws forests of modeled, opaque plants, with no alpha
cards, at console frame rates. Four ideas do the work:

- **Opaque geometry.** Needles and leaves are real geometry, not cards that are mostly
  transparent pixels.
- **Voxels far away.** Clusters smaller than a pixel turn into 4×4×4 bricks, each one a
  64-bit mask, drawn front to back. The canopy stays solid instead of thinning out.
- **Assemblies.** A tree is a trunk plus a few reusable parts (branches, twigs, leaf
  clusters), each placed by three things: which part, a rigid transform and a bone.
  The hero tree has 41M triangles, 850 bones and 2,160 parts made from 12 archetypes.
  It takes 29 MB on disk instead of 3.5 GB, and 2.7 MB of streamed memory instead of
  36 MB.
- **Bone wind.** Every part rides one bone rigidly. A compute pass sums the bone
  hierarchy, and trees are binned by which way they face into 8 pre-simulated wind
  variants, so about 100k bones cost under 0.1 ms. Bounds stay tight because vertices
  don't move on their own.

Shadows are the first thing that runs out of budget, before triangles do. The demo shows
over 500k instances at 60 FPS on a console. That is a reference point, not a target for a
fanless M5 Air; the targets below are our own.

## Where verdant is

Measured with `cargo run --release --example forest -- --scene S --profile --headless`
on the M5 Air (24 GB): 1920×1080, 4 levels of detail, sun shadows with 4 cascades to
250 m. Clearing is 1000 broadleaf trees; taiga is 1000 conifers plus 500 small plants.

| Run | full fps | plain | cards | voxels | full M tris/view | Meshes | Textures | Peak memory |
|---|---|---|---|---|---|---|---|---|
| Clearing, before | 3.6 | 3.9 | 3.8 | 3.9 | 5.07 | 3135 MB | 2524 MB | 8.5 GB |
| Taiga, before | 2.1 | 2.1 | 2.1 | 2.1 | 11.21 | 4881 MB | 1758 MB | 11.8 GB |
| Clearing, after milestone 0 | 6.4 | 6.9 | 5.1 | 6.5 | 4.38 | 3135 MB | 2524 MB | |
| Taiga, after milestone 0 | 1.7 | 1.4 | 0.9 | 1.3 | 11.36 | 4881 MB | 1758 MB | 10.2 GB |

The taiga numbers measure swapping, not drawing: during these runs the Mac had 32.9 of
33.8 GB of swap in use, and the taiga needs 10–12 GB. Every frame time above is noisy
for the same reason; only large differences mean anything. Smaller forests show what
milestone 0 did:

| 4-second flights | full | plain | cards | voxels |
|---|---|---|---|---|
| Clearing 250 trees, wind rewriting materials | 13.0 | 13.2 | 12.6 | 12.7 |
| Clearing 250 trees, wind reading the clock | 17.4 | 18.2 | 22.0 | 23.4 |
| Clearing 250 trees, no wind | 17.5 | 5.2 | 15.0 | 8.4 |
| Taiga 400 trees + 200 small, wind reading the clock | 5.5 | 4.7 | 5.0 | 4.2 |
| Taiga 400 trees + 200 small, no wind | 4.6 | 4.5 | 4.4 | 4.4 |

Wind now costs as much as no wind (the no-wind rows are slower only by noise). The
taiga stays at about 5 fps in every mode because cards and voxels barely cut its
triangles (5.3M → 4.1M per view): the near trees and the understory are most of it.

What the clearing costs (each row turns one thing off, 4-second flights):

| Clearing, 1000 trees | full fps | voxels fps |
|---|---|---|
| As it was | 3.6 | 3.9 |
| No shadows | 6.5 | 6.5 |
| No wind | 13.0 | 10.2 |
| 250 trees | 13.0 | 12.7 |
| No wind, no shadows | 50.7 | 58.7 (60 is the cap) |

What this says:

1. **Triangles weren't the limit.** Every way of drawing ran at the same speed, from
   5.1M triangles down to 0.7M.
2. **The wind rewrote every material every frame.** `update_wind` wrote the clock into
   each of thousands of materials, and Bevy prepared each one again every frame. That
   was CPU work, and it cost more than everything the GPU drew. Milestone 0 fixes it.
3. **Every plant is unique.** Each of the 1000 trees builds its own meshes for every
   level, at about 80 bytes per vertex: 3–5 GB of meshes. Nothing is shared, so Bevy
   can't batch anything, and each part is a separate draw in the main view and in each
   of the 4 shadow cascades. This is the gap assemblies close.
4. **Shadows double the cost.** Four cascades redraw every caster.
5. **Memory is the wall.** A 1000-tree forest needs 8–12 GB and pushes a 24 GB Mac into
   swap, which makes frame times erratic. Assemblies are the fix for this too.

## 500 000 trees (built)

Shadows off (now the default) and the goal set to a 500 000-tree forest with reasonable
frame rate and memory, before the milestones below. What was built in
`examples/forest.rs`, with conifer cards and voxels in the library:

- **Archetypes.** Past 2000 plants the forest grows 128 and places turned, scaled
  copies sharing meshes and materials, so Bevy batches them (a cheap stand-in for
  milestone 3's assemblies). 500 000 trees grow in about 9 s; meshes are about 470 MB.
- **Streaming.** Plants get only the levels they can show from where the camera is,
  re-streamed every 32 m, and nothing past the haze (1800 m in the taiga).
- **Conifer cards and voxels.** Every branch off the trunk is a cluster; cards hang on
  a 3-sided stick of its wood so that nothing floats.
- **The far forest.** Past 600 m whole 64 m tiles become one mesh of 2 m columns (4 m
  past 1200 m) built from each prototype's height profile, and their plants are
  dropped. At 500 000 taiga trees that takes the view from 1.1M meshes to 307k and
  costs about 590 MB.

On the M5 Air at 1920×1080, 8-second flights:

| Forest | plain | cards | voxels | Peak memory |
|---|---|---|---|---|
| Taiga, 20 000 trees | 10.8 | 14.8 | 17.5 | 7.4 GB |
| Taiga, 500 000 trees, before the far forest | 1.9 | 1.5 | 1.7 | 13.6 GB |
| Taiga, 500 000 trees | 10.6 | 13.3 | 13.8 | 10.0 GB |
| Clearing, 500 000 trees | 31.2 | 33.5 | 33.9 | 7.2 GB |

In view at 500 000 taiga trees (voxels): level 0 200 plants and 4.2M triangles,
level 1 1000 and 8.3M, level 2 4000 and 4.6M, level 3 10 000 and 7.3M, and the
columns of about 140 000 plants in 2.2M. The near two levels are half the triangles
from under 1% of the plants, and alpha-tested needles make them the costliest in fill
too: the frame is GPU-bound. `--bias 0.25` runs at about 20 fps.

Memory: the "fixed 3.5 GB of graphics memory" these tables include was the measuring,
not the forest: a headless run had nothing to hold the CPU back, and frames queued up
to wgpu's limit of 4096 Metal command buffers. Headless runs wait for the GPU now, and
the frame rates above, taken without the wait, are the CPU's. Measured again at
500 000 taiga trees (voxels, ten minutes over the same path): 20 to 21 fps, p99 51 to
62 ms, no frame over 76 ms, 2.55 GB of memory (3.5 GB while growing), nothing leaking.
`AGENTS.md` (the forest example) has where the memory is.

Each level timed alone (`--only N`, best frames, voxels mode, about 3 ms of counting
since removed still in them): level 0 18.6 ms, level 1 27, level 2 20.8, the bricks
17.2, no plants 5.9. In each mesh level the needle or card quads are 60 to 80% of the
time and the bark 1 to 5 ms. About half of the quads' cost is per triangle and half
is filling 4 samples per pixel (level 1 at 1 sample: 21.4 ms). `AGENTS.md` (the forest
example) has the table and what was tried.

What that rules out: the alpha test, the lighting, the wind's arithmetic and the size
of a vertex each measured as no gain when taken away alone, and a depth prepass made
level 1 slower. Milestone 5's opaque needles only pay if they come with fewer
triangles than the quads they replace. What is left for the near levels is drawing
less: fewer needle quads per level (levels reach 0.36 to 0.46 px² per triangle at
their far ends), the crossfade bands dithered instead of drawn twice, and 1 or 2
samples per pixel (`--msaa`).

Done since: conifers are cards from level 1 (each branch, with upright view cards for
the flat ones) and ring cards at level 2 (one cluster per ring of branches). Triangles
in view fell from 18.0M to 8.2M at 500 000 trees; the switch errors are in `AGENTS.md`
(the forest example, "Measuring a switch"). Level 2 is now bound by the pixels its
upright cards fill.

Next, in order of gain: less fill at level 2 (tighter card outlines, or one card per
ring that turns to the camera), the crossfade dither, ring cards as bright as the
bricks they hand over to, and columns drawn only on the sides facing the camera
(about a third less of their memory). In memory the card atlases are the largest
piece left (613 MB of 2.55 GB): compressed textures would take most of it.

## Milestones

Each milestone is measured with the same two flights and keeps the repo's rules: same
seed, same plant; every level is the same plant; new random draws don't change old
plants; old files load.

### 0. The wind reads the clock (built)

The shaders read `globals.time` (Bevy's clock, bound in the forward, prepass and shadow
passes). `update_wind` only writes the materials whose wind isn't the current one: new
materials, and all of them after a wind or glow setting changes. A held moment
(`--wind-time`, headless pictures) works as before: the time is in the material and the
clock is switched off with `shape.z`.

- Pictures at a held moment are pixel-identical to before (Scots pine and lantern tree
  at `--wind 2 --wind-time 2`, max difference 0).
- Clearing at 1000 trees: 3.6 → 6.4 fps; at 250 trees: 13 → 17–23 fps.
- The clock wraps after an hour, and the wind jumps once then.

### 1. Profiling that says where time goes

- `--profile` also prints CPU frame time vs GPU time (wgpu timestamp queries where Metal
  supports them), draw calls per view, the number of distinct meshes and materials, and
  mesh and texture memory resident on the GPU.
- A `--profile-json` file so runs can be compared in CI and in this plan.
- Target: every later milestone states its gain in these numbers.

### 2. Shadows that cost what they show

The Bevy equivalents of the VSM advice:

- Fewer, tighter cascades (3, to about 120 m); past that, trees fade into a cheap
  shadow or none.
- Levels past the first few get `NotShadowCaster`; the far level casts with a coarser
  stand-in (the voxel shell) instead of every card.
- Wind stops casting past a distance: far shadows come from still geometry (a shadow
  variant with the wind weights zeroed, or a shader branch on distance).
- Target: shadows on cost at most 30% over shadows off (today they cost about 80%).
- Status (2026-12-05): the voxel stand-in is built in the forest example
  (`--shadow-proxy`); at 500 000 taiga trees it takes about two thirds off the
  shadows' cost, which is still about 70% over off at p5. AGENTS.md, "Shadow proxies",
  has the numbers and what is left (a coarser far proxy, fewer cascades).

### 3. Assemblies: shared parts, placed per instance

This is the largest change and the source of the memory gain.

- **Archetypes.** A preset grows a small library of part meshes: for a pine, about 8–16
  shoots (needle brushes on a twig) and 2–4 twig forks; for an oak, leaf clusters and
  small branches. The library is built from the same seed and depends only on the
  preset and a variant count, not on each tree.
- **Placement.** A tree keeps its own trunk and main limbs as a mesh (they differ tree
  to tree) and places archetype parts at the joints where it grows leaves and needles
  today: archetype, rigid transform (position, rotation, uniform scale), bone. Nothing
  floats, because the placement is the joint the brush sits on today.
- **Drawing.** Every placement of one archetype is an entity sharing one mesh and one
  material, so Bevy's GPU preprocessing batches them into a few indirect draws per view.
  A `MeshTag` (u32 per instance, read with `get_tag`) carries the bone index for the
  wind.
- **Memory.** Parts cost once per preset instead of once per tree: a forest of 1000 pines
  should hold about 20 archetypes × 4 levels instead of 1000 × 4 unique crowns. Target:
  meshes under 300 MB for the taiga (from 4.9 GB), textures shared per preset.
- **Variety.** Archetypes are coloured per instance (the needle shade columns, a tint in
  the tag) and turned and scaled at random, so no two trees read alike.
- Levels of detail apply per archetype (a coarse shoot, then a tuft card, then voxels),
  so the trunk and the parts change level separately.

### 4. Bone wind

- A tree's skeleton is the limbs that carry placements: each joint gets a bone with a
  parent, a rest frame and a sway response taken from the limb weights we already have.
- A compute pass (or, first, a CPU pass for comparison) solves each bone's swing per
  frame from the wind and its parent, the way `wind.wesl` solves vertices today, and
  writes one matrix per bone into a storage buffer.
- Parts ride their bone rigidly. The trunk and limb mesh keep the per-vertex wind
  (stretch-free since the limb matrix) or move to a bone each (the doc's rigid model).
- **8 wind variants.** Trees are binned by their heading relative to the wind into 8
  bins. Each bin solves one set of bones per archetype tree, so a forest pays for
  8 × bones of one tree, not for every tree.
- Bounds stay tight: an instance's AABB is its part's bounds swung by its bone's reach,
  not a tenth of the tree's height on every side as today.
- Target: wind costs at most 10% over still.

### 5. Opaque modeled needles and leaves, close up

The visual-quality half (the gaps from the close-up pine photo):

- Needles are thin, tapered geometry with no alpha: paired Scots pine needles from
  brown sheaths, twisted, in an open spiral, about 1/50 as wide as long.
- Twigs are knobbly, with needle scars and lichen in their texture; buds are brown at
  the tips and young shoots paler.
- These are the archetypes of milestone 3, so the detail costs once per preset.
- Level 0 switches at about 70% of the screen height.

### 6. Voxel bricks far away (built)

The far level draws no triangles. Cubes made of triangles (what PR 3 drew) still cost a
vertex and a triangle per face, which is the cost voxels are there to remove.
`crates/verdant-plants-bevy/src/bricks.rs` (`BrickPlugin`, `BrickScene`) with
`crates/verdant-plants-bevy/src/shaders/bricks*.wgsl`.

- **Bricks.** The voxel cells of an archetype, with its trunk, go into 4×4×4 bricks:
  a 64-bit mask and one colour per filled cell (`Plant::bricks`). Coarser copies
  merge 2×2×2 cells into one, down to a whole tree in one or two bricks. They are
  built once per archetype and shared by every tree placed from it. Trunk cells get
  half the bark's light: the trunk is about half as wide as its cell.
- **Trace.** A compute pass culls the trees, picks for each the copy whose cells are
  about a pixel across (`--brick-detail`), and lists its bricks. A second one goes
  over each brick's pixels on screen and steps the ray through the mask. The nearest
  hit wins in a 64-bit buffer, depth above lit and hazed colour (rgb9e5), with an
  atomic max. The light is Bevy's for the cubes: Lambert with 0.3 diffuse
  transmission, ambient, GGX sun and ambient reflection at roughness 0.8; then the
  camera's atmospheric fog.
- **Occlusion.** The trees are drawn in six bands of distance, nearest first (300,
  420, 590, 820 and 1150 m). Before each band a pass takes the farthest depth of
  every 8×8 pixel tile (the meshes' depth and the bricks so far) and six coarser
  levels; trees and bricks wholly behind it are skipped. Without it the horizon was
  traced about a hundred times over and the bricks cost 22 ms; with it a few.
- **Resolve.** A full-screen pass writes the colour and its depth into the frame
  after the opaque meshes, so meshes and bricks hide one another correctly.
- **Forest.** In the voxels mode the last level is bricks and the far forest's
  columns are off: the bricks reach to the haze. No entity per tree past level 2.
  `B` and `--no-bricks` go back to cubes and columns.
- **Measured** (taiga, 500 000 trees, voxels, M5 Air, busy machine): 13.7–14.4 fps
  against 13.7 with cubes and columns, and 15.0 with the trace skipped, so the near
  levels are the rest. The columns' 594 MB are gone. Pictures against the cubes:
  mean colour within one level at the normal switch distances, within 2–5 levels at
  bias 0.1 (crisp faces against the cubes' rounded corner normals).
- **Later:** wind per brick, the crossfade matched to the meshes' dither, bricks
  for the other kinds' last levels, and a brick list that grows when 4 million
  bricks are not enough.
- Target: the taiga at 500 000 trees runs at 30 fps or more in the voxels mode;
  that now waits on the near levels (milestones 3 and 4).

### 7. Thin-geometry stability

- Temporal antialiasing (Bevy's TAA) with the thin needles, checked for shimmer; MSAA as
  the fallback.
- Needles wider than a pixel at their level's switch distance, so they never shimmer:
  the switch distances come from the needle width.

### 8. Scale

- Taiga at 5000 trees with single needles near the camera, everything above on.
- Target on the M5 Air at 1920×1080: 60 fps in the cards and voxels modes, 30 fps in
  full, memory under 2 GB.

## Order and size

| # | Milestone | Size | Gain |
|---|---|---|---|
| 0 | Wind reads the clock | small, done | the biggest single speed-up |
| 1 | Profiling | small | makes the rest measurable |
| 2 | Shadows | small | about 1.5× |
| 3 | Assemblies | large | memory ÷10, draws ÷100 |
| 4 | Bone wind | large | wind for free, tight bounds |
| 5 | Close-up needles | medium | the close-up look |
| 6 | Voxel bricks (no triangles) | large | distance for free |
| 7 | Thin geometry | small | no shimmer |
| 8 | Scale | medium | the target |

Milestones 3 and 4 depend on each other's data (a bone per placement), so 3 builds the
skeleton too and 4 only animates it.
