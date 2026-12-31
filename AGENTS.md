# AGENTS.md

Working notes for anyone (human or agent) changing Verdant. The README explains what the
generator does and why, for users. This file holds what you only learn by working on it:
the rules that must not break, the traps, and the approaches that were tried and dropped.

## Commands

Run everything from the repository root. The shaders are built into `verdant-plants-bevy`
(`crates/verdant-plants-bevy/src/shaders/`), so a binary runs from any folder. The
repository is a Cargo workspace: `crates/verdant-plants` (generator and export, no Bevy),
`crates/verdant-plants-bevy` (`spawn`, `render`, `wind`, `bricks`) and, at the root,
`verdant-plants-editor` (the `verdant` program, `src/main.rs` and `src/mcp.rs`, and the
forest example). `cargo build`, `cargo test` and `cargo clippy` at the root cover all
three; the generator's code must never use Bevy.

| Task | Command |
|---|---|
| Viewer | `cargo run --release -- --kind tree --preset oak` |
| Export every preset | `cargo run --release -- export --all` |
| List kinds and presets | `cargo run --release -- list` (`--json` for a program) |
| Every parameter of a plant | `cargo run --release -- describe --kind tree --preset oak` (see below) |
| The tools for an agent | `target/release/verdant mcp` (see below) |
| Tests | `cargo test --release` (about a minute; a debug run takes four) |
| The generator alone, without Bevy | `cargo test --release -p verdant-plants` |
| The spawn plugin, no GPU | `cargo test --release -p verdant-plants-bevy --test spawn` |
| The spawn plugin on screen | `cargo run --release -p verdant-plants-bevy --example grove` (`-- --screenshot <file>` renders off screen and quits) |
| One test | `cargo test --release -- nothing_floats` |
| More seeds, more levels | `VERDANT_SEEDS=1-100 VERDANT_LODS=6 cargo test --release` (see below) |
| Only some presets | `VERDANT_PRESETS=lantern,finger cargo test --release` (see below) |
| Look at one failing plant | `PROBE="conifer 2 10 1.0 3 2.5 1.7" cargo test --release -- --ignored probe --nocapture` |
| More random recipes | `VERDANT_RECIPES=60 cargo test --release --test generate -- random_recipes` (see Recipes) |
| Every aging preset at more ages | `VERDANT_AGES=0,0.1,0.35,0.6,0.9 cargo test --release -- every_age` |
| One plant at an age | `--age 0.2` in the viewer, export and screenshots; `AGE=0.2 PROBE=...` in `probe` |
| One plant in a season | `--season autumn` (or `winter`) in the viewer, export and screenshots |
| Every season sharing one buffer | `cargo run --release -- export --kind tree --preset oak --cards --seasons` |
| One random recipe as a file | `RECIPE=50 cargo test --release --test generate -- --ignored recipe_dump --nocapture` |
| Accept changed plants | `VERDANT_BLESS=1 cargo test --release -- presets_are` (see below) |
| See every texture | `SWATCHES=/some/folder cargo test --release -- --ignored swatches --nocapture` |
| The panel in a picture | `--ui --screenshot file.png`, worked first with `--input "click 75 509"` (see below) |
| A picture with no window | `--headless --screenshot file.png` (also with `--ui` and `--input`) |
| 1000 trees, levels switching | `cargo run --release --example forest` |
| Levels against full detail | `cargo run --release --example forest -- --compare /some/folder` |
| Frame times per way of drawing | `cargo run --release --example forest -- --profile --headless` |
| Dense conifer forest with haze and sky | `cargo run --release --example forest -- --scene taiga` |
| 500 000 trees, timed | `cargo run --release --example forest -- --scene taiga --count 500000 --profile --headless --modes plain,cards,voxels` |
| Export with collision shapes | `cargo run --release -- export --kind tree --preset oak --collision --collision-leaves` |
| Show them in a picture | `--show-collision --collision-leaves --headless --screenshot file.png` |
| Format | `cargo fmt --all` |
| Lint, as CI runs it | `cargo clippy --release --all-targets -- -D warnings` |
| Lint the generator alone | `cargo clippy --release --all-targets -p verdant-plants -- -D warnings` |

- The tests build every preset at seeds 1, 7 and 23 with four levels of detail.
  `VERDANT_SEEDS=a-b` and `VERDANT_LODS=n` (up to 6) widen that. A hundred seeds at six
  levels take about an hour on one core, so split the range into chunks and run them
  side by side. The quiet runner (`-q`) prints what failed only when the run ends.
- `VERDANT_PRESETS=word,word` keeps the presets whose name holds one of the words (any
  kind, any case) in the tests that go through `all_plants`, the float and level tests
  among them. With it, the whole suite over three presets, 25 seeds and six levels takes
  about two minutes.
  The stored-hash test and the tests of single presets walk the presets themselves and
  are not narrowed by it.
- `probe` takes kind, preset, seed, detail, level (of `VERDANT_LODS`), wind strength and
  time. The preset is its number, not a word (`tree 9 94 1 0 2.5 1.7`). It prints every vertex that came loose and the vertices still on the plant
  near the first of them, which usually shows what the loose part should be touching.
  `random K` in place of kind and preset takes random recipe number K
  (`random 50 50 1 0 0 0`), as `random_recipes_hold_together` grows it.
- The float check (`floating_triangles`) sorts triangles into grids of several cell
  sizes, each triangle into the one whose cells are about its size, and tests it
  against its own grid and every coarser one. One grid of one cell size made a long
  stem span thousands of cells, and a random recipe took hours to check.
- `cargo run` started from a script (`/usr/bin/python3`) and from the shell have
  different environments, and each rebuilds the viewer after the other (two minutes).
  In scripts run `target/release/verdant` instead.
- `presets_are_what_they_were` compares every preset at seeds 1, 7 and 23 (meshes at four
  levels, textures, and the `.glb` an export with cards, voxels and collision writes)
  with the hashes in `crates/verdant-plants/tests/presets.snapshot`. A change to the
  exported file alone, a new glTF field say, changes only the last column.
  When it fails, either the change was not meant to alter that plant, or it was: then
  write the file again with `VERDANT_BLESS=1` and read its diff, since each changed line
  is a changed plant. A new preset is a new line and needs the same. The hashes hold bit
  for bit on one machine; another processor or maths library may round differently. The
  file in the repository must match the CI runner (`macos-26`, Apple silicon); if it
  fails with untouched code on a different machine, write the file there for local use
  only and do not commit it. When the test fails it leaves the snapshot this machine
  would write in `target/tmp/presets.snapshot`, and each failed tests job on CI uploads
  that file as an artifact, `presets.snapshot-generator` or `presets.snapshot-workspace`
  (the two are the same unless Bevy's features change the maths): without Apple silicon,
  take that file for a change that was meant to alter plants, read its diff and commit
  it.
- `describe` prints every value of a parameter file as JSON: path, type, value, the note
  above the field, the names of an enum, and the label and range of its slider. Nothing
  of this is written down a second time. The notes and names are read from the source
  text, built into the library (`crates/verdant-plants/src/describe.rs`), which leans on
  one field or variant to a line as `cargo fmt` leaves them; a serialised type in a file
  not yet in its `SOURCES` shows as `undescribed` and fails
  `every_parameter_is_described`. The ranges come from the panel: `describe` goes through
  `plant_controls` with the controls not drawn, has one control at a time change its
  value (`probed` in `src/main.rs`), and the one value that then differs is the one that
  control sets. So a new control must go through the `Editor` methods (`f`, `u`, `cm`,
  `check`, `color`, `pick`) to be described; a slider added to `ui` directly is drawn but
  has no range in `describe`. What is not a control goes through `Editor` as well
  (`button`, `note`, `separator`, `indent`), which leaves it out of the thousands of
  passes `describe` makes. Hidden controls are reached by moving the ones that bring them
  out, two moves deep; `label_fields` takes it that a control brings out only controls
  below it in the panel, so put a switch above what it shows. An enum variant the reading
  cannot make out shows as `undescribed` too.
- A parameter file with a name the plant does not have is refused
  (`PlantSpec::from_json`): the file is compared with the spec written out again, so
  a field that is not serialised (`skip_serializing`) would make its own name unknown.
- `verdant mcp` (`src/mcp.rs`) is a Model Context Protocol server written by hand:
  JSON-RPC, one message to a line, with `serde_json` and no library for it, because
  one would bring an async runtime for six tools. A tool that needs the panel or the
  renderer (`describe`, `render`, `export`) writes its plant to a parameter file and
  runs this same program on it, so a new command line option reaches an agent by one
  name added to the tool's list of properties and to its `numbers` or `switches`.
  Nothing but protocol messages may be printed to stdout while it serves.
  `tests/mcp.rs` speaks to the real program but leaves `render` out (it needs a
  graphics card); try that by hand: write the messages to a file, one to a line
  (`initialize`, then `tools/call` with `"name": "render"`), and run
  `target/release/verdant mcp < file`. The picture is base64 in the answer, or at
  `save_to`.
- CI (`.github/workflows/ci.yml`) runs on every pull request and every push to main,
  on `macos-26` with Rust 1.100.0, both pinned: `cargo fmt --all --check`,
  `cargo clippy --release --all-targets -- -D warnings` for the workspace and again
  with `-p verdant-plants`, a check that `cargo tree -p verdant-plants` holds no `bevy`,
  `wgpu`, `winit` or `naga`, then `cargo test --release -p verdant-plants` and
  `cargo test --release --workspace` (all with `--locked`). `-p verdant-plants` builds
  the generator on its own, so a Bevy feature it leans on without asking for it fails
  there; the workspace run tests it again with Bevy's features on its dependencies, so
  a glam feature Bevy turns on that changes the maths fails the snapshot.
  `tests/generate.rs` takes nearly all of the time, so `.github/test-half.sh` splits
  its tests over two jobs for each of these runs: half 2 is every other test of that
  file, half 1 all the rest. More jobs, on `ubuntu-24.04` and `windows-2025` (x86),
  run both clippy commands and, in the same two halves, the workspace's tests without
  `presets_are_what_they_were` and
  `default_card_levels_of_trees_and_bushes_are_what_they_were`: their hashes and
  triangle counts hold only on the macOS runner (on Linux the Tree's card level comes
  out at 2706 triangles, not 2702). A new test that pins exact numbers needs the same
  skip. Before a commit run fmt, both clippy commands and the tests, with
  `cargo +1.100.0` to get exactly CI's lints; clippy must stay free of warnings. A
  newer toolchain, runner image or action (pinned by commit SHA) is raised on
  purpose, with its lint fixes and, if the hashes moved, a new snapshot in the same
  change.

## Checking a change by eye

`--screenshot <file>` renders 1600×900 off screen and quits. It exists because a window
opened from an agent session is often never shown by macOS.

- `--headless` renders that picture with no window and no winit event loop: Bevy's
  `ScheduleRunnerPlugin` drives the frames at 60 a second. Use it for every scripted
  picture. It needs no desktop, the window can't slow down or stop drawing, and it is
  faster (5 s against 7 for the first oak). Its pictures, with and without `--ui` and a
  script, were checked equal to the windowed ones pixel for pixel. Systems that read
  the window take `Option<Single<&Window, With<PrimaryWindow>>>`; the camera frames
  the screenshot from `SHOT_SIZE`, not from the window, in either mode.

- Render one screenshot at a time. The first one after a build can be framed wrongly;
  render it again. (A "before" picture taken as that first render cost an hour once:
  compare the horizon row of both pictures before believing a difference.)
- `--scene day|dusk|night|blacklight` picks the light, `--glow <f>` scales the glow
  shown. Judge shape in the day scene: a night render with bloom hides gaps.
- A screenshot run leaves with `std::process::exit` once the picture is saved. Leaving
  through `AppExit` hung for good about once in a few dozen runs: the render thread
  closes the window and waits for the main thread, which waits for the render thread.
- In zsh, flags kept in a variable (`$FLAGS`) arrive as one argument, and a glob that
  matches nothing aborts the whole command line. Use a shell function for shared flags.
- `--ui` draws the control panel into the screenshot (it is 340 pixels wide, and the
  plant keeps the rest). `--input "<steps>"` works it first, as a pointer would, and
  implies `--ui`. Steps are separated by `;`, positions are pixels of the screenshot:
  `click X Y`, `drag X1 Y1 X2 Y2`, `scroll X Y DY` (negative moves down the panel),
  `wait FRAMES`. The `--frames` before the picture count from the end of the script.
  - Find positions by rendering first: `--input "scroll 170 500 -780"` shows the Organs
    section of a tree, `-1500` its Trunk shape section. Rows are 21 pixels apart, a
    slider's track runs from x 26 to 126 (44 to 144 where it is set in).
  - A list opens on a click and its entries are 21 pixels apart below it: `click 75
    509; click 60 555` picks the second entry of the list at 509.
  - Positions move when the text above them changes its number of lines: the weight
    line loses "leaves …" when the last leaf goes, and everything below moves up a row.
    Render again before trusting old positions.
  - With a script the panel does not animate and a scroll is sent as many small
    notches. Both are there because frames here are not of one length: egui eases a
    large wheel step in over a tenth of a second, and the same script landed 16 pixels
    apart on two runs.
- The panel's sliders are made by `slider()` in `src/main.rs`, which leaves a value
  outside its range alone until it is dragged. A plain `egui::Slider` pulls such a
  value into its range the moment it is drawn: switching thorns on in the panel turned
  their default, then 8 branch levels, into 3. `drawing_the_panel_changes_no_preset` and
  `controls_that_appear_change_nothing` (unit tests in `src/main.rs`, run by `cargo
  test`) draw the panel without a window for every preset and hold the parameters to
  what they were. A new control that shows only when something is switched on belongs
  in the second test's list of switches. `presets_stay_within_their_sliders` holds
  every number of every preset, and of what the recipe panel makes (an added rule,
  what a rule grows, 200 random recipes by the controls they show), to the ends of
  its slider: for a preset that needs more, widen the slider. With every preset in range, it is
  `a_value_beyond_its_slider_is_left_alone` that catches a slider that clamps.
- Useful flags: `--no-ui --wind 0 --zoom 2.2 --look 0.6 --yaw --pitch --lod <n>`.
- `--wind-time <s>` holds the wind at one moment. Screenshots at a row of moments (0.1 s
  apart, `--frames 40` each) make a film strip of the motion; the difference of two of
  them shows what moved.
- To compare wood settings without the panel: `--density --flexibility --strength
  --bark --bark-top --bark-gradient`.
- To render a parameter the command line has no flag for: `export --save-params`, edit
  the JSON, then `view --params file.json`.
- For a before and after pair, build and render the old code first (`git stash`), since
  both runs share one binary.

## The pictures in `docs/`

Render them again after a change that alters how plants look. All use seed 1 and the
default camera unless flags say otherwise.

| Picture | Flags |
|---|---|
| `apple`, `willow` | `--kind tree --preset apple` / `willow` |
| `palm`, `spruce` | `--kind palm --preset coconut`, `--kind conifer --preset spruce` |
| `berry-bush`, `tulips`, `fern` | `--kind bush --preset berry`, `--kind flower --preset tulip`, `--kind fern --preset forest` |
| `grass-patch` | `--kind grass --preset meadow --patch` |
| `wood-stiff`, `wood-flexible` | `--kind tree --preset apple --flexibility 0.3` / `10` |
| `bark-none` | `--kind tree --preset oak --bark 0 --bark-top 0 --zoom 3 --look 0.12` |
| `bark-thick` | `--kind tree --preset oak --bark 10 --zoom 3 --look 0.12` |
| `grass-wheat`, `-cattail`, `-plume`, `-bluebells` | `--kind grass --preset 4` / `3` / `6` / `9`, each with `--zoom 2.6 --look 0.78 --wind 0.3` |
| `light-off`, `light-on` | `--kind tree --preset elm --shed 0` / no extra flags |
| `posture-off`, `posture-on` | `--kind tree --preset apple --flexibility 4 --reaction 0` / `30` |
| `tree-lods` | `--kind tree --preset 0 --seed 7 --zoom 1.05` with `--lod 0` to `3` |
| `glow-willow` | `--kind tree --preset moon --scene night --zoom 2 --look 0.25` |
| `glow-orchid` | `--kind flower --preset neon --scene blacklight --zoom 1.3 --look 0.55` |
| `glow-bush`, `glow-grass` | `--kind bush --preset lantern --scene night`, `--kind grass --preset glow --patch --scene night` |
| `glow-fern-day`, `-dusk`, `-night` | `--kind fern --preset ember --zoom 2 --look 0.3` with `--scene day`, `dusk`, `night` |
| `look-glassleaf-tree`, `look-glassleaf`, `look-glassleaf-night` | `--kind tree --preset glassleaf`; with `--zoom 2.6 --look 0.72`; with that and `--scene night` |
| `look-palm`, `look-fern`, `look-lily` | `--kind palm --preset sunset --zoom 1.6 --look 0.7`, `--kind fern --preset flame --zoom 2 --look 0.3`, `--kind flower --preset opal --zoom 2.4 --look 0.8` |
| `look-scarab`, `look-grass`, `look-spruce` | `--kind bush --preset scarab --zoom 2.4 --look 0.6`, `--kind grass --preset aurora --zoom 2.2 --look 0.4`, `--kind conifer --preset crystal --zoom 3 --look 0.12` |
| `skins` | the `swatches` test: `bark-smooth`, `-scales`, `-striped`, `-crystal`, `-spiral-ridges` side by side, each 256 pixels high |
| `organs-lantern`, `organs-finger`, `organs-thorn` | `--kind tree --preset lantern --scene dusk`, `--kind tree --preset finger --scene night --zoom 1.3 --look 0.6`, `--kind tree --preset thorn` |
| `organs-strands`, `organs-hairs`, `organs-thorns` | `--kind tree --preset lantern --zoom 3 --look 0.12`, `--kind tree --preset finger --zoom 2.4 --look 0.25`, `--kind tree --preset thorn --zoom 2.6 --look 0.3` |
| `crown-shade` | `--kind bush --preset berry` without and with `--crown-shade 1`, each shrunk to 800×450, side by side: 1600×450 |
| `collision` | `--kind tree --preset oak --collision-leaves --show-collision`, shrunk to 800×450 |
| `broken` | `--kind tree --preset oak --no-ui --wind 0` without and with `--broken 0.35`, each shrunk to 800×450, side by side: 1600×450 |
| `age` | `--kind tree --preset oak` and `--kind conifer --preset scots`, each `--no-ui --wind 0` with `--age 0`, `0.35`, `0.7`, `0.85`, `1`; columns 400–1200 of each, shrunk to 320×360, two rows of five with the age under each: 1600×760 |
| `remains` | `--kind tree --preset oak` with no `--remains`, then `stump`, `felled`, `fallen`, each shrunk to 800×450, laid out 2×2: 1600×900 |
| `remains-years` | `--kind tree --preset oak` with `--remains stump --face broken`, `--remains stump --years 1`, `--remains stump --face broken --years 8`, `--remains felled --years 0.5`, `--remains felled --years 3`, `--remains fallen --years 10`, each shrunk to 533×300, laid out 3×2: 1599×600 |
| `organs-tips` | the Finger tree's parameter file (`export --save-params`) with `organs.tip.kind` set to `Orb`, `Bulb`, `Pod`, `Cap`, `Bell`, `Blossom` (size 0.5 to 0.6, width 0.8 to 1.0, `organs.fringe.density` 0), each `--params file.json --glow 0 --zoom 2.0 --look 0.72` |
| `compound-leaves` | `--kind tree --preset ash`, `rowan`, `locust`, `chestnut`, each `--no-ui --wind 0 --zoom 3 --look 0.75`, shrunk to 800×450, laid out 2×2: 1600×900 |
| `seasons` | `--kind tree --preset oak` and `--kind bush --preset dogwood`, each `--no-ui --wind 0` with `--season summer`, `autumn`, `winter`, shrunk to 533×300, laid out 3×2: 1599×600 |
| `recipes` | `--kind recipe --preset 0` to `7`, each cropped to columns 320–1280, shrunk to 480×450, laid out 4×2 with its name under it: 1600×750 |
| `hedges` | `--kind bush --preset "privet hedge"` and `"hornbeam hedge"`, each `--no-ui --wind 0 --zoom 1.6 --look 0.5`, shrunk to 800×450, side by side: 1600×450 |
| `christmas-tree` | `--kind conifer --preset christmas --no-ui --wind 0` in `--scene day` and `twilight`, columns 400–1200 of each side by side: 1600×900 |
| `christmas-tree-snow` | the same two with `--snow 0.6` |
| `recipes-night` | `--kind recipe --preset 0`, `1`, `5`, `7` with `--scene night`, the same crop, one row of four shrunk to 1600×375 |

- The first eight and the first four glow pictures stay at 1600×900. The wood, bark,
  grass, light, posture, glow fern, look and organ pictures are shrunk to 800×450.
- `--preset` takes the first preset whose name contains the word: `willow`, `berry`,
  `fern` and `grass` are the old presets, the glowing ones are `moon`, `lantern`,
  `ember`, `glow` and `neon`, the ones with a look `glassleaf`, `flame`, `opal`,
  `scarab`, `aurora`, `crystal` and `sunset`, the ones with organs `lantern`, `finger`
  and `thorn`. `lantern` is the Lantern-berry bush with `--kind bush` and the Lantern
  tree with `--kind tree`.
- `organs-tips` is columns 480 to 1280 of each of its six renders side by side, each
  shrunk to 400×450.
- `tree-lods` is the middle 520 pixels of each of its four renders side by side, shrunk
  to 1040×450.
- Stitching needs an image library. `/usr/bin/python3` has Pillow on this machine; the
  Homebrew Python does not.

## Rules that must not break

1. **Nothing floats.** No part of a plant may come off it, in still air or wind, at any
   level of detail. `nothing_floats` and `levels_of_detail_are_the_same_plant_with_less`
   in `crates/verdant-plants/tests/generate.rs` enforce it. In practice:
   - Leaves, blossoms, fruits, sprigs and cones sit at a joint of the tube they grow
     from, never between two joints. Wind bends a tube joint by joint.
   - Whatever is attached shares the wind phase of what it is attached to. A branch gets
     its own phase only where it leaves a part that does not sway.
   - A branch is drawn no thicker at its foot than the wood it leaves (`Branch.collar`
     in `woody.rs`). One that left the narrowing last stretch of its parent was a
     sleeve around the parent's tip and touched nothing.
   - A piece that lies wholly inside the plant's wood does not count as floating
     (`buried` in the tests): a twig starts on the axis of its stem, and a coarse level
     can leave a short one sealed in there, where nobody sees it. Building such a twig
     only when it shows was tried and dropped: at full detail it does come out of the
     stem, and only the simplified meshes stop crossing. `loose_pieces_are_found` checks
     that the exception does not hide a piece that really came off.
2. **Same seed, same plant.** Generation is deterministic (`same_seed_same_plant`).
3. **Every level of detail is the same plant.** Lower levels leave parts out; they never
   move a branch. See the next section for how that is kept.
4. **Old parameter files load.** Parameter structs are `#[serde(default)]`; a new field
   needs a default that reproduces the old behaviour.
5. **A new feature changes no old plant.** `presets_are_what_they_were` holds every
   preset to its stored hash. Glow was added under it: a plant with glow off has the
   same meshes, textures and export as before glow existed.

## Random numbers

The shape of a plant is the order in which random numbers are drawn. Anything that
changes how many are drawn, or in what order, changes every plant.

- Each child branch gets `r.fork()`, so what happens inside one branch does not disturb
  its siblings.
- A part left out of a level of detail is still grown, with the builder muted
  (`Builder::mute`), so the numbers stay in step. A muted builder hands out a scrap
  mesh that builds nothing (`MeshData::discards`): its primitives return at once and
  `vertex` returns 0. So growth code must never read a mesh back (a vertex, a count,
  `positions.len()`) to decide anything: in a muted stretch or a throwaway pass that
  mesh is empty.
  A new primitive starts with the same check. `MeshData::leaf` is the one that answers:
  it returns the length the full plant's leaf has, as the weight of a flower head on it
  is reckoned from that in every pass.
- `woody.rs` grows a plant up to six times from clones of the same generator. The
  passes stay in step only because each draws the same numbers in the same order.
- Light changes how long a twig grows, and length used to decide how many children a
  branch has. Whether a child exists is therefore decided on `Branch.nominal`, the
  length before light, and a shed twig is still grown, muted. Never let a value that
  differs between passes decide how many numbers are drawn.
- When a new option needs a random number, draw it for every option and ignore it where
  it is not used. `Phyllotaxis` does this so that `Spiral` plants did not change.

## How woody plants are built

`crates/verdant-plants/src/plant/woody.rs`. Each pass grows the whole plant; `Known`
carries what the earlier passes found into the later ones. A plant with `leaf_stalk` is
grown once more before the last pass, with its final thickness and weights, to find its
buds (`Grown::sites`).

1. **Light, twice** (skipped when `light` and `shed` are 0). The first pass records
   where the foliage is; `light.rs` turns that into the light on every twig, which
   sets its vigour and which twigs are shed. The second pass grows the plant with
   those and gives the canopy the final passes bend towards.
2. **Forks.** How the plant branches: for each branch, where its children leave and how
   much leafy twig each feeds (`Load::forks`, `Load::pipes`).
3. **Weights.** With the final thickness known, the mass each branch carries and
   where it pulls (`Load::mass`, `arm`, `reach`), and the area it holds into the wind
   (`Load::drag`, `lever`). This pass also measures the widest swing of any part
   (`Grown::swing`), which the final pass scales the sway weights by.
4. **Final.** Branches sag under that weight, less what reaction wood holds, and the
   mesh is built.

Wind, inside those passes:

- Swing is worked out in metres per joint (`Branch.sway`, `Branch.tilt`) and turned
  into a 0 to 1 weight only when written to a vertex (`Grower::sway`), by dividing by
  the reference swing: 1.25 × the widest found. It is clamped to the reference at
  joints, so a leaf and its joint clamp together.
- `build()` returns bend and sway in metres; `grow()` in `mod.rs` divides by the
  plant's height.
- No stem swings: its deflection is the plant's `bend` (for a bush, the mean over its
  stems). Bush stems used to keep their swing as well, which moved them twice as far.
  Branches leaving a stem get a phase of their own.
- A joint's swing is the sum of the capped turns of the stretches before it, so no
  stretch is drawn out by more than `FURTHEST` of its length. Capping the total swing
  alone let thin tips jump by up to 0.9 of a segment.
- Shedding (`shed_bare_branches`) drops a branch only when every twig under it fell. A
  branch that never had a twig stays, and holds up what it grows from.
- Muting nests (a shed twig inside a branch a level of detail leaves out); `Grower`
  counts it in `muted`. Do not call `out.mute(false)` directly in `woody.rs`.

Thickness comes from `Taper` in `crates/verdant-plants/src/plant/mod.rs`. Only the trunk
radius at the ground is a parameter:

- Leonardo's rule at each fork: cross-sections leaving add up to the one entering.
- Pipe model: a fork shares the cross-section by the leafy twig length each side feeds.
- Even strength (Metzger) below the first fork: r³ grows with the distance to where the
  load pulls.
- The wood's strength is only a lower limit and rarely decides anything.

Stems that can stand: `generate` measures the full plant (`Stature::of`, kept in
`Plant::stature`) and grows it again with a thicker `trunk_radius` if its stems fall
short of `LEAST_PIPE`, `LEAST_BUCKLING` or `LEAST_GALE` (`Plant::stouter`, up to
`STOUTER_ROUNDS` times). Trees, bushes, conifers and palms; recipe plants are measured
and left alone, since a recipe has no trunk radius.

- No preset at its own age may fall short: `stouter` must return `None` for it, or
  its hashes change. `stems_stand_by_what_they_carry` checks both that and the limits
  at every age. Lower a limit before you let a new preset break it, or thicken the
  preset.
- `cargo test --release --test generate stature_report -- --ignored --nocapture`
  prints the table (`VERDANT_AGES`, `VERDANT_SEEDS`, `VERDANT_PRESETS` narrow it).
  Run it before changing a limit, a drag coefficient or `WIND_PRESSURE`.
- The thinnest presets at their own age, seeds 1, 7 and 23: linden 1.62e-4 m² of
  stem per m² of leaf (limit 1.3e-4); hazel and spindle 2.6 times below buckling
  (limit 2.2; Norway spruce 2.5 at ages 0.1 to 0.3); dog rose breaks at 19 m/s at
  age 0.3 (limit 18).
- Radii are measured a tenth of the way up a stem (`Stature::MEASURED_AT`). At the
  ground the foot swells to about 1.8 times the parameter, which would flatter every
  number.
- The measured radius is not the parameter: an oak's is about 1.8 times its
  `trunk_radius` a tenth up (measured on the first oak; the present one's is 1.25
  times), because the bole widens towards the ground (Metzger),
  and more under a very thin one (a 1.6 cm radius draws a 10 cm stem).
  `stouter` scales the parameter by the ratio it lacks and relies on the next round
  to correct the rest. Do not set the parameter from the measured radius: that
  overshot by 66%.
- Leaf area is card area, several times a real crown's (the beech has a leaf area
  index near 18), so `LEAST_PIPE` is calibrated on the presets and is below the few
  1e-4 of sapwood alone that measured trees have.
- Lower levels are not measured: `at_lod` copies the full plant's `stature`.
- At the buckling limit a trunk's own frequency falls only with 1/√height, whatever
  the wood. A slow `wind.rate` therefore needs a very tall tree: the 15 m whip of limp
  wood that `wind_moves_a_plant_by_its_size` used to grow is now thickened 8 times
  and follows the wind, and the test grows a 60 m tree for a rate under 0.9.
- `Stature::thickened` is what `stem_summary` in `main.rs` reports. A trunk slider
  below the limit changes nothing but that line.

Conifers (`conifer.rs`) use the same `Taper` with one fork per ring of branches. A
conifer branch swings in proportion to its length (`FULL_SWAY_LENGTH`): with one swing
in metres for every branch, the short upswept branches of a cypress were thrown through
the trunk, which counts as floating once the trunk of a low level encloses them.

The beech brought three things (all last in their lists or off by default):

- `LeafShape::Toothed` is a broad leaf with eight straight vein pairs and a tooth at
  each vein's end. Its spray is not the other shapes' spray: a brown zigzag shoot
  (`toothed_shoot`, `toothed_node`, `toothed_twig`) with the leaves alternating on
  two sides, each sized from the gap between nodes so that two leaves of one side do
  not touch. `spray_leaves` also returns how far up the shoot a leaf sits, and
  `leaf()` shades by it: the lowest leaves darker than the leaf colour, the last
  ones most of the way to the accent. The other shapes' sprays keep their numbers.
- `BarkStyle::Wrinkled` is smooth skin with fine creases across the stem, a few
  longer folds and small dark scars. Its glow range sits high (0.62 to 0.78): the
  skin's heights are all near 0.8, and the range of a deep-furrowed style lit none
  of it (`every_skin_has_relief_and_cracks_to_light`).
