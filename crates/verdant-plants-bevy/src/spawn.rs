//! Plants as components. Add [`PlantsPlugin`] and spawn an entity with a [`VerdantPlant`]:
//! the plant grows on a background thread, and its parts (bark, leaves, flowers…) appear
//! as child entities, each a mesh with its wind-animated [`PlantMaterial`]. Change the
//! component and the plant grows again; the old parts stay until the new ones are ready.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use verdant_plants::plant::PlantKind;
//! use verdant_plants_bevy::spawn::{PlantsPlugin, VerdantPlant};
//!
//! fn setup(mut commands: Commands) {
//!     commands.spawn((
//!         VerdantPlant::named(PlantKind::Tree, "willow", 7).unwrap(),
//!         Transform::from_xyz(4.0, 0.0, 0.0),
//!     ));
//! }
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, PlantsPlugin::default()))
//!     .add_systems(Startup, setup)
//!     .run();
//! ```
//!
//! The wind shaders are built into the crate, so the game needs no asset files.

use std::sync::{Arc, Mutex, OnceLock};

use bevy::{
    light::NotShadowReceiver,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};

use verdant_plants::{
    plant::{Lod, Plant, PlantKind, PlantSpec, generate},
    texture::{self, GlowPattern, Paint, TextureSpec},
};

use crate::{
    render,
    wind::{PlantMaterial, WindExtension, WindPlugin},
};

/// Grows the plants of [`VerdantPlant`] components. Adds [`WindPlugin`] unless the app
/// has it already: an app that adds `WindPlugin` itself adds it before this plugin, or
/// Bevy refuses the second one.
pub struct PlantsPlugin {
    /// Width and height of the generated bark and leaf textures, pixels, from 16 to 4096
    /// (a size outside is moved to the nearer end).
    pub texture_size: u32,
    /// How many different textures are kept for plants still to come. A kept texture
    /// stays on the GPU after its last plant is gone, until newer ones push it out.
    pub kept_textures: usize,
}

impl Default for PlantsPlugin {
    fn default() -> Self {
        Self {
            texture_size: 512,
            kept_textures: 32,
        }
    }
}

impl Plugin for PlantsPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<WindPlugin>() {
            app.add_plugins(WindPlugin);
        }
        app.insert_resource(Surfaces {
            size: self.texture_size.clamp(16, 4096),
            kept: self.kept_textures,
            entries: default(),
        })
        .add_systems(
            Update,
            (forget_removed, start_growing, finish_growing).chain(),
        );
    }
}

/// A plant to grow at this entity. The entity gets a [`GrownPlant`] once it has grown,
/// and a child entity with a [`PlantPart`] for each part.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, Visibility)]
pub struct VerdantPlant {
    /// What to grow: kind, parameters and seed.
    pub spec: PlantSpec,
    /// The level of detail to draw, [`Lod::FULL`] for the plant as built. The plant's
    /// height and wind are those of the full plant at every level.
    pub lod: Lod,
    /// Materials drawn instead of the generated ones, by part name ("bark", "leaves",
    /// "needles", "flowers"…, see [`verdant_plants::plant::Part::name`]). A part drawn
    /// with one of these doesn't move in the wind.
    pub materials: Vec<(String, Handle<StandardMaterial>)>,
}

impl VerdantPlant {
    pub fn new(spec: PlantSpec) -> Self {
        Self {
            spec,
            lod: Lod::FULL,
            materials: Vec::new(),
        }
    }

    /// Preset number `index` of `kind` (wraps around), see [`PlantKind::presets`].
    pub fn preset(kind: PlantKind, index: usize, seed: u32) -> Self {
        Self::new(PlantSpec::preset(kind, index, seed))
    }

    /// The preset of `kind` called `name`, or the first whose name contains it, case
    /// ignored: "willow" is the Willow, "moon" the Moon willow.
    pub fn named(kind: PlantKind, name: &str, seed: u32) -> Option<Self> {
        let index = preset_index(kind, name)?;
        Some(Self::preset(kind, index, seed))
    }

    /// The same plant at the level of detail `lod`.
    pub fn with_lod(mut self, lod: Lod) -> Self {
        self.lod = lod;
        self
    }

    /// The same plant with the part called `part` drawn in `material`.
    pub fn with_material(mut self, part: &str, material: Handle<StandardMaterial>) -> Self {
        self.materials.retain(|(name, _)| name != part);
        self.materials.push((part.to_owned(), material));
        self
    }
}

/// The number of the preset of `kind` called `name`, or of the first whose name
/// contains it, case ignored.
pub fn preset_index(kind: PlantKind, name: &str) -> Option<usize> {
    let names = kind.presets();
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    names
        .iter()
        .position(|n| n.to_lowercase() == name)
        .or_else(|| names.iter().position(|n| n.to_lowercase().contains(&name)))
}

