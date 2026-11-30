# AGENTS.md

Working notes for anyone (human or agent) changing Verdant. The README explains what the
generator does and why, for users. This file holds what you only learn by working on it:
the rules that must not break, the traps, and the approaches that were tried and dropped.

## Commands

Run everything from the repository root; shaders load from `assets/`.

| Task | Command |
|---|---|
| Viewer | `cargo run --release -- --kind tree --preset oak` |
| Export every preset | `cargo run --release -- export --all` |
| List kinds and presets | `cargo run --release -- list` |
| Tests | `cargo test --release` (about a minute; a debug run takes four) |
| One test | `cargo test --release -- nothing_floats` |
| Format | `cargo fmt` |

- Running `target/release/verdant` directly shows no plants unless
  `BEVY_ASSET_ROOT` is the repository root. `cargo run` sets it.
- There is no CI. Run `cargo fmt` and `cargo test --release` before a commit.
- `cargo clippy` reports two warnings in `src/export.rs` and `src/meshdata.rs` that
  predate the current work.

## Checking a change by eye

`--screenshot <file>` renders 1600×900 off screen and quits. It exists because a window
opened from an agent session is often never shown by macOS.

- Render one screenshot at a time. The first one after a build can be framed wrongly;
  render it again.
- The control panel is not in screenshots, so a new control in `src/main.rs` cannot be
  checked this way.
- Useful flags: `--no-ui --wind 0 --zoom 2.2 --look 0.6 --yaw --pitch --lod <n>`.
- To compare wood settings without the panel: `--density --flexibility --strength
  --bark --bark-top --bark-gradient`.
- To render a parameter the command line has no flag for: `export --save-params`, edit
  the JSON, then `view --params file.json`.
- For a before and after pair, build and render the old code first (`git stash`), since
  both runs share one binary.

## Rules that must not break

1. **Nothing floats.** No part of a plant may come off it, in still air or wind, at any
   level of detail. `nothing_floats` and `levels_of_detail_are_the_same_plant_with_less`
   in `tests/generate.rs` enforce it. In practice:
   - Leaves, blossoms, fruits, sprigs and cones sit at a joint of the tube they grow
     from, never between two joints. Wind bends a tube joint by joint.
   - Whatever is attached shares the wind phase of what it is attached to. A branch gets
     its own phase only where it leaves a part that does not sway.
2. **Same seed, same plant.** Generation is deterministic (`same_seed_same_plant`).
3. **Every level of detail is the same plant.** Lower levels leave parts out; they never
   move a branch. See the next section for how that is kept.
4. **Old parameter files load.** Parameter structs are `#[serde(default)]`; a new field
   needs a default that reproduces the old behaviour.

## Random numbers

The shape of a plant is the order in which random numbers are drawn. Anything that
changes how many are drawn, or in what order, changes every plant.

- Each child branch gets `r.fork()`, so what happens inside one branch does not disturb
  its siblings.
- A part left out of a level of detail is still grown, with the builder muted
  (`Builder::mute`), so the numbers stay in step.
- `woody.rs` grows a plant three times from clones of the same generator. The passes
  stay in step only because each draws the same numbers in the same order.
- When a new option needs a random number, draw it for every option and ignore it where
  it is not used. `Phyllotaxis` does this so that `Spiral` plants did not change.

## How woody plants are built

`src/plant/woody.rs`, three passes over the same plant:

1. **Forks.** How the plant branches: for each branch, where its children leave and how
   much leafy twig each feeds (`Load::forks`, `Load::pipes`).
2. **Weights.** With the final thickness known, the mass each branch carries and where
   it pulls (`Load::mass`, `arm`, `reach`).
3. **Final.** Branches sag under that weight and the mesh is built.

Thickness comes from `Taper` in `src/plant/mod.rs`. Only the trunk radius at the ground
is a parameter:

- Leonardo's rule at each fork: cross-sections leaving add up to the one entering.
- Pipe model: a fork shares the cross-section by the leafy twig length each side feeds.
- Even strength (Metzger) below the first fork: r³ grows with the distance to where the
  load pulls.
- The wood's strength is only a lower limit and rarely decides anything.

Conifers (`conifer.rs`) use the same `Taper` with one fork per ring of branches.

What the measurements showed:

- A branch loses about 40% of its cross-section between its foot and its first fork
  (the even-strength taper), so the sum over all twigs is about a fifth of the trunk's.
  Area is conserved exactly at forks, not from trunk to twigs.
- A tree here has three or four orders of branches where a real one has six or more. A
  twig stands for a small branch with its side shoots and is as thick as one. This is
  expected; do not "fix" thick twigs by breaking Leonardo's rule.
- Using the centre of mass of the load instead of the fork-weighted centre for the taper
  changes nothing: it is never further out.

## Levels of detail

`grow()` in `src/plant/mod.rs` builds each level, then runs two passes on every part:

- `MeshData::simplify`: removes triangles from solid parts of lower levels.
- `MeshData::optimize`: welds, then orders for the vertex cache, overdraw and fetch.

The simplifier took several attempts. What failed, so nobody repeats it:

- **Letting meshopt simplify freely** saved 40–60% at the lowest level and detached
  leaves, fruits and twigs. It pinches sub-millimetre twigs apart, and a twig leaving a
  branch at a shallow angle exits past the joint that was kept.
- **Locking the vertices nearest each attachment** either failed to hold the part or
  locked so much that nothing was saved.

What works: tubes are thinned ring by ring (`thin_tubes`), keeping every ring an anchor
sits on, and meshopt only touches rings thicker than twice the allowed error. Thin parts
(leaves, petals) and small solids (fruits, cones) are never simplified. Every primitive
records its `Anchor`s for this.

The lossless optimizer pass gains little (0.3% fewer vertices). The saving is in the
simplifier, and on wood-heavy plants it is modest (about 5% over levels 1 to 3).

## Shaders

- The shadow and depth prepass has no vertex normals. `plant_prepass.wesl` must not
  require `VERTEX_NORMALS` for the wind, or shadows stop following the plants.
- The wind in `tests/generate.rs` (`wind_offset`) mirrors `assets/shaders/wind.wesl`.
  Change both together.

## Known gaps

- **Wind response is artistic.** `WindResponse` is set per kind of plant. Deriving sway
  frequency from trunk size (f ∝ r / H²) was tried on paper: every preset is stocky
  enough to hit the same upper limit, so it would not tell plants apart. A real fix
  needs amplitude derived as well, and a way to watch the animation.
- **Branching is not grown.** No competition for light, no die-back, no avoidance. Space
  colonisation and self-organising trees are the prior art; see Sources in the README.
- **Sag is elastic bending under the full weight.** Real branches correct their posture
  as they grow. `upward` stands in for that.
- **Never checked:** the viewer panel by clicking, seeds other than 1, 7 and 23, six
  levels of detail, and `MSFT_lod` import in an engine.
- The pictures in `docs/` predate the simplifier and the branch thickness rules.

## Commits

- Commits carry the author's identity only. Never add `Co-Authored-By` lines or any
  tool attribution to commits or pull requests.
- Commit and push only when asked.
- `exports/` and scratch files stay out of commits.