- `WoodyParams::young_wood` (0 by default) draws the last order of twigs as a part
  of their own, `twigs`, in smooth bark mixed towards `SHOOT_BROWN`. At 0 they stay
  in `bark` and no old tree changes. `PlantLook::of` already keeps a gradient off
  `twigs` (the pine's rule).

The hornbeam brought one more shape and a paler skin:

- `LeafShape::Pleated` (last in the list and in `BROAD`) is the toothed leaf's
  relative: an oval on a rounded base with twelve vein pairs (`PLEATS`), a large
  tooth at each vein's end and two small ones between. `pleat()` gives the phase
  between two side veins, and `leaf()` uses it to fold the blade: colour 20%
  lighter on a ridge and darker in a furrow, the same wave in the height map.
  `LeafShape::zigzag()` says which shapes draw the brown zigzag shoot with fresh
  leaves at the tip (`Toothed` and `Pleated`); `spray_leaves` returns a fourth
  number for it, the point's place within its leaf. No other shape's picture
  changes (`presets_are_what_they_were`).
- `BarkStyle::Fluted` keeps its ridges in the height map and lost most of them in
  the colour: grooves a quarter darker (they were 45%) under pale streaks along the
  stem. Hornbeam skin is one silver grey over ridge and groove; the old colour
  drew a black-and-grey striped trunk. Only the hornbeam uses the style.

The linden brought the heart:

- `LeafShape::Heart` (last in the list and in `BROAD`, a zigzag shape) is as wide
  as long. Its outline is measured round the joint of stalk and blade: full length
  towards the tip and nothing at the notch, so two lobes hang past the joint.
  `HEART` says how far they hang, how far the abrupt tip is drawn out, how wide
  the blade is and how long its stalk on a shoot. One lobe is a tenth larger, the
  one towards the base of the shoot. The edge is a fine saw. Three vein rays a
  side spread from the joint, the first sends branches to the edge, and side
  veins leave the upper midrib; the finest are drawn at a third of the midrib's
  width, because a small-leaved lime's are faint.
- **A heart shoot has a layout of its own** in `toothed_shoot`, `toothed_node` and
  `spray_leaves`. Every leaf hangs out on a stalk 0.3 of its length at about sixty
  degrees, so the blades stand clear of the twig and of each other, the twig is
  thin, red and turns half as far, and stalks and blades vary a little from leaf
  to leaf. The leaf length follows from the count in closed form: 0.18 of the
  card at eight leaves, 0.126 at twelve. The first card had eleven leaves at a
  fifth of the card each, with no stalks: they overlapped by two fifths, and a
  reader set the card beside a photograph of a shoot and saw nothing alike.
  Compare the card itself with a photograph of a shoot, not only the crown.
- What the descriptions say (Trees and Shrubs Online, the Bavarian forestry
  institute's *Winterlinde* report): blade 3.5 to 7 cm long and as wide,
  asymmetrically heart-shaped at the base; twigs 1.3 to 3.5 mm thick and shining
  red in the sun; leaves and branches strictly in two rows, on zigzag shoots that
  form flat fans; pyramidal young, egg-shaped later, a dense wide dome when old
  and in the open; blossom of 5 to 8 held up above the leaves; sprouts on old
  trunks. The model has no trunk sprouts and no blue-green leaf underside.

The alder brought the notched racquet:

- `LeafShape::Notched` (last in the list and in `BROAD`, a zigzag shape) is 0.84
  as wide as long and widest at 0.6 of its length. The base is a straight wedge,
  the broad end is blunt with a small notch (`NOTCH`) where other leaves have a
  tip. Seven straight side veins a side (`NOTCHED_VEINS`) run to a wavy edge: a
  shallow lobe at each vein's end and small teeth between. The side veins are
  drawn 2.5 times finer than the midrib and the blade folds along them an eighth
  as deep as a hornbeam's (`pleat` takes the veins now). At a third as deep the
  leaves in the crown read as striped hornbeam leaves.
- **Stalked shoots are one layout for two shapes.** `stalked(shape)` gives the
  heart and the notched leaf a `Stalked`: stalk length, twig width, how far the
  twig turns at a leaf, how close two leaves of one side sit (`fit`) and the
  twig's colour. The heart's numbers are the ones it had, so the linden's card
  is the same picture. An alder's stalk is a quarter of the leaf, its twig is
  3.2 mm thick, nearly straight and brown, and its leaves overlap a little
  (`fit` 0.8): at 0.96 the card of seven was mostly air beside a photograph of a
  shoot. Leaf length on the card: 0.231 at seven leaves, 0.172 at ten.
- What the descriptions say (Trees and Shrubs Online, Wikipedia, Oregon State,
  Virginia Tech, the Woodland Trust, Aas in LWF Wissen 42, USDA Silvics): leaf
  4 to 10 cm, obovate to nearly round, tip rounded or notched and never pointed,
  wedge base, doubly toothed and lobulate, 7 or 8 vein pairs, stalk 1 to 2.5 cm,
  dark glossy green, falls green; leaves alternate; twigs sticky and green at
  first, then brown and reddish towards the tip, with stalked purple buds; a
  trunk that runs straight to the top of a narrow cone, level side limbs, an
  arched crown of crooked limbs when old; dark bark that breaks into small
  plates, smooth and green-brown when young; cones 1 to 2 cm in clusters of
  three to eight, on the tree all year. The model has no catkins, no stalked
  buds, one bark at every age and no paler leaf underside.
- `BarkStyle::Plated` (last in `ALL`, past the nine a random recipe picks from)
  is the alder's bark: fissures wander up the stem (a ridged `fbm`, 11 by 3)
  and the ridges between them are cracked across into plates, the cells of
  `facets` on a net of 20 by 6 with a bent, ragged edge. A plate has its own
  shade and thickness, stands off the stem at one end, and parts from its
  neighbours by a hairline or a gap. `Furrowed` drew a smooth dark column and
  `Scaly` round blobs with dark outlines, neither like the photographs. A first
  try with rows of plates in straight columns read as brickwork: the plates
  must come from an irregular net.
- `WoodyParams::young_bark` (0 by default, 0.04 on the alder; "young skin below
  (m)" in the editor) is the stem radius below which wood still wears its
  smooth young skin: olive brown, glossy, dotted with pale lenticels
  (`young_skin` in `texture.rs`). `TextureSpec::Bark` carries it as `youth`.
  The bark breaks through as the stem thickens, first along its own furrows
  (its lowest heights) and in patches, and is whole at three times the radius.
  The trunk's radius sets the "bark" part's `youth`, so a tree's bark ages
  with no step. A limb thinner than twice the radius goes to a part of its
  own, "young bark", all skin, on a tree whose trunk has bark. Before this
  every tree wore one bark at every age and a sapling alder had an old tree's
  plates. At 0 the texture, the parts and the roughness are bit for bit what
  they were (`bark` returns before it draws any skin). A plant that needs
  smooth young stems (the cherry, poplar saplings) sets this one number.

The Lombardy poplar brought the rhombic leaf and the netted bark:

- `LeafShape::Rhombic` (last in the list and in `BROAD`, a zigzag shape) is 0.94
  as wide as long and widest at 0.31 of its length (`RHOMBIC`): a wedge base
  that rounds into the widest place, then a taper drawn hollow into a long tip,
  with seventeen blunt teeth a side past the corner. Its first drawing had
  straight sides and sharp corners and read as a triangle. Its `Stalked` shoot
  is straight and yellow-brown (`POPLAR_SHOOT`), with stalks 0.6 of the blade
  and `fit` 0.82. At `fit` 0.62 the leaves of one side overlapped, and where two
  overlap the nearer one cuts a straight edge into the other: every leaf on the
  card had a corner missing. Look at the card, not only at the tree.
- A zigzag shoot now draws up to twenty leaves (`spray_count`, was fifteen), for
  the old poplar's card. No other preset asks for more than thirteen.
- `BarkStyle::Netted` (last in `ALL`) is black poplar bark: two families of
  ridges lean across the stem, one twice as steeply as the other, and both
  wander (`fbm` 3 by 4). The height is the higher of the two, so the ridges run
  into each other and part again, and what neither covers is a lens-shaped
  furrow. Eight ridges round the stem, cracks along the ridge tops (a ridged
  `fbm`, 28 by 4), grain 72 by 9. The slants are whole turns per tile (2 and
  -1), which keeps the picture tiling. With five ridges and a furrow below 0.42
  of the wave the furrows were dark diamonds a hand wide: black poplar furrows
  are slits. `Furrowed` on the same trunk was a blur beside the photographs.

The wych elm brought the oblique leaf, the ridged bark and limbs that outgrow
the trunk:

- `LeafShape::Oblique` (last in the list and in `BROAD`, a zigzag shape) is 0.56
  as wide as long and widest at 0.56 of its length, with a tapering point, a
  double saw edge (fifteen large teeth a side, three small ones to each) and
  fifteen vein pairs (`OBLIQUE_VEINS`). Its base is lopsided: the half towards
  the shoot tip starts at 0.02 of the length and rounds over the stalk, the
  other half at 0.1. `spray_leaves` mirrors the leaves of one side so the long
  half always faces the tip, lays them close along a nearly straight twig
  (`toothed_node` turns it 0.008 a leaf, a beech's 0.022) and draws the lowest
  at 0.58 of the last ones' length. `toothed_shoot` gives this shape a `reach`
  of 5 and a longest leaf of 0.38 of the card (others 2.9 and 0.36), so the
  leaves overlap their neighbours as an elm's do. Its first card had small
  leaves far apart on a thick zigzag twig and read as a hornbeam.
- A zigzag shoot now draws up to twenty-six leaves (`spray_count`, was twenty),
  for the old elm's card. The editor's slider follows.
- `BarkStyle::Ridged` (last in `ALL`) is old elm bark: thirteen ridges round the
  stem that wander together (`fbm` 3 by 2) and weave past each other (7 by 5).
  The fissure between two ridges widens, pinches shut and opens again (`gap`),
  so ridges run together for a stretch. Each ridge is cracked across into five
  flakes a tile at its own heights; a flake has its own shade and thickness
  (`noise` at the flake's cell), lifts towards its upper end and breaks off
  there over a crack. Its first version took the higher of two leaning wave
  families, as `Netted` does, and was nearly all ridge with lens-shaped pits.
  The second had smooth lips for flakes and read as ribbons of wood grain.
- A `Ridged` tree's young skin is grey (`SKIN_GREY`); every other style keeps
  the olive skin. `bark` picks the colour by style, so no preset changes.
- `WoodyParams::limbs` (1 by default, "limb length" in the editor) multiplies
  the length of the branches that leave the trunk and of no others. Over 1 the
  limbs outgrow a short trunk, which then reads as a stem that parts low into
  its limbs. Without it a tree here is a leader with side branches, and no
  setting of `branch_start`, `branch_length` or `leader` forks it.

Pines, gaps, hanging shoots and stubs came later (`ConiferParams::habit`, `gaps`,
`hang`, `stubs`, `needle_shape`; all off by default):

- `ConiferHabit::Pine` goes to `pine()`, a builder of its own: crooked trunk, limbs
  that fork into shoots, tufts (`tuft()`) at the shoot joints. Whorled conifers never
  reach it, so it is free to draw numbers in its own order.
- Gaps and stubs draw from a second generator (`RAGGED_SEED` xor the seed), not from
  the branch's, so a tree with them off draws exactly what it did. Hanging draws one
  more number from the branch's generator per sprig, only when `hang` is above 0.
- A lost branch is grown muted, a dead one is grown with its sprigs and cones muted;
  `out.mute(muted)` puts back the level's own muting afterwards.
- The branch strength sum in `build()` is written out, not a call to `strong()` (which
  `pine()` uses). Moving it into the function changed the rounding and with it every
  old conifer's stored hash; the same code compiled in another place is not
  necessarily the same numbers.
- The textures are `LeafShape::Shoot` (side twigs with needles leaning forward; a
  needle counts only where it projects onto its twig, or the ends grow blobs) and
  `LeafShape::Tuft` (34 needles fanning from one root).
- `real_needles` (single needles, the Scots pine) gives every shoot 9 joints instead of
  3 at every level, so all levels are one plant; the joint step and the turn per step
  are scaled so that 3 joints draw exactly the old numbers. On the full level only
  (`Builder::is_full`), the tufts are grown muted and `Brush::whorl` sets needles
  (`LeafShape::Needle`) round joints 3 to 8 of each shoot (bare below), the last two
  joints of each limb and the leader's top, and grows the candelabra forks (`fork`, one
  at joint 3 by chance, two at joint 6, `YEAR_JOINTS`) with brushes of their own. The
  needles and forks draw from `NEEDLE_SEED`, a generator no other level touches; the
  kink at each year joint draws from the limb's generator at every level, so all levels
  keep one shoot. The full level is about 200 000 triangles against 9 100 for level 1;
  the `forest` example's taiga switches the needles off (with them on it ran for more
  than ten minutes instead of under one).
- From a distance the full level reads thinner than level 1's tufts (thin blades
  against a filled card); longer, denser and wider needles (0.56 of the sprig size, 20
  per joint, aspect 0.045) brought it close.
- Single-needle shoots and forks are the part `twigs` (`TWIG_COLOR`, scaly grey-brown):
  in the wood group for glow and mass, but `PlantLook::of` drops the gradient for it,
  so the Scots pine's orange stays on the limbs and trunk. A darker grey read black
  under the needles; 0.6 albedo reads as lichen grey.
- The `LeafShape::Needle` texture holds `NEEDLE_SHADES` (6) needles side by side
  (fresh, silvery, pale, dark, yellowing, dead); each needle picks one through
  `Leaf::u_range` (`needle_shade_u`, weights in `needle_shade`). The fresh shade is
  mixed halfway to `YOUNG_NEEDLE` (a vivid green, no yellow) and dominates the shoot's
  end; yellowing and dead are 0 over its newest `NEEDLE_NEW` (0.4) and most at the
  oldest joint (`new_needles_are_never_yellow_or_brown`).
- The lower levels' `LeafShape::Tuft` texture shades each of its 34 needles by its
  age (`tuft_needle`, `tuft_texel`): the middle of the fan, pointing on along the
  shoot, is this year's (brighter, and halfway to `YOUNG_NEEDLE` on a green tuft),
  the sides older and darker, the very edge yellowing a little. Only a green colour
  is shifted towards green (`green` in `tuft_texel`): a withered tuft uses the same
  texture in rust and must stay brown
  (`a_tufts_young_needles_are_greener_and_withered_ones_stay_brown`). The stored
  hashes cover the full level's textures only, so this changed none of them.
- The Norway spruce's trunk is 0.36 m at 20 m: at 0.3 it stood only 2.8 times below
  buckling, and `trunks_stand_well_below_their_buckling_height` wants 3.

The silver fir brought flat sprays, a crown whose top goes flat, the checked bark and
upright cones (`ConiferParams::fan`, `lift`, `nest`, `young_bark`, all 0 by default;
`LeafShape::Comb`, `BarkStyle::Checked`, `ConeShape::Upright`):

- `fan` turns each joint's pair of sprigs into a pair of side branches in the branch's
  plane. A side branch is as long as the branch has grown past its joint (`FAN_GROWTH`,
  at most `FAN_LONGEST`), so a tier is a triangle of wood with its needles in the outer
  shell.
- The fir's card (`LeafShape::Comb`) is the end of a branch, twigs and all, so it is
  placed as one and never as a leaf. One sprig closes each side branch and carries on
  from its wood; behind it up to `FAN_PAIRS` pairs of smaller ones (`FAN_SIDE`) fork
  from the wood at `FAN_FORK` degrees, `FAN_PAIR_STEP` of a sprig apart, as the card's
  own side shoots fork from its twig. The branch itself bears `FAN_AXIS` more behind
  the sprig at its end, at joints. All lie in the plane of the spray: a sprig rolls
  about its length by `FAN_ROLL` at most, and by `FAN_SUN_ROLL` more above `FAN_SUN`
  of the crown, where a sun shoot's needles stand up round it. The first placing
  hung two sprigs at each of three places along the side branch, one of them stood
  on edge so that the tier showed from the side: with a card that draws its own
  twigs that read as leaves on a stick, and half of them showed their pale backs.
- What shows a tier from the side now is its fall, as on the tree. The branches of a
  ring leave within `FAN_SPREAD` of one angle, each side branch sags by its own share
  of `FAN_SAG_SPREAD` and no more than `FAN_DROP` metres in all, and a sprig that
  forks falls by `FAN_FALL` for each radian it turns. The young fir hangs its branches
  nearly as far as the mature one (`droop` from 0.9 of the preset's): at 0.3 its
  tiers were level lines with sky between them.
- Sprigs are life-size: with `FAN_LIFE` the mean sprig at the foot of the crown is
  `sprig_size`, the 55 cm the card was measured at. A sprig is no longer than
  `FAN_YOUNG` times its branch, or the year-old branches under the leader carry four
  years of shoot.
- A side branch's wood is `FAN_WOOD` of its branch's thickness and 12 mm at most, and
  falls no more than `FAN_DROP` below where it leaves by its sag. A sprig crosses that
  wood with the middle of its foot edge, between the spike's two ends, and wind does
  not move the three alike: where a vertex stands low and sways far the shader bows
  its path (`over` in `wind_offset`), which is not linear along a spike. On a side
  branch 2.1 m long that hung from 2.2 m to 0.9 m the sprig came 2.5 mm off a spike
  1.3 mm thick there. Thicker wood and less fall only made that rarer, so
  `triangles_touch` now also joins two triangles whose edges pass within the
  tolerance (`segments_apart`); before, the tolerance held for corners only.
- A young fir has 1.8 times the side branches to the metre (`sprig_density` in the age
  arm) and an old one 0.9: a young branch is needled to the trunk, and the young tree
  has triangles to spare.
- The top is measured against photographs of tops (the rule for every plant: compare
  the leader, the top rings and the tip's thickness with a photo of a real top, and
  each feature's size with the others). The first top had a trunk 2 to 14 cm thick
  at its tip, half a metre of it bare over the top ring, a tuft of four four-year
  sprigs for a leader and top branches a third as long as the photographed ones.
  - The trunk ends as thick as a shoot (`FAN_LEADER`, 4 mm radius) and a branch takes
    of its cross-section by the square of its reach (`FAN_PIPE`), so the trunk thins
    over the whole top: 1 cm at the tip and 3 cm 1.3 m below it on the young tree.
  - The top ring leaves one leader's length below the tip, and the leader is one
    shoot of a year from that ring to the tip (`shoot`): a strip of the card's last
    year (`FAN_SHOOT_U`, `FAN_SHOOT_V`, through `Leaf::v_range`), laid piece by piece,
    two crossed. A sprig card there would be four years of shoot on a shoot of one.
  - A branch is as long as its years allow (`FAN_YOUNG_REACH`): its first shoot is 0.7
    of the leader, each later year adds 0.45 of the leader's growth. The crown then
    reaches 0.55 to 0.6 of its depth one to three metres down, as photographed (0.65
    three rings down, 0.47 lower). At 0.65 for every year it reached 0.8.
  - The branches of the top `FAN_SHOOTS` rings are shoots too: one in the first year,
    a leading shoot with a pair of side shoots in the second (the card's own fork).
    From the third ring down a branch ends in a sprig, and its wood is the shorter
    by the sprig's length.
  - Young branches stand up beside the leader (`FAN_RISE`: 25 degrees more at the top
    ring, 1/e of it eight rings down) and none stands higher over the tip than
    `FAN_OVERTOP` of its length, which matters on the old tree.
  - As the top goes flat the leader grows less (`FAN_SLOWS`): the rings crowd under
    it, 7 cm apart at the top of the oldest tree where the young one's stand 40 cm
    apart. The top branches then reach `nest² × FAN_FLAT` of the lowest ring's reach.
  - The preset has 46 rings of five (it had 32 of six): 49 cm apart on the mature
    tree and 28 cm on the 6 m one. The growth accounts give 40 to 63 cm of height a
    year at the most; no source gave a leader's thickness, and the proportions of
    the top are the photographs'.
  - A bearing branch has up to three cones at a joint, in a row along it
    (`FAN_CONE_GROUP`); half the branches of the cone zone bear none.
  - The trunk has at least eight joints and a branch starts nearer its axis
    (`FAN_TRUNK`). Wind bows a trunk joint by joint: at detail 0.4 the top joint was
    6.5 m long, its middle stood 2 cm off the curve its branches follow, and the
    trunk there is now 3 cm thick. A thick top hid that.
- `FAN_BETWEEN` short shoots grow between two rings (a fir's weaker branches between
  its whorls). They are spikes with sprigs along all their wood, of no cluster, and are left out where
  cards or voxels draw the branches: drawn there, the voxel level kept three spikes
  with nothing to hold them (`voxels_are_the_same_plant_with_less`). The leader bears
  none, and between the two rings under it they are single shoots of a year.
- A fir's branches are three-sided tubes: the plates hide them.
- A side branch is a `spike` (`meshdata.rs`): three corners drawn to a point, three
  triangles where a tube takes nine. There are about 2 400 of them on the mature tree,
  and as tubes they were more than half its triangles. A spike is no tube: it has no
  path, so it adds its volume and no wind drag to `Stature`.
- `lift` raises the upper rings (by `tn^1.5`), `nest` keeps the top rings long and
  raises them again over the top `NEST_SHARE`: the "stork's nest" of an old fir, whose
  leader has slowed and whose side shoots have overtopped it. Age takes `nest` from 0
  to 0.9, late (`curved(.., 3.0)`), and `crown_shape` from 0.78 to 0.5. A
  young fir's branches are 1.4 times as long for its height as a mature one's: at 1.1
  the top third was rings on a pole.
- `young_bark` works as a tree's does: the trunk's bark is mixed with its young skin by
  the trunk's radius, branches thinner than twice the setting are the part
  `young bark`, and so is the trunk above the ring where it thins to that. The trunk
  is then two tubes that share a ring, and `Stature::of` follows the second for the
  stem's height. Measured on the lower tube alone, "a tenth of the way up" fell into
  the foot and the stem read 82 cm where it is 65.
- `BarkStyle::Checked` is `facets` on a net of 32 by 24, plates taller
  than wide, with a crack of its own width round each plate and `CHECK_RED` inside the
  open ones. Its young skin is `SKIN_SILVER` and its lenticels are drawn as resin
  blisters, a little darker than the skin.
- `ConeShape::Upright` stands a slim ellipsoid on the branch and takes only the rings
  above `CONE_TOP` of the crown, from nearer the trunk than hanging cones (`s > 0.15`).
  On a flat spray cones start at `FAN_CONES` of the branch, where it is needled, and
  come twice as often there. They stay on the branch's own wood: on a side branch
  they came off at the lower levels, which drop the spikes.
- `LeafShape::Comb` is the end of a side branch from above, drawn stroke by stroke
  (`comb_card` in `texture.rs`): a list of needles, twigs and buds built once from a
  fixed seed and found for each texel through a grid. A leading shoot of four years
  bears a pair of side shoots at each joint, and those grow on and fork every year
  (`comb_grow`), each by its own share, so no two sides are alike. The first cards
  were a ruled figure with three stubby pairs and read as an oak leaf from mid
  distance.
- Its figures are measured on a shoot photographed by a ruler, and the published
  ones give the needle (15 to 30 mm long, blunt, glossy above; the twig pale
  yellow-grey, the buds red-brown). Needles stand 70 degrees to their twig
  (`COMB_ANGLE`; the first cards leaned them 63 and 39), one every 2.4 mm on either
  side, up to 21 mm long and 1.4 mm wide, shorter at the foot and the end of a year's
  growth, with a rank of short ones lying forward over the twig. The band is 3.2 cm
  wide (3.4 on the photograph), and a line along the shoot is 0.65 needle 5 mm from
  the twig and 0.43 at 14 mm (0.68 to 0.73 and 0.27 to 0.49). Side shoots are 0.52
  to 0.66 of their year's growth and leave at 46 to 60 degrees. The twig is 2 mm of
  yellow-grey that darkens with age. Needles of the year are lighter and one edge of
  each needle is lit. A quarter of the card is needle. The first cards drew needles
  2 mm wide every 3.3 mm on a twig 5 mm wide, all one green.
- A needle 1.4 mm wide is under two texels of a 512 card of 55 cm, and the needles
  ran together into a ribbon. `LeafShape::fine` marks a picture of such strokes:
  `LeafShape::detail` draws it at twice the size asked for (1024 texels at the usual
  512), and `TextureData::levels` holds it drawn again at every smaller size down to
  32, where a shoot is the band its needles fill (`COMB_BAND`, three quarters of
  their reach). The viewer uses those as mip levels (`mip_chain_from`). Levels
  averaged from the picture turn needles and gaps into a grey that the cut-off makes
  speckle, and with the alpha nudge a blot. glTF carries the full picture alone.
- Far cards ask for a fine picture small, so they bake bands. Voxels read it at the
  size that shows the needles: from the bands they counted half as much again
  hidden, kept sparser cells and turned grey with the bark in them.
- One picture serves both faces. `LeafShape::pale_below` says how much whiter the
  viewer shows a face seen from behind (`WindUniform::look.w`, `underside` in
  `wind.wesl`): the wax bands under a fir's needles. It is the face's winding that
  tells, not its normal, which a crown rounds. glTF has no colour for a back face, so
  exports, cards and voxels do not carry it.
- `LeafShape::weight` scales `NEEDLE_KG_PER_M2` for the flat shoot (0.3): that figure
  is for a card that stands for needles all round a twig, and counted the fir's
  needles at 753 kg where one layer on a quarter of each card is 226.
- The fir's age arm sets `dead` and `withered` to 0.06 at most: an old fir loses its
  low branches whole and its top does not brown. With the general 0.15 and 0.2 its
  leaf mass fell from 639 to 581 kg between ages 0.85 and 1.

The European larch brought limp branchlets, the flaked bark and a small upright cone
(`ConiferParams::weep`, 0 by default; `LeafShape::Rosettes`, `BarkStyle::Flaked`,
`ConeShape::Egg`):

- `weep` shares the fir's rings a year apart, its thin leader and its young top
  (`yearly` in `build`), with strips and reaches of its own (`LIMP_*`). Every fir
  expression stays as it was written: the fir's snapshot lines did not change.
- The card (`LeafShape::Rosettes`, `rosette_card` in `texture.rs`) is a piece of the
  curtain under a branch: six branchlets leave the card's foot edge, which lies
  along the wood, and hang down the card with side twigs beside them. It reuses the
  fir's stroke list (`CombCard`, `card_hit`, `card_cells`), which now carries its own
  half width, needle width and band. The first card was one branchlet. A tree of
  those took 32,000 triangles and read thin.
- Its figures: needles of 28 mm by 1 mm (published 23 to 35 by 0.5 to 1), 28 to 38
  to a rosette (30 to 40), a rosette on a knob of 4 mm every 17 mm of twig, a
  branchlet that grows 8 to 11 cm a year, single needles at 50 degrees along the
  year's shoot, which is straw yellow, where older wood is grey-brown. A rosette
  seen from the side is a fan and one seen from in front a star
  (`ROSETTE_CUP`). A quarter of the card is needle, and `ROSETTE_WEIGHT` (0.2)
  counts it at 0.1 kg to the square metre of card.
- The first branchlet (`ROSETTE_STRINGS[0]`) hangs straight, bears no side twigs and
  has the card's first `ROSETTE_CLEAR` of the width to itself. `LIMP_WHIP` shows that
  strip from foot to bud and `LIMP_STRIP` its last year: a whip, a young branch and
  the leader are one more use of the same picture.
  `a_larchs_card_is_branchlets_of_rosettes_hung_from_its_foot` keeps every other
  stroke out of the strip.
- A branch of the top `LIMP_YOUNG` rings is a whip: `shoot` strips along its wood and
  a pair of side `whip`s at each joint. The trunk between those rings bears rosettes
  too, and `LIMP_BETWEEN` weak shoots. With three weak shoots to a ring the top was
  sticks beside a photographed one.
- An older branch hangs two pieces of curtain at each place along it (`curtain` in
  `build`), each `LIMP_BARB` degrees off the wood to one side, as the barbs of a
  feather, so that the pieces show a face from any side. A place
  lies between two joints and takes the sway of the wood there (`LIMP_JOINT` places
  to a joint). A side branch (`spike`) leaves each place, to one side and the other
  by turns, with pieces along it and a whip at its end.
- A piece is never cropped. Cut from its tip, the shorter branchlets came off the
  wood. A young branch hangs smaller pieces (`LIMP_GROWN`), needles and all, so
  its needles are 0.6 of their size there. That is a known shortfall.
- The wood between a branch's last curtain and its end bears rosettes (a `LIMP_WHIP`
  strip), and the end is a crossed whip. Without the strip the upswept branches of an
  old tree's flat top were bare wires with a tuft at the end.
- The branches of a flat top stand in the youngest rings and are long. A branch
  counts as old as its length makes it (`LIMP_YEAR`), so their curtains are full
  size.
- A branch is a three-sided tube as a fir's, a four-sided one from 1.5 cm at its
  foot and a five-sided one from 3.5 cm (`LIMP_ROUND`): a larch's wood shows
  between its curtains, and a thick three-sided branch was a prism at eye level.
- `BarkStyle::Flaked` (last in `ALL`) draws fissures along the ridge line of a
  stretched `fbm`, and the plate between two of them as `facets` at two sizes, long
  flakes with smaller ones over about half of them. A flake lifts towards its lower
  rim. `fresh` marks the flakes that have come off: `FLAKE_FRESH` there and
  `FLAKE_RED` in the fissures. Its young skin is `SKIN_BROWN`.
- `ConeShape::Egg` is an ellipsoid two thirds as wide as long, of three rings at
  full detail: two make a diamond of it. It takes every ring of the crown, from
  `s > 0.15` of the branch, and stands on the wood.
- The age arm follows the yield tables: 1.9 m at age 0, 5.2 m at 0.1, 11.7 m at
  0.3, 18.3 m at 0.5, 24 m at 0.7 and 32 m at 1. An old tree has a quarter more
  rings, longer curtains (`sprig_size` 1.25 times) and fewer of them
  (`sprig_density` 0.75 times), `dead` of 0.05 at most and nothing withered: a
  larch drops its needles each autumn, and brown curtains in an old top read as
  blocks. With the general old-age losses its needles fell from 83 to 58 kg
  between ages 0.85 and 1.
  `a_larch_grows_at_every_age_and_an_old_one_costs_little_more` holds height, reach
  and needle mass to growing at every step.
- Its trunk is 0.41 m at 24 m: at 0.38 it stood 2.9 times below buckling.

The Douglas fir brought fringed shelves, the corky bark and the soft shoot (`hang`
together with `fan`; `LeafShape::Brush`, `BarkStyle::Corky`):

- Its code runs only where `fan` and `hang` are both set (`FRINGE_*` in
  `conifer.rs`). The spruce's hanging combs take `hang > 0.0 && fan <= 0.0`. The fir
  and the larch draw the random numbers they drew: their snapshot lines did not
  change.
- A sprig turns down about its own width (`FRINGE_FALL`, 80 degrees at `hang` 1), the
  end one fully and the pairs behind it `FRINGE_SIDE` of that, the top of the crown
  `FRINGE_TOP` less. Its face still looks up and out. 65 to 69% of the needle area
  stands on edge, and 4 to 5% on the same tree without `hang`.
- `FRINGE_PAIRS` (5) pairs of sprigs stand behind the end of a side branch, a fir
  has three. With three the long side branches were bare sticks with a tuft.
- Curtains as a larch hangs them (`weep`) with this card were tried and dropped:
  23,390 triangles, and the tree read as a sparse larch.
- The card (`brush_card` in `texture.rs`) is 60 cm, so its needles are their true
  27 mm on the mature tree (`BRUSH_MM`). An earlier card was drawn at a smaller scale
  and showed them enlarged. A rank of needles stands to each side of the twig at
  `BRUSH_ANGLE` and a shorter rank lies over it (`BRUSH_OVER`). Buds are drawn to a
  point (`CombCard::bud`, 0 for the fir and the larch). The last year of the leading
  shoot stands alone in the middle of the card's end, inside `FAN_STRIP`, so the
  young shoots of the top are cut from the same picture.
- `BRUSH_WEIGHT` (0.35) counts 0.18 kg to the square metre of card: 0.3 of the card
  is needle, a needle weighs about 0.4 kg fresh to the square metre, and half as
  many again stand under those drawn. A mature tree bears 293 kg, where Gholz's
  equation gives about 410 kg fresh for a stem of 115 cm.
- `shoot` draws a shoot in pieces that meet edge to edge and no wood under them. A
  fir's side shoots and its shoots between rings are one piece. A Douglas fir's are
  two to four, since its young branches grow further in a year (`FRINGE_YOUNG_REACH`).
  A coarser level then kept a piece and left out the one that joined it to the trunk,
  and in wind the end of one piece and the foot of the next parted (their `limb`
  differs). A twig runs through each such shoot (`FRINGE_TWIG`). The 15-seed run at
  six levels found the first on seeds 2, 4, 8, 9, 11 and 12, and
  `every_age_holds_together` the second at age 0.2.
- Cones hang on the rings above `FRINGE_CONES` of the crown. They are the spruce's
  hanging cone: no three-pointed bracts, a known shortfall.
- `BarkStyle::Corky` (last in `ALL`) draws `RIDGES` ridges round the stem. A furrow
  is the gap between two ridges, and it opens and shuts along the stem, so furrows
  are long lenses and ridges run into each other. `CORK` colours the furrow walls.
  With ten ridges round the stem a mature trunk had planks 38 cm wide. A photographed
  trunk shows about a dozen ridges across its face.
- `young_bark` is 0.09: a stem up to 18 cm through wears the ash-grey skin whole and
  one of 54 cm none of it. At 0.045 a tree of 20 years, 22 cm through, wore cork. The sources give smooth grey bark
  with resin blisters for young trees and cork for mature ones.
- The age arm follows the third class of Bergel's yield table: 2.1 m at age 0, 6.8 m at
  0.1, 16.3 m at 0.3, 25.7 m at 0.5, 33.8 m at 0.7 and 41.4 m at 1. A young tree has
  two more branches to a ring, 3.3 times the sprigs along a branch and a fifth of
  the `hang`: a dense broad cone, as young trees in the open are. The old tree's
  branches are 1.08 times as long and droop 1.2 times as far. Without that it was
  narrower at age 1 than at 0.85 and had lost a third of its needles.
- `trunk_radius` grows on a curve of 1.1. With 1.5 the tree of 6.8 m needed a trunk
  1.46 times thicker than asked to stand.
- Its trunk is 0.62 m at 34 m: at 0.6 it stood 2.96 times below buckling. The
  conifer's height slider goes to 45 m for it.

The common juniper brought ascending limbs, the prickly shoot, stringy bark and
berries of two years (`ConiferHabit::Ascending`, `stems`; `LeafShape::Whorls`,
`BarkStyle::Stringy`, the part `unripe cones`):

- `ascending()` in `conifer.rs` builds the whole plant (`ASCEND_*`). `build()` and
  `pine()` run none of it, so the other conifers draw the random numbers they drew:
  the snapshot differs in the juniper's three lines alone. The new entries are the
  last of `ConiferHabit::ALL`, `LeafShape` and `BarkStyle::ALL`.
- Limbs leave the stem singly, each round it from the last by the golden angle,
  `whorls` times `branches_per_whorl` of them. A limb leaves at `droop` above level
  and ends `ASCEND_END` (12) degrees off upright. The lowest leave nearer level and
  are half as long (`ASCEND_SKIRT`), so the column is widest a quarter of the way up.
- The card (`whorl_card` in `texture.rs`) is the end of a branch with its own twigs.
  It stands as the end of a limb or of a twig, its foot on the wood. Several along a
  stick, as a fir's sprigs lie, read as leaves on a stalk. Nine sprigs in ten have no
  twig of their own and stand on the limb (`ASCEND_SESSILE`); the rest end a twig of
  0.3 to 0.7 sprig lengths, and the berries hang on those twigs.
- `shown` crops a sprig that is longer than `ASCEND_SMALL` of the plant, or than
  `ASCEND_UNDER.1` of the room between its foot and the top, to the card's tip at the
  card's own scale (`v_range`). A seedling's needles keep three quarters of a grown
  plant's length, and no card stands over the leader.
- The top: within `ASCEND_APEX.0` of the height the limbs and twigs steepen to 74
  degrees, limb wood stops at `ASCEND_UNDER.0` of the way from its foot to the top,
  and the stem thins to `ASCEND_TIP` over its last two sprig lengths. Before that
  the stem ended 11.8 mm thick; it ends 6 mm thick now.
- Short sprigs line the stem between the limbs (`ASCEND_LINING`, 40 to the metre).
  Without them the stem showed through the column from top to foot.
- The first `stems` limbs are stems of their own (`ASCEND_STEM`): upright after 0.3
  of their length, 0.5 to 0.84 of the plant's height, with sprigs from the foot.
- A berry is `MeshData::diamond`: six vertices, eight triangles. `MeshData::optimize`
  reorders vertices by first use, so a test that reads a berry's size takes the
  widest pair of its six corners. `ASCEND_UNRIPE` of the berries go to the part
  `unripe cones`, which counts as fruit in the mass and in the glow groups.
- An old plant loses limbs, and has dead and brown ones, a limb at a time anywhere
  in the column, the skirt least (`spared`). Dieback from the foot up
  (`conifer_dieback`) took the skirt, and the plant was narrower at age 1 than at
  0.85. Dieback from the top down (`dieback`) browned half the top's sprigs at age 1.
- A limb's end sprig draws its size and its turn before the limb's twigs draw
  theirs. Drawn after them, the fall of `sprig_density` with age re-rolled every end
  sprig, and seed 14 was narrower at age 1 than at 0.85.
- The age arm: 0.16 m at age 0, 0.73 m at 0.1, 1.29 m at 0.2, 1.86 m at 0.3, 2.99 m
  at 0.5, 3.97 m at 0.7 and 4.96 m at 1, for the published 15 cm at five years and
  150 cm at twenty. `trunk_radius` is a straight range from a ninetieth of the
  seedling's height: on a curve the young stems came out 1.3 to 1.6 times thicker
  than asked. Old limbs are 1.25 times as long and lean out (`droop` times 0.75),
  `gaps` rise by 0.15 and `sprig_density` falls to 0.6 of the preset's. With `gaps`
  plus 0.25 the old plant lost reach. With `sprig_density` at 0.7, three seeds in
  sixteen cost more triangles old than mature.
- The card is 20 cm, so its needles are their true 13 mm on the grown plant
  (`WHORL_MM`). Whorls of three stand `WHORL_PITCH` (5.75 mm) apart: old wood has
  lost needles, and a test that divides the twigs' length by the whorls wants 5 to
  10 mm. `CombCard::point` (0.3) narrows a needle to a spine from near its foot. The
  needles that turn their upper face to the eye show a pale band of wax
  (`WHORL_WAX`).
- `BarkStyle::Stringy` (last in `ALL`) draws `STRIPS` (40) strips round the stem,
  each a cell of a row, with a loose end and red-brown wood (`SKIN_RED`) where a
  strip has gone. `young_bark` is 0.012: a stem up to 2.4 cm through wears the smooth
  red-brown skin whole and one of 7.2 cm none of it.
- Its stem is 0.04 m at 4 m and stands 4.9 times below buckling. The panel has a
  slider for `stems` (0 to 6), sprig density goes to 48 and cone size down to 5 mm.

The hawthorn (a bush preset) brought the cleft leaf, sinewy bark and thorns that old
wood sheds (`LeafShape::Cleft`, `BarkStyle::Sinewy`, `Thorns::shed_at`):

- `LeafShape::Cleft` (last in the list and in `BROAD`) is a hawthorn leaf. Its two
  outlines are lists of points traced by hand from photographs: `CLEFT_LARGE`, a long
  entire wedge with two pairs of lobes and an end lobe, and `CLEFT_SMALL` with one
  pair. The notches stay open and reach two thirds of the way in and more. An earlier
  leaf was built from a formula: it came out nearly round, with its notches shut.
- The card (`cleft_card`) is a shoot of two years, `CLEFT_CARD` (0.6) as wide as it
  is long. It runs nearly straight, 3 mm thick at its foot and 1 mm at its tip, as
  thick as the twig that bears it. Last year's grey-brown wood (the lower `CLEFT_OLD`)
  bears four spurs with tufts of three or four leaves. This year's growth, red-brown
  and green at its tip, bears six single leaves with a toothed stipule at the foot of
  each, and one leaf at the tip (`cleft_shares`). Two thorns stand on it. The preset
  draws 22 leaves: 16 drew a sparser card for the same triangles. The card has no
  side twigs, so it stands along a twig as the elm's and the poplar's do.
- The leaves are set out once for each count (`cleft_leaves`) and lie over one
  another, back to front, with a soft shade on what is beneath (`LaidAt`). `d` is how
  deep a point lies in the whole picture and gives the alpha; `rim` is how deep it
  lies in the leaf on top and gives the shading. With one number for both, leaves that
  overlap ran together into one blob.
- On the grown plant's card of 28 cm the blades are 3 to 6 cm long on stalks of up to
  2.4 cm, within the sources' 1 to 6.2 cm blades and 0.5 to 3 cm stalks.
- The card's height map is flat (`laid_texel`), and texels near a rim or a vein are
  the mean of four samples. A step in height from leaf to leaf, or a vein a texel
  wide, showed up close as a row of beads. `CLEFT_CARD` at 0.66 put seed 1's voxels
  out of shape by 0.41, over the limit of 0.4.
- Blossom (`flower_corymb`, "heads on domed cards") draws a whole flower head as one
  picture (`corymb` in `texture.rs`, `florets` of `TextureSpec::Blossom`) on a dome of
  four triangles (`MeshData::domed_card`). The elder's umbel costs over a hundred
  triangles a head, and a hawthorn bears some 15 000 heads. The heads sit on the leaf
  cards, so a level of detail builds only those whose card it keeps (`MeshData::leaf`
  returns what it built), and a shoot that bears heads flutters little
  (`LADEN_FLUTTER`): both came from heads that hung loose in `floating_parts`.
- How many heads a shoot bears follows the light it gets (`Canopy::light_at`,
  `BLOOM_LIGHT`) and which way it faces, so the top and the outside of the crown
  bloom and the shaded foot hardly does. Heads draw from a generator of their own:
  the plant has the same twigs and leaves in blossom and out of it.
- The preset keeps blossom off, since it stands in September with its haws.
  `--flowers 1` switches it on and the haws off. In the editor the two are separate.
- `BarkStyle::Sinewy` (last in `ALL`) is five broad sinews round the stem
  (`SINEWS`) that turn half a time round it per tile, under a skin of small scales:
  the cells of a 42 by 18 net (`facets`), taller than wide, each with its own shade
  and thickness and lifting at its lower rim. One cell in seven has fallen and shows
  orange-brown bark (`HAW_ORANGE`), as the cracks do. Its young skin (`SKIN_HAW`) is
  yellowish grey with narrow lenticels. `young_bark` is 0.015: a stem up to 3 cm
  through wears the young skin whole and one of 9 cm none of it, for the sources'
  smooth young stems and scaly bark after 12 to 15 years. `Checked`, `Plated` and
  `Scaly` came first, and none of them looked like the bark photos side by side.
- `Thorns::shed_at` (0 by default, "shed above radius (cm)" in the editor) is a
  radius: thicker wood carries no thorns. The hawthorn sheds them at 2 cm. The test
  comes after every draw (see Organs), so the thorns that stay stand where they did.
  Without it seed 1 carried thorns on the foot of its trunk, which an old hawthorn
  has lost.
- The preset's `height` (2.6 m) is the trunk's. Its limbs, 3.4 times as long as the
  default (`limbs`), rise over it and spread, so the grown plant stands 5.5 m tall
  and 1.2 to 1.4 times as wide as it is tall, about what the sources give at fifty
  years.
- The age arm (`bush()` in `age.rs`) gives 0.73 m at age 0, 1.78 m at 0.1, 2.68 m at
  0.2, 3.54 m at 0.3, 4.53 m at 0.5, 5.48 m at 0.7, 6.22 m at 0.85 and 6.78 m at 1
  (seed 1). A sapling branches from near the ground (`branch_start` 0.02) on steeper
  limbs, so a young plant is a shrub about as wide as it is tall, as young
  plantation hawthorns are.
- The bush defaults raise `shed` 1.5 times and `dead` to 0.25 with age. On the
  hawthorn that left old trees with a bare lower trunk and white dead limbs across
  the crown, so the arm holds `shed` at the preset's and `dead` at 0.06.
- The old tree keeps the grown tree's `branches` and `ramify`. Child counts round to
  whole numbers, so any change to either steps: with one limb fewer and `ramify`
  rising to 1.12 times, seed 1 drew 79k triangles at 0.7, 95k at 0.78 and 57k at
  0.85. With every limb kept, a `ramify` 1.04 times the grown tree's added about 20k
  triangles; with one limb fewer it changed nothing. The old tree's limbs are 1.25 times as long instead,
  with `leaf_density` at 0.65 of the preset's and `organs.thorns.density` at 0.8;
  its cards carry 26 leaves, the most a zigzag shoot draws. It costs at most a tenth more than the grown tree
  (0.98, 1.08 and 1.04 times on seeds 1, 7 and 23 at age 1). `leaf_density` bites
  little: a twig carries at least two leaf places (`leaf_nodes`).
- Its stem is 31 cm at 5.5 m and stands 7.6 times below buckling; it breaks in a
  wind of 59 m/s.
- `flexibility` is 0.7, about 13 GPa. No source gives a hawthorn's stiffness; its
  wood is hard and heavy (0.8 to 0.9 g/cm³ for the genus), and stiffness rises with
  density. At 1.0, once the card's leaves were their full size, seed 1's voxels
  stretched by 0.46 in a wind of 2.5 (`voxels_are_the_same_plant_with_less` allows
  0.4); at 0.8 by 0.42. At 0.7 the most on seeds 1 to 30 is 0.39 (seed 1), the most
  of any bush: the others stay under 0.24. A change that moves the hawthorn's limbs
  or cards may push seed 1 over.

The dog rose (a bush preset) brought canes that arch, pinnate leaves, open blossoms on
stalks, long fruits and hooked prickles (`WoodyParams::arch`, `LeafShape::Pinnate`,
`flower_notch`, `fruit_length`, `Thorns::hook`). Each is 0, or what a berry was, by
default, and draws random numbers only when it is on:

- `arch` turns each stem over from its foot to its tip, up to `ARCH_TURN` (2.6 rad),
  each by a share of its own. The turn grows with the square of the way along: the
  sources say a strong cane rises for 1.5 to 2 m and then spreads, and an even turn
  drew a fountain. Arching stems are 0.4 to 1 of `height` long, so short canes fill
  the mound under the long ones, and they stay off the ground as hanging branches do.
  Their side branches leave from the upper side where a cane lies over.
- `LeafShape::Pinnate` (last in the list and in `BROAD`) is a shoot 27 cm long with
  seven leaves (`rose_parts`), each of seven toothed leaflets with two stipules at its
  foot. The leaflets stand clear of one another. Wider, closer ones looked right up
  close, but from a few metres each leaf ran together into one lobed blob, and the bush
  looked like a maple.
- `flower_notch` above 0 draws a single blossom petal by petal (`open_rose`). With
  `flower_corymb` and `flower_head` 1 it is a cup of four triangles on a stalk of its
  own. The cup must stand clear of the card, or leaves show through its heart.
- Only the full level has the stalk. A far leaf is one straight piece and swings
  differently in its middle than at its ends, so there the blossom sits on the card
  like a head, close to its tip. Shoots with a stalked blossom do not flutter, and a
  withered shoot bears none. Each of these came from blossoms loose in
  `floating_parts`.
- A hooked prickle starts just under the bark, so its foot is as wide on thick wood as
  on thin. The straight thorn's cone from the middle of the wood, with the hook's
  profile, put plates 2 cm wide on old canes. Wood drawn with fewer sides has its faces
  nearer the middle, so below full detail the hook starts deeper.
- The preset has two orders of branches: cards at far levels (`cluster_level`) stand
  for what grows from a side branch. (Since the bramble, a bush with `levels` 1 gets one
  card cluster to a stem.)
  `ramify` 0.35 keeps that to two or three twigs. Leaves grow on the last order alone,
  hence `leaf_density` 45.
- `flexibility` 0.6 and `trunk_radius` 0.022: at 1.0 and 0.018 the canes stood 2.3 times
  below buckling (the test asks for 3) and were drawn out by 22% in the wind.
- The preset stands in June. `--fruits 1` takes the blossom off and gives it hips.

The box (a bush preset) brought shoots that stand up, leaves in pairs on a branch, and
blocky bark (`WoodyParams::leaf_rise`, `LeafShape::Paired`, `BarkStyle::Cobbled`). The
first is 0 by default and then changes no number drawn:

- `leaf_rise` turns a shoot upright and its card's face outward. Cards that faced the sky
  lay in shelves and showed their edges from the side, so a dense crown looked thin.
  Facing straight out, every card in a sector caught the same light; the loose part of
  the normal is 1.6 times as large for that reason.
- `LeafShape::Paired` (last in the list and in `BROAD`) is laid leaf by leaf like the
  hawthorn's card, but from a branch that `box_laid` grows: five pairs of leaves a year,
  side shoots from the joints of earlier years. `spray` is the least number of leaves on
  it, up to `BOX_MOST` (320). The branch is drafted once, measured, and scaled to fill
  the card. `box_card` sorts its pieces into 24 bands, for a card of 300 leaves has 500
  pieces and a texel need not look at them all.
- Keep some buds asleep and let some shoots outrun the others. With even side shoots the
  card filled a smooth oval, and the bush looked like a stand of feathers. 280 leaves to
  a card looked so too; 130 leave the tips free.
- A leaf is 2 to 3 cm long, so `leaf_size` and `leaf_spray` go together: a card of 10
  leaves is 6 cm of branch, 130 are 14 cm, 205 are 16 cm. `age.rs` moves both.
- `BarkStyle::Cobbled` (last in `ALL`) is a net of 17 by 13 cells with grooves that are
  wide up the stem and often shut across it. `Sinewy` showed orange under its plates,
  and box has none.
- Flower heads of 1 cm came loose from far cards in a storm (a far leaf is one straight
  piece). Heads narrower than `SMALL_HEAD` shoot lengths sit at the foot of the shoot on
  lower levels. The tip swings as the card does but trembles along another axis, and a
  head still parted there on seed 2.
- Two orders of branches (`levels` 2) with `crown_taper` 0.55 fill the dome. Three orders
  with short upper branches made each stem a plume of its own, for more triangles.
- The stems come out at 4.5 to 4.8 cm, and a wild box of that height has 3.5 to 4 cm. Its
  leaves ask for that much wood: at `trunk_radius` 0.018 the generator thickened it.

The holly (a bush preset) brought a cone with a point, berries drawn in clusters, starry
flowers and warty bark (`crown_taper` over 1, `WoodyParams::fruit_seat`,
`TextureSpec::Berries`, `LeafShape::Spined`, `BarkStyle::Warted`). Every other preset
keeps `crown_taper` at 1 or less and `fruit_seat` at 0, and draws the numbers it drew:

- `crown_taper` from 1 to 2 shortens the branches near the top by the cube of the height
  and stands them and their shoots closer to the leader. A linear factor gave the tree a
  thin neck. Short branches alone still ended in a ball of leaves as wide as a card is
  long; the steeper angles made the leader.
- `fruit_seat` above 0 seats berry clusters along the leafy shoot, where a holly has
  them, and draws a cluster as one domed card of four triangles. Berries modelled as
  balls took 26 000 to 100 000 triangles and nobody could see them from where the tree
  fits the picture. A shoot that withers drops them: its curled card left them in the air.
- `LeafShape::Spined` (last in the list and in `BROAD`) grows its shoot from
  `holly_laid`: leaves in a spiral, some behind the wood and some before it. Cards of up
  to `HOLLY_ARMED` (18) leaves are all spiny, as a young holly is; on larger ones a
  quarter of the leaves have no spine and a quarter one or two near the tip.
- The gloss is drawn on the card and the material is rough (0.95). At the usual 0.62 the
  cards that faced away from the eye mirrored the sky and turned half the crown blue
  grey. The berries had the same fault, in pink.
- A flower head with `flower_notch` above 0 has starry blossoms: narrow petals, one
  stamen in each gap and pink buds. The hawthorn's round petals and dark anthers looked
  wrong on a holly.
- `age.rs` starts the holly with longer branches for its height (0.6) and less taper.
  With the grown plant's values every branch near a sapling's tip was under 2 cm and was
  left out, so its leader was a bare wire.
- The stem comes out at 18 cm for 4.8 m. Park trees of 7 to 9 m have 15 to 35 cm, so it
  is thick for its height: the generator asks for that much wood to carry the leaves.

The redcurrant (a bush preset) brought single leaves that share out the light, berries and
flowers in hanging strings, and peeling bark (`WoodyParams::leaf_stalk`, `mosaic.rs`,
`relief.rs`, `MeshData::blade`, `TextureSpec::Strig`, `MeshData::hung_card`,
`WoodyParams::flower_hang`, `LeafShape::Palmate`, `BarkStyle::Papery`). No other preset
uses them, and each draws the numbers it drew:

- `leaf_stalk` above 0 gives each leaf a card and a stalk of its own. The first version
  had shoots of eight leaves on a flat card, like most presets here. On a plant whose
  leaves are 8 cm wide you see through that: cards stood on edge at the top and their
  leaves cut through each other.
- `Mosaic::lay` places the leaves. It takes the buds from the brightest to the darkest.
  Each tries nine turns, three slopes and five lengths of stalk, then a smaller blade,
  and keeps the place with the least shade over it. A bud with no place left, or with
  under 8% of the light, has no leaf: about half of them. Blades face the sky and the
  open side, 40 degrees at most at the foot, and grow from 0.86 of `leaf_size` in the
  sun to 1.25 in the shade.
- No blade is flat (`relief.rs`). The first two versions had flat or once-folded cards and
  looked like paper beside a photograph. A currant's five main veins run in valleys that
  fan out from the end of the stalk, the blade rises to a ridge between two of them, and
  the tips of the lobes bend down. `Relief` is that pattern in sixteen triangles, cut close
  to the painted leaf, and `Pose` is one leaf's own heights: steeper and more cupped in the
  sun, curled up when dry, each lobe a little off the others. Normals are smooth over a
  ridge and break at a vein. The stalk ends at the joint of the veins, a quarter up the
  card, and `Pose::clear` bends the two lobes beside it out of its way. `leaf_relief`
  scales all of it. Other shapes get a fold about the midrib until one needs more.
- A currant's underside is no whitened top (`TextureSpec::veined_below`). Photographs of
  both faces of one leaf show a matt grey-green blade, main and side veins that stand out
  pale, and a net of thin dark lines. Against the sun the blade is yellow-green and all its
  veins are bright. The alpha of the normal map holds the veins (`currant_below`: a half is
  blade, above it the raised veins, below it the net). `plant_fragment.wesl` turns the
  normal of a back face, so that it is lit from below, and sums the light through the leaf
  apart in a colour of its own, as Bevy has one colour for both. That is a second sum over
  the lights on back faces, so only these leaves have that shader (`PLANT_UNDERSIDES`).
  Cards and voxels that stand for such leaves have one of their own
  (`PLANT_FAR_UNDERSIDES`, see "Branch cards").
  With normals turned and nothing more, undersides were near black: the scene has no light
  off the ground, and the shader trebles the sky's for a face that looks down. Exports
  carry an opaque normal map and no underside.
  Stalks were wound inside out and nobody saw it until back faces looked different; then
  every stalk was a white stick.
- A leaf's stalk takes its colour from the main vein (`LeafShape::stalk_paint`). Painted on
  the card below the blade, it showed as spikes on the edges of the two folded lobes beside
  it.
- No leaf cuts through wood, another leaf or a stalk. `Sheet` is the blade as the mesh
  has it, the same `Relief` with the same `Pose` inside `LeafShape::outline`, and
  `Sheet::free` refuses a place where the leaf would come within 2.5 mm of anything. The
  version before took a blade for a flat disc and let wood through it at a price: a third
  of the leaves cut something. `Sheet` and `MeshData::blade` read one `Relief`: change the
  shape there and both follow. The edge and the creases are both tested against the other
  leaf, for a ridge can poke through where no edge does. When a
  contact slipped through, it was beside the notch between two lobes, where the blade is
  narrow and the lobe next to it is not (`Sheet::covers`). The test
  `a_redcurrants_leaves_cut_through_nothing` reads the finished mesh and knows nothing
  of the planner.
- `woody::build` grows such a plant once more, to know each bud's place before the first
  leaf is laid. An export of four levels takes 1.0 s, against 0.4 s for the holly.
- Far levels keep every leaf at its size (`Lod::sparing`): six triangles on the first, a
  folded card and a stalk, and three on the others, a flat card at the mean height of the
  blade. A flat card has no point where the stalk ends, so it moves as the stalk does and
  doesn't flutter. Grown threefold to stand in for the missing ones, as elsewhere, they cut
  through each other. The twigs pay for it: `straightened` drops their joints, and stalks
  start on the twig as drawn and move with it (`seated`): with the sway of the branch
  itself one came loose in a storm. A far blade is plainer than the near one, so a
  handful of them touch a stalk there.
- Strings of berries hang from the lower three quarters of the spurs. The chance of one
  falls with height and is 0 above 0.82 of the bush. A spur without leaves bears none. A
  string tries 36 ways to hang, and is left out if each meets a leaf, wood or the
  ground. It is two crossed cards, four triangles, and one card on the far levels. A
  berry seen from very near can show a cut edge where its card crosses the other.
- `LeafShape::Palmate` (last in the list and in `BROAD`) is the union of five egg-shaped
  lobes. Its side veins come from the lobe that wins at a texel: taken from all of them
  they crossed each other. With `leaf_spray` over 1 its card still holds a shoot of the
  year, and older wood with spurs from 7 leaves up. No preset uses that.
- The redcurrant has `levels` 2 with a `ramify` of 0.4: two short side shoots to a branch.
  A bush with one order of branches had no cluster cards on its far levels then
  (`cards::cluster_level`). Since the bramble its stems are the clusters.
- `LONGEST_LEAF` caps how long a far level may grow a currant's leaf card, as it does for
  trees. The stems are upright and leafy to the tip, and without the cap the last level
  stood a third taller than the bush.
- `flexibility` is 0.6. At 1.2 a storm drew the leaves of the thin branches out by a
  quarter. No source gives the stiffness or the strength of the wood.
- `age.rs` starts it with side branches 0.75 of a stem long. At the grown bush's 0.28
  they were too short to be built on a 20 cm cutting, which then had no leaves.

The bramble (a bush preset) brought leaves of several leaflets, panicles and canes that come
down to the ground (`WoodyParams::panicle`, `cane` and `Grower::panicle` in `woody.rs`,
`LeafShape::Digitate`, `TextureSpec::Drupes`, `BarkStyle::Angled`). `panicle` above 0 makes
a plant of canes. No other preset uses these:

- `cane` lays the canes out in two sorts. Half are long, start on the far side and arch over
  the middle; the others start further out, lie lower and differ in length. With all of them
  leaning out from one foot the plant was an open vase with its bare canes in view, and with
  random leans it had gaps at the rim. Each sort shares out the circle by itself.
- Every other cane is one of this year: leaves of five leaflets, no side shoots. The rest are
  last year's, with side shoots at 45 degrees on their upper side, leaves of three leaflets
  and a panicle at the end of some shoots.
- A leaf is one picture and one mesh for all its leaflets (`Relief::of_three` for the
  smaller kind), 32 or 20 triangles and six for the stalk. It is placed as a currant's is. `MOUND`
  lets a blade turn 60 degrees to the open side, where `BUSH` stops at 40: flat leaves on
  the flank of a closed mound show a viewer nothing but their edges.
- `Stance::step` is short for a mound. A stalk went in and out of a steep fold between two
  steps of the longer one. `Near::leaf_in` follows lines through a berry for the same
  reason: over a steep blade, the distance along its normal is longer than the true one.
- `stand` gives each panicle a direction clear of wood before the leaves are laid, and the leaves keep
  off it. A berry, a flower or a prickle that would still touch a leaf is left out.
- Berries are solids, for crossed cards showed cuts from near. A picture of four stages
  side by side holds green, red, dark and black ones, and the end of a panicle ripens first.
- At far levels `straightened` keeps the joints of a side shoot within 15 cm of each other.
  Without that, leaves and prickles half way along a straight stretch came off in a storm.
- The canes are weak columns: an arching one is no column at all, so
  `trunks_stand_well_below_their_buckling_height` asks for 2 times, not 3. `flexibility` 0.16
  keeps the leaves from being drawn out in wind. No source gives the stiffness or the strength.

The spindle (a bush preset) brought narrow single leaves, leaves in pairs and cymes
(`WoodyParams::cyme` and `Grower::cyme` in `woody.rs`, `LeafShape::Crenate`,
`TextureSpec::Capsules` and `Cross`, `BarkStyle::Winged`, `MeshData::capsule`). No other
preset uses these:

- A leaf shape with `joint()` 0 starts at the end of its stalk. The planner then takes it for
  a capsule along its midrib instead of a disc (`Disc::half`), and the stalk may be as short
  as the preset says. Currant and bramble leaves keep the disc, and their plants are bit for
  bit what they were.
- With `Phyllotaxis::Opposite` two buds of `single_leaves` share a place and the last two
  share the tip. The lowest pair of a shoot is the smallest. The planner may still drop one
  leaf of a pair for want of light or room.
- `hung` in `mosaic.rs` finds each cyme a direction in which its capsules hang clear of wood
  and of other cymes. The leaves are laid after that and keep off. A capsule that would
  still touch a leaf is left out.
- `cyme` asks the canopy for the light at the bud, so shoots in the sun bear most. With the
  same number of capsules spread evenly, most of them were out of sight inside the crown.
- A capsule is 34 triangles: four points round its shoulders, twelve round its rim, and a fan
  at each end. 72 looked the same from a metre away and put most of the plant's
  triangles in its fruit.
- The stem is drawn in two parts, brown below and green above (`skin_youth`), and its last
  joint runs out to a twig. Drawn in one, it ended in a brown stub in the middle of the crown.
- The meshes are reordered for the vertex cache, so the faces of a leaf do not lie together.
  The tests find them by their shared corners (`leaf_of`).

The ash (a tree preset) is the first tree with a card per leaf (`leaf_stalk` 0.03,
`leaf_spray` 1). The planner changes below apply to one-stemmed plants only, and the
bushes are bit for bit what they were:

- With three compound leaves on a card the crown was a few flat sheets (31 759 triangles
  on the old tree, 16 m of crown with sky through it). An ash leaf is 25 to 30 cm long:
  you see each one.
- A tree's twigs are stout. `Site::radius` is the twig's radius at the bud (0 on a bush).
  A stalk of a stout twig (over `THIN`, 4 mm) starts on the bark on the side it leaves
  to, and `Sheet::stalk_near` takes it as clear of wood it starts inside once its end is
  outside. The old rule let a stalk lie within 8 mm of its own twig (`SEATED`); an old
  ash's twigs are 12 mm in radius, so it refused nearly every place and the old tree
  carried 14.6 kg of leaf.
- `CROWN` is the stance of a one-stemmed plant: a blade turns up to 60 degrees to the
  open side in steps of 2 cm. With `BUSH` every leaf of the dome lay flat to the sky
  and the crown looked empty from the side.
- `shed` is also the least light a leaf is laid in (`Habit::darkest`, never under
  `DARKEST`). The canopy counts leaf area above a point and knows no light from the
  side, so a high `shed` bares the lower flank: at 0.2 the tree was an umbrella, at 0.12
  it has leaves down to its lowest limbs.
- A last-order twig that got no leaf is shed (`sheds_bare`, for plants with `leaf_stalk`
  and `shed` above `DARKEST`). Bare twigs inside the crown were a third of the wood.
- The leaf is 8 triangles (`Relief::of`, `Cut::Full` for `PinnatePointed`): to each
  side of the stalk a lower stretch of three leaflets and an upper one of two with half
  the end leaflet. Its stalk is one triangle, for the picture carries the stalk on
  (`LeafShape::stalk_drawn`). A grown tree has 27 500 leaves, so every triangle of a
  leaf costs 27 500.
- The first mesh was a strip bent once along the stalk with both sides hanging, 6
  triangles, and each side read as a flat sheet. In photos the stalk arches, the
  leaflets stand in a V in the sun and hang in the shade, and no two pairs lie alike.
  `Pose::feather` gives that: `pleat` is the keel and has a sign by the light (never
  under 0.3 either way, or a leaf between sun and shade lay flat), `droop` arches the
  stalk, `lobes` turn each stretch about its own length.
- The two stretches of a side meet along a line between two leaflets (`Feather::sweep`
  of `ASH_FEATHER` follows the 58 degrees of `ASH`), and each has its own corners at the
  card's edge.
  A line straight across the stalk would tear the leaflets that cross it.
- Both stretches of a side are one part. As two parts they shared the point at the
  bend with two normals, wind fluttered the two copies apart, and `nothing_floats`
  found the upper stretch loose (wind 2.5, full detail).
- `Pose::clear` is skipped for a feather: it tilts lobes 3 and 4 off the stalk, which
  are a hand's lobes at the foot and here the corners of the upper stretch. Skipping
  it for every shape without a joint changed the spindle's folded levels, which use
  those lobes too.
- A leaflet's side veins are two texels wide and faint (`veil` in `leaflet()`). At a
  third of a texel they broke up into rows of dots from near.
- Bud density matters twice. More buds per twig shade each other in the canopy's
  estimate, and the planner tries 405 places for each bud it cannot seat. `leaf_density`
  16 gave fewer leaves than 8 and took three times as long.
- Tried and dropped: a longer stalk to clear the twig (leaves stood off the wood on
  wires), `shed` over 0.4 (`MOST_SHED` caps what goes at 40% of the twigs, so 0.5 and
  0.65 gave the same tree), `ramify` 1.8 (1.3 million triangles at density 16).
- The skeleton was first a 14 m pole with twelve thin limbs that left it near level
  (`branch_angle` 68), each hung with about seven side branches. Winter photos show a
  bole that parts in its lower third into a few stout limbs, which rise at 30 to 50
  degrees from the vertical, fork a few times and turn up at the ends. Now the trunk is
  11 m long (`height`) and the limbs outgrow it (`limbs` 1.8, as on the wych elm): eight
  limbs in four opposite pairs, `branch_angle` 52, `upward` 0.5, five `levels`.
- `WoodyParams::branch_falloff` (0.62 by default, a constant in `Grower::grow` before;
  "branches kept per order" in the editor) is the share of its parent's branch count
  that each further order has. The ash has 1.05 with `ramify` 0.5: about four forks on
  every order. With 0.62 and four orders a limb carried seven side branches, Leonardo's
  rule shared its wood among them, and it was a whip a metre out.
- Eight limbs share the trunk's cross-section, so a limb's foot is 0.28 to 0.39 of the
  trunk's width where it leaves; photos show a third to a half. Six limbs are stouter
  and two seeds in three then had a notch in the crown or leant to one side. A setting
  that kept the wood of shed twigs in their limb showed no difference and is gone.
- `gnarl` is 0.9. At 0.45 the limbs were straight rods. At 1.2 a low limb on seed 7
  wandered down and hung twigs to the ground.
- `shed` 0.07, 0.1 and 0.12 give the same tree here (the `MOST_SHED` cap binds). The
  thinner skeleton got its leaves back through `leaf_density` 13 (8 before), which
  costs no build time on it: it has fewer twigs to try places for.
- `ramify` does not age on the ash. Ranged from 0.3 to 0.5 with `levels`, the tree of
  age 0.55 had more triangles and more leaf than the grown one.
- `Wood::flexibility` is 0.75: ash is stiff timber, about 12 GPa. With 1.0 the long
  limbs swung far enough that seed 7's voxel level was out of shape by 0.102
  (`voxels_are_the_same_plant_with_less` allows 0.1). The three seeds now stand at
  0.088 to 0.090, so longer or thinner limbs will fail it again.
- Five `levels` is one more than any other preset has; the editor's "branching levels"
  slider goes to 5 for it (`presets_stay_within_their_sliders`).
- A new field of `WoodyParams` changes the last column of every tree's and bush's line
  in the snapshot: the exported file carries the parameters.
- Counts at seed 1: age 0.25 5.9 m, 15 000 triangles; 0.7 19.9 m, 337 000; 1 25.1 m,
  450 000 (11 s to build). Lower levels keep every leaf, see "Known gaps".

The rowan (a tree preset) is the second tree with a card per leaf, and brought heads of
berries at the twig ends (`WoodyParams::corymb` and `Grower::corymb` in `woody.rs`,
`BarkStyle::Lenticelled`, a feather layout per leaf shape in `relief.rs`). It stands in
September. With three leaves to a flat card it was 9 m of sheets with strings of twelve
berries.

- Published: 5 to 15 m, a short stem, branches at acute angles, the crown oval when
  young and round later, often broader with age as the fruit bends the branches. Leaves
  10 to 25 cm with 13 to 15 oblong leaflets of 2 to 6 cm, toothed in the upper two
  thirds, dull dark green above and grey-green below. Flat heads of about 250 cream
  flowers at the shoot ends in May, 80 to 100 scarlet berries of 8 to 10 mm to a head
  from August. Smooth silver-grey bark with lenticels across the stem. No source gives
  branch angles or where in the crown the fruit sits: those rest on photos.
- The leaf is the ash's 8 triangles with its own outline and layout (`ROWAN_OUTLINE`,
  `ROWAN_FEATHER`): the card is 0.56 as wide as long, the lowest pair starts a seventh
  of the way up, and the stretches of a side meet at 72 degrees as the leaflets stand.
  With the ash's layout the lower stretch cut the first three pairs in half.
- `ROWAN` is seven pairs and one. `Blade::Oblong` has parallel sides and a blunt point:
  the first card had lance leaflets and a fat end leaflet and read as an ash.
- `corymb` above 0 puts one head at the end of each last-order twig that the canopy
  gives enough light (`BLOOM_LIGHT`, scaled by `fruit_density` or `flower_density`).
  A head is one `domed_card` with `TextureSpec::Berries` of `fruit_cluster` berries
  (`BERRIES_MOST` is 100, was 40) or `Blossom` of `flower_head` florets
  (`FLORETS_MOST`, 120). Berries hang under the stalk's end and face out of the crown,
  flowers stand on it and face the sky. With `corymb` above 0 no strings are drawn.
- The head reserves its room as a `Bearer` before the leaves are laid, as a cyme does.
  A head whose stalk would still run within `STALK_CLEAR` of a leaf is left out: 42
  stalks went through leaves on seed 7 before that.
- The twig bends under the head it set out to bear even if the head is left out. The
  leaves were laid round the twig bent so.
- The stalk ends at the top of the dome. A dome has no floor, so a stalk that ended
  inside it touched nothing when it came from behind, and `nothing_floats` found ten
  heads loose. Lower levels draw the stalk as one `spike`; without it every head
  floated there.
- `BarkStyle::Lenticelled` is the smooth skin with short welts across the stem
  (`fbm` at 11 by 320). At 14 by 60 with a welt 0.22 high the marks were blobs. `Birch`
  has dark patches the rowan lacks.
- Skeleton: a 5.6 m stem whose limbs outgrow it (`limbs` 1.5), `branch_start` 0.16,
  `branch_angle` 44, `leader` 0.3, `crown_taper` 0.45, `upward` 0.5, four `levels`,
  `ramify` 1.05. `shed` is 0.09 (just over `DARKEST`, or bare twigs stay); with 0.12
  and `branch_start` 0.2 it was an umbrella on a bare pole. The first try (6.6 m, angle
  34, taper 0.7, leader 0.5) was a tall oval; photos of open-grown trees show a round
  crown as wide as high on a short stem. `ramify` 1.8 gave 726 000 triangles at age 1.
  `light` 0.7 made the crown lumpy and is 0.
- `Wood::flexibility` is 0.6. At 1.2 wind drew the leaves out by 22%
  (`limbs_are_not_drawn_out_in_wind` allows 20) and the voxel level was out of shape by
  0.104 to 0.107 usually. At 0.8 and 0.7 one cube was still at 0.405 and 0.400
  (`voxels_are_the_same_plant_with_less` allows 0.4).
- Ages: a whip of 1.1 m, narrow and upright at 3 m (`branch_angle` 24, `upward` 0.65),
  round and broad when old (48, 0.3). Past maturity `ramify` falls to 0.95 of the
  preset's and `shed` rises by 0.02, both with `late(.., SLOWING)` as the height has:
  an old crown opens. Changed in a straight line they came after the growth, and the
  tree of 0.85 had more leaf and more triangles than the old one.
- `corymb` is 0.06 and `fruit_density` 1.5. A stalk of 0.04 found room for a third of
  the heads (11 kg of fruit against 35); at 0.11 and 0.15 fewer showed from outside.
- `leaf_droop` is 0.25. At 0.4 the leaves of the lower crown hung like rags.
- About one leaf in 15 000 still touches wood (seed 7, age 0.7: one leaf), and the ash
  has a few among 31 000. The test allows one leaf in 5 000. It is not the bend: with
  `flexibility` 0 one leaf is still hit. The places seen were a leaf's lowest leaflets on
  a twig or branch beside its foot, where the planner lets a stalk start in its own
  wood (`SEATED`, `Sheet::stalk_near`). Not fixed.
- Twigs were 48% of the grown tree: 3 168 tubes of 21 triangles and 902 head stalks of
  15. `MeshData::twig` draws a tube to a point at its last joint, one triangle a side
  in place of the last ring and the closing face. `woody.rs` uses it for every branch
  among single leaves that ends no thicker than `POINTED` (1.5 mm), and for the head
  stalk. The tube's record holds the rings that are drawn, so the levels of detail and
  `remains.rs` find the point where they look for the closing vertex. The rowan's last
  twigs have two joints (`corymb > 0`), where every other plant has three or more: they
  are 25 cm long. A twig is 9 triangles now, a head stalk 9.
  The point also reaches the other plants with a card per leaf, whose leaves stay where
  they were: redcurrant 38 870 to 36 630, bramble 132 711 to 130 423, spindle 212 426
  to 203 866, the grown ash 337 006 to 314 986 (its farthest level 136 994 to
  114 974). The old ash's twigs end thicker than `POINTED` and keep their tubes.
- Fewer leaves is no way to save: `leaf_density` 9 and 11 changed nothing (light limits
  the count), and `shed` 0.13 and 0.18 gave a crown thinner than the photos'. Leaves
  are 64% of the tree at 9 triangles each.
- Counts at seed 1: age 0.25 3.1 m, 7 600 triangles; 0.7 7.7 m, 130 000; 1 9.2 m,
  224 000 (4 s to build). Seeds 7 and 23 are 185 000 and 150 000 grown, 275 000 and
  250 000 when old. Levels at 0.7: 130 000, 84 000, 59 000 and 54 000. With tubes for
  twigs: 174 000 grown and 298 000 old at seed 1.

The black locust (a tree preset) is the third tree with a card per leaf. It brought
hanging racemes and bunches of pods (`WoodyParams::raceme`, `TextureSpec::Raceme` and
`Pods`), spines in pairs at the leaves (`Thorns::at_leaves`) and `BarkStyle::Roped`.
It stands in June, in flower. With three leaves to a flat card it was a 14 m skeleton
with a few sheets on it and umbels of blossom.

- Published (sources in `target/review/pr53/refs/robinia/morphology.md` on the machine
  that did the work, and in the pull request): 12 to 18 m as a rule, 20 m in the open;
  the bole parts at 3 to 5 m into a few steep, stout limbs; crown loose, open and
  irregular; twigs kink at each bud, as the shoot tip dies every autumn. Leaf 15 to
  30 cm with 7 to 19 elliptic, smooth-edged leaflets of 2 to 5 cm by 1.5 to 2.5, dull
  blue-green above and paler below. Racemes 10 to 20 cm of 10 to 25 white flowers of
  2 cm from the leaf axils of last year's shoots; flat pods 5 to 10 cm by 1.3 that hang
  on through winter. A pair of spines of 0.5 to 2 cm at each leaf scar on young plants
  and strong shoots, few on old crowns. Bark smooth and brown when young, then thick,
  with long ridges that fork and interlace like woven rope. No source gives branch
  angles, twig thickness or the underside's colour: those rest on photos.
- The leaf is the ash's 8 triangles with `LOCUST_OUTLINE` and `LOCUST_FEATHER`: nine
  pairs and one (`ROBINIA`), the card 0.38 as wide as long, the stretches of a side
  meeting at 78 degrees between the fifth and sixth pair. `Leaflets::stalk` is the
  half-width of the leaf's stalk: the locust's is 0.004 of the leaf, the ash's and
  rowan's stay 0.0075. `Blade::Oval` shows a midrib and next to no side veins.
- Two leaves crossed on seed 1 (age 0.7) and on seed 23 (age 0.25). The cause was in
  the planner, and it reaches the ash and the rowan too. Where a feather folds, each
  stretch of a side has its own corner at the card's edge, and `Pose::feather` turns
  each stretch about its own length, so the two corners part: by 9 cm on the leaf that
  crossed. `Relief::creases` listed only edges that two faces share, so the edges of
  the two stretches along the fold were never tested against a neighbour, and
  `Sheet::trace` lifted both corners to one height. `creases` now also lists an edge
  that lies where another face's edge does without being the same one, and `trace`
  lifts a feather's points by their own heights. Ten seeds of the locust have no
  crossing now. The ash and the rowan lay a few leaves differently for it: the grown
  ash has 314 890 triangles (was 314 986), the rowan 129 504 (was 129 531). Leaves
  without such a fold take the old path, and no other preset's mesh changed.
- What was not the cause: the bend of the branch (`flexibility` 0 kept the crossing) and
  the planner's 2 cm steps over a tree's leaf (finer steps where a line runs close to a
  blade moved 41 leaves and kept the crossing; taken out again).
- The outline has ten points, one of them at the fold (0.524): the planner follows a
  leaf's edge as straight lines between the outline's points and their midpoints. It
  came before the seam was found and stays.
- `raceme` above 0 turns the strings of `Grower::strings` into racemes: they hang from
  the leaf nodes of the last twigs all over the crown, where a currant's hang from old
  wood low in the bush (`FRUITING` does not apply). A raceme is one `hung_card` with
  `TextureSpec::Raceme`: `flower_head` pea flowers, each a broad upper petal with a
  blotch of `flower_centre` over two wings, the tip of the raceme in bud. The card is
  `RACEME_WIDE` flowers wide. Fruits are `TextureSpec::Pods` on the same cards:
  `fruit_cluster` flat pods `fruit_size` wide and `fruit_length` times as long, on a
  card `PODS_WIDE` pods wide and `PODS_LONG` pod lengths long. The first pod picture
  fanned all pods from one point and read as a brown skirt; they now leave the stalk
  one after the other and lean out by pairs.
- `Thorns::at_leaves` is the share of the leaf nodes that carry a pair of spines, one
  to each side of the stalk. A spine is one `MeshData::spike`, three triangles, and
  only the nearest level draws them. As `Lathe` cones they were six triangles each and
  14 000 on the grown tree at a share of 0.12. The share runs from 1 on the whip
  through 0.8 on the young tree to 0.015 grown: 2 800 triangles (6 300 at 0.03). They
  take the twig's sway and phase; with phase 0 `nothing_floats` found them loose in
  wind.
- `raceme` is 0.18 and `flower_density` 1.0: 2 480 racemes on the grown tree, 9 900
  triangles. At 0.15 and 0.5 the bloom did not show from ten metres. Photos of a tree
  in full flower are whiter still.
- A raceme hangs plumb, one to a bud. The first version tried 36 ways to hang each and
  leaned it 6 to 31 degrees whether it had room or not, so the racemes stood out from
  upright twig ends like bristles. Hung plumb after the leaves were laid, three in
  four met a leaf and dropped out (3 900 triangles of 17 600). They now take their
  room before the leaves, as a panicle does: `strings` pushes a `Bearer` with
  `aside: PLUMB` in the planning pass, `mosaic::stand` gives it room within five
  degrees of plumb or none, and the leaves keep clear. `Bearer::aside` is how far a
  bearer may turn for room; panicles, corymbs and cymes keep `ASIDE_MOST`. A raceme
  whose plumb line runs into its own steep twig drops out: four in ten fewer hang
  than with the old 36 degrees. On the built tree all hang within 12 degrees and nine
  in ten within 6, since a twig carries its racemes along as it bends under its load. A real
  raceme on a steep shoot hangs beside it on an arched stalk; a card with a bend
  would model that, at twice the triangles.
- `stand` tested each bearer against all wood, which took 18 s for the locust's
  thousands. `Cells` files wood and rooms in a grid of half-metre cells and a bearer
  asks only the cells it reaches: 3 s, and the same result for every plant.
- `BarkStyle::Roped` is `Netted` with seven thick ridges that lean both ways alike,
  rise to a rough crest and wander more. With five flat-topped ridges and strong
  cross-cracks it read as planks with worm tracks. `young_wood` 0.8 and `young_bark`
  0.04 give the twigs and the young stem their smooth brown skin.
- `gnarl` is 1.8, and the editor's slider goes to 2.5 for it (was 1.5).
- The first skeleton was wrong, and the user saw it in the pictures: branches like
  needles, forks unlike the tree's, racemes out of place. Three causes. An axis ran
  on past its last fork and `Taper::forked` thinned it to 3% there, so every branch
  ended in a spike some metres long. A child's foot was at least `trunk_radius * 0.02`,
  so a twig was a cone 14 mm thick at the foot. Every fork opened 30 degrees and
  `upward` 0.65 pulled all of it up: a broom. A black locust grows by sympodia: the
  tip of a shoot dies in autumn and the bud below grows on, so each axis is a chain of
  pieces that turn at every node.
- `WoodyParams::zigzag` models that. An axis turns at each of its joints by `ZIGZAG`
  (0.35) of `branch_angle`, away from where it turned last. A branch leaves at a joint,
  on the outside of the bend, so axis and branch part like the arms of a fork; the
  last branch leaves at the very tip. The axis keeps the thickness its last fork
  needs to the end (`taper.radius(t.min(0.999))`), and a twig tapers to `STOUT_TIP`
  0.45 of its foot from a foot of at least `STOUT_TWIG` 2 mm, with half the kink
  (`TWIG_KINK`). Limbs get 1.5 times the joints (`ZIGZAG_JOINTS`). At 0 nothing
  changes for any other plant. `ZIGZAG` 0.5 with the plain joint count drew
  ruler-straight limbs between right-angled elbows. Twigs 4 mm thick with full kinks
  read as wire.
- The last branch of a sympodial axis leaves at its end joint. Left to where its
  number fell, it often left one joint earlier, and the axis stuck out past it as a
  stub: 4 cm thick and a metre long on the stem.
- Skeleton now: a 10.5 m stem, four `branches` from `branch_start` 0.3 at 60 degrees,
  `limbs` 1.6, `upward` 0.55, `zigzag` 1.0, `gnarl` 1.8, `leader` 0.3, five `levels`
  with `branch_falloff` 1.2 and `ramify` 0.9, `branch_length` 0.6. With `upward` 0.3
  and `limbs` 2.0 the crown was 12.3 by 14.6 m on a tree of 14.8 m, and 16.6 by 18.7 m
  when old; published is 6 to 11 m. Width is what holds 98% of the points. Shorter
  branches (`branch_length` 0.52) narrowed it to 10.7 m and dropped 60 000 triangles of
  leaf; steeper limbs kept the leaves. The grown crown is 9.5 by 10.8 m, the old one
  13.2 by 14.2 m.
- A sympodial limb carries no leaves where it is thicker than `YOUNG_SHOOT` (8 mm):
  those leaves stood in the bark of the stem. The planner's wood includes the ridges
  of the bark (`rough`) on such a tree. A further 2 mm about all wood cleared the last
  leaves from the twigs and took 46% of the old tree's leaves, whose stalks are
  short: taken out.
- The last twigs have two joints, as the rowan's (`corymb > 0 || raceme > 0`), and
  they are blunt, so `tube_sunk` draws them: 13 triangles each where the pointed twig
  of the first version had 9.
- Ages: a whip of 2.0 m, narrow at 7.2 m (`branch_angle` 35, `upward` 0.7, six
  `branches`), 15.9 m grown, 20.5 m old. Past maturity the stem grows by 1.29 and
  `limbs` fall to 0.92 of the preset's. `dead` ends at 0.01: at 0.03 the old tree of
  seed 7 had fewer triangles and less leaf than the tree of 0.85. The rule that holds
  `ramify` at the preset's value looks like a no-op and is not: without it the
  general rule raises `ramify` on old trees and the tree of 0.85 outweighs the old
  one.
- Counts at seed 1: age 0 2.0 m, 2 600 triangles; 0.25 7.2 m, 11 800; 0.4 10.4 m,
  53 700; 0.55 13.0 m, 108 900; 0.7 15.9 m, 163 000; 0.85 19.6 m, 208 900; 1 20.5 m,
  226 100 (4 s to build). Seeds 7 and 23 are 158 500 and 136 200 grown, 221 300 and
  195 400 when old. Grown tree by part: leaves 88 400 (8 each), twigs 50 100, other
  wood 12 900, racemes 9 900 (4 each), spines 1 600. Levels at 0.7: 163 000, 113 700,
  85 300, 78 000. With pods in place of racemes: 159 800. The first version had
  172 900 grown: the blunt twigs cost 9 000, and the leaves are 15 800 fewer.
- Beside the winter photo the limbs are thinner and fewer than an old open-grown
  tree's, and the twigs sparser. From afar the crown in flower reads green with white
  in it; the park photo is white all over.
- With the new skeleton two leaves crossed on seeds 6 and 23 (age 0.7): a stalk
  through another leaf's midrib, and a midrib through a leaflet next to the fold. The
  buds stood where the planner had them, so it was the planner. `Sheet::touches`
  looks at a line every 2 cm (`Stance::step`) and at the sign of its height over the
  blade from one look to the next. Over a folded blade both looks can be above the
  two faces while the line passes through the ridge between them. With `Habit::fine`
  it looks three more times between two looks that are within a centimetre of the
  blade. On for `LeafShape::PinnateRound` alone: the ash and the rowan fold the same
  way and have the same hole, and switching it on moves some of their leaves and
  needs their snapshot blessed.
- Seeds 1 to 10 at ages 0.25 and 0.7: no two leaves cross, and wood goes through at
  most one leaf in 1 500 (it was 2 000 with pointed twigs), or through one leaf of a
  young tree (seed 9). Part of it is the miss "The rowan" describes (`SEATED`); the
  rest is not found.

The horse chestnut (a tree preset) is the fourth tree with a card per leaf. It brought
upright panicles at the twig ends (`WoodyParams::candle`, `TextureSpec::Candle`,
`MeshData::stood_card`), branch ends that turn up (`upturn`) and a least twig radius
(`twig_radius`). It stands in May, in flower. With three leaves to a flat card of
0.7 m it was a 12 m pole with sheets on it.

- Published (sources in `target/review/pr53/refs/horse-chestnut/morphology.md` on the
  machine that did the work, and in the pull request): 25 m as a rule; town trees of
  20 cm trunk are 8 to 9 m tall and 5.6 m wide, of 50 cm 14.6 by 9.9 m, of 100 cm
  21.4 by 15.1 m, and old park trees are as wide as tall. The bole parts at 1.5 to
  6.7 m into three or four great stems; limbs sweep down and turn up at the ends.
  Leaves and branches opposite. A flowering shoot ends in its panicle and forks below
  it. Twigs 6 to 7 mm thick. Five to seven obovate leaflets of 10 to 25 cm with a
  wedge foot, an abrupt point and 24 or more pairs of veins, on a stalk of 7 to 20 cm;
  pale beneath. Panicle 15 to 30 cm by 10, erect, 100 to 300 white flowers of 2 cm
  with a blotch that turns from yellow to red. One to five spiny green capsules of 5
  to 8 cm to a panicle. Old bark dark grey-brown, in long scales that lift at both
  ends; young bark smooth.
- The leaf is `Relief::of`'s fan for `Cut::Full`: a hub, the tip of the middle
  leaflet, a pair of knots for each of three side leaflets and one pair beyond the
  last (`FAN_BEYOND`, `FAN_PAST`). Eight faces, each its own part, so the blade
  creases along every midrib and the leaflets droop one by one. With its stalk a leaf
  is 14 triangles; the first fan had 14 faces and cost 20.
- The leaflet (`Blade::Obovate`) was first a spindle, widest near the middle, with a
  point of 12% of its length that read as a taper, and the user called the shape off.
  A real leaflet is a wedge with near straight sides from a narrow foot, widest about
  two thirds up, then rounded, with a short point set on the end. It is now the
  lesser of a wedge (`(a / 0.62)^1.35`) and a dome over the last third, their corner
  rounded by `OBOVATE_SHOULDER`, and `OBOVATE_POINT` on the end. Its teeth are double.
  Leaflets are half as wide as long (`PALM_WIDE`) and the five large ones stand 40
  degrees apart, so their broad ends touch or overlap as in the photos.
- Where two leaflets overlap, a place shows the upper one (the middle leaflet on top,
  those at the foot below), and the lower one is darkened beside the upper one's edge
  (`PALM_SHADE`). Taking the leaflet a place lies deepest in, as `compound()` does,
  merged the overlap into one blob without an edge.
- `PALM_OUTLINE` was refitted to the wider leaf, and
  `a_single_palmate_leaf_lies_within_its_outline` checks that no part of the leaf
  shows beyond the outline or beside the mesh. The mesh's knots are measured from the
  hub, the picture from the card's foot.
- `Phyllotaxis::Opposite` with `zigzag`: the sympodial rule turned every bud about
  the parent, and the second branch of a pair stood 70 to 110 degrees round from the
  first. Opposite buds now keep their decussate directions at the nodes along an
  axis, and the sympodial rule acts at the end fork only, on both buds of the last
  pair (`slot == last`).
- Skeleton: zigzag 1.0 with the locust's or the ash's counts gave needle twigs, narrow
  vases and poles over fifteen trials. The linden's counts made the first closed dome:
  four `levels`, `branch_falloff` 0.62, fourteen `branches`, `ramify` 1.35, with
  `zigzag` 0.3 for the end forks. `upturn` adds `Y × upturn × (level / levels)² × t²`
  to a branch's heading, so the last two orders curve up over their length and the
  limbs do not. With the cube of the level it moved the mean leaf by 9 cm.
- The last twigs have two joints, as the rowan's and the locust's
  (`candle > 0`), and `twig_radius` 6 mm is their floor under `zigzag`.
- A candle's card leans its normals up (`stood_card`, lean +0.6) where a hung
  raceme's lean down, or the panicle is lit from below. The planner stands it as it
  does a rowan's head (`Bearer`, `stand`), within `CANDLE_LEAN` of plumb.
- Conkers never grew at first: `stand` keeps a bearer `reach` clear of all wood from
  0.3 of its length on, and a fruit 2.6 cm from the end of its own twig is not. The
  stalk is now 12 cm (`CONKER_STALK`) and the reach 0.8 of a fruit. Two or three
  fruits sat 1.17 radii from the stalk's end and floated; they sit at 0.86.
- Bark is `Flaked` in grey-brown with `young_bark` under 6 cm, so the bole alone
  shows plates. `Scaly` read as dark tiles.
- Ages: a whip of 2.1 m, 6.8 by 4.6 m young (`branch_angle` 50, `upward` 0.5,
  `crown_taper` 0.7, eight `branches`), 14.4 by 13.6 m grown, 19.1 by 18.6 m old.
  Past maturity `limbs` fall to 0.96 of the preset's and `ramify` to 0.9: with
  `limbs` at 1.12 the old tree was 21 by 22 m and 398 000 triangles, and with `ramify`
  at 0.8 it carried less leaf than the tree of 0.85. Leaves are 1.3 of the preset's
  size on a sapling and 0.97 on an old tree.
- Every level of detail grew the plant again and laid its leaves again, 2 to 6 s a
  time for the four trees with a card for each leaf, and every time the planner was
  asked the same thing and gave the same plan. `woody::build` now keeps the last plan
  with what it was laid for (`LAID`, one to a thread) and gives it back when the next
  call asks the same. An export with four levels went from 21 s to 4 s for the horse
  chestnut and from 53 s to 7 s for the ash, and the generator's tests from 20 to 10
  minutes here. The snapshot did not change. On the CI's macOS runner the tests job
  had been cancelled at its 60 minutes on every pull request since the ash; its limit
  is now 90. The job ran the generator's tests twice, one run after the other, and came
  within half a minute of that limit; the two runs are now two jobs side by side.
- `LAID` is gone since 2026-12-29: `woody::studied` keeps the result of all the passes
  that only measure (`STUDIED`, one plant to a thread), so each level runs only the pass
  that draws it. The other changes of that day look at fewer things and find the same:
  a needle card's cells are cut finer (`CardParts`), leaves, wood and panicles near a
  bud come from a grid (`Cells`), `Faces` tests the triangles of a leaf together, and
  `each_texel` draws a picture on all cores. That is for the export and the editor:
  whoever grows plants on several threads or beside a running game wraps the growth in
  `texture::on_threads(1, ..)`, as `start_growing` and the `forest` example do. The
  voxel level draws pictures inside `at_lod`, so the wrap goes around the growth and not
  only around `render_with`. All must stay exact: a list may hold more
  than is needed and never less, in the order it had before, or the snapshot changes.
  To compare two builds use the instructions that `/usr/bin/time -l` counts; seconds
  change with what else runs on the machine.
- A review of the four trees found five defects, each with a test now:
  - The underside of the leaf was the currant's: `veined_below()` listed
    `PalmateCompound` and `draw` had no picture for it. `palm_below` draws the stalk,
    the seven midribs and the side veins, which are the ribs of the blade from below.
    They fade out 1.5 texels from their middle at 512: at the ash's widths they were
    rows of dots.
  - A card of several horse chestnut leaves (`spray` above 1) was as pale below as a
    single leaf and had no veins there. It is in `pale_below`'s list of such cards now.
  - With `leaves` off the tree had no candles and no conkers: without a plan of
    leaves `candle()` and `corymb()` draw nothing, and the plan was laid for leaves,
    panicles and shed twigs only. A plant with heads or candles now has its leaves
    placed whether it shows them or not, so the same twigs bear either way. The rowan
    kept its berries by chance, its `shed` being above `mosaic::DARKEST`.
  - A panicle, a head and a candle of one twig end asked for room under one key and
    were drawn into one part with one picture. A twig end now bears one kind:
    `panicle` or `cyme` before `corymb` before `candle` (`woody::corymbs`,
    `woody::candles`).
  - `mosaic::stand` did not file the room of what hangs (a cyme, a head of berries)
    among the cells that what stands looks through, so a panicle could stand through
    a cyme's fruits on a plant with both.
- Counts at seed 1: age 0 2.1 m, 2 600 triangles; 0.25 6.8 m, 27 800; 0.4 9.1 m,
  44 900; 0.55 12.0 m, 162 100; 0.7 14.4 m, 235 600; 0.85 18.2 m, 315 500; 1 19.1 m,
  331 900. Seeds 7 and 23 are 232 200 and 214 500 grown, 345 200 and 327 100 when
  old. Grown tree by part: leaves 149 000 (14 each), wood 80 900, candles 5 700 (4
  each). Levels at 0.7: 235 600, 145 300, 107 500, 96 600. With conkers in place of
  candles: 246 500.
- Beside the photos the crown in leaf is more open than a park tree's, which shows no
  sky through it and reaches the ground; the stem runs further up into the crown;
  limbs and twigs are fewer and thinner than the winter photo's; and from afar the
  candles are specks where the photo is white all over.
- Seeds 1, 7 and 23 at ages 0.25 and 0.7: no two leaves cross, and wood goes through
  at most one leaf in 300.

The oak (tree preset 0) was the first preset of all and the first of the old ones to be
grown again. The first one was a 9.5 m tree of 8 257 triangles with half-metre cards of
five leaves on it. The new one brought leaves in tufts (`LeafShape::Lobed`, `LeafShape::tufted`, `Grower::tuft` in
`woody.rs`, `plant/tuft.rs`), the cleft bark (`BarkStyle::Cleft`), an axis that goes on
as its last branch and limbs that swing (`CROOK`). All of it hangs on `tufted()`, so
no other plant's hashes moved.

- Published (sources in the pull request): 18 to 24 m in the open and wider than tall;
  a street tree of 27.6 cm trunk is 9.8 m tall, a 50-year town tree of 48.4 cm 15.1 m
  with a leaf area index of 3.8 and 419 m² of leaf; an open-grown trunk is 59 cm
  through at 75 years, 118 at 181, 158 at 291. The buds around the end bud make the
  strongest shoots and become the limbs; stems turn crooked where the end bud dies.
  Shoots of 10 to 25 cm in the light, 4 to 6 without branches, about 12 leaves to a
  shoot, two turns to five leaves. Blade 106 to 133 mm (other floras 50 to 120), stalk
  5 to 7 mm, 9 to 10 lobes, widest at about 60% of its length, eared at the foot,
  hairless and greyish beneath. A shade leaf has 2.5 times the area of a sun leaf.
  Young bark smooth and silver grey, old bark grey-brown in upright ridges cracked
  into short plates. Green wood 977 kg/m³, 8.5 GPa, 62 MPa. Dead wood in 53 of 55
  crowns of 150 to 330 years.
- No source found, so read off photos: the angles and number of the limbs, the number
  of orders, the length of the bole, the shape of a sapling, how many leaves crowd at a
  shoot's end, the fold of the blade, the width of the bark's ridges, how far and how
  often a limb swings. `leaf_size` 0.14 is above the published range: at 0.12 the crown
  would need a third more leaves for the same area.
- **The leaf** is one card of four triangles for `Cut::Full`: two a side from the foot,
  creased along the midrib. The corners stand outside the lobes (`LOBED_CORNERS`), and
  each droops by its own distance, which bends the blade along its length without a
  point on the midrib. In shade (`FLAT`) and at the far levels it is two triangles.
  `lobed_blade` draws both faces from one rim, the left half set off from the right.
- **A tuft** is `leaf_spray` leaves, one more or less, around the end of a short shoot
  (one three-sided spike) or of the twig itself. The lowest leaves are the largest and
  spread, the upper ones are smaller and stand up. Shade takes up to 0.6 of the leaves
  away (`SPARSE`) and grows the rest by up to a quarter (`LARGER`).
- A blade is laid as two triangles that meet at the midrib (`Kite`) and tried in eight
  places (`TRIES`) until no edge of it passes through a neighbour or its twig; with no
  place it is left out. `Tufts` files the blades in a grid. The check knows the kite and
  not the lobes, and no wood but the twig: at seed 1 a quarter of the leaves touch
  another and one in seven touches wood. The mosaic's planner was not used: it lays
  leaves in one layer facing the light, and an oak's tuft is a rosette in depth.
- **Each leaf takes the wind of the place it sits at**, between the joints of its twig
  (`at(0.4)` and the end). With the tuft's own seat for all of them the lowest came
  loose in a storm at levels 1 and 2. The short shoot turns about its foot
  (`Limb::and`); with the twig's sway alone it was drawn out.
- `MeshData::blade` with no `sides` draws no stalk and shifts the blade's heights so
  that it reaches its joint. A flat card lay off the twig before.
- **The skeleton.** An axis runs on as its last branch from its very end (`goes_on`,
  half the lean of the others, `GOES_ON`). With the last branch a little below the end,
  as on every other tree, each limb ended in a stub. A limb snakes about its heading by
  up to `CROOK` × `gnarl`, the stem by a quarter of that, and needs half as many joints
  again. `zigzag` and `gnarl` up to 1.8 without the swing were tried first and dropped.
- **Sap decides how long a limb gets.** The roots feed a path of `SAP_REACH` × the stem's
  height. Wood up to a fork uses that up, a side branch gets `SIDE_SHARE` of the rest and
  the axis that goes on gets all of it (`Branch::reach`). No branch uses more than
  `OWN_WOOD` of its share itself, so a long limb has to fork. The lowest limbs stay
  shorter in the shade of the others (`SHADED`).
- **The leader tops the crown.** No limb may stand above the centre. The stem's last branch
  is grown after its limbs, and its length comes from where they end: `OVER_LIMBS` (5%)
  over the highest, divided by how far a leader climbs for its length, which the pass before
  measured (`Crest`). It never dies or breaks. With `broken` above 0 a whole tree is grown
  first and lends its crests, so a storm that takes a limb leaves the leader as it was.
  `no_side_limb_of_an_oak_stands_above_its_leader` holds it for eight seeds at four ages.
- **The sides are even.** `even_out` compares twelve sides of the crown and lengthens or
  shortens each limb by up to `EVENED` (30%) towards the mean reach. Without it one limb
  stood out to 1.4 times the median reach at seed 1; it is 1.16 at most now at 0.7
  (`oaks_birches_and_willows_reach_about_as_far_on_every_side`). The factor has to act
  on the finished length: before the sap limit, the limit ate most of it. A side with no
  limb stays a gap, down to 0.56 of the median at seed 3 when very old.
- Published on how limbs share: shoots above hold a side branch back, and short water or
  nutrients can too but are not the main cause (Wilson 2000, Am J Bot 87:601); water
  transport slows tall trees often, not always (Ryan, Phillips and Bond 2006, Plant Cell
  Environ 29:367). No source gives the share a side branch gets, so `SAP_REACH`,
  `SIDE_SHARE`, `OAK_FORKS`, `OAK_SHOOTS` and the rest were set by eye against winter
  photos.
- `branches` is 16 at every age. It ran from 14 to 12 once, and at 0.505 the count rounded
  down on every branch of three orders at once: a third of the leaves went in one
  step (41 kg to 29). Phasing `shed` in with the coming order did nothing for it and put
  a second step at 0.46. `a_new_order_of_branches_comes_out_gradually` holds the oak at
  0.4, 0.5 and 0.6 now.
- **Bark.** `Cleft` is `Plated`'s painter with a finer net (22 by 8), longer runs and
  wider fissures. `young_wood` 0.15 and `young_bark` 1.8 cm keep limbs and twigs smooth.
- **What lies on the ground.** `Break::strip` broke thin tubes off a fallen trunk and
  knew no spikes, so 2 700 short shoots lay around the oak's log like hairs. A mesh now
  remembers its spikes as it does its tubes, and they go with the wood that thin. They had
  also hidden that a level could be heavier than the one before it: `cap` chose fine
  splinters by the reach of the outline, which moves by some per cent from level to level
  about its limit of 0.1 m. It goes by the limb's own radius now.
- Ages: a leafy cone 1.4 m tall, 5.4 m at 0.35, 9.6 m grown, 12.5 m very old and about
  as wide as tall. `leaf_density` falls from 2.0 of the preset's on a sapling to 0.8. Past
  maturity the tree gains no order (it has four) and sheds more, so a very old oak has
  about 0.7 times the triangles of a grown one.
- Counts at seed 1: age 0 1.4 m, 10 900 triangles; 0.2 3.6 m, 53 600; 0.4 6.1 m, 86 500;
  0.5 7.5 m, 217 000; 0.7 9.6 m, 261 700; 0.85 11.9 m, 230 000; 0.9 12.2 m, 194 700;
  1 12.5 m, 187 200. Seeds 7 and 23 are 265 400 and 280 600 grown, 210 200 and 207 500
  when very old. About 30 900 leaves at 0.7, where a real tree of 15 m has 210 000 or
  more. Levels: 261 700, 155 300, 116 500, 92 500; with cards the last two are 59 700 and
  8 600; the voxel level is 10 700. The limbs' own wood (`young bark`, 42 000 to 44 000)
  hardly gets lighter from level to level: its rings are held by the twigs that sit on
  them.
- Tried and dropped: 12 `branches` with short first shoots (bare low limbs and clumps of
  leaves), `leaf_density` 7 to 8, crowns of 530 000 to 640 000 triangles. For the leader:
  holding the upper limbs back by a fixed factor (a spire on some seeds, limbs over the
  leader on others), an estimate of where the leader ends (limbs 5 to 17% above it), and
  `OVER_LIMBS` at 3% (level with a limb to the eye) and 8% (a knob on the crown).
- Judge the crown from the app's default camera and from several sides. One chosen angle
  hid a limb that stood far out.
- Beside the photos: the crown is narrower than a park oak's and its foliage starts
  higher, with fewer heavy lobes; the trunk is stout for its height (68 cm at 9.6 m,
  the age range follows the published girths and not the heights); no acorns, no
  catkins, no leaves that hang on brown through winter.

The birch (tree preset 1, *Betula pendula*) was the second of the old ones to be grown
again. The first one was a 9.1 m tree of 10 974 triangles. The new one brought shoots that
hang (`WoodyParams::hang`), a leader that rules its limbs (`apical`), the triangular leaf
(`LeafShape::Deltoid`) and a stem in three skins (`birch_bands`, `BarkStyle::BirchFoot`).
`hang` and `apical` are 0 on every other plant but the willows.

- Published (sources in the pull request): blade 3 to 7.5 cm long, triangular, cut
  straight or wedged at the foot, 5 to 8 vein pairs, double-toothed, on a stalk of 7 to
  30 mm. Shoots 1 to 2.5 mm thick, hairless, warty; upright branches whose thin outer
  shoots hang on older trees; black marks where branches meet the stem; bark brown when
  young, then white, then dark and cleft at the foot. 1.3 m at 3 years with hardly any
  side shoots of the second order, 3.9 m at 6 and 9.2 m at 10 with four orders, and never
  more than four. Usually 10 to 15 m, up to 25 or 30; crown 0.6 of the height; crown
  diameter in metres = 0.761 + 0.186 × trunk diameter in centimetres; trunk 40 cm at 30 to
  40 years, 50 cm at 40 to 60.
- No source found, so read off photos: the angle and number of the limbs, leaves to a
  short shoot, how far the shoots hang, the width of the marks on the bark.
- **The leader.** `apical` limits a branch to what its parent still has ahead of it, and a
  side branch to `SIDE_SHARE` of that, as the oak's sap does. At the top that leaves
  nothing, so a shoot of the stem gets `TOP_SHOOT` of the stem's length at least.
  `even_out` runs for `apical` too. It is off with `broken` above 0, and an old birch with
  `broken` had a shelf of long low limbs, so its age range keeps `broken` at 0.
- **Shoots that hang.** The last order leaves its branch over the side (`OVER_THE_SIDE`),
  is pulled down all along (`HANGS`), and grows `STRINGS` longer. A limb bends over its
  outer half (`ARCH_OVER`). Three segments to a hanging shoot are enough, and four sides
  to the branches they hang from. `hang` runs from 0 on a sapling to 1.2.
- **The leaf cards** are pieces of a hanging shoot: 13 leaves, blades of 5 cm at
  `leaf_size` 0.42. They lie close to it (`HANG_CLOSE`) and face every way about it. A
  leaf relief of 0.6 made the blades look corrugated; it is 0.08.
- **The stem** is cut where its skin changes: "old bark" as high as one tile (cork, white
  at the tile's top so that the seam does not show), "bark", and "young bark" above the
  radius `young_bark`. Neighbouring bands share a ring. The foot turns to cork between the
  radii in `CORK_FROM`. `BirchFoot` is not in `BarkStyle::ALL`: alone on a stem it would
  repeat its white edge.
- The first range of `trunk_radius` doubled it, to a foot of 83 cm at 15 m. It is ×1.4 now,
  60 cm.
- `Wood` is green European birch from Lavers (1983): 9.9 GPa, 63 MPa, 930 kg/m³. With the
  first birch's 8.2 GPa the long shoots were drawn out by 21% in wind and the voxels by 11%.
  Birches are slender (17.4 m on 18.6 cm at breast height stands 1.5 times below buckling),
  so `trunks_stand_well_below_their_buckling_height` asks 2.5 of this one and 3 of others.
- It sheds little, so `twigs_left_in_the_dark_are_shed` uses the elm and the poplar now.
- Tests: `a_birchs_leader_stands_above_its_limbs`, `a_birchs_last_shoots_hang`,
  `a_birch_turns_white_and_then_dark_at_its_foot`,
  `oaks_birches_and_willows_reach_about_as_far_on_every_side` (1.35 for the birch: a young one
  has few limbs to a side, and seed 11 reaches 1.28 at age 0.35).
- Counts at seed 1: age 0 1.45 m, 3 900 triangles; 0.35 7.2 m, 21 300; 0.7 10.4 m, 53 800;
  0.85 14.0 m, 75 900; 1 15.0 m, 80 100. Levels: 53 800, 38 600, 27 700, 22 800; with
  cards the last two are 13 100 and 1 700; the voxel level is 2 800.
- Beside the photos: the crown is 5.5 to 5.9 m wide at 0.7, where the published formula
  gives over 8 for its trunk of 41 cm at the ground; the lower levels show larger leaves; no
  catkins.

The weeping willow (tree preset 5, *Salix* × *sepulcralis* 'Chrysocoma', the golden one) was
the third. The first one was 8.5 m tall with 12 500 triangles: a few strings of broad leaves
under an open top. The new one brought `WoodyParams::curtain` and `parted`, a card of 110
leaves (`LeafShape::Trailing`) and the bark `BarkStyle::Braided`. Moon willow (13) is built
on it and changed with it.

- Published (sources in the pull request): stout branches that rise at 45 to 50 degrees,
  side branches that hang steeply, usually to the ground; young wood clear yellow, greyish
  yellow in its second year; leaves 7.5 to 11.5 cm by 1 to 1.6 cm, finely toothed, blue-grey
  beneath, on a stalk of 6 to 10 mm; bark grey-brown, moderately fissured; bright yellow in
  autumn; 15 to 20 m tall and about as wide, the largest on record 23 m on a trunk 1.2 m
  through; grown in 10 to 20 years.
- No source found, so read off photos: how long and how thick the hanging shoots are, how
  far apart their leaves stand, the number of the limbs, growth by the year.
- **The curtain.** With `hang` and `curtain` the last order are strings of `curtain` metres
  (8 here, times `STRING_LENGTH`), whatever branch they grow from, and no longer than the
  way down to `CLEAR_OF_THE_GROUND`. They are 9 mm thick at the foot, three-sided, run out
  to a point, and have two stretches or one for every four cards. The branches that bear
  them arch over (`LADEN`).
- **A new order of strings** joins one by one at full length (`FIRST_STRINGS`, then more
  with `shoots`). Strings that all started short left the tree almost bare between ages
  0.38 and 0.45; all of them long at once made 60 000 triangles at 0.38. Render ages
  between 0.35 and 0.7 too, in winter.
- **The trunk parts** as `parted` goes from 0 to 1 with age. The young tree has one leader.
  The trunk of the grown one gives up `BOLE` of its height, and its limbs are as long as
  those of the stem it would have been, wind (`WINDS`, `WINDING`) and end on the dome. The
  last limb takes over in the middle (`crowns`: `TAKES_OVER`, `TO_THE_TOP`, `CLOSED`): it
  has more branches than the others (`CROWNED`), and the last of them leaves at its very
  tip, or that tip stands up as a stub.
- **The dome** is half an egg on a cylinder (`DOME`), narrower over a young tree
  (`YOUNG_DOME`), whose side limbs came level with the leader under the wide one. A winding
  limb ends up elsewhere than it set out for, so its length is found by walking it
  (`in_dome`, `GROWS_ON`). The top rises over the stem's tip only as the trunk parts
  (`DOME_RISE`). Limbs crowd towards the tip (`CROWDED`), and what grows on them towards
  their ends (`OUTWARDS`), or the curtain is thin at the crown's edge. Side shoots lean out
  (`DOME_SIDE`), about the tip almost level, and spread by `DOME_SPREAD` there.
- **Look at the top bare.** Leaves hid a last limb that folded over like a hook, with every
  string of the top in one golden strand. Without `DOME_SPREAD` it is back; with side
  shoots there as steep as elsewhere two of them stand over the leader like ears.
- Tried and dropped: a limit by height alone gave a flat top, a cone a narrow column with a
  plume, limbs steeper near the tip a topknot, and a higher `DOME_CLIMB` more young limbs
  beside the leader.
- **Rounding is output.** Regrouping the sum that steers a branch moved the mesh hash of 33
  other plants with every new parameter at 0. Add a term at the end of such a sum.
- **The leaf cards** lie end to end along a string (`ALONG_THE_STRING`), each turned from
  the last by `TURNED_NEXT`, because a card on edge does not show. The last one is cut to
  end above the ground. A single plane seen from its edge leaves a gap, so the outermost
  strings can look like separate clumps.
- `Wood` is green white willow from Lavers (1983), the nearest parent measured: 4.8 GPa,
  36 MPa, 770 kg/m³. `reaction` is the default now; `hang` does what 0 was there for.
- The ends of the strings swing by 4.7 to 4.9 m in a wind of 1 at 0.7 and up to 6 m at age 1
  (`wind.sway` times the height, seeds 1, 7 and 11).
- The trunk at breast height is 0.63 m through at 0.7 and 0.90 m at age 1. Slice the mesh to
  get it: the stem that `export` prints is measured at the ground, 0.93 and 1.25 m.
- Tests: `a_willows_curtain_hangs_to_just_above_the_ground`,
  `a_willows_leader_stands_above_its_limbs` (the highest wood is near the middle),
  `a_grown_willows_trunk_parts_into_its_limbs`,
  `oaks_birches_and_willows_reach_about_as_far_on_every_side` (1.42 for the willow, which
  has sides with no limb).
- Counts at seed 1: age 0 1.4 m, 2 100 triangles; 0.15 4.5 m, 8 800; 0.35 7.4 m, 13 000;
  0.7 11.7 m, 29 700; 1 14.5 m, 33 400. Levels: 29 700, 20 100, 14 800, 11 500; with cards
  the last two are 6 900 and 2 700; the voxel level is 8 400, because the strings fill many
  cells.
- Beside the photos: the bare curtain is thinner than a real one (more strings cost
  triangles); the strips of the bark are longer and smoother; 14 to 15 m tall at age 1
  against a published 15 to 20 (the crown is 15 to 16 m wide at seeds 1, 7 and 11, against
  15 to 20); no catkins.

The apple (tree preset 2, *Malus domestica*) was the fourth. The first one was 6.5 m tall with
10 058 triangles: a few long limbs, one of them over the top, and loose sprays of light
green leaves. The new one shares the oak's tufts and brought `LeafShape::Serrate`,
`BarkStyle::Crusted`, `TextureSpec::Pome` with `WoodyParams::fruit_dimple`, and
`WoodyParams::flower_blush`. Moving the oak's numbers into `tuft::Habit` moved no hash of it.

- Published (sources in the pull request): 2 to 10 m tall in an orchard, 4.5 to 9 m by the
  same width in North American handbooks, up to 15 m wild; twisted trunk, low branching, long
  shoots and spurs under 3 cm; bark smooth with raised lenticels, later grey, thin and
  scaly; leaf 4 to 13 cm by 3 to 7, elliptic-ovate, finely saw-toothed, downy beneath, on a
  stalk of 1 to 3.5 cm; flowers 3 to 4 cm, four to six on a spur, pink in the bud and white
  open; fruit 6 to 12 cm, 150 to 350 g.
- No source found, so read off photos: the number and the angles of the limbs, the clear
  trunk of an old tree, leaves to a spur, pairs of side veins, growth by the year. No green
  wood was found measured either: `Wood` stands as it did.
- **`tuft::Habit`** holds what differs between the oak and the apple: how far the roots feed
  the wood (`sap`, 2.7 heights here, because the stem ends where the crown begins), how far
  the leader ends above the highest limb (`over`), the shoot under a tuft, the angles of its
  leaves and the outline of a blade (`blade`).
- **A wary species** (`Habit::wary`) is grown once more before the pass that is kept, to see
  where its wood is (`tuft::Wood`). Its leaves and fruits then keep clear of all wood and
  not of their own twig alone. A blade is six triangles over its true relief (`Kite::rib`,
  `drawn`): two flat ones missed leaves that arched into each other.
- **Fruit** hangs from the spurs of a tufted plant with `fruit_dimple` above 0 (`pomes`). It
  is laid before the leaves, as three squares (`Kite::ball`), and the leaves keep out of it.
  Few hang near the top (`high`): the shoots there make wood.
- **Blossom** is off, since the preset stands in September. One head stands on the end of
  a spur, `tuft::HEAD` above it. With the hawthorn's round petals and dark anthers it looked
  wrong; `flower_blush` above 0 draws egg-shaped petals that part, pink rims and buds, and
  yellow anthers.
- **The bark** is thin flakes over pale skin with buff patches. The flakes are broader than
  they are in some photos and lie in a more even net.
- On a very old tree one or two bare twigs stand on the trunk below the crown (seed 7 at
  age 1). They are dead limbs from the age range of `dead`.
- `broken` can take a limb that ends near the top, and the old tree then stands lower than
  its leader alone would. The height's age range ends at 1.2 so that it still outgrows the
  tree at 0.75 (`a_sapling_is_not_a_small_old_tree`, seed 7); 1.15 did not.
- Tests: `an_apples_leaves_keep_clear_of_each_other_and_of_its_wood` (one leaf in 50 at most
  at 0.7, one in 30 at 0.35, one in 12 at 0.1), `an_apple_bears_inside_its_crown`,
  `no_side_limb_of_a_tufted_tree_stands_above_its_leader`,
  `broad_trees_reach_about_as_far_on_every_side`.
- Counts at seed 1: age 0 1.0 m, 5 600 triangles; 0.15 1.6 m, 17 500; 0.35 3.1 m, 27 300;
  0.7 5.0 m, 120 400; 1 6.2 m, 145 800. Levels: 120 400, 64 100, 45 400, 34 100; with cards
  the last two are 23 000 and 4 600; the voxel level is 11 000. The crown is 5 to 6 m wide
  at 0.7 and 6 to 7.5 m at age 1 (seeds 1, 7 and 23). The trunk at breast height is 0.21 m
  through at 0.7 and 0.46 m at age 1 (seed 1); an old orchard tree in Kent has 0.73 m.
- Beside the photos: old limbs run less level and wind less; the young tree is denser than a
  planted whip; the lower levels show larger leaves.

The maple (tree preset 4, *Acer saccharum*) was the fifth. The first one had loose sprays of
leaves on long bare whips. The new one shares the tufts too and brought
`LeafShape::FiveLobed`, `BarkStyle::Shaggy` and `WoodyParams::leaf_late`.

- Published (sources in the pull request): one trunk with ascending limbs under a dense egg
  of a crown; 25 to 35 m in a forest, 15 to 24 m in towns; about 5 m at ten years and 30 cm a
  year after that; a crown of 3.7 m + 15.8 times the trunk's width at breast height (Smith and
  Gibbs 1970); leaves in opposite pairs, 7.5 to 15 cm long and as wide, with five lobes, on
  stalks of 4 to 8 cm, paler beneath; slender twigs, no spurs; bark smooth and grey, later in
  long plates that curl out along one edge; seed crops every two to five years.
- No source found, so read off photos: the number and the angles of the limbs, the clear
  trunk, the size of the plates. No green wood was found measured; `Wood` is an estimate.
- **Pairs** (`Habit::paired`): the lowest pair opens to the two sides of its twig, each next
  one a quarter turn on. A leaf without room is left out, and its partner stays.
- **The tuft on the end of a twig** sits on the twig's last stretch (`last` in `tuft`). A
  twig of more than four nodes has three stretches, and a line from its tip past two of
  them cuts the bend: the lowest pair hung in the air (`nothing_floats`).
- **Shoots block leaves** (`Habit::shoots_block`): the shoots are as long as the leaves, and
  6% of the leaves at age 0.35 went through one. `tuft::Wood` holds them now, for the maple
  alone.
- **The leader goes by the weighed crown** (`Habit::limber`). The young shoots sink under
  their leaves, which the light passes do not know, and up to age 0.3 a limb stood 4% above
  the leader. The passes from the mosaic on take the crests of the weighed pass (`heavy` in
  `raise`). A tree with broken limbs keeps those of the whole tree.
- **The hub of a leaf lies still** (`Relief::hub`). The lobes meet where the stalk ends, and
  each flutters along its own normal: in a strong wind the outer blade came off its foot
  on a young tree (`every_age_holds_together`).
- **Late leaves** are a part of their own, "shaded leaves". `sunned` decides by the light a
  tuft gets and its height in the crown, and `Seasons` turns them 0.4 times as far.
- **The ranges past 0.7** were laid by the triangles. A tree that grows on evenly had 300 000 at
  0.79, between two ages that both looked fine, so sample every 0.03 there. `ramify`,
  `shed`, `leaf_size` and `leaf_density` change early (`late` at 0.3), and the limbs end
  shorter: at 1.04 of the preset's length the old crown was 20 m wide, for a published 16.
- No fruit: there is no code for paired winged seeds, and most years a tree bears few.
- Tests: `a_maples_leaves_sit_in_pairs`,
  `a_maple_turns_from_the_outside_in`, `a_maples_leaves_keep_clear_…` (one leaf in 50 at most at
  0.7, one in 30 at 0.35, one in 12 at 0.1), and the two for all tufted trees above. An old
  tree that has lost its highest limb (seed 7 at age 1) leaves its leader standing 10% clear,
  so that limit is asked of whole trees.
- Counts at seed 1: age 0 1.9 m, 15 200 triangles; 0.15 4.4 m, 51 800; 0.35 7.6 m, 106 400;
  0.7 12.5 m, 251 900; 1 17.1 m, 200 900. The most seen is 258 400, at 0.75. Levels: 251 900,
  125 500, 94 600, 75 200; with cards the last two are 61 900 and 11 600; the voxel level is
  12 900. The crown is 10 to 12 m wide at 0.7 and 13 to 15 m at age 1 (seeds 1, 7 and 23). The
  trunk at breast height is 0.42 m through at 0.7 and 0.78 m at age 1 (seed 1).
- Beside the photos: the old crown is lighter than the densest trees, and the lower levels
  show larger leaves.

The cherry (tree preset 3, *Prunus × yedoensis* 'Somei-yoshino') was the sixth and the last
of the oldest trees. The first one had leaves and single blossoms together on a few long
limbs. The new one stands in full bloom without a leaf, as the real one does, and brought
`LeafShape::DoubleSerrate`, `BarkStyle::Welted` and `WoodyParams::flower_first`.

- Published (sources in the pull request): 10 to 15 m tall, an umbrella wider than high;
  flowers before the leaves, 3 to 6 in an umbel on last year's twigs, 3 to 4 cm wide with
  five notched petals, deep pink in the bud, near white when open; leaf 8 to 12 by 5 to 7 cm,
  double serrate, paler beneath, its stalk 1 to 1.5 cm (Flora of China); bark dark with
  lenticels in level rows. A fit through 157 street trees in Japan (NILIM) gives 9.1 m of
  height, 0.53 m of trunk and 11.4 m of crown at 40 years, 10.8 m, 0.77 m and 15.5 m at 60,
  and a crown wider than high from about 21 years on.
- No source found, so read off photos: the number and the angles of the limbs, the height of
  the fork, bunches to a metre of twig. No green wood was found measured; `Wood` is an
  estimate.
- **Blossom before leaves** (`flower_first`). `bunches` in `woody.rs` lays the blossom on
  the wood. The leaves grow too, keep clear of the wood as ever, and are dropped while the
  plant blooms; from autumn on they show and the flowers are gone, see "Seasons". The
  parameter is left out of a file when it is off, so no other plant's exported hash moved.
- **Bunches.** The first version drew an apple's flat head on a domed card, and close up it
  looked like one. A cherry's flowers hang in umbels: each is a cup on a stalk of 2 to 2.5 cm,
  and all stalks of an umbel start at one bud. `TextureSpec::Umbel` (`umbel` in `texture.rs`)
  draws three spurs that way. It places the flowers in space and looks through them at each
  texel, so they hide each other and turn their sides and backs. A petal is an oval with a
  small notch, the sepals show between the petals, and some 30 stamens stand round a pink
  throat. With petals broad enough to overlap, the flower read as a disc.
- **The card of a bunch** (`MeshData::bunch_card`) is a square folded along a diagonal, two
  triangles in place of four. The fold goes through the wood, and the middle stands
  `BUNCH_SEAT` card widths off it, about the length of a spur. With a ball beside its twig
  about 200 of 13 000 hung free. Lower levels grow a bunch about its twig, not about its
  middle, for the same reason. The cards are smaller and three times as many as before.
- **One cloud.** With their own normals the bunches were a speckle of light and dark.
  `BUNCH_PUFF` leans them away from the middle of the crown. The petals keep the usual
  translucency of 0.3: the light is divided between the two faces, and more of it through
  the petals darkened the crown, at 1 a whole side of it.
- **The leaf** was too broad (1.6 to 1), widest too low and without a drawn-out tip. It is
  now twice as long as wide and widest near its middle, with some nine arched veins to a
  side, fine glandular teeth, a tip that leans to one side, two glands at the foot of the
  blade and a stalk of 1 to 1.5 cm (`CHERRY_OUTLINE` and the constants above it). A
  `leaf_droop` of 1.2 lets the leaves hang from their spurs. The fold in `relief.rs` and the
  kite in `tuft.rs` follow the outline: move all three together.
- **The umbrella.** The stem parts low (`Habit::sap`), the lowest limb is hardly shaded
  (`Habit::shaded`, a constant of `woody.rs` before), and an `upturn` below 0 bends the ends
  of the low limbs down (`arching`). `Habit::limber` and a small `over` keep the leader just
  above the limbs: without them seed 2 had a spire, and at 0.015 a limb of seed 7 passed it.
- **The bark** has corky welts across the stem in belts, with pale lichen. A tile is three
  times as tall on the stem as it is round, so marks across it need many rows and few
  columns. Young wood is smooth and red-brown (`young_bark`).
- Tests: `a_cherry_blooms_before_its_leaves`, `a_cherrys_stem_bears_no_blossom`,
  `a_cherry_grows_broader_than_high`, `a_cherrys_leaves_keep_clear_…` (one leaf in 50 at most
  at 0.7, one in 30 at 0.35, one in 12 at 0.1), and the two for all tufted trees above. A
  cherry that has lost its top may have a limb 15% above the stump of its leader, and its
  reach may differ by half from side to side: it has four or five limbs in all.
- Counts at seed 1, in bloom: age 0 0.95 m, 2 700 triangles; 0.15 2.1 m, 11 400; 0.35 5.3 m,
  15 200; 0.7 8.6 m, 165 300; 1 10.0 m, 215 500. Seeds 7 and 23 have 217 400 and 218 100 at
  age 1. In leaf the tree of seed 7 has 187 800 at 0.7 and 311 000 at age 1. Levels: 165 300,
  110 900, 78 100, 57 400; with cards the last two are 28 600 and 4 600; the voxel level is
  21 700. The crown is 12 to 14 m wide at 0.7 and 15
  to 17 m at age 1, the tree 8.6 to 10.0 and 9.9 to 11.6 m tall (seeds 1, 7 and 23). The trunk
  at breast height is 0.44 to 0.63 m through at 0.7 and 0.54 to 0.60 m at age 1; the published
  fit has 0.77 m at 60 years.
- The voxel level bends more than other plants' (`voxels_are_the_same_plant_with_less`
  allows the cherry 0.12): the blossom fills cells between low limbs that swing apart. Seeds
  1 to 24 are at 0.090 to 0.118 usually and none floats; seeds 10, 19, 20 and 24 pass 0.5 at
  most, 0.58 being the worst. A `flexibility` of 0.75 takes seed 3 from 0.118 to 0.113, and
  stiffer wood than that is no cherry's.
- Beside the photos: blossom in the shade is greyer, an old trunk is slimmer, and the lower
  levels show larger bunches.

Palms (`frond.rs`) plan the crown before the trunk, because the trunk bends under it:
fronds and coconuts are drawn into `Frond` and `Nut` lists first, in the order the
random numbers were always drawn, then the trunk is bent and everything is built. Dead
fronds draw their numbers last, so `dead_fronds` changes nothing else. Palms return
bend and sway in metres, like `woody.rs`.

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

`grow()` in `crates/verdant-plants/src/plant/mod.rs` builds each level, then runs two
passes on every part:

- `MeshData::simplify`: removes triangles from solid parts of lower levels.
- `MeshData::optimize`: welds, then orders for the vertex cache (meshoptimizer's FIFO
  pass), overdraw and fetch.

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

### Cards

`Lod.cards` (0 = none) says how many orders up from the twigs a level draws as cards;
`Lod::levels_with(n, true)` gives the last level 2 and the one before it 1 for three
levels or more; with two it gives `[0, 1]` (level 0 is always the full plant).
`cluster_level` turns that into the branch order, never the trunk. Trees, bushes and
conifers read it (`PlantKind::has_cards`).

- `cards::plan` grows the full plant again with a `Recording` on the builder, which
  notes the index range of every part between `begin_cluster` and `end_cluster` in
  `Grower::grow`. From that it lays a billboard cloud per cluster, packs the atlas
  tiles and keeps the triangles to draw. The atlas itself is drawn lazily by
  `CardAtlas::render` when the texture is asked for, tile by tile at 2×2 samples.
- The cloud: planes through up to `JOINTS_TRIED` joints (past the foot), facing the
  three principal axes or 40 hemisphere directions, are scored by the unclaimed area
  that fits within `CARD_DEPTH` of the cluster's size; the best is laid, its faces
  claimed, until `MOST_CARDS` or the best plane's score is under `LEAST_SHARE` of the
  cluster's area. The score is weighted (leaves × (0.2 + 0.8|cos|), wood × 0.4), so
  edge-on or wood-only leftovers need up to 15% or 7.5% of the area for a card. The rest
  go to the nearest card that also faces them. A leaf (thin triangles sharing
  corners) then goes whole to its largest triangle's card and is turned about its
  middle until the card shows `LEAST_SHOWN` of it; pieces over `TURNED_SIZE` of the
  cluster (hanging strands) are not turned.
- What was tried: one or two crossed cards per cluster showed every leaf twice and
  looked like two flat sheets. A fit test that needed every corner of a leaf near the
  card (not its middle) left a quarter of the area unfitted, which ended on the
  nearest card as confetti and added cards. Pressing a leaf flat onto a card it
  stands across drew a streak; that is what the turn fixes.
- **View cards.** Every face is drawn on one card, the one it lies in, and a card
  seen edge-on fades out. A spruce's branches are flat, so all their cards were level:
  from the side a far spruce was a bare trunk (in the forest that was level 2, from
  about 6 to 15 tree heights away). After the cloud is laid, each candidate direction
  is scored by what the cluster shows from there (thin area × |n·d|) less what the
  laid cards show (their picture, foreshortened and faded as `card_kept` fades it).
  While the largest gap is at least `VIEW_SHARE` of the fullest view, one more card
  faces that way with a true projection of the whole cluster, up to `MOST_VIEWS`.
  Conifers only: trees and bushes would get them too (10 to 12% more triangles at
  their card levels), and nothing of theirs was bare, so their cards stay as they
  were (`default_card_levels_of_trees_and_bushes_are_what_they_were`).
- **The bake keeps coverage.** A needle covers a quarter to a half of a texel and
  fails the alpha cut of 0.5, so thin foliage vanished from small tiles. `render`
  scales each tile's alpha up until as many texels pass the cut as the picture
  covers. It never lowers alpha. Conifers only (`Bake::keep_coverage`): it also
  shifted the soft edges of every tree and bush atlas, which rule 5 forbids.
- **Rings.** A conifer has one order of branches: with cards, each branch off the
  trunk is a cluster on a stick of its own wood, whatever the depth. With `rings: true`
  (a `Lod` field, off in every level `Lod::levels_for` makes, so no old plant changes)
  each ring of branches is one cluster (`Builder::ring_level`, `ringed` in `conifer.rs`): `RING_CARDS` (one)
  plane and its view cards, fixed to the trunk where the ring leaves it, and nothing
  of the branches' wood is drawn. A spruce goes from 327 cards and 3081 triangles to
  51 and 309. Voxels stay with the branches whatever the depth
  (`voxels::plan` records without rings). The ring's cards sway with the trunk only.
- **One plan per (plant, depth).** `cards::plan` keeps the last plan it laid (a
  thread-local), so two levels with the same depth share their cards and their atlas.
  The forest example keys the atlas texture on the atlas itself for the same reason.
- At the level itself `begin_cluster` emits the cards into part `"cards"` and returns
  true; the grower then mutes the builder for the subtree (the `muted` counter, so it
  nests with shed twigs) and still grows it, so the random numbers stay in step.
- The card mesh is a fan around the anchor vertex. Every vertex takes sway and limb
  from the cluster joint nearest to it (the anchor lies on its joint), and the
  cluster's phase; the corners add `CARD_FLUTTER`, the anchor none. The anchor on the
  wood is what keeps cards on the plant in `nothing_floats`-style checks.
- `TextureSpec::Cards` is `#[serde(skip)]`: it lives only in a grown plant, never in a
  parameter file. Export matches materials on name and texture, because two carded
  levels have two different atlases under one name.
- **Undersides.** A cluster of leaves with an underside of their own (`veined_below`)
  shows both faces to either side. `render()` writes two shares per pixel to the atlas's
  normal map: undersides seen from the front in alpha, leaves of any side in blue
  (`NO_LEAF` for none, 255 for all; the shader rebuilds the normal's z from x and y, see
  `card_normal`). From behind, a pixel shows the leaf share less the front's undersides.
  `Below` holds how pale and felted the undersides are, and `far_leaves` in `wind.wesl`
  mixes the two faces and the light through them. One leaf share for a whole card turned
  berries, blossoms and twigs white from behind, so keep it per pixel
  (`far_levels_tell_berries_from_leaves`). Without it
  the oak's cards were at 0.74 of the full plant's brightness and the apple's at 0.56; now
  they are at 1.03 and 0.99. The generic `underside()` must stay off there: on top of this
  it put the oak at 1.26. Exports write a plain normal map (`TextureSpec::plain_normal`).
- **Traps.** The plan regrows the whole plant for every carded level (about 3× the
  export time). A card seen edge-on is a thin line of leaves, so the viewer's shader
  fades cards out between |n·v| 0.45 and 0.2 (`card_kept` in `wind.wesl`, switched on
  by `shape.y`, which `WindExtension::with_look` sets for a `TextureSpec::Cards`
  material). It drops pixels in a fixed screen pattern; a band from 0.12 to 0.4 left
  edge-on cards as dotted lines. Shadows don't fade (the default prepass fragment), and
  a glTF file carries no fade: an engine has to do its own. Cards drop glow,
  iridescence and pulse; the gradient is baked in. Cards and voxels take the leaves'
  translucency (`look.translucency` of `"leaves"`), and glow and gradients on the parts
  a carded or voxel level still draws measure the tips against the plain level's
  furthest sway, so they don't change when the clusters leave. The
  tests' atlas coverage floor is 0.5% because the thorn-moss tree's hanging strands
  cover under 2% of their tiles. `cards_are_the_same_plant_with_less` and
  `glb_holds_the_cards_of_each_level` hold the rules; presets without `--cards` are
  unchanged (the stored hashes pass untouched).

- **Conifers.** A conifer has one order of branches, so its cluster is every branch
  off the trunk at either depth (`clustered` in `conifer.rs`: `cluster_level(2) ==
  Some(1)`), spruce branches and pine limbs alike. A card level thins out branches as
  the plain level does (`keeps_twig`), and keeps of a carded branch's wood only a
  3-sided stick from its foot through the joints its cards hang on (`coarse`,
  `Builder::cluster_anchors`); the cards show the rest. What failed: muting all the
  wood left one or two cards per plant touching nothing (`nothing_floats` in
  `cards_are_the_same_plant_with_less`); the full wood under every branch made the
  small spruce's last level 3862 triangles against 1716 without cards; a straight stick
  from foot to tip still missed a card on Spruce seed 1. A voxel level keeps every
  branch (`voxelled`: voxels are made from all clusters of the full plant, and a
  thinned branch's voxels would float) and draws no wood under them; a stick there
  stuck out of the cubes as bare spikes.

### Voxels

`Lod.voxels` (serde default false) draws what `Lod.cards` picks as solid voxels
instead; `Lod::levels_for(n, cards, voxels)` puts it on the last level only
(`crates/verdant-plants/src/plant/voxels.rs`).

- `grow` on a voxel level grows three times: the plain level, the level with the
  clusters left out (`Builder.voxels` makes `begin_cluster` return true), and, if
  `voxels::plan` fits in 3/4 of the difference, the level again with the voxel part
  added after `build`. Otherwise it returns the plain level.
- `voxels::plan` uses `cards::record` (the full plant regrown with cluster triangle
  ranges), samples every cluster triangle at n² sub-triangle centroids (no further
  apart than half a cell) into a global grid of `CELLS` cells up the plant, fills the
  densest cells until `FULLNESS` of the hidden leaf area, keeps 26-connected groups
  that touch a root cell or reach one by BFS through bark cells (a group an earlier
  group's path ran through is kept whole: it hangs on that path), and emits only
  exposed faces. A coarser grid (×0.8, ending at exactly `COARSEST`) is tried while
  the budget isn't met or a grid comes out empty.
- Root cells come from the bark the level still draws (`plan` gets the level without
  clusters, `voxels::Wood`): bark triangles (not `beards`: they hang from the wood and swing with the strand) are
  sampled 0.2 cell apart, a sample
  counts only `DEEP` (0.2 cell) or more inside its cell and stands for its share of
  the triangle's area, and a cell takes the phase with the most bark area in it. Roots used to be the cells the clusters' own branch
  joints ran through; simplification often drops those branches at the last level, so
  a shell hung on wood that wasn't drawn (9 floating cases on seeds 1–30, 4 after the
  shells below). Bark that only grazes a cell left 5 cases floating: the contact held
  at rest and was lost in wind.
- Wind: every kept cell gets a phase by BFS (26-neighbours) from the root cells.
  Cells of one phase share corners; a face is built between cells of different
  phases too, so each phase is a closed shell. A corner takes a blend of the drawn
  bark of its phase around it (`Wood::wind_at`): every bark triangle at its closest
  point, sway and `Limb` interpolated there, weighted `(1 − d²/R²)²/(d² + s²)²` with
  s = 1.5 cells and R = `REACH`·s = 12 cells (offset is linear in both, so a blend of
  one phase is a valid wind). Bark beyond R counts not at all, so a dense trunk far
  off can't outweigh the bark beside a cube. R = 4·s stretched lantern seed 16 to 0.71;
  R = 8·s and 12·s pass. R grows to `FAR` (1.5) times the distance of the nearest bark
  where that is more: the willow's curtain hangs up to 7 m below the bark the level
  draws, and near R one corner of a cube followed the limb and the next the still trunk
  (0.91 on willow seed 2; 0.45 is now the most of seeds 1 to 20, and 2 or 3 times gives
  the same). `a_willows_curtain_keeps_its_cubes_square` holds the seeds that failed.
  One shared skin with nearest-joint corners drew bush cubes out by p95 0.2, max 1.6
  at strength 2.5 (stems have ~30 phases). Seeds 1–60: no floats; counting edges
  pushed shorter as well (`out_of_shape`), worst max 0.24 (flowering bush), bushes ≤
  0.24, other trees ≤ 0.08; guarded in
  `voxels_are_the_same_plant_with_less` (p95 0.1, 0.12 for the cherry, max 0.5; it was 0.4 until the oak
  grew in tufts, whose seed 7 is at 0.44, the next of forty at 0.37). Thorn-moss was at
  0.31 and lantern 0.26 while the beards counted as wood: cubes rooted on a strand swung
  with it, away from the crown. Without them both are under 0.01. `drawn_out` alone counts
  only lengthening, since a bending limb's chord shortens.
- Tried and dropped for the corner wind: the nearest point of the clusters' own
  branch stretches (the branches aren't drawn, so dozens of shells float off the
  drawn bark); the nearest point of the drawn bark alone, or s = 0.5 cell (thorn-moss
  and lantern trees stretch to 0.45–0.85 where neighbouring triangles' limbs
  differ); s = 2.5 cells (thorn-moss seed 26 floats: far bark outweighs the bark the
  cube holds on to). s = 1 cell passes too, with less margin (max 0.37). These were
  measured while the beards still counted as wood.
- Colours are quantised (`& 0xfc`) into `VoxelPalette`, a `#[serde(skip)]`
  `TextureSpec::Voxels` drawn as 8-pixel squares. Bark-only connector cells take
  their kept leafy neighbours' colour, or the whole plant's leaf average (summed in
  the dense cells' fixed order: a float sum over a `HashMap` changed with its order,
  and the same seed gave other colours): a brown
  cube is many times thicker than the twig in it and stands out.
- **Light.** Three things make a crown of cubes as bright as the leaves it stands for.
  The undersides, as on cards (`VoxelPalette::below`; an eye above a cell sees tops, one
  below it undersides), by the leaf share of each colour, which is the alpha of the
  palette's normal map and of `BrickLevel.colours`. The bark's weight in a cell's colour (`BARK_COLOUR`, a half: a
  closed twig shows a quarter of its surface where a leaf shows half; at a tenth the pale
  twigs were missing). The shade of leaves on leaves: cubes catch the whole sun, so
  `sun()` gives the share of it a kind's crown shows (trees 0.75, conifers 0.7, bushes
  0.9). It goes back to 1 as the season takes the leaves, or a bare tree would darken.
  It dims the light the sun reflects off a cube and nothing else: with the light through
  the leaves dimmed too, crowns seen against the sun went dark. The three values come from
  renders of all presets in summer. An estimate per plant from the leaf area along the sun's
  rays was tried and gave a mean error of 0.10 against 0.12, too little for a ray march in
  every plant.
  The brick tracer (`bricks.wgsl`) lights its own hits and gets the same numbers through
  `Set.light`: change one and change the other. `voxels_know_the_shade_in_their_crown`
  and `far_levels_know_the_undersides_of_their_leaves` hold the data.
- **Traps.** Voxels shadowed themselves: the far side of a cube lies in its near
  side's shadow, so the light Bevy's diffuse transmission lets through leaves was
  lost and the oak's crown came out at 0.66 of the full plant's mean brightness
  (berry 0.75, birch and willow 0.88). The viewer now spawns the voxel part with
  `NotShadowReceiver` (the first oak 0.95, berry 0.92, thorn 1.08, the first birch 1.14, the
  new one 1.22, the first willow 1.26, the new one 1.30;
  crown pixels against the sky at yaw 34 and 214, `--pitch 0 --look 0.75 --zoom
  1.3`; all before the light above). The rest is coverage: solid cubes hide the dark wood
  and shade an open crown shows. Normals leaning out of the crown (`CROWN_NORMAL`) matter little either way
  (the oak's median with self-shadow: 27 with fully outward normals, 48 with face
  normals, against 104). A glTF file can't carry the flag. Voxels skip `simplify` (it
  would round the cubes off). The first version filled every cell a twig ran through and
  came out a solid blob; bark is a connector only. Before the budget, the berry bush's
  28-cell grid left 32 triangles of cubes floating in
  `voxels_are_the_same_plant_with_less` (lantern-berry 12, in wind only); the coarser
  grids the budget picks pass for every preset. Voxels drop glow, iridescence and
  pulse as cards do (the part is `voxels`, in no glow group, and `glow_at` is 0 for
  `TextureSpec::Voxels`): a glowing plant's far voxel level is dark at night. A new
  preset that floats: look at its
  root cells (`DEEP`) and the corner wind's blend (`soft`, `REACH`) before anything
  else, and at the approaches above that were dropped.

