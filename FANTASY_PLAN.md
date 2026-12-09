# Plan: sci-fi and fantasy plants

Status, 2026-12-01: milestones 0 to 3 are built (the hash test, glow, the four scenes
and five glowing presets; gradients, iridescence, translucency, skins, membrane leaves
and seven presets with a look; organs, flesh, strand trunks and three presets that
carry them); see "Glow", "Colour and surface" and "Organs" in `README.md`, "Glow",
"Look" and "Organs" in `AGENTS.md`. Milestones 4 and 5 are proposals.

Verdant today grows believable Earth plants. The six reference pictures ask for plants
that glow, carry shapes no Earth plant has, and are put together freely. This plan says
what is missing, in what order to add it, and how each step is checked.

## What the references need

| # | Reference | What makes it | Verdant today |
|---|---|---|---|
| 1 | Glowing tree at night | Light from inside the trunk and roots, huge leaves with glowing veins like stained glass, beaded strings hanging from the branches, a dark scene with bloom | Tree shape: yes. Everything else: no |
| 2 | Stylised alien garden | Twisted and swollen trunks, a giant rose on a trunk, ribbed pods with collars, curled tendrils, berries on stalks, thorny bare trees with hanging moss, many kinds side by side | Bare trees, berries on bushes: partly. Rest: no |
| 3 | Finger tree on snow | Club-shaped branch ends fading to white glowing tips, bristles along a twisted trunk, dots of light on the bark, stalks with coloured tips | No |
| 4 | Fantasy plant sheet | Leaves that change hue from base to tip, iridescence, flame-shaped fronds, feather plumes, clusters of pods lit from inside | Colours are free already; the rest no |
| 5 | Mushrooms and orb stalks | Caps and orbs on stalks, glowing spots, mixed ground cover | Ferns and grass: yes. Caps and orbs: no |
| 6 | Neon flowers | Dark petals with glowing veins and outlines | Petal shapes: partly. Glow: no |

Four things are missing, and they stack in this order:

1. **Light.** No material can glow and the viewer has one daylight scene. This is the
   largest gap: references 1, 3, 5 and 6 are mostly light.
2. **Colour and surface.** Every colour is already a free parameter, but a part has one
   colour and one accent. There are no gradients along a part, no iridescence, and bark
   is always bark.
