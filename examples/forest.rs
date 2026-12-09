//! A forest of generated plants, every one of them different, to look at and time the
//! levels of detail side by side.
//!
//! ```text
//! cargo run --release --example forest -- [options]
//! ```
//!
//! Each plant is grown once, with every level each way of drawing it has: plain meshes,
//! branch cards, and voxels on the last level. All of them stay loaded, so switching
//! between the ways is instant and shows the same plants from the same place. Levels
//! change with Bevy's visibility ranges, crossfading as a game would, at the distances
//! where each level's `screen_height` says it takes over.

use std::{
    collections::HashMap,
    path::PathBuf,
    process::ExitCode,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use bevy::{
    asset::{AssetHandleProvider, RenderAssetUsages},
    camera::{
        Hdr, RenderTarget,
        primitives::{Aabb, Frustum, Sphere},
        visibility::{RenderLayers, VisibilityRange},
    },
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    light::{
        CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod,
    },
    pbr::{DistanceFog, FogFalloff},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::PollType,
        renderer::RenderDevice,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    shape::Sphere as Ball,
    window::PresentMode,
};
use bevy_egui::{
    EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui,
    input::{egui_wants_any_keyboard_input, egui_wants_any_pointer_input},
};
use verdant_plants::{
    plant::{Bricks, ConiferParams, Lod, PlantKind, PlantParams, PlantSpec, generate},
    rng::Rng,
    texture::{self, TextureSpec},
};
use verdant_plants_bevy::{
    bricks::{BrickInstance, BrickPlugin, BrickScene},
    render,
    wind::{PlantMaterial, Wind, WindExtension, WindPlugin},
};

const HELP: &str = "\
forest: a forest of generated plants for comparing and timing levels of detail

USAGE: cargo run --release --example forest -- [options]

  --scene S            clearing (default) or taiga: a dense conifer forest with
                       an understory, rocks, haze and a sky
  --count N            trees (default 1000), every one its own seed; taiga adds
                       half as many small plants under them
  --kinds K            trees, bushes or woody (both); default trees (clearing)
  --seed N             first seed (default 1)
  --lods N             levels of detail, 2 to 6 (default 4)
  --mode M             full, plain, cards or voxels (default voxels)
  --spacing M          metres between trees (default 9, taiga 4.5)
  --texture-size N     bark, leaf and glow textures (default 256)
  --atlas-size N       card atlases (default 512)
  --bias F             multiplies every switch distance (default 1)
  --no-fade            switch levels at once instead of crossfading
  --no-cull            keep the last level at any distance
  --shadows            sun shadows cast by every level drawn (off by default: they
                       double the frame time)
  --shadow-proxy       sun shadows cast by a stand-in: every plant within the
                       shadows' reach casts its voxel level, unseen, and the levels
                       drawn cast nothing
  --shadow-filter F    hardware (2x2), gaussian (the default) or temporal: how the
                       shadow maps are sampled where shadows fall
  --proxy-push M       moves the proxies M metres along the sun's rays, out of the
                       crowns they stand in for (default 1)
  --proxy-far M        past M metres a plant's proxy is a coarser copy of its voxels,
                       standing still, and plants without voxels cast nothing
                       (default 60; 0 keeps the voxel level at every distance)
  --proxy-copy N       which coarser copy the far proxies are: 1 has cells twice
                       the voxels' size, 2 four times (default 1)
  --archetypes N       grow N plants and plant copies of them everywhere, turned and
                       scaled at random, sharing meshes and materials (default: every
                       plant its own up to 2000 plants, 128 past that)
  --still              no wind
  --threads N          generation threads (default: all cores but one)
  --size WxH           off-screen picture size (default 1920x1080)
  --frames N           frames to wait after the last plant (default 90)
  --screenshot PATH    render off screen once everything is in, save, quit
  --compare DIR        render full, plain, cards, voxels and the level tint off
                       screen from the same place, save them and their
                       difference from full, print how far each is off, quit
  --profile            fly the same path once per way of drawing (into the forest
                       from its edge, at most 600 m), print frame times and
                       triangles, quit (add --headless for no window)
  --seconds S          length of each profiling flight (default 8)
  --frame-log PATH     with --profile, write every frame of every flight as a line
                       of flight, seconds into it, clock seconds, frame ms, triangles
  --modes LIST         the ways of drawing --profile flies, comma separated
                       (default plain,cards,voxels,full)
  --headless           no window
  --far M              draw the forest wholly past M metres as columns of its
                       plants' last level, tile by tile (default: taiga 600,
                       clearing 0 = off)
  --no-bricks          draw the voxels mode's last level as cubes of triangles
                       (and the far forest as columns) instead of as voxel
                       bricks traced without triangles
  --level N            draw every plant at level N, whatever its distance
  --only N|none        draw only level N, in its own band of distance, or no
                       plants at all: what one level costs (with --profile)
  --brick-detail PX    pixels a brick cell covers before a coarser copy is drawn
                       (default 1)
  --no-coverage        cut needles, leaves and cards out at their alpha's midpoint
                       instead of covering samples by alpha (alpha to coverage, on
                       by default with --msaa 2 or 4), which smooths their edges
  --no-fxaa            leaves out FXAA, which smooths the finished picture's edges
                       on top of the samples (on by default)
  --msaa N             samples per pixel, 1, 2 or 4 (default 4); foliage is where
                       the samples cost: 1 takes a fifth to a third off a level
  --assets DIR         load the shaders from DIR instead of this checkout's assets:
                       old shaders against new from one binary
  --at X,Y,Z           camera position
  --look-at X,Y,Z      point the camera looks at

KEYS: right mouse drag looks, WASD moves, Q/E down/up, Shift faster, wheel
changes speed; Tab next way of drawing, 1-6 show only that level, 0 back to
automatic, T tints plants by level, Space (held) shows full detail, K culling,
F the far forest's columns, B voxel bricks, H shadows (off, every level, proxy),
[ and ] bias.
";

/// The vertical field of view: the switch distances follow from it.
const FOV: f32 = std::f32::consts::FRAC_PI_4;

// ---------------------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kinds {
    Trees,
    Bushes,
    Woody,
}

impl Kinds {
    fn choices(self) -> Vec<(PlantKind, usize)> {
        let kinds: &[PlantKind] = match self {
            Kinds::Trees => &[PlantKind::Tree],
            Kinds::Bushes => &[PlantKind::Bush],
            Kinds::Woody => &[PlantKind::Tree, PlantKind::Bush],
        };
        kinds
            .iter()
            .flat_map(|&k| (0..k.presets().len()).map(move |i| (k, i)))
            .collect()
    }
}

/// What the forest is and how it is lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
enum Scene {
    /// Broadleaf trees on a grid under a plain sky: for comparing levels.
    Clearing,
    /// Tall spruces and pines close together, an understory, rocks, haze and a sky.
    Taiga,
}

/// A way of drawing the far levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The full plant at every distance: what the levels are measured against.
    Full,
    /// Every level a thinner mesh.
    Plain,
    /// The far levels with branch cards.
    Cards,
    /// Cards, and voxels on the last level.
    Voxels,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::Full, Mode::Plain, Mode::Cards, Mode::Voxels];

    fn label(self) -> &'static str {
        match self {
            Mode::Full => "full",
            Mode::Plain => "plain",
            Mode::Cards => "cards",
            Mode::Voxels => "voxels",
        }
    }

    /// The bit of the variants a mode draws; full draws level 0 of any.
    fn bit(self) -> u8 {
        match self {
            Mode::Full | Mode::Plain => 1,
            Mode::Cards => 2,
            Mode::Voxels => 4,
        }
    }

    fn next(self) -> Mode {
        Mode::ALL[(Mode::ALL.iter().position(|&m| m == self).unwrap() + 1) % Mode::ALL.len()]
    }
}

struct Args {
    scene: Scene,
    count: usize,
    kinds: Kinds,
    seed: u32,
    lods: usize,
    mode: Mode,
    /// The modes `--profile` flies, in order.
    modes: Vec<Mode>,
    spacing: f32,
    texture_size: u32,
    atlas_size: u32,
    bias: f32,
    fade: bool,
    cull: bool,
    shadows: Shadows,
    archetypes: Option<usize>,
    still: bool,
    threads: usize,
    size: UVec2,
    frames: u32,
    screenshot: Option<PathBuf>,
    compare: Option<PathBuf>,
    assets: Option<String>,
    profile: bool,
    frame_log: Option<PathBuf>,
    seconds: f32,
    headless: bool,
    at: Option<Vec3>,
    look_at: Option<Vec3>,
    far: Option<f32>,
    bricks: bool,
    brick_detail: f32,
    only: Option<u8>,
    level: Option<usize>,
    msaa: u32,
    proxy_push: f32,
    proxy_far: f32,
    proxy_copy: usize,
    shadow_filter: ShadowFilteringMethod,
    coverage: bool,
    fxaa: bool,
}

impl Args {
    fn parse() -> Result<Args, String> {
        let mut args = Args {
            scene: Scene::Clearing,
            count: 1000,
            kinds: Kinds::Trees,
            seed: 1,
            lods: 4,
            mode: Mode::Voxels,
            // Full last: at full detail a big forest leaves buffers behind that slow the
            // flights after it.
            modes: vec![Mode::Plain, Mode::Cards, Mode::Voxels, Mode::Full],
            spacing: 0.0,
            texture_size: 256,
            atlas_size: 512,
            bias: 1.0,
            fade: true,
            cull: true,
            shadows: Shadows::Off,
            archetypes: None,
            still: false,
            threads: std::thread::available_parallelism()
                .map(|n| n.get().saturating_sub(1).max(1))
                .unwrap_or(4),
            size: UVec2::new(1920, 1080),
            frames: 90,
            screenshot: None,
            compare: None,
            assets: None,
            profile: false,
            frame_log: None,
            seconds: 8.0,
            headless: false,
            at: None,
            look_at: None,
            far: None,
            bricks: true,
            brick_detail: 1.0,
            only: None,
            level: None,
            msaa: 4,
            proxy_push: PROXY_PUSH,
            proxy_far: PROXY_FAR,
            proxy_copy: 1,
            shadow_filter: ShadowFilteringMethod::Gaussian,
            coverage: true,
            fxaa: true,
        };
        let mut it = std::env::args().skip(1);
        fn value<T: std::str::FromStr>(
            it: &mut impl Iterator<Item = String>,
            flag: &str,
        ) -> Result<T, String> {
            it.next()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("{flag} needs a value"))
        }
        fn vec3(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<Vec3, String> {
            let text: String = value(it, flag)?;
            let v: Vec<f32> = text
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            match v[..] {
                [x, y, z] => Ok(Vec3::new(x, y, z)),
                _ => Err(format!("{flag} takes X,Y,Z")),
            }
        }
        while let Some(flag) = it.next() {
            match flag.as_str() {
                "--scene" => {
                    args.scene = match value::<String>(&mut it, &flag)?.as_str() {
                        "clearing" => Scene::Clearing,
                        "taiga" => Scene::Taiga,
                        other => return Err(format!("unknown scene {other}")),
                    }
                }
                "--count" => args.count = value::<usize>(&mut it, &flag)?.max(1),
                "--kinds" => {
                    args.kinds = match value::<String>(&mut it, &flag)?.as_str() {
                        "trees" => Kinds::Trees,
                        "bushes" => Kinds::Bushes,
                        "woody" => Kinds::Woody,
                        other => return Err(format!("unknown kinds {other}")),
                    }
                }
                "--seed" => args.seed = value(&mut it, &flag)?,
                "--lods" => args.lods = value::<usize>(&mut it, &flag)?.clamp(2, 6),
                "--mode" => {
                    let name: String = value(&mut it, &flag)?;
                    args.mode = *Mode::ALL
                        .iter()
                        .find(|m| m.label() == name)
                        .ok_or_else(|| format!("unknown mode {name}"))?;
                }
                "--modes" => {
                    let names: String = value(&mut it, &flag)?;
                    args.modes = names
                        .split(',')
                        .map(|name| {
                            Mode::ALL
                                .into_iter()
                                .find(|m| m.label() == name)
                                .ok_or_else(|| format!("unknown mode {name}"))
                        })
                        .collect::<Result<_, _>>()?;
                }
                "--spacing" => args.spacing = value::<f32>(&mut it, &flag)?.max(1.0),
                "--texture-size" => {
                    args.texture_size = value::<u32>(&mut it, &flag)?.clamp(32, 2048)
                }
                "--atlas-size" => args.atlas_size = value::<u32>(&mut it, &flag)?.clamp(64, 2048),
                "--bias" => args.bias = value::<f32>(&mut it, &flag)?.max(0.05),
                "--no-fade" => args.fade = false,
                "--no-cull" => args.cull = false,
                "--shadows" => args.shadows = Shadows::All,
                "--shadow-proxy" => args.shadows = Shadows::Proxy,
                "--no-shadows" => args.shadows = Shadows::Off,
                "--archetypes" => args.archetypes = Some(value::<usize>(&mut it, &flag)?.max(1)),
                "--still" => args.still = true,
                "--threads" => args.threads = value::<usize>(&mut it, &flag)?.max(1),
                "--size" => {
                    let text: String = value(&mut it, &flag)?;
                    let (w, h) = text
                        .split_once('x')
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                        .ok_or("--size takes WxH")?;
                    args.size = UVec2::new(w, h).max(UVec2::splat(64));
                }
                "--frames" => args.frames = value(&mut it, &flag)?,
                "--screenshot" => args.screenshot = Some(value(&mut it, &flag)?),
                "--compare" => args.compare = Some(value(&mut it, &flag)?),
                "--profile" => args.profile = true,
                "--frame-log" => args.frame_log = Some(value(&mut it, &flag)?),
                "--seconds" => args.seconds = value::<f32>(&mut it, &flag)?.max(1.0),
                "--headless" => args.headless = true,
                "--assets" => args.assets = Some(value(&mut it, &flag)?),
                "--at" => args.at = Some(vec3(&mut it, &flag)?),
                "--look-at" => args.look_at = Some(vec3(&mut it, &flag)?),
                "--far" => args.far = Some(value::<f32>(&mut it, &flag)?.max(0.0)),
                "--no-bricks" => args.bricks = false,
                "--shadow-filter" => {
                    args.shadow_filter = match value::<String>(&mut it, &flag)?.as_str() {
                        "hardware" => ShadowFilteringMethod::Hardware2x2,
                        "gaussian" => ShadowFilteringMethod::Gaussian,
                        "temporal" => ShadowFilteringMethod::Temporal,
                        other => {
                            return Err(format!(
                                "--shadow-filter takes hardware, gaussian or temporal, not {other}"
                            ));
                        }
                    }
                }
                "--no-coverage" => args.coverage = false,
                "--fxaa" => args.fxaa = true,
                "--no-fxaa" => args.fxaa = false,
                "--proxy-far" => args.proxy_far = value::<f32>(&mut it, &flag)?.max(0.0),
                "--proxy-copy" => {
                    args.proxy_copy = value::<usize>(&mut it, &flag)?.clamp(1, FAR_PROXY_COPIES)
                }
                "--proxy-push" => args.proxy_push = value::<f32>(&mut it, &flag)?.max(0.0),
                "--level" => args.level = Some(value(&mut it, &flag)?),
                "--only" => {
                    let v: String = value(&mut it, &flag)?;
                    args.only = Some(match v.as_str() {
                        "none" => u8::MAX,
                        v => v
                            .parse()
                            .map_err(|_| format!("--only takes a level or none, not {v}"))?,
                    });
                }
                "--msaa" => {
                    args.msaa = value(&mut it, &flag)?;
                    if ![1, 2, 4].contains(&args.msaa) {
                        return Err("--msaa takes 1, 2 or 4".into());
                    }
                }
                "--brick-detail" => {
                    args.brick_detail = value::<f32>(&mut it, &flag)?.clamp(0.25, 16.0)
                }
                "-h" | "--help" => {
                    print!("{HELP}");
                    std::process::exit(0);
                }
                other => return Err(format!("unknown option {other}\n\n{HELP}")),
            }
        }
        if args.spacing == 0.0 {
            args.spacing = match args.scene {
                Scene::Clearing => 9.0,
                Scene::Taiga => 4.5,
            };
        }
        // Pictures are rendered off screen.
        if args.screenshot.is_some() || args.compare.is_some() {
            args.headless = true;
        }
        if let Some(level) = args.level
            && level >= args.lods
        {
            return Err(format!(
                "--level {level}: the forest has levels 0 to {}",
                args.lods - 1
            ));
        }
        if let Some(level) = args.only
            && level != u8::MAX
            && level as usize >= args.lods
        {
            return Err(format!(
                "--only {level}: the forest has levels 0 to {}, or none",
                args.lods - 1
            ));
        }
        if let Some(path) = &args.frame_log {
            if !args.profile {
                return Err("--frame-log needs --profile".into());
            }
            // Now, not after the flights.
            std::fs::write(path, "").map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(args)
    }
}

// ---------------------------------------------------------------------------------------
// Growing the forest
// ---------------------------------------------------------------------------------------

/// Where a plant stands.
#[derive(Clone)]
struct Spot {
    position: Vec3,
    yaw: f32,
    scale: f32,
    /// What to grow, for the spots that grow their own plant. Boxed: a spec is 864
    /// bytes, and of 750,000 spots a hundred or so have one.
    spec: Option<Box<PlantSpec>>,
    /// What sort of plant it is (a preset, or a role in the scene): copies are only
    /// planted where a plant of the same class would stand.
    class: u32,
    /// The spot whose plant is drawn here; its own index unless it holds a copy.
    source: usize,
}

fn spots(args: &Args) -> Vec<Spot> {
    let lay = |wanted: &dyn Fn(usize) -> bool| match args.scene {
        Scene::Clearing => clearing(args, wanted),
        Scene::Taiga => taiga(args, wanted),
    };
    // Laid out twice: once to see which spots grow their own plant, and once more to
    // write those spots' specs. A spec for every spot of a big forest is most of a
    // gigabyte written and thrown away.
    let mut spots = lay(&|_| false);
    let archetypes = args
        .archetypes
        .unwrap_or(if spots.len() > 2000 { 128 } else { spots.len() });
    share(&mut spots, archetypes, args.seed);
    let specs = lay(&|i| spots[i].source == i);
    for (spot, laid) in spots.iter_mut().zip(specs) {
        spot.spec = laid.spec;
    }
    spots
}

/// Grows only about `archetypes` plants: each class keeps its share of them, in
/// proportion to how many spots it has (at least one), and every other spot of the class
/// draws one of them, picked at random.
fn share(spots: &mut [Spot], archetypes: usize, seed: u32) {
    for (i, spot) in spots.iter_mut().enumerate() {
        spot.source = i;
    }
    if archetypes >= spots.len() {
        return;
    }
    let mut classes: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, spot) in spots.iter().enumerate() {
        classes.entry(spot.class).or_default().push(i);
    }
    let total = spots.len();
    let mut rng = Rng::new(u64::from(seed) * 0x2545_F491 + 7);
    let mut keys: Vec<u32> = classes.keys().copied().collect();
    keys.sort_unstable();
    for key in keys {
        let members = &classes[&key];
        let grown = (archetypes * members.len())
            .div_ceil(total)
            .clamp(1, members.len());
        for &i in &members[grown..] {
            spots[i].source = members[(rng.next_u64() % grown as u64) as usize];
        }
    }
}