## Glow

`PlantGlow` (in `crates/verdant-plants/src/plant/mod.rs`) sits on every parameter struct:
a `Glow` for each of four groups of parts and one `Pulse`. Nothing in the generators
knows about it.

- `grow()` hands each part its group's `Glow` by the part's name (`GlowGroup::of`). A
  new part name must be added there, or it never glows; the panel shows the groups the
  current plant has parts for.
- The glow along the plant (`Glow::along`) is read off the finished vertices, their
  height and how far they swing, after the level of detail is built. It draws no random
  numbers and is the same function at every level. `MeshData.glow` is empty when the
  glow is even or off, which is what keeps old plants' hashes and exports unchanged:
  write code that treats empty as "1 everywhere".
- Glow maps come from `texture::render_glow`, apart from `texture::render`, for the
  same reason: `render` returns what it always did. A map is a grey mask in sRGB; the
  colour and strength are in the material. `Off` and `Whole` have no map.
- The masks were calibrated by measuring: bark "cracks" are the lowest part of each
  bark style's height field (about 15–25% of the surface lit). The first thresholds lit
  2% of furrowed bark and nothing showed. After changing a bark style, measure its
  height percentiles again.
- In the viewer the per-vertex glow rides in `UV_1.x` (1 when a mesh has none). The
  vertex shader multiplies it by `glow_now` (viewer gain × pulse) and the fragment
  shader (`plant_fragment.wesl`) scales the emission by it. `UV_1.y` is the gradient
  along the plant (see Look). So `uv_b` is taken: do not use a second UV set for
  anything else.