3. **Shapes.** The mesh primitives are tube, strip, leaf, card, ellipsoid and dome. Caps,
   pods, clubs, curls, hanging strings, bristles and thorns do not exist, and a tree's
   thickness is fixed by physics (Leonardo's rule), which forbids a club or a bottle
   trunk.
4. **Free composition.** A plant is one of seven fixed kinds. A mushroom, a pod plant or
   "a twisted trunk with one giant rose" is a new kind in Rust each time.

## What stays as it is

The rules in `AGENTS.md` hold for every new plant:

- Nothing floats, in still air or wind, at any level of detail. Beads sit on their
  string, caps on their stalk. Drifting spores and fireflies are particles, not plant;
  they are left out (see "Not planned").
- Same seed, same plant. Every existing preset keeps its exact mesh: milestone 0 adds
  the test that proves it.
- Every level of detail is the same plant with less.
- Old parameter files load: every new field has a default that changes nothing.

## Milestones

Sizes are relative: S is about the size of the `--wind-time` change, M about the limb
matrix, L about the light-and-posture work.

### 0. Safety net (S) — built

A test that stores a hash of every preset's meshes and textures at seeds 1, 7 and 23.
From here on, a milestone that changes an existing plant by accident fails this test.

### 1. Glow and a night to see it in (M) — built

As built, with what differs from the proposal below: the glow map is a function of its
own (`texture::render_glow`), not a third output of `texture::render`, so that plants
without glow render exactly what they did; glow is set per group of parts (wood, leaves,
flowers, fruits) on the plant, not per texture kind; and "tip" comes in two forms, a
pattern (each leaf fades in towards its tip) and a place (the plant glows towards its
swinging ends). Checked in Blender; not yet in Babylon.js.

- **Glow maps.** `texture::render` gains a third output next to colour and normal: an
  emission map. Each texture kind gets a `glow` setting: none, whole, veins, edges,
  spots, cracks (bark), or tip (fading in along the part). Leaf and petal textures
  already draw their veins and outlines, so veins and edges reuse that.
- **Material.** `MaterialSpec` gains glow colour and strength. The viewer material gets
  a fragment stage (today the plant shader only moves vertices).
- **Glow along wood.** Bark textures tile, so "the trunk glows at the roots" or "the
  tips glow" cannot come from the texture. A new per-vertex value (`_GLOW` in exports)
  scales the emission along a tube.
- **Pulse.** The glow breathes and can travel up the plant, in step per limb through the
  wind phase the vertices already carry. Off by default.
- **Viewer.** HDR with bloom, and scenes to choose from: day (today's), dusk, night,
  black light. Flags `--scene night --glow 2` for screenshots.
- **Export.** Emission texture and factor in the glTF material, with
  `KHR_materials_emissive_strength`. Plain glTF viewers show the glow without any custom
  shader; the pulse and `_GLOW` need one.
- **Presets.** Glowing versions built from kinds that exist: a moon willow, an ember
  fern, a lantern-berry bush, a neon orchid-like flower (reference 6), glow grass.

Check: night screenshots of each preset; hash test unchanged; a glowing export opened
in Blender and Babylon.js.

### 2. Colour and surface (M) — built

- **Gradients.** A third colour per part, blended from base to tip, in leaf, petal and
  blade textures and along tubes (per-vertex, same channel family as `_GLOW`).
- **Iridescence.** A view-dependent hue shift in the fragment stage;
  `KHR_materials_iridescence` in exports.
- **Translucency.** `thin: bool` becomes an amount, so a membrane leaf lets more light
  through than an oak leaf.
- **Skins.** Bark styles beyond bark: smooth, scaled, striped, crystalline, spiral
  ridges.
- **Membrane leaves.** A leaf texture of cells between veins (reference 1), and leaf
  geometry with twist, a rolled tip and a wavy edge, with more columns for leaves a
  metre wide (references 1 and 4).

Check: screenshots against references 1 and 4 leaf by leaf; hash test unchanged.

As built:

- All of it is a `Look` per group of parts (`PlantLook`), the same four groups as glow,
  not a setting per kind. The hash file gained 21 lines for seven new presets and
  changed none.
- A gradient along each leaf, petal, blade or fruit is in its texture; one along the
  plant, and any gradient on wood, is per vertex (`_TINT`).
- Membrane leaves at night were not in the plan: with glowing veins each cell is lit
  in its own colour, which is what reference 1 shows.
- Iridescence in the viewer shifts the surface colour as well as the highlights, so it
  is stronger than `KHR_materials_iridescence` in other viewers.
- Leaf shape applies to everything built by `leaf()`: leaves, petals, fronds, blades
  and needles. Woody blossom cards are left as they were.
- Presets: Glassleaf tree, Flame fern, Opal lily, Scarab bush, Aurora grass, Crystal
  spruce, Sunset palm. The comparison with references 1 and 4 was by eye on the
  Glassleaf tree and the Flame fern; the references' large single leaves (a metre
  wide, standing from the ground) wait for milestone 3's organs.

### 3. Organs (L) — built

New primitives in `meshdata.rs`, each recording anchors and wind like the old ones, and a
new `crates/verdant-plants/src/plant/organs.rs` that turns them into things a plant
carries. Each organ takes a socket (position, direction, wind, limb, phase) and returns
its weight and drag, so sway and sag account for it.

| Organ | Built from | For |
|---|---|---|
| Cap, bulb, pod, bell, orb | A profile turned about a bent axis ("lathe"), with optional ribs | Mushrooms, pods, lanterns, orb stalks |
| Curl | A tube along a tightening spiral | Tendrils (reference 2) |
| Beard | A thin hanging tube with beads at its joints | Hanging strings (1), moss (2) |
| Fringe | A strip of hairs sharing the joints of its tube | Bristly trunks (3) |
| Thorn | A small cone at a joint | Thorn trees (2) |
| Blossom | The flower kind's petal head, made reusable | A rose on a trunk (2) |

And two changes to how wood is drawn, both on the mesh only, like `Branch.collar`, so
the structural numbers stay honest:

- **Flesh.** A multiplier on the drawn radius along a branch: swollen base, bottle
  trunk, club tip. Mass uses the drawn volume with a lighter "flesh" wood.
- **Strands.** A trunk drawn as several tubes twisting about one axis, with root flare
  at the ground (references 1 and 2).

Woody plants get options to carry these: an organ at twig ends, beards under branches,
fringe and thorns along wood. Presets: lantern tree (reference 1), finger tree (3),
thorn-moss tree (2).

Check: the float test over seeds 1–100 and six levels for the new presets; a level
sheet per preset; hash test unchanged.

As built:

- One new primitive, the lathe, covers every turned shape and the thorns. Curls and
  strings are tubes, bristles and moss are leaves cut to a point, beads are ellipsoids.
- A club was added to the turned shapes: the Finger tree's limbs end in one. Lighting
  the ends of the wood itself (glow placed at the tips) lit two limbs of the tree and
  left the rest dark, since "tips" is measured over the whole plant.
- Fringe is single bristles, each a sliver from the axis of the branch, not a strip
  sharing the joints of its tube: its foot is then inside the wood whatever a level of
  detail makes of the bark, as with thorns.
- Organs draw their random numbers from generators of their own, one per kind of organ
  and branch, so no organ moves a branch or another organ.
- Flesh also carries the club ends of twigs. Strands are a thinner core with strands
  around it that close into the stem towards its top; they overlap, so the trunk reads
  as deeply ridged with roots, not as separate stems.
- The options sit on woody plants (`WoodyParams::organs`), so bushes have them as
  well; no bush preset uses them.
- The hash file gained nine lines for three new presets and changed none. The wide
  check found one failure the default seeds did not (Finger tree, seed 94: a bristle
  under the raised rim of a leaning trunk), fixed before the final run.
- Against the references by eye: 1 (lantern tree) has the strand trunk, the lit beads
  and the lanterns, not the references' single metre-wide leaves standing from the
  ground; 2 has thorns, hanging moss and curls, and no rose on the trunk (a blossom
  sits at twig ends only); 3 has the bristly trunk and the lit finger ends.

### 4. Plants from recipes (L) — built

A new kind whose plant is data, not code: a small tree of rules.

- An **axis rule** says how a stem grows: how many, length, curve, twist, flesh, skin.
- An **attachment rule** says what grows on it and where: along it, at the tip, at the
  base, in rings; how many; and which organ or which further axis rule.

Axes are grown by the joint walker taken out of `woody.rs`, so joints, sway, the limb
matrix, anchors and levels of detail work the same way. A recipe is JSON, loads through
`--params`, and the panel edits the rule tree.

Presets, all as data: glowcap mushrooms and orb stalks (reference 5), pod plant,
tendril berry and giant rose trunk (2), flame bush and feather plume (4), tipped stalks
(3).

The seven existing kinds stay as they are. Rewriting them as recipes is not planned:
their physics (light, pipe model, posture) is what makes them believable.

Check: every recipe preset through the full test suite; a parameter file round trip;
random recipes within the panel's ranges through the float test, since a recipe can
describe plants nobody tried.

As built:

- The recipe kind has a grower of its own (`crates/verdant-plants/src/plant/recipe.rs`),
  not the joint walker taken out of `woody.rs`. That walker is bound up with light, the
  pipe model and posture, and taking it out would have risked every woody plant's hash.
  The recipe grower borrows what can be shared (`Load`, `Weight`, the wind and drag
  constants, the organs, bark, flesh and strands) and runs three passes, as `woody.rs`
  does: weights, swing, final.
- A rule may name any rule, itself included. Limits keep any recipe buildable: 12
  rules, 8 attachments a rule, 6 orders deep, 64 stems, 400 axes, 256 members of one
  attachment on one axis, 16 at a tip or foot. On top of these sits one budget
  (`MOST_COST`, 80,000, about triangles at full detail) that every axis, leaf, organ
  and skin draws on in the order they are grown. Counts alone let a random recipe with
  hairs on a few hundred twigs make millions of triangles, and the random-recipe test
  ran for hours.
- Recipe axes may each have a bark of their own, so one part name can carry several
  materials. The builder keeps such parts apart (`Builder::split`, on for recipes
  only), and the export keys its materials by name and material. Old plants have one
  material per name and export as before.
- What the float test over random recipes found, and the rules that came of it:
  - A leaf or organ that would sit inside the wood it grows from is not grown
    (`shows`); at a lower level the wood thinned and left it hanging.
  - No stretch of an axis is longer than `LONGEST_STEP` (0.1 m). The wind's lean
    depends on height, so a part fixed between two far-apart joints drifted off them by
    about the square of the stretch.
  - A joint swings no further than its height above the ground (`GROUND_HOLD`), and a
    runner that heads into the ground trails along it instead.
  - A twig that stays wholly inside the wood it leaves (a stem much thicker than it is
    long) is grown muted (`Around::holds`). The twigs around it held it at full detail;
    a lower level left those out and it hung in there touching nothing.
  - A bead is at least 3.5 times as wide as its string is thick, or a thick string hid
    it. No old preset is near that limit.
- Eight presets, all data: Glowcap mushrooms, Orb stalks, Pod plant, Tendril berry,
  Giant rose trunk, Flame bush, Feather plume, Tipped stalks. The hash file gained their
  lines and changed none.
- The panel edits the rule tree: add and remove axis rules and attachments, pick what
  grows (an axis rule, a leaf, an organ) and where, and a "random recipe" button that
  makes what the test makes.
- `random_recipes_hold_together` grows 20 random recipes by default (about 40 s);
  `VERDANT_RECIPES=n` grows more. 60 pass (2.3 minutes).

### 5. Garden and gallery (S–M)

- `--garden`: a scatter of mixed presets on one ground, as `--patch` does for grass, to
  judge a set together (references 2 and 5 are gardens, not single plants).
- README gallery and `docs/` pictures of the new presets, by day and by night.
- Optional: light cast by a glowing plant onto the ground and its neighbours (a few
  point lights at its brightest clusters), viewer only.

## Not planned

- **Particles** (spores, fireflies, falling petals): an engine effect, and they would
  break "nothing floats" as mesh.
- **Rocks, moss carpets, terrain** (reference 5's base).
- **A stylised renderer** (reference 2's hand-painted look, 6's line art as a render
  mode). Flat painted textures could be a texture option later; outlines and toon
  shading belong to the engine that shows the plants.
- **Creatures or moving parts** beyond wind and the glow pulse (snapping pods, opening
  flowers).

## Risks

- **Vertex size.** A vertex carries 18 floats today. `_GLOW` and a gradient value add
  two. Worth checking the export size on the largest tree before settling the layout.
- **Bloom hides mistakes.** A night render forgives gaps that daylight shows. Every
  check that is about shape runs in the day scene.
- **Recipes can describe nonsense.** Limits on depth and counts, and the random-recipe
  float test, are part of milestone 4, not an afterthought.
- **Engine APIs, settled.** Bloom, HDR and `KHR_materials_emissive_strength` in
  milestone 1. `KHR_materials_iridescence` in milestone 2: Blender 5.2 reads it;
  the viewer draws it with a formula of its own in the fragment shader.
  `KHR_materials_diffuse_transmission` is written too, and Blender ignores it.
- **Vertex size, measured.** `_GLOW` is written only where the glow is not even: the
  moon willow's file is 5% larger than the willow's, glow maps included.

## Decisions to make

1. **Recipes or more fixed kinds?** Recommended: recipes (milestone 4). "And beyond"
   means plants nobody has listed yet, and a fixed kind per idea does not get there. The
   cost is the largest milestone and a rule editor in the panel.
2. **How far does glow go in exports?** Recommended: standard glTF emission that any
   viewer shows, plus `_GLOW` and the pulse for engines that take the custom shader.
3. **Order.** Recommended as numbered: light first, because it changes every existing
   plant's range at once and four of six references depend on it. Milestones 2 and 3 can
   swap if shapes matter more than colour.