/// A jittered grid of plants around the origin, each a random preset of `kinds`. Only
/// the `wanted` spots get their spec.
fn clearing(args: &Args, wanted: &dyn Fn(usize) -> bool) -> Vec<Spot> {
    let side = (args.count as f32).sqrt().ceil() as usize;
    let half = (side as f32 - 1.0) * 0.5 * args.spacing;
    let choices = args.kinds.choices();
    let mut rng = Rng::new(u64::from(args.seed) * 0x9E37_79B9 + 17);
    (0..args.count)
        .map(|i| {
            let (x, z) = ((i % side) as f32, (i / side) as f32);
            let jitter = 0.35 * args.spacing;
            let (kind, preset) = choices[(rng.next_u64() % choices.len() as u64) as usize];
            Spot {
                position: Vec3::new(
                    x * args.spacing - half + rng.range(-jitter, jitter),
                    0.0,
                    z * args.spacing - half + rng.range(-jitter, jitter),
                ),
                yaw: rng.range(0.0, std::f32::consts::TAU),
                scale: rng.range(0.85, 1.15),
                spec: wanted(i).then(|| {
                    Box::new(PlantSpec::preset(
                        kind,
                        preset,
                        args.seed.wrapping_add(i as u32),
                    ))
                }),
                class: kind as u32 * 64 + preset as u32,
                source: i,
            }
        })
        .collect()
}

/// A dense conifer forest: spruces of many heights with pines standing over them on a
/// loose grid, and young spruces, ferns and shrubs scattered underneath. Each tree's
/// height, crown and colour are drawn from its own seed, so the same seed gives the
/// same forest. Only the `wanted` spots get their spec.
fn taiga(args: &Args, wanted: &dyn Fn(usize) -> bool) -> Vec<Spot> {
    let side = (args.count as f32).sqrt().ceil() as usize;
    let half = (side as f32 - 1.0) * 0.5 * args.spacing;
    let mut rng = Rng::new(u64::from(args.seed) * 0x9E37_79B9 + 29);
    let mut spots = Vec::with_capacity(args.count * 3 / 2);
    let conifer = |preset: usize, seed: u32, f: &mut dyn FnMut(&mut ConiferParams)| {
        let mut spec = PlantSpec::preset(PlantKind::Conifer, preset, seed);
        if let PlantParams::Conifer(p) = &mut spec.params {
            f(p);
        }
        spec
    };
    let shade = |c: [f32; 3], k: f32, warm: f32| [c[0] * k * warm, c[1] * k, c[2] * k / warm];
    for i in 0..args.count {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let jitter = 0.45 * args.spacing;
        let position = Vec3::new(
            x * args.spacing - half + rng.range(-jitter, jitter),
            0.0,
            z * args.spacing - half + rng.range(-jitter, jitter),
        );
        let seed = args.seed.wrapping_add(i as u32);
        let pine = rng.range(0.0, 1.0) < 0.25;
        let (tone, warm) = (rng.range(0.7, 1.05), rng.range(0.92, 1.12));
        let (a, b, c, d) = (
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
        );
        let spec = || {
            if pine {
                // Scots pine: a long bare trunk, orange higher up, and a few crooked limbs
                // carrying tufts of needles above the spruces.
                conifer(4, seed, &mut |p| {
                    p.height = 18.0 + 10.0 * a;
                    p.trunk_radius = 0.016 * p.height;
                    p.crown_start = 0.55 + 0.15 * b;
                    p.whorls = 9 + (5.0 * c) as u32;
                    // Crowded pines keep narrow crowns.
                    p.branch_length = 0.15 + 0.08 * d;
                    p.gaps = 0.2 + 0.25 * c;
                    // A tuft of a tall tree stands for a whole side shoot.
                    p.sprig_size = 0.042 * p.height;
                    p.sprig_density = 3.0;
                    // Single needles make the full level of one pine about 150 000
                    // triangles; a few hundred of them would take minutes to build and
                    // gigabytes to hold. The forest keeps the tufts.
                    p.real_needles = false;
                    p.needle_color = shade(p.needle_color, tone, warm);
                    p.needle_accent = shade(p.needle_accent, tone, warm);
                })
            } else {
                // Norway spruce: crowded trees lose their lower branches, the tall ones most,
                // and the shade leaves gaps and dead stubs in what is left.
                conifer(5, seed, &mut |p| {
                    p.height = 14.0 + 17.0 * a;
                    p.trunk_radius = 0.016 * p.height;
                    p.crown_start = 0.06 + 0.3 * b * (p.height / 31.0);
                    p.whorls = (p.height * 1.3) as u32;
                    p.branch_length = 0.16 + 0.08 * d;
                    p.droop = 4.0 + 16.0 * c;
                    // From broad old spruces to narrow spires.
                    p.crown_shape = 0.85 + 0.4 * b;
                    p.gaps = 0.15 + 0.35 * d;
                    p.hang = 0.4 + 0.5 * c;
                    p.sprig_size = 0.0375 * p.height;
                    p.needle_color = shade(p.needle_color, tone, warm);
                    p.needle_accent = shade(p.needle_accent, tone, warm);
                })
            }
        };
        spots.push(Spot {
            position,
            yaw: rng.range(0.0, std::f32::consts::TAU),
            scale: 1.0,
            spec: wanted(i).then(|| Box::new(spec())),
            class: u32::from(pine),
            source: 0,
        });
    }
    let reach = half + args.spacing;
    for j in 0..args.count / 2 {
        let seed = args.seed.wrapping_add((args.count + j) as u32);
        let position = Vec3::new(rng.range(-reach, reach), 0.0, rng.range(-reach, reach));
        let (pick, a, b) = (
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
        );
        let class = 2 + u32::from(pick >= 0.4) + u32::from(pick >= 0.8);
        let spec = || {
            if pick < 0.4 {
                conifer(5, seed, &mut |p| {
                    p.height = 1.5 + 4.0 * a;
                    p.trunk_radius = 0.02 * p.height;
                    p.crown_start = 0.03;
                    p.whorls = (p.height * 2.5) as u32 + 4;
                    p.sprig_size = 0.12 * p.height;
                    p.stubs = 0;
                })
            } else if pick < 0.8 {
                PlantSpec::preset(PlantKind::Fern, usize::from(b < 0.5), seed)
            } else {
                PlantSpec::preset(PlantKind::Bush, 0, seed)
            }
        };
        let scale = if pick < 0.4 {
            1.0
        } else if pick < 0.8 {
            1.0 + 0.6 * a
        } else {
            0.6 + 0.4 * a
        };
        spots.push(Spot {
            position,
            yaw: rng.range(0.0, std::f32::consts::TAU),
            scale,
            spec: wanted(args.count + j).then(|| Box::new(spec())),
            class,
            source: 0,
        });
    }
    spots
}

/// One level of one plant as one or more of the modes draw it.
struct Variant {
    level: usize,
    /// [`Mode::bit`]s of the modes that draw it.
    modes: u8,
    triangles: usize,
    parts: Vec<BuiltPart>,
}

struct BuiltProxy {
    mesh: Mesh,
    aabb: Aabb,
    triangles: usize,
}

struct BuiltPart {
    mesh: Mesh,
    aabb: Aabb,
    material: usize,
    voxels: bool,
}

/// A plant grown on a worker, ready to be spawned.
struct Built {
    index: usize,
    height: f32,
    radius: f32,
    images: Vec<(AssetId<Image>, Image)>,
    /// Bytes of the meshes of every variant, and of the textures this plant rendered.
    mesh_bytes: usize,
    texture_bytes: usize,
    materials: Vec<PlantMaterial>,
    variants: Vec<Variant>,
    profile: Profile,
    /// The voxel level as bricks, for the renderer that draws them without triangles.
    bricks: Option<Arc<Bricks>>,
    /// Far shadow proxies: the bricks' coarser copies as still cubes, from the second.
    far_proxies: Vec<BuiltProxy>,
    seconds: f32,
}

/// Textures shared between plants: a bark, leaf or glow picture is rendered by the first
/// plant that needs it.
#[derive(Default)]
struct SharedTextures {
    surfaces: HashMap<String, (Handle<Image>, Handle<Image>)>,
    glows: HashMap<String, Handle<Image>>,
}

struct Grower {
    lods: usize,
    /// Cut-outs (needles, leaves, cards) cover samples by their alpha instead of
    /// being cut: multisampling then smooths their edges as it does a triangle's.
    coverage: bool,
    /// The modes to grow levels for, as their bits.
    modes: u8,
    texture_size: u32,
    atlas_size: u32,
    handles: AssetHandleProvider,
    shared: Mutex<SharedTextures>,
}

impl Grower {
    fn reserve(&self) -> Handle<Image> {
        self.handles.reserve_handle().typed::<Image>()
    }