/// What the plant at this entity grew into. It is added when the parts appear, and taken
/// off while the plant grows again after its [`VerdantPlant`] changed (the old parts
/// stay until then): a plant with it shows what its component asks for.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct GrownPlant {
    /// Metres from the ground to the top.
    pub height: f32,
    /// Largest horizontal distance from the root, metres.
    pub radius: f32,
    pub triangles: usize,
    pub vertices: usize,
}

/// One part of a grown plant, on a child entity of its [`VerdantPlant`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantPart {
    pub name: &'static str,
}

/// The plant still growing on a background thread. Dropping it (when the plant changes
/// again first) cancels it.
#[derive(Component)]
struct Growing(Task<Grown>);

/// A grown plant, ready to be turned into entities.
struct Grown {
    plant: Plant,
    parts: Vec<GrownPart>,
}

struct GrownPart {
    mesh: Mesh,
    /// `None` for a part drawn in a material of the game's own.
    surface: Option<Arc<Surface>>,
}

/// The images of one surface: a texture with what is painted over it, and its glow map
/// if it glows with a pattern that has one.
struct Surface {
    texture: TextureSpec,
    paint: Paint,
    glow: Option<GlowPattern>,
    /// Made, mip maps and all, by the first plant that needs it; others wait for it. The
    /// first plant to appear with it takes the images out and adds them to the app.
    made: OnceLock<Mutex<Option<SurfaceImages>>>,
    /// The images in the app, from `made`.
    handles: OnceLock<(Handle<Image>, Handle<Image>, Option<Handle<Image>>)>,
}

struct SurfaceImages {
    color: Image,
    normal: Image,
    glow: Option<Image>,
}

impl Surface {
    fn same(&self, texture: &TextureSpec, paint: &Paint, glow: Option<GlowPattern>) -> bool {
        self.glow == glow && self.paint == *paint && self.texture == *texture
    }
}

/// The surfaces plants have used, shared with the threads that grow them.
#[derive(Resource)]
struct Surfaces {
    size: u32,
    kept: usize,
    entries: Arc<Mutex<Vec<Arc<Surface>>>>,
}

/// The surface for a texture, the same one for every plant that asks for it while it is
/// kept. Card atlases and voxel palettes are pictures of one plant: they aren't kept.
fn surface(
    entries: &Mutex<Vec<Arc<Surface>>>,
    kept: usize,
    texture: &TextureSpec,
    paint: Paint,
    glow: Option<GlowPattern>,
) -> Arc<Surface> {
    let new = || {
        Arc::new(Surface {
            texture: texture.clone(),
            paint,
            glow,
            made: OnceLock::new(),
            handles: OnceLock::new(),
        })
    };
    if matches!(texture, TextureSpec::Cards(_) | TextureSpec::Voxels(_)) {
        return new();
    }
    let mut entries = entries.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = entries.iter().position(|s| s.same(texture, &paint, glow)) {
        // The most recently used go last, the least recently used first out.
        let found = entries.remove(at);
        entries.push(found.clone());
        return found;
    }
    let made = new();
    if kept > 0 {
        if entries.len() >= kept {
            entries.remove(0);
        }
        entries.push(made.clone());
    }
    made
}

/// Takes the parts off an entity whose [`VerdantPlant`] was removed, and drops its growth.
fn forget_removed(
    mut commands: Commands,
    mut removed: RemovedComponents<VerdantPlant>,
    // Not despawned, and not given a new plant since.
    bare: Query<Option<&Children>, Without<VerdantPlant>>,
    parts: Query<(), With<PlantPart>>,
) {
    for entity in removed.read() {
        let Ok(children) = bare.get(entity) else {
            continue;
        };
        commands.entity(entity).remove::<(Growing, GrownPlant)>();
        for child in children.into_iter().flatten() {
            if parts.contains(*child) {
                commands.entity(*child).despawn();
            }
        }
    }
}

/// Grows every plant that is new or has changed, each on a thread of its own.
fn start_growing(
    mut commands: Commands,
    plants: Query<(Entity, &VerdantPlant), Changed<VerdantPlant>>,
    surfaces: Res<Surfaces>,
) {
    let pool = AsyncComputeTaskPool::get();
    for (entity, plant) in &plants {
        let spec = plant.spec.clone();
        let lod = plant.lod;
        let own: Vec<String> = plant.materials.iter().map(|(n, _)| n.clone()).collect();
        let entries = surfaces.entries.clone();
        let (size, kept) = (surfaces.size, surfaces.kept);
        // The pool keeps its few threads so that the game has the other cores: a picture
        // is drawn on the thread that grows the plant and on no others.
        let task = pool.spawn(async move {
            texture::on_threads(1, || grow(&spec, &lod, &own, &entries, size, kept))
        });
        // Replaces, and so cancels, a growth of the plant as it was before.
        commands
            .entity(entity)
            .insert(Growing(task))
            .remove::<GrownPlant>();
    }
}

