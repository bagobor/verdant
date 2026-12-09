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
//! The wind shaders load from `shaders/` in the game's assets: copy `assets/shaders/`
//! from the repository there.

use std::sync::{Arc, Mutex, OnceLock};

use bevy::{
    light::NotShadowReceiver,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};

use verdant_plants::{
    plant::{Lod, Plant, PlantKind, PlantSpec, generate},
    texture::{self, GlowPattern, Paint, TextureData, TextureSpec},
};

use crate::{
    render,
    wind::{PlantMaterial, WindExtension, WindPlugin},
};

/// Grows the plants of [`VerdantPlant`] components. Adds [`WindPlugin`] unless the app
/// has it already.
pub struct PlantsPlugin {
    /// Width and height of the generated bark and leaf textures, pixels.
    pub texture_size: u32,
    /// How many different textures are kept for plants still to come. Every texture
    /// keeps its pixels in memory as long as it is kept: about 2 MB at 512 pixels.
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
        .add_systems(Update, (start_growing, finish_growing).chain());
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
    surface: Arc<Surface>,
}

/// The images of one surface: a texture with what is painted over it, and its glow map
/// if it glows with a pattern that has one.
struct Surface {
    texture: TextureSpec,
    paint: Paint,
    glow: Option<GlowPattern>,
    /// Rendered by the first plant that needs it; others wait for it.
    pixels: OnceLock<(TextureData, Option<Vec<u8>>)>,
    /// Made from `pixels` by the first plant that appears with it.
    images: OnceLock<(Handle<Image>, Handle<Image>, Option<Handle<Image>>)>,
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
            pixels: OnceLock::new(),
            images: OnceLock::new(),
        })
    };
    if matches!(texture, TextureSpec::Cards(_) | TextureSpec::Voxels(_)) {
        return new();
    }
    let mut entries = entries.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = entries.iter().find(|s| s.same(texture, &paint, glow)) {
        return found.clone();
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
        let entries = surfaces.entries.clone();
        let (size, kept) = (surfaces.size, surfaces.kept);
        let task = pool.spawn(async move { grow(&spec, &lod, &entries, size, kept) });
        // Replaces, and so cancels, a growth of the plant as it was before.
        commands
            .entity(entity)
            .insert(Growing(task))
            .remove::<GrownPlant>();
    }
}

/// Builds the plant, its meshes and any texture nobody has rendered yet.
fn grow(
    spec: &PlantSpec,
    lod: &Lod,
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
            let glow = material.glow.is_on().then_some(material.glow.pattern);
            let surface = surface(entries, kept, &material.texture, material.paint(), glow);
            surface.pixels.get_or_init(|| {
                let image = texture::render_with(&surface.texture, &surface.paint, size);
                let glow = surface.glow.and_then(|pattern| {
                    texture::render_glow(&surface.texture, &surface.paint, pattern, size)
                });
                (image, glow)
            });
            GrownPart {
                mesh: render::mesh(&part.mesh),
                surface,
            }
        })
        .collect();
    Grown { plant, parts }
}

/// Swaps the parts of every plant that has finished growing for its new ones.
fn finish_growing(
    mut commands: Commands,
    mut growing: Query<(Entity, &VerdantPlant, &mut Growing)>,
    children: Query<&Children>,
    old_parts: Query<(), With<PlantPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut plant_materials: ResMut<Assets<PlantMaterial>>,
) {
    for (entity, wanted, mut task) in &mut growing {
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
                let (color, normal, glow) = made
                    .surface
                    .images
                    .get_or_init(|| upload(&made.surface, &mut images))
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

/// The images of a surface, from the pixels its plant rendered.
fn upload(
    surface: &Surface,
    images: &mut Assets<Image>,
) -> (Handle<Image>, Handle<Image>, Option<Handle<Image>>) {
    let (texture, glow) = surface
        .pixels
        .get()
        .expect("a grown plant has rendered its surfaces");
    let (color, normal) = render::images(texture);
    let glow = glow.as_ref().map(|rgba| {
        images.add(render::glow_image(
            rgba,
            texture.size,
            surface.texture.tiles(),
        ))
    });
    (images.add(color), images.add(normal), glow)
}