    fn grow(&self, index: usize, spot: &Spot) -> Built {
        let started = Instant::now();
        let spec = spot.spec.as_deref().expect("a grown spot keeps its spec");
        let full = generate(spec);
        let pulse = spec.params.glow().pulse;

        // Every level each mode draws; one variant for the levels modes share.
        // Only trees, bushes and conifers have cards and voxels; the others draw
        // their plain levels in every mode.
        let modes = if spec.kind().has_cards() {
            // A conifer's branches are cards from the first level down: its needles
            // are most of the triangles of a level that draws them, and a picture of
            // every branch switches from the full tree with no more of a jump than the
            // thinned needles did. All of its branches at level 1.
            let near = |mut lods: Vec<Lod>| {
                if spec.kind() == PlantKind::Conifer {
                    for (i, lod) in lods.iter_mut().enumerate().skip(1) {
                        if lod.cards == 0 {
                            lod.cards = 1;
                        }
                        if i == 1 {
                            lod.keep = 1.0;
                        }
                        // Past it a ring of branches is one cluster: a fifth of the
                        // triangles, and less of the screen drawn over twice.
                        if i >= 2 && !lod.voxels {
                            lod.rings = true;
                        }
                    }
                }
                lods
            };
            vec![
                (Mode::Plain.bit(), Lod::levels(self.lods)),
                (
                    Mode::Cards.bit(),
                    near(Lod::levels_for(self.lods, true, false)),
                ),
                (
                    Mode::Voxels.bit(),
                    near(Lod::levels_for(self.lods, true, true)),
                ),
                // The shadow proxy: the voxels mode's last level.
                (PROXY_BIT, near(Lod::levels_for(self.lods, true, true))),
            ]
        } else {
            let all = Mode::Plain.bit() | Mode::Cards.bit() | Mode::Voxels.bit();
            vec![
                (all, Lod::levels(self.lods)),
                (PROXY_BIT, Lod::levels(self.lods)),
            ]
        };
        let modes = modes.into_iter().filter(|(bit, _)| bit & self.modes != 0);
        let mut levels: Vec<(usize, Lod, u8)> = Vec::new();
        for (bit, lods) in modes {
            let last = lods.len() - 1;
            for (level, lod) in lods.into_iter().enumerate() {
                if bit == PROXY_BIT && level != last {
                    continue;
                }
                match levels.iter_mut().find(|(l, x, _)| *l == level && *x == lod) {
                    Some(found) => found.2 |= bit,
                    None => levels.push((level, lod, bit)),
                }
            }
        }

        let mut images = Vec::new();
        let mut materials: Vec<PlantMaterial> = Vec::new();
        let mut material_keys: Vec<String> = Vec::new();
        let mut variants = Vec::new();
        let mut profile = Profile::default();
        let mut bricks = None;
        let mut far_proxies = Vec::new();
        for (vi, (level, lod, bits)) in levels.into_iter().enumerate() {
            let plant = if level == 0 && lod.is_full() {
                full.clone()
            } else {
                full.at_lod(&lod)
            };
            if bits & Mode::Voxels.bit() != 0 && plant.bricks.is_some() {
                bricks = plant.bricks.clone();
            }
            if bits & PROXY_BIT != 0
                && let Some(set) = &plant.bricks
            {
                far_proxies = (1..set.levels.len().min(FAR_PROXY_COPIES + 1))
                    .map(|copy| brick_cubes(set, copy))
                    .collect();
            }
            if level + 1 == self.lods && bits & Mode::Plain.bit() != 0 {
                profile = Profile::of(&plant);
            }
            let mut parts = Vec::new();
            for (pi, part) in plant.parts.iter().enumerate() {
                let spec = &part.material;
                let tex = &spec.texture;
                let paint = spec.paint();
                // Atlases and palettes are pictures of this plant at this level.
                let own = matches!(tex, TextureSpec::Cards(_) | TextureSpec::Voxels(_));
                let key = if let TextureSpec::Cards(atlas) = tex {
                    // Levels with the same clusters share their cards' atlas.
                    format!("{index}/{atlas:?}")
                } else if own {
                    format!("{index}/{vi}/{pi}")
                } else {
                    format!("{tex:?}|{paint:?}")
                };
                let (color, normal, render) = {
                    let mut shared = self.shared.lock().unwrap();
                    match shared.surfaces.get(&key) {
                        Some((c, n)) => (c.clone(), n.clone(), false),
                        None => {
                            let pair = (self.reserve(), self.reserve());
                            shared.surfaces.insert(key.clone(), pair.clone());
                            (pair.0, pair.1, true)
                        }
                    }
                };
                if render {
                    let data = match tex {
                        TextureSpec::Cards(atlas) => atlas.render(self.atlas_size),
                        _ => texture::render_with(tex, &paint, self.texture_size),
                    };
                    let (c, n) = render::images(&data);
                    images.push((color.id(), c));
                    images.push((normal.id(), n));
                }
                let glow = spec.glow;
                let glow_map = (glow.is_on() && glow.pattern.has_map()).then(|| {
                    let key = format!("{key}|{:?}", glow.pattern);
                    let (handle, render) = {
                        let mut shared = self.shared.lock().unwrap();
                        match shared.glows.get(&key) {
                            Some(h) => (h.clone(), false),
                            None => {
                                let h = self.reserve();
                                shared.glows.insert(key, h.clone());
                                (h, true)
                            }
                        }
                    };
                    if render
                        && let Some(rgba) =
                            texture::render_glow(tex, &paint, glow.pattern, self.texture_size)
                    {
                        images.push((
                            handle.id(),
                            render::glow_image(&rgba, self.texture_size, tex.tiles()),
                        ));
                    }
                    handle
                });
                let material_key = if own {
                    format!("{index}/{vi}/{pi}")
                } else {
                    format!("{spec:?}")
                };
                let material = match material_keys.iter().position(|k| *k == material_key) {
                    Some(i) => i,
                    None => {
                        let mut base = render::standard_material(spec, color, normal, glow_map);
                        if self.coverage && matches!(base.alpha_mode, AlphaMode::Mask(_)) {
                            base.alpha_mode = AlphaMode::AlphaToCoverage;
                        }
                        materials.push(PlantMaterial {
                            base,
                            extension: WindExtension::new(plant.wind, plant.height)
                                .with_pulse(pulse)
                                .with_look(spec),
                        });
                        material_keys.push(material_key);
                        materials.len() - 1
                    }
                };
                let (min, max) = part.mesh.positions.iter().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
                );
                // Room for the wind to move it.
                let sway = Vec3::splat(0.1 * plant.height);
                let mut mesh = render::mesh(&part.mesh);
                // A thousand plants of several levels each: no copy kept on the CPU.
                mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
                parts.push(BuiltPart {
                    mesh,
                    aabb: Aabb::from_min_max(min - sway, max + sway),
                    material,
                    voxels: matches!(tex, TextureSpec::Voxels(_)),
                });
            }
            variants.push(Variant {
                level,
                modes: bits,
                triangles: plant.triangle_count(),
                parts,
            });
        }
        // The far forest's columns are of the plain last level, grown or not.
        if spec.kind().has_cards()
            && self.modes & Mode::Plain.bit() == 0
            && let Some(last) = Lod::levels(self.lods).last()
        {
            profile = Profile::of(&full.at_lod(last));
        }
        let texture_bytes = images
            .iter()
            .map(|(_, i)| i.data.as_ref().map_or(0, Vec::len))
            .sum();
        let mesh_bytes = variants
            .iter()
            .flat_map(|v| &v.parts)
            .map(|p| {
                let vertex: usize = p
                    .mesh
                    .attributes()
                    .map(|(a, _)| a.format.size() as usize)
                    .sum();
                p.mesh.count_vertices() * vertex + p.mesh.indices().map_or(0, |i| i.len() * 4)
            })
            .sum();
        Built {
            index,
            mesh_bytes,
            texture_bytes,
            height: full.height,
            radius: full.radius,
            images,
            materials,
            variants,
            profile,
            bricks,
            far_proxies,
            seconds: started.elapsed().as_secs_f32(),
        }
    }
}

/// Plants arriving from the workers.
#[derive(Resource)]
struct Incoming(Mutex<mpsc::Receiver<Built>>);

/// Starts the workers; each sends its plants as they are done.
fn start_growing(
    mut commands: Commands,
    images: Res<Assets<Image>>,
    forest: Res<Forest>,
    config: Res<Config>,
) {
    let grower = Arc::new(Grower {
        lods: config.lods,
        coverage: config.coverage && config.msaa > 1,
        texture_size: config.texture_size,
        atlas_size: config.atlas_size,
        modes: config.modes,
        handles: images.get_handle_provider(),
        shared: Mutex::default(),
    });
    let spots = forest.spots.clone();
    // Only the spots that hold their own plant are grown.
    let sources: Arc<Vec<usize>> = Arc::new(forest.copies.keys().copied().collect());
    let next = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (send, receive) = mpsc::channel();
    for _ in 0..config.threads {
        let (grower, spots, sources, next, send) = (
            grower.clone(),
            spots.clone(),
            sources.clone(),
            next.clone(),
            send.clone(),
        );
        std::thread::spawn(move || {
            loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&i) = sources.get(n) else { break };
                let spot = &spots[i];
                if send.send(grower.grow(i, spot)).is_err() {
                    break;
                }
            }
        });
    }
    commands.insert_resource(Incoming(Mutex::new(receive)));
}

// ---------------------------------------------------------------------------------------
// The forest in the world
// ---------------------------------------------------------------------------------------

#[derive(Resource)]
struct Config {
    lods: usize,
    /// The modes this run can draw, as their bits: only their levels are grown.
    modes: u8,
    texture_size: u32,
    atlas_size: u32,
    threads: usize,
    size: UVec2,
    headless: bool,
    frames: u32,
    /// Samples per pixel: 1, 2 or 4.
    msaa: u32,
    shadow_filter: ShadowFilteringMethod,
    /// Cut-outs drawn with alpha to coverage.
    coverage: bool,
    fxaa: bool,
}

/// One plant as the level choice sees it.
struct Planted {
    position: Vec3,
    /// Height after scaling, rounded to 1/32 of an octave (about 2%): copies of one plant
    /// at different scales then share their visibility ranges. Bevy keeps at most 65,535
    /// distinct ranges, and past that it culls other meshes (the ground) wrongly.
    height: f32,
    radius: f32,
    /// Index into [`Forest::prototypes`].
    prototype: u32,
    /// Index into [`Forest::tiles`].
    tile: u32,
}

fn rounded(height: f32) -> f32 {
    ((height.max(1e-3).log2() * 32.0).round() / 32.0).exp2()
}

/// A grown plant: meshes and materials shared by every spot drawing it.
struct Prototype {
    variants: Vec<ProtoVariant>,
    /// [`BuiltProxy`]s as meshes: copy 1 of the bricks first.
    far_proxies: Vec<FarProxy>,
    profile: Profile,
    /// Index into [`Forest::brick_sets`] of its voxel level as bricks.
    bricks: Option<u32>,
}

struct FarProxy {
    mesh: Handle<Mesh>,
    aabb: Aabb,
    triangles: usize,
}

struct ProtoVariant {
    level: usize,
    modes: u8,
    triangles: usize,
    parts: Vec<ProtoPart>,
}

struct ProtoPart {
    mesh: Handle<Mesh>,
    aabb: Aabb,
    material: Handle<PlantMaterial>,
    voxels: bool,
}

impl Prototype {
    fn proxy_triangles(&self) -> usize {
        self.variants
            .iter()
            .find(|v| v.modes & PROXY_BIT != 0)
            .map_or(0, |v| v.triangles)
    }

    /// The far proxy of bricks copy `copy` (1 is the first coarser one), or the
    /// coarsest there is.
    fn far_proxy(&self, copy: usize) -> Option<&FarProxy> {
        self.far_proxies
            .get(copy.saturating_sub(1))
            .or(self.far_proxies.last())
    }

    fn triangles(&self, level: usize, mode: Mode) -> usize {
        self.variants
            .iter()
            .find(|v| v.level == level && v.modes & mode.bit() != 0)
            .map_or(0, |v| v.triangles)
    }
}

/// What of a plant is in the world. Plants are streamed by distance: a plant gets the
/// levels it may show before it is streamed again (one, or two where it crossfades
/// between them, switched by visibility ranges), and nothing past its last level.
#[derive(Default)]
struct Streamed {
    /// One bit for each level spawned.
    levels: u8,
    /// The parts of those levels.
    entities: Vec<Entity>,
}

#[derive(Resource)]
struct Forest {
    spots: Arc<Vec<Spot>>,
    /// Every spot that holds its own plant, with the spots drawing it (itself first).
    copies: std::collections::BTreeMap<usize, Vec<usize>>,
    plants: Vec<Option<Planted>>,
    prototypes: Vec<Prototype>,
    streamed: Vec<Streamed>,
    planted: usize,
    started: Instant,
    /// Seconds from the start until the last plant was in.
    grown_in: Option<f32>,
    /// Seconds of worker time spent growing.
    work: f32,
    mesh_bytes: usize,
    texture_bytes: usize,
    /// Frame on which the last plant came in.
    last_frame: u32,
    /// `screen_height` of each level.
    screen_heights: Vec<f32>,
    /// Tinted copies of materials: (level, material) → copy.
    tinted: HashMap<(usize, AssetId<PlantMaterial>), Handle<PlantMaterial>>,
    /// How far a plant can be seen at all: past this the haze hides it, and it is not
    /// drawn, whatever its level.
    reach: f32,
    /// Where the far forest starts: the tiles wholly further away than this are drawn
    /// as columns instead of their plants. 0 draws every plant.
    far: f32,
    tiles: Vec<FarTile>,
    /// The tile of each spot.
    tile_of: Vec<u32>,
    far_material: Option<Handle<StandardMaterial>>,
    /// The voxel levels as bricks, one per prototype that has one.
    brick_sets: Vec<Arc<Bricks>>,
    /// The far shadow proxies' material: only its depth is ever drawn.
    proxy_material: Option<Handle<StandardMaterial>>,
}

/// How the forest is drawn.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
struct Settings {
    mode: Mode,
    /// Only this level, at any distance.
    level: Option<usize>,
    /// Multiplies the switch distances.
    bias: f32,
    fade: bool,
    cull: bool,
    tint: bool,
    /// The far forest drawn as columns (when the forest has one).
    far: bool,
    /// In the voxels mode, the last level drawn as bricks without triangles; the
    /// columns are then off.
    bricks: bool,
    /// Only this level is drawn, in its own band of distance, and no columns: what one
    /// level costs. A level the forest does not have draws no plants at all.
    only: Option<u8>,
    /// Space held: full detail for a moment.
    hold_full: bool,
    shadows: Shadows,
    /// Metres the shadow proxies are moved along the sun's rays.
    proxy_push: f32,
    /// Past this distance the shadow proxies are the far ones; 0 never.
    proxy_far: f32,
    /// The bricks' copy the far proxies are made of.
    proxy_copy: usize,
}