- Emission is not scaled by the camera's exposure here, so scenes change the lights,
  never the exposure, and a glow strength means the same in every scene.
- With `Hdr` on the camera the clear colour is tone-mapped like everything else. The
  day sky is therefore given in linear values that tone-map to the old sky colour
  (`Scene::lighting`), and the day bloom threshold (`spill_from` 3.0) sits above the
  sky's blue: at 2.0 the bloom's soft knee caught the sky and drew a band on the
  horizon. Day renders now differ from those before HDR only at edges (well under 1%
  of pixels), because HDR resolves multisampling before tone mapping.
- Export: `emissiveFactor` is the colour in linear values, the strength goes into
  `KHR_materials_emissive_strength`, the map into `emissiveTexture` with the sampler of
  the colour texture, `_GLOW` only on primitives whose glow is not even.
  `extensionsUsed` is built as a list; a plant without glow gets exactly the JSON it
  got before.

## Decorations

`Festive` (`crates/verdant-plants/src/plant/festive.rs`) sits on `ConiferParams` as
`festive`: baubles, lights, a garland and a star, all off by default. Only the ringed
habit (`conifer::build`) calls it; `pine` and `ascending` ignore it. The Christmas tree
preset is the one that turns it on.

- **A dressed tree is the bare tree plus parts.** Decorations draw from generators of
  their own (`FESTIVE_SEED` with the ring and the branch), never from the plant's.
  `grow_with` leaves their parts out when it measures the plant's height and radius:
  the first version let the star make the tree 5% taller, and every sway value, which
  is scaled by height, shifted with it. `weigh` skips them too.
  `a_christmas_tree_wears_its_decorations` compares the dressed tree with the bare one
  part by part.