/// Builds the plant, its meshes and any texture nobody has made yet, except for the parts
/// called in `own`, which the game draws in materials of its own.
fn grow(
    spec: &PlantSpec,
    lod: &Lod,
    own: &[String],
    entries: &Mutex<Vec<Arc<Surface>>>,
    size: u32,
    kept: usize,
) -> Grown {
    let plant = generate(spec).at_lod(lod);
    let parts = plant
        .parts
        .iter()
        .map(|part| {
            let material = &part.material;
            let surface = (!own.iter().any(|n| n == part.name)).then(|| {
                let glow = material.glow.is_on().then_some(material.glow.pattern);
                let surface = surface(entries, kept, &material.texture, material.paint(), glow);
                surface
                    .made
                    .get_or_init(|| Mutex::new(Some(make_images(&surface, size))));
                surface
            });
            GrownPart {
                mesh: render::mesh(&part.mesh),
                surface,
            }
        })
        .collect();
    Grown { plant, parts }
}

/// The images of a surface, mip maps included: off the main thread, where they cost most.
fn make_images(surface: &Surface, size: u32) -> SurfaceImages {
    let data = texture::render_with(&surface.texture, &surface.paint, size);
    let glow = surface
        .glow
        .and_then(|pattern| texture::render_glow(&surface.texture, &surface.paint, pattern, size))
        .map(|rgba| render::glow_image(&rgba, data.size, surface.texture.tiles()));
    let (color, normal) = render::images(&data);
    SurfaceImages {
        color,
        normal,
        glow,
    }
}

/// Swaps the parts of every plant that has finished growing for its new ones.
fn finish_growing(
    mut commands: Commands,
    mut growing: Query<(Entity, Ref<VerdantPlant>, &mut Growing)>,
    children: Query<&Children>,
    old_parts: Query<(), With<PlantPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut plant_materials: ResMut<Assets<PlantMaterial>>,
) {
    for (entity, wanted, mut task) in &mut growing {
        // Changed after `start_growing` looked: it grows the plant again next frame. A
        // change it saw has just started this task, so waiting a frame costs nothing.
        if wanted.is_changed() {
            continue;
        }
        let Some(grown) = check_ready(&mut task.0) else {
            continue;
        };
        let mut plant_commands = commands.entity(entity);
        plant_commands.remove::<Growing>();
        for child in children.get(entity).into_iter().flatten() {
            if old_parts.contains(*child) {
                commands.entity(*child).despawn();
            }
        }
        let plant = &grown.plant;
        let pulse = plant.spec.params.glow().pulse;
        let mut spawned = Vec::with_capacity(grown.parts.len());
        for (part, made) in plant.parts.iter().zip(grown.parts) {
            let mesh = Mesh3d(meshes.add(made.mesh));
            let name = PlantPart { name: part.name };
            let chosen = wanted.materials.iter().find(|(n, _)| n == part.name);
            let mut child = if let Some((_, material)) = chosen {
                commands.spawn((mesh, MeshMaterial3d(material.clone()), name))
            } else {
                let surface = made
                    .surface
                    .as_ref()
                    .expect("a plant unchanged since it started growing made its surfaces");
                let (color, normal, glow) = surface
                    .handles
                    .get_or_init(|| upload(surface, &mut images))
                    .clone();
                let material = plant_materials.add(PlantMaterial {
                    base: render::standard_material(&part.material, color, normal, glow),
                    extension: WindExtension::new(plant.wind, plant.height)
                        .with_pulse(pulse)
                        .with_look(&part.material),
                });
                commands.spawn((mesh, MeshMaterial3d(material), name))
            };
            // A voxel crown would shadow itself: the far side of every cube lies in the
            // shadow of its near side, and the crown comes out a third darker than the
            // leaves it stands for. It still casts its shadow.
            if matches!(part.material.texture, TextureSpec::Voxels(_)) {
                child.insert(NotShadowReceiver);
            }
            spawned.push(child.id());
        }
        commands
            .entity(entity)
            .add_children(&spawned)
            .insert(GrownPlant {
                height: plant.height,
                radius: plant.radius,
                triangles: plant.triangle_count(),
                vertices: plant.vertex_count(),
            });
    }
}

/// Adds the images of a surface to the app. Only the first plant to appear with it does,
/// so nothing else needs them any more.
fn upload(
    surface: &Surface,
    images: &mut Assets<Image>,
) -> (Handle<Image>, Handle<Image>, Option<Handle<Image>>) {
    let made = surface
        .made
        .get()
        .and_then(|made| made.lock().unwrap_or_else(|e| e.into_inner()).take())
        .expect("a grown plant has made its surfaces' images");
    (
        images.add(made.color),
        images.add(made.normal),
        made.glow.map(|glow| images.add(glow)),
    )
}