impl Settings {
    /// The mode bit and the level forced, if any, that are drawn now.
    fn drawn(&self) -> (u8, Option<usize>) {
        if self.hold_full || self.mode == Mode::Full {
            (Mode::Plain.bit(), Some(0))
        } else {
            (self.mode.bit(), self.level)
        }
    }

    /// Distance at which a plant `height` tall becomes too small for `level`.
    fn switch(&self, screen_heights: &[f32], height: f32, level: usize) -> f32 {
        self.bias * height / (screen_heights[level] * 2.0 * (FOV * 0.5).tan())
    }

    /// Visibility range of a level of a plant, or none for all distances.
    fn range(&self, screen_heights: &[f32], height: f32, level: usize) -> Option<VisibilityRange> {
        if self.drawn().1.is_some() {
            return None;
        }
        let last = screen_heights.len() - 1;
        let margin = |d: f32| if self.fade { 0.1 * d } else { 0.0 };
        let start = if level == 0 {
            0.0..0.0
        } else {
            let d = self.switch(screen_heights, height, level - 1);
            d - margin(d)..d + margin(d)
        };
        let end = if level == last && !self.cull {
            f32::MAX..f32::MAX
        } else {
            let d = self.switch(screen_heights, height, level);
            d - margin(d)..d + margin(d)
        };
        Some(VisibilityRange {
            start_margin: start,
            end_margin: end,
            use_aabb: false,
        })
    }

    /// The level a plant at `distance` is drawn with, if it is drawn.
    fn level_at(&self, screen_heights: &[f32], height: f32, distance: f32) -> Option<usize> {
        if let Some(level) = self.drawn().1 {
            return Some(level);
        }
        let last = screen_heights.len() - 1;
        (0..=last)
            .find(|&l| distance < self.switch(screen_heights, height, l))
            .or((!self.cull).then_some(last))
    }
}

/// A mesh of a level of a plant.
#[derive(Component)]
struct PartOf {
    level: usize,
    material: Handle<PlantMaterial>,
}

#[derive(Component)]
struct FlyCamera {
    yaw: f32,
    pitch: f32,
    speed: f32,
}

/// Puts in the plants the workers have finished, a few a frame.
fn plant(
    incoming: Option<Res<Incoming>>,
    mut forest: ResMut<Forest>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PlantMaterial>>,
    frames: Res<bevy::diagnostic::FrameCount>,
) {
    let Some(incoming) = incoming else { return };
    let receiver = incoming.0.lock().unwrap();
    let budget = Instant::now();
    while budget.elapsed() < Duration::from_millis(12) {
        let Ok(built) = receiver.try_recv() else {
            break;
        };
        for (id, image) in built.images {
            if let Err(error) = images.insert(id, image) {
                error!("texture lost: {error}");
            }
        }
        let handles: Vec<Handle<PlantMaterial>> = built
            .materials
            .into_iter()
            .map(|m| materials.add(m))
            .collect();
        // One mesh per part, shared by every spot drawing this plant.
        let prototype = Prototype {
            variants: built
                .variants
                .into_iter()
                .map(|v| ProtoVariant {
                    level: v.level,
                    modes: v.modes,
                    triangles: v.triangles,
                    parts: v
                        .parts
                        .into_iter()
                        .map(|p| ProtoPart {
                            mesh: meshes.add(p.mesh),
                            aabb: p.aabb,
                            material: handles[p.material].clone(),
                            voxels: p.voxels,
                        })
                        .collect(),
                })
                .collect(),
            far_proxies: built
                .far_proxies
                .into_iter()
                .map(|p| FarProxy {
                    mesh: meshes.add(p.mesh),
                    aabb: p.aabb,
                    triangles: p.triangles,
                })
                .collect(),
            profile: built.profile,
            bricks: built.bricks.map(|b| {
                forest.brick_sets.push(b);
                forest.brick_sets.len() as u32 - 1
            }),
        };
        let index = forest.prototypes.len() as u32;
        forest.prototypes.push(prototype);
        let copies = forest.copies[&built.index].clone();
        for &i in &copies {
            let spot = &forest.spots[i];
            let tile = forest.tile_of[i];
            forest.plants[i] = Some(Planted {
                position: spot.position,
                height: rounded(built.height * spot.scale),
                radius: built.radius * spot.scale,
                prototype: index,
                tile,
            });
            forest.tiles[tile as usize].planted += 1;
        }
        forest.planted += copies.len();
        forest.work += built.seconds;
        forest.mesh_bytes += built.mesh_bytes;
        forest.texture_bytes += built.texture_bytes;
        forest.last_frame = frames.0;
        if forest.planted == forest.plants.len() {
            let seconds = forest.started.elapsed().as_secs_f32();
            forest.grown_in = Some(seconds);
            info!(
                "{} plants ({} grown) in {seconds:.1} s ({:.2} s of work each); meshes {:.0} MB, textures {:.0} MB",
                forest.planted,
                forest.copies.len(),
                forest.work / forest.copies.len() as f32,
                forest.mesh_bytes as f64 / 1e6,
                forest.texture_bytes as f64 / 1e6,
            );
        }
    }
}

/// Cells the camera crosses before the plants are streamed again.
const CELL: f32 = 32.0;

/// Distance at which the taiga's haze leaves 5% of a plant's contrast.
const FOG_VISIBILITY: f32 = 900.0;
/// How many times [`FOG_VISIBILITY`] plants are drawn to in the taiga: there the haze
/// leaves about 0.25% of their contrast, less than a step of an 8-bit colour.
const FOG_REACH: f32 = 2.0;
/// Where the taiga's far forest starts: a tree of 20 m is about 40 pixels tall on a
/// 1080 pixel screen there, and the haze has taken 85% of its contrast.
const FAR: f32 = 600.0;

#[derive(Default)]
struct StreamState {
    /// What the plants were last streamed for: the camera's cell, the number of plants
    /// in, and the settings that pick what is spawned.
    cell: Option<IVec2>,
    planted: usize,
    settings: Option<Settings>,
}

/// Spawns and despawns plants as the camera moves: each plant gets the levels of the
/// mode drawn whose visibility ranges reach within two cells of where it is seen from,
/// and nothing past its last level or the haze. Between re-streams the camera moves
/// less than that, so the visibility ranges still switch levels exactly.
fn stream(
    mut commands: Commands,
    mut forest: ResMut<Forest>,
    settings: Res<Settings>,
    mut materials: ResMut<Assets<PlantMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    mut bricks: ResMut<BrickScene>,
    scene: Res<Scene>,
    mut state: Local<StreamState>,
) {
    let eye = camera.translation();
    let cell = (eye.xz() / CELL).floor().as_ivec2();
    // Settings that change which levels are spawned, or their ranges, re-stream
    // everything; the tint is kept up by `apply_settings`.
    let respawn = state.settings.is_none_or(|old| {
        old.drawn() != settings.drawn()
            || old.bias != settings.bias
            || old.cull != settings.cull
            || old.fade != settings.fade
            || old.far != settings.far
            || old.bricks != settings.bricks
            || old.only != settings.only
            || (old.shadows == Shadows::Proxy) != (settings.shadows == Shadows::Proxy)
            || old.proxy_far != settings.proxy_far
            || old.proxy_copy != settings.proxy_copy
    });
    if !respawn && state.cell == Some(cell) && state.planted == forest.planted {
        return;
    }
    let new_plants = state.planted != forest.planted;
    state.cell = Some(cell);
    state.planted = forest.planted;
    state.settings = Some(*settings);
    let forest = &mut *forest;
    let (bit, forced) = settings.drawn();
    let proxy = settings.shadows == Shadows::Proxy;
    let push = sun(*scene).forward() * settings.proxy_push;
    let last = forest.screen_heights.len() - 1;
    let margin = 2.0 * CELL;
    // Visibility ranges reach 10% past a switch when they crossfade.
    let fade = if settings.fade { 1.1 } else { 1.0 };
    // The voxels mode's last level as bricks: no entities for it, and no columns, since
    // the bricks reach as far as the haze.
    let bricked = settings.bricks
        && bit == Mode::Voxels.bit()
        && forced.is_none_or(|level| level == last)
        && settings.only.is_none_or(|level| level as usize == last)
        && last > 0;
    let only: u8 = match settings.only {
        None => u8::MAX,
        Some(level) => 1u8.checked_shl(level as u32).unwrap_or(0),
    };
    let columns = far_tiles(
        forest,
        eye,
        Settings {
            far: settings.far && !bricked && settings.only.is_none(),
            ..*settings
        },
        &mut commands,
        &mut meshes,
        &mut standard,
    );
    if respawn || new_plants {
        update_bricks(forest, *settings, bricked, &mut bricks);
    }
    for (i, planted) in forest.plants.iter().enumerate() {
        let Some(planted) = planted else { continue };
        let streamed = &mut forest.streamed[i];
        let distance = planted.position.distance(eye);
        // The levels whose ranges reach within a margin of here: what the plant may
        // show until the camera has crossed two more cells.
        let wanted: u8 = if distance > forest.reach || columns[planted.tile as usize] {
            0
        } else if let Some(level) = forced {
            1 << level
        } else {
            let near = distance - margin;
            let far = distance + margin;
            (0..=last)
                .filter(|&level| {
                    let starts = if level == 0 {
                        0.0
                    } else {
                        settings.switch(&forest.screen_heights, planted.height, level - 1)
                            * (2.0 - fade)
                    };
                    let ends = if level == last && !settings.cull {
                        f32::INFINITY
                    } else {
                        settings.switch(&forest.screen_heights, planted.height, level) * fade
                    };
                    starts < far && ends > near
                })
                .fold(0, |mask, level| mask | 1 << level)
        } & only;
        // The proxy, whatever is drawn: shadows fall into view from plants out of it.
        let far_proxy = settings.proxy_far > 0.0 && distance > settings.proxy_far;
        let wanted = if !proxy || distance - margin >= SHADOW_REACH {
            wanted
        } else if far_proxy {
            wanted | FAR_PROXY_BIT
        } else {
            wanted | PROXY_BIT
        };
        if wanted == streamed.levels && !respawn {
            continue;
        }
        for entity in streamed.entities.drain(..) {
            commands.entity(entity).despawn();
        }
        streamed.levels = wanted;
        let prototype = &forest.prototypes[planted.prototype as usize];
        let spot = &forest.spots[i];
        let transform = Transform::from_translation(spot.position)
            .with_rotation(Quat::from_rotation_y(spot.yaw))
            .with_scale(Vec3::splat(spot.scale));
        for variant in &prototype.variants {
            if wanted & 1 << variant.level == 0 || variant.modes & bit == 0 {
                continue;
            }
            if bricked && variant.level == last && prototype.bricks.is_some() {
                continue;
            }
            for p in &variant.parts {
                let material = if settings.tint {
                    tinted(
                        &mut forest.tinted,
                        &mut materials,
                        variant.level,
                        &p.material,
                    )
                } else {
                    p.material.clone()
                };
                let mut entity = commands.spawn((
                    transform,
                    Visibility::Inherited,
                    Mesh3d(p.mesh.clone()),
                    MeshMaterial3d(material),
                    p.aabb,
                    PartOf {
                        level: variant.level,
                        material: p.material.clone(),
                    },
                ));
                if let Some(range) =
                    settings.range(&forest.screen_heights, planted.height, variant.level)
                {
                    entity.insert(range);
                }
                // As in the viewer: a voxel crown would shadow itself.
                if p.voxels {
                    entity.insert(NotShadowReceiver);
                }
                if proxy {
                    entity.insert(NotShadowCaster);
                }
                streamed.entities.push(entity.id());
            }
        }
        if wanted & PROXY_BIT != 0
            && let Some(variant) = prototype.variants.iter().find(|v| v.modes & PROXY_BIT != 0)
        {
            for p in &variant.parts {
                let entity = commands.spawn((
                    transform.with_translation(transform.translation + push),
                    Visibility::Inherited,
                    Mesh3d(p.mesh.clone()),
                    MeshMaterial3d(p.material.clone()),
                    p.aabb,
                    RenderLayers::layer(PROXY_LAYER),
                ));
                streamed.entities.push(entity.id());
            }
        }
        if wanted & FAR_PROXY_BIT != 0
            && let Some(far) = prototype.far_proxy(settings.proxy_copy)
        {
            let material = forest
                .proxy_material
                .get_or_insert_with(|| standard.add(StandardMaterial::default()))
                .clone();
            // Its cells are 2^copy times the voxels': it is pushed that much further.
            let push = push * (1u32 << settings.proxy_copy) as f32;
            let entity = commands.spawn((
                transform.with_translation(transform.translation + push),
                Visibility::Inherited,
                Mesh3d(far.mesh.clone()),
                MeshMaterial3d(material),
                far.aabb,
                RenderLayers::layer(PROXY_LAYER),
            ));
            streamed.entities.push(entity.id());
        }
    }
}

/// Every planted plant whose prototype has bricks, drawn as bricks from where its last
/// level starts to where it would be culled or the haze hides it.
fn update_bricks(forest: &Forest, settings: Settings, bricked: bool, scene: &mut BrickScene) {
    scene.generation += 1;
    scene.enabled = bricked;
    if !bricked {
        scene.instances = Arc::default();
        return;
    }
    let last = forest.screen_heights.len() - 1;
    let forced = settings.drawn().1.is_some();
    let mut instances = Vec::new();
    for (i, planted) in forest.plants.iter().enumerate() {
        let Some(planted) = planted else { continue };
        let Some(set) = forest.prototypes[planted.prototype as usize].bricks else {
            continue;
        };
        let spot = &forest.spots[i];
        let switch = |level| settings.switch(&forest.screen_heights, planted.height, level);
        let (near, far) = if forced {
            (0.0, forest.reach)
        } else {
            // Under the level before while it fades out.
            let fade = if settings.fade { 0.9 } else { 1.0 };
            let end = if settings.cull {
                switch(last).min(forest.reach)
            } else {
                forest.reach
            };
            (switch(last - 1) * fade, end)
        };
        instances.push(BrickInstance {
            position: spot.position,
            yaw: spot.yaw,
            scale: spot.scale,
            set,
            near,
            far,
        });
    }
    scene.sets = Arc::new(forest.brick_sets.clone());
    scene.instances = Arc::new(instances);
}