- **The one thing a dressed tree adds to the plant's own parts is the hanger twig**: a
  spike of the branch's wood under the card that ends a branch, 0.65 of the card
  long (`HANGER`). A bauble hung at a joint of the branch is deep inside the crown,
  because the end card reaches 0.3 m past the last joint. The outermost bauble, the
  garland and some lights sit on the twig and take the last joint's wind. Shoots of
  the top rings end in a bud and get no twig.
- **Part names**: `baubles`, `baubles b`, `bauble caps`, `lights` (and `lights b` to
  `d` for coloured lights, one emissive colour to a part), `garland`, `star`.
  `festive::is_part` knows them. `GlowGroup::of` and the look groups do not, so the
  plant's glow and look settings pass them by; `grow_with` sets their glow from
  `Festive::glow_of` instead. That is why `glowing_presets()` in the tests does not
  list the Christmas tree and `plants_glow_only_when_asked_to` skips dressed presets.
- **Baubles and lights are built where a branch's cones are**, so a level of detail
  drops them with the branch. The garland's route is settled over every branch
  (`Hang`), drawn or not, and a level draws it through the branches it keeps; a
  stretch that would turn more than 0.45 of the way round is left out, or it would
  cut through the crown.
- **A tree with a star keeps its whole trunk at a voxel level.** `shown_trunk` stops
  a bare tree's trunk a cell and a half below the top there, inside the cubes of the
  leader. The star stands on the very top: on seed 4 no cube reached it and it hung
  in the air. The test grows seeds 1 to 15 at the voxel level of four and of six.
- **Three textures exist for them**: `Lacquer` (one flat colour, no picture, for
  caps, bulbs and the star), `Glass` (a bauble: sky above, a dark line at the
  horizon, floor below, and a window's bright spot, all drawn on, because materials
  have no metalness and a flat red ball read as a tomato) and `Tinsel` (strands of
  foil across a string, cut out). Baubles first used `Fruit` and looked like apples;
  the garland first used the needle picture and looked like feathers. A cut-out
  texture must be listed in `TextureSpec::masked`, or it draws as an opaque ribbon.
- **Tinsel is three strips crossed a third of a turn apart**, and its strands are
  wide at the string and narrow at their tips. Two strips of even strands read as
  a picket fence from the side and vanished edge-on from above.
- **The tinsel picture has three layers of strands that lean across each other**
  (`TINSEL_LEAN`), each strand a twisting strip that is bright where it turns to the
  light and glints there (`TINSEL_GLINT`). One layer of upright strands, each of one
  shade, read as an orange comb. The colour needs to be a saturated yellow
  (0.95, 0.7, 0.14): with pale glints on a paler gold the garland read as straw.
- **A straight piece of garland shows half a picture** (`TINSEL_PIECE`, 8 cm), and
  the pieces go through the picture and back (`v` 0, 0.5, 1, 0.5), so strands meet
  at every joint. At a picture to a piece a stretch between two branches was two
  straight pieces, and the garland went round the tree in corners.
- **A bauble's cap is two pieces**: a thread 0.035 of the ball's radius thick from
  inside the wood into the ball, and a short collar on the ball. One ellipsoid for
  both drew a spike as tall as the thread is long.
- **A bulb is 12 mm long** (`BULB` is half of it). At 18 mm the lights read as white
  squares by day.
- A panel control for a new `Festive` field goes in `conifer_controls`
  ("Decorations"), and its doc comment is what `describe` prints: `festive.rs` is in
  `describe::SOURCES`.

## Needles round the shoot

`ConiferParams.brush` (0 to 1, default 0) stands needles on the shoots of a fir's
flat sprays (`LeafShape::Comb` only: the silver fir's and the Christmas tree's).
The Christmas tree sets it to 1; the silver fir keeps 0 and is unchanged.

- **A crest is a card on edge along a shoot of the spray's picture.**
  `texture::comb_crests` reads the leading shoot and its eight side shoots off the
  picture's own strokes, each from foot to tip in one piece. `Leaf.crest` and
  `Leaf.crests` hand them to `MeshData::leaf`, which builds them in `crests`: a
  quad through the card along the shoot, a needle's reach above and below it, with
  the `uv` of the strip of picture to both sides of that shoot. So the needles that
  lie beside a shoot also stand on it, and no second picture is needed.
- **One crest to a shoot, nine to a card.** A crest to each year's growth of each
  shoot was 21 to a card and took the tree from 23 000 to 75 000 triangles; nine
  made it 42 000 (35 600 since its sprays keep apart, see below). The shoots of a
  side shoot's side shoot bear none.
- **Crests do not flutter.** Flutter moves every vertex along its own normal in a
  rhythm set by its place (`jitter`), by up to 12 mm at the tip of a card in a wind
  of 2.5, and a crest is about 11 mm high. A crest that fluttered, or one that
  stood only on the fluttering card, came off in the wind test. They sway as the
  card does where they stand; a side shoot's crest starts a needle's reach before
  its shoot, so it crosses the leading shoot's crest; and that one holds to the
  foot of the card, which does not flutter either.
