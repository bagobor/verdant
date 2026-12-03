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
        visibility::VisibilityRange,
    },
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    light::{CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver},
    pbr::{DistanceFog, FogFalloff},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    shape::Sphere as Ball,
    window::PresentMode,
};
use bevy_egui::{
    EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui,
    input::{egui_wants_any_keyboard_input, egui_wants_any_pointer_input},
};
use verdant::{
    plant::{ConiferParams, Lod, PlantKind, PlantParams, PlantSpec, generate},
    render,
    rng::Rng,
    texture::{self, TextureSpec},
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
  --atlas-size N       card atlases (default 256)
  --bias F             multiplies every switch distance (default 1)
  --no-fade            switch levels at once instead of crossfading
  --no-cull            keep the last level at any distance
  --no-shadows         no sun shadows
  --still              no wind: no material changes every frame
  --threads N          generation threads (default: all cores but one)
  --size WxH           off-screen picture size (default 1920x1080)
  --frames N           frames to wait after the last plant (default 90)
  --screenshot PATH    render off screen once everything is in, save, quit
  --compare DIR        render full, plain, cards, voxels and the level tint off
                       screen from the same place, save them and their
                       difference from full, print how far each is off, quit
  --profile            fly the same path once per way of drawing, print frame
                       times and triangles, quit (add --headless for no window)
  --seconds S          length of each profiling flight (default 8)
  --headless           no window
  --at X,Y,Z           camera position
  --look-at X,Y,Z      point the camera looks at

KEYS: right mouse drag looks, WASD moves, Q/E down/up, Shift faster, wheel
changes speed; Tab next way of drawing, 1-6 show only that level, 0 back to
automatic, T tints plants by level, Space (held) shows full detail, K culling,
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
    spacing: f32,
    texture_size: u32,
    atlas_size: u32,
    bias: f32,
    fade: bool,
    cull: bool,
    shadows: bool,
    still: bool,
    threads: usize,
    size: UVec2,
    frames: u32,
    screenshot: Option<PathBuf>,
    compare: Option<PathBuf>,
    profile: bool,
    seconds: f32,
    headless: bool,
    at: Option<Vec3>,
    look_at: Option<Vec3>,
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
            spacing: 0.0,
            texture_size: 256,
            atlas_size: 256,
            bias: 1.0,
            fade: true,
            cull: true,
            shadows: true,
            still: false,
            threads: std::thread::available_parallelism()
                .map(|n| n.get().saturating_sub(1).max(1))
                .unwrap_or(4),
            size: UVec2::new(1920, 1080),
            frames: 90,
            screenshot: None,
            compare: None,
            profile: false,
            seconds: 8.0,
            headless: false,
            at: None,
            look_at: None,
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
                "--spacing" => args.spacing = value::<f32>(&mut it, &flag)?.max(1.0),
                "--texture-size" => {
                    args.texture_size = value::<u32>(&mut it, &flag)?.clamp(32, 2048)
                }
                "--atlas-size" => args.atlas_size = value::<u32>(&mut it, &flag)?.clamp(64, 2048),
                "--bias" => args.bias = value::<f32>(&mut it, &flag)?.max(0.05),
                "--no-fade" => args.fade = false,
                "--no-cull" => args.cull = false,
                "--no-shadows" => args.shadows = false,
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
                "--seconds" => args.seconds = value::<f32>(&mut it, &flag)?.max(1.0),
                "--headless" => args.headless = true,
                "--at" => args.at = Some(vec3(&mut it, &flag)?),
                "--look-at" => args.look_at = Some(vec3(&mut it, &flag)?),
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
    spec: PlantSpec,
}

fn spots(args: &Args) -> Vec<Spot> {
    match args.scene {
        Scene::Clearing => clearing(args),
        Scene::Taiga => taiga(args),
    }
}