/// Spawns the tiles of the far forest seen from `eye` and despawns the others; returns
/// which tiles are drawn as columns (or are too far to draw), so their plants are not.
/// A tile is drawn as columns once all its plants are in.
fn far_tiles(
    forest: &mut Forest,
    eye: Vec3,
    settings: Settings,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    standard: &mut Assets<StandardMaterial>,
) -> Vec<bool> {
    let on = forest.far > 0.0 && settings.far && settings.drawn().1.is_none();
    let material = forest
        .far_material
        .get_or_insert_with(|| {
            standard.add(StandardMaterial {
                perceptual_roughness: 1.0,
                reflectance: 0.1,
                ..default()
            })
        })
        .clone();
    let mut columns = vec![false; forest.tiles.len()];
    for t in 0..forest.tiles.len() {
        let tile = &forest.tiles[t];
        let distance = tile.distance(eye);
        columns[t] = on && distance > forest.far && tile.planted == tile.plants.len();
        let drawn = columns[t] && distance < forest.reach;
        let cell = if distance < 2.0 * forest.far {
            FAR_CELL
        } else {
            2.0 * FAR_CELL
        };
        let stale = !drawn || tile.mesh.as_ref().is_some_and(|m| m.cell != cell);
        let tile = &mut forest.tiles[t];
        if stale {
            if let Some(entity) = tile.entity.take() {
                commands.entity(entity).despawn();
            }
            // Dropped, not kept: the whole far forest's columns are hundreds of
            // megabytes, and they take milliseconds to build again.
            tile.mesh = None;
        }
        if !drawn {
            continue;
        }
        if tile.mesh.is_none() {
            let (mesh, triangles, bytes) = far_mesh(forest, &forest.tiles[t], cell);
            forest.tiles[t].mesh = Some(FarMesh {
                handle: meshes.add(mesh),
                cell,
                triangles,
                bytes,
            });
        }
        let tile = &mut forest.tiles[t];
        if tile.entity.is_none()
            && let Some(mesh) = &tile.mesh
        {
            tile.entity = Some(
                commands
                    .spawn((
                        Mesh3d(mesh.handle.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::IDENTITY,
                        NotShadowCaster,
                        FarPart,
                    ))
                    .id(),
            );
        }
    }
    columns
}

/// A copy of `material` tinted by `level`, made once.
fn tinted(
    cache: &mut HashMap<(usize, AssetId<PlantMaterial>), Handle<PlantMaterial>>,
    materials: &mut Assets<PlantMaterial>,
    level: usize,
    material: &Handle<PlantMaterial>,
) -> Handle<PlantMaterial> {
    cache
        .entry((level, material.id()))
        .or_insert_with(|| {
            let mut copy = materials.get(material).cloned().unwrap_or_default();
            let tint = level_color(level);
            copy.base.base_color = tint;
            // Enough to read through the bark and leaf colours, below what blooms.
            copy.base.emissive = tint.to_linear() * 0.6;
            materials.add(copy)
        })
        .clone()
}

// ---------------------------------------------------------------------------------------
// The far forest
// ---------------------------------------------------------------------------------------

/// Side of a tile of the far forest, metres.
const TILE: f32 = 64.0;
/// Bins of a plant's profile, metres.
const PROFILE_BIN: f32 = 1.0;
/// Columns of the far forest, metres across; twice as wide from twice the far distance.
const FAR_CELL: f32 = 2.0;
/// How far crowns reach out of their tile, metres.
const SPILL: f32 = 8.0;
/// A crown seen from far off against the colour of its needles or leaves: the shade
/// inside it and between the twigs darkens it.
const CROWN_SHADE: f32 = 0.55;
/// The side of a column against its top.
const SIDE_SHADE: f32 = 0.8;

/// A plant as the far forest draws it: the top of its last plain level over bins
/// [`PROFILE_BIN`] across around its foot, with the colour of what is highest there.
#[derive(Default)]
struct Profile {
    bins: Vec<ProfileBin>,
}

struct ProfileBin {
    /// Middle of the bin, from the foot.
    at: Vec2,
    top: f32,
    /// Linear.
    color: Vec3,
}

impl Profile {
    fn of(plant: &verdant_plants::plant::Plant) -> Profile {
        let mut tops: HashMap<IVec2, (f32, Vec3)> = HashMap::new();
        for part in &plant.parts {
            let [r, g, b] = part.material.texture.main_color();
            let color = Vec3::from_array(Color::srgb(r, g, b).to_linear().to_f32_array_no_alpha());
            for p in &part.mesh.positions {
                let bin = (Vec2::new(p[0], p[2]) / PROFILE_BIN).floor().as_ivec2();
                let top = tops.entry(bin).or_insert((f32::MIN, color));
                if p[1] > top.0 {
                    *top = (p[1], color);
                }
            }
        }
        let mut bins: Vec<(IVec2, (f32, Vec3))> = tops.into_iter().collect();
        bins.sort_by_key(|(bin, _)| (bin.y, bin.x));
        Profile {
            bins: bins
                .into_iter()
                .map(|(bin, (top, color))| ProfileBin {
                    at: (bin.as_vec2() + 0.5) * PROFILE_BIN,
                    top,
                    color,
                })
                .collect(),
        }
    }
}

/// A square of the forest [`TILE`] metres across.
#[derive(Default)]
struct FarTile {
    key: IVec2,
    /// The spots in it.
    plants: Vec<u32>,
    /// How many of them are in.
    planted: usize,
    /// The columns, once built.
    mesh: Option<FarMesh>,
    /// Drawn now.
    entity: Option<Entity>,
}

impl FarTile {
    fn key(position: Vec3) -> IVec2 {
        (position.xz() / TILE).floor().as_ivec2()
    }

    /// Distance from `eye` to the nearest point of the tile, across the ground.
    fn distance(&self, eye: Vec3) -> f32 {
        let lo = self.key.as_vec2() * TILE;
        let nearest = eye.xz().clamp(lo, lo + TILE);
        nearest.distance(eye.xz())
    }
}

/// The columns of a tile.
struct FarMesh {
    handle: Handle<Mesh>,
    /// Width of a column, metres.
    cell: f32,
    triangles: usize,
    /// Of vertices and indices.
    bytes: usize,
}

/// Marks the entity of a tile of the far forest.
#[derive(Component)]
struct FarPart;

/// The columns of a tile, `cell` metres across: every plant's profile, turned and
/// scaled as it stands, splatted onto a grid that keeps the mean top in each cell and
/// the colour of the highest.
/// A column stands from the ground to that top; its sides show where a neighbour is
/// lower.
fn far_mesh(forest: &Forest, tile: &FarTile, cell: f32) -> (Mesh, usize, usize) {
    let origin = tile.key.as_vec2() * TILE - SPILL;
    let n = ((TILE + 2.0 * SPILL) / cell).round() as usize;
    let mut tops = vec![0.0f32; n * n];
    let mut colors = vec![Vec3::ZERO; n * n];
    let mut sums = vec![0.0f32; n * n];
    let mut counts = vec![0u32; n * n];
    for &i in &tile.plants {
        let Some(planted) = &forest.plants[i as usize] else {
            continue;
        };
        let spot = &forest.spots[i as usize];
        let profile = &forest.prototypes[planted.prototype as usize].profile;
        let (sin, cos) = spot.yaw.sin_cos();
        for bin in &profile.bins {
            // As `Quat::from_rotation_y(yaw)` turns it.
            let local = bin.at * spot.scale;
            let x = spot.position.x + cos * local.x + sin * local.y;
            let z = spot.position.z - sin * local.x + cos * local.y;
            let c = ((Vec2::new(x, z) - origin) / cell).floor();
            if c.x < 0.0 || c.y < 0.0 || c.x >= n as f32 || c.y >= n as f32 {
                continue;
            }
            let k = c.y as usize * n + c.x as usize;
            let top = spot.position.y + bin.top * spot.scale;
            sums[k] += top;
            counts[k] += 1;
            if top > tops[k] {
                tops[k] = top;
                colors[k] = bin.color;
            }
        }
    }
    // The mean top, not the highest: crowns taper and stand apart, and a column as
    // tall as the highest of them walls off the haze that shows between them.
    for (top, (&sum, &count)) in tops.iter_mut().zip(sums.iter().zip(&counts)) {
        if count > 0 {
            *top = sum / count as f32;
        }
    }
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut vertex_colors: Vec<[f32; 4]> = Vec::new();
    let mut quad = |corners: [Vec3; 4], normal: Vec3, color: Vec3| {
        for c in corners {
            positions.push(c.to_array());
            normals.push(normal.to_array());
            vertex_colors.push([color.x, color.y, color.z, 1.0]);
        }
    };
    let top_at = |x: isize, z: isize| {
        if x < 0 || z < 0 || x >= n as isize || z >= n as isize {
            0.0
        } else {
            tops[z as usize * n + x as usize]
        }
    };
    for z in 0..n {
        for x in 0..n {
            let top = tops[z * n + x];
            if top <= 0.0 {
                continue;
            }
            let color = colors[z * n + x] * CROWN_SHADE;
            let (x0, z0) = (origin.x + x as f32 * cell, origin.y + z as f32 * cell);
            let (x1, z1) = (x0 + cell, z0 + cell);
            // Counter-clockwise seen from outside.
            quad(
                [
                    Vec3::new(x0, top, z0),
                    Vec3::new(x0, top, z1),
                    Vec3::new(x1, top, z1),
                    Vec3::new(x1, top, z0),
                ],
                Vec3::Y,
                color,
            );
            let side = color * SIDE_SHADE;
            let (xi, zi) = (x as isize, z as isize);
            for (dx, dz) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let low = top_at(xi + dx, zi + dz);
                if low >= top {
                    continue;
                }
                let normal = Vec3::new(dx as f32, 0.0, dz as f32);
                let corners = match (dx, dz) {
                    (1, _) => [(x1, z1), (x1, z0)],
                    (-1, _) => [(x0, z0), (x0, z1)],
                    (_, 1) => [(x0, z1), (x1, z1)],
                    _ => [(x1, z0), (x0, z0)],
                };
                let [(ax, az), (bx, bz)] = corners;
                quad(
                    [
                        Vec3::new(ax, low, az),
                        Vec3::new(bx, low, bz),
                        Vec3::new(bx, top, bz),
                        Vec3::new(ax, top, az),
                    ],
                    normal,
                    side,
                );
            }
        }
    }
    let quads = positions.len() / 4;
    let bytes = positions.len() * (12 + 12 + 16) + quads * 6 * 4;
    let indices: Vec<u32> = (0..quads as u32)
        .flat_map(|q| {
            let v = q * 4;
            [v, v + 1, v + 2, v, v + 2, v + 3]
        })
        .collect();
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vertex_colors);
    mesh.insert_indices(bevy::mesh::Indices::U32(indices));
    (mesh, quads * 2, bytes)
}

/// The tiles of `spots`, and the tile of each spot.
fn tiles(spots: &[Spot]) -> (Vec<FarTile>, Vec<u32>) {
    let mut index: HashMap<IVec2, u32> = HashMap::new();
    let mut tiles: Vec<FarTile> = Vec::new();
    let tile_of = spots
        .iter()
        .enumerate()
        .map(|(i, spot)| {
            let key = FarTile::key(spot.position);
            let t = *index.entry(key).or_insert_with(|| {
                tiles.push(FarTile { key, ..default() });
                tiles.len() as u32 - 1
            });
            tiles[t as usize].plants.push(i as u32);
            t
        })
        .collect();
    (tiles, tile_of)
}

/// Turns the sun's shadows on or off as the settings say; `stream` spawns the proxies.
fn apply_shadows(settings: Res<Settings>, mut suns: Query<&mut DirectionalLight>) {
    if !settings.is_changed() {
        return;
    }
    let on = settings.shadows != Shadows::Off;
    for mut sun in &mut suns {
        if sun.shadow_maps_enabled != on {
            sun.shadow_maps_enabled = on;
        }
    }
}

/// Tints the parts by level, or not, as the settings say. Everything else a setting
/// changes is spawned again by `stream`.
fn apply_settings(
    settings: Res<Settings>,
    mut last: Local<Option<Settings>>,
    mut forest: ResMut<Forest>,
    mut commands: Commands,
    parts: Query<(Entity, &PartOf, &MeshMaterial3d<PlantMaterial>)>,
    mut materials: ResMut<Assets<PlantMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
) {
    let before = last.replace(*settings);
    if before.is_none_or(|b| b.tint == settings.tint) {
        return;
    }
    // The columns as the level after the last.
    if let Some(mut far) = forest
        .far_material
        .as_ref()
        .and_then(|m| standard.get_mut(m))
    {
        let tint = level_color(forest.screen_heights.len());
        far.base_color = if settings.tint { tint } else { Color::WHITE };
        far.emissive = if settings.tint {
            tint.to_linear() * 0.6
        } else {
            LinearRgba::BLACK
        };
    }
    for (entity, part, current) in &parts {
        let wanted = if settings.tint {
            tinted(
                &mut forest.tinted,
                &mut materials,
                part.level,
                &part.material,
            )
        } else {
            part.material.clone()
        };
        if current.0 != wanted {
            commands.entity(entity).insert(MeshMaterial3d(wanted));
        }
    }
}