- **A crest is two triangles that are not a strip's quad**, so `snow::lay`, which
  finds cards by a strip quad's index pattern, lays no heap on one.
- **A card that shows a part of its picture bears no crests**: the crest the others
  hold to may lie outside that part.
- **A level of detail keeps or drops a card and its crests together**: they are
  built inside the one `leaf` call, after its thinning.
- **The trunk had to grow**: crests add a quarter to the needles' area, and
  `stems_stand_by_what_they_carry` thickened a trunk of 0.046 to 0.052. The preset's
  is 0.054 and its age range ends at 0.07.
- **The denser crown has holes in its voxel level**: an empty cell shut in by filled
  ones, whose six walls are a box that hangs on nothing (seed 10, four levels).
  Nobody sees it, and `a_christmas_tree_wears_its_decorations` leaves such walls
  out with `buried`. Filling the holes in `voxelize` was tried: it also changes the
  exported files of 27 broadleaf and bush presets, which have the same holes, so it
  is not in this change. See "Known gaps".

## Sprays that keep apart

A fir with `brush > 0` lays its sprays and draws its wood so that none passes
through another (`plant/room.rs`, `kept_apart` and the `APART_*` constants in
`plant/conifer.rs`). With `brush` at 0 none of this runs and the tree is as it was.

- **A spray is the outline of its picture**, a flat six-cornered kite (`room::BODY`,
  measured off the comb's strokes). Two sprays may touch along an edge. Neither
  cuts the other (`tuft::taken`), and two that lie level do not lie one on the
  other within 3 mm (`lies_on`), where one would show through.
- **`Room` holds what is laid and drawn.** `fit` gives a spray the first of 20 poses
  (`TRIES`: as asked, turned, lifted, rolled, then 0.85, 0.7, 0.55 and 0.4 of its
  size) that cuts no spray and no wood, or `None`, and then the tree grows no spray
  there. `wood_free` says whether new wood crosses other wood or a spray. A spray
  may lie against the wood it grows on at its foot; further along, that wood does
  not come up through it.
- **The sprays of one branch lie in one plane, its plate**, pitched 0.12 rad against
  the branch (`APART_PITCH`) so that they overlap as roof tiles. A spray seated on
  the branch at 47° to it crosses the branch line 5 cm out, so sprays in planes
  hinged on the branch cut their neighbours there: that layout laid 267 sprays.
- **The branches of a ring leave in three heights in turn** (`APART_STAGGER`,
  0.12 rad), so the plates of neighbours lie one over the other where they overlap
  in plan. Nine branches to a ring are 40° apart, and sprays 22 cm wide overlap in
  plan out to 32 cm from the trunk.
- **The tree is grown three times** (`kept_apart`). Pass one finds the branches
  (a branch that would run through other wood leaves a little higher or lower,
  `APART_TILTS`). Pass two lays the sprays along the branches, clear of all that
  wood. Pass three draws the tree and gives the side branches and the short shoots
  between rings the room that is left. One pass in drawing order let later wood run
  through earlier sprays (50 times on seed 1) and let side branches take the place
  of the next branch's end spray. The passes draw the same random numbers; one and
  two are grown in full and muted, whatever level the third draws.
- **Shoots on the trunk hide it** (`APART_ROWS`). Between two rings, three rows of
  short shoots stand on the bark, each one small spray on a twig of 3 mm: four that
  stand out at 0.95 rad over the feet of the ring's branches, three that lie against
  the bark at 1.4 rad, four that stand out over both. A spray is no longer than the
  room under the ring above, and a shoot whose spray finds no room is not grown.
  What was tried on the way:
  - Eight weak branches to a gap, as a fir without `brush` has two: each gap got 0
    to 3 sprays, the other shoots stood bare, and the trunk showed as a grey column.
  - Sprays of a ring's size, set steeply: the tiers are 14 cm apart and none fits.
  - Shoots seated as a ring's branches are (`seat`, inside the trunk): their twigs
    crowd at the trunk's axis, and each other's wood refused 45% of them. They are
    seated on the bark.
  - A twig that starts on the bark floats at lower detail: the trunk has nine sides
    at full detail and five at 0.4, and a five-sided trunk is 19% thinner between
    its corners (`nothing_floats` found 80 triangles on seed 1). The twig starts
    inside the trunk, 0.3 of its radius deep along the twig's own line
    (`APART_ROOT`), and what the room checks is the part outside the bark.
  - Sprays at mixed angles cut each other. Those of one row stand at one angle
    (within 0.05 rad) and do not roll, so neighbours lie side by side.
  - Rows of five or six crowd at the foot, where a spray is widest, and come out at
    0.4 to 0.7 of their size. Four standing sprays or three against the bark fit.
  - The comb's picture is open between its shoots, so the trunk shows through a
    spray that stands before it. The preset's crown shade of 0.6 darkens it.
  The sources give a Nordmann fir branches between its whorls. None describes shoots
  that stand on the trunk like these: they are a device to hide the trunk, and the
  one place where this tree's look rests on no photo.
- **A shoot of the year keeps its chain** (`shoot`, `chained`). Such a shoot is two
  or three pieces of crossed cards and no wood, and a level of detail keeps cards by
  a running count (`Thinning::next`). A level could drop both cards of the first
  piece and keep one of the second, which then hung in the air: a silver fir with
  `brush`, seed 3, at the third and sixth of six levels, once the trunk shoots had
  moved the count. Where sprays keep apart, a level that keeps no card of a piece
  keeps none after it, and still counts them (`MeshData::pass_leaf`), so the leaves
  that follow are kept as before. Doing this for every fir changed the lower levels
  of silver fir, European larch and Douglas fir in the snapshot, so firs without
  `brush` are left as they were. See "Known gaps".
- **A side branch is as long as leaves room**: it tries its full length, then
  three quarters, a half, a quarter, and none (the spray then sits on the branch).
  It sags by up to 9 cm (`APART_DROP`), and its spray lies level with the plate.
- **What was measured on seed 1.** Before: 1 043 sprays, 4 142 pairs that cut each
  other, 810 times wood through a spray. Leaving out every spray that cuts another,
  with the old layout: 504 sprays and bare sticks. Now: about 760 sprays, no cut,
  no wood through a spray. One layer over all tiers needs about 190.
- **`the_sprays_of_a_brushed_fir_cut_through_nothing`** (in `conifer.rs`) tries
  every pair of sprays and every spray with every stretch of wood, without the
  grids the builder looks things up in. It found the one miss the grids hid: the
  foot of a short shoot between rings through a neighbour's spray.
- **Decorations and snow follow the branches** and needed no change. Baubles,
  lights and the garland hang where the wood is; snow lies on the cards that are
  there.

## Snow

`ConiferParams.snow` (0 to 1, default 0) lays one part named `snow` on a standing
conifer: `snow::lay` in `crates/verdant-plants/src/plant/snow.rs`, called from
`grow_with` once the parts are built and before they are bent, simplified and
optimised.

- **Snow is laid on the finished cards, after the build.** For every strip quad of a
  thin part with a `Leaf` texture whose normal, turned up, has `y` above 0.35
  (`STEEPEST`), a mound goes over the card: its foot is the card's four corners
  with their wind, limb and pinned values copied, so it bends as the card does, its
  four shoulders stand 0.45 of the way in at 0.8 of its height (`SHOULDER`), and its
  top stands over the middle: nine vertices, twelve triangles. The foot keeps the
  card's own normals too: flutter moves a vertex along its normal, and a foot with
  normals turned outward came off its card in a wind of 2.5 (seed 13 of the
  Christmas tree, found only by the 15-seed sweep). A four-sided tent
  (four triangles) rose so evenly from the card that every heap read as a flat
  white sheet. The card's random numbers come from a
  generator seeded by the place of its middle, so a level that keeps the card keeps
  its snow, and the plant's own generator is never touched. It must run before
  `optimize`, which reorders the indices the quads are read from.
- **The snow's picture is the needles' picture out of focus.** `TextureSpec::Snow`
  carries the spray's `shape` and `spray`. `snow_cover` asks `leaf()` for the
  needles at 13 places round each texel (`SNOW_LOOKS`: the texel and two rings, 5%
  and 10% of the picture out) with a soft edge of 5% (`SNOW_BLUR`), and snow lies
  where their weighted share, moved by a patch noise, is above 0.33 (`SNOW_FROM`):
  on the dense middle of a spray, with its tips standing out green. The edge of a
  heap is shaded blue. The mound takes the card's own UVs, mirrored on half the
  cards. Three versions were dropped. A round heap of its own on each card looked
  like sheets of paper hung in the tree, because a heap has nothing to do with
  where the shoots are. White on every needle, a little wider than the needle, was
  a paper cut-out of the spray. The 13 places laid the same way in every texel saw
  the rows of needles as stripes and gave each heap a comb for an edge: every texel
  now turns them by an angle of its own, and the edge is crumbly.
- **Single needles hold none**: a part whose picture is `LeafShape::Needle` with a
  `spray` of 1 is skipped. A Scots pine's full level draws each needle as a card,
  and a heap to a needle added 121 000 triangles to it. A filter by the card's width
  (12 mm) let them all through.
- **Snow is not of the plant.** `grow_with` leaves it out of the height and radius
  it measures, `weigh` skips it, and its glow and look are forced to the default.
  `snow_lies_on_a_conifer_and_changes_nothing_under_it` compares every conifer with
  and without it part by part, at every level, in still air and in wind.
- **The viewer follows**: the ground turns white (`SNOW_GROUND`) when the shown
  plant has snow.

## The viewer's lamps

Glowing parts are emissive and light nothing. For a dressed tree `regenerate` spawns
`PointLight`s (`lamps` in `src/main.rs`): one for the bulbs of each 0.42 m cube of
each light part, in the part's glow colour, 5 lumens to a bulb and unit of glow
strength, no shadows, tagged `PlantPart` so they go when the plant does. Above 200
lamps (a patch of trees) each tree gets one lamp at the middle of its lights. At 90
lumens the first version burnt the snowy tree to white. The lamps are the viewer's:
`verdant-plants-bevy::spawn` and the export know nothing of them.

`Scene::Twilight` exists for them: no warm sun, a blue light of 500 lux and a blue
ambient. In `Dusk` the low orange sun on snow turns the ground salmon, and in
`Night` the ground under snow is brighter than the sky.

## Look

`PlantLook` sits beside `PlantGlow` on every parameter struct: a `Look` for each of the
same four groups (gradient, iridescence, film, translucency, cells, leaf form). Like
glow it is handed out in `grow()` by part name, and the generators know only one thing
of it: `Builder::part()` sets `MeshData.form`, which `leaf()` reads.

- **Plain takes the old path.** A default `Look` and a plain `LeafForm` must run the
  code that ran before, not new code that happens to give the same numbers: that is
  what keeps the hashes. `leaf()` branches to `sheet()` only when the form is not
  plain; `texture::render` calls `render_with` with an empty `Paint`; the export writes
  an extension only when its value differs from the default.
- **Two homes for a gradient.** `Along::Each` on anything but bark is painted into the
  texture (`texture::Paint`, from `Look::paint`), because each leaf has its own UVs
  from base to tip. Everything else is one value per vertex (`MeshData.tint`, from
  `Look::tint`), read off the finished vertices as the glow is. Never both: `tint` is
  empty when the texture carries the gradient. Bark with `Each` goes by how far the
  wood swings.
- **`Tips` is per plant.** On the Crystal spruce it whitened only the ends of the
  lowest branches. "Every sprig pale at its end" is `Each`.
- **`Paint` is derived, not stored.** Parameter files hold `look`; the texture spec is
  unchanged by it, which the look test checks. A texture cache keyed by the spec alone
  would be wrong: key it by spec and paint.
- **Shaped leaves keep their anchors.** `sheet()` moves the surface of a leaf, never
  its foot, and gives every vertex the wind of its leaf, so twist, roll and waves
  cannot pull a leaf off (`shaped_leaves_are_finer_and_stay_put`). It draws no random
  numbers. `LeafForm::segments` raises the count along the leaf for a roll, a twist or
  waves; `columns` 0 means as few strips as the shape needs.
- **Thin film.** `film()` in `wind.wesl` is two-beam interference at ior 1.3 (the same
  ior the export writes), three wavelengths. Thickness was chosen by rendering one
  bush at 200, 260, 400 and 560 nm: 200 is blue, 260 teal with gold, 400 brown and
  orange on dark green (muddy), 560 green and magenta. On a pale base 400 is pastel
  pink and blue. Dark base colours make every film look dirty; brighten the base
  first. The fragment shader lays the film's hue over the base colour, most of it at
  grazing angles, and tints highlights; both faces of a leaf shine.
- **Stained glass.** A glow map is grey, except for a leaf with cells and a `Veins` or
  `Cracks` glow: `texture::glass` lights each cell in its own colour, deepened
  (`powf(1.5)`), under white veins. Without it the night render of the Glassleaf tree
  was a net of cyan lines with black between them and the gradient was lost.
- **Large leaves and levels of detail.** The leaves a lower level keeps grow up to
  threefold to cover for the rest. The Glassleaf tree's leaves are about a metre long,
  and at the sixth level one stood 2 m above the full tree (seed 6, found by the wide
  check, not by the default four levels). A tree's leaf is now grown to a quarter of
  the full tree's height at most (`LONGEST_LEAF`, `Thinning::longest`). Two limits
  that were tried changed old plants and were dropped: the same cap on bushes (every
  bush's lower levels changed: their leaves are a large share of their height), and a
  cap on the added length (the Rose bush changed, and a bent leaf can still rise by
  its whole length). Bushes have no cap.
- **Flower heads** (`WoodyParams::flower_head`, 1 by default: the old single card).
  Above 1 a blossom is an umbel (`Grower::umbel`): a stalk, rays and florets set by
  the golden angle. It draws the same numbers as a single blossom (the head turns by
  the card's spin) and asks `keeps_whole` per head, as fruits do. Its florets are the
  part `umbels`, which a level only makes coarser: in `flowers` they were thinned a
  second time and left heads of bare rays. A conifer's
  `cone_shape` `Berry` draws a fruit-textured sphere in the part `cones` from the same
  numbers as a cone.
- **New bark styles** need what the old ones have: relief in the normal map and 5–40%
  of the surface as cracks for the glow (`every_skin_has_relief_and_cracks_to_light`).
- **Export.** `KHR_materials_iridescence` with minimum and maximum thickness both set
  to `film` (without a thickness texture a viewer takes the maximum).
  `KHR_materials_diffuse_transmission` only for a thin part or the voxels whose
  translucency is not `Look::LEAF_TRANSLUCENCY` (0.3). The `lods` summary in the
  scene's extras names `cards` and `voxels` only on levels that have them, so an old
  plant's file is what it was. `_TINT` only on primitives with a per-vertex
  gradient, with colour and amount in the material's `extras.verdant.tint`. A plant's
  stored parameters name every look setting, so a test that searches the whole file
  for "iridescence" finds it in a plain oak: search `materials` and `meshes`.

## Compound leaves

`LeafShape::PinnatePointed`, `PinnateNarrow`, `PinnateRound` and `PalmateCompound`
(`texture.rs`) are whole compound leaves on one card: `compound()` draws a stalk with pairs of leaflets
(a `Leaflets` layout: `ASH`, `ROWAN`, `ROBINIA`), `palmate()` seven from a hub, both
through `leaflet()` (a `Blade` outline with teeth and side veins). They are textures
only: the generators know nothing of them and draw no other numbers.

- **The names.** `LeafShape::Pinnate` is the dog rose's shoot and `LeafShape::Palmate`
  the currant's lobed leaf, so the ash's and the horse chestnut's leaves are
  `PinnatePointed` and `PalmateCompound`.
- **Random recipes pick from the first five shapes of `LeafShape::BROAD`**, the simple
  ones, as before (`RANDOM_LEAVES`); the panel's lists use `LeafShape::LEAVES`, which is
  `BROAD` and then `COMPOUND`.
- **Only one leaflet's veins show.** Each pixel takes the outline and veins of the
  leaflet it lies deepest in. Taking the nearest vein of any leaflet drew a cross-hatch
  where the palmate leaflets overlap.
- **One leaf to a card was too sparse.** With `leaf_spray` 1 the four presets' crowns
  were a few specks, and the horse chestnut used three to a card. All four have since
  got a card per leaf laid by the planner (`leaf_stalk`, see "The ash", "The rowan",
  "The black locust" and "The horse chestnut" under "How woody plants are built").
- **A wide card on a sapling.** The terminal card of a twig hangs from the twig's
  pointed end by the middle of its foot edge. Wind is not linear across a card, so
  that middle leaves the point by about the square of the card's width. A sapling's
  card is the smaller of `leaf_size × 0.3` and `height × 0.024`; for the older presets
  that is at most 0.156 m (the Lantern tree). The horse chestnut's first 0.95 m card
  made 0.24 m and came loose at age 0, wind 2.5 (seed 1), and so did 0.8 m (the same
  0.24 m sapling card); 0.7 m passed. A sapling tree's card is now also no larger than
  `SAPLING_CARD` (0.16 m, `age.rs`), above every older preset's, so none of them
  changed. The four compound-leaf trees then hold at age 0 over seeds 1–40, levels 0
  and 3, in still air and wind 2.5 (`AGE=0 PROBE=...` in a loop). An override by name
  for the horse chestnut alone was tried first and dropped: the ash's and robinia's
  sapling cards (0.24 and 0.21 m) sat on the same edge, and so does any file with a
  large card.
- **Card area per metre of twig.** Leaf weight and drag go by card area
  (`leaf_size² × aspect × leaf_density`), not by how much of the card is leaf. The
  horse chestnut at 0.95 m and density 9 carried 7.3 m² of card per metre of twig
  (the linden 1.1, the elm 2.7), its limbs swung far, and its voxel level stretched
  past the limit (`voxels_are_the_same_plant_with_less`, 0.52 at most on seed 57;
  the older trees stayed under 0.13 over seeds 1–60). Only the wide check found it;
  0.7 m at density 11 still failed seed 41. At 0.7 m and density 8 (3.5; the robinia
  carries 4.4) all 100 seeds pass at six levels. Cards of three
  compound leaves cover 8 to 18% of the card, about what three simple leaves do
  (10 to 34%), so a weight by coverage would not have helped.
- The `swatches` test writes the four textures (`leaf-pinnate-ash` and so on).
- The forest example's woody scenes pick from every tree preset, so the four new
  trees changed their mix of species; its timings above were measured before.

## Organs

`crates/verdant-plants/src/plant/organs.rs` holds everything a woody plant carries
besides leaves, flowers and fruits (`Organs` on `WoodyParams`): what sits at the twig
ends, beards, fringe, thorns, and the two ways of drawing wood other than as one tube,
flesh and strands. `Organs::any()` is false by default, and `woody.rs` then runs the code
it ran before.

- **Organs have generators of their own.** `Dice::new(seed, index)` makes one generator
  per kind of organ for the branch grown as number `index`. Nothing an organ draws
  comes from the generator that shapes the plant, so switching thorns on does not move
  a branch, and switching one organ on leaves the others where they were. Inside an
  organ, draw every number before the first `continue`: a thorn that is skipped (too
  close to the ground, left out at this level) must use up what a built one does.
- **A `Socket` is where an organ sits**: a point on the axis of the branch with the
  direction, the drawn radius, the swing in metres, the limb matrix and the phase
  there. An organ takes its wind from the socket (`Socket::wind`, `Socket::point`), as
  everything fixed to a joint does.
- **Organs start on the axis, not on the bark.** A thorn is a cone from the axis of
  its branch, a bristle a sliver from the axis, a string a tube whose first point is on
  the axis. A level of detail redraws the bark with fewer sides, and whatever started
  on the old surface then hung in the air beside the new one.
- **Not under the rim of a leaning trunk** (`Socket::clears_ground`). The foot of a
  leaning, swollen trunk has its rim off the ground on one side. A bristle leaving the
  axis there came out under the rim, touching nothing, and passed in still air only
  because its tip was below the height that counts as grounded: Finger tree, seed 94,
  wind 2.5 at 1.7 s, found by the wide check and by none of seeds 1, 7 and 23.
  Bristles and thorns are skipped where they would come out lower than 0.4 of the
  drawn radius.
- **Not on wood that has shed them** (`Thorns::shed_at`). A thorn on wood thicker
  than that is skipped after its numbers are drawn, so the rest stay where they were.
- **Not ending inside thicker wood.** A bristle is as long as the drawn radius at its
  socket plus its own length. On a stout trunk one leaning down into the flared foot
  could end inside the wood there and stick out of nothing: Finger tree with its
  trunk 1.8 times the preset's, seed 5, still air and wind
  (`bristles_hold_on_a_thick_trunk`). `organs::fringe` skips a bristle whose tip is
  not outside the drawn radius at the point on the branch level with it.
- **Each organ returns what it adds** (`Carried`): mass, drag area and their moments,
  and for strings how far their ends swing. `Grower::carry` adds that to the weight and
  drag of the branch in the weights pass, so sag, taper and sway follow, and a string's
  swing counts towards the widest swing that the sway weights are scaled by. Pods count
  as fruits in `Plant::mass`.
- **Flesh and strands are drawn only** (`organs::wood` returns a `Drawn`). The joints,
  the taper and the bending are those of the plain branch. The flesh is the volume
  drawn beyond the plain tube, weighed at `Flesh::density`. Sockets use the drawn
  radius (`Drawn::outline`), or organs would start inside the flesh and never show.
- **A strand trunk's core is thinner than the trunk** (`CORE`, 0.62 of the drawn
  radius), so a branch leaving it is drawn no thicker than `Drawn::collar` of the wood
  it leaves: the collar rule again. The first strands were as thick as the gaps between
  them and the trunk looked like one round tube; they are thinner (1.7 over their
  number, of the radius), sit further out, and the core shows between them.
- **A turned shape is one primitive**, `MeshData::lathe`: an outline spun about an axis
  that may bend, with ribs. A row of the outline that lies on the axis is written as
  identical vertices, which the optimizer welds into one: a cone of two rows with a
  full ring of separate vertices at its point failed the vertex cache test (2.2
  vertices worked out per triangle, 2.0 allowed).
- **Levels of detail.** Thorns, strings and beads ask `Builder::keeps_whole`, as
  fruits do; bristles and moss are thinned like grass blades (fewer and wider);
  a pod goes with its twig. Twigs that carry an organ or a club end are not `bare`
  for `keeps_twig` (`Organs::dress_twigs`), or a bare tree with lanterns would lose
  its twigs as fast as one with nothing on them. A string's joints do not depend on the
  level, because its beads sit on them.
- **"Tips" is per plant here too.** The Finger tree's lit ends were first a glow on the
  wood placed at `Tips`: two limbs lit up and the rest stayed dark, as on the Crystal
  spruce. The ends are now the `Club` organ, a part of its own in the fruits group,
  whose colour pales along it and which glows with the `Edges` pattern.
- **Part names**: `pods`, `beads`, `beards`, `thorns`, `hairs`, `moss`; stalks and
  curls are `bark`, a blossom's parts are the flower's. Each is in `GlowGroup::of`.
  Beards are in the wood group and hang in the crown, so on a tree lit from its roots
  they are all on the dim side; `glow_follows_the_plant_at_every_level` therefore
  checks the lit and the dim end per group, not per part.
- **Tests**: `organs_stay_on_the_plant_at_every_level` switches one organ at a time on
  for old tree presets and several at once for three bushes (`organ_cases`, 19 of
  them) and holds each to the float test, in still air and wind, at every level;
  `organs_weigh_on_their_branches`;
  `files_from_before_organs_grow_what_they_did`.

## Crown shade and collision

Both are off by default and change no old plant or file: `MeshData.shade` stays empty
(the hash and the export skip it when empty, as for glow and tint), and the export
writes no collision nodes or extensions unless `ExportOptions::collision` is set.

- **Crown shade** (`PlantLook::crown_shade`, `crates/verdant-plants/src/plant/mod.rs`).
  `Plant::crown` builds a `light::Canopy` from the thin parts' triangles (middle and
  area) of the plant it is called on, and `Plant::shade_crown` sets every vertex to `1 −
  strength · (1 − light_at(p))`. `generate` shades the full plant by its own crown;
  `at_lod` shades the level by the full plant's crown, so cards, voxels and thinned
  leaves get the full plant's shade. `Canopy::light_at` treats a point below the grid as
  standing in its bottom layer: the trunk under a crown is in its shade. It draws no
  random numbers.
- In the viewer the shade is the vertex attribute `Shade` (`render::ATTRIBUTE_SHADE`,
  shader location 12, 1 where there is none). The vertex shader passes it on in the
  alpha of `out.color`; the fragment shader takes it out and sets `in.color` back to
  white before `pbr_input_from_standard_material`, which would otherwise multiply the
  base colour by it, and multiplies `diffuse_occlusion` (ambient and environment
  light only) by it. Darkening the base colour as well was not tried; the shadows
  already take the sun from the inside of the crown.
- **Collision** (`crates/verdant-plants/src/plant/collision.rs`). `MeshData::optimize`
  clears the tubes, so `grow_with` copies every bark part's tube paths (ring centre and
  radius) into `Plant.wood` before it. Capsules are fitted to those paths greedily
  (`STRAIGHT`, `TAPER`); a limb ends at the first ring under `thinnest`, which still
  closes the last capsule, or a limb that thins right after its foot gets none. The
  default `thinnest` is 0.015 m: at 0.04 no bush stem (about 0.02 m) got a capsule.
  Foliage spheres come from a grid of `FOLIAGE_CELLS` across the leaves.
  `the_shapes_cover_the_limbs_and_most_of_the_leaves` holds every ring inside a capsule
  and 60% of the leaf area inside the spheres for a tree, bush, conifer and palm.
- The export writes `KHR_implicit_shapes` (top-level `extensions.shapes`) and a node
  per shape with a `KHR_physics_rigid_bodies` collider, under a node `name_collision`
  added to the scene. Not checked in any engine or in Blender.

## Broken limbs and sunk trunks

Both are off by default and change no old plant (the stored hashes pass untouched).

- **Broken limbs** (`WoodyParams::broken`, `woody.rs`). Whether a limb breaks, how
  much of it is left and how far it droops come from a generator of its own,
  seeded by the seed, the branch's number and `BROKEN_SEED`, so every pass and level
  breaks the same limbs and a plant with `broken` 0 draws what it did. The decision
  does not look at shedding, which differs between passes; a shed limb stays shed.
  Only children below the last level break (`b.level + 1 < p.levels`), never stems or
  twigs. A stub is at least three times as long as its collar is thick, so it comes
  out of the wood it leaves. A stub
  (`Branch.broken`) grows its children as if shed: muted, weightless, and left out
  of its forks. `Grower.broken` counts how deep inside a stub the grower is; twigs in
  there push no foliage, so the light passes see the gap, and nothing in there
  raises the widest swing that the sway weights are scaled by. A stub keeps its weight but
  is not in its parent's forks, so it takes no share of the pipe model and is drawn
  at `(radius * 0.62).min(foot * 0.55)`, the forks pass's thickness.
- **Sunk trunks** (`Wood::sink`). `MeshData::tube_sunk` puts one ring `sink` metres
  straight below the first, starts the texture lower by as much, so the bark above
  the ground does not move, and takes the sunk cylinder off the volume. It anchors
  the ring at the ground, so lower levels keep it as they keep a tube's first ring. Callers sink
  only stems: woody `level == 0`, recipe `depth == 0`, the conifer and palm trunks.
  The ring lands in `Plant.wood` too, so the collision capsules follow it down.

## Dead limbs and withered leaves

`WoodyParams::dead` and `withered` (trees and bushes, 0 by default, so old plants and
files are unchanged and the stored hashes hold).

- **Who dies is decided by number**, as broken limbs are: a generator seeded by the
  seed, the branch's number and `DEAD_SEED`, one draw, never from the branch's own
  generator. Only children below the last level die (`b.level + 1 < p.levels`); a
  broken limb doesn't. `dead` is about the share of the crown that dies: each order
  that can die takes `1 − (1 − dead)^(1/(levels − 1))`, a main limb
  `MAIN_LIMB_DEATHS` (0.4) of that.
- **Dieback runs from the top**: an old tree's roots fail first, and what is
  furthest from them dies first, so the lower limbs stay green. Both chances are
  multiplied by `dieback(top)` = 2.5·top^1.5, which averages 1 over the crown.
  `Branch.top` is the limb's place among the branches of its stem (`tn`), and a
  little more or less for what grows from it. It is not the height: a branch's
  height changes between passes as it bends, and the decision must be the same in
  every pass.
- **A dead limb** (`Branch.dead`, inherited) is drawn in the part `dead wood` (smooth
  bark, the bark colour 0.85 of the way to `WEATHERED`) and grows no leaves,
  blossoms, fruits or twig-end organs. It keeps its twigs, bare: an old oak's dead
  top stands above its living crown. It stays in its parent's forks, so its wood
  keeps the thickness it grew alive, and its twigs still push foliage for the light
  passes: the crown took its shape while the limb was alive. Both were tried the
  other way. Muting the dead twigs and leaving them out of the light passes made the
  living wood grow differently (the canopy changed) and lowered the oak's top by up
  to a metre between ages 0.9 and 1.
- **A withered leaf** is decided per leaf by its own generator (`WITHERED_SEED`, the
  branch's number and the leaf's); a second draw from it says whether it is still
  yellow (`STILL_YELLOW`: 0.6 at the foot of the crown, 0.3 at its top). Yellowing
  leaves are the part `yellowing leaves`, their colour `YELLOWING_OWN` (0.75) of the
  way from the species' green to `YELLOWING_LEAF`, folded 0.25 and drooping 0.2 more.
  Brown ones are `dead leaves`: `DEAD_LEAF` brown, `DEAD_LEAF_OWN` (0.2) of the way
  to the species' green, with darker edges, 0.85 as long, 0.8 as wide, folded 0.7
  and drooping 0.6 more. Their weight and drag are those of a green leaf.
- The part names are in `GlowGroup::of` (wood and leaves) and the withered leaf and
  needle parts thin with the leaves at lower levels.
- **Conifers** (`ConiferParams::dead`, `withered`, `conifer.rs`) decide by `fate`, a
  generator of their own per branch (`DEAD_SEED`, `WITHERED_SEED`, ring and branch,
  and sprig or shoot). Withered sprigs take `dieback` of the ring's height up the
  crown, dead branches `conifer_dieback`, the same turned upside down: an old
  conifer's lowest branches die, shaded by those above. Dying from the top as a
  broad-leaved tree does lowered the old spruce's foliage until its crown no longer
  climbed (`a_sapling_is_not_a_small_old_tree`); sparing the top fifth was not
  enough. A dead
  branch is drawn in `dead wood` (`old_age`: smooth bark weathered grey) with its
  sprigs, tufts, single needles and cones muted; a pine's dead limb keeps its shoots
  as grey twigs. The muting is set back to `unseen` before each shoot, or one dead
  limb's mute carried onto the next shoot's twig. `gaps` is the older, separate
  shade death of the lower crown and still draws in `bark`, so old files grow what
  they did. A withered sprig or tuft is the part `dead needles` (the needle texture
  `RUST_SHARE` of the way to `RUST`); on the Scots pine's full level a withered
  shoot's single needles stay in `needles` and take the yellowing and dead shades
  (`Brush::withered`), drawing the same numbers.
- **Palms** (`PalmParams::withered`) add to `YELLOWING`, the oldest tenth of the
  living fronds that is always yellowing (`old fronds`); an old palm's crown yellows
  from below.
- `a_very_old_tree_dies_back_from_the_top` holds it: the oak at 1 has dead wood and
  10–40% of its leaf area withered (yellowing and brown), sitting higher than the
  green leaves, the yellowing ones yellow; at 0.7 neither.
  `an_old_conifer_dies_back_and_an_old_palm_yellows` does the same for the spruce
  and the Scots pine (its tuft level), with the dead wood lower than the needles and
  the withered sprigs higher, and holds the date palm's yellowing share at 1
  to at least 1.8 times that at 0.7.

## Age

`crates/verdant-plants/src/plant/age.rs`. Trees, bushes, conifers and palms carry a
`Growth`: an `age` (0 a sapling, 1 a very old plant), the age their own parameters
describe (`mature`, 0.7 for every preset: a tree is mature at about seven tenths of its
life) and a list of `AgeRange`s, each a path into the kind's parameters with a value for
a sapling and one for a very old plant. `PlantParams::aged(seed)` moves every ranged
number from the sapling's value through the plant's own value at maturity to the old one,
and `generate` grows that plant. The rest is the grower's: a sapling's thin trunk bends
further in the wind, an old crown shades itself and sheds more.

- **Old plants are unchanged.** At `age == mature` `aged` returns the plant as it
  is, so every stored hash holds. It writes `mature = age` into what it returns, so
  aging the plant a `Plant` keeps (`at_lod`, the cards plan) again changes nothing.
  A file without `growth` has no ranges and does not age.
- **Each seed matures at its own age** (`Growth::mature_for`): `mature` ±
  `MATURITY_SPREAD` (0.04) from a generator seeded by the seed and `MATURITY_SEED`.
  The spread fades in over `SPREAD_FADE` (0.1) away from `mature`, so at `mature`
  every seed is the preset (the hashes hold) and the slider has no step there. A
  spread that applied in full a hundredth away made the oak 7% shorter between 0.70
  and 0.69. The panel's slider, the MCP tools and `--age` all still take one number.
- **Ranges are data.** `give_presets_growth` writes them into each preset from rules
  per kind (`tree`, `bush`, `conifer`, `palm`), worked out from the preset's own
  values, then overrides some species by name. A parameter file carries them with
  absolute values, so editing the file changes how that plant ages. Paths are
  checked when a file loads (`check_growth`); a range on a whole number rounds it.
- **`curve`** bends the sapling half of a range: 2 on trunk radius (elastic
  similarity, r ∝ h^1.5, with height growing evenly with age), 3 on fruit, flower,
  cone and coconut counts (`JUVENILE`: nothing for years, then slowly). **`late`**
  bends the old half. At 1 or more it is a power: 1.5 on broken limbs, 2.5 on `dead`
  and 3 on `withered` (hardly any until near 1). Below 1 it slows down: the share
  of the change done is `1 − (1 − t)^(1/late)`, as fast as 1/late times the even pace
  at maturity and not at all at 1. A file without `late` reads 1, a straight old
  half. A power below 1 (t^0.4) was tried for the height and dropped: it is
  infinitely steep at maturity, and the oak grew 8% between 0.70 and 0.71.
- **`young`** (optional) is a third value, reached at `YOUNG` (0.3, scaled with the
  seed's own maturity): the number runs from the sapling's value to it (bent by
  `curve`) and from it straight to the plant's own. It is for a number that peaks or
  dips on the way up. A file without it reads a straight sapling half and is written
  without it (`a_range_can_pass_through_a_young_value`).
- **The beech has ranges of its own.** A narrow oval of steep limbs when young
  (angle 26°, upward 0.45), a dome wider than tall when old (angle 80°, branch
  length 0.7, 1.3 times the preset's height). It gains no fifth order of twigs: with
  the default `levels` + 1 and `ramify` 1.35 the old tree had 916,000 triangles. Its
  trunk radius is 1.7 times the preset's when old (2.4 drew a cone under the
  crown). A sapling's trunk is an 80th of its height in radius with `curve` 1.35,
  not the whip's 120th with 2: the whip was a 1.8 cm wire under four square metres
  of leaf. The measure is the pipe model's: trunk cross-section over leaf area
  (leaf mass / `LEAF_KG_PER_M2`) is 1.6e-4 at the preset's age and stays between
  0.76e-4 and 1.8e-4 from age 0 to 0.85; with the whip it fell to 0.56e-4 at 0.3.
  McMahon's buckling height (0.792 (E/ρg)^⅓ d^⅔) is 5.6 to 7 times the tree's at
  every age. `generate` now holds every trunk to both (see "Stems that can stand"
  below); with the whip the beech comes out at the least pipe ratio from age 0 to
  0.45, so its own range only makes the youngest trunk about a quarter thicker than
  the limits would. Leaf length is 1.2 times the preset's at `YOUNG` and 0.7 times when old,
  with a sapling's shoots capped at an eighth of its height (the usual fifth left
  each leaf twice as wide as the stem); a sapling at 1.2 times was a heap of leaves.
  Leaf density doubles by age 1 to make up for the smaller leaves; at 1.2 times
  the old crown was half bare. Its leaves are life-size (a 0.36 m shoot of nine,
  each about 8 cm), so the crown takes many twigs to fill: 134,000 triangles at the
  preset's age and 350,000 at age 1, most of them twig wood.