/// A jittered grid of plants around the origin, each a random preset of `kinds`.
fn clearing(args: &Args) -> Vec<Spot> {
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
                spec: PlantSpec::preset(kind, preset, args.seed.wrapping_add(i as u32)),
            }
        })
        .collect()
}

/// A dense conifer forest: spruces of many heights with pines standing over them on a
/// loose grid, and young spruces, ferns and shrubs scattered underneath. Each tree's
/// height, crown and colour are drawn from its own seed, so the same seed gives the
/// same forest.
fn taiga(args: &Args) -> Vec<Spot> {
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
        let spec = if pine {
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
        };
        spots.push(Spot {
            position,
            yaw: rng.range(0.0, std::f32::consts::TAU),
            scale: 1.0,
            spec,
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
        let (spec, scale) = if pick < 0.4 {
            let spec = conifer(5, seed, &mut |p| {
                p.height = 1.5 + 4.0 * a;
                p.trunk_radius = 0.02 * p.height;
                p.crown_start = 0.03;
                p.whorls = (p.height * 2.5) as u32 + 4;
                p.sprig_size = 0.12 * p.height;
                p.stubs = 0;
            });
            (spec, 1.0)
        } else if pick < 0.8 {
            let preset = usize::from(b < 0.5);
            (
                PlantSpec::preset(PlantKind::Fern, preset, seed),
                1.0 + 0.6 * a,
            )
        } else {
            (PlantSpec::preset(PlantKind::Bush, 0, seed), 0.6 + 0.4 * a)
        };
        spots.push(Spot {
            position,
            yaw: rng.range(0.0, std::f32::consts::TAU),
            scale,
            spec,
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
        let spec = &spot.spec;
        let full = generate(spec);
        let pulse = spec.params.glow().pulse;

        // Every level each mode draws; one variant for the levels modes share.
        // Only trees and bushes have cards and voxels; the others draw their plain
        // levels in every mode.
        let woody = matches!(spec.params, PlantParams::Tree(_) | PlantParams::Bush(_));
        let modes = if woody {
            vec![
                (Mode::Plain.bit(), Lod::levels(self.lods)),
                (Mode::Cards.bit(), Lod::levels_for(self.lods, true, false)),
                (Mode::Voxels.bit(), Lod::levels_for(self.lods, true, true)),
            ]
        } else {
            let all = Mode::Plain.bit() | Mode::Cards.bit() | Mode::Voxels.bit();
            vec![(all, Lod::levels(self.lods))]
        };
        let mut levels: Vec<(usize, Lod, u8)> = Vec::new();
        for (bit, lods) in modes {
            for (level, lod) in lods.into_iter().enumerate() {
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
        for (vi, (level, lod, bits)) in levels.into_iter().enumerate() {
            let plant = if level == 0 && lod.is_full() {
                full.clone()
            } else {
                full.at_lod(&lod)
            };
            let mut parts = Vec::new();
            for (pi, part) in plant.parts.iter().enumerate() {
                let spec = &part.material;
                let tex = &spec.texture;
                let paint = spec.paint();
                // Atlases and palettes are pictures of this plant at this level.
                let own = matches!(tex, TextureSpec::Cards(_) | TextureSpec::Voxels(_));
                let key = if own {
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
                let material_key = if own { key } else { format!("{spec:?}") };
                let material = match material_keys.iter().position(|k| *k == material_key) {
                    Some(i) => i,
                    None => {
                        materials.push(PlantMaterial {
                            base: render::standard_material(spec, color, normal, glow_map),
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
        texture_size: config.texture_size,
        atlas_size: config.atlas_size,
        handles: images.get_handle_provider(),
        shared: Mutex::default(),
    });
    let spots = Arc::new(forest.spots.clone());
    let next = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (send, receive) = mpsc::channel();
    for _ in 0..config.threads {
        let (grower, spots, next, send) =
            (grower.clone(), spots.clone(), next.clone(), send.clone());
        std::thread::spawn(move || {
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(spot) = spots.get(i) else { break };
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
    texture_size: u32,
    atlas_size: u32,
    threads: usize,
    size: UVec2,
    headless: bool,
    frames: u32,
}

/// One plant as the level choice sees it.
struct Planted {
    position: Vec3,
    /// Height after scaling.
    height: f32,
    radius: f32,
    /// (level, modes, triangles) of each variant.
    variants: Vec<(usize, u8, usize)>,
}

impl Planted {
    fn triangles(&self, level: usize, mode: Mode) -> usize {
        self.variants
            .iter()
            .find(|(l, m, _)| *l == level && m & mode.bit() != 0)
            .map_or(0, |v| v.2)
    }
}

#[derive(Resource)]
struct Forest {
    spots: Vec<Spot>,
    plants: Vec<Option<Planted>>,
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
    /// Space held: full detail for a moment.
    hold_full: bool,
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

#[derive(Component)]
struct PlantRoot;

/// A variant of a plant: shown or hidden with its mode.
#[derive(Component)]
struct VariantOf {
    level: usize,
    modes: u8,
}

/// A mesh of a variant.
#[derive(Component)]
struct PartOf {
    plant: usize,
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
    mut commands: Commands,
    incoming: Option<Res<Incoming>>,
    mut forest: ResMut<Forest>,
    settings: Res<Settings>,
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
        let spot = forest.spots[built.index].clone();
        let height = built.height * spot.scale;
        let screen_heights = forest.screen_heights.clone();
        let (bit, forced) = settings.drawn();
        commands
            .spawn((
                PlantRoot,
                Transform::from_translation(spot.position)
                    .with_rotation(Quat::from_rotation_y(spot.yaw))
                    .with_scale(Vec3::splat(spot.scale)),
                Visibility::Inherited,
            ))
            .with_children(|root| {
                for variant in &built.variants {
                    let shown =
                        variant.modes & bit != 0 && forced.is_none_or(|l| l == variant.level);
                    root.spawn((
                        VariantOf {
                            level: variant.level,
                            modes: variant.modes,
                        },
                        Transform::IDENTITY,
                        if shown {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        },
                    ))
                    .with_children(|parent| {
                        for part in &variant.parts {
                            let material = handles[part.material].clone();
                            let mut entity = parent.spawn((
                                Mesh3d(meshes.add(part.mesh.clone())),
                                MeshMaterial3d(material.clone()),
                                part.aabb,
                                PartOf {
                                    plant: built.index,
                                    level: variant.level,
                                    material,
                                },
                            ));
                            if let Some(range) =
                                settings.range(&screen_heights, height, variant.level)
                            {
                                entity.insert(range);
                            }
                            // As in the viewer: a voxel crown would shadow itself.
                            if part.voxels {
                                entity.insert(NotShadowReceiver);
                            }
                        }
                    });
                }
            });
        forest.plants[built.index] = Some(Planted {
            position: spot.position,
            height,
            radius: built.radius * spot.scale,
            variants: built
                .variants
                .iter()
                .map(|v| (v.level, v.modes, v.triangles))
                .collect(),
        });
        forest.planted += 1;
        forest.work += built.seconds;
        forest.mesh_bytes += built.mesh_bytes;
        forest.texture_bytes += built.texture_bytes;
        forest.last_frame = frames.0;
        if forest.planted == forest.plants.len() {
            let seconds = forest.started.elapsed().as_secs_f32();
            forest.grown_in = Some(seconds);
            info!(
                "{} plants in {seconds:.1} s ({:.2} s of work each); meshes {:.0} MB, textures {:.0} MB",
                forest.planted,
                forest.work / forest.planted as f32,
                forest.mesh_bytes as f64 / 1e6,
                forest.texture_bytes as f64 / 1e6,
            );
        }
    }
}

/// Shows the variants and sets the ranges and tint for the current settings.
fn apply_settings(
    settings: Res<Settings>,
    mut last: Local<Option<Settings>>,
    mut forest: ResMut<Forest>,
    mut commands: Commands,
    mut variants: Query<(&VariantOf, &mut Visibility)>,
    parts: Query<(Entity, &PartOf, &MeshMaterial3d<PlantMaterial>)>,
    mut materials: ResMut<Assets<PlantMaterial>>,
) {
    if *last == Some(*settings) {
        return;
    }
    let before = last.replace(*settings);
    let (bit, forced) = settings.drawn();
    for (variant, mut visibility) in &mut variants {
        let shown = variant.modes & bit != 0 && forced.is_none_or(|l| l == variant.level);
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let ranges_changed = before.is_none_or(|b| {
        b.drawn().1 != forced
            || b.bias != settings.bias
            || b.fade != settings.fade
            || b.cull != settings.cull
    });
    let tint_changed = before.is_none_or(|b| b.tint != settings.tint);
    if !ranges_changed && !tint_changed {
        return;
    }
    let screen_heights = forest.screen_heights.clone();
    for (entity, part, current) in &parts {
        if ranges_changed {
            let height = forest.plants[part.plant].as_ref().map_or(1.0, |p| p.height);
            match settings.range(&screen_heights, height, part.level) {
                Some(range) => commands.entity(entity).insert(range),
                None => commands.entity(entity).remove::<VisibilityRange>(),
            };
        }
        if tint_changed {
            let wanted = if settings.tint {
                forest
                    .tinted
                    .entry((part.level, part.material.id()))
                    .or_insert_with(|| {
                        let mut copy = materials.get(&part.material).cloned().unwrap_or_default();
                        let tint = level_color(part.level);
                        copy.base.base_color = tint;
                        // Enough to read through the bark and leaf colours, below what blooms.
                        copy.base.emissive = tint.to_linear() * 0.6;
                        materials.add(copy)
                    })
                    .clone()
            } else {
                part.material.clone()
            };
            if current.0 != wanted {
                commands.entity(entity).insert(MeshMaterial3d(wanted));
            }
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
    shadows: Res<Shadows>,
    scene: Res<Scene>,
) {
    let extent = forest.spots.iter().fold(0.0f32, |e, s| {
        e.max(s.position.x.abs()).max(s.position.z.abs())
    });
    let mut camera = commands.spawn((
        Camera3d::default(),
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
                900.0,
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
    let sun = if taiga {
        // Low and to the right of the view into the forest, so the trunks catch it and
        // the haze glows on that side.
        Transform::from_translation(Vec3::new(0.75, 0.42, -0.5)).looking_at(Vec3::ZERO, Vec3::Y)
    } else {
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 2.3, -0.85, 0.0))
    };
    commands.spawn((
        DirectionalLight {
            illuminance: if taiga { 12_000.0 } else { 11_000.0 },
            color: if taiga {
                Color::srgb(1.0, 0.93, 0.8)
            } else {
                Color::WHITE
            },
            shadow_maps_enabled: shadows.0,
            ..default()
        },
        sun,
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: 250.0,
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

#[derive(Resource)]
struct Shadows(bool);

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
    culled: usize,
    in_view: usize,
    triangles: usize,
    /// Triangles the plants in view would have at full detail.
    full_triangles: usize,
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
    camera: Single<(&GlobalTransform, &Frustum), With<Camera3d>>,
) {
    if stats.frames.len() >= 240 {
        stats.frames.pop_front();
    }
    stats.frames.push_back(time.delta_secs());
    let (eye, frustum) = *camera;
    let eye = eye.translation();
    let mode = if settings.drawn().1 == Some(0) && settings.drawn().0 == Mode::Plain.bit() {
        Mode::Plain
    } else {
        settings.mode
    };
    let mut per_level = vec![0; forest.screen_heights.len()];
    let (mut culled, mut in_view, mut triangles, mut full) = (0, 0, 0, 0);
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
        full += plant.triangles(0, Mode::Plain);
        match settings.level_at(
            &forest.screen_heights,
            plant.height,
            plant.position.distance(eye),
        ) {
            Some(level) => {
                per_level[level] += 1;
                triangles += plant.triangles(level, mode);
            }
            None => culled += 1,
        }
    }
    stats.per_level = per_level;
    stats.culled = culled;
    stats.in_view = in_view;
    stats.triangles = triangles;
    stats.full_triangles = full;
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
                    "{n} plants grown in {s:.1} s ({:.2} s of work each)",
                    forest.work / n as f32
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
            ui.label(format!("{}   culled {}", levels.join("   "), stats.culled));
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
                 Tab mode · 1-6 level · 0 auto · T tint · Space full · K cull · [ ] bias",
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
    rows: Vec<String>,
    flight: Option<(Vec3, Vec3)>,
    seconds: f32,
    flown: f32,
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
            if script.step == Mode::ALL.len() {
                println!("{}", script.rows.join("\n"));
                std::process::exit(0);
            }
            let mode = Mode::ALL[script.step];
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
                return;
            }
            script.flown += time.delta_secs();
            let t = (script.flown / script.seconds).min(1.0);
            let at = start.lerp(end, t);
            camera.translation = at;
            camera.look_at(at + (end - start).with_y(0.0) + Vec3::NEG_Y * 20.0, Vec3::Y);
            script.samples.push(time.delta_secs());
            script.triangles.push(stats.triangles);
            if t >= 1.0 {
                let mut s = script.samples.clone();
                s.sort_by(f32::total_cmp);
                let p = |q: f32| s[((s.len() - 1) as f32 * q).round() as usize] * 1e3;
                let mean = s.iter().sum::<f32>() / s.len() as f32;
                let tris = script.triangles.iter().sum::<usize>() as f64
                    / script.triangles.len().max(1) as f64;
                if script.rows.is_empty() {
                    script.rows.push(format!(
                        "{:8} {:>7} {:>8} {:>8} {:>8} {:>8} {:>12}",
                        "mode", "frames", "fps", "p50 ms", "p95 ms", "p99 ms", "M tris/view"
                    ));
                }
                let row = format!(
                    "{:8} {:>7} {:>8.1} {:>8.2} {:>8.2} {:>8.2} {:>12.2}",
                    mode.label(),
                    s.len(),
                    1.0 / mean,
                    p(0.5),
                    p(0.95),
                    p(0.99),
                    tris / 1e6
                );
                info!("{row}");
                script.rows.push(row);
                script.step += 1;
                script.step_from = None;
            }
        }
    }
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

/// The crate's shaders, wherever the example is started from.
fn assets() -> AssetPlugin {
    AssetPlugin {
        file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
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
                .set(assets())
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
        app.add_plugins(DefaultPlugins.set(assets()).set(WindowPlugin {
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
        }))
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
        threads: args.threads,
        size: args.size,
        headless: args.headless,
        frames: args.frames,
    })
    .insert_resource(Forest {
        spots,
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
    })
    .insert_resource(Settings {
        mode: args.mode,
        level: None,
        bias: args.bias,
        fade: args.fade,
        cull: args.cull,
        tint: false,
        hold_full: false,
    })
    .insert_resource(StartView { at, look_at })
    .insert_resource(Shadows(args.shadows))
    .insert_resource(Script {
        task,
        flight: Some((
            Vec3::new(0.0, 14.0, extent + 30.0),
            Vec3::new(0.0, 14.0, -extent * 0.5),
        )),
        seconds: args.seconds,
        ..default()
    })
    .init_resource::<Stats>()
    .add_systems(Startup, (setup, start_growing))
    .add_systems(Update, (plant, apply_settings, tally, run_script).chain())
    .run();
    ExitCode::SUCCESS
}