fn level_color(level: usize) -> Color {
    const COLORS: [Color; 6] = [
        Color::srgb(0.2, 0.9, 0.3),
        Color::srgb(0.2, 0.6, 1.0),
        Color::srgb(1.0, 0.85, 0.1),
        Color::srgb(1.0, 0.3, 0.2),
        Color::srgb(0.85, 0.3, 1.0),
        Color::srgb(1.0, 1.0, 1.0),
    ];
    COLORS[level.min(COLORS.len() - 1)]
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    config: Res<Config>,
    forest: Res<Forest>,
    view: Res<StartView>,
    settings: Res<Settings>,
    scene: Res<Scene>,
) {
    let extent = forest.spots.iter().fold(0.0f32, |e, s| {
        e.max(s.position.x.abs()).max(s.position.z.abs())
    });
    let mut camera = commands.spawn((
        Camera3d::default(),
        config.shadow_filter,
        Projection::Perspective(PerspectiveProjection {
            fov: FOV,
            far: 4000.0,
            ..default()
        }),
        Hdr,
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.3,
            prefilter: BloomPrefilter {
                threshold: 3.0,
                threshold_softness: 0.3,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        Transform::from_translation(view.at).looking_at(view.look_at, Vec3::Y),
    ));
    if config.fxaa {
        camera.insert(bevy::anti_alias::fxaa::Fxaa::default());
    }
    camera.insert(match config.msaa {
        1 => Msaa::Off,
        2 => Msaa::Sample2,
        _ => Msaa::Sample4,
    });
    let forward = (view.look_at - view.at).normalize();
    camera.insert(FlyCamera {
        yaw: forward.x.atan2(-forward.z),
        pitch: forward.y.asin(),
        speed: 12.0,
    });
    let taiga = *scene == Scene::Taiga;
    if taiga {
        camera.insert(DistanceFog {
            color: Color::linear_rgb(0.5, 0.56, 0.62),
            directional_light_color: Color::linear_rgba(1.0, 0.78, 0.5, 0.5),
            directional_light_exponent: 10.0,
            falloff: FogFalloff::from_visibility_colors(
                FOG_VISIBILITY,
                Color::linear_rgb(0.32, 0.44, 0.58),
                Color::linear_rgb(0.62, 0.68, 0.75),
            ),
        });
    }
    if config.headless {
        let target = images.add(Image::new_target_texture(
            config.size.x,
            config.size.y,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        camera.insert(RenderTarget::Image(target.clone().into()));
        commands.insert_resource(Target(target));
    }
    let sun = sun(*scene);
    commands.spawn((
        DirectionalLight {
            illuminance: if taiga { 12_000.0 } else { 11_000.0 },
            color: if taiga {
                Color::srgb(1.0, 0.93, 0.8)
            } else {
                Color::WHITE
            },
            shadow_maps_enabled: settings.shadows != Shadows::Off,
            ..default()
        },
        // The sun also sees the shadow proxies, which the camera does not.
        RenderLayers::from_layers(&[0, PROXY_LAYER]),
        sun,
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: SHADOW_REACH,
            first_cascade_far_bound: 15.0,
            ..default()
        }
        .build(),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.78, 0.86, 1.0),
        brightness: if taiga { 550.0 } else { 700.0 },
        ..default()
    });
    let ground = 2.0 * extent + 2000.0;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(ground, ground))),
        MeshMaterial3d(standard.add(StandardMaterial {
            base_color: if taiga {
                // Needle litter and moss.
                Color::srgb(0.2, 0.19, 0.12)
            } else {
                Color::srgb(0.3, 0.36, 0.2)
            },
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })),
    ));
    if taiga {
        let toward_sun = sun.back().as_vec3();
        sky(&mut commands, &mut meshes, &mut standard, toward_sun);
        rocks(&mut commands, &mut meshes, &mut standard, extent);
    }
}

/// The sky around the camera: pale haze at the horizon, matching the fog, blue overhead,
/// and a warm glow around the sun.
fn sky(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    standard: &mut Assets<StandardMaterial>,
    toward_sun: Vec3,
) {
    let mut mesh = Ball::new(3000.0).mesh().uv(96, 48);
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    let horizon = Vec3::new(0.62, 0.68, 0.75);
    let zenith = Vec3::new(0.2, 0.36, 0.66);
    let glow = Vec3::new(1.0, 0.82, 0.58);
    let colors: Vec<[f32; 4]> = positions
        .iter()
        .map(|&p| {
            let d = Vec3::from(p).normalize();
            let up = d.y.max(0.0);
            let mut c = horizon.lerp(zenith, up.powf(0.55));
            let sun = d.dot(toward_sun).max(0.0);
            c += glow * (0.7 * sun.powi(12) + 0.25 * sun.powi(3)) * (1.0 - 0.6 * up);
            [c.x, c.y, c.z, 1.0]
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    commands.spawn((
        SkyDome,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(standard.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
        Transform::default(),
    ));
}

/// Keeps the sky centred on the camera.
#[derive(Component)]
struct SkyDome;

/// The sun's place; its forward is the way its light goes.
fn sun(scene: Scene) -> Transform {
    if scene == Scene::Taiga {
        // Low and to the right of the view into the forest, so the trunks catch it and
        // the haze glows on that side.
        Transform::from_translation(Vec3::new(0.75, 0.42, -0.5)).looking_at(Vec3::ZERO, Vec3::Y)
    } else {
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 2.3, -0.85, 0.0))
    }
}

fn follow_sky(
    camera: Query<&Transform, (With<FlyCamera>, Without<SkyDome>)>,
    mut sky: Query<&mut Transform, With<SkyDome>>,
) {
    if let (Ok(camera), Ok(mut sky)) = (camera.single(), sky.single_mut()) {
        sky.translation = camera.translation;
    }
}

/// Boulders among the trees, and forested hills around them.
fn rocks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    standard: &mut Assets<StandardMaterial>,
    extent: f32,
) {
    let mut rng = Rng::new(0x5EED_0F0C);
    let Ok(boulder) = Ball::new(1.0).mesh().ico(2) else {
        return;
    };
    let boulder = meshes.add(boulder);
    let stone = |c: [f32; 3]| StandardMaterial {
        base_color: Color::srgb(c[0], c[1], c[2]),
        perceptual_roughness: 0.95,
        reflectance: 0.2,
        ..default()
    };
    let grey = standard.add(stone([0.36, 0.37, 0.36]));
    let pale = standard.add(stone([0.5, 0.52, 0.55]));
    for i in 0..(extent * extent / 900.0) as usize {
        let size = Vec3::new(
            rng.range(0.8, 3.0),
            rng.range(0.6, 2.2),
            rng.range(0.8, 3.0),
        );
        commands.spawn((
            Mesh3d(boulder.clone()),
            MeshMaterial3d(if i % 3 == 0 {
                pale.clone()
            } else {
                grey.clone()
            }),
            Transform::from_xyz(
                rng.range(-extent, extent),
                size.y * 0.3,
                rng.range(-extent, extent),
            )
            .with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                rng.range(0.0, 6.3),
                rng.range(-0.3, 0.3),
                rng.range(-0.3, 0.3),
            ))
            .with_scale(size),
        ));
    }
    hills(commands, meshes, standard, extent);
}

/// Hills of distant forest all around: they start low behind the last trees and rise
/// into the haze, so no bare ground shows past the forest. Dark and mottled like
/// crowns seen from far off; the fog does the rest.
fn hills(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    standard: &mut Assets<StandardMaterial>,
    extent: f32,
) {
    let (inner, outer) = (extent * 1.42 + 6.0, 2600.0);
    let (rings, around) = (90usize, 360usize);
    let mut positions = Vec::with_capacity((rings + 1) * around);
    let mut colors = Vec::with_capacity((rings + 1) * around);
    for i in 0..=rings {
        // Rings closer together near the forest, where the hills are seen closest.
        let t = i as f32 / rings as f32;
        let r = inner + (outer - inner) * t * t;
        let rise = ((r - inner) / 1600.0).clamp(0.0, 1.0);
        let rise = rise * rise * (3.0 - 2.0 * rise);
        // Within a few hundred metres the hills are the canopy itself.
        let canopy = ((r - inner) / 40.0).clamp(0.0, 1.0);
        for k in 0..around {
            let a = k as f32 / around as f32 * std::f32::consts::TAU;
            let (x, z) = (r * a.cos(), r * a.sin());
            let ridge = fbm(x / 700.0, z / 700.0);
            let crowns = fbm(x / 9.0, z / 9.0);
            let y =
                canopy * (14.0 + 12.0 * crowns * crowns) + rise * (20.0 + 220.0 * ridge * ridge);
            positions.push([x, y, z]);
            let c = Vec3::new(0.03, 0.06, 0.045) * (0.4 + 1.2 * crowns);
            colors.push([c.x, c.y, c.z, 1.0]);
        }
    }
    let mut indices = Vec::with_capacity(rings * around * 6);
    for i in 0..rings as u32 {
        for k in 0..around as u32 {
            let n = around as u32;
            let (a, b) = (i * n + k, i * n + (k + 1) % n);
            let (c, d) = (a + n, b + n);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(bevy::mesh::Indices::U32(indices));
    mesh.compute_smooth_normals();
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(standard.add(StandardMaterial {
            perceptual_roughness: 1.0,
            reflectance: 0.05,
            cull_mode: None,
            ..default()
        })),
        NotShadowCaster,
    ));
}