- **The hornbeam has ranges of its own**, on the beech's pattern. A narrow cone of
  steep limbs when young (angle 28°, upward 0.4, taper 0.8), an open-grown dome
  wider than tall at the preset's age (angle 62°, taper 0.7, limbs from 0.08 of the
  trunk) that only spreads when old (angle 66°, 1.25 times the preset's height).
  No fifth order of twigs and `ramify` 1.05 times when old: at 1.12 the tree of age
  0.85 had 387,000 triangles for 261,000 now. The crown's leaf mass must still
  grow with age (217 kg at the preset's age, 281 kg at 0.85, 334 kg at 1). With
  the beech's numbers (leaf size 0.7 times, density 1.6 times) the oldest tree
  carried less leaf than the one of 0.85 and looked thinned. So an old shoot has
  two more leaves (`leaf_spray` 9 to 11, a whole number, rounded on the way) on a
  card 0.8 times as long: each leaf is 0.7 of its mature length (7.3 cm at the
  preset's age, 8.8 cm young, 5.1 cm old) and the card keeps two thirds of its
  area instead of half. `toothed_shoot` holds a leaf at a fifth of the card from
  ten leaves to eleven; above eleven the leaves shrink with the gap again. The
  texture draws up to fifteen leaves on a zigzag shoot
  (`spray_count`) and nine on every other spray; the editor's slider follows the
  shape. Until `spray_count` the texture capped every
  spray at nine, and the range drew nothing: check a leaf count on the card
  itself, not in the saved parameters. `dead` and `withered`
  reach 0.1 at age 1, not the default 0.25: veteran hornbeams in the reference
  photographs keep full crowns. The wood is stiffer than the first preset's
  (`flexibility` 0.5 from 0.7): with 0.7 the trunk limits thickened the preset at
  its own age, which a preset must not need. Triangles: 172,000 at the preset's
  age, 412,000 at age 1.
- **The linden has ranges of its own.** A narrow egg on steep limbs when young
  (angle 30°, upward 0.4, taper 0.8), a tall dense egg at the preset's age
  (11.3 m by 8.5 m, limbs from a tenth of the trunk up), and when old a dome as
  wide as tall whose lowest limbs reach the ground (angle 74°, upward -0.1, limbs
  0.57 of their parent, from 0.05 of the trunk, taper 0.4; 15.4 m by 16.7 m at
  age 1). Three
  things in the preset make the crown even and full. `light` and `shed` are 0:
  with the default light competition the two lowest limbs grew long alone and
  hung apart under a gap. The shoot cards stand all round the twig (`Spiral`):
  two-ranked cards lay in flat plates and the crown read as shelves from the
  side, like a cedar's when old. Real lindens do branch in two rows; the model
  keeps the two rows on the card. And the cards hang
  (`leaf_droop` 0.9). An old shoot is as long as a mature one and carries
  twelve leaves for its eight (`leaf_spray` 8 to 12), each 0.7 of the mature
  length (6.2 cm at the preset's age, 7.4 cm young, 4.3 cm old): the card keeps
  its whole area, so leaf density only rises 1.8 times and `ramify` not at all.
  The card is 34.5 cm long. Its eight leaves cover what the first card's eleven
  overlapping ones did, so the crown is as full. A card weighs by its area, and
  this one is mostly air: the leaf weight is overstated by about a quarter
  against the first card, and the young trunk grows a little faster
  (`trunk_radius` curve 1.15) so that the limits thicken none.
  With the hornbeam's recipe (shorter card, density doubled) the old linden had
  1.3 million triangles and still looked thin; with wider limbs and more twigs
  it had 3.2 million. Blossom is small and sparse (`flower_size` 0.05, density
  0.1, 0.6 of that when old): at 0.25 the blossom cards were a sixth of the
  triangles, and are a tenth now. Triangles: 306,000 at the preset's age, 559,000 at 0.85, 700,000 at
  age 1 (294,000, 1.5 million and 1.77 million before). The old crown is still
  more open than a veteran's in the photographs: wood is 58% of its triangles,
  and a solid dome would take two or three times as many twigs. The
  preset's `leaf_spray` of 11 is past the nine the editor offered, so its slider
  now runs to fifteen for zigzag shapes (`presets_stay_within_their_sliders`).
- **The alder has ranges of its own, and a straight leader.** `WoodyParams::leader`
  (0 by default, 0.9 on the alder; "straight leader" in the editor) takes the
  trunk's lean and wander out without touching its limbs' `gnarl`. With gnarl
  alone the trunk was as crooked as the limbs, and an alder's trunk runs straight
  to the top like a conifer's. At 0 the trunk is bit for bit what it was. A
  young alder is an open, broadly conical pole: eleven thin limbs at 58° that
  stand out from the stem with air between them, as long as 0.34 of it (taper
  1.0); at the preset's age the limbs are level and shorten towards the top
  (70°, taper 0.75; 9.7 m by 5.9 m); an old one is broad and blunt on crooked
  limbs that turn up at their ends (gnarl 1.5, upward 0.1, limbs 0.46 of their
  parent, taper 0.35; 12.4 m by 9.8 m at age 1). With gnarl 0.8 and limbs that
  sagged, the old tree was a larch: straight spokes hung with feathers. Leaves:
  seven on a card 32.5 cm long at the preset's age (7.5 cm each, 9 cm young),
  thirteen on an old card 1.2 as long (39 cm, 5.3 cm each). Cones are few (`fruit_density`
  0.017, clusters of three, 1.6 cm). Heights are about half a real alder's,
  like every tree here. Its twenty limbs are past the fourteen the editor
  offered, so the "branches" slider runs to 24
  (`presets_stay_within_their_sliders`).
- **Check a young tree against forestry figures, not only against its
  elders.** The alder's first young trees were scaled-down mature ones: a
  dense column on a stem as stout for its height as the old tree's. Published
  growth says otherwise. Top height is 10 m at 10 years and 20 m at 30, with
  half the final height by 20 (Utschig, LWF Wissen 42). A planted alder is
  11.2 m tall and 13.7 cm thick at 9 years, 82 times as tall as thick, and
  12.3 m and 20.1 cm at 14, 61 times (USDA Silvics); a mature one is about 55
  times (50 cm at 80 years). Its branches are thin and it sheds the shaded
  ones early (Claessens et al. 2008); young trees are "broadly conical" (RHS).
  So the young trunk is now 0.36 of the preset's radius at age 0.3 where it
  was 0.48 (16.7 cm at 5.1 m, was 21.3 cm; 7.7 cm at 2.5 m, was 9.1 cm), and
  the limbs number 11 on the sapling and 20 at the preset's age
  (`range("branches", ..)`: a whole number steps, and each step lays the
  limbs out anew, so look at the ages between). Trunks here are life-size on
  trees half as tall, so the model's stems stay about twice as stout for
  their height as the figures: a young alder 32 times as tall as thick, a
  mature one 23 times. Height, stem and leaf mass rise over 21 ages for
  seeds 1 to 5, but for one seed that loses 3 kg of its 173 kg of leaves
  between 0.95 and 1, and the limits thicken no trunk.
- **The alder has two orders of branches, and count the triangles by part.**
  Its first version had three orders and 258,000 triangles at the preset's age
  (433,000 at age 1). By part: 129,000 in some 4,500 last twigs, 44,000 in bark,
  42,000 in cones (plus their stalks, a fifth of the tree in all) and 42,000 in
  leaves. A last twig was 15 to 20 cm long, shorter than the 32 cm shoot card,
  so `leaf_nodes` sat at its floor of two: every twig was a stub with one card
  at its end and one at its side, and `leaf_density` did nothing. The crown was
  clumps of such stubs, 37 layers of card over its ground (a leaf area index of
  9, twice a real alder's). With two orders (`ramify` 2.8, `leaf_density` 18)
  the shoot cards stand along side branches up to a metre long, a card every
  5 cm, all round. That is how an alder carries its shoots, the crown is the
  airy cone of the photographs, and the tree has 74,000 triangles (108,000 at
  0.85, 117,000 at age 1): 41,000 twigs, 23,000 leaves, 5,000 cones, 5,000
  bark. Check the parts of an export before trusting a total
  (`accessors[indices].count / 3` by material).
- **An old tree's triangles follow its count of shoot cards, so give it
  fewer, bigger cards.** A card is four triangles whatever it draws, and a
  last twig has a joint for every two cards on it, ten triangles a joint: a
  card costs nine triangles in all, and cards with their twigs are four
  fifths of an old tree. The old alder had ten leaves on a card 31 cm long
  at 21.6 cards a metre: 180,000 triangles. It now has thirteen leaves on a
  card 39 cm long at 13.5 a metre: the same leaf area (159 kg, was 160 kg),
  leaves of the same 5.3 cm, and 117,000 triangles. `toothed_shoot` gives
  the leaf's length for a count of leaves, so pick the count that keeps the
  leaf life-size on the longer card (a zigzag shoot draws up to twenty-six).
  The crown reads a little more open from afar, since fewer twig joints
  mean fewer places for a card to start. Triangles no longer rise at every
  step: on two seeds in five they fall by 2 to 6% over the last tenth, where
  the cards thin out faster than the twigs lengthen. At age 1 the beech has 350,000
  triangles, the hornbeam 412,000 and the linden 700,000, on the old
  recipe of smaller cards at 1.2 of the density.
- **The Lombardy poplar is a spindle of upright limbs, not a pole with a
  ruff.** Until its own PR it had three orders of branches, fourteen limbs at
  18° and a `crown_taper` of 0.4: a column 1 to 5.8 with a lighter clump low on
  the trunk, 77,000 triangles at the preset's age and 618,000 at age 1 (448,000
  at 0.85, a jump of six times in a seventh of its life), on a trunk 168 cm
  thick. Winter photographs show the build: a short trunk, then thirty or more
  limbs that leave it at a third of a right angle, bend up and run beside it,
  the lowest the longest, so the crown is widest a third of the way up and
  ends in a point. That is two orders: 32 limbs from 0.03 of the height at 34°
  with `upward` 1.4, `crown_taper` 0.8 (longest at the bottom), `branch_length`
  0.55, a `leader` of 0.8 and `ramify` 1.2 for the leafy shoots along each
  limb. It is 14.7 m by 4.0 m at the preset's age (1 to 3.7; published pairs
  give 1 to 4 up to 1 to 6) and 18.5 m by 6.0 m at age 1, on a stem of 56 cm
  and then 104 cm (the largest measured are about 107 cm). Its ranges: 12
  limbs on a sapling to 32, `ramify` 0.4 to 1.2, limbs at 30° to 36°, card 1.2
  of the preset's on the young tree and 1.18 on the old one with twenty leaves
  for eleven (each 0.7 of the size) at 0.9 of the cards a metre. Triangles:
  103,000 at the preset's age (58,000 twigs, 40,000 leaves), 124,000 at 0.85,
  130,000 at age 1. `broken` stays 0: a limb that breaks out of the top took
  28 cm off the tree's height between 0.95 and 1 on one seed in five, and a
  tree does not shrink. The dead top stands instead (`dead` to 0.12 on a
  `late` of 2: at 0.2 on 2.5 the dying limbs took more leaf over the last
  twentieth than the tree grew, on four seeds in five). Its
  `young_bark` is 0.035. The mature crown is still more open at its edge than
  the solid mass of the photographs, and the old tree more so.
- **The wych elm parts low into long limbs under a broad dome.** Until its
  own PR it was a leader with twelve side branches in flat two-ranked sprays:
  18.5 m by 16.0 m at the preset's age with 105 kg of leaf on a 71 cm stem and
  32,000 triangles, an open crown you could see through, in the beech's leaf
  and furrowed bark. Winter photographs and the floras agree on the build: a
  short bole that divides low into long ascending limbs (78% of trees fork low
  in one survey, 6% keep a single stem), which arch out under a dense dome
  0.6 to 0.7 as wide as it is tall (15 to 20 m across at 25 to 35 m; one
  measured in the open was 15.1 m by 10.8 m). That is a 7 m trunk with seven
  limbs from 0.28 of its height at 26°, each 2.8 times a side branch's length
  (`limbs`), four orders with `ramify` 3.4, an `upward` of 0.25 and a spiral
  arrangement. At `upward` 0.1 the crown was as wide as tall. Two-ranked limbs gave
  pagoda trays, a negative `upward` drooping limbs, long `branch_length`
  whips of 4 m, and three orders with `limbs` a bare tree. It is 18.2 m by
  15.4 m at the preset's age on an 86 cm stem with 383 kg of leaf, and 27.2 m
  by 29.8 m at age 1 on 166 cm (open-grown veterans measure about 25 m on 160
  to 230 cm). Its ranges: a sapling is one slender stem 1.5 m tall and 5 cm
  thick with `limbs` 1, the limbs reach 1.8 on the young tree and 2.7 on the
  old one, they leave the stem at 45° on a sapling and 25° on an old tree,
  and the trunk thickens on a curve of 2.6 so a young tree stays slim (6.6 m
  on 17 cm at 0.3, 10.6 m on 36 cm at 0.45; a planted one reached 20 m and
  60 cm in forty years). The card is 0.8 of the preset's on the young tree
  with about eleven leaves (each 1.2 of the size) and 1.13 on the old one with
  twenty-six for sixteen (each 0.7) at 0.9 of the cards a metre. Triangles:
  156,000 at the preset's age (74,000 twigs, 59,000 leaves, 23,000 young
  bark), 239,000 at 0.85, 262,000 at age 1. `broken` stays 0 and `dead` ends
  at 0.06 on a `late` of 2.5: with 0.12 on 2 and `broken` 0.06 the tree lost
  height on two seeds in five and leaves on all five over the last tenth.
  `ramify` is the strong lever and steps: 3.4 to 3.9 on an even pace took the
  old tree from 827 kg of leaf to 1.1 t in its last twentieth, so it ends at
  1.08 of the preset's and slows with the crown. Height, leaf mass and stem rise at
  every one of 21 ages for seeds 1 to 5, triangles too but for one step of
  0.5% on one seed at 0.4, and the limits thicken no trunk. Shortfalls: the mature stem is stouter than a tree of that
  height measures in a wood (the leaf it carries sets it); the flakes are
  smoother than the photographs' and there is no stage of red-brown flaking
  between the grey skin and the ridges; strong shoots' three-pointed leaves
  are not drawn; the old crown is wider than it is tall; the crown's edge
  is feathery where the photographs show a solid mass.
- **A branch order comes out over a stretch of age, and the leaves cross with it.**
  Leaves sit on the last order. A new order used to appear as a crowd of stubs
  the moment `levels` passed a whole number plus 0.1, each stub with over half
  of a twig's leaves: between ages 0.44 and 0.45 a linden went from 85 kg of
  leaf to 131 kg and from 74,000 triangles to 180,000. Now, while `shoots` is
  below `HANDED_OVER` (0.3, in `woody.rs`), the order is coming out: its shoots
  start one after another (`SHOOT_STAGGER`), each bears leaves in step with its
  length, and the branch they grow from holds the rest of the leaves it bore as
  a twig. The same linden goes 85, 87, 92, 100, 113, 126, 134 kg over ages 0.44
  to 0.50. What to know before touching it:
  - From `shoots` 0.3 up, and so at every preset's own age and at every
    species' sapling (`levels` 1.35 is `shoots` 0.35), a plant is bit for bit
    what it was. A wider handover is smoother still and was tried (the whole of
    an order's emergence): it thinned every sapling to a third of its leaves
    and changed every tree between its preset ages, so it went.
  - Trees with single leaves on stalks (ash, rowan, black locust, horse chestnut)
    hand over bud by bud (`Buds` in `woody.rs`). As a twig the branch bore its
    leaves at a set of buds; while the order comes out each bud draws a number
    that says whether the branch still has it, and the shoots bear their own
    leaves in step with their length. The `Mosaic` tells the lent buds from the
    branch's own by a bit in the node (`LENT`), and `sheds_bare` asks it which
    twigs it feeds. A coming shoot bears the leaves of its tip first, at the size
    they will have there. The redcurrant, the bramble and the spindle never bring
    out an order after their sapling's, and a thicket of canes (`leaf_stalk` with
    `panicle`) is left out by `handing_over`.
  - The branches of every order are counted from `branches`, which the ranges take
    down with age, so a tree that loses a limb loses a third to a half of its
    twigs. The ash and the black locust lose one just as their last order begins:
    the ash of seed 7 fell from 54 kg to 36 and rose to 66 over ages 0.50 to
    0.52. `Growth::fuller` lets the limbs that are left branch more (`ramify`)
    until the order is out. It acts only when a limb went within `LIMB_LOST` of
    age and an order is coming out or about to.
  - A shoot that has not started is grown as if shed, so branch numbers and
    random numbers stay put while its siblings come out. Skipping it instead
    renumbers every later branch, and the limbs that die or break (chosen by
    number) change from one age to the next.
  - To the light pass the branch and its coming shoots are one twig: the
    shoots' foliage is filed under the branch, and `shed_bare_branches` keeps a
    branch shed by its own foliage shed. Judging the stubs one by one shed more
    of them than the finished order loses, and the leaf mass dipped mid-way.
  - The rise across an order is as large as before, only spread over about 0.05
    of age: at steps of 0.05 the numbers look as they did. At steps of 0.01 the
    worst triangle step of the first oak, the first birch, beech, hornbeam, linden and elm (seed
    1) fell from between ×2.0 and ×3.3 to between ×1.2 and ×1.6.
    `a_new_order_of_branches_comes_out_gradually` holds a beech, a linden and a
    hornbeam hedge to it, `a_new_order_of_single_leaves_comes_out_gradually` the
    four trees above. The black locust is the least even of them: its counts still
    step within the handover, by up to a fifth of its leaves. The hedge needed nothing of its own: its shoots are
    cut by the shears as they come out, and between ages 0.30 and 0.31 the
    privet hedge went from 36,900 triangles to 68,700, now over nine such steps.
  - Twigs under 2% of the trunk are still skipped, so an order of them takes
    its branches' leaves and gives none back: an old maple of that time fell from
    14 kg to 12 kg past age 0.72, spread across the handover. The alder's
    ranges still go round that (both its orders are out by age 0.3,
    `through(levels, 2)`, and `ramify` runs from 0.4 to 2.8), so the alder
    never brings out an order after its sapling's and is unchanged at every
    age; an old alder still wants a third order and cannot have it.
- **A tree never stops growing.** Height (old 1.15 times the preset's) slows with
  `SLOWING` (0.5): it goes on at about the pace it grew up at (0.8 of it, held by
  `height_grows_on_past_maturity_ever_more_slowly`) and adds little near 1. The
  crown's ranges (levels, ramify, branch length, start and angle, taper, upward) slow
  with `CROWN_SLOWING` (0.7), more evenly, so the new order keeps lengthening
  through old age. The trunk radius is straight to 2.4 times the preset's: trunks
  thicken a ring a year whatever the height does. The oak's whole height (crown top)
  grows by about 30% from 0.7 to 1 (`an_old_tree_grows_on`: taller and thicker at
  every tenth, 1.25 times as tall and four times the mass at 1; it was twice the
  triangles, and the oak loses some now). Whole-number steps
  in the crown make that top noisy: it can drop by a few centimetres over a
  hundredth just past 0.7.
- **More side branches** (`WoodyParams::ramify`, default 1, `x * 1.0` keeps the old
  count bit for bit): multiplies the branch count of every branch but the stems, so
  the limbs off the trunk keep their number and places. Old trees 1.35, bushes 1.25.
  `branch_falloff` (default 0.62, the old constant) sets how the count falls from one
  order to the next and does not age; see "The ash".
- **Organs age too** (`organs()` in `age.rs`, for trees and bushes, only for an
  organ that is on). A sapling's twig ends, strings, thorns and bristles are
  `young` (0.3 tree, 0.5 bush) of their size, a twig end no longer than a fifth of
  the sapling's height; borne twig ends (not clubs or curls) and strings come in with
  `JUVENILE`. The sapling's leaves are capped the same way. Before that, the Lantern
  tree's sapling stood under a lantern bigger than itself, the Finger sapling was two
  clubs on a stick and the Glassleaf's was a heap of three metre-long leaves.
- **Age 1 is very old.** `stage()` names the panel's stretches: sapling under 0.1,
  young under 0.45, mature under 0.8, old under 0.92, very old above. Bark goes to
  2.2 times the preset's, shed 1.6 times, broken limbs to at least 0.1, dead to
  0.25, withered to 0.25, leaf density 1.1 times. A conifer's dead goes to 0.15 and
  withered to 0.2, a palm's withered to 0.25, all held back to great age (`late`
  2.5 and 3). The old-pine shape (`"Scots pine" | "Pine"`) applies only to a
  `ConiferHabit::Pine`: the ringed Pine preset, stretched the same way, became a
  wheel of long bare spokes. Tried and dropped: lowering
  `wood.strength` for thicker old limbs (strength is only a lower limit and changed
  nothing you could see); `dead` as a chance per limb at every order (0.3 compounded
  over three orders killed two thirds of the crown).
- **`levels` keeps its fraction.** For a tree or bush, 2.4 levels becomes 3 levels
  with `WoodyParams::shoots` 0.4: the last order exists and is short. An order comes
  out once its fraction reaches `FIRST_SHOOT` (0.1, the shortest shoot the grower
  draws); before that rule a new order came out as a crowd of stubs a hundredth past
  maturity and the triangles grew by half at once. In `woody.rs` a child of the
  last order is drawn `shoots` as long (at least `SHORTEST_SHOOT`), but which twigs
  exist is still decided on the full length (`nominal`), and the twig keeps
  shoots^¼ of the leaves its full length would carry (`leaf_nodes`), so a new order
  does not strip the crown. With √shoots the first oak's leaf area over its height squared
  fell by a quarter just after a new order. `shoots` 1 multiplies by nothing.
- **What stays from one age to the next.** Height and most ranges are continuous
  and change no random draws, so the trunk and limbs keep their places. Whole
  numbers step: at each new order of branches the crown gets a little denser and the
  branches of the order before it shift, because a branch that stops being the last
  order draws a different number of segments; `ramify` steps the same way. A
  conifer gains rings (`whorls`) and a palm fronds one at a time, each a small jump.
  `branches` and `stems` are not ranged for trees, so the limbs stay where they are.
- **Old trees gain an order of branches** (`levels` old = own + 1). Leaves are
  absolute in size, so without it an old crown was the same twigs spread over a
  bigger tree and read sparse. It costs triangles: the first oak went from about 8 000
  at 0.7 to 20 000 at 1. The present one has four orders when grown and gains none.
- What was tried: a linear trunk radius made a stout tree by age 0.15; a leaf count
  by twig length thinned the crown to two leaves a twig just past each new order;
  shedding at 1.8 times the preset's left the old oak thinner than the mature one.
- `a_sapling_is_not_a_small_old_tree` holds the shapes: taller and heavier at every
  step, broad-leaved crowns widening by at least 1.4, spruces and palms narrowing
  as much, a pine ending no narrower than its sapling (its old crown spreads into a
  broad top: crown base +0.12, limbs 1.7 times as long, upper limbs nearly as long
  as the lower, fewer rings), a conifer's needles moving up by at least a tenth of the height,
  saplings at least 1.5 times as slender, nothing borne by a sapling.
  `every_age_holds_together` grows every aging preset at `VERDANT_AGES` (0, 0.2, 1)
  and checks floating parts and its last level.

## Seasons

`plant/season.rs`. `Seasons` sits beside `look` on every parameter struct (not inside
`PlantLook`: presets carry their autumn colours, and a look that is not default
counts as styled). `Season::Summer` is the default and changes nothing.

- **Laid on afterwards.** No generator reads the season. `generate` grows the summer
  plant, shades the crown with the summer leaves, then `Plant::lay_season` repaints
  or drops parts by name (`Seasons::change`); `at_lod` does the same per level. The
  height, wind response, glow, tint and shade come from the summer plant, so every
  part that stays is the same mesh to the bit. That is the point: the export of the
  seasons shares one buffer. Do not let a season reach the growers or the per-vertex
  data (a tint, a sway weight, the height that `bake_bend` divides by), or it breaks.
- **Cards** are laid from the summer parts; `cards::lay` gives the season's textures
  to the atlas sources and leaves the dropped parts' triangles out of the bake.
- **Voxels** pick their cells and their palette slots from the summer colours, and
  only the slot colours are the season's mean (`Source::season`, `Fill::turned`).
  Quantising the season's colours directly gave other slots, other texture
  coordinates, and a buffer that could not be shared. What the season takes off
  gives the season's colour nothing (`Seasonal::Gone`, `Fill::turned_weight`): a
  bare plant's voxels take the colour of the bark in them, or the plant's bark where
  there is none, and an autumn cherry's voxels no pink of its blossoms. Dropping a
  bare plant's voxels was tried first and was wrong: at a voxel level the clusters'
  branches are not drawn, the voxels stand for them, and the far level was a trunk
  with stubs (a larch a bare pole) next to the bare branches of the card level.
- **Crown shade** of every level is the summer crown's: `generate` keeps it in
  `Plant::summer_crown` before laying the season, so `at_lod` never grows the
  summer plant again. `Plant::season_took` names the parts the season took off; the
  panel keeps their Glow and Look controls with it.
- **Mass** is weighed again (`weigh`) after the season on the full plant; lower levels
  take the full plant's as before.
- `export::write_seasons` matches each season's parts to the summer's in order by
  name and `MeshData::same_vertices`, and fails rather than write a file that
  would not fit the buffer. `glb_levels` and the season export share `gltf()`; a
  `.glb`'s binary chunk and its JSON, but for the `seasons` the stored spec now
  carries, are what they were (checked against main for eight plants: the oak with
  cards and voxels, the Lantern tree with collision, a berry bush with crown shade,
  the Glassleaf tree, a carded spruce, a recipe with wind as colour, a tulip). Unused
  accessors (the parts a season took off) stay in the autumn and winter files; a
  validator notes them and that is all.
- Tests: `seasons_change_colours_and_take_parts_off_never_the_shape` (every preset,
  four levels with cards and voxels: what goes, what stays, which fruit stays, herbs
  dried), `bare_plants_hold_together` (with a voxel level),
  `seasons_share_one_buffer`. With the season added, the stored preset hashes on this
  machine were the same as main's, line for line.
- Autumn takes the blossoms off (flower group), on trees and herbs: a cherry in
  blossom or a tulip in flower among turned leaves looked wrong. The default winter
  colour of herbs is a dark straw brown: the first, paler one (0.6, 0.52, 0.38) read
  silvery white on tulip leaves and ferns in the day scene.
- **Wood that stands on a leaf card goes with the card.** The stalk of a single
  blossom starts behind its leaf card, not on wood (`flowers` in `woody.rs`). In the
  `bark` part it stayed when the leaves fell and hung in the air: the dog rose, seed
  7, failed `bare_plants_hold_together` with 9,990 triangles. A season can only drop
  whole parts, so the stalks are a part of their own, `season::FLOWER_STALKS`, drawn
  with the bark's picture, in the wood group for glow, and dropped with the blossom
  from autumn on. Moving them changed the dog rose's stored hashes and nothing it
  draws in summer. Anything new that hangs from a card needs a part a season can drop.
- Since the exported file became part of the stored hashes, every preset's fourth hash
  changed with `seasons` in the stored spec; the first three did not, but for the dog
  rose.
- The four trees with a card for each leaf (ash, rowan, black locust, horse chestnut)
  came to main after the seasons were written and needed no code of their own: a leaf's
  stalk is on its card and falls with it. The stalks of candles, racemes and heads of
  berries stand on wood, in the bark's part, so they stay when the blossoms or fruits
  go. Looked at close up at seed 1, they read as twigs.
- **A plant that blooms before its leaves** (`WoodyParams::flower_first`, the cherry) is
  the one whose summer is spring. No generator reads the season here either: the leaves
  always grow, and `PlantParams::change` drops them while the blossom shows. So a season
  can have a part that the one before it had not, and `write_seasons` writes it with the
  first season that has it. Its leaves shade nothing while it blooms (`crown`). They are
  never seen green, except with `flowers` off.
- Not done: spring for the other plants (fresh leaves, blossom), snow, marcescent leaves
  (young beech and oak keep brown leaves through winter), and leaves varying in colour
  across one crown: a part has one picture, and splitting it would change the geometry.

## Hedges

`plant/hedge.rs`, `WoodyParams::clip` (`ClipShape::Off` by default: an unclipped
plant runs the old code path, `walk` with the branch's own length, and the stored
hashes hold).

- **Cut by halving.** `grow` walks a branch as before, inside a closure (`walk`) that
  draws the same numbers however long the branch is. With `Shears`, walks on clones
  of the branch's generator halve the length (`CUTS`, 10 times) until every joint past
  the foot lies inside the body less `inset` (a third of a leaf card), then the branch
  is walked for real. A cut branch is at least `SHORTEST_CUT`. The cut differs between
  passes (sag, light), which is safe: it changes no count of children or of draws on
  anything but the twig's own generator.
  `walk` also returns the turns of a sympodial axis (`kinks`): the branches at a node
  leave by them, so they have to come from the walk that is drawn. Anything new that
  the loop records for later goes the same way.
- **What grows from a cut branch keeps its length.** Children use `b.length` (the
  uncut length), so they reach the surface and are cut in turn; a cut twig keeps
  `leaf_nodes(b)` of its uncut length, its leaves crowded on the stub. That is the
  dense skin. Organs along a branch use the cut length.
- **Stems stand clear of the surface.** A stem on the edge of the body, or leaning out
  of it, was cut back to centimetres and its limbs left it at the ground:
  `bush_stems_lean_with_the_plant_and_do_not_swing` counts anything under 2% of the
  height as a stem and found it swinging. The row ends `Shears::room` inside the
  ends, and a stem's lean is cut by 0.6 until its point twice `room` below the top
  is inside by half of that (tested at 0.9 of the height, the top's own margin ruled
  out every lean and all stems stood upright). `branch_start` 0.06 on the presets
  keeps limbs off the ground.
- **Inset.** The wood ends a third of a leaf card inside the body, at most half of
  the top's half width (or a narrow body would hold no wood), 0.02 m on a plant
  without leaves. A cut shoot is at least three times as long as its collar is
  thick, as a broken limb is, so it comes out of the wood it leaves.
- **Stiff wood.** With the first presets' flexibility (1.1, the Privet bush's; shrubs
  start from 1.5) the privet hedge's bark was drawn
  out by 0.25 at most in wind 2.5 (`limbs_are_not_drawn_out_in_wind` allows 0.2): the
  leaves of a full shoot weigh on a stub. The presets use 0.35, and a clipped hedge
  barely moves in wind anyway.
- **Leaves on the skin.** `foliage` takes the body's normal as the outward direction,
  flattens a leaf pointing out of the body by `FLATTEN`, and shades leaves away from
  `Shears::core` (the middle of the body) instead of the crown centre. The leaves of
  the sides stand upright, so their floor is raised by half the card's width; at
  0.02 the full level's leaves reached 8 cm under the ground.
- **Leaves at lower levels.** A bush's leaves grow up to threefold at a lower level
  (no `LONGEST_LEAF`); on a hedge the lowest level stood a metre out of its body.
  A clipped plant's leaves are grown to `CLIPPED_LEAF_GROWTH` (1.6) of their card at
  most.
- **Triangles.** Wood is most of a hedge: the first privet hedge (ramify 2, leaf cards
  of 0.16 m) was 145 000 triangles at full detail, 60 000 of them bark at a later try.
  The presets (`levels` 3, `ramify` 1.3, cards of 0.2 and 0.24 m) are about 77 000 and
  75 000; a single Privet bush is 70 000. Two orders with more side shoots were worse:
  twigs keep the leaves (and so the joints) of their uncut length.
- **Leafy to the ground.** With the shrubs' round crown (`crown_taper` 0, the lowest
  limbs shortest) and the first presets' limbs leaving at 55° (`upward` 0.4 and
  0.45), the lower third of both
  hedges was bare stems under a leafy box, a row of standards rather than a hedge.
  A conical crown (`crown_taper` 1, the lowest limbs longest) with limbs leaving at 65°
  and `upward` 0.15 reaches the lower sides, and costs fewer triangles.
- **Seen and left:** in winter the hornbeam is a row of bare stems with short twigs;
  the cut stubs are too fine to show the body, and a real one would keep its brown
  leaves. The voxel level is scattered cubes, as on every bush.
- **Age.** A hedge's `stems` and `stem_spread` do not age (a row is planted at once);
  its height goes from 0.35 to 1.1 of its own and `clip.width` from 0.5 to 1.2.
  These ranges are written into the bush presets that are clipped
  (`give_presets_growth`); a tree or bush clipped in the panel or a file keeps the
  ranges of its unclipped preset. A body shorter than it is wide is as long as wide.
- **Tests**: `a_hedge_is_clipped_to_one_body` (nothing but leaves outside the body,
  no leaf under the ground, lower levels' leaves within two cards of it, and leaves
  near the surface over 90% of 20 cm cells of both sides and the top),
  `a_young_hedge_is_lower_and_narrower`, `files_from_before_hedges_grow_what_they_did`,
  the unit tests in `hedge.rs`, and every test that walks the presets.
- **Stems thick enough for cut shoots.** A cut twig keeps the leaves of its full length,
  so a hedge's stems carry more leaf than an open bush's. With main's stem limits
  (`stems_stand_by_what_they_carry`) the Privet hedge's 22 mm stems were thickened to
  27 mm by `generate`; the preset asks for 28 mm. A new clipped preset needs the same
  check at its own age.

## Remains

`plant/remains.rs`. Off by default (`Remains::Standing`); a standing plant ignores
`cut`, `face`, `years` and `thinnest`, and no old plant changes.

- The plant grows standing, cards and voxels off, and is cut after simplify, glow
  and tint, while the tubes still say where every ring is (`MeshData::tube_layout`).
  `compact` and `optimize` forget them, so everything that needs rings (the crush,
  `Break`) runs before the split at the cut.
- `Pose` is worked out on the full level and handed to every lower one through
  `Plant.pose`: where the log lies, the standing height (lower levels grow their
  leaves as the standing plant does) and the remains' own height (the cleanup's
  touching distance). A lower level that worked out its own pose would lie elsewhere.
- The way it falls comes from its own generator (`REMAINS_SEED`); the roll is the one
  of twelve that brings the weight of the wood lowest.
- The trunk's foot is set for the coarsest ring, six faces, and the ground clip at
  `-bury` takes off what a finer ring has below that. Set for the true circle, a
  coarse level's foot stood above the ground and its whole log was taken away.
- `Crush` moves every vertex and ring centre of what falls into a layer on the ground
  by how thin its wood is. It moves nothing on a triangle that reaches below the cut,
  so a felled tree's stump is the stump on its own to the vertex.
- `Break` cuts thin wood between rings, where the radius crosses `thinnest`, so every
  level breaks a limb at the same place; cutting at the first thin ring made coarse
  levels a metre longer.
- The cleanup (`grounded`) is the tests' float test. Its touching distance goes by the
  height of what is left, so it runs again until nothing more goes; measured before
  taking things away, it kept a stub the tests found floating. Leaves rest on the stump
  only through twigs, not the trunk: the first coarse willow's big leaves touched the
  stump from above.

## Recipes

`crates/verdant-plants/src/plant/recipe.rs`: the eighth kind, a plant described by data.
A recipe is a list of `AxisRule`s; each says how one stem grows and holds `Attach` rules
for what grows on it (a further axis rule, a leaf or an organ), where and how many. The
first rule is the stems'. A rule may name itself.

- **Its own grower.** It borrows `Load`, `Weight`, the wind and drag constants, organs,
  bark, flesh and strands from `woody.rs` and `organs.rs`, which made a few of their
  items `pub(super)`, and runs three passes (weights, swing, final). Nothing in
  `woody.rs` changed what it does.
- **Limits.** Counts are capped (`MOST_RULES`, `MOST_ATTACHMENTS`, `DEEPEST`,
  `MOST_STEMS`, `MOST_AXES`, `MOST_MEMBERS`, `MOST_AT_A_POINT`), and on top of them one
  budget, `MOST_COST`, about triangles at full detail. Axes, leaves, organs and skins
  (hairs, thorns, beards) draw on it in the order they are grown, at full detail's
  numbers whatever the level, so every level leaves out the same things. Skin density is
  cut to what is left. Without the budget, recipes with hairs on hundreds of twigs made
  millions of triangles and the random test ran for over ten hours.
- **One part name, several materials.** Each axis rule has its own bark colour.
  `Builder::split` (on for recipes only) keeps parts of one name and different
  materials apart, and the export finds a material by name and material. Off, a name
  keeps the material it was first given, as before.