/// Smooth value noise in 0..1, four octaves.
fn fbm(x: f32, y: f32) -> f32 {
    fn hash(i: i32, j: i32) -> f32 {
        let mut h = (i as u32).wrapping_mul(0x8DA6_B343) ^ (j as u32).wrapping_mul(0xD816_3841);
        h ^= h >> 13;
        h = h.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 16;
        h as f32 / u32::MAX as f32
    }
    fn noise(x: f32, y: f32) -> f32 {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let top = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * sx;
        let bottom = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * sx;
        top + (bottom - top) * sy
    }
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for _ in 0..4 {
        sum += amp * noise(x * freq, y * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

#[derive(Resource)]
struct StartView {
    at: Vec3,
    look_at: Vec3,
}

/// Who casts the sun's shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shadows {
    Off,
    /// Every level drawn, as drawn.
    All,
    /// A stand-in for every plant within [`SHADOW_REACH`]: its voxel level (its last
    /// level when it has none), on [`PROXY_LAYER`], which only the sun sees. The levels
    /// drawn cast nothing.
    Proxy,
}

impl Shadows {
    fn next(self) -> Shadows {
        match self {
            Shadows::Off => Shadows::All,
            Shadows::All => Shadows::Proxy,
            Shadows::Proxy => Shadows::Off,
        }
    }
}

/// The render layer of the shadow proxies: the sun's, not the camera's.
const PROXY_LAYER: usize = 1;
/// The variants grown as shadow proxies carry this bit beside their [`Mode::bit`]s, and
/// a plant's [`Streamed::levels`] carries it while its proxy is spawned.
const PROXY_BIT: u8 = 1 << 7;
/// How far the sun's shadows reach: the last cascade's far bound.
const SHADOW_REACH: f32 = 250.0;
/// Metres a proxy is moved along the sun's rays. Seen from the sun its shadow falls
/// where it did, but the sunlit needles at the crown's edge come out in front of the
/// cubes instead of inside them.
const PROXY_PUSH: f32 = 1.0;
/// The bit of a plant's [`Streamed::levels`] while its far proxy is spawned.
const FAR_PROXY_BIT: u8 = 1 << 6;
/// Metres past which a plant casts with its far proxy.
const PROXY_FAR: f32 = 60.0;
/// Coarser copies of the bricks grown as far proxies.
const FAR_PROXY_COPIES: usize = 2;

/// Copy `copy` of `bricks` as cubes: a quad wherever a filled cell meets an empty one,
/// in the plant's own space. No wind: far shadows stand still.
fn brick_cubes(bricks: &Bricks, copy: usize) -> BuiltProxy {
    let level = &bricks.levels[copy];
    let cell = bricks.cell * (1u32 << copy) as f32;
    let mut filled = std::collections::HashSet::new();
    for brick in &level.bricks {
        for bit in 0..64i32 {
            if brick.mask & 1u64 << bit != 0 {
                let local = IVec3::new(bit % 4, bit / 4 % 4, bit / 16);
                filled.insert(brick.at * 4 + local);
            }
        }
    }
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &c in &filled {
        for axis in 0..3 {
            for side in [-1, 1] {
                let mut step = IVec3::ZERO;
                step[axis] = side;
                if filled.contains(&(c + step)) {
                    continue;
                }
                let normal = step.as_vec3();
                // The face's corners, wound to face out.
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let base = c.as_vec3() + Vec3::splat(0.5) + normal * 0.5;
                let (mut du, mut dv) = (Vec3::ZERO, Vec3::ZERO);
                du[u] = 0.5;
                dv[v] = 0.5;
                if side < 0 {
                    std::mem::swap(&mut du, &mut dv);
                }
                let first = positions.len() as u32;
                for corner in [-du - dv, du - dv, du + dv, -du + dv] {
                    let p = bricks.origin + (base + corner) * cell;
                    lo = lo.min(p);
                    hi = hi.max(p);
                    positions.push(p.to_array());
                    normals.push(normal.to_array());
                }
                indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            }
        }
    }
    let triangles = indices.len() / 3;
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(bevy::mesh::Indices::U32(indices));
    BuiltProxy {
        mesh,
        aabb: if triangles == 0 {
            Aabb::from_min_max(Vec3::ZERO, Vec3::ZERO)
        } else {
            Aabb::from_min_max(lo, hi)
        },
        triangles,
    }
}

/// The image the camera draws into when there is no window.
#[derive(Resource)]
struct Target(Handle<Image>);

// ---------------------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------------------

fn fly(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut camera: Single<(&mut Transform, &mut FlyCamera)>,
    script: Res<Script>,
) {
    if script.drives_camera() {
        return;
    }
    let (transform, fly) = &mut *camera;
    if buttons.pressed(MouseButton::Right) {
        fly.yaw += motion.delta.x * 0.003;
        fly.pitch = (fly.pitch - motion.delta.y * 0.003).clamp(-1.5, 1.5);
    }
    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    fly.speed = (fly.speed * 1.15f32.powf(lines)).clamp(1.0, 400.0);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, -fly.yaw, fly.pitch, 0.0);
    let mut go = Vec3::ZERO;
    let (f, r) = (transform.forward(), transform.right());
    for (key, dir) in [
        (KeyCode::KeyW, *f),
        (KeyCode::KeyS, -*f),
        (KeyCode::KeyD, *r),
        (KeyCode::KeyA, -*r),
        (KeyCode::KeyE, Vec3::Y),
        (KeyCode::KeyQ, -Vec3::Y),
    ] {
        if keys.pressed(key) {
            go += dir;
        }
    }
    let boost = if keys.pressed(KeyCode::ShiftLeft) {
        4.0
    } else {
        1.0
    };
    transform.translation += go.normalize_or_zero() * fly.speed * boost * time.delta_secs();
    transform.translation.y = transform.translation.y.max(0.3);
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>, config: Res<Config>) {
    let mut next = *settings;
    if keys.just_pressed(KeyCode::Tab) {
        next.mode = next.mode.next();
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    for (level, key) in digits.iter().enumerate().take(config.lods) {
        if keys.just_pressed(*key) {
            next.level = Some(level);
        }
    }
    if keys.just_pressed(KeyCode::Digit0) {
        next.level = None;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        next.tint = !next.tint;
    }
    if keys.just_pressed(KeyCode::KeyK) {
        next.cull = !next.cull;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        next.far = !next.far;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        next.bricks = !next.bricks;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        next.shadows = next.shadows.next();
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        next.bias = (next.bias / 1.25).max(0.05);
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        next.bias = (next.bias * 1.25).min(20.0);
    }
    next.hold_full = keys.pressed(KeyCode::Space);
    settings.set_if_neq(next);
}

// ---------------------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------------------

#[derive(Resource, Default)]
struct Stats {
    /// Recent frame times, seconds.
    frames: std::collections::VecDeque<f32>,
    /// Plants in view at each level, and culled ones.
    per_level: Vec<usize>,
    /// Their triangles.
    level_triangles: Vec<usize>,
    /// Plants in view drawn by the far forest's columns, and the columns' triangles.
    far: usize,
    far_triangles: usize,
    culled: usize,
    in_view: usize,
    triangles: usize,
    /// Triangles the plants in view would have at full detail.
    full_triangles: usize,
    /// Shadow proxies spawned, in view or not, and their triangles.
    proxies: usize,
    proxy_triangles: usize,
}

impl Stats {
    fn percentile(&self, p: f32) -> f32 {
        let mut sorted: Vec<f32> = self.frames.iter().copied().collect();
        if sorted.is_empty() {
            return 0.0;
        }
        sorted.sort_by(f32::total_cmp);
        sorted[((sorted.len() - 1) as f32 * p).round() as usize]
    }

    fn mean(&self) -> f32 {
        self.frames.iter().sum::<f32>() / self.frames.len().max(1) as f32
    }
}

fn tally(
    time: Res<Time<Real>>,
    mut stats: ResMut<Stats>,
    forest: Res<Forest>,
    settings: Res<Settings>,
    bricks: Res<BrickScene>,
    camera: Single<(&GlobalTransform, &Frustum), With<Camera3d>>,
    mut frame: Local<u32>,
) {
    if stats.frames.len() >= 240 {
        stats.frames.pop_front();
    }
    stats.frames.push_back(time.delta_secs());
    // Counting every plant in view takes a few milliseconds with half a million of
    // them: the counts are for reading, and every eighth frame is often enough.
    *frame += 1;
    if *frame % 8 != 1 {
        return;
    }
    let (eye, frustum) = *camera;
    let eye = eye.translation();
    let mode = if settings.drawn().1 == Some(0) && settings.drawn().0 == Mode::Plain.bit() {
        Mode::Plain
    } else {
        settings.mode
    };
    let mut per_level = vec![0; forest.screen_heights.len()];
    let mut level_triangles = vec![0; forest.screen_heights.len()];
    let (mut culled, mut in_view, mut triangles, mut full, mut far) = (0, 0, 0, 0, 0);
    let (mut proxies, mut proxy_triangles) = (0, 0);
    for (planted, streamed) in forest.plants.iter().zip(&forest.streamed) {
        let Some(planted) = planted else { continue };
        let prototype = &forest.prototypes[planted.prototype as usize];
        if streamed.levels & PROXY_BIT != 0 {
            proxies += 1;
            proxy_triangles += prototype.proxy_triangles();
        } else if streamed.levels & FAR_PROXY_BIT != 0
            && let Some(far) = prototype.far_proxy(settings.proxy_copy)
        {
            proxies += 1;
            proxy_triangles += far.triangles;
        }
    }
    for tile in &forest.tiles {
        if let (Some(_), Some(mesh)) = (tile.entity, &tile.mesh) {
            let center = (tile.key.as_vec2() + 0.5) * TILE;
            let sphere = Sphere {
                center: Vec3::new(center.x, 15.0, center.y).into(),
                radius: (TILE * 0.5 + SPILL) * std::f32::consts::SQRT_2 + 15.0,
            };
            if frustum.intersects_sphere(&sphere, false) {
                triangles += mesh.triangles;
            }
        }
    }
    for plant in forest.plants.iter().flatten() {
        let center = plant.position + Vec3::Y * plant.height * 0.5;
        let sphere = Sphere {
            center: center.into(),
            radius: plant.height.max(plant.radius) * 0.6,
        };
        if !frustum.intersects_sphere(&sphere, false) {
            continue;
        }
        in_view += 1;
        let prototype = &forest.prototypes[plant.prototype as usize];
        full += prototype.triangles(0, Mode::Plain);
        let distance = plant.position.distance(eye);
        if forest.tiles[plant.tile as usize].entity.is_some() {
            far += 1;
            continue;
        }
        let level = if distance > forest.reach {
            None
        } else {
            settings.level_at(&forest.screen_heights, plant.height, distance)
        };
        match level {
            Some(level) if settings.only.is_some_and(|only| only as usize != level) => {}
            Some(level) => {
                per_level[level] += 1;
                // Bricks are drawn without triangles.
                let bricked = bricks.enabled
                    && prototype.bricks.is_some()
                    && level + 1 == forest.screen_heights.len();
                if !bricked {
                    level_triangles[level] += prototype.triangles(level, mode);
                }
            }
            None => culled += 1,
        }
    }
    stats.far_triangles = triangles;
    stats.triangles = triangles + level_triangles.iter().sum::<usize>();
    stats.per_level = per_level;
    stats.level_triangles = level_triangles;
    stats.far = far;
    stats.culled = culled;
    stats.in_view = in_view;
    stats.full_triangles = full;
    stats.proxies = proxies;
    stats.proxy_triangles = proxy_triangles;
}

fn ui(
    mut contexts: EguiContexts,
    mut settings: ResMut<Settings>,
    stats: Res<Stats>,
    forest: Res<Forest>,
    config: Res<Config>,
    materials: Res<Assets<PlantMaterial>>,
    meshes: Query<(), With<Mesh3d>>,
    wind: Option<ResMut<Wind>>,
    script: Res<Script>,
) -> Result {
    if script.drives_camera() {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let mut next = *settings;
    egui::Window::new("Forest")
        .default_pos([12.0, 12.0])
        .resizable(false)
        .show(ctx, |ui| {
            let n = forest.plants.len();
            match forest.grown_in {
                Some(s) => ui.label(format!(
                    "{n} plants ({} grown) in {s:.1} s ({:.2} s of work each)",
                    forest.copies.len(),
                    forest.work / forest.copies.len() as f32
                )),
                None => ui.label(format!(
                    "growing {} / {n} … {:.0} s",
                    forest.planted,
                    forest.started.elapsed().as_secs_f32()
                )),
            };
            ui.separator();
            ui.label(format!(
                "{:.1} fps   mean {:.2} ms   p50 {:.2}   p95 {:.2}   p99 {:.2}",
                1.0 / stats.mean().max(1e-6),
                stats.mean() * 1e3,
                stats.percentile(0.5) * 1e3,
                stats.percentile(0.95) * 1e3,
                stats.percentile(0.99) * 1e3,
            ));
            ui.label(format!(
                "in view: {} plants, {:.2} M triangles ({:.2} M at full detail, {:.0}%)",
                stats.in_view,
                stats.triangles as f64 / 1e6,
                stats.full_triangles as f64 / 1e6,
                100.0 * stats.triangles as f64 / stats.full_triangles.max(1) as f64,
            ));
            let levels: Vec<String> = stats
                .per_level
                .iter()
                .enumerate()
                .map(|(l, c)| format!("L{l} {c}"))
                .collect();
            ui.label(format!(
                "{}   columns {}   culled {}",
                levels.join("   "),
                stats.far,
                stats.culled
            ));
            ui.label(format!(
                "{} mesh entities, {} plant materials, meshes {:.0} MB, textures {:.0} MB",
                meshes.iter().count(),
                materials.len(),
                forest.mesh_bytes as f64 / 1e6,
                forest.texture_bytes as f64 / 1e6,
            ));
            ui.separator();
            ui.horizontal(|ui| {
                for mode in Mode::ALL {
                    ui.selectable_value(&mut next.mode, mode, mode.label());
                }
            });
            ui.horizontal(|ui| {
                ui.label("level");
                ui.selectable_value(&mut next.level, None, "auto");
                for l in 0..config.lods {
                    ui.selectable_value(&mut next.level, Some(l), format!("{l}"));
                }
            });
            ui.add(
                egui::Slider::new(&mut next.bias, 0.1..=8.0)
                    .logarithmic(true)
                    .text("distance bias"),
            );
            ui.horizontal(|ui| {
                ui.checkbox(&mut next.fade, "crossfade");
                ui.checkbox(&mut next.cull, "cull far");
                ui.checkbox(&mut next.tint, "tint by level");
                if forest.far > 0.0 {
                    ui.checkbox(&mut next.far, format!("columns past {:.0} m", forest.far));
                }
            });
            ui.checkbox(&mut next.bricks, "voxels as bricks (no triangles)");
            ui.horizontal(|ui| {
                ui.label("shadows");
                ui.selectable_value(&mut next.shadows, Shadows::Off, "off");
                ui.selectable_value(&mut next.shadows, Shadows::All, "every level");
                ui.selectable_value(&mut next.shadows, Shadows::Proxy, "proxy");
                if stats.proxies > 0 {
                    ui.label(format!(
                        "{} proxies, {:.2} M triangles",
                        stats.proxies,
                        stats.proxy_triangles as f64 / 1e6
                    ));
                }
            });
            if let Some(mut wind) = wind {
                let mut strength = wind.strength;
                ui.add(egui::Slider::new(&mut strength, 0.0..=3.0).text("wind"));
                if strength != wind.strength {
                    wind.strength = strength;
                }
            }
            ui.separator();
            ui.small(
                "right drag look · WASD QE move · Shift fast · wheel speed\n\
                 Tab mode · 1-6 level · 0 auto · T tint · Space full · K cull · F far\n\
                 B bricks · H shadows · [ ] bias",
            );
        });
    next.hold_full = settings.hold_full;
    settings.set_if_neq(next);
    Ok(())
}

// ---------------------------------------------------------------------------------------
// Pictures and profiling
// ---------------------------------------------------------------------------------------

/// What a run does by itself once the forest is in.
#[derive(Resource, Default)]
struct Script {
    task: Task,
    /// Frame on which the current step began.
    step_from: Option<u32>,
    step: usize,
    pictures: Vec<(String, u32, u32, Vec<u8>)>,
    waiting: bool,
    samples: Vec<f32>,
    triangles: Vec<usize>,
    /// Plants and triangles at each level, then in the columns, then the shadow proxies,
    /// summed over the flight.
    levels: Vec<[usize; 2]>,
    rows: Vec<String>,
    flight: Option<(Vec3, Vec3)>,
    seconds: f32,
    modes: Vec<Mode>,
    flown: f32,
    /// Every frame of every flight, for `--frame-log`.
    log: Option<(PathBuf, String)>,
}

#[derive(Default, Clone)]
enum Task {
    #[default]
    None,
    Screenshot(PathBuf),
    Compare(PathBuf),
    Profile,
}

impl Script {
    fn drives_camera(&self) -> bool {
        matches!(self.task, Task::Profile)
    }
}

/// The steps of a comparison: a mode, whether tinted, and the picture's name.
const COMPARE: [(Mode, bool, &str); 5] = [
    (Mode::Full, false, "full"),
    (Mode::Plain, false, "plain"),
    (Mode::Cards, false, "cards"),
    (Mode::Voxels, false, "voxels"),
    (Mode::Voxels, true, "tint"),
];

fn run_script(
    mut commands: Commands,
    mut script: ResMut<Script>,
    mut settings: ResMut<Settings>,
    forest: Res<Forest>,
    config: Res<Config>,
    frames: Res<bevy::diagnostic::FrameCount>,
    time: Res<Time<Real>>,
    target: Option<Res<Target>>,
    stats: Res<Stats>,
    parts: Query<(), Or<(With<PartOf>, With<FarPart>)>>,
    mut camera: Single<&mut Transform, With<FlyCamera>>,
) {
    if matches!(script.task, Task::None) || forest.grown_in.is_none() || script.waiting {
        return;
    }
    // Let the last plants' textures and pipelines come in.
    if frames.0 < forest.last_frame + config.frames {
        return;
    }
    let task = script.task.clone();
    let from = *script.step_from.get_or_insert(frames.0);
    let since = frames.0 - from;
    match task {
        Task::None => {}
        Task::Screenshot(path) => {
            if script.pictures.is_empty() {
                capture(&mut commands, &mut script, target.as_deref(), "shot".into());
            } else {
                let (_, w, h, data) = &script.pictures[0];
                save(&path, *w, *h, data);
                std::process::exit(0);
            }
        }
        Task::Compare(dir) => {
            if script.step == COMPARE.len() {
                compare(&dir, &script.pictures);
                std::process::exit(0);
            }
            let (mode, tint, name) = COMPARE[script.step];
            settings.set_if_neq(Settings {
                mode,
                tint,
                ..*settings
            });
            // Tinted copies are new materials: give them time.
            if since == 30 {
                capture(&mut commands, &mut script, target.as_deref(), name.into());
                script.step += 1;
                script.step_from = None;
            }
        }
        Task::Profile => {
            if script.step == script.modes.len() {
                println!("{}", script.rows.join("\n"));
                if let Some((path, lines)) = &script.log
                    && let Err(e) = std::fs::write(path, lines)
                {
                    error!("{}: {e}", path.display());
                }
                std::process::exit(0);
            }
            let mode = script.modes[script.step];
            settings.set_if_neq(Settings { mode, ..*settings });
            let (start, end) = script.flight.unwrap();
            let warm = 30;
            if since < warm {
                script.flown = 0.0;
                camera.translation = start;
                camera.look_at(
                    start + (end - start).with_y(0.0) + Vec3::NEG_Y * 20.0,
                    Vec3::Y,
                );
                script.samples.clear();
                script.triangles.clear();
                script.levels.clear();
                return;
            }
            script.flown += time.delta_secs();
            let t = (script.flown / script.seconds).min(1.0);
            let at = start.lerp(end, t);
            camera.translation = at;
            camera.look_at(at + (end - start).with_y(0.0) + Vec3::NEG_Y * 20.0, Vec3::Y);
            script.samples.push(time.delta_secs());
            script.triangles.push(stats.triangles);
            let (step, flown) = (script.step, script.flown);
            if let Some((_, lines)) = &mut script.log {
                use std::fmt::Write;
                let clock = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64());
                let _ = writeln!(
                    lines,
                    "{step},{flown:.4},{clock:.3},{:.3},{}",
                    time.delta_secs() * 1e3,
                    stats.triangles
                );
            }
            let now = stats
                .per_level
                .iter()
                .zip(&stats.level_triangles)
                .map(|(&p, &t)| [p, t])
                .chain([
                    [stats.far, stats.far_triangles],
                    [stats.proxies, stats.proxy_triangles],
                ]);
            script.levels.resize(stats.per_level.len() + 2, [0, 0]);
            for (sum, [p, t]) in script.levels.iter_mut().zip(now) {
                sum[0] += p;
                sum[1] += t;
            }
            if t >= 1.0 {
                let mut s = script.samples.clone();
                s.sort_by(f32::total_cmp);
                let p = |q: f32| s[((s.len() - 1) as f32 * q).round() as usize] * 1e3;
                let mean = s.iter().sum::<f32>() / s.len() as f32;
                let tris = script.triangles.iter().sum::<usize>() as f64
                    / script.triangles.len().max(1) as f64;
                if script.rows.is_empty() {
                    script.rows.push(format!(
                        "{:8} {:>7} {:>8} {:>8} {:>8} {:>8} {:>12} {:>8} {:>8} {:>8}",
                        "mode",
                        "frames",
                        "fps",
                        "p50 ms",
                        "p95 ms",
                        "p99 ms",
                        "M tris/view",
                        "k meshes",
                        "far MB",
                        "p5 ms"
                    ));
                }
                let row = format!(
                    "{:8} {:>7} {:>8.1} {:>8.2} {:>8.2} {:>8.2} {:>12.2} {:>8.1} {:>8.0} {:>8.2}",
                    mode.label(),
                    s.len(),
                    1.0 / mean,
                    p(0.5),
                    p(0.95),
                    p(0.99),
                    tris / 1e6,
                    // Mesh entities in the world at the end of the flight.
                    parts.iter().count() as f64 / 1e3,
                    // The far forest's columns at the end of the flight.
                    forest
                        .tiles
                        .iter()
                        .filter_map(|t| t.mesh.as_ref())
                        .map(|m| m.bytes)
                        .sum::<usize>() as f64
                        / 1e6,
                    // The frames nothing else on the machine got in the way of.
                    p(0.05)
                );
                info!("{row}");
                script.rows.push(row);
                // Where the triangles go, on average over the flight.
                let frames = s.len().max(1) as f64;
                let columns = script.levels.len().saturating_sub(2);
                let levels: Vec<String> = script
                    .levels
                    .iter()
                    .enumerate()
                    .filter(|&(l, [p, _])| l <= columns || *p > 0)
                    .map(|(l, [p, t])| {
                        let name = if l == columns {
                            "columns".to_string()
                        } else if l > columns {
                            "shadow proxies".to_string()
                        } else {
                            format!("L{l}")
                        };
                        format!(
                            "{name} {:.0}k/{:.1}M",
                            *p as f64 / frames / 1e3,
                            *t as f64 / frames / 1e6
                        )
                    })
                    .collect();
                script
                    .rows
                    .push(format!("{:8} plants/tris: {}", "", levels.join("  ")));
                script.step += 1;
                script.step_from = None;
            }
        }
    }
}

/// Holds a frame back until the GPU has drawn the one before it. A window's swapchain
/// does this; without one nothing does, and a forest the GPU draws slower than the CPU
/// sends it queues frames up to Metal's limit of 4096 command buffers: two gigabytes of
/// them, and frame times that say what the CPU took instead of what the frame took.
fn wait_for_gpu(device: Res<RenderDevice>) {
    let _ = device.poll(PollType::wait_indefinitely());
}

fn capture(commands: &mut Commands, script: &mut Script, target: Option<&Target>, name: String) {
    let Some(target) = target else {
        error!("pictures need --headless");
        std::process::exit(1);
    };
    script.waiting = true;
    commands.spawn(Screenshot::image(target.0.clone())).observe(
        move |captured: On<ScreenshotCaptured>, mut script: ResMut<Script>| {
            let image = &captured.image;
            let (w, h) = (image.width(), image.height());
            let data = image.data.clone().unwrap_or_default();
            script.pictures.push((name.clone(), w, h, data));
            script.waiting = false;
        },
    );
}

fn save(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(dir);
    }
    match image::RgbaImage::from_raw(w, h, rgba.to_vec()) {
        Some(mut picture) => {
            // The target's alpha is not coverage.
            picture.pixels_mut().for_each(|p| p.0[3] = 255);
            if let Err(error) = picture.save(path) {
                error!("can't save {}: {error}", path.display());
                std::process::exit(1);
            }
            println!("saved {}", path.display());
        }
        None => {
            error!("picture of the wrong size");
            std::process::exit(1);
        }
    }
}

/// Side of the squares pictures are compared in: a level is meant to look the same
/// from where it is shown, not to have its leaves in the same pixels.
const BLOCK: usize = 8;

/// The mean colour of each `BLOCK` square of a picture.
fn blocks(w: usize, h: usize, rgba: &[u8]) -> Vec<[f32; 3]> {
    let (bw, bh) = (w / BLOCK, h / BLOCK);
    let mut out = vec![[0.0f32; 3]; bw * bh];
    for y in 0..bh * BLOCK {
        for x in 0..bw * BLOCK {
            let p = &rgba[(y * w + x) * 4..];
            let b = &mut out[(y / BLOCK) * bw + x / BLOCK];
            for c in 0..3 {
                b[c] += p[c] as f32 / (BLOCK * BLOCK) as f32;
            }
        }
    }
    out
}

/// Saves the pictures and a difference picture of each against the first, and prints
/// how far each is off: in overall brightness, and in the mean colour of small squares.
fn compare(dir: &std::path::Path, pictures: &[(String, u32, u32, Vec<u8>)]) {
    let _ = std::fs::create_dir_all(dir);
    let Some((_, w, h, reference)) = pictures.first() else {
        return;
    };
    let (w, h) = (*w as usize, *h as usize);
    let luma = |p: &[f32; 3]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let base = blocks(w, h, reference);
    let base_luma = base.iter().map(luma).sum::<f32>() / base.len() as f32;
    let mut table = vec![format!(
        "{:8} {:>10} {:>12} {:>16} {:>16}",
        "picture", "mean luma", "vs full", "8px |diff| mean", "8px over 16"
    )];
    for (name, pw, ph, data) in pictures {
        save(&dir.join(format!("{name}.png")), *pw, *ph, data);
        if name == "full" || name == "tint" || (*pw as usize, *ph as usize) != (w, h) {
            continue;
        }
        let ours = blocks(w, h, data);
        let diffs: Vec<f32> = ours
            .iter()
            .zip(&base)
            .map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>() / 3.0)
            .collect();
        let bw = w / BLOCK;
        let mut heat = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let d = diffs
                    .get((y / BLOCK) * bw + x / BLOCK)
                    .copied()
                    .unwrap_or(0.0);
                let v = (d * 6.0).min(255.0) as u8;
                heat[(y * w + x) * 4..][..4].copy_from_slice(&[v, v / 3, 0, 255]);
            }
        }
        save(
            &dir.join(format!("{name}-diff.png")),
            w as u32,
            h as u32,
            &heat,
        );
        let mean_luma = ours.iter().map(luma).sum::<f32>() / ours.len() as f32;
        table.push(format!(
            "{name:8} {mean_luma:>10.2} {:>+11.2}% {:>16.2} {:>15.2}%",
            100.0 * (mean_luma / base_luma - 1.0),
            diffs.iter().sum::<f32>() / diffs.len() as f32,
            100.0 * diffs.iter().filter(|&&d| d > 16.0).count() as f32 / diffs.len() as f32,
        ));
    }
    println!("{}", table.join("\n"));
}

// ---------------------------------------------------------------------------------------

/// The crate's shaders, wherever the example is started from, or those in `folder`.
fn assets(folder: Option<&str>) -> AssetPlugin {
    AssetPlugin {
        file_path: folder
            .unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))
            .into(),
        ..default()
    }
}

fn main() -> ExitCode {
    let args = match Args::parse() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let spots = spots(&args);
    let extent = spots.iter().fold(0.0f32, |e, s| {
        e.max(s.position.x.abs()).max(s.position.z.abs())
    });
    // At the edge of the forest, low enough for the first trees to be at full detail and
    // the far side at the last level.
    let (at, look_at) = match args.scene {
        Scene::Clearing => (
            Vec3::new(0.0, 7.0, extent + 6.0),
            Vec3::new(0.0, 1.0, extent - 80.0),
        ),
        // Up among the treetops at the edge, looking across the canopy.
        Scene::Taiga => (
            Vec3::new(0.0, 36.0, extent + 10.0),
            Vec3::new(-25.0, 22.0, extent - 120.0),
        ),
    };
    let at = args.at.unwrap_or(at);
    let look_at = args.look_at.unwrap_or(look_at);
    let screen_heights: Vec<f32> = Lod::levels(args.lods)
        .iter()
        .map(|l| l.screen_height)
        .collect();

    let mut app = App::new();
    if args.headless {
        app.add_plugins(
            DefaultPlugins
                .set(assets(args.assets.as_deref()))
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: bevy::window::ExitCondition::DontExit,
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>(),
        )
        .add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(if args.profile {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(1.0 / 60.0)
        }));
    } else {
        app.add_plugins(
            DefaultPlugins
                .set(assets(args.assets.as_deref()))
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Verdant forest".into(),
                        resolution: (1600, 900).into(),
                        present_mode: if args.profile {
                            PresentMode::AutoNoVsync
                        } else {
                            PresentMode::AutoVsync
                        },
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .add_systems(EguiPrimaryContextPass, ui)
        .add_systems(
            Update,
            (
                fly.run_if(not(egui_wants_any_pointer_input)),
                keys.run_if(not(egui_wants_any_keyboard_input)),
            )
                .before(apply_settings),
        );
    }
    if args.headless {
        app.sub_app_mut(RenderApp).add_systems(
            Render,
            wait_for_gpu
                .after(RenderSystems::Prepare)
                .before(RenderSystems::Render),
        );
    }
    if args.still {
        // The material alone: nothing writes the wind into every material each frame.
        app.add_plugins(MaterialPlugin::<PlantMaterial>::default());
    } else {
        app.add_plugins(WindPlugin).insert_resource(Wind {
            // Pictures are compared at one moment of the wind.
            moment: args.headless.then_some(2.0),
            ..default()
        });
    }
    app.add_plugins(BrickPlugin).insert_resource(BrickScene {
        detail: args.brick_detail,
        ..default()
    });
    let task = if let Some(path) = args.compare.clone() {
        Task::Compare(path)
    } else if let Some(path) = args.screenshot.clone() {
        Task::Screenshot(path)
    } else if args.profile {
        Task::Profile
    } else {
        Task::None
    };
    let count = spots.len();
    let (far_tiles, tile_of) = tiles(&spots);
    let proxies = if args.shadows == Shadows::Proxy {
        PROXY_BIT
    } else {
        0
    };
    let mut copies: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, spot) in spots.iter().enumerate() {
        copies.entry(spot.source).or_default().push(i);
    }
    app.insert_resource(ClearColor(match args.scene {
        Scene::Clearing => Color::srgb(0.6, 0.74, 0.9),
        Scene::Taiga => Color::linear_rgb(0.62, 0.68, 0.75),
    }))
    .insert_resource(args.scene)
    .add_systems(PostUpdate, follow_sky.before(TransformSystems::Propagate))
    .insert_resource(Config {
        lods: args.lods,
        texture_size: args.texture_size,
        atlas_size: args.atlas_size,
        // A profile flies its modes and a picture is of one; a window can turn to any
        // of them, and a comparison shows them all. The levels of a mode nobody will
        // see are a fifth of a gigabyte of meshes in the taiga.
        modes: if args.compare.is_some() {
            u8::MAX
        } else if args.screenshot.is_some() {
            args.mode.bit() | proxies
        } else if args.profile && args.headless {
            args.modes.iter().fold(proxies, |bits, m| bits | m.bit())
        } else {
            u8::MAX
        },
        threads: args.threads,
        size: args.size,
        headless: args.headless,
        frames: args.frames,
        msaa: args.msaa,
        shadow_filter: args.shadow_filter,
        coverage: args.coverage,
        fxaa: args.fxaa,
    })
    .insert_resource(Forest {
        spots: Arc::new(spots),
        copies,
        prototypes: Vec::new(),
        streamed: (0..count).map(|_| Streamed::default()).collect(),
        plants: (0..count).map(|_| None).collect(),
        planted: 0,
        started: Instant::now(),
        grown_in: None,
        work: 0.0,
        mesh_bytes: 0,
        texture_bytes: 0,
        last_frame: 0,
        screen_heights,
        tinted: HashMap::new(),
        reach: match args.scene {
            Scene::Clearing => f32::INFINITY,
            Scene::Taiga => FOG_VISIBILITY * FOG_REACH,
        },
        far: args.far.unwrap_or(match args.scene {
            Scene::Clearing => 0.0,
            Scene::Taiga => FAR,
        }),
        tiles: far_tiles,
        tile_of,
        far_material: None,
        brick_sets: Vec::new(),
        proxy_material: None,
    })
    .insert_resource(Settings {
        mode: args.mode,
        level: args.level,
        bias: args.bias,
        fade: args.fade,
        cull: args.cull,
        tint: false,
        far: true,
        bricks: args.bricks,
        only: args.only,
        hold_full: false,
        shadows: args.shadows,
        proxy_push: args.proxy_push,
        proxy_far: args.proxy_far,
        proxy_copy: args.proxy_copy,
    })
    .insert_resource(StartView { at, look_at })
    .insert_resource(Script {
        task,
        // Into the forest from its edge, at most 600 m: a big forest is flown at the
        // same speed as a small one, not across in the same time.
        flight: Some((
            Vec3::new(0.0, 14.0, extent + 30.0),
            Vec3::new(0.0, 14.0, (-extent * 0.5).max(extent + 30.0 - 600.0)),
        )),
        seconds: args.seconds,
        modes: args.modes.clone(),
        log: args.frame_log.clone().map(|path| (path, String::new())),
        ..default()
    })
    .init_resource::<Stats>()
    .add_systems(Startup, (setup, start_growing))
    .add_systems(
        Update,
        (
            plant,
            apply_settings,
            apply_shadows,
            stream,
            tally,
            run_script,
        )
            .chain(),
    )
    .run();
    ExitCode::SUCCESS
}