- **Rules the float test forced:**
  - A leaf or organ whose far end stays inside the wood it grows from is not grown
    (`shows`, with `outer` and `ahead`).
  - No stretch between two joints is longer than `LONGEST_STEP` (0.1 m). The wind's
    lean depends on a vertex's height, so a part fixed between two far-apart joints
    drifted off them by about the square of the stretch.
  - A joint swings no further than its height above the ground (`GROUND_HOLD`). A
    runner heading into the ground trails along it, with the slope set on a unit
    heading: normalizing after setting the slope made the step steeper again.
  - A twig that stays wholly inside the wood it leaves, padded by how far what it
    carries reaches (`carried_reach`), is grown muted. Each child gets the parent's
    wood as an `Around` (rings of joint and radius, with balls at the joints and the
    cap cone), and `Around::holds` tests the child's path against it. The twigs around
    it held it at full detail; a lower level left them out and it hung inside the wood
    touching nothing. A twig with a skin or axes of its own is never sealed.
  - A bead is at least 3.5 times as wide as its string is thick
    (`organs.rs`, beards). A 3 cm string hid 3 cm beads, and the float test's `buried`
    rule only counts bark.
- **A glow needs a pattern.** `Glow::default()` has `pattern: Off`, so a colour and a
  strength alone light nothing. `lit()` in the presets sets `Whole`; the first four
  glowing recipe presets were dark at night until it did.
- **A crease in a turned shape is a point given twice** in its outline
  (`MeshData::lathe` draws no triangles between two equal rows). The cap's rim was
  smoothed over, and its sides' normals pointed down the stalk
  (`solid_parts_face_outwards`). No organ of an old preset has a repeated point.
- **Random recipes pick from the first nine skins** (`RANDOM_SKINS`): a skin added
  to `BarkStyle::ALL` later (`Fluted`, the hornbeam's; `Wrinkled`, the beech's) would change how many numbers
  a random recipe draws and with it every random recipe. Add new skins at the end of
  `ALL` and leave the count alone.
- **Random recipes pick from the first five broad leaf shapes** (`RANDOM_LEAVES`),
  for the same reason: `BROAD` grew from five to nine with the toothed (beech),
  the pleated (hornbeam), the heart and the notched leaf, and a pick over its whole length gave
  every random recipe another leaf. Add new shapes at the end of `BROAD`.
- **Random recipes** (`RecipeParams::random`, also the panel's "random recipe" button)
  are drawn from the panel's ranges. `random_recipes_hold_together` grows 20 of them
  (about 40 s) at two details, four levels, still air and two moments of wind.
  `VERDANT_RECIPES=n` grows more: 60 pass in 2.3 minutes. A failure names the recipe
  number; `probe` with `random K` shows it and `recipe_dump` with `RECIPE=K` writes it
  as a parameter file for `view --params`.
- **Tests**: `recipe_files_load_and_grow` (a hand-written file, its round trip, the
  float test), `random_recipes_hold_together`, and the eight presets in every test that
  goes through `all_plants` and in the stored hashes.

## The spawn plugin

`crates/verdant-plants-bevy/src/spawn.rs`: `PlantsPlugin` grows the plant of every new or
changed `VerdantPlant` on Bevy's async compute pool and swaps its child parts when done.
The viewer and the forest example don't use it: they keep their own caches and levels.

- **`GrownPlant` means "shows what the component asks for".** `start_growing` takes it
  off when the component changes and `finish_growing` puts it back with the new parts.
  Tests and games wait on `Without<GrownPlant>`; keep that promise if the flow changes.
- **A change regrows the whole plant**, even one that only swaps an override material.
  Inserting a new `Growing` drops the old task, which cancels it.
- **Only `PlantPart` children are replaced.** Children the game added stay. Removing the
  component (`forget_removed`) despawns the parts and drops a growth still running.
- **`finish_growing` skips a plant whose component changed since it last ran.** Otherwise
  a change made after `start_growing` in the same frame would mark old parts grown and
  hand them the new override materials; the next frame regrows it.
- **Surfaces** (texture + paint + glow pattern) are shared through a `Mutex<Vec<Arc<Surface>>>`
  the tasks see, least recently used first out: the first task to need one makes its
  images, mip maps included, inside a `OnceLock` (off the main thread, where mip chains
  would drop frames), and others wait on it. The first plant to appear takes those
  images out and adds them to the app; the handles go in a second `OnceLock`. The images
  use `RenderAssetUsages::RENDER_WORLD`, so a kept surface costs GPU memory only. Card
  atlases and voxel palettes are one plant's pictures and never enter the list. Parts
  drawn in an override material make no surface.
- **Tests run without a GPU** (`MinimalPlugins`, assets, `MeshPlugin`, `ImagePlugin`).
  `Assets<StandardMaterial>` comes from Bevy's PBR plugin, so a test that uses override
  materials registers it with `init_asset`.
- `examples/grove.rs` reads the shaders from `../../assets` (Bevy's asset root is the
  crate folder under `cargo run`).

## Shaders

- The shadow and depth prepass has no vertex normals. `plant_prepass.wesl` must not
  require `VERTEX_NORMALS` for the wind, or shadows stop following the plants.
- The wind in `crates/verdant-plants/tests/generate.rs` (`wind_offset`) mirrors
  `crates/verdant-plants-bevy/src/shaders/wind.wesl`. Change both together.
- The shader lowers a leaning stem so that it turns and does not stretch. With sway
  offsets of tens of centimetres that term pulled willow whips off their branches, so
  for plants with `WindResponse::limbs` it uses the lean alone. Grass and flowers need
  the whole offset there (seed heads came off without it), hence the per-plant switch
  (`wind.shape.x`).
- That lowering is an arc that keeps the stem's length: the offset over the height is
  the angle, up to `STEEPEST` (0.5, a stem leaning about 57° from upright), and the stem
  runs straight on from there. The first version lowered by offset²/2h without a limit:
  grass in wind 2.5 was pressed flat, drawn out to several times its length and pushed
  under the ground on some seeds. Any new formula must hold for an offset larger than
  the height.
- Limbs turn through the limb matrix (`meshdata::Limb`, attributes `_LIMB_DIAGONAL`
  and `_LIMB_ACROSS`, shader locations 10 and 11 added in `WindExtension::specialize`).
  The sway is `w·o − L·o`, linear in `w` and `L`, so a child that starts between two
  joints with the interpolated `w` and `L` stays on its parent. Anything attached must
  take the `Limb` of its joint (`Wind::with_limb`, `TubePoint::limb`), exactly as it
  takes the sway weight and phase; `leaf()` adds its own rows, `Limb::fill` a tube's.
  Kinds without `limbs` leave tubes at zero; their leaves still turn.
- `L·o` is a first-order turn: a stretch still lengthens by about (turn)²/2. For plants
  with `limbs` the sway grows past strength 1 only up to `1 + SWAY_ROOM` (0.6), which
  keeps that small. `limbs_are_not_drawn_out_in_wind` holds p95 under 0.12 and the
  most under 0.2 (measured 0.105 and 0.153, date palm dead fronds).
- WGSL cannot divide a matrix by a scalar; multiply by the reciprocal. Shader errors
  only show at run time: render once after any shader change.
- The wind's clock is `globals.time`, passed into `wind_offset` and `glow_now`. The
  forward pass has it as `bevy_pbr::render::mesh_view_bindings::globals` (binding 11);
  the prepass and shadow passes bind it at group 0 binding 1, which
  `plant_prepass.wesl` declares itself. `update_wind` must never write materials every
  frame: Bevy prepares a changed material again, and thousands of them cost more than
  drawing the plants (the forest ran at 3.6 fps instead of 6.4).

## The forest example

`examples/forest.rs` is one file, built to time levels of detail at scale. What it does
that isn't obvious:

- **Archetypes.** Up to 2000 plants each grow from their own seed; past that it grows
  128 (`--archetypes N`), shared out among the classes (`share`), and every other spot
  places a copy, turned and scaled, sharing meshes and materials. Growing 500 000 trees
  takes about 9 s.
- **Streaming.** `stream` re-spawns plants each time the camera crosses a `CELL`
  (32 m): each plant gets only the levels whose visibility ranges reach within two
  cells (one, or two while crossfading), and nothing past its last level or the haze
  (`Forest.reach`: the taiga draws to `FOG_VISIBILITY * FOG_REACH`, 1800 m, where the
  haze leaves under one 8-bit step of contrast). Bevy keeps at most 65 535 distinct
  `VisibilityRange`s, so ranges are shared per prototype and level, never per plant.
- **The far forest** (`--far M`, taiga 600 m by default, F toggles it). The ground is
  cut into `TILE` (64 m) squares. A tile wholly past `far` whose plants are all
  planted is drawn as one mesh of columns and its plants get no levels at all. A
  column is `FAR_CELL` (2 m) across, 4 m past twice `far`; each prototype keeps a
  `Profile` (1 m bins of the highest point and its colour), and `far_mesh` splats
  every plant's turned and scaled profile into a grid with `SPILL` (8 m) around the
  tile. A column's top is the mean of the tops that land in it, its colour that of the
  highest, times `CROWN_SHADE`; sides only where a neighbour is lower. Lit
  `StandardMaterial` with vertex colours, no shadows. With the highest top the band of
  columns near the horizon came out 14–20 levels darker than the voxel forest it
  replaces: a solid wall hides the bright haze that shows between crowns. Brightening
  the colour (`CROWN_SHADE` 1.0 or 1.4) changed it by under half a level; the mean top
  brings it within 4. Compare with `--at 0,45,700 --look-at 0,15,-500 --count 500000
  --screenshot` against `--far 0`.
- **Voxel bricks** (`crates/verdant-plants-bevy/src/bricks.rs`, the voxels mode's
  default; `B` and `--no-bricks` switch them off). The last level of every prototype with
  voxels is drawn without triangles or entities: compute passes trace its 4×4×4 bricks
  per pixel into a 64-bit buffer (depth above colour, `atomicMax`), and a full-screen
  pass writes colour and depth after the opaque meshes. The far columns are off while
  bricks are on. Traps:
  - Metal's 64-bit atomics are min and max only, with no return value: the buffer can't
    be read with `atomicLoad`. The occlusion pass binds it again, read-only, as pairs
    of words.
  - A buffer bound for writing in a dispatch can't also drive that dispatch: the
    counter is copied into a separate indirect buffer.
  - WGSL reserves `set`, `from` and `to` as names. Two entry points that call one
    function naming two textures both need both bound, so the occlusion pass has one
    entry point per depth texture kind.
  - Storage bindings need `*_sized(false, None)` layouts: the typed ones take the
    element type's size as the minimum binding size.
  - Without the occlusion bands the horizon was traced about a hundred times over.
    Coarser bricks (`--brick-detail 2`, `4`) were slower, not faster: one thread per
    brick walks every pixel the brick covers, and a few large bricks hold up their
    whole SIMD group.
  - Lighting copies Bevy's for the cubes (transmission 0.3, GGX at roughness 0.8,
    ambient reflection). Lambert alone was 10 levels too green.
- **Profiling.** `--profile` flies from the forest's edge into it for at most 600 m
  (`--seconds`, `--modes`). Each row adds `far MB` (the columns' vertex and index
  bytes), `p5 ms` and a line of plants and triangles in view per level and for the
  columns, averaged over the flight. The `tally` system counts them on every eighth
  frame: on every frame it took about 3 ms at 500 000 trees. Metal gives wgpu no
  timestamps, so there is no GPU time. `--frame-log PATH` writes every frame of every
  flight (flight, seconds into it, clock seconds, frame ms, triangles): repeat a mode
  in `--modes` to fly the same path again and see what drifts. A profile grows only
  the modes it flies and a picture only its own (`Config::modes`); a window and
  `--compare` grow all three.
- **A headless run waits for the GPU** (`wait_for_gpu`, before the render graph, for
  everything submitted so far). A window's swapchain holds the CPU back; without one
  nothing does, and when the GPU is the slower of the two the frames queue up to
  wgpu's limit of 4096 Metal command buffers. That queue was the "fixed 3.5 GB of
  graphics memory" this file used to list as unexplained (it appeared at about 800
  plants because that is where the GPU fell behind): 2 GB of pooled command buffer
  storage and 0.4 GB of `MTLResourceList`, growing over the first minutes. It also
  made the frame times those of the CPU, with hitches of 100 ms where the queue
  filled. With the wait the same flight is 6 ms shorter at the median and has no
  frame over 55 ms. `heap -s PID | grep CommandBuffer` shows the queue: about a
  hundred live buffers is right, thousands is this.
- **How steady it is** (taiga, 500 000 trees, voxels, 1920×1080, 4 samples, a quiet
  M5 Air): ten flights of 60 s over the same path gave p50 47.2 ms in the first
  minute and 50.3 to 52.3 after it (the Air has no fan), p99 51 to 62, the worst
  frame of the ten minutes 76 ms and none over twice the median. Memory
  (`phys_footprint`) was 3.5 GB for the first three minutes, then 2.53 GB, and rose
  16 MB over the next six with the last three flights level: nothing leaks. The drop
  is the allocator handing back what growing freed, when it chooses to.
- **Timing on a busy machine.** Other builds and Spotlight move p50 by a factor of two
  between runs. Compare `p5 ms` (the frames nothing got in the way of), from runs of
  the two versions taken in turn, several rounds, and take the best of each. Under a
  load average of 100 even that is good to about 2 ms. The shaders are built into the
  binary, so old shaders against new takes two builds.
- **One level at a time.** `--only N` draws only level N, in its own band of distance,
  with no columns; `--only none` draws no plants. `--msaa 1|2|4` sets the samples per
  pixel (4 by default).
- **Where the time goes** (taiga, 500 000 trees, voxels, M5 Air, 1920×1080): GPU-bound,
  the render thread waits on Metal's command buffer. 12.5M of 26.6M triangles come
  from about 1000 plants (levels 0 and 1). `--bias 0.25` runs at about 20 fps;
  `--archetypes 16` changes nothing. Best frames per level, in ms, with the 3 ms of
  counting still in them:

  | Level | Whole | No foliage quads | No bark | 1 sample |
  |---|---|---|---|---|
  | none | 5.9 | | | |
  | 0, full | 18.6 | 7.8 | 15.5 | 12.1 |
  | 1, plain | 27 | 7.9 | 25.7 | 21.4 |
  | 2, cards | 20.8 | 8.1 | 15.8 | 16.0 |
  | 3, bricks | 17.2 | | | |

  The needle and card quads are 60 to 80% of each mesh level, the bark 1 to 5 ms.
  Level 1 at 320×180 still takes 17.1 ms (7.8 without needles): about half of the
  needles' cost is per triangle and half is filling 4 samples. Of the bricks' 17.2 ms
  the trace is 11.7, the tree culling 0.6, the occlusion tiles 1.0 and the resolve
  1.2; without the occlusion bands it is 43.
- **What did not make the near levels faster** (each tried and measured at 500 000
  trees, none kept):
  - Unlit needles, opaque needles (no alpha test) and no wind: no change. The cost is
    not the shading, the texture or the wind's arithmetic.
  - Smaller vertices (normals, UVs, colours and indices packed to 16 bits): no change.
    Packing the positions too makes the trees vanish: Bevy 0.20.1's
    `Mesh::take_gpu_data` recomputes the bounds from the vertex values and gets none
    for packed positions, so a mesh kept only in the render world loses its bounds. A
    run that comes out three times faster has probably stopped drawing something:
    look at a picture before believing a number.
  - A depth prepass with the main pass drawn at equal depth: slower (level 1's best
    frames 27.1 → 45.6 ms, 21.4 → 43.1 at 1 sample). The needles are drawn twice and
    the GPU already hides what it can per tile. It also needs the same flutter in
    both passes (normals in the prepass, `@invariant` positions) or leaves show white
    holes, and opaque bark cannot dither in a prepass that has no fragment shader.
  - Bevy's occlusion culling of whole trees: slower.
- **Shadow proxies** (`--shadow-proxy`, H cycles off / every level / proxy). Every
  plant within `SHADOW_REACH` (the last cascade's 250 m, plus the streaming margin)
  gets a copy of its voxels mode's last level (a plain last level for kinds without
  voxels) on render layer `PROXY_LAYER`. The sun's `RenderLayers` hold layers 0 and 1
  and the camera's only 0, so Bevy draws the copy into the shadow maps and nowhere
  else; the levels drawn get `NotShadowCaster`. `PROXY_BIT` marks the variant grown
  for it and the plants that have one spawned. Things learnt:
  - A proxy where the crown is shades the crown: every needle inside a cube lies
    behind the cube's sunward face. The taiga came out 6 levels of 255 darker than
    with every level casting. `--proxy-push` (default `PROXY_PUSH`, 1 m) moves the
    copy along the sun's rays. Seen from the sun its shadow falls where it did, and
    the sunlit needles at the crown's edge come out in front of it. Errors against
    every level casting (2000 trees, as in "Measuring a switch", over the forest
    below the horizon; two runs of one setting differ by 0):

    | Shadows | Mean | RMS | Strong |
    |---|---|---|---|
    | none | +12.1 | 16.9 | 13.5% |
    | proxy, no push | −6.3 | 11.9 | 6.5% |
    | proxy, 0.5 m | −3.2 | 9.2 | 3.6% |
    | proxy, 1 m | −0.6 | 8.5 | 2.9% |
    | proxy, 2 m | +2.2 | 9.9 | 4.2% |

    Looking down at 45° into the gaps (`--at 0,40,60 --look-at 0,0,0`), 1 m gives
    −0.1, 11.1 and 5.7% against none's +21.5, 28.6 and 34.6%. Under a closed canopy
    both are equally dark.
  - Cost (taiga, 500 000 trees, voxels, a machine under a load of 50 to 185, so
    good to tens of milliseconds; best of three rounds taken in turn): p5 / p50 ms

    | Shadows | p5 | p50 |
    |---|---|---|
    | off | 61 | 84 |
    | every level | 210 | 395 |
    | proxy | 106 | 198 |
    | proxy, `--shadow-filter hardware` | 105 | 155 |
    | every level, hardware | 198 | 354 |

    About 18 000 proxies with 15M triangles are spawned. With `--only none` (no
    plants drawn) the proxies alone cost about 20 ms and no less with `--still`: the
    cost is their triangles, not the wind. The rest of what proxy shadows cost is
    receiving them: every needle fragment samples the cascades. The hardware 2×2
    filter moves the error by 0.1 to 0.2 RMS.
  - **Far proxies** (`--proxy-far`, default `PROXY_FAR` 60 m; `--proxy-copy`). Past
    the split a plant casts with a coarser copy of its bricks (`Bricks::levels`, cells
    2 or 4 times the voxels'), built by `brick_cubes` as still cubes (no wind) in one
    plain `StandardMaterial`; plants without bricks (the understory) cast nothing
    there. The push is scaled by the copy's cell size: with the 1 m push a copy 1
    split at 60 m came out 1.9 levels dark and copy 2 4.2, with it 0.7 and 1.7.
    Errors against every level casting, aerial view / looking down:

    | Split | RMS | Strong | RMS down | Strong down |
    |---|---|---|---|---|
    | none | 8.5 | 2.9% | 11.1 | 5.7% |
    | 30 m, copy 1 | 11.2 | 5.4% | 14.0 | 8.8% |
    | 60 m, copy 1 | 9.7 | 4.1% | 11.1 | 5.8% |
    | 60 m, copy 2 | 10.8 | 5.2% | 11.2 | 5.9% |

    Cost (500 000 trees, alpha to coverage on, load 40 to 155, best of three, p5 /
    p50 ms): no split 174 / 280 with 15M shadow triangles, copy 1 155 / 239 with 4M,
    copy 2 129 / 265 with 1.8M. Copy 1 is the default for its picture.
  - Not done: fewer or shorter cascades. Proxies have no crossfade and switch from
    near to far only when the camera crosses a `CELL`, so a shadow can change shape
    then.
- **Anti-aliasing of cut-outs.** 4× MSAA smooths triangle edges but not the edges a
  mask cuts out of a needle or card. The forest draws masked materials with alpha to
  coverage (`Grower::coverage`, on with `--msaa 2|4`, off with `--no-coverage`):
  `plant_fragment.wesl` sharpens the alpha to a pixel's width about the cutoff, so
  the covered samples follow the mask's edge (a mip level's blurred alpha would
  thin the needles with distance) and drops pixels it leaves uncovered. Brightness
  moves by 0.5 of 255 or less. It costs about 30 ms a frame at 500 000 trees (p5 74
  → 103, three rounds, the same in each), with or without the drop: the coverage
  itself is the cost on this GPU, not shading empty pixels. Bevy's FXAA on top of the
  samples (on by default, `--no-fxaa`) costs nothing measurable (p5 72.2 → 70.8, p50
  79 → 80). Both are on by default at the user's choice (2026-12-05), for the
  picture: of the four ways, coverage + FXAA came closest to a reference of 36
  samples a pixel (3× the size each way with 4 samples, shrunk in linear light)
  without the bright needle pixels FXAA alone leaves, though FXAA alone was within
  half a level of it in every measure. Luminance RMS against the reference over the
  forest, with the blurred part taken out ("fine"), and under a camera move of a
  third of a pixel in still air (the error in how the picture changes, and the
  share of pixels off by more than 24):

  | Way | Fine, aerial | Fine, looking down | Change error | Off by 24 |
  |---|---|---|---|---|
  | cut-outs | 11.6 | 12.4 | 16.9 | 10.0% |
  | coverage | 11.0 | 10.8 | 14.4 | 8.7% |
  | FXAA | 8.9 | 9.7 | 12.5 | 6.6% |
  | coverage + FXAA | 9.4 | 9.2 | 12.4 | 6.6% |

  Coverage alone also shows its fixed sample pattern as a cross-hatch when
  zoomed. Bevy's shadow prepass cuts an
  alpha-to-coverage material at alpha 0.05, not its cutoff: with `--shadows` the
  cut-outs cast slightly heavier shadows than before. The viewer still cuts.
- **Crossfades are not dithered.** The plant fragment shader never calls
  `visibility_range_dither`, so inside a crossfade band both levels are drawn whole.
  Fixing it changes the pictures in the bands and saves their double drawing.
- **Conifers are cards from level 1.** `grow()` in the example changes a conifer's
  levels (`near`): level 1 draws every branch as cards (`cards: 1`, `keep: 1`), level
  2 every ring (`rings: true`), level 3 stays voxel bricks. The needles were 60 to 80%
  of the plain levels. Triangles in view at 500 000 trees: level 1 from 7.2M to 2.5M,
  level 2 from 5.7M to 1.5M, the whole frame from 18.0M to 8.2M. The atlas is 512
  pixels (`--atlas-size`); 1024 changes the switch errors by under 3%. The whole frame,
  main against this on a quiet machine, both waiting for the GPU, three rounds taken
  in turn: p50 58.0, 59.0 and 67.0 ms before, 46.9, 49.5 and 52.0 after (17 fps to
  21 in the first round; later rounds are warmer). Each level alone was only timed
  under load: level 1 26.9 → 16.1 ms, level 2 15.7 → 12.4.
- **Level 2 is bound by fill now, not triangles.** With ring cards it draws 1.5M
  triangles and still takes two thirds of what 5.7M took. Leaving out the trunk's
  mesh (half of the entities) changes nothing; leaving out the upright view cards
  halves it. One view card per ring is cheaper and leaves rings bare from one side
  (the 1→2 error goes from 8.9 to 9.2, its strong share from 1.2 to 1.7%). Per-branch
  cards with view cards at level 2 give the lowest error (6.2) and are three times
  slower than rings (8.6M triangles).
- **Measuring a switch.** `--level N` draws every plant at level N whatever its
  distance. A grove (`--count 60`) is shot at the distance of a switch (FOV is 45°,
  so a level ends at height / (screen height × 0.828): 2.4, 6.0 and 15.1 tree heights)
  once at each of the two levels, and the pictures are compared over the pixels the
  trees cover: luminance difference after a Gaussian blur of 3 pixels, as RMS (which
  weighs strong changes) and as the share of pixels over 24 of 255 ("strong"). The
  eye catches a blob that changes brightness before it catches needle noise, so the
  blurred number is the one to watch. RMS and strong share:

  | Switch | Before | Now |
  |---|---|---|
  | 0→1 at 65 m | 16.2, 10.8% | 16.9, 13.2% |
  | 1→2 at 160 m | 11.4, 3.1% | 8.9, 1.2% |
  | 2→3 at 380 m | 7.5, 0% | 7.8, 0% |

  Before, the 0→1 error sat on the outlines against the sky (thinned needles change
  the silhouette); now it is inside the crowns, where the cards lack the glints of
  single needles. Ring cards are brighter than the bricks (mean +5 of 255 at 380 m)
  and cover a fifth more pixels there: the next thing to fix at 2→3.
- **Memory** (taiga, 500 000 trees and 250 000 small plants, a voxels profile): 2.55
  GB once the allocator has settled, 3.5 GB at most while growing. It was 7.0 and
  8.3 GB. Of the 2.55: 1.5 GB on the GPU (card atlases 613 MB, two of 512 pixels with
  their normals for each of about 110 plants; other textures 145 MB; meshes 273 MB;
  the rest targets and buffers), 0.5 GB of heap in use, and 0.4 GB the system counts
  as owned outside both, there with any forest and not looked into. What went:
  - the queue of frames (2.4 GB, above);
  - a spec in every spot: `Spot::spec` held 864 bytes for each of 750 000 spots and
    about 130 of them grow a plant. `spots()` lays the forest out twice now, the
    second time to write only those specs. Writing them all and dropping them (a box
    each) left the same gigabyte with the allocator;
  - the levels of modes the run can't draw (211 MB of meshes in a voxels profile).
  Tried and left: normal maps of two channels (Bevy rebuilds z) save 190 MB, but a
  card's normals can point away from the viewer and two channels can't say so: the
  1→2 switch error went from 8.93 to 9.10 and its strong share from 1.21 to 1.54%.
  A bounded channel from the growers changed nothing, and
  `malloc_zone_pressure_relief` gives back 0 bytes on macOS 27. To look again:
  `footprint -p PID` for the kinds of memory, `heap -s PID` for what is live, and
  `MallocStackLogging=lite` with `malloc_history PID -allBySize` for who asked.
  A forest of under 2000 plants shares nothing, so 1000 taiga trees are slower than
  20 000.

## Known gaps

- **Spots of the Christmas tree's trunk still show.** The shoots on the trunk leave
  spots a few centimetres tall in view from some sides, at the feet of a ring's
  branches most of all. The two lower levels drop most of those shoots and show more
  of the trunk. Needles on the branch wood itself, as a real fir has, would fill
  the first 7 cm of each branch, which are bare.
- **A fir without `brush` can keep a loose piece of a shoot.** At a lower level of
  detail the second piece of a shoot of the year may be kept where the first is
  dropped. No tested seed shows one that floats: a neighbour's card has held it so
  far. `shoot` with `chained` set for every fir fixes it and changes the lower
  levels of three presets.
- **Decorations are not bodies.** A bauble, a light or the garland may still touch
  or pass through a spray: only sprays and wood keep apart.
- **Voxel levels have hidden holes.** An empty cell that filled cells shut in on
  every side gets six walls nobody sees. Oak, linden, box and 24 more presets have
  them, as the Christmas tree does. A flood fill from outside in `voxelize` removes
  them and changes those presets' exported files.
- **Only a fir's comb sprays take `brush`.** Other needle pictures have no list of
  their shoots; the shoots of a side shoot's side shoot bear no crest.
- **Card and voxel levels carry no snow.** Those levels are drawn from a recording
  of the build, and snow is laid after it, on the cards of the finished mesh. A
  snowy conifer exported with `--cards` or `--voxels` turns green at those levels.
  Only conifers take snow; broadleaves, bushes and the ground plants do not.
- **A heap of snow is a low mound on a flat card.** Seen along the card it is a
  thin white blade, and a card that stands alone at the edge of the crown shows it.
- **Decorations stop at plain geometry.** Materials have no metalness, so baubles
  carry a drawn reflection, the same on every ball whatever stands round it. The
  wire of the lights is not drawn. On a
  level that draws branches as cards or voxels the decorations of those branches go
  into the picture without their glow, and the garland between them is gone. Pines
  and junipers cannot be dressed.
- **Near conifers cost the most.** The taiga at 500 000 trees runs at 20–21 fps on the
  M5 Air at 1920×1080 with shadows off (the default) in 2.6 GB, 3.5 GB while it
  grows. The clearing's 31–34 fps and 7.2 GB were measured before headless runs
  waited for the GPU and aren't measured again. Shadows double the frame time and
  are off by default; shadow proxies take about two thirds off that (see "Shadow
  proxies" above, measured on a busy machine). `NANITE_PLAN.md` is the plan (opaque
  needles, shared parts, bone wind).
- **Some voxel levels are still off in brightness.** Against the full plant's crown in
  summer (mean of yaw 34 and 214) the crystal spruce's are at 1.42, the Lombardy poplar's
  at 1.39, the holly's at 1.31, the juniper's and the larch's at 1.3, the silver fir's at
  0.72, the hawthorn's at 0.77 and the ash's at 0.78. The share of the sun is one value for
  a kind (see "Voxels"), and crowns differ in how open they are. In winter the birch's are
  at 0.39 and the horse chestnut's at 0.58, as they were; the cause is not looked into.
- **Bricks draw the wood as whole cells**, thicker and darker than the wood itself, so a
  forest of them is darker than one of cubes: with `forest --count 40 --archetypes 8
  --bias 0.12 --still --compare` the voxel picture's mean brightness is 13% under the full
  plants' with bricks and 5% under with `--no-bricks` (17% and 8% before the light under
  "Voxels").
- **Glowing plants' cards and voxels are dark.** They drop the glow, so the voxels of the
  moon willow, the glassleaf tree and the lantern tree are at 0.3 to 0.45 of the full
  plant even by day.
- **A tree of single leaves keeps every leaf at lower levels.** The ash's levels at
  age 0.7 are 337 000, 219 000, 152 000 and 137 000 triangles (the elm's 156 000 to
  56 000): the wood thins out, and a leaf goes from 9 triangles to 5 and 3, but none is
  left out. Its card and voxel levels are as cheap as any tree's.
- **Grass, flowers, ferns and recipes don't age.** `PlantParams::growth` is `None`
  for them. Enums don't age either: no range turns smooth bark
  into furrowed. `young_bark` and the birch's bands go by the radius of the wood instead.
- **Ferns, grass, flowers and palms get no cards or voxels.** They return the plain
  level (`grow()`, `PlantKind::has_cards`).
- **A conifer's card level reads sparser than its plain level**: the cards show
  full-detail branches with thin needles, the plain level wider sprigs. Cards are
  also flatter lit: a texel averages many needles, so the glints are gone.
- **Limbs stretch a little in wind.** The limb matrix makes the stretch second order:
  at strength 2.5, 95% of a part's edges stay within about 7% of their length (11%
  for old palm fronds), 15% at most. A true rotation per stretch would remove
  the rest but needs the turn angle, not only the matrix.
- **Wind from size covers trees, bushes and palms.** Conifers, grass, flowers and ferns
  keep a `WindResponse` set per kind (`limbs: false`, `rate: 1.0`).
- **Palm fronds are too light.** One card at 0.6 kg/m² weighs a few kilograms, well under a real
  frond (not measured against a source), so the notional midrib is thin and every frond's swing sits at the `FURTHEST` cap.
  `Wood::reaction` never applied to palm fronds (they use `curvature`, not `sag`); the
  palm default is 0 only to say so.
- **Wind constants are judgement.** `LEAF_DRAG 0.1` was 0.5 at first and gave sways of
  metres; `FURTHEST` caps a swing at a quarter of the branch's length. Trees with stout
  trunks now lean by millimetres, far less than the old hand-set values. Every preset
  comes out at `rate` 1.0; only a whip (a sixth of the radius, 1.5 × the height,
  flexibility 10) is slower. The motion was checked on film strips (`--wind-time`, 16
  frames 0.1 s apart) of the meadow, willow, cypress, tulip and spruce, never in the
  live viewer.
- **Light is the plant's own shade.** No neighbours, no avoidance between branches, and
  `DENSEST` caps the crown at a leaf area index of 5 because bushes otherwise came out
  with a median light of 0.01 and shed nearly everything. Conifers and palms have no
  light competition.
- **Posture is one stress.** `Wood::reaction` is subtracted from the bending moment
  once; there is no growth over years. 2 MPa removes nearly all sag from conifer
  branches, so their sag test sets it to 0.
- **Five and six levels add little to small plants.** A flower runs out of parts to
  leave out: the last two of six levels of every flower preset are the same mesh. The
  levels test allows equal counts from the fourth pair on, never a heavier level. The
  last two switch distances are also close together (1.28% and 1% of the screen height).
- **Checked once, not by the default tests:** seeds 1 to 100 at six levels (2026-12-01,
  all tests pass), and a six-level file in Blender 5.2 and Babylon.js 9 (see the
  README). No game engine was tried.
- **Glow is shown, not cast.** No light falls from a glowing part onto the ground or
  the plant itself; a few point lights at the brightest clusters are in
  `FANTASY_PLAN.md` (milestone 5).
- **Glow checks that were made:** night, dusk and black light screenshots of the five
  glowing presets, their day shapes, the float and level tests over them at seeds 1, 7
  and 23, and two exports opened in Blender 5.2 run without a window (emission, strength,
  map and `_GLOW` all arrive). Not checked: the pulse in motion (screenshots are one
  moment), the glow controls in the panel, and a glowing file in Babylon.js.
- **Look checks that were made:** day screenshots of the seven presets with a look,
  night ones of the Glassleaf tree, the float, level and mesh tests over them at seeds
  1 to 25 and six levels, and three exports (Opal lily, Sunset palm, Glassleaf tree)
  opened in Blender 5.2 run without a window: thin film thickness and ior, `_TINT` and
  the material extras arrive; diffuse transmission is ignored by its importer, and the
  gradient along the plant is not drawn without a shader that reads `_TINT`. Not
  checked: any other glTF viewer, shaped leaves in moving wind beyond the float test,
  and the Look section of the panel.
- **Iridescence is not the extension's.** The viewer shifts the surface colour; the
  glTF extension tints reflections. A file looks tamer elsewhere than in Verdant.
- **Organ checks that were made:** day screenshots of the three presets with organs
  and of their trunks from close by; dusk, night and one moment of wind for the
  Lantern tree, night for the Finger tree; a sheet of six levels for each; the six
  other twig-end shapes on the Finger tree; every test over the three presets at seeds
  1 to 100 and six levels; and the Lantern and Thorn-moss trees opened in Blender 5.2
  run without a window (the parts and their emission arrive). Later the same day: the
  Organs and Trunk shape sections of the panel by scripted clicks and drags (all nine
  twig-end shapes from the list, every head slider, a colour, strands with twist and
  root flare; the plant and the weight follow); film strips of the Lantern and
  Thorn-moss trees (eight moments 0.2 s apart, wind 1.5: strings swing from where they
  hang, more at their free ends, and curls ride their twigs as one piece); the Finger
  tree's file in Blender 5.2 (bark, hairs and pods, emission and its maps arrive); and
  the Berry bush with thorns, beaded strings and bells, by eye at two levels and in
  wind, and with two more bushes in the float test (all 19 cases pass at seeds 1–40 and
  six levels). Not checked: any other glTF viewer, and the live
  viewer's motion (film strips are still pictures).
- **Seen in those checks and left as it is:** a curl is as thick as its size says,
  which on a thin twig end is thicker than the twig, with a step where it starts; a
  string hangs straight down through any branch below it; and the panel moves by a
  row when the weight line gains or loses its "leaves" part.
- **A strand trunk is a ridged trunk.** The strands overlap the core and one another.
  Separate stems with air between them would need each strand to carry branches,
  which the plan leaves to milestone 4.
- **The organ tests skip `leaves` when checking how low a part reaches.** Leaves that
  grow to cover for missing ones reach under the ground on weeping trees at lower
  levels, with or without organs; that is older than the organs.
- **Scales and the smooth skin have no preset.** Both are reachable from the bark type
  list only and were seen as swatches, not on a plant.
- **The panel was clicked through only in part.** With `--ui` and `--input`: the kind
  of twig end, the Organs and Trunk shape sliders, one colour button, scrolling. The
  Glow and Look sections, the lists of kind and preset, the seed buttons, export and
  parameter files from the panel were seen drawn and never worked. No one has used the
  panel in a window on this machine from an agent session.

## Commits

- Commits carry the author's identity only. Never add `Co-Authored-By` lines or any
  tool attribution to commits or pull requests.
- Commit and push only when asked.
- `exports/` and scratch files stay out of commits.
